import Foundation

/// A standing figure's cloth that lies on her upper arm without being the arm's (a cape off the shoulder), as a piece of
/// its own (`arm3dCloth.ts`; rust/src/arm3d/cloth.rs): cut out of the layer that draws it, hung from where it was cut, and
/// moved as cloth is, by its weight and the arm under it.
///
/// Its nodes are kept in `Float` as the reference's `Float32Array` keeps them, worked in `Double` between.
extension Arm3D {
    /// `DRAWN`: a pixel this opaque is drawn.
    fileprivate static let clothDrawn: UInt8 = 16
    /// `ABOVE`, `BELOW`, `WHOLE`: the cut reaches this far above the shoulder and below the elbow (shares of the upper
    /// arm); a cloth ending of itself before `WHOLE` is cut whole.
    fileprivate static let clothAbove = -0.25, clothBelow = 1.6, clothWhole = 2.6
    /// `INWARD`: this far toward her body from the arm's axis (shares of its radius) is her body's.
    fileprivate static let clothInward = 0.9
    /// `OVERLAP`: the piece's picture goes on this many pixels past the cut.
    fileprivate static let clothOverlap = 3

    /// `Arm3DClothCut`: per pixel of the layer, 1 the cloth, 2 the layer's own just past the cut, 3 the cloth's soft rim,
    /// 0 not the piece's; 1 on the cloth's pixels touching what they were cut from; and the box its pixels lie in.
    struct ClothCut: Equatable, Sendable {
        var piece: [UInt8]
        var seam: [UInt8]
        var x0: Int, y0: Int, x1: Int, y1: Int
    }

    /// `cutArm3DCloth`: the cloth in a layer's picture (`rgba`, `width` × `height`) lying on the outer half of the upper
    /// arm from `s` to `e` (layer pixels), `radius` thick, on the picture's side `side`; none where none lies.
    static func cutCloth(_ rgba: [UInt8], _ width: Int, _ height: Int, _ s: P2, _ e: P2, _ radius: Double, _ side: Double) -> ClothCut? {
        let dx = e.x - s.x, dy = e.y - s.y
        let length = hypot(dx, dy)
        if length < 4 || radius < 2 { return nil }
        let ux = dx / length, uy = dy / length
        func next(_ p: Int, _ k: Int) -> Int? {
            let x = p % width
            switch k {
            case 0: return x > 0 ? p - 1 : nil
            case 1: return x < width - 1 ? p + 1 : nil
            case 2: return p >= width ? p - width : nil
            default: return p < width * (height - 1) ? p + width : nil
            }
        }
        let x0 = asIndex(fmax((fmin(s.x, e.x) - radius).rounded(.down), 0))
        let x1 = asIndex(fmax(fmin(Double(width), (fmax(s.x, e.x) + radius).rounded(.up) + 1), 0))
        let y0 = asIndex(fmax((fmin(s.y, e.y) - radius).rounded(.down), 0))
        let y1 = asIndex(fmax(fmin(Double(height), (fmax(s.y, e.y) + radius).rounded(.up) + 1), 0))
        let inward = -clothInward * radius
        // All that is drawn joined to the cloth's sure place, down to `below`; whether it ended short.
        func flood(_ below: Double) -> (piece: [UInt8], seeds: Int, ended: Bool) {
            var piece = [UInt8](repeating: 0, count: width * height)
            var ended = true
            func may(_ p: Int) -> UInt8 {
                if rgba[p * 4 + 3] < clothDrawn { return 0 }
                let x = Double(p % width) - s.x
                let y = Double(p / width) - s.y
                let t = (x * ux + y * uy) / length
                let out = side * (uy * x - ux * y)
                if t >= below && out > inward { ended = false }
                if t <= clothAbove || t >= below || out <= inward { return 0 }
                return t > 0.2 && t < 0.6 && out > 0 && out < radius ? 2 : 1
            }
            var stack: [Int] = []
            var seeds = 0
            for y in y0..<Swift.max(y0, y1) {
                for x in x0..<Swift.max(x0, x1) {
                    let p = y * width + x
                    if may(p) != 2 { continue }
                    piece[p] = 1
                    stack.append(p)
                    seeds += 1
                }
            }
            ended = true
            while let p = stack.popLast() {
                for k in 0..<4 {
                    guard let q = next(p, k) else { continue }
                    if piece[q] != 0 || may(q) == 0 { continue }
                    piece[q] = 1
                    stack.append(q)
                }
            }
            return (piece, seeds, ended)
        }
        let whole = flood(clothWhole)
        var piece = whole.piece
        // Cloth on a good part of it, not the edge of a coat beside the arm.
        if Double(whole.seeds) < 0.25 * 0.4 * length * radius { return nil }
        if !whole.ended { piece = flood(clothBelow).piece }
        // Past the cut: what is drawn there is the layer's still; what is not, the cloth's soft rim.
        var seam = [UInt8](repeating: 0, count: width * height)
        var front = piece.indices.filter { piece[$0] == 1 }
        for _ in 0..<clothOverlap {
            var grown: [Int] = []
            for p in front {
                for k in 0..<4 {
                    guard let q = next(p, k) else { continue }
                    if piece[q] != 0 { continue }
                    let drawn = rgba[q * 4 + 3] >= clothDrawn
                    if drawn && piece[p] == 1 { seam[p] = 1 }
                    // A soft rim does not lead on into another thing drawn beside the cloth.
                    if drawn && piece[p] == 3 { continue }
                    piece[q] = drawn ? 2 : 3
                    grown.append(q)
                }
            }
            front = grown
        }
        var bx0 = width, by0 = height, bx1 = 0, by1 = 0
        for (p, v) in piece.enumerated() where v != 0 {
            let x = p % width, y = p / width
            bx0 = Swift.min(bx0, x)
            bx1 = Swift.max(bx1, x + 1)
            by0 = Swift.min(by0, y)
            by1 = Swift.max(by1, y + 1)
        }
        return ClothCut(piece: piece, seam: seam, x0: bx0, y0: by0, x1: bx1, y1: by1)
    }

