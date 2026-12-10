import Foundation

/// The sleeve's one texture, made on the very mesh it is worn on (`Arm3DView.bake`, `BAKE_FS`; rust/src/arm3d/bake.rs):
/// the portrait where it lies hanging, then the gesture's picture where it lies raised; first come, first kept. The
/// reference draws the mesh in its own (u, v) into a framebuffer and reads it back; here, as in the Rust port, the same
/// triangles are filled on the CPU, at pixel centres, each texel taking its colour from the picture where that
/// picture's pose puts it.
extension Arm3D {
    /// `BAKE_W`, `BAKE_H`, `ELBOW_SIZE`.
    static let bakeWidth = 1024, bakeHeight = 2048, elbowSize = 512

    /// A picture to sample: straight RGBA, `width` × `height`, clamped at its edges.
    struct BakeSource: Sendable {
        var pixels: [UInt8]
        var width: Int, height: Int

        /// `texture(…, uv)`: bilinear, clamped to the edge, 0–1.
        func sample(_ u: Double, _ v: Double) -> SIMD4<Double> {
            // (Channel by channel, as the vector sums would go: a debug build is not held up by vector arithmetic.)
            let i = corners(u, v)
            return pixels.withUnsafeBufferPointer { p in SIMD4(Self.mix(p, i, 0), Self.mix(p, i, 1), Self.mix(p, i, 2), Self.mix(p, i, 3)) }
        }

        /// `texture(…, uv).a` alone.
        func alpha(_ u: Double, _ v: Double) -> Double {
            let i = corners(u, v)
            return pixels.withUnsafeBufferPointer { Self.mix($0, i, 3) }
        }

        /// The four texels around (`u`, `v`) (their first bytes: top left, top right, bottom left, bottom right) and
        /// how far across them it is.
        private func corners(_ u: Double, _ v: Double) -> Corners {
            let x = clamp(u * Double(width) - 0.5, 0, Double(width - 1))
            let y = clamp(v * Double(height) - 0.5, 0, Double(height - 1))
            let x0 = asIndex(x.rounded(.down)), y0 = asIndex(y.rounded(.down))
            let x1 = Swift.min(x0 + 1, width - 1), y1 = Swift.min(y0 + 1, height - 1)
            return Corners(a: (y0 * width + x0) * 4, b: (y0 * width + x1) * 4, c: (y1 * width + x0) * 4, d: (y1 * width + x1) * 4,
                           tx: x - Double(x0), ty: y - Double(y0))
        }

        private struct Corners { var a: Int, b: Int, c: Int, d: Int, tx: Double, ty: Double }

        private static func mix(_ p: UnsafeBufferPointer<UInt8>, _ i: Corners, _ c: Int) -> Double {
            let tx = i.tx, ty = i.ty
            // (Through `Int`: a byte straight to a `Double` is a generic conversion, slow in a debug build.)
            let top = Double(Int(p[i.a + c])) / 255 * (1 - tx) + Double(Int(p[i.b + c])) / 255 * tx
            let bottom = Double(Int(p[i.c + c])) / 255 * (1 - tx) + Double(Int(p[i.d + c])) / 255 * tx
            return top * (1 - ty) + bottom * ty
        }
    }

    /// `Arm3DBakePass`: one picture laid on the sleeve's texture: where it lies (its rect on the canvas, shares: x, y,
    /// w, h), the pose it shows, how much of the sleeve it may give.
    struct BakePass: Sendable {
        var src: BakeSource
        var rect: SIMD4<Double>
        var pose: Pose
        var rest: Double
        var minFace: Double
        var maskFrom: Double
        var vmax: Double
        /// What lies over the upper sleeve in this picture: from, to and how wide (its pixels).
        var over: (from: P2, to: P2, r: Double)?
        /// Only this far inside what the picture draws of the arm (its pixels).
        var inset: Double
    }

    /// One baked texture: straight RGBA, and how many texels a picture wrote.
    struct Baked: Sendable { var pixels: [UInt8], width: Int, height: Int, written: Int }

