import Foundation

/// A drawing's outline, for meshing a garment along it (garmentOutline.ts; `RigGarmentMesh`): how far each pixel is from
/// the drawing, the loops round it, and those loops as a few points evenly spaced. Everything is in the layer's own pixels.
///
/// Values follow the reference player's arithmetic, operation for operation, so that one drawing gives the same points to
/// the bit on every machine: its `Float32Array`s are `Float` here and the rest `Double`, `Math.hypot` is its own
/// (`jsHypot`), and `Math.atan2` is the reference runtime's (`jsAtan2`: fdlibm's, which a platform's `atan2` may part from
/// in the last bit). What is measured is finite (pixels), where `min` and `max` are `Math.min` and `Math.max`.
enum RigGarmentOutline {
    /// A point, `(x, y)` in layer pixels.
    typealias Point = SIMD2<Double>
    /// A turn sharper than this (radians) keeps its point on the outline.
    static let corner = 0.6

    /// `Math.round`: half rounds toward +∞.
    static func jsRound(_ x: Double) -> Double { let r = floor(x); return x - r >= 0.5 ? r + 1 : r }

    /// `Math.hypot` as the reference runtime computes it (V8's: scaled by the larger, summed with Kahan's compensation).
    static func jsHypot(_ a: Double, _ b: Double) -> Double {
        let a = abs(a), b = abs(b)
        if a.isInfinite || b.isInfinite { return .infinity }
        if a.isNaN || b.isNaN { return .nan }
        let largest = max(a,b)
        if largest == 0 { return 0 }
        var sum = 0.0, compensation = 0.0
        for v in [a,b] {
            let n = v / largest, summand = n * n - compensation, preliminary = sum + summand
            compensation = (preliminary - sum) - summand; sum = preliminary
        }
        return sum.squareRoot() * largest
    }

    /// fdlibm's `atan` (s_atan.c), as the reference runtime computes `Math.atan`.
    static func jsAtan(_ x: Double) -> Double {
        let hi: [UInt64] = [0x3FDD_AC67_0561_BB4F,0x3FE9_21FB_5444_2D18,0x3FEF_730B_D281_F69B,0x3FF9_21FB_5444_2D18]
        let lo: [UInt64] = [0x3C7A_2B7F_222F_65E2,0x3C81_A626_3314_5C07,0x3C70_0788_7AF0_CBBD,0x3C91_A626_3314_5C07]
        let at: [UInt64] = [0x3FD5_5555_5555_550D,0xBFC9_9999_9998_EBC4,0x3FC2_4924_9200_83FF,0xBFBC_71C6_FE23_1671,0x3FB7_45CD_C54C_206E,0xBFB3_B0F2_AF74_9A6D,
                            0x3FB1_0D66_A0D0_3D51,0xBFAD_DE2D_52DE_FD9A,0x3FA9_7B4B_2476_0DEB,0xBFA2_B444_2C6A_6C2F,0x3F90_AD3A_E322_DA11]
        func t(_ i: Int) -> Double { Double(bitPattern: at[i]) }
        let hx = Int32(truncatingIfNeeded: x.bitPattern >> 32), ix = hx & 0x7fff_ffff
        var x = x, id: Int?
        if ix >= 0x4410_0000 {
            // |x| ≥ 2^66
            if x.isNaN { return x + x }
            let quarter = Double(bitPattern: hi[3]) + Double(bitPattern: lo[3])
            return hx > 0 ? quarter : -quarter
        } else if ix < 0x3fdc_0000 {
            // |x| < 0.4375
            if ix < 0x3e20_0000 { return x }
            id = nil
        } else {
            x = abs(x)
            if ix < 0x3ff3_0000 {
                if ix < 0x3fe6_0000 { x = (2 * x - 1) / (2 + x); id = 0 } else { x = (x - 1) / (x + 1); id = 1 }
            } else if ix < 0x4003_8000 { x = (x - 1.5) / (1 + 1.5 * x); id = 2 }
            else { x = -1 / x; id = 3 }
        }
        let z = x * x, w = z * z
        let s1 = z * (t(0) + w * (t(2) + w * (t(4) + w * (t(6) + w * (t(8) + w * t(10))))))
        let s2 = w * (t(1) + w * (t(3) + w * (t(5) + w * (t(7) + w * t(9)))))
        guard let id else { return x - x * (s1 + s2) }
        let r = Double(bitPattern: hi[id]) - ((x * (s1 + s2) - Double(bitPattern: lo[id])) - x)
        return hx < 0 ? -r : r
    }

