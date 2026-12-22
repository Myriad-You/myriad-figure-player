import Foundation

/// The sleeve's one texture, made on the very mesh it is worn on (`arm3DBake`, `BAKE_FS`; rust/src/arm3d/bake.rs):
/// the portrait where it lies hanging, then the gesture's picture where it lies raised; first come, first kept. The
/// reference draws the mesh in its own (u, v) into a framebuffer and reads it back; here, as in the Rust port, the same
/// triangles are filled on the CPU, at pixel centres, each texel taking its colour from the picture where that
/// picture's pose puts it, as the parity runs' GPU (Metal) draws and samples them: corners on a 256th of a texel,
/// weights between texels of 8 bits, what is sampled to a 16th of a byte, a picture with mipmaps read from the levels its
/// triangle asks for (one a triangle; in a sliver a GPU may choose texel by texel).
extension Arm3D {
    /// `BAKE_W`, `BAKE_H`, `ELBOW_SIZE`.
    static let bakeWidth = 1024, bakeHeight = 2048, elbowSize = 512
    /// How far up the forearm (elbow 0, wrist 1) the elbow's undrawn cloth is taken from, first to last.
    static let elbowFrom = [0.45, 0.3, 0.6]
    /// How far past what is drawn of the elbow (its texels) that cloth comes in.
    private static let elbowReach = 24

    /// What a shader reads of a sampled value, `v` in bytes: 0–1 as a float, to a 16th of a byte. (So a value half way
    /// between two bytes is written as the one its float lies nearer.)
    fileprivate static func read(_ v: Double) -> Double { Double(Float((v * 16 + 0.5).rounded(.down) / 16 / 255)) }

    /// The byte a value 0–1 is written as.
    fileprivate static func byte(_ v: Double) -> UInt8 { asU8(clamp((v * 255).rounded(), 0, 255)) }

    /// A picture to sample: straight RGBA, clamped at its edges, with its mipmaps where the reference's texture has them.
    struct BakeSource: Sendable {
        /// Its levels, its own pixels first.
        let levels: [Level]

        /// One of a picture's levels: RGBA, `width` × `height`.
        struct Level: Sendable {
            var pixels: [UInt8]
            var width: Int, height: Int

            /// `texture(…, uv)` of this level alone, in bytes: bilinear, clamped to the edge.
            func sample(_ u: Double, _ v: Double) -> SIMD4<Double> {
                // (Channel by channel, as the vector sums would go: a debug build is not held up by vector arithmetic.)
                let i = corners(u, v)
                return pixels.withUnsafeBufferPointer { p in SIMD4(Self.mix(p, i, 0), Self.mix(p, i, 1), Self.mix(p, i, 2), Self.mix(p, i, 3)) }
            }

            /// `texture(…, uv).a` of this level alone, in bytes.
            func alpha(_ u: Double, _ v: Double) -> Double {
                let i = corners(u, v)
                return pixels.withUnsafeBufferPointer { Self.mix($0, i, 3) }
            }

            /// The level under it as `generateMipmap` makes it there: this one sampled at its texels' middles (not a
            /// 2 × 2 mean where this one is odd across).
            func under() -> Level {
                let w = Swift.max(width / 2, 1), h = Swift.max(height / 2, 1)
                var out = [UInt8](repeating: 0, count: w * h * 4)
                pixels.withUnsafeBufferPointer { p in
                    for y in 0..<h {
                        for x in 0..<w {
                            let i = corners((Double(x) + 0.5) / Double(w), (Double(y) + 0.5) / Double(h))
                            for c in 0..<4 { out[(y * w + x) * 4 + c] = Arm3D.byte(Arm3D.read(Self.mix(p, i, c))) }
                        }
                    }
                }
                return Level(pixels: out, width: w, height: h)
            }

