import Foundation

/// A cloth cut out of one of her layers and drawn as a piece of its own while the arm under it is away from where it
/// hangs (`Arm3DClothLayer`, `arm3dClothLayer.ts`; rust/src/arm3d/cloth_layer.rs): the layer wears its picture without
/// the cloth meanwhile. With the arm hanging and the cloth come to rest it is the layer's own picture again, to the pixel.
/// It follows arm3dClothLayer.ts where the Rust port differs from it (each place says so).
///
/// Layers are named here by their place among her layers as a side is bound from them (`Figure`); `Arms` names them by
/// their ids in her scene for the renderer.
extension Arm3D {
    /// The limbs stand this much off the cloth (shares of their thickness): on them, it showed the sleeve's edge through
    /// its own.
    fileprivate static let clothOff = 1.08
    /// Back where it was drawn, it is the layer's again after this long still (seconds), brought there over the last of
    /// it.
    fileprivate static let clothStill = 0.6

    /// `Arm3DClothArm`: the hanging arm the cloth lies on (the canvas), its two halves' thickness, and its side of the
    /// picture (1 right, −1 left).
    struct ClothArm: Equatable, Sendable {
        var s: V3, e: V3, w: V3
        var upper: Double, fore: Double
        var side: Double
    }

    /// The layer a cloth is cut from: where it lies on the canvas (x, y, w, h) and its pixels in the atlas (0–1), its
    /// pixels as the atlas holds them (premultiplied, `aw` × `ah`), and its mesh at rest (positions, triangles).
    ///
    /// `uvRect` is where her renderer reads the layer from (her package's own `atlas`), which the cloth's texture
    /// coordinates are given in; `atlasRect` differs from it wherever she has pieces laid below the atlas for the bind
    /// to read (`Arms.laidBelow`): the atlas taller, every layer's region moved with it, though a cloth's layer is never
    /// a piece. The Rust port, drawing from the atlas it lays them in, has one for both.
    struct ClothHost {
        var rect: SIMD4<Double>
        var atlasRect: SIMD4<Double>
        var uvRect: SIMD4<Double>
        var atlas: [UInt8]
        var aw: Int, ah: Int
        var rest: [SIMD2<Float>]
        var indices: [UInt32]
    }

    /// The cloth as drawn this frame (`ClothDraw`): its nodes where they are, what of it lies under the forearm and what
    /// over it; its layer (`host`) and what is drawn over that (`over`), by place, or by id once `Arms` hands it on.
    struct ClothDraw: Equatable, Sendable {
        var host: Int
        var over: [Int]
        var xy: [SIMD2<Float>]
        var uv: [SIMD2<Float>]
        var under: [UInt32]
        var front: [UInt32]
        var piece: Tex
        /// Where the layer's picture lies in the piece's (`own.uv`: offset and scale).
        var pieceUV: SIMD4<Float>
    }

    /// `Arm3DClothLayer`.
    struct ClothLayer: Sendable {
        private(set) var awake = false
        private var calm = 0.0
        private var to: [Float]
        let host: Int
        /// What the figure draws over the layer: over the cloth too.
        let over: [Int]
        private let count: Int
        private let idx: [UInt32]
        private var sim: ClothSim
        private let rest: [Float]
        /// Each node on the layer's own mesh: three of its vertices and their shares.
        private let onAt: [UInt32]
        private let onShare: [Float]
        private let uv: [SIMD2<Float>]
        let piece: Tex
        private let pieceUV: SIMD4<Float>
        let without: Tex
        private let arm: ClothArm
        private var fore: (V3, V3)?
        private var clear = 0.0