    /// `Arm3DClothMesh`: nodes in the layer's pixels, triangles, each node's distance from the seam in grid cells, pairs
    /// kept apart as they rest (the first `near` along the grid and across its cells, the rest every other one along it).
    struct ClothMesh: Equatable, Sendable {
        var pos: [Float]
        var idx: [UInt16]
        var fromSeam: [Float]
        var links: [UInt32]
        var near: Int
    }

    /// `arm3DClothMesh`: a grid of `spacing` over the piece, the cells holding any of it; none for one too small or too
    /// large to be a cloth.
    static func clothMesh(_ cut: ClothCut, _ width: Int, _ spacing: Double) -> ClothMesh? {
        let nx = asIndex(((Double(cut.x1) - Double(cut.x0)) / spacing).rounded(.up))
        let ny = asIndex(((Double(cut.y1) - Double(cut.y0)) / spacing).rounded(.up))
        if nx < 2 || ny < 2 { return nil }
        var cells = [UInt8](repeating: 0, count: nx * ny)
        var seams: [Double] = []
        for y in cut.y0..<Swift.max(cut.y0, cut.y1) {
            for x in cut.x0..<Swift.max(cut.x0, cut.x1) {
                let p = y * width + x
                if cut.piece[p] == 0 { continue }
                let row = asIndex((Double(y - cut.y0) / spacing).rounded(.down))
                let column = asIndex((Double(x - cut.x0) / spacing).rounded(.down))
                cells[row * nx + column] = 1
                if cut.seam[p] != 0 { seams.append(Double(x)); seams.append(Double(y)) }
            }
        }
        var node = [Int](repeating: -1, count: (nx + 1) * (ny + 1))
        var pos: [Double] = []
        func at(_ i: Int, _ j: Int) -> UInt32 {
            let k = j * (nx + 1) + i
            if node[k] < 0 {
                node[k] = pos.count / 2
                pos.append(Double(cut.x0) + Double(i) * spacing)
                pos.append(Double(cut.y0) + Double(j) * spacing)
            }
            return UInt32(node[k])
        }
        var idx: [UInt32] = []
        var seen = Set<UInt64>()
        var links: [UInt32] = []
        func link(_ a: UInt32, _ b: UInt32) {
            let key = UInt64(Swift.min(a, b)) * 65536 + UInt64(Swift.max(a, b))
            if seen.insert(key).inserted { links.append(a); links.append(b) }
        }
        for j in 0..<ny {
            for i in 0..<nx {
                if cells[j * nx + i] == 0 { continue }
                let a = at(i, j), b = at(i + 1, j), c = at(i, j + 1), d = at(i + 1, j + 1)
                idx.append(contentsOf: [a, b, c, b, d, c])
                for (p, q) in [(a, b), (a, c), (b, d), (c, d), (a, d), (b, c)] { link(p, q) }
            }
        }
        let count = pos.count / 2
        if !(9...65535).contains(count) { return nil }
        let near = links.count / 2
        func has(_ i: Int, _ j: Int) -> Int { i <= nx && j <= ny ? node[j * (nx + 1) + i] : -1 }
        for j in 0...ny {
            for i in 0...nx {
                let a = has(i, j)
                if a < 0 { continue }
                if has(i + 1, j) >= 0 && has(i + 2, j) >= 0 { link(UInt32(a), UInt32(has(i + 2, j))) }
                if has(i, j + 1) >= 0 && has(i, j + 2) >= 0 { link(UInt32(a), UInt32(has(i, j + 2))) }
            }
        }
        var fromSeam = [Float](repeating: 0, count: count)
        for k in 0..<count {
            var least = Double.infinity
            for q in stride(from: 0, to: seams.count - 1, by: 2) {
                let ddx = seams[q] - pos[k * 2], ddy = seams[q + 1] - pos[k * 2 + 1]
                least = fmin(least, ddx * ddx + ddy * ddy)
            }
            fromSeam[k] = Float(least.squareRoot() / spacing)
        }
        return ClothMesh(pos: pos.map { Float($0) }, idx: idx.map { UInt16(truncatingIfNeeded: $0) }, fromSeam: fromSeam, links: links, near: near)
    }