    /// fdlibm's `atan2` (e_atan2.c), as the reference runtime computes `Math.atan2`.
    static func jsAtan2(_ y: Double, _ x: Double) -> Double {
        let tiny = 1.0e-300, pi = Double(bitPattern: 0x4009_21FB_5444_2D18), piLo = Double(bitPattern: 0x3CA1_A626_3314_5C07)
        let piOver2 = Double(bitPattern: 0x3FF9_21FB_5444_2D18), piOver4 = Double(bitPattern: 0x3FE9_21FB_5444_2D18)
        if x.isNaN || y.isNaN { return x + y }
        if x == 1 { return jsAtan(y) }
        let hx = Int32(truncatingIfNeeded: x.bitPattern >> 32), hy = Int32(truncatingIfNeeded: y.bitPattern >> 32)
        let ix = hx & 0x7fff_ffff, iy = hy & 0x7fff_ffff
        // 2 · sign(x) + sign(y).
        var m = ((hy >> 31) & 1) | ((hx >> 30) & 2)
        if y == 0 {
            switch m { case 0,1: return y; case 2: return pi + tiny; default: return -pi - tiny }
        }
        if x == 0 { return hy < 0 ? -piOver2 - tiny : piOver2 + tiny }
        if x.isInfinite {
            if y.isInfinite {
                switch m { case 0: return piOver4 + tiny; case 1: return -piOver4 - tiny; case 2: return 3 * piOver4 + tiny; default: return -3 * piOver4 - tiny }
            }
            switch m { case 0: return 0; case 1: return -0.0; case 2: return pi + tiny; default: return -pi - tiny }
        }
        if y.isInfinite { return hy < 0 ? -piOver2 - tiny : piOver2 + tiny }
        let k = (iy - ix) >> 20
        let z: Double
        // |y / x| > 2^60
        if k > 60 { m &= 1; z = piOver2 + 0.5 * piLo }
        else if hx < 0 && k < -60 { z = 0 }
        else { z = jsAtan(abs(y / x)) }
        switch m { case 0: return z; case 1: return -z; case 2: return pi - (z - piLo); default: return (z - piLo) - pi }
    }

    /// Distance (px, 8-neighbour chamfer) from each pixel's centre to the nearest pixel marked in `seed`. With `edgeSeeds`
    /// the layer's own edge counts as marked too (half a pixel past the outermost centres).
    static func chamfer(_ seed: [UInt8], _ w: Int, _ h: Int, edgeSeeds: Bool) -> [Float] {
        var d = [Float](repeating: 0,count: w * h)
        for y in 0..<h {
            for x in 0..<w {
                let i = y * w + x, fx = Double(x), fy = Double(y)
                d[i] = seed[i] != 0 ? 0 : edgeSeeds ? Float(min(fx + 0.5,fy + 0.5,Double(w) - fx - 0.5,Double(h) - fy - 0.5)) : Float(1e9)
            }
        }
        // Each step is taken in doubles from the singles kept, and kept as a single again.
        let diagonal = 2.0.squareRoot()
        for y in 0..<h {
            for x in 0..<w {
                let i = y * w + x
                var v = Double(d[i])
                if x > 0 { v = min(v,Double(d[i - 1]) + 1) }
                if y > 0 {
                    v = min(v,Double(d[i - w]) + 1)
                    if x > 0 { v = min(v,Double(d[i - w - 1]) + diagonal) }
                    if x + 1 < w { v = min(v,Double(d[i - w + 1]) + diagonal) }
                }
                d[i] = Float(v)
            }
        }
        for y in stride(from: h - 1,through: 0,by: -1) {
            for x in stride(from: w - 1,through: 0,by: -1) {
                let i = y * w + x
                var v = Double(d[i])
                if x + 1 < w { v = min(v,Double(d[i + 1]) + 1) }
                if y + 1 < h {
                    v = min(v,Double(d[i + w]) + 1)
                    if x + 1 < w { v = min(v,Double(d[i + w + 1]) + diagonal) }
                    if x > 0 { v = min(v,Double(d[i + w - 1]) + diagonal) }
                }
                d[i] = Float(v)
            }
        }
        return d
    }

    /// The depth at a point: 0 off the layer (a point that is no number is no number deep).
    static func sampleDepth(_ depth: [Float], _ w: Int, _ h: Int, _ x: Double, _ y: Double) -> Double {
        let px = floor(x), py = floor(y)
        if px.isNaN || py.isNaN { return .nan }
        if px < 0 || py < 0 || px >= Double(w) || py >= Double(h) { return 0 }
        return Double(depth[Int(py) * w + Int(px)])
    }