        /// `bind`: the cloth `src` (her layer `layer`) draws over the arm, if it draws one; none where it draws none (or
        /// none that can be cut here).
        static func bind(_ layer: Int, _ src: ClothHost, over overLayers: [Int], _ arm: ClothArm) -> ClothLayer? {
            let x = src.rect[0], y = src.rect[1], w = src.rect[2], h = src.rect[3]
            let aw = Double(src.aw), ah = Double(src.ah)
            let sx = asIndex((src.atlasRect[0] * aw + 0.5).rounded(.down))
            let sy = asIndex((src.atlasRect[1] * ah + 0.5).rounded(.down))
            let sw = Swift.max(asIndex((src.atlasRect[2] * aw + 0.5).rounded(.down)), 1)
            let sh = Swift.max(asIndex((src.atlasRect[3] * ah + 0.5).rounded(.down)), 1)
            let kx = Double(sw) / w, ky = Double(sh) / h
            func at(_ q: V3) -> P2 { P2((q.x - x) * kx, (q.y - y) * ky) }
            // (Before the layer's picture is read at all: most layers are nowhere near the arm.)
            let a = at(arm.s)
            let reach = hypot(arm.e.x - arm.s.x, arm.e.y - arm.s.y) * kx
            if a.x < -reach || a.y < -reach || a.x > Double(sw) + reach || a.y > Double(sh) + reach { return nil }
            if sx + sw > src.aw || sy + sh > src.ah || src.atlas.count < src.aw * src.ah * 4 { return nil }
            var pixels = [UInt8](repeating: 0, count: sw * sh * 4)
            for row in 0..<sh {
                let from = ((sy + row) * src.aw + sx) * 4
                pixels.replaceSubrange(row * sw * 4..<(row + 1) * sw * 4, with: src.atlas[from..<from + sw * 4])
            }
            guard let cloth = cutCloth(pixels, sw, sh, at(arm.s), at(arm.e), arm.upper * kx, arm.side),
                  let grid = clothMesh(cloth, sw, fmax(0.3 * arm.upper, 12) * kx) else { return nil }
            let count = grid.pos.count / 2
            var rest = [Float](repeating: 0, count: count * 3)
            var pins = [Float](repeating: 0, count: count)
            var uv = [SIMD2<Float>](repeating: .zero, count: count)
            let ux = arm.e.x - arm.s.x, uy = arm.e.y - arm.s.y
            let long = ux * ux + uy * uy
            var fixed = 0
            for i in 0..<count {
                // (As Float32Array holds them.)
                let px = Double(Float(x + Double(grid.pos[i * 2]) / kx))
                let py = Double(Float(y + Double(grid.pos[i * 2 + 1]) / ky))
                rest[i * 3] = Float(px)
                rest[i * 3 + 1] = Float(py)
                let onUpper = clothOver(fromLimb(px, py, arm.s, arm.e), arm.upper * clothOff)
                let onFore = clothOver(fromLimb(px, py, arm.e, arm.w), arm.fore * clothOff)
                rest[i * 3 + 2] = Float(fmax(onUpper, onFore))
                uv[i] = SIMD2(Float(src.uvRect[0] + Double(grid.pos[i * 2]) / Double(sw) * src.uvRect[2]),
                              Float(src.uvRect[1] + Double(grid.pos[i * 2 + 1]) / Double(sh) * src.uvRect[3]))
                let t = ((px - arm.s.x) * ux + (py - arm.s.y) * uy) / long
                pins[i] = Float(clothPin(t, Double(grid.fromSeam[i])))
                if pins[i] >= 1 { fixed += 1 }
            }
            // Hung from nothing, it is not this arm's cloth to move.
            if fixed < 2 { return nil }
            guard let on = onMesh(rest, count, src.rest, src.indices) else { return nil }
            let idx = grid.idx.map { UInt32($0) }
            let sim = ClothSim(rest: rest, pin: pins, links: grid.links, near: grid.near, unit: long.squareRoot(), faces: idx)
            // The piece's own picture (a little past its box: beyond it, nothing), and the layer's without it.
            let bx = Swift.max(cloth.x0 - 2, 0)
            let by = Swift.max(cloth.y0 - 2, 0)
            let bw = Swift.min(cloth.x1 + 2, sw) - bx
            let bh = Swift.min(cloth.y1 + 2, sh) - by
            var own = [UInt8](repeating: 0, count: bw * bh * 4)
            var left = pixels
            for yy in cloth.y0..<cloth.y1 {
                for xx in cloth.x0..<cloth.x1 {
                    let p = yy * sw + xx
                    let kind = cloth.piece[p]
                    if kind == 0 { continue }
                    let q = ((yy - by) * bw + (xx - bx)) * 4
                    own.replaceSubrange(q..<q + 4, with: pixels[p * 4..<p * 4 + 4])
                    if kind != 2 { left.replaceSubrange(p * 4..<p * 4 + 4, with: [0, 0, 0, 0]) }
                }
            }
            // (Premultiplied as read, sampled as the atlas is.)
            let piece = Tex.premultiplied(own, bw, bh, mip: true)
            let without = Tex.premultiplied(left, sw, sh, mip: true)
            let pieceUV = SIMD4<Float>(-Float(bx) / Float(bw), -Float(by) / Float(bh), Float(sw) / Float(bw), Float(sh) / Float(bh))
            return ClothLayer(to: rest, host: layer, over: overLayers, count: count, idx: idx, sim: sim, rest: rest, onAt: on.at, onShare: on.share,
                              uv: uv, piece: piece, pieceUV: pieceUV, without: without, arm: arm)
        }