    /// The varyings `BAKE_VS` hands on: where in the picture, how far it faces you, its row.
    fileprivate struct Vary { var src: P2, face: Double, v: Double }

    /// The two tubes' triangles of a sleeve `m`, for what is drawn of them alone (and baked).
    static func tubeIndices(_ m: Mesh) -> [UInt32] {
        let from = m.tubes ?? 0
        return Array(m.idx[from..<Swift.min(from + 2 * (armRings / 2) * armAround * 6, m.idx.count)])
    }

    /// `bake`: the sleeve's texture from `passes` (a sleeve `shape`, `px` a trial pixel, on a canvas `view` wide and
    /// tall); with `elbow`, the elbow's own pieces' texture instead.
    static func bake(_ shape: Shape, px: Double, view: P2, passes: [BakePass], elbow: Bool) -> Baked {
        let w = elbow ? elbowSize : bakeWidth, h = elbow ? elbowSize : bakeHeight
        var out = [Double](repeating: 0, count: w * h * 4)
        // As wide as the sleeve is drawn where that is wider than it is modelled.
        var drawn = shape
        if let r = shape.drawnRadius { drawn.radius = r }
        for pass in passes {
            let m = sleeveMesh(drawn, pass.pose, rest: pass.rest, px: px, near: nil)
            let n = m.count
            let uv: [P2]
            if elbow {
                uv = m.own.map { own in (0..<n).map { P2(own[$0 * 2], own[$0 * 2 + 1]) } } ?? [P2](repeating: .zero, count: n)
            } else {
                uv = (0..<n).map { P2(m.uv[$0 * 2], m.uv[$0 * 2 + 1]) }
            }
            let vary = (0..<n).map { Vary(src: P2(m.pos[$0 * 3] / view.x, m.pos[$0 * 3 + 1] / view.y), face: m.nrm[$0 * 3 + 2], v: uv[$0].y) }
            // The two tubes only (the elbow's balls and the cuff's end have their own v); or the elbow's pieces by their
            // own.
            let idx = elbow ? Array(m.idx[(m.elbow ?? m.idx.count)...]) : tubeIndices(m)
            // Under the forearm: the upper sleeve; of the elbow's pieces, what goes on past the elbow.
            let overRows = elbow ? (elbowChartPast.0 - 0.01, 10.0) : (-10.0, 0.5)
            func corner(_ k: Int) -> (P2, Vary) {
                let i = Int(idx[k])
                // (Rows as the texture holds them: v = 0 the first.)
                return (P2(uv[i].x * Double(w), uv[i].y * Double(h)), vary[i])
            }
            for t in stride(from: 0, to: idx.count, by: 3) {
                fill(&out, w, h, corner(t), corner(t + 1), corner(t + 2)) { fragment($0, pass, view, overRows) }
            }
        }
        var pixels = out.map { asU8(clamp(($0 * 255).rounded(), 0, 255)) }
        var written = 0
        for i in stride(from: 3, to: pixels.count, by: 4) where pixels[i] > 0 { written += 1 }
        // About 11° round the ring in from where a picture saw the sleeve last.
        if elbow { spreadFill(&pixels, w, h) } else { ringFill(&pixels, w, h, w >> 5) }
        if !elbow && shape.restCuff != nil { clothCuffMouth(&pixels, w, h) }
        if !elbow, let short = shape.shortSleeve {
            bareBelowSleeve(&pixels, w, h, short, bareElbowRow(short), shape.skin, shape.shade)
        }
        return Baked(pixels: pixels, width: w, height: h, written: written)
    }

