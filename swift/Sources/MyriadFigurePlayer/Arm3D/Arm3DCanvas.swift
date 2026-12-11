import Foundation

/// The web's Canvas 2D `drawImage` and `getImageData`, as Chromium does them on the CPU (the `willReadFrequently`
/// canvas `composeArm3DPicture` draws on), to the bit (rust/src/arm3d/canvas.rs, line for line).
///
/// The browser decides these pictures, not the script: `composeArm3DPicture` hands the canvas doubles, and Chromium's
/// Skia draws with its legacy bitmap sampler:
///
/// - every `drawImage` argument and the canvas transform are taken as floats (`Float`), and the source-to-destination
///   matrix is made, joined to the transform and inverted in floats (each step rounded, none fused);
/// - the destination rectangle is filled without anti-aliasing (the transform keeps rectangles upright), every pixel
///   whose middle lies in it, edges rounded as `floor(v + 0.5)`;
/// - each pixel's middle is mapped back to the image in 16.16 fixed point: the row start mapped in floats, then stepped
///   by the inverse scale in 32.32;
/// - bilinear weights keep 4 bits (16ths of a pixel), the four premultiplied texels are mixed in integers and the sum
///   truncated (`>> 8`);
/// - the sampler reads past the source rectangle into its neighbours in the image, held only at the image's own edges;
/// - each pixel goes over the canvas source-over in 8-bit premultiplied colour, the destination scaled by `255 - alpha`
///   and rounded (`div255`);
/// - `getImageData` unpremultiplies in floats: `c / 255 · (1 / (a / 255)) · 255`, rounded half to even.
///
/// Under `filter = blur()` each `drawImage` is drawn alone into a layer reaching past the canvas by `⌈3σ⌉ + 1` pixels on
/// each side (σ in canvas pixels, as the blur takes it), drawn there by the canvas's matrix moved by as much, in floats
/// (so not quite where the canvas would draw it), blurred (`blur`), and laid on source-over.
///
/// Measured by the Rust port on Chromium on arm64 macOS against `composeArm3DPicture` itself
/// (`rust/fixtures/canvas-oracle.json`). Not covered, as there: a draw shrinking its source below half in both
/// directions (Chromium then draws from a smaller copy of the image), a destination under one pixel across (drawn
/// anti-aliased), a source rectangle past the image's edges, and other machines (Skia blends in each machine's own
/// vector code).
extension Arm3D {
    enum Canvas {
        /// A float's value as a whole number toward zero, as Rust's `as i64` takes it: NaN 0, out of range held.
        private static func whole(_ v: Double) -> Int64 {
            if v.isNaN { return 0 }
            if v >= 9.223372036854775807e18 { return .max }
            if v <= -9.223372036854775808e18 { return .min }
            return Int64(v)
        }