        private init(to: [Float], host: Int, over: [Int], count: Int, idx: [UInt32], sim: ClothSim, rest: [Float], onAt: [UInt32], onShare: [Float],
                     uv: [SIMD2<Float>], piece: Tex, pieceUV: SIMD4<Float>, without: Tex, arm: ClothArm) {
            self.to = to; self.host = host; self.over = over; self.count = count; self.idx = idx; self.sim = sim; self.rest = rest
            self.onAt = onAt; self.onShare = onShare; self.uv = uv; self.piece = piece; self.pieceUV = pieceUV; self.without = without; self.arm = arm
        }

        /// `step`: this frame's cloth, `dt` on: the layer's vertices where they now are (`now`, before her body's lean),
        /// the arm's joints as they now lie (`s`, `e`, `w`, likewise), `active` how far it is from hanging (0 hanging, 1
        /// away). One layer wears one cloth's cut at a time (`worn`: by layer, the cloth's piece): a second cloth of the
        /// same layer stays in it until the first is back.
        mutating func step(_ now: [SIMD2<Float>], s: V3, e: V3, w: V3, active: Double, dt: Double, worn: inout [Int: UInt64]) {
            if !awake && active <= 0 { return }
            for i in 0..<count {
                // (Summed in Double, rounded once as Float32Array stores it, as arm3dClothLayer.ts has it. Rust differs here
                // (cloth_layer.rs sums in f32), to be changed on the Rust side.)
                var x = 0.0, y = 0.0
                for k in 0..<3 {
                    let at = Int(onAt[i * 3 + k])
                    let v = at < now.count ? now[at] : .zero
                    x += Double(v.x) * Double(onShare[i * 3 + k])
                    y += Double(v.y) * Double(onShare[i * 3 + k])
                }
                to[i * 3] = Float(x)
                to[i * 3 + 1] = Float(y)
                to[i * 3 + 2] = rest[i * 3 + 2]
            }
            if !awake {
                // The layer's picture without the cloth, and the cloth where the layer has it now.
                if worn[host] != nil { return }
                sim.reset(to)
                worn[host] = piece.id
                awake = true
                calm = 0
            }
            // (The body lies at the hanging shoulder's depth: the cloth's own are from there.)
            let z = arm.s.z
            func lower(_ q: V3) -> V3 { V3(q.x, q.y, q.z - z) }
            fore = (lower(e), lower(w))
            // (Hanging, the forearm's top is drawn under it; away, only what is clear of the whole sleeve is over it.)
            clear = arm.fore * Arm3D.clothOff * clamp(active, 0, 1)
            // (The upper arm alone carries it: the forearm comes out from under it, and what of it hangs past the elbow
            // hangs free.)
            sim.step(to, [ClothLimb(a: lower(s), b: lower(e), r: arm.upper * Arm3D.clothOff, worn: true)], active: active, dt: dt)
            if active > 1e-3 {
                calm = 0
                return
            }
            calm += dt
            let still = smoothstep(Arm3D.clothStill / 3, Arm3D.clothStill, calm)
            sim.settle(to, still)
            if still >= 1 { sleep(&worn) }
        }

        private mutating func sleep(_ worn: inout [Int: UInt64]) {
            if worn[host] == piece.id { worn[host] = nil }
            awake = false
        }