            /// The four texels around (`u`, `v`) (their first bytes: top left, top right, bottom left, bottom right) and
            /// how far across them it is, in 256ths.
            private func corners(_ u: Double, _ v: Double) -> Corners {
                let x = clamp(u * Double(width) - 0.5, 0, Double(width - 1))
                let y = clamp(v * Double(height) - 0.5, 0, Double(height - 1))
                let x0 = asIndex(x.rounded(.down)), y0 = asIndex(y.rounded(.down))
                let x1 = Swift.min(x0 + 1, width - 1), y1 = Swift.min(y0 + 1, height - 1)
                return Corners(a: (y0 * width + x0) * 4, b: (y0 * width + x1) * 4, c: (y1 * width + x0) * 4, d: (y1 * width + x1) * 4,
                               tx: ((x - Double(x0)) * 256).rounded() / 256, ty: ((y - Double(y0)) * 256).rounded() / 256)
            }

            private struct Corners { var a: Int, b: Int, c: Int, d: Int, tx: Double, ty: Double }

            private static func mix(_ p: UnsafeBufferPointer<UInt8>, _ i: Corners, _ c: Int) -> Double {
                let tx = i.tx, ty = i.ty
                // (Through `Int`: a byte straight to a `Double` is a generic conversion, slow in a debug build.)
                let top = Double(Int(p[i.a + c])) * (1 - tx) + Double(Int(p[i.b + c])) * tx
                let bottom = Double(Int(p[i.c + c])) * (1 - tx) + Double(Int(p[i.d + c])) * tx
                return top * (1 - ty) + bottom * ty
            }
        }

        /// `picture(…, mip)`: its pixels alone (`LINEAR`) or, mipmapped, with every level under them
        /// (`LINEAR_MIPMAP_LINEAR`).
        init(pixels: [UInt8], width: Int, height: Int, mip: Bool = false) {
            var levels = [Level(pixels: pixels, width: width, height: height)]
            while mip, let last = levels.last, last.width > 1 || last.height > 1 { levels.append(last.under()) }
            self.levels = levels
        }

        var width: Int { levels[0].width }
        var height: Int { levels[0].height }

        /// `texture(…, uv)` at the level of detail `lod`, 0–1: between the two levels about it.
        func sample(_ u: Double, _ v: Double, lod: Double) -> SIMD4<Double> {
            let (k, t) = between(lod)
            let near = levels[k].sample(u, v)
            if t == 0 { return SIMD4(Arm3D.read(near[0]), Arm3D.read(near[1]), Arm3D.read(near[2]), Arm3D.read(near[3])) }
            let far = levels[k + 1].sample(u, v)
            func at(_ c: Int) -> Double { Arm3D.read(near[c] * (1 - t) + far[c] * t) }
            return SIMD4(at(0), at(1), at(2), at(3))
        }

        /// `texture(…, uv).a` alone.
        func alpha(_ u: Double, _ v: Double, lod: Double) -> Double {
            let (k, t) = between(lod)
            let near = levels[k].alpha(u, v)
            return t == 0 ? Arm3D.read(near) : Arm3D.read(near * (1 - t) + levels[k + 1].alpha(u, v) * t)
        }

        /// The finer of the two levels about `lod`, and how far it is to the next.
        private func between(_ lod: Double) -> (Int, Double) {
            let lod = lod > 0 ? fmin(lod, Double(levels.count - 1)) : 0
            return (asIndex(lod.rounded(.down)), lod - lod.rounded(.down))
        }
    }

    /// The pictures a portrait's arm is baked from (`tex.whole`, `tex.armMask`, `tex.key` in arm3dArm.ts), each with mipmaps
    /// or without as the reference's texture of it is.
    struct BakePictures: Sendable {
        /// The portrait's arm and all about it; the portrait's arm alone; the gesture's drawing.
        let whole: BakeSource, arm: BakeSource, key: BakeSource

        /// The portrait's two, `w` × `h`, and the gesture's, `kw` × `kh`.
        init(whole: [UInt8], arm: [UInt8], _ w: Int, _ h: Int, key: [UInt8], _ kw: Int, _ kh: Int) {
            self.whole = BakeSource(pixels: whole, width: w, height: h)
            self.arm = BakeSource(pixels: arm, width: w, height: h, mip: true)
            self.key = BakeSource(pixels: key, width: kw, height: kh)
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
        /// The elbow's own pieces': what the others leave undrawn is worn from this one, read this far off where the
        /// sleeve lies in the picture (its pixels).
        var shift: P2?
    }