    /// How far a point is from the drawing: a point on the layer's edge (the crop edge) is read from the pixel inside it,
    /// one further out is infinitely far.
    static func sampleFromSolid(_ fromSolid: [Float], _ w: Int, _ h: Int, _ x: Double, _ y: Double) -> Double {
        if x.isNaN || y.isNaN { return .nan }
        let px = min(Double(w - 1),max(0,floor(x))), py = min(Double(h - 1),max(0,floor(y)))
        if x < -0.01 || y < -0.01 || x > Double(w) + 0.01 || y > Double(h) + 0.01 { return .infinity }
        return Double(fromSolid[Int(py) * w + Int(px)])
    }

    /// The mask's outlines as closed loops of pixel corners: each pixel side between the mask and what is not is an edge,
    /// walked so the mask is on one side; outlines and holes alike.
    static func traceLoops(_ mask: [UInt8], _ w: Int, _ h: Int) -> [[Point]] {
        func at(_ x: Int, _ y: Int) -> Bool { x >= 0 && y >= 0 && x < w && y < h && mask[y * w + x] == 1 }
        func key(_ x: Int, _ y: Int) -> Int { y * (w + 1) + x }
        // Each corner has at most two edges leaving it.
        var outA = [Int](repeating: -1,count: (w + 1) * (h + 1)), outB = outA, starts = [Int](), ends = [Int]()
        func add(_ x0: Int, _ y0: Int, _ x1: Int, _ y1: Int) {
            let e = starts.count, k = key(x0,y0)
            starts.append(k); ends.append(key(x1,y1))
            if outA[k] == -1 { outA[k] = e } else { outB[k] = e }
        }
        for y in 0..<h {
            for x in 0..<w where at(x,y) {
                if !at(x,y - 1) { add(x + 1,y,x,y) }
                if !at(x - 1,y) { add(x,y,x,y + 1) }
                if !at(x,y + 1) { add(x,y + 1,x + 1,y + 1) }
                if !at(x + 1,y) { add(x + 1,y + 1,x + 1,y) }
            }
        }
        var used = [Bool](repeating: false,count: starts.count), loops = [[Point]]()
        for first in starts.indices where !used[first] {
            var points = [Point](), e = first
            while !used[e] {
                used[e] = true
                let k = starts[e]
                points.append(Point(Double(k % (w + 1)),Double(k / (w + 1))))
                let next = ends[e], a = outA[next], b = outB[next]
                e = a != -1 && !used[a] ? a : b != -1 && !used[b] ? b : first
            }
            if points.count >= 4 { loops.append(points) }
        }
        return loops
    }

    /// How far `p` is from the line through `a` along `(dx, dy)`, `length` long; from `a` itself where the line is too
    /// short to tell.
    static func offChord(_ p: Point, _ a: Point, _ dx: Double, _ dy: Double, _ length: Double) -> Double {
        length < 1e-9 ? jsHypot(p.x - a.x,p.y - a.y) : abs(dx * (a.y - p.y) - dy * (a.x - p.x)) / length
    }

    /// Douglas–Peucker on a closed loop.
    static func simplifyClosed(_ points: [Point], tolerance: Double) -> [Point] {
        let n = points.count
        if n < 4 { return points }
        var far = 0, best = -1.0
        for i in 1..<n {
            let dx = points[i].x - points[0].x, dy = points[i].y - points[0].y, d = dx * dx + dy * dy
            if d > best { best = d; far = i }
        }
        var keep = [Bool](repeating: false,count: n), stack = [(0,far),(far,n)]
        keep[0] = true; keep[far] = true
        while let (s,e) = stack.popLast() {
            let a = points[s], b = points[e % n], dx = b.x - a.x, dy = b.y - a.y, length = jsHypot(dx,dy)
            var worst = -1.0, index = -1
            for i in stride(from: s + 1,to: e,by: 1) {
                let d = offChord(points[i],a,dx,dy,length)
                if d > worst { worst = d; index = i }
            }
            if index >= 0 && worst > tolerance { keep[index] = true; stack.append((s,index)); stack.append((index,e)) }
        }
        return points.indices.filter { keep[$0] }.map { points[$0] }
    }