        /// `drawn`: the cloth to draw this frame: what of it lies under the forearm (nearer the body than the forearm's
        /// middle there), and what over it.
        func drawn() -> ClothDraw {
            let x = sim.x
            let xy = (0..<count).map { SIMD2(x[$0 * 3], x[$0 * 3 + 1]) }
            var under: [UInt32] = [], front: [UInt32] = []
            for t in stride(from: 0, to: idx.count - 2, by: 3) {
                let a = Int(idx[t]) * 3, b = Int(idx[t + 1]) * 3, c = Int(idx[t + 2]) * 3
                func mean(_ k: Int) -> Double { (Double(x[a + k]) + Double(x[b + k]) + Double(x[c + k])) / 3 }
                let onTop: Bool
                if let (fa, fb) = fore {
                    onTop = mean(2) >= clear + Arm3D.limbDepth(mean(0), mean(1), fa, fb)
                } else {
                    onTop = true
                }
                if onTop { front.append(contentsOf: idx[t..<t + 3]) } else { under.append(contentsOf: idx[t..<t + 3]) }
            }
            return ClothDraw(host: host, over: over, xy: xy, uv: uv, under: under, front: front, piece: piece, pieceUV: pieceUV)
        }
    }

    /// `limbDepth`: how deep the limb a–b's middle lies where it passes nearest (x, y).
    fileprivate static func limbDepth(_ x: Double, _ y: Double, _ a: V3, _ b: V3) -> Double {
        let dx = b.x - a.x, dy = b.y - a.y
        let l = dx * dx + dy * dy
        let t = l < 1e-9 ? 0 : clamp(((x - a.x) * dx + (y - a.y) * dy) / l, 0, 1)
        return a.z + (b.z - a.z) * t
    }

    /// `fromLimb`: how far (x, y) is from the limb a–b on the picture.
    fileprivate static func fromLimb(_ x: Double, _ y: Double, _ a: V3, _ b: V3) -> Double {
        let dx = b.x - a.x, dy = b.y - a.y
        let l = dx * dx + dy * dy
        let t = l < 1e-9 ? 0 : clamp(((x - a.x) * dx + (y - a.y) * dy) / l, 0, 1)
        return hypot(x - a.x - dx * t, y - a.y - dy * t)
    }

    /// `onMesh`: each node (`rest`, x y z triples) on a mesh as it rests (`at`): the triangle it lies in, or the one it
    /// lies nearest, and its shares of that one's corners.
    static func onMesh(_ rest: [Float], _ count: Int, _ at: [SIMD2<Float>], _ indices: [UInt32]) -> (at: [UInt32], share: [Float])? {
        let tris = indices.count / 3
        // (Float32Array, as the reference keeps them.)
        var inv = [SIMD4<Float>](repeating: .zero, count: tris)
        var ok = [Bool](repeating: false, count: tris)
        func p(_ i: UInt32) -> SIMD2<Float> { Int(i) < at.count ? at[Int(i)] : .zero }
        for t in 0..<tris {
            let a = p(indices[t * 3]), b = p(indices[t * 3 + 1]), c = p(indices[t * 3 + 2])
            let m00 = Double(b.x) - Double(a.x), m01 = Double(c.x) - Double(a.x)
            let m10 = Double(b.y) - Double(a.y), m11 = Double(c.y) - Double(a.y)
            let det = m00 * m11 - m01 * m10
            if abs(det) < 1e-9 { continue }
            ok[t] = true
            inv[t] = SIMD4(Float(m11 / det), Float(-m01 / det), Float(-m10 / det), Float(m00 / det))
        }
        var outAt = [UInt32](repeating: 0, count: count * 3)
        var share = [Float](repeating: 0, count: count * 3)
        for i in 0..<count {
            let x = Double(rest[i * 3]), y = Double(rest[i * 3 + 1])
            var best: Int?, bestIn = -Double.infinity, b1 = 0.0, b2 = 0.0
            for t in 0..<tris {
                if !ok[t] { continue }
                let a = p(indices[t * 3])
                let px = x - Double(a.x), py = y - Double(a.y)
                let m = inv[t]
                let u = Double(m[0]) * px + Double(m[1]) * py
                let v = Double(m[2]) * px + Double(m[3]) * py
                let inside = fmin(fmin(u, v), 1 - u - v)
                if inside <= bestIn { continue }
                (bestIn, best, b1, b2) = (inside, t, u, v)
                if inside >= 0 { break }
            }
            guard let t = best else { return nil }
            outAt.replaceSubrange(i * 3..<i * 3 + 3, with: indices[t * 3..<t * 3 + 3])
            share.replaceSubrange(i * 3..<i * 3 + 3, with: [Float(1 - b1 - b2), Float(b1), Float(b2)])
        }
        return (outAt, share)
    }
}