    /// One baked texture: straight RGBA, and how many texels a picture wrote.
    struct Baked: Sendable { var pixels: [UInt8], width: Int, height: Int, written: Int }

    /// The varyings `BAKE_VS` hands on: where in the picture, how far it faces you, its row.
    struct Vary { var src: P2, face: Double, v: Double }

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
        var cloth = passes.contains { $0.shift != nil } ? out : []
        // As wide as the sleeve is drawn where that is wider than it is modelled.
        var drawn = shape
        if let r = shape.drawnRadius { drawn.radius = r }
        for pass in passes {
            let m = sleeveMesh(drawn, pass.pose, rest: pass.rest, px: px, near: nil)
            let n = m.count
            let shift = pass.shift ?? P2(0, 0)
            let uv: [P2]
            if elbow {
                uv = m.own.map { own in (0..<n).map { P2(own[$0 * 2], own[$0 * 2 + 1]) } } ?? [P2](repeating: .zero, count: n)
            } else {
                uv = (0..<n).map { P2(m.uv[$0 * 2], m.uv[$0 * 2 + 1]) }
            }
            let vary = (0..<n).map { Vary(src: P2((m.pos[$0 * 3] + shift.x) / view.x, (m.pos[$0 * 3 + 1] + shift.y) / view.y), face: m.nrm[$0 * 3 + 2], v: uv[$0].y) }
            // The two tubes only (the elbow's balls and the cuff's end have their own v); or the elbow's pieces by their
            // own.
            let idx = elbow ? Array(m.idx[(m.elbow ?? m.idx.count)...]) : tubeIndices(m)
            // Under the forearm: the upper sleeve; of the elbow's pieces, what goes on past the elbow.
            let overRows = elbow ? (elbowChartPast.0 - 0.01, 10.0) : (-10.0, 0.5)
            if pass.shift == nil {
                lay(&out, w, h, uv: uv, vary: vary, idx: idx, pass, view, overRows)
            } else {
                lay(&cloth, w, h, uv: uv, vary: vary, idx: idx, pass, view, overRows)
            }
        }
        var pixels = out.map(byte)
        var written = 0
        for i in stride(from: 3, to: pixels.count, by: 4) where pixels[i] > 0 { written += 1 }
        // About 11° round the ring in from where a picture saw the sleeve last.
        if !cloth.isEmpty {
            var worn = cloth.map(byte)
            clothFill(&pixels, &worn, w, h, elbowReach)
        } else if elbow {
            spreadFill(&pixels, w, h)
        } else {
            ringFill(&pixels, w, h, w >> 5)
        }
        if !elbow && shape.restCuff != nil { clothCuffMouth(&pixels, w, h) }
        if !elbow, let short = shape.shortSleeve {
            bareBelowSleeve(&pixels, w, h, short, bareElbowRow(short), shape.skin, shape.shade)
        }
        return Baked(pixels: pixels, width: w, height: h, written: written)
    }

    /// One pass: the triangles `idx` drawn at their own (u, v) on `out`, `w` × `h`.
    static func lay(_ out: inout [Double], _ w: Int, _ h: Int, uv: [P2], vary: [Vary], idx: [UInt32], _ pass: BakePass, _ view: P2, _ overRows: (Double, Double)) {
        let pw = Double(pass.src.width), ph = Double(pass.src.height)
        // (Rows as the texture holds them: v = 0 the first.) On a 256th of a texel, as a GPU puts a corner: then which
        // side of an edge a texel's middle lies on is exact, and two triangles that share an edge leave no texel of it to
        // neither.
        func snap(_ v: Double) -> Double { (v * 256).rounded() / 256 }
        func corner(_ k: Int) -> (P2, Vary) {
            let i = Int(idx[k])
            return (P2(snap(uv[i].x * Double(w)), snap(uv[i].y * Double(h))), vary[i])
        }
        for t in stride(from: 0, to: idx.count, by: 3) {
            let a = corner(t), b = corner(t + 1), c = corner(t + 2)
            // How many of the picture's pixels a texel steps over, along the row and down: its level.
            let (dx, dy) = slopes(a, b, c)
            let along = hypot(dx.x / pass.rect[2] * pw, dx.y / pass.rect[3] * ph)
            let down = hypot(dy.x / pass.rect[2] * pw, dy.y / pass.rect[3] * ph)
            let lod = log2(fmax(along, down))
            fill(&out, w, h, a, b, c) { fragment($0, pass, view, overRows, lod) }
        }
    }