    /// `arm3DClothOver`: how far toward you cloth lies at `d` from a limb's axis as it hangs over it.
    static func clothOver(_ d: Double, _ r: Double) -> Double {
        let k = d / (2 * r)
        if k >= 1 { return 0 }
        let q = 1 - k * k
        return r * (q * q)
    }

    /// `Arm3DClothLimb`: a limb the cloth lies on, round, from `a` to `b`; `worn` over it.
    struct ClothLimb: Equatable, Sendable {
        var a: V3
        var b: V3
        var r: Double
        var worn: Bool
    }

    /// `STEP`, `MOST_STEPS`, `ROUNDS`, `STIFF`, `FLAT`, `FALL`, `AIR`, `SAIL`, `RUB`, `BACK`, `REACH`.
    fileprivate static let clothStep = 1.0 / 240.0
    fileprivate static let clothMostSteps = 12, clothRounds = 8
    fileprivate static let clothStiff = 0.9, clothFlat = 0.6, clothFall = 33.0, clothAir = 0.9, clothSail = 9.0, clothRub = 0.6
    fileprivate static let clothBack = 14.0, clothReach = 1.04

    fileprivate static func clothDist(_ a: [Float], _ i: Int, _ b: [Float], _ j: Int) -> Double {
        let x = Double(a[i * 3]) - Double(b[j * 3])
        let y = Double(a[i * 3 + 1]) - Double(b[j * 3 + 1])
        let z = Double(a[i * 3 + 2]) - Double(b[j * 3 + 2])
        return hypot3(x, y, z)
    }

    /// `along`: how far along the limb the node at `o` lies nearest.
    fileprivate static func clothAlong(_ x: [Float], _ o: Int, _ limb: ClothLimb) -> Double {
        let dx = limb.b.x - limb.a.x, dy = limb.b.y - limb.a.y, dz = limb.b.z - limb.a.z
        let l = dx * dx + dy * dy + dz * dz
        if l < 1e-9 { return 0 }
        let px = (Double(x[o]) - limb.a.x) * dx
        let py = (Double(x[o + 1]) - limb.a.y) * dy
        let pz = (Double(x[o + 2]) - limb.a.z) * dz
        return clamp((px + py + pz) / l, 0, 1)
    }