    /// `BAKE_FS` at one texel: the picture's colour, or none.
    fileprivate static func fragment(_ at: Vary, _ pass: BakePass, _ view: P2, _ overRows: (Double, Double)) -> SIMD3<Double>? {
        if let over = pass.over, over.r > 0, at.v >= overRows.0, at.v < overRows.1 {
            let p = P2(at.src.x * view.x - over.from.x, at.src.y * view.y - over.from.y)
            let d = P2(over.to.x - over.from.x, over.to.y - over.from.y)
            let t = clamp((p.x * d.x + p.y * d.y) / fmax(d.x * d.x + d.y * d.y, 1e-6), 0, 1)
            if hypot(p.x - d.x * t, p.y - d.y * t) < over.r { return nil }
        }
        let s = P2((at.src.x - pass.rect[0]) / pass.rect[2], (at.src.y - pass.rect[1]) / pass.rect[3])
        let inside = s.x >= 0 && s.x <= 1 && s.y >= 0 && s.y <= 1 && at.src.x >= 0 && at.src.x <= 1 && at.src.y >= 0 && at.src.y <= 1
        let q = pass.src.sample(s.x, s.y)
        var drew = at.v < pass.maskFrom || q[3] >= 0.5
        if pass.inset > 0 {
            let d = P2(pass.inset / (view.x * pass.rect[2]), pass.inset / (view.y * pass.rect[3]))
            for i in 0..<8 {
                // (0.7853982, as `BAKE_FS` writes it.)
                let t = Double(i) * (Double.pi / 4)
                let c = cos(t), sn = sin(t)
                let far = pass.src.alpha(s.x + d.x * c, s.y + d.y * sn) >= 0.5
                let halfway = pass.src.alpha(s.x + 0.5 * d.x * c, s.y + 0.5 * d.y * sn) >= 0.5
                drew = drew && far && halfway
            }
        }
        if at.face < pass.minFace || !drew || !inside || at.v > pass.vmax { return nil }
        return SIMD3(q[0], q[1], q[2])
    }

    /// Fills a triangle (pixel positions and varyings) at pixel centres, blending what `shade` gives as
    /// `ONE_MINUS_DST_ALPHA, ONE` (what is written first stays).
    fileprivate static func fill(_ out: inout [Double], _ w: Int, _ h: Int, _ ta: (P2, Vary), _ tb: (P2, Vary), _ tc: (P2, Vary),
                                 _ shade: (Vary) -> SIMD3<Double>?) {
        let (a, va) = ta, (b, vb) = tb, (c, vc) = tc
        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
        if abs(area) < 1e-12 { return }
        let x0 = asIndex(fmax(fmin(fmin(a.x, b.x), c.x).rounded(.down), 0))
        let x1 = Swift.min(asIndex(fmax(fmax(fmax(a.x, b.x), c.x).rounded(.up), 0)), w)
        let y0 = asIndex(fmax(fmin(fmin(a.y, b.y), c.y).rounded(.down), 0))
        let y1 = Swift.min(asIndex(fmax(fmax(fmax(a.y, b.y), c.y).rounded(.up), 0)), h)
        for y in stride(from: y0, to: y1, by: 1) {
            for x in stride(from: x0, to: x1, by: 1) {
                let p = P2(Double(x) + 0.5, Double(y) + 0.5)
                let w0 = ((b.x - p.x) * (c.y - p.y) - (b.y - p.y) * (c.x - p.x)) / area
                let w1 = ((c.x - p.x) * (a.y - p.y) - (c.y - p.y) * (a.x - p.x)) / area
                let w2 = 1 - w0 - w1
                if w0 < 0 || w1 < 0 || w2 < 0 { continue }
                let sx = va.src.x * w0 + vb.src.x * w1 + vc.src.x * w2
                let sy = va.src.y * w0 + vb.src.y * w1 + vc.src.y * w2
                let at = Vary(src: P2(sx, sy), face: va.face * w0 + vb.face * w1 + vc.face * w2, v: va.v * w0 + vb.v * w1 + vc.v * w2)
                guard let colour = shade(at) else { continue }
                let i = (y * w + x) * 4
                let keep = 1 - out[i + 3]
                for k in 0..<3 { out[i + k] += colour[k] * keep }
                out[i + 3] += keep
            }
        }
    }
}