        /// `drawImage(image, sx, sy, sw, sh, dx, dy, dw, dh)` onto premultiplied pixels whose transform scales by
        /// `scale`: `src` in the image's pixels (x, y, w, h), `dst` in the canvas's units. The pixels are `width` ×
        /// `height`, their first at `origin` on the canvas: a filter's layer, reaching past the canvas, whose matrix is
        /// the canvas's moved by `-origin` (in floats, so it lands a little differently than the canvas would). Where it
        /// drew (x0, y0, x1, y1, ends excluded), if anywhere; the image's rows past `rows` are not its own (held at
        /// its last).
        @discardableResult
        static func drawImage(_ canvas: inout [UInt8], width: Int, height: Int, origin: (Int, Int), scale: (Double, Double), image: AtlasPixels,
                              rows: Int, src: SIMD4<Double>, dst: SIMD4<Double>) -> (Int, Int, Int, Int)? {
            let imageHeight = Swift.min(rows, image.height)
            if image.width == 0 || imageHeight <= 0 { return nil }
            precondition(canvas.count >= width * height * 4 && image.pixels.count >= image.width * imageHeight * 4, "pixels shorter than their size")
            let sx = Float(scale.0), sy = Float(scale.1)
            let srcX = Float(src[0]), srcY = Float(src[1]), srcW = Float(src[2]), srcH = Float(src[3])
            let dstX = Float(dst[0]), dstY = Float(dst[1]), dstW = Float(dst[2]), dstH = Float(dst[3])
            // The rectangles as Skia keeps them (left, top, right, bottom), the image's matrix from one to the other,
            // joined to the canvas's scale, and inverted.
            let srcR = srcX + srcW, srcB = srcY + srcH, dstR = dstX + dstW, dstB = dstY + dstH
            let ax = (dstR - dstX) / (srcR - srcX), ay = (dstB - dstY) / (srcB - srcY)
            let bx = dstX - srcX * ax, by = dstY - srcY * ay
            let ox = Float(origin.0), oy = Float(origin.1)
            let mx = sx * ax, my = sy * ay
            let tx = sx * bx - ox, ty = sy * by - oy
            let ix = 1 / mx, iy = 1 / my
            let itx = -tx * ix, ity = -ty * iy
            guard ix.isFinite, iy.isFinite, itx.isFinite, ity.isFinite else { return nil }
            // The pixels it covers, without anti-aliasing.
            func span(_ a: Float, _ b: Float, _ n: Int) -> (Int, Int) {
                func at(_ v: Float) -> Int { Int(Swift.min(Swift.max((v + 0.5).rounded(.down), 0), Float(n))) }
                return (at(a), at(b))
            }
            let (x0, x1) = span(dstX * sx - ox, dstR * sx - ox, width)
            let (y0, y1) = span(dstY * sy - oy, dstB * sy - oy, height)
            if x0 >= x1 || y0 >= y1 { return nil }
            let maxX = image.width - 1, maxY = imageHeight - 1
            // The row's start, mapped in floats, in 32.32 less half a pixel; the step, the inverse scale.
            let start = whole(Double((Float(x0) + 0.5) * ix + itx) * 4294967296) &- (1 << 31)
            let step = whole(Double(ix) * 4294967296)
            let w = image.width
            image.pixels.withUnsafeBufferPointer { texels in
                canvas.withUnsafeMutableBufferPointer { canvas in
                    for y in y0..<y1 {
                        let fy = whole(Double(((Float(y) + 0.5) * iy + ity) * 65536)).subtractingReportingOverflow(1 << 15)
                        let fyv = fy.overflow ? Int64.min : fy.partialValue
                        let ty0 = Int(fyv >> 16), wy = Int((fyv >> 12) & 15)
                        let r0 = Swift.min(Swift.max(ty0, 0), maxY) * w, r1 = Swift.min(Swift.max(ty0 + 1, 0), maxY) * w
                        var fx = start
                        for x in x0..<x1 {
                            let fixed = fx >> 16
                            fx = fx &+ step
                            let tx0 = Int(fixed >> 16), wx = Int((fixed >> 12) & 15)
                            let c0 = Swift.min(Swift.max(tx0, 0), maxX), c1 = Swift.min(Swift.max(tx0 + 1, 0), maxX)
                            let a = (r0 + c0) * 4, b = (r0 + c1) * 4, c = (r1 + c0) * 4, d = (r1 + c1) * 4
                            let w0 = (16 - wx) * (16 - wy), w1 = wx * (16 - wy), w2 = (16 - wx) * wy, w3 = wx * wy
                            let o = (y * width + x) * 4
                            let sa = (Int(texels[a + 3]) * w0 + Int(texels[b + 3]) * w1 + Int(texels[c + 3]) * w2 + Int(texels[d + 3]) * w3) >> 8
                            let keep = 255 - sa
                            for k in 0..<4 {
                                let s = k == 3 ? sa : (Int(texels[a + k]) * w0 + Int(texels[b + k]) * w1 + Int(texels[c + k]) * w2 + Int(texels[d + k]) * w3) >> 8
                                canvas[o + k] = over(canvas[o + k], s, keep)
                            }
                        }
                    }
                }
            }
            return (x0, y0, x1, y1)
        }

        /// Premultiplied `s` source-over onto `o`, a channel, in bytes; `keep` is `255 - s`'s alpha.
        @inline(__always)
        static func over(_ o: UInt8, _ s: Int, _ keep: Int) -> UInt8 {
            let v = Int(o) * keep + 128
            return UInt8(Swift.min(s + ((v + (v >> 8)) >> 8), 255))
        }