    /// `Arm3DClothSim`: the cloth's nodes as weights joined at their drawn distances.
    struct ClothSim: Equatable, Sendable {
        /// Where the nodes are (x, y, z triples; z toward you).
        private(set) var x: [Float]
        private var was: [Float]
        private var held: [Float]
        private let long: [Float]
        private let tether: [Int]
        private let tetherLong: [Float]
        private var limbs: [ClothLimb]?
        private var blown: [Float]
        private let pin: [Float]
        private let links: [UInt32]
        private let near: Int
        private let unit: Double
        private let faces: [UInt32]

        /// `rest`: the nodes as drawn; `pin`: how fixed each is; `links`, `near` as the mesh gives them; `unit`: the
        /// upper arm's length; `faces`: its triangles.
        init(rest: [Float], pin: [Float], links: [UInt32], near: Int, unit: Double, faces: [UInt32]) {
            long = (0..<links.count / 2).map { k in Float(clothDist(rest, Int(links[k * 2]), rest, Int(links[k * 2 + 1]))) }
            let count = pin.count
            var tether = [Int](repeating: -1, count: count)
            var tetherLong = [Float](repeating: 0, count: count)
            for i in 0..<count {
                if pin[i] >= 1 { continue }
                var least = Double.infinity
                for j in 0..<count {
                    if pin[j] < 1 { continue }
                    let d = clothDist(rest, i, rest, j)
                    if d < least {
                        least = d
                        tether[i] = j
                    }
                }
                tetherLong[i] = Float(least * clothReach)
            }
            x = rest
            was = rest
            held = rest
            self.tether = tether
            self.tetherLong = tetherLong
            limbs = nil
            blown = [Float](repeating: 0, count: rest.count / 3 * 4)
            self.pin = pin
            self.links = links
            self.near = near
            self.unit = unit
            self.faces = faces
        }

        /// `reset`: at rest where it is told, nothing of an earlier motion in it.
        mutating func reset(_ to: [Float]) {
            x = to
            was = to
            held = to
            limbs = nil
        }

