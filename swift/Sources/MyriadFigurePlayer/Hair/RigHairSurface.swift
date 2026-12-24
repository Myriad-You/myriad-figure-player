import Foundation

/// Current-pose weighted position projection from hairSurface.ts, including Float32 writes.
public struct RigHairSurface: Sendable {
    public let mobility: [Float], indices: [UInt16], edges: [UInt16]
    public private(set) var base, candidate: [SIMD2<Float>]
    public private(set) var maxEdgeLengths: [Float]
    let between: Between?
    /// Drawn vertices the swing is not worked out at, where the hair is drawn in finer cells than it swings by, and the
    /// triangle of ones it is, that each lies in (hairSurface.ts `HairBetween`).
    struct Between: Sendable {
        /// Per vertex of the layer, whether it is one of these.
        private(set) var isOne: [Bool]
        /// Each with its corners, and how much of each corner's swing it takes, in parts of `cells`.
        private(set) var carried: [(at: Int, corners: SIMD3<Int>, parts: SIMD3<Double>)] = []
        /// The triangles of the cells the hair swings by, on the grid's own vertices.
        private(set) var indices: [UInt16] = []
        let cells: Double
        /// `hairSwingCells`: a grid of `cols` by `rows` that draws each cell its hair swings by as `cells` by `cells`. A
        /// swung cell's two triangles are split as those drawn in it are, so that hair which only swings is drawn as it
        /// would be with no more than these.
        init(cols: Int, rows: Int, cells n: Int) {
            let across = cols + 1
            cells = Double(n); isOne = .init(repeating: false,count: across * (rows + 1))
            for row in stride(from: 0,to: rows,by: n) { for col in stride(from: 0,to: cols,by: n) {
                let a = row * across + col, b = a + n, c = a + n * across
                indices += [a,b,c,b,c + n,c].map(UInt16.init)
            } }
            for row in 0...rows { for col in 0...cols where row % n != 0 || col % n != 0 {
                let left = min(col - col % n,cols - n), top = min(row - row % n,rows - n), u = col - left, v = row - top
                let a = top * across + left, b = a + n, c = a + n * across
                let corners: SIMD3<Int>, parts: SIMD3<Int>
                if u + v <= n { corners = SIMD3(a,b,c); parts = SIMD3(n - u - v,u,v) } else { corners = SIMD3(b,c + n,c); parts = SIMD3(n - v,u + v - n,n - u) }
                isOne[row * across + col] = true
                carried.append((row * across + col,corners,SIMD3(Double(parts.x),Double(parts.y),Double(parts.z))))
            } }
        }
        /// `carryHairBetween`: carries them by how far those about them swung, from where they are this frame.
        func carry(_ candidate: inout [SIMD2<Float>], from base: [SIMD2<Float>]) {
            func d(_ p: SIMD2<Float>) -> SIMD2<Double> { SIMD2(Double(p.x),Double(p.y)) }
            for one in carried {
                let a: SIMD2<Double> = (d(candidate[one.corners.x]) - d(base[one.corners.x])) * one.parts.x
                let b: SIMD2<Double> = (d(candidate[one.corners.y]) - d(base[one.corners.y])) * one.parts.y
                let c: SIMD2<Double> = (d(candidate[one.corners.z]) - d(base[one.corners.z])) * one.parts.z
                let to: SIMD2<Double> = d(base[one.at]) + (a + b + c) / cells
                candidate[one.at] = SIMD2(Float(to.x),Float(to.y))
            }
        }
    }
    /// The surface of `mesh`'s hair, by the cells it swings by.
    init(mesh: RigLayerMesh, along: [Float], pins: [Float]?) throws {
        let between = mesh.swingCells > 1 ? Between(cols: mesh.cols,rows: mesh.rows,cells: mesh.swingCells) : nil
        try self.init(rest: mesh.rest,indices: between?.indices ?? mesh.indices,along: along,pins: pins,between: between)
    }
    public init(rest: [SIMD2<Float>], indices: [UInt16], along: [Float], pins: [Float]?) throws {
        try self.init(rest: rest,indices: indices,along: along,pins: pins,between: nil)
    }
    private init(rest: [SIMD2<Float>], indices: [UInt16], along: [Float], pins: [Float]?, between: Between?) throws {
        _ = try RigAttachmentMesh(rest: rest,indices: indices)
        guard along.count == rest.count, along.allSatisfy({ $0.isFinite && $0 >= 0 && $0 <= 1 }), pins.map({ $0.count == rest.count && $0.allSatisfy({ $0.isFinite && $0 >= 0 && $0 <= 1 }) }) ?? true else { throw FigureError.invalid(String(localized: "rigAsset.error.hairSurfaceWeights", defaultValue: "头发表面权重无效")) }
        var seen = Set<Int>(), edges = [UInt16]()
        for t in stride(from: 0,to: indices.count,by: 3) { for k in 0..<3 {
            let a = min(indices[t + k],indices[t + (k + 1) % 3]), b = max(indices[t + k],indices[t + (k + 1) % 3]), key = Int(a) * 65536 + Int(b)
            if a != b && seen.insert(key).inserted { edges += [a,b] }
        } }
        self.between = between; self.indices = indices; self.edges = edges; base = rest; candidate = rest
        mobility = along.enumerated().map { Float(Double($0.element) * (1 - Double(pins?[$0.offset] ?? 0))) }
        maxEdgeLengths = .init(repeating: 0,count: edges.count / 2)
    }
    @discardableResult public mutating func constrain(base: [SIMD2<Float>], candidate: [SIMD2<Float>]) throws -> [SIMD2<Float>] {
        guard base.count == self.base.count, candidate.count == base.count, base.allSatisfy({ $0.x.isFinite && $0.y.isFinite }), candidate.allSatisfy({ $0.x.isFinite && $0.y.isFinite }) else { throw FigureError.invalid(String(localized: "rigAsset.error.hairSurfaceCoordinates", defaultValue: "头发表面坐标无效")) }
        self.base = base; self.candidate = candidate
        func d(_ p: SIMD2<Float>) -> SIMD2<Double> { SIMD2(Double(p.x),Double(p.y)) }
        func area(_ p: [SIMD2<Float>], _ a: Int, _ b: Int, _ c: Int) -> Double { let a = d(p[a]), b = d(p[b]), c = d(p[c]); return (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x) }
        for e in stride(from: 0,to: edges.count,by: 2) { let a = d(base[Int(edges[e])]), b = d(base[Int(edges[e + 1])]); maxEdgeLengths[e / 2] = Float(hypot(b.x - a.x,b.y - a.y) * 1.25) }
        openTurnedCells()
        for pass in 0..<64 {
            var corrected = false
            for n in stride(from: 0,to: pass < 32 ? edges.count : 0,by: 2) {
                let e = pass % 2 == 1 ? edges.count - 2 - n : n, a = Int(edges[e]), b = Int(edges[e + 1])
                let delta = d(self.candidate[b]) - d(self.candidate[a]), squared = delta.x * delta.x + delta.y * delta.y
                let maximum = Double(maxEdgeLengths[e / 2]), wa = Double(mobility[a]), wb = Double(mobility[b])
                if maximum < 1e-6 || squared <= maximum * maximum * 1.00002 || wa + wb <= 1e-12 { continue }
                let length = sqrt(squared), scale = (length - maximum) / (length * (wa + wb))
                self.candidate[a].x = Float(Double(self.candidate[a].x) + delta.x * scale * wa)
                self.candidate[a].y = Float(Double(self.candidate[a].y) + delta.y * scale * wa)
                self.candidate[b].x = Float(Double(self.candidate[b].x) - delta.x * scale * wb)
                self.candidate[b].y = Float(Double(self.candidate[b].y) - delta.y * scale * wb)
                corrected = true
            }
            for n in stride(from: 0,to: indices.count,by: 3) {
                let t = pass % 2 == 1 ? indices.count - 3 - n : n, a = Int(indices[t]), b = Int(indices[t + 1]), c = Int(indices[t + 2])
                let reference = area(base,a,b,c)
                if reference <= 1e-6 { continue }
                let deficit = reference * 0.2 - area(self.candidate,a,b,c)
                if deficit <= reference * 1e-5 { continue }
                let pa = d(self.candidate[a]), pb = d(self.candidate[b]), pc = d(self.candidate[c])
                let ax = pb.y - pc.y, ay = pc.x - pb.x, bx = pc.y - pa.y, by = pa.x - pc.x, cx = pa.y - pb.y, cy = pb.x - pa.x
                let wa = Double(mobility[a]), wb = Double(mobility[b]), wc = Double(mobility[c])
                let denominator = wa * (ax * ax + ay * ay) + wb * (bx * bx + by * by) + wc * (cx * cx + cy * cy)
                if denominator <= 1e-12 { continue }
                let lambda = deficit / denominator
                self.candidate[a].x = Float(Double(self.candidate[a].x) + lambda * wa * ax)
                self.candidate[a].y = Float(Double(self.candidate[a].y) + lambda * wa * ay)
                self.candidate[b].x = Float(Double(self.candidate[b].x) + lambda * wb * bx)
                self.candidate[b].y = Float(Double(self.candidate[b].y) + lambda * wb * by)
                self.candidate[c].x = Float(Double(self.candidate[c].x) + lambda * wc * cx)
                self.candidate[c].y = Float(Double(self.candidate[c].y) + lambda * wc * cy)
                corrected = true
            }
            if !corrected { break }
        }
        between?.carry(&self.candidate,from: base)
        return self.candidate
    }
    /// openTurnedCells (hairSurface.ts): a triangle the swing carried inside out first has its corners' swing drawn together,
    /// about where they swing between them, just as far as it takes to lie flat, so that the projection above never takes one
    /// of two ways to turn it back on a hair's difference; one that is not inside out is left as it is. Not inlined: its
    /// frame is off the stack before the projection runs.
    @inline(never) private mutating func openTurnedCells() {
        func d(_ p: SIMD2<Float>) -> SIMD2<Double> { SIMD2(Double(p.x),Double(p.y)) }
        func cross(_ u: SIMD2<Double>, _ v: SIMD2<Double>) -> Double { u.x * v.y - u.y * v.x }
        for pass in 0..<12 {
            var opened = false
            for n in stride(from: 0,to: indices.count,by: 3) {
                let t = pass % 2 == 1 ? indices.count - 3 - n : n, a = Int(indices[t]), b = Int(indices[t + 1]), c = Int(indices[t + 2])
                let ra = d(base[a]), rb = d(base[b]), rc = d(base[c]), pa = d(candidate[a]), pb = d(candidate[b]), pc = d(candidate[c])
                let reference = cross(rb - ra,rc - ra), now = cross(pb - pa,pc - pa)
                if reference <= 1e-6 || now >= reference * -1e-5 { continue }
                let sa = pa - ra, sb = pb - rb, sc = pc - rc
                // The less a corner may move, the more the others come to it.
                let wa = 1 / max(Double(mobility[a]),1e-6), wb = 1 / max(Double(mobility[b]),1e-6), wc = 1 / max(Double(mobility[c]),1e-6)
                let sum = wa + wb + wc
                let middle = SIMD2((sa.x * wa + sb.x * wb + sc.x * wc) / sum,(sa.y * wa + sb.y * wb + sc.y * wc) / sum)
                // Its area with a share s of the swing between its corners is reference + linear s + square s²: s at the first 0.
                let square = cross(sb - sa,sc - sa), linear = now - reference - square
                let share = 2 * reference / (sqrt(max(0,linear * linear - 4 * square * reference)) - linear)
                if mobility[a] > 0 { candidate[a] = SIMD2(Float(ra.x + middle.x + share * (sa.x - middle.x)),Float(ra.y + middle.y + share * (sa.y - middle.y))) }
                if mobility[b] > 0 { candidate[b] = SIMD2(Float(rb.x + middle.x + share * (sb.x - middle.x)),Float(rb.y + middle.y + share * (sb.y - middle.y))) }
                if mobility[c] > 0 { candidate[c] = SIMD2(Float(rc.x + middle.x + share * (sc.x - middle.x)),Float(rc.y + middle.y + share * (sc.y - middle.y))) }
                opened = true
            }
            if !opened { break }
        }
    }
}