    /// A closed polyline by its length: where each vertex lies along it.
    struct Along {
        let polyline: [Point]
        /// Arc length at each vertex, and round to the first again.
        let at: [Double], total: Double
        func wrap(_ s: Double) -> Double { (s.truncatingRemainder(dividingBy: total) + total).truncatingRemainder(dividingBy: total) }
        /// The vertex at or before `s`.
        func index(at s: Double) -> Int {
            var lo = 0, hi = polyline.count
            while hi - lo > 1 { let mid = (lo + hi) >> 1; if at[mid] <= s { lo = mid } else { hi = mid } }
            return lo
        }
        func point(at s: Double) -> Point {
            let s = wrap(s), lo = index(at: s), a = polyline[lo], b = polyline[(lo + 1) % polyline.count]
            let t = (s - at[lo]) / max(1e-9,at[lo + 1] - at[lo])
            return Point(a.x + (b.x - a.x) * t,a.y + (b.y - a.y) * t)
        }
        /// How far the polyline strays from the chord between arc positions `s0` < `s1` (unwrapped).
        func stray(_ s0: Double, _ s1: Double) -> Double {
            let a = point(at: s0), b = point(at: s1), dx = b.x - a.x, dy = b.y - a.y, length = jsHypot(dx,dy)
            var worst = 0.0
            for (k,p) in polyline.enumerated() {
                // Each vertex once, at its arc position in [s0, s1).
                var s = at[k]
                while s < s0 { s += total }
                if s >= s1 { continue }
                worst = max(worst,offChord(p,a,dx,dy,length))
            }
            return worst
        }
        /// The arc positions between `s0` and `s1` at which the polyline is cut again, so that no piece strays from its
        /// chord by more than `tolerance`.
        func refine(_ s0: Double, _ s1: Double, depth: Int, tolerance: Double, into positions: inout [Double]) {
            guard depth < 12, s1 - s0 > 2, stray(s0,s1) > tolerance else { return }
            let mid = (s0 + s1) / 2
            refine(s0,mid,depth: depth + 1,tolerance: tolerance,into: &positions)
            positions.append(mid)
            refine(mid,s1,depth: depth + 1,tolerance: tolerance,into: &positions)
        }
    }

    /// Points along a closed polyline: its corners, and between them points no further apart than `spacing`, and closer
    /// where the polyline bends away from the straight line between two of them by more than `tolerance`.
    static func resampleClosed(_ polyline: [Point], spacing: Double, tolerance: Double = .infinity) -> [Point] {
        let n = polyline.count
        // Arc length at each vertex, so a turn is measured over a stretch of outline (half the spacing either way), not
        // between the near neighbours a pixel staircase leaves.
        var at = [Double](repeating: 0,count: n + 1)
        if n > 0 { for i in 1...n { at[i] = at[i - 1] + jsHypot(polyline[i % n].x - polyline[i - 1].x,polyline[i % n].y - polyline[i - 1].y) } }
        let total = at[n]
        if total <= 0 { return [] }
        let along = Along(polyline: polyline,at: at,total: total), reach = min(spacing / 2,total / 6)
        let turns = (0..<n).map { i -> Double in
            let a = along.point(at: at[i] - reach), b = polyline[i], c = along.point(at: at[i] + reach)
            let first = jsAtan2(b.y - a.y,b.x - a.x), second = jsAtan2(c.y - b.y,c.x - b.x)
            let turn = abs(second - first)
            return turn > .pi ? 2 * .pi - turn : turn
        }
        // A corner: sharp at that scale, and the sharpest within that stretch.
        var corners = [Int]()
        for i in 0..<n where turns[i] > corner {
            var sharpest = true
            for j in 0..<n where j != i && sharpest {
                let gap = min(abs(at[j] - at[i]),total - abs(at[j] - at[i]))
                if gap <= reach && (turns[j] > turns[i] || (turns[j] == turns[i] && j < i)) { sharpest = false }
            }
            if sharpest { corners.append(i) }
        }
        if corners.isEmpty { corners.append(0) }
        var positions = [Double]()
        for c in corners.indices {
            let from = at[corners[c]]
            var to = at[corners[(c + 1) % corners.count]]
            if to <= from { to += total }
            let pieces = max(1,jsRound((to - from) / spacing))
            var k = 0.0
            while k < pieces {
                let s0 = from + ((to - from) * k) / pieces, s1 = from + ((to - from) * (k + 1)) / pieces
                positions.append(s0)
                along.refine(s0,s1,depth: 0,tolerance: tolerance,into: &positions)
                k += 1
            }
        }
        return positions.map { s in
            let index = along.index(at: along.wrap(s))
            return along.wrap(s) == at[index] ? polyline[index] : along.point(at: s)
        }
    }
}