        /// `step`: `dt` on, the nodes wanted at `to`, the limbs lying as `limbs`; `active`, how far the arm is from
        /// hanging (0: back to where it was drawn; 1: its own).
        mutating func step(_ to: [Float], _ limbs: [ClothLimb], active: Double, dt: Double) {
            if dt.isNaN || dt <= 0 { return }
            let count = pin.count
            let steps = Swift.min(Swift.max(asIndex((dt / clothStep - 1e-6).rounded(.up)), 1), clothMostSteps)
            let h = dt / Double(steps)
            let from: [ClothLimb] = self.limbs.flatMap { $0.count == limbs.count ? $0 : nil } ?? limbs
            let fall = clothFall * unit * active * h * h
            let air = exp(-clothAir * h)
            let back = 1 - exp(-(1 - active) * clothBack * h)
            let sail = 1 - exp(-clothSail * h)
            var now = limbs.map { ClothLimb(a: .zero, b: .zero, r: $0.r, worn: $0.worn) }
            var before = limbs.map { ClothLimb(a: .zero, b: .zero, r: $0.r, worn: false) }
            // (A `Float32Array(3)` on the reference: each part rounded as it is stored.)
            var want = [Float](repeating: 0, count: 3)
            for s in 1...steps {
                let f = Double(s) / Double(steps)
                for k in limbs.indices {
                    for c in 0..<3 {
                        before[k].a[c] = from[k].a[c] + (limbs[k].a[c] - from[k].a[c]) * Double(s - 1) / Double(steps)
                        before[k].b[c] = from[k].b[c] + (limbs[k].b[c] - from[k].b[c]) * Double(s - 1) / Double(steps)
                        now[k].a[c] = from[k].a[c] + (limbs[k].a[c] - from[k].a[c]) * f
                        now[k].b[c] = from[k].b[c] + (limbs[k].b[c] - from[k].b[c]) * f
                    }
                }
                self.sail(sail)
                for i in 0..<count {
                    let o = i * 3
                    if pin[i] >= 1 {
                        for c in 0..<3 {
                            was[o + c] = x[o + c]
                            x[o + c] = Float(Double(held[o + c]) + (Double(to[o + c]) - Double(held[o + c])) * f)
                        }
                        continue
                    }
                    for c in 0..<3 {
                        let v = (Double(x[o + c]) - Double(was[o + c])) * air
                        was[o + c] = x[o + c]
                        x[o + c] = Float(Double(x[o + c]) + v)
                    }
                    x[o + 1] = Float(Double(x[o + 1]) + fall)
                }
                for _ in 0..<clothRounds {
                    for k in long.indices {
                        let a = Int(links[k * 2]), b = Int(links[k * 2 + 1])
                        let wa = 1 - Double(pin[a]), wb = 1 - Double(pin[b])
                        if wa + wb <= 0 { continue }
                        let ax = a * 3, bx = b * 3
                        let dx = Double(x[bx]) - Double(x[ax])
                        let dy = Double(x[bx + 1]) - Double(x[ax + 1])
                        let dz = Double(x[bx + 2]) - Double(x[ax + 2])
                        let d = hypot3(dx, dy, dz)
                        if d < 1e-6 { continue }
                        let by = (k < near ? clothStiff : clothFlat) * (d - Double(long[k])) / d / (wa + wb)
                        x[ax] = Float(Double(x[ax]) + dx * by * wa)
                        x[ax + 1] = Float(Double(x[ax + 1]) + dy * by * wa)
                        x[ax + 2] = Float(Double(x[ax + 2]) + dz * by * wa)
                        x[bx] = Float(Double(x[bx]) - dx * by * wb)
                        x[bx + 1] = Float(Double(x[bx + 1]) - dy * by * wb)
                        x[bx + 2] = Float(Double(x[bx + 2]) - dz * by * wb)
                    }
                    for i in 0..<count {
                        let j = tether[i]
                        if j < 0 { continue }
                        let d = clothDist(x, i, x, j)
                        let most = Double(tetherLong[i])
                        if d <= most { continue }
                        for c in 0..<3 {
                            x[i * 3 + c] = Float(Double(x[j * 3 + c]) + (Double(x[i * 3 + c]) - Double(x[j * 3 + c])) * most / d)
                        }
                    }
                    for i in 0..<count {
                        if pin[i] >= 1 { continue }
                        let o = i * 3
                        for (k, limb) in now.enumerated() {
                            let u = clothAlong(x, o, limb)
                            var nx = Double(x[o]) - (limb.a.x + (limb.b.x - limb.a.x) * u)
                            var ny = Double(x[o + 1]) - (limb.a.y + (limb.b.y - limb.a.y) * u)
                            var nz = Double(x[o + 2]) - (limb.a.z + (limb.b.z - limb.a.z) * u)
                            // (Worn over it, what got behind it is brought round to the front.)
                            if limb.worn && nz < 0 && hypot(nx, ny) < limb.r { nz = -nz }
                            let d = hypot3(nx, ny, nz)
                            if d >= limb.r { continue }
                            if d < 1e-6 {
                                (nx, ny, nz) = (0, 0, 1)
                            } else {
                                (nx, ny, nz) = (nx / d, ny / d, nz / d)
                            }
                            let cx = limb.a.x + (limb.b.x - limb.a.x) * u
                            let cy = limb.a.y + (limb.b.y - limb.a.y) * u
                            let cz = limb.a.z + (limb.b.z - limb.a.z) * u
                            x[o] = Float(cx + nx * limb.r)
                            x[o + 1] = Float(cy + ny * limb.r)
                            x[o + 2] = Float(cz + nz * limb.r)
                            // It goes with the limb it lies on, less what slides.
                            let old = before[k]
                            for c in 0..<3 {
                                let here = limb.a[c] + (limb.b[c] - limb.a[c]) * u
                                let there = old.a[c] + (old.b[c] - old.a[c]) * u
                                let moved = here - there
                                want[c] = Float(Double(x[o + c]) - Double(was[o + c]) - moved)
                            }
                            let w0 = Double(want[0]), w1 = Double(want[1]), w2 = Double(want[2])
                            let slide = w0 * nx + w1 * ny + w2 * nz
                            x[o] = Float(Double(x[o]) - clothRub * (w0 - slide * nx))
                            x[o + 1] = Float(Double(x[o + 1]) - clothRub * (w1 - slide * ny))
                            x[o + 2] = Float(Double(x[o + 2]) - clothRub * (w2 - slide * nz))
                        }
                        // Her body is behind it.
                        if x[o + 2] < 0 { x[o + 2] = 0 }
                    }
                }
                for i in 0..<count {
                    if pin[i] >= 1 { continue }
                    let hold = fmax(Double(pin[i]), back)
                    if hold <= 0 { continue }
                    let o = i * 3
                    for c in 0..<3 {
                        let wanted = Double(held[o + c]) + (Double(to[o + c]) - Double(held[o + c])) * f
                        x[o + c] = Float(Double(x[o + c]) + (wanted - Double(x[o + c])) * hold)
                    }
                }
            }
            held = to
            self.limbs = limbs.map { ClothLimb(a: $0.a, b: $0.b, r: $0.r, worn: false) }
        }