    /// `dFdx` and `dFdy` of where in the picture a triangle's texels are.
    fileprivate static func slopes(_ ta: (P2, Vary), _ tb: (P2, Vary), _ tc: (P2, Vary)) -> (P2, P2) {
        let (a, va) = ta, (b, vb) = tb, (c, vc) = tc
        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
        let px = vb.src.x - va.src.x, py = vb.src.y - va.src.y, qx = vc.src.x - va.src.x, qy = vc.src.y - va.src.y
        return (P2((px * (c.y - a.y) - qx * (b.y - a.y)) / area, (py * (c.y - a.y) - qy * (b.y - a.y)) / area),
                P2((qx * (b.x - a.x) - px * (c.x - a.x)) / area, (qy * (b.x - a.x) - py * (c.x - a.x)) / area))
    }

    /// `BAKE_FS` at one texel: the picture's colour at the level of detail `lod`, or none.
    fileprivate static func fragment(_ at: Vary, _ pass: BakePass, _ view: P2, _ overRows: (Double, Double), _ lod: Double) -> SIMD3<Double>? {
        if let over = pass.over, over.r > 0, at.v >= overRows.0, at.v < overRows.1 {
            let p = P2(at.src.x * view.x - over.from.x, at.src.y * view.y - over.from.y)
            let d = P2(over.to.x - over.from.x, over.to.y - over.from.y)
            let t = clamp((p.x * d.x + p.y * d.y) / fmax(d.x * d.x + d.y * d.y, 1e-6), 0, 1)
            if hypot(p.x - d.x * t, p.y - d.y * t) < over.r { return nil }
        }
        let s = P2((at.src.x - pass.rect[0]) / pass.rect[2], (at.src.y - pass.rect[1]) / pass.rect[3])
        let inside = s.x >= 0 && s.x <= 1 && s.y >= 0 && s.y <= 1 && at.src.x >= 0 && at.src.x <= 1 && at.src.y >= 0 && at.src.y <= 1
        let q = pass.src.sample(s.x, s.y, lod: lod)
        var drew = at.v < pass.maskFrom || q[3] >= 0.5
        if pass.inset > 0 {
            let d = P2(pass.inset / (view.x * pass.rect[2]), pass.inset / (view.y * pass.rect[3]))
            for i in 0..<8 {
                // (0.7853982, as `BAKE_FS` writes it.)
                let t = Double(i) * (Double.pi / 4)
                let c = cos(t), sn = sin(t)
                let far = pass.src.alpha(s.x + d.x * c, s.y + d.y * sn, lod: lod) >= 0.5
                let halfway = pass.src.alpha(s.x + 0.5 * d.x * c, s.y + 0.5 * d.y * sn, lod: lod) >= 0.5
                drew = drew && far && halfway
            }
        }
        if at.face < pass.minFace || !drew || !inside || at.v > pass.vmax { return nil }
        return SIMD3(q[0], q[1], q[2])
    }

    /// Fills a triangle (pixel positions and varyings) at pixel centres, as a GPU covers one, blending what `shade` gives as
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
                let w2 = ((a.x - p.x) * (b.y - p.y) - (a.y - p.y) * (b.x - p.x)) / area
                if w0 < 0 || w1 < 0 || w2 < 0 { continue }
                // Its middle on an edge, a texel is the triangle's whose top or left edge that is.
                func owns(_ from: P2, _ to: P2) -> Bool {
                    let dx = (to.x - from.x) * area, dy = (to.y - from.y) * area
                    return dy < 0 || (dy == 0 && dx > 0)
                }
                if (w0 == 0 && !owns(b, c)) || (w1 == 0 && !owns(c, a)) || (w2 == 0 && !owns(a, b)) { continue }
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