        /// The `blur()` filter as Skia blurs on the CPU (its Gauss pass): `deviation` canvas pixels, the transform not
        /// counted, a run of three box filters standing in for the Gaussian, across then down, each direction kept to
        /// bytes as it goes. A box is `⌊deviation · 3√(2π) / 4 + ½⌋` pixels wide (`D`, the deviation taken as a float);
        /// an even one is run twice, then once a pixel wider. Under 2 there is no blur. Each direction's sum is divided by
        /// the boxes' product `N` (`D³`, or `D²(D + 1)`) as Skia divides it: `(sum + ⌈N / 2⌉) · round(2³² / N) >> 32`,
        /// which rounds a little differently from `sum / N` when `N` is odd. Beyond the pixels is clear. Only `within`
        /// (x0, y0, x1, y1, ends excluded) may be other than clear: the rest is left out of the sums, adding nothing.
        /// Where it may be other than clear after.
        @discardableResult
        static func blur(_ px: inout [UInt8], width: Int, height: Int, deviation: Double, within: (Int, Int, Int, Int)? = nil) -> (Int, Int, Int, Int) {
            var (x0, y0, x1, y1) = within ?? (0, 0, width, height)
            let window = (Double(Float(deviation)) * 3 * (2 * Double.pi).squareRoot() / 4 + 0.5).rounded(.down)
            // (One past any a canvas holds, as a deviation past `compose`'s most, is not run.)
            if window.isNaN || window <= 1 || window > 1e6 || x0 >= x1 || y0 >= y1 { return (x0, y0, x1, y1) }
            precondition(px.count >= width * height * 4, "pixels shorter than their size")
            let d = Int(window)
            let boxes = d % 2 == 1 ? [d, d, d] : [d, d, d + 1]
            let norm = boxes.reduce(UInt64(1)) { $0 * UInt64($1) }
            let half = (norm + 1) / 2, divider = ((UInt64(1) << 32) + norm / 2) / norm
            // The boxes run one after another as running sums are the kernel they make, whole numbers both ways; its
            // middle is `reach` in (it is always an odd number long).
            let reach = (boxes.reduce(0, +) - 2) / 2
            var line: [UInt64] = [], next: [UInt64] = []
            line.reserveCapacity(Swift.max(width, height) + 3 * d + 3)
            next.reserveCapacity(line.capacity)
            for across in [true, false] {
                // Along each line, the part that may be other than clear ([from, to)); what it spreads to.
                let (from, to, lines) = across ? (x0, x1, y0..<y1) : (y0, y1, x0..<x1)
                let n = across ? width : height
                let out0 = Swift.max(from - reach, 0), out1 = Swift.min(to + reach, n)
                px.withUnsafeMutableBufferPointer { px in
                    for l in lines {
                        for c in 0..<4 {
                            func at(_ i: Int) -> Int { across ? (l * width + i) * 4 + c : (i * width + l) * 4 + c }
                            line.removeAll(keepingCapacity: true)
                            var any = false
                            for i in from..<to {
                                let v = px[at(i)]
                                any = any || v != 0
                                line.append(UInt64(v))
                            }
                            if !any { continue }
                            for k in boxes {
                                next.removeAll(keepingCapacity: true)
                                var sum: UInt64 = 0
                                for i in 0..<(line.count + k - 1) {
                                    if i < line.count { sum += line[i] }
                                    if i >= k { sum -= line[i - k] }
                                    next.append(sum)
                                }
                                swap(&line, &next)
                            }
                            // `line[j]` is the blur at `from + j - reach`.
                            for i in out0..<out1 {
                                px[at(i)] = UInt8(Swift.min(((line[i - from + reach] + half) * divider) >> 32, 255))
                            }
                        }
                    }
                }
                if across { (x0, x1) = (out0, out1) } else { (y0, y1) = (out0, out1) }
            }
            return (x0, y0, x1, y1)
        }

        /// `getImageData`: the canvas's premultiplied bytes, straight.
        static func imageData(_ canvas: [UInt8]) -> [UInt8] {
            let k: Float = 1.0 / 255.0
            var out = [UInt8](repeating: 0, count: canvas.count)
            for p in stride(from: 0, to: canvas.count - 3, by: 4) where canvas[p + 3] != 0 {
                let inv = 1 / (Float(canvas[p + 3]) * k)
                for c in 0..<3 {
                    out[p + c] = UInt8(Swift.min((Float(canvas[p + c]) * k * inv * 255).rounded(.toNearestOrEven), 255))
                }
                out[p + 3] = canvas[p + 3]
            }
            return out
        }
    }
}