        /// `sail`: the air against each face, `by` of every free node's speed across its faces lost.
        private mutating func sail(_ by: Double) {
            if faces.isEmpty { return }
            for i in blown.indices { blown[i] = 0 }
            for t in stride(from: 0, to: faces.count - 2, by: 3) {
                let ta = Int(faces[t]), tb = Int(faces[t + 1]), tc = Int(faces[t + 2])
                let a = ta * 3, b = tb * 3, c = tc * 3
                func g(_ i: Int) -> Double { Double(x[i]) }
                func w(_ i: Int) -> Double { Double(was[i]) }
                let ux = g(b) - g(a), uy = g(b + 1) - g(a + 1), uz = g(b + 2) - g(a + 2)
                let vx = g(c) - g(a), vy = g(c + 1) - g(a + 1), vz = g(c + 2) - g(a + 2)
                var nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx
                let n = hypot3(nx, ny, nz)
                if n < 1e-9 { continue }
                (nx, ny, nz) = (nx / n, ny / n, nz / n)
                // ((((g(a) − w(a)) + g(b)) − w(b)) + g(c)) − w(c), as written there, per axis.
                func moved(_ k: Int) -> Double {
                    var m = g(a + k) - w(a + k)
                    m = m + g(b + k)
                    m = m - w(b + k)
                    m = m + g(c + k)
                    return m - w(c + k)
                }
                let across = (moved(0) * nx + moved(1) * ny + moved(2) * nz) / 3
                func blow(_ i: Int) {
                    blown[i * 4] = Float(Double(blown[i * 4]) + across * nx)
                    blown[i * 4 + 1] = Float(Double(blown[i * 4 + 1]) + across * ny)
                    blown[i * 4 + 2] = Float(Double(blown[i * 4 + 2]) + across * nz)
                    blown[i * 4 + 3] += 1
                }
                blow(ta)
                blow(tb)
                blow(tc)
            }
            for i in pin.indices {
                let n = Double(blown[i * 4 + 3])
                if pin[i] >= 1 || n == 0 { continue }
                for c in 0..<3 {
                    was[i * 3 + c] = Float(Double(was[i * 3 + c]) + by * Double(blown[i * 4 + c]) / n)
                }
            }
        }

        /// `settle`: brought `by` of the way to `to`.
        mutating func settle(_ to: [Float], _ by: Double) {
            for i in x.indices {
                x[i] = Float(Double(x[i]) + (Double(to[i]) - Double(x[i])) * by)
                was[i] = Float(Double(was[i]) + (Double(to[i]) - Double(was[i])) * by)
            }
        }

        /// `off`: the furthest any node is from `to`.
        func off(_ to: [Float]) -> Double {
            var most = 0.0
            for i in pin.indices { most = fmax(most, clothDist(x, i, to, i)) }
            return most
        }
    }

    /// `arm3DClothPin`: how fixed a node is: all the way at the shoulder and at the seam.
    static func clothPin(_ t: Double, _ fromSeam: Double) -> Double {
        fmax(1 - smoothstep(0.02, 0.2, t), 1 - smoothstep(1, 2.5, fromSeam))
    }
}
