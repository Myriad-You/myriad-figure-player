import Foundation

/// The modelled arm's meshes (`arm3dMesh.ts`, `arm3dHandMesh.ts`, `arm3dTube.ts`; rust/src/arm3d/mesh.rs): the sleeve
/// as two tubes turned round the elbow, a standing figure's shoulder cap or what it wears there, the cuff's end, the
/// wrist, and the hand as fingers on a palm plate.
extension Arm3D {
    /// `ARM3D_RINGS`, `ARM3D_AROUND`: rings along the sleeve (half to each bone) and texels round it.
    static let armRings = 56, armAround = 36
    /// `ARM3D_ELBOW_U`: added to the u of the elbow's own pieces, marking them for the shader.
    static let elbowU = 2.0
    /// `ARM3D_ELBOW_CHART`: the elbow's own pieces in a texture of their own, rows (v from, to) of the swept ring, the
    /// short tube past a bent elbow, and the ball ending that.
    static let elbowChartSweep = (0.02, 0.46), elbowChartPast = (0.52, 0.6), elbowChartEnd = (0.66, 0.98)
    /// `WRIST`: a wrist's half-width against the hand's length.
    static let wristWidth = 0.24
    /// `ELBOW_SWEEP`: strips of the elbow's swept ring.
    fileprivate static let elbowSweep = 12
    /// `SHORT_SLEEVE_FLARE`: how much of a short sleeve's drawn width past the arm's it has raised.
    fileprivate static let shortSleeveFlare = 0.6
    /// `ARM3D_CAP_V`: a shoulder cap's rows are marked by this v.
    static let capV = -1.0
    /// `CAP_REACH`, `CAP_RINGS`.
    fileprivate static let capReachShare = 1.6, capRings = 8
    /// `ARM3D_WORN_REACH`: how far either side of the arm a worn piece's picture is taken.
    static let wornReach = 2.5

    /// `Arm3DMesh`.
    struct Mesh: Equatable, Sendable {
        var pos: [Double] = [], nrm: [Double] = [], uv: [Double] = []
        var idx: [UInt32] = []
        /// Hand only: how far along its finger, how much of its rounded tip, which finger (palm 5), how squarely it
        /// points at you.
        var along: [Double]?, tip: [Double]?, part: [Double]?, face: [Double]?
        /// Sleeve only: where what it gains past a bent elbow starts in `idx`.
        var gained: Int?
        /// Sleeve only: how far round its elbow's rings turn (`near` for the next frame).
        var twist: Double?
        /// Where its two tubes' triangles start in `idx`.
        var tubes: Int?
        /// Sleeve only: where the elbow's own pieces start in `idx`, and each vertex's place in their own texture.
        var elbow: Int?
        var own: [Double]?

        var count: Int { pos.count / 3 }
        mutating func push(_ p: V3, _ n: V3, _ u: Double, _ v: Double) {
            pos.append(p.x); pos.append(p.y); pos.append(p.z)
            nrm.append(n.x); nrm.append(n.y); nrm.append(n.z)
            uv.append(u); uv.append(v)
        }
        mutating func quad(_ a: Int, _ b: Int) {
            let a = UInt32(a), b = UInt32(b)
            idx.append(contentsOf: [a, b, a + 1, a + 1, b, b + 1])
        }
        /// Its vertex `i`.
        func vertex(_ i: Int) -> V3 { V3(pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]) }
    }

    /// A number to an index as Rust's `as usize` takes it: NaN and below zero 0, whole toward zero, past the most the
    /// most (never a trap).
    static func asIndex(_ x: Double) -> Int {
        guard x > 0 else { return 0 }
        return x >= 9.2e18 ? Int.max : Int(x)
    }
    /// Rust's `as i64` (and `as isize`): toward zero, NaN 0, saturating.
    static func asInt(_ x: Double) -> Int {
        if x.isNaN { return 0 }
        if x >= 9.2e18 { return Int.max }
        return x <= -9.2e18 ? Int.min : Int(x)
    }
    /// `f64::total_cmp`'s `Less`: IEEE 754's total order, so -0 before +0, and a (positive) NaN after everything.
    static func totalOrderBefore(_ a: Double, _ b: Double) -> Bool { !b.isTotallyOrdered(belowOrEqualTo: a) }
    /// The order of `keys` sorted by `total_cmp`, stably (Rust's `sort_by`): ties keep the order they came in.
    static func stableTotalOrder(_ keys: [Double]) -> [Int] {
        keys.indices.sorted { i, j in
            totalOrderBefore(keys[i], keys[j]) || (!totalOrderBefore(keys[j], keys[i]) && i < j)
        }
    }
    /// `Math.min`, `Math.max`: NaN if either is (Rust's `min`/`max`, and Foundation's `fmin`/`fmax`, drop it).
    static func jsMin(_ a: Double, _ b: Double) -> Double { a.isNaN || b.isNaN ? .nan : Swift.min(a, b) }
    static func jsMax(_ a: Double, _ b: Double) -> Double { a.isNaN || b.isNaN ? .nan : Swift.max(a, b) }
    /// `x.powi(4)` as Rust's compiler multiplies it.
    fileprivate static func pow4(_ x: Double) -> Double { let x2 = x * x; return x2 * x2 }
    fileprivate static func turnOf(_ j: Int, _ around: Int) -> Double { (Double(j) / Double(around)) * tau }

    /// `tube`: a tube through `points`, v per ring, u round it; a round tip at the end if `closeEnd`, its v by how far
    /// round the tip (`tipV`) or the last ring's.
    fileprivate static func tube(_ m: inout Mesh, _ points: [V3], _ radii: [Double], _ vs: [Double], _ around: Int, _ closeEnd: Bool, _ tipV: ((Double) -> Double)?) {
        let base = m.count
        var prevSide: V3? = nil
        func frame(_ d: V3, _ prev: V3?) -> (V3, V3) {
            var front = sub(V3(0, 0, 1), mul(d, d.z))
            if len(front) < 0.2, let prev { front = cross(prev, d) }
            let f = norm(front)
            return (f, norm(cross(d, f)))
        }
        for i in 0..<points.count {
            let d = norm(sub(points[Swift.min(points.count - 1, i + 1)], points[Swift.max(i - 1, 0)]))
            let (front, side) = frame(d, prevSide)
            prevSide = side
            for j in 0...around {
                let th = turnOf(j, around)
                let n = add(mul(front, cos(th)), mul(side, sin(th)))
                m.push(add(points[i], mul(n, radii[i])), n, Double(j) / Double(around), vs[i])
            }
        }
        for i in 0..<(points.count - 1) {
            for j in 0..<around {
                let a = base + i * (around + 1) + j
                m.quad(a, a + around + 1)
            }
        }
        guard closeEnd else { return }
        // A round tip: rings shrinking along a quarter circle.
        let end = points[points.count - 1]
        let d = norm(sub(end, points[points.count - 2]))
        let r = radii[radii.count - 1]
        let (front, side) = frame(d, prevSide)
        var ring = base + (points.count - 1) * (around + 1)
        let cap = 4
        for k in 1...cap {
            let a = (Double(k) / Double(cap)) * (Double.pi / 2)
            let next = m.count
            for j in 0...around {
                let th = turnOf(j, around)
                let radial = add(mul(front, cos(th)), mul(side, sin(th)))
                let v = tipV.map { $0(a) } ?? vs[vs.count - 1]
                let at = add(end, add(mul(radial, r * cos(a)), mul(d, r * sin(a))))
                m.push(at, norm(add(mul(radial, cos(a)), mul(d, sin(a)))), Double(j) / Double(around), v)
            }
            for j in 0..<around {
                let a0 = UInt32(ring + j), b0 = UInt32(next + j)
                m.idx.append(contentsOf: [a0, b0, a0 + 1, a0 + 1, b0, b0 + 1])
            }
            ring = next
        }
    }

    /// `sleeveRadius`: the sleeve's radius at `v` (shoulder 0, elbow 0.5, cuff 1), gathered at the cuff.
    static func sleeveRadius(_ d: Shape, _ v: Double) -> Double { radiusOf(d.radius, d, v) }

    /// `sleeveRadius` of `d` with its radii `r` (a shape with `drawnRadius` for them).
    fileprivate static func radiusOf(_ r: [Double], _ d: Shape, _ v: Double) -> Double {
        let x = clamp(v, 0, 1) * Double(r.count - 1)
        let i = Swift.min(r.count - 2, asIndex(x.rounded(.down)))
        let gathered = d.restCuff == nil && d.restFore == nil ? 1 - 0.32 * fmax((v - 0.94) / 0.06, 0) : 1.0
        return (r[i] + (r[i + 1] - r[i]) * (x - Double(i))) * gathered
    }

    /// `sleeveAside`: how far the forearm's sleeve stands off its bone at `v` (elbow 0.5, cuff 1), across it on screen;
    /// hanging not at all, nor, as the forearm comes to point at the viewer, with no way across it to go by.
    static func sleeveAside(_ d: Shape, _ e: V3, _ w: V3, _ v: Double, _ rest: Double) -> V3 {
        guard let s = d.foreShift, v > 0.5 else { return .zero }
        let fore = sub(w, e)
        let seen = hypot(fore.x, fore.y)
        if seen < 1e-6 { return .zero }
        // (`radius`'s own places, the elbow half way between the last of the upper arm's and the first of the forearm's.)
        let x = fmax(clamp(v, 0, 1) * Double(d.radius.count - 1) - Double(d.radius.count - s.count), 0)
        let i = Swift.min(s.count - 2, Int(x.rounded(.down)))
        let drawn = s[i] + (s[i + 1] - s[i]) * (x - Double(i))
        let by = drawn * (1 - rest) * (seen / fmax(len(fore), 1e-6))
        return V3(-fore.y / seen * by, fore.x / seen * by, 0)
    }

    /// `sleeveEnd`: where the sleeve ends along the forearm (elbow 0, wrist 1).
    static func sleeveEnd(_ d: Shape, _ rest: Double) -> Double {
        guard let restCuff = d.restCuff else { return d.restFore == nil ? d.cuff : 1 }
        return d.cuff + (restCuff - d.cuff) * rest
    }

    /// `forearmRow`: the sleeve's row a share `s` down a forearm's sleeve `length` long, the cuff keeping the length it
    /// was drawn hanging.
    fileprivate static func forearmRow(_ d: Shape, _ s: Double, _ length: Double) -> Double {
        guard let restCuff = d.restCuff, let cuffFrom = d.cuffFrom, let restFore = d.restFore else { return s }
        let vc = cuffFrom / restCuff
        let plain = fmax(length - (restCuff - cuffFrom) * restFore, 0.5 * length)
        let x = s * length
        if x <= plain { return x / fmax(plain, 1e-6) * vc }
        return vc + (x - plain) / fmax(length - plain, 1e-6) * (1 - vc)
    }

    /// `reachOut`: hanging, each point out (or in) across the bone to where the drawn arm reaches.
    fileprivate static func reachOut(_ d: Shape, _ m: inout Mesh, _ from: Int, _ to: Int, centre: (Int) -> V3, r: (Int) -> Double,
                                     at: (Int) -> Double, axis: V3, rest: Double) {
        let rr = d.restReach
        let d2 = norm(V3(axis.x, axis.y, 0))
        let n2 = P2(-d2.y, d2.x)
        for i in stride(from: from, to: to, by: 1) {
            let x = at(i) * Double(rr.count - 1)
            let k = Swift.min(rr.count - 2, asIndex(fmax(x.rounded(.down), 0)))
            guard let lo = rr[k], let hi = rr[k + 1] else { continue }
            let q = i * 3
            let c0 = centre(i)
            let c = (m.pos[q] - c0.x) * n2.x + (m.pos[q + 1] - c0.y) * n2.y
            let side = c >= 0 ? 0 : 1
            let reach = lo[side] + (hi[side] - lo[side]) * (x - Double(k))
            let nc = c * (1 + rest * (reach / fmax(r(i), 1e-6) - 1))
            m.pos[q] += n2.x * (nc - c)
            m.pos[q + 1] += n2.y * (nc - c)
        }
    }

    /// `arm3DCapReach`: how far a standing figure's shoulder cap reaches from the joint.
    static func capReach(_ d: Shape) -> Double { capReachShare * sleeveRadius(d, 0) }

    /// `arm3DKeepWhole`: a picture's drawn pixels (alpha 255) kept only in pieces of a `share` of the largest one or
    /// more.
    static func keepWhole(_ pixels: inout [UInt8], _ width: Int, _ height: Int, _ share: Double) {
        let n = width * height
        var piece = [Int32](repeating: -1, count: n)
        var sizes: [Int] = []
        var stack: [Int] = []
        for start in 0..<n {
            if piece[start] >= 0 || pixels[start * 4 + 3] < 255 { continue }
            let id = Int32(sizes.count)
            var count = 0
            piece[start] = id
            stack.append(start)
            while let at = stack.popLast() {
                count += 1
                let x = at % width
                // (The four neighbours unrolled: no array made for each pixel popped.)
                func visit(_ next: Int) {
                    if next >= n || piece[next] >= 0 || pixels[next * 4 + 3] < 255 { return }
                    piece[next] = id
                    stack.append(next)
                }
                if x > 0 { visit(at - 1) }
                if x < width - 1 { visit(at + 1) }
                if at >= width { visit(at - width) }
                visit(at + width)
            }
            sizes.append(count)
        }
        let least = share * Double(sizes.max() ?? 0)
        for at in 0..<n where piece[at] >= 0 && Double(sizes[Int(piece[at])]) < least {
            pixels[at * 4 + 3] = 0
        }
    }

    /// `arm3DShoulderIsBare`: whether what a picture draws about a shoulder at (`cx`, `cy`) ends within `reach`.
    static func shoulderIsBare(_ pixels: [UInt8], _ width: Int, _ height: Int, _ cx: Double, _ cy: Double, _ reach: Double) -> Bool {
        var rim = 0, drawn = 0
        let y0 = asIndex(fmax((cy - reach).rounded(.down), 0))
        let y1 = asIndex(fmax(fmin(Double(height), cy), 0).rounded(.up))
        let x0 = asIndex(fmax((cx - reach).rounded(.down), 0))
        let x1 = asIndex(fmax(fmin(Double(width), cx + reach), 0).rounded(.up))
        rows: for y in stride(from: y0, to: y1, by: 1) {
            if Double(y) >= cy { break rows }
            for x in stride(from: x0, to: x1, by: 1) {
                if Double(x) >= cx + reach { break }
                let r = hypot(Double(x) + 0.5 - cx, Double(y) + 0.5 - cy)
                if r < 0.8 * reach || r > reach { continue }
                rim += 1
                if pixels[(y * width + x) * 4 + 3] >= 128 { drawn += 1 }
            }
        }
        return rim == 0 || Double(drawn) < 0.15 * Double(rim)
    }

    /// `shoulderCap`: a standing figure's shoulder above her arm, a flat round of the picture about the joint, its rim
    /// drawn in below the joint to the arm's own width; its u how much shows.
    fileprivate static func shoulderCap(_ d: Shape, _ m: inout Mesh, _ s: V3) {
        let reach = capReach(d)
        let ball = sleeveRadius(d, 0)
        let base = m.count
        for i in 0...capRings {
            let r = reach * (Double(i) / Double(capRings))
            for j in 0...armAround {
                let th = turnOf(j, armAround)
                let x = cos(th) * r, y = sin(th) * r
                let rim = reach + (ball - reach) * smoothstep(0, 0.85, r < 1e-9 ? 0 : fmax(y, 0) / r)
                m.push(V3(s.x + x, s.y + y, s.z), V3(0, 0, 1), 1 - smoothstep(0.8 * rim, rim, r), capV)
            }
        }
        for i in 0..<capRings {
            for j in 0..<armAround {
                let a = base + i * (armAround + 1) + j
                m.quad(a, a + armAround + 1)
            }
        }
    }

    /// The largest of `f(i / 16)` for `i` in 0..<9.
    fileprivate static func widest(_ f: (Double) -> Double) -> Double {
        (0..<9).reduce(-Double.infinity) { fmax($0, f(Double($1) / 16)) }
    }

    /// `wornPiece`: what a standing figure wears on her shoulder and upper arm, carried as drawn: one quad turned
    /// about the joint with the upper arm.
    fileprivate static func wornPiece(_ d: Shape, _ m: inout Mesh, _ p: Pose, _ rest: Double) {
        let hung = sub(d.rest.e, d.rest.s)
        let l0 = hypot(hung.x, hung.y)
        let now = norm(sub(p.e, p.s))
        let l = hypot(now.x, now.y)
        guard let short = d.shortSleeve else { return }
        // (As Rust has it: a NaN length goes on.)
        if l0 < 1e-6 { return }
        let a0 = P2(hung.x / l0, hung.y / l0)
        let a1 = l < 1e-6 ? a0 : P2(now.x / l, now.y / l)
        let along = l / fmax(l0 / len(hung), 1e-6)
        let drawnR = d.drawnRadius ?? d.radius
        let wide = wornReach * widest { radiusOf(drawnR, d, $0) }
        let end = l0 * 2 * wornEnd(short)
        let front = 1.1 * widest { sleeveRadius(d, $0) }
        let hem = wornInside(rest)
        let base = m.count
        for (a, c) in [(-wide, -wide), (-wide, wide), (end, -wide), (end, wide)] {
            let t = clamp(a / l0, 0, 1)
            let out = a > 0 ? 1 - (1 - hem) * a / end : 1
            let x = p.s.x + a1.x * a * along - a1.y * c
            let y = p.s.y + a1.y * a * along + a1.x * c
            let z = p.s.z + (p.e.z - p.s.z) * t + front * out
            m.push(V3(x, y, z), V3(0, 0, 1), 1, capV)
        }
        let b = UInt32(base)
        m.idx.append(contentsOf: [b, b + 2, b + 1, b + 1, b + 2, b + 3])
    }

    /// `wornEnd`: where a worn piece ends down the sleeve, just short of the short sleeve's end.
    fileprivate static func wornEnd(_ shortSleeve: Double) -> Double { fmin(0.5, shortSleeve - 0.015) }
    /// `arm3DWornInside`: how far out a worn piece's hem, and the raised upper sleeve under it, stand.
    static func wornInside(_ rest: Double) -> Double { 1 - 0.7 * (1 - rest) }
    /// `arm3DBareElbowRow`.
    static func bareElbowRow(_ shortSleeve: Double) -> Double { fmax(0.5, shortSleeve) + 0.05 }
    /// `arm3DBareFromElbow`: the forearm drawn bare all the way from the elbow.
    static func bareFromElbow(_ d: Shape) -> Bool { d.bare != nil && d.cuff < 0.2 }

    /// `arm3DSleeveMesh`: the sleeve, upper arm and forearm each straight, the elbow the sleeve's ring turned round the
    /// bend, the cuff's end face. `rest` (1 hanging) draws its outline to where her drawn arm reaches; `px` is a trial
    /// pixel on this canvas; `near` the last frame's `twist`.
    static func sleeveMesh(_ d: Shape, _ p: Pose, rest: Double, px: Double, near: Double?) -> Mesh {
        var m = Mesh()
        let half = armRings / 2
        let rest4 = pow4(rest)
        if d.restFore != nil {
            if d.worn { wornPiece(d, &m, p, rest) } else { shoulderCap(d, &m, p.s) }
        }
        m.tubes = m.idx.count
        let sleeved = len(sub(p.w, p.e)) * sleeveEnd(d, rest)
        // Under a short sleeve the elbow of the arm raised is skin.
        let bareRow = d.shortSleeve.map(bareElbowRow)
        let folded = clamp((1 - dot(norm(sub(p.e, p.s)), norm(sub(p.w, p.e)))) / 2 / 0.1, 0, 1)
        let back = rest + (rest4 - rest) * folded
        func worn(_ v: Double) -> Double { bareRow.map { $0 + (v - $0) * back } ?? v }
        let bones: [(V3, V3, Double)] = [(p.s, p.e, 0), (p.e, lerp(p.e, p.w, sleeveEnd(d, rest)), 0.5)]
        var ends = V3.zero
        for (a, b, v0) in bones {
            var pts: [V3] = [], radii: [Double] = [], vs: [Double] = []
            // A forearm bare from the elbow is the wrist's to draw from there.
            let tuck = v0 > 0 && bareFromElbow(d)
            for i in 0...half {
                let s = Double(i) / Double(half)
                let row = v0 > 0 ? forearmRow(d, s, sleeved) : s
                let v = v0 + row * 0.5
                pts.append(d.foreShift != nil && v0 > 0 ? add(lerp(a, b, s), sleeveAside(d, p.e, p.w, v, rest)) : lerp(a, b, s))
                var flare = 0.0
                if let drawn = d.drawnRadius, d.shortSleeve != nil, v0 == 0, !d.worn {
                    let wider = fmax(radiusOf(drawn, d, v) - sleeveRadius(d, v), 0)
                    flare = shortSleeveFlare * (1 - rest) * (1 - smoothstep(0.42, 0.5, v)) * wider
                }
                var under = 1.0
                if let short = d.shortSleeve, v0 == 0, d.worn {
                    under = 1 - (1 - wornInside(rest)) * (1 - smoothstep(wornEnd(short), wornEnd(short) + 0.03, v))
                }
                let tucked = tuck ? 1 - 0.45 * smoothstep(0.5, 0.56, v) : 1.0
                radii.append(sleeveRadius(d, v) * tucked * under + flare)
                let underRow = bareRow.map { v < $0 } ?? false
                vs.append(v0 > 0 && underRow ? worn(v) : v)
            }
            let from = m.count
            ends = sub(pts[half], pts[half - 1])
            tube(&m, pts, radii, vs, armAround, false, nil)
            // Kept inside, out to the hanging drawing only once all but down.
            let reach = tuck ? rest4 : rest
            if reach > 0 {
                let to = m.count
                func ring(_ i: Int) -> Int { (i - from) / (armAround + 1) }
                reachOut(d, &m, from, to, centre: { pts[ring($0)] }, r: { radii[ring($0)] }, at: { vs[ring($0)] }, axis: sub(b, a), rest: reach)
            }
            // Bent a little, each tube ends at the plane half way between the two.
            let mid = add(norm(sub(p.e, p.s)), norm(sub(p.w, p.e)))
            let slight = smoothstep(1, 1.5, len(mid)) * (1 - rest4)
            if slight > 0 {
                let n = norm(mid)
                let way = norm(sub(b, a))
                let along = dot(way, n) / slight
                let most = len(sub(b, a))
                let sign = v0 > 0 ? -1.0 : 1.0
                for i in from..<m.count {
                    let q = i * 3
                    let px0 = (m.pos[q] - p.e.x) * n.x, px1 = (m.pos[q + 1] - p.e.y) * n.y, px2 = (m.pos[q + 2] - p.e.z) * n.z
                    let past = (px0 + px1 + px2) * sign
                    if past <= 0 { continue }
                    let back = fmin(most, past / along) * (v0 > 0 ? 1 : -1)
                    m.pos[q] += way.x * back
                    m.pos[q + 1] += way.y * back
                    m.pos[q + 2] += way.z * back
                }
            }
        }
        // A forearm drawn bare from the elbow has no cuff on it to show the end of.
        if !bareFromElbow(d) { cuffFace(d, &m, p, rest, sleeveRadius(d, 1), 1.6 * px, ends) }
        let du = norm(sub(p.e, p.s))
        let df = norm(sub(p.w, p.e))
        let axis = len(add(du, df)) > 1e-3 ? norm(add(du, df)) : du
        let frontAt = sub(V3(0, 0, 1), mul(axis, axis.z))
        let front = len(frontAt) < 0.2 ? norm(cross(axis, V3(1, 0, 0))) : norm(frontAt)
        let side = norm(cross(axis, front))
        let tucked = bareFromElbow(d) ? 0.55 + 0.45 * rest4 : 1.0
        let sleeveR = (sleeveRadius(d, 0.5) + rest * fmin(sleeveRadius(d, 0.46) - sleeveRadius(d, 0.5), 0)) * tucked
        let r = bareRow.map { sleeveR + (1 - rest) * fmin(sleeveRadius(d, $0 + 0.04) - sleeveR, 0) } ?? sleeveR
        let vUp = 0.04 + rest * (0.5 * r / fmax(len(sub(p.e, p.s)), 1e-6) - 0.04)
        let vDown: Double
        if d.restCuff == nil {
            vDown = 0.04 + rest * (0.5 * r / fmax(len(sub(p.w, p.e)) * d.cuff, 1e-6) - 0.04)
        } else {
            vDown = 0.04 + rest * (0.5 * forearmRow(d, fmin(r / fmax(sleeved, 1e-6), 1), sleeved) - 0.04)
        }
        let vPast = 0.5 * r / fmax(len(sub(p.e, p.s)), 1e-6)
        let pastFrom = d.restFore == nil ? 0.45 : 0.28
        func onBall(_ th: Double, _ ph: Double) -> V3 { add(mul(add(mul(front, cos(th)), mul(side, sin(th))), cos(ph)), mul(axis, sin(ph))) }
        func ball(_ m: inout Mesh, _ c: V3, _ past: Double) {
            let base = m.count
            let lat = 12
            for i in 0...lat {
                let ph = -Double.pi / 2 + (Double(i) / Double(lat)) * Double.pi
                for j in 0...armAround {
                    let n = onBall(turnOf(j, armAround), ph)
                    let own = sin(ph) * (ph < 0 ? vUp : vDown)
                    let v = past < 0 ? 0.5 + own : worn(fmax(pastFrom, 0.5 - past + rest * own - (1 - rest) * dot(n, du) * vPast))
                    m.push(add(c, mul(n, r)), n, Double(j) / Double(armAround), v)
                }
            }
            for i in 0..<lat {
                for j in 0..<armAround {
                    let a = base + i * (armAround + 1) + j
                    m.quad(a, a + armAround + 1)
                }
            }
        }
        let c = p.e
        let ballFrom = m.count
        m.elbow = m.idx.count
        // The elbow itself: the sleeve's ring turned about the hinge from the upper arm's way to the forearm's, its
        // front carried round the hinge and the rest of the way spread over the rings.
        do {
            let sweep = elbowSweep
            var hinge = cross(du, df)
            if len(hinge) < 1e-3 { hinge = cross(du, abs(du.z) < 0.9 ? V3(0, 0, 1) : V3(1, 0, 0)) }
            hinge = norm(hinge)
            let across = cross(hinge, du)
            let angle = acos(clamp(dot(du, df), -1, 1))
            func tubeFront(_ d: V3) -> V3 {
                let f = sub(V3(0, 0, 1), mul(d, d.z))
                return len(f) < 1e-6 ? norm(cross(d, V3(1, 0, 0))) : norm(f)
            }
            func turn(_ v: V3, _ k: V3, _ t: Double) -> V3 { add(add(mul(v, cos(t)), mul(cross(k, v), sin(t))), mul(k, dot(k, v) * (1 - cos(t)))) }
            let front0 = tubeFront(du)
            let carried = turn(front0, hinge, angle)
            let wanted = tubeFront(df)
            let direct = atan2(dot(cross(carried, wanted), df), dot(carried, wanted))
            // The way round nearer the last frame's, while within a sixth of a turn past the half.
            var kept = direct
            if let near, near.isFinite { kept = direct + tau * jsRound((near - direct) / tau) }
            let twist = abs(kept) <= Double.pi * (1 + 1.0 / 3) ? kept : direct
            m.twist = twist
            var innerAt: [Bool] = []
            for i in 0...sweep {
                let a = angle * (Double(i) / Double(sweep))
                let way = norm(add(mul(du, cos(a)), mul(across, sin(a))))
                let ringFront = norm(turn(turn(front0, hinge, a), way, twist * (Double(i) / Double(sweep))))
                let ringSide = norm(cross(way, ringFront))
                let outer = cross(way, hinge)
                let ph = -Double.pi / 2 + (Double(i) / Double(sweep)) * Double.pi
                let v = worn(0.5 + sin(ph) * (ph < 0 ? vUp : vDown))
                for j in 0...armAround {
                    let th = turnOf(j, armAround)
                    let round = add(mul(ringFront, cos(th)), mul(ringSide, sin(th)))
                    let inner = dot(round, outer) < 0.2
                    let swept = inner ? mul(hinge, dot(round, hinge) < 0 ? -1 : 1) : round
                    let ballN = onBall(th, ph)
                    let mixed = lerp(swept, ballN, rest)
                    let n = len(mixed) < 1e-3 ? ballN : norm(mixed)
                    m.push(add(c, mul(inner ? mixed : n, r)), n, Double(j) / Double(armAround), v)
                    innerAt.append(inner)
                }
            }
            for i in 0..<sweep {
                for j in 0..<armAround {
                    let a = i * (armAround + 1) + j
                    let b = a + armAround + 1
                    // Raised, nothing drawn of the half drawn in.
                    if rest < 1e-3 && (innerAt[a] || innerAt[a + 1] || innerAt[b] || innerAt[b + 1]) { continue }
                    m.quad(ballFrom + a, ballFrom + b)
                }
            }
        }
        // Hanging, the elbow's ball takes the tubes' outline either side of it.
        if rest > 0 {
            let to = m.count
            reachOut(d, &m, ballFrom, to, centre: { _ in c }, r: { _ in r }, at: { _ in 0.5 }, axis: du, rest: rest)
        }
        // The elbow's own pieces set back a little in depth, each vertex placed in their own texture.
        func settle(_ m: Mesh) -> Mesh {
            var m = m
            let back = 0.08 * r * (1 - rest4)
            let n = m.count
            var own = [Double](repeating: 0, count: n * 2)
            let perRing = armAround + 1, sweepRings = elbowSweep + 1, pastRings = 3
            let endRings = Swift.max((n - ballFrom) / perRing - (sweepRings + pastRings), 0)
            for i in ballFrom..<n {
                m.pos[i * 3 + 2] -= back
                let ring = (i - ballFrom) / perRing
                let chart: (Double, Double), t: Double
                if ring < sweepRings {
                    chart = elbowChartSweep; t = Double(ring) / Double(elbowSweep)
                } else if ring < sweepRings + pastRings {
                    chart = elbowChartPast; t = Double(ring - sweepRings) / Double(pastRings - 1)
                } else {
                    chart = elbowChartEnd; t = Double(ring - sweepRings - pastRings) / Double(Swift.max(endRings, 2) - 1)
                }
                own[i * 2] = m.uv[i * 2]
                own[i * 2 + 1] = chart.0 + (chart.1 - chart.0) * t
                m.uv[i * 2] += elbowU
            }
            m.own = own
            return m
        }
        // Bent, the sleeve goes on past the elbow's middle.
        let bend = clamp((1 - dot(du, df)) / 2 / 0.5, 0, 1)
        if bend > 0.05 && !bareFromElbow(d) {
            let end = add(c, mul(du, r * 0.9 * bend * (bareRow == nil ? 1 : rest)))
            let past = vPast * 0.9 * bend * (1 - rest)
            m.gained = m.idx.count
            let rows = [0.5, fmax(pastFrom, 0.5 - past / 2), fmax(pastFrom, 0.5 - past)].map(worn)
            let line = [c, lerp(c, end, 0.5), end]
            if d.restFore != nil {
                let tip = { (turned: Double) -> Double in worn(fmax(pastFrom, 0.5 - past - (1 - rest) * sin(turned) * vPast)) }
                tube(&m, line, [r, r, r], rows, armAround, true, tip)
                return settle(m)
            }
            tube(&m, line, [r, r, r], rows, armAround, false, nil)
            ball(&m, end, past)
        }
        return settle(m)
    }

    /// `wristFit`: the forearm's bare skin past the cuff, or the wrist in it.
    fileprivate struct WristFit {
        let h: [V3], size: Double, cuffAt: V3, cuff: Double, arm: Double, full: Double, fore: V3, off: V3
        var bare: Bool
    }

    fileprivate static func wristFit(_ d: Shape, _ p: Pose, _ rest: Double) -> WristFit {
        let h = p.hand
        let size = len(sub(h[9], h[0]))
        let cuffAt = lerp(p.e, p.w, sleeveEnd(d, rest))
        let last = d.radius[d.radius.count - 1]
        let cuff = last * (d.restCuff == nil && d.restFore == nil ? 1 - 0.32 : 1) * 0.92
        let bare = d.restCuff == nil ? len(sub(h[0], cuffAt)) > size * 0.15 : dot(sub(h[0], cuffAt), norm(sub(p.w, p.e))) > size * 0.15
        let full = d.bare ?? fmin(size * 0.34, cuff)
        let arm = d.bare.map { fmin($0, last * 0.92) } ?? full
        let fore = norm(sub(p.w, p.e))
        let off = mul(norm(V3(-fore.y, fore.x, 0)), d.bareShift)
        return WristFit(h: h, size: size, cuffAt: cuffAt, cuff: cuff, arm: arm, full: full, fore: fore, off: off, bare: bare)
    }

    /// `arm3DWristBare`: whether the arm at `p` has some of its forearm bare past the cuff: its wrist has a ring more then.
    static func wristBare(_ d: Shape, _ p: Pose, rest: Double) -> Bool { wristFit(d, p, rest).bare }

    /// `cuffFace`: the cuff's end, from its rim in to just round the wrist; its v past the sleeve's 1.
    fileprivate static func cuffFace(_ d: Shape, _ m: inout Mesh, _ p: Pose, _ rest: Double, _ rim: Double, _ outline: Double, _ ends: V3) {
        let f = wristFit(d, p, rest), h = f.h
        // (A sleeve off its bone ends the way it last went, `ends`, as the tube's last ring is turned.)
        let dir = norm(d.foreShift != nil ? ends : sub(f.cuffAt, p.e))
        // The end goes with the sleeve, the hole in it stays round the wrist.
        let cuffAt = d.foreShift != nil ? add(f.cuffAt, sleeveAside(d, p.e, p.w, 1, rest)) : f.cuffAt
        let r = f.bare ? f.arm : fmin(f.size * wristWidth * 1.15, f.cuff)
        let thin = f.bare ? f.arm * 0.85 : r
        let dh = norm(sub(h[9], h[0]))
        let across = norm(cross(norm(cross(sub(h[5], h[0]), sub(h[17], h[0]))), dh))
        var c = f.bare ? add(f.cuffAt, f.off) : add(h[0], mul(f.fore, dot(sub(f.cuffAt, h[0]), f.fore)))
        c = sub(c, mul(dir, dot(sub(c, cuffAt), dir)))
        let holeA = fmin(rim * 0.97, r * 0.9)
        let holeB = fmin(rim * 0.97, thin * 0.9)
        let frontAt = sub(across, mul(dir, dot(across, dir)))
        let front = len(frontAt) < 0.2 ? norm(cross(dir, V3(1, 0, 0))) : norm(frontAt)
        let side = norm(cross(dir, front))
        // A bust's goes round as the sleeve's own rings do (from toward the viewer on, `turned` short of the hand's way),
        // point on point with its last: its u is the sleeve's there, for the end to wear what that wears beside it, and no
        // crack opens between the two.
        var turnedC = 1.0, turnedS = 0.0
        let own = sub(V3(0, 0, 1), mul(dir, dir.z))
        let l = len(own)
        if d.restFore == nil && l > 1e-3 {
            turnedC = dot(own, front) / l
            turnedS = dot(cross(own, front), dir) / l
        }
        let k = smoothstep(0.7, 0.9, dir.z)
        let lined = d.restCuff != nil
        let wide = rim + outline * k
        var rings: [(Double, Double, Double, Double)] = [(0, wide, wide, 1.01), (0, rim, rim, 1.02)]
        if lined { rings.append((0, rim, rim, 1.06)) }
        for i in 1...3 {
            let t = (Double(i) / 3) * (lined ? 1 : k)
            let v = lined ? 1.06 + 0.04 * (Double(i) / 3) : 1.02 + 0.03 * (Double(i) / 3)
            rings.append((t, rim * (1 - t) + holeA * t, rim * (1 - t) + holeB * t, v))
        }
        let back: V3? = lined ? mul(dir, -0.45 * rim) : nil
        let base = m.count
        for (t, ra, rb, v) in rings {
            let at = back.map { add(lerp(cuffAt, c, t), mul($0, t)) } ?? lerp(cuffAt, c, t)
            for j in 0...armAround {
                let th = turnOf(j, armAround)
                let co = cos(th), si = sin(th)
                let ca: Double = (co * turnedC + si * turnedS) * ra
                let sb: Double = (si * turnedC - co * turnedS) * rb
                m.push(add(at, add(mul(front, ca), mul(side, sb))), dir, Double(j) / Double(armAround), v)
            }
        }
        for i in 0..<(rings.count - 1) {
            for j in 0..<armAround {
                let a = base + i * (armAround + 1) + j
                m.quad(a, a + armAround + 1)
            }
        }
    }

    /// `arm3DWristMesh`: the wrist, from inside the cuff to the hand, run on into the heel of the palm and closed there;
    /// its v (−2 at the cuff to −3 at the end), its u how deep in the cuff's shadow.
    static func wristMesh(_ d: Shape, _ p: Pose, rest: Double, bare told: Bool? = nil) -> Mesh {
        var m = Mesh()
        var f = wristFit(d, p, rest)
        if let told { f.bare = told }
        let h = f.h, size = f.size, cuffAt = f.cuffAt, arm = f.arm, full = f.full, fore = f.fore, off = f.off
        let rw = fmin(size * wristWidth, f.cuff)
        let rin = fmin(size * wristWidth * 1.15, f.cuff)
        let dh = norm(sub(h[9], h[0]))
        let n = norm(cross(sub(h[5], h[0]), sub(h[17], h[0])))
        let across = norm(cross(n, dh))
        let palm = size * 0.075
        let aside = d.restFore == nil ? V3.zero : sub(sub(h[0], p.e), mul(fore, dot(sub(h[0], p.e), fore)))
        // What of it is inside a sleeve standing off its bone goes with the sleeve, else it would come out through its side.
        let held = sleeveAside(d, p.e, p.w, 1, rest)
        let skinTo = d.restFore != nil && d.restCuff == nil
        let fromElbow = bareFromElbow(d)
        let pts: [V3]
        if f.bare {
            let start = fromElbow ? add(p.e, off) : add(sub(cuffAt, mul(fore, size * 0.5)), d.foreShift != nil ? held : off)
            pts = [start, add(cuffAt, off), add(lerp(cuffAt, h[0], 0.5), mul(off, 0.6)), h[0], add(h[0], mul(dh, size * 0.12)),
                   add(h[0], mul(dh, size * 0.2))]
        } else {
            let in0 = size * (skinTo ? 0.15 : 0.9), in1 = size * (skinTo ? 0.06 : 0.3)
            let inner = add(sub(sub(h[0], mul(fore, in0)), aside), held)
            let outer = add(sub(sub(h[0], mul(fore, in1)), mul(aside, 0.7)), mul(held, 0.7))
            pts = [inner, outer, h[0], add(h[0], mul(dh, size * 0.12)),
                   add(h[0], mul(dh, size * 0.2))]
        }
        let k = 0.5 + 0.5 * smoothstep(0.25, 0.7, len(sub(h[0], cuffAt)) / 2 / size)
        let wide: [Double] = f.bare ? [arm, arm, rw + (full - rw) * k, rw, rw * 0.95, rw * 0.7] : [rin, rw * 1.04, rw, rw * 0.95, rw * 0.7]
        let thick: [Double] = f.bare ? [arm * 0.85, arm * 0.85, rw * 0.7 + (full * 0.85 - rw * 0.7) * k, rw * 0.7, palm * 1.3, palm * 0.8]
                                     : [rin, rw, rw * 0.7, palm * 1.3, palm * 0.8]
        let ar = 16
        let occ: [Double] = fromElbow ? [0, 0, 0, 0, 0, 0] : f.bare ? [1, 0.45, 0, 0, 0, 0] : skinTo ? [0, 0, 0, 0, 0] : [1, 0.4, 0, 0, 0]
        struct Ring { let at: V3, wide, thick, occ, v, tilt: Double }
        var rings: [Ring] = pts.indices.map { i in
            Ring(at: pts[i], wide: wide[i], thick: thick[i], occ: occ[i], v: -2 - Double(i) / Double(pts.count - 1), tilt: 0)
        }
        // Bare from the elbow, it ends there round, as the drawn elbow is.
        if fromElbow {
            let back = norm(sub(pts[0], pts[1]))
            for k in 1...4 {
                let t = (Double(k) / 4) * (Double.pi / 2) * 0.97
                rings.insert(Ring(at: add(pts[0], mul(back, arm * 0.8 * sin(t))), wide: wide[0] * cos(t), thick: thick[0] * cos(t), occ: 0, v: -2, tilt: t), at: 0)
            }
        }
        for i in rings.indices {
            let r = rings[i]
            let dd = norm(sub(rings[Swift.min(rings.count - 1, i + 1)].at, rings[Swift.max(i - 1, 0)].at))
            let a = norm(sub(across, mul(dd, dot(across, dd))))
            let b = norm(cross(dd, a))
            for j in 0...ar {
                let th = turnOf(j, ar)
                let c = cos(th), sn = sin(th)
                let out = norm(add(mul(a, c / r.wide), mul(b, sn / r.thick)))
                let at = add(r.at, add(mul(a, c * r.wide), mul(b, sn * r.thick)))
                m.push(at, norm(sub(mul(out, cos(r.tilt)), mul(dd, sin(r.tilt)))), r.occ, r.v)
            }
        }
        for i in 0..<(rings.count - 1) {
            for j in 0..<ar {
                let a = i * (ar + 1) + j
                m.quad(a, a + ar + 1)
            }
        }
        let centre = UInt32(m.count)
        let last = UInt32((rings.count - 1) * (ar + 1))
        m.push(add(pts[pts.count - 1], mul(dh, palm * 0.5)), dh, 0, -3)
        for j in 0..<UInt32(ar) { m.idx.append(contentsOf: [last + j, centre, last + j + 1]) }
        return m
    }

    /// `arm3DPalmAsModelled`: the drawn palm outline in the modelled palm's own terms at the drawn pose.
    static func palmAsModelled(_ h: [V3], _ palm: [P2]?) -> [P2]? {
        guard let palm else { return nil }
        let u = sub(h[9], h[0])
        let lu = len(u)
        let lu2 = hypot(u.x, u.y)
        let vh = norm(cross(norm(cross(u, sub(h[17], h[5]))), u))
        let sgn = dot(vh, sub(h[17], h[5])) < 0 ? -1.0 : 1.0
        var px = -u.y / fmax(lu2, 1e-6), py = u.x / fmax(lu2, 1e-6)
        if px * (h[17].x - h[5].x) + py * (h[17].y - h[5].y) < 0 { px = -px; py = -py }
        let c = sgn * (vh.x * px + vh.y * py)
        let along = sgn * (vh.x * u.x + vh.y * u.y) / fmax(lu2 * lu2, 1e-6)
        if lu2 < 1e-6 || c < 0.25 { return palm }
        return palm.map { q in
            let beta = clamp((q.y * lu2) / (c * lu), -0.75, 0.75)
            return P2(q.x - beta * lu * along, beta)
        }
    }

    /// `finger`: one finger as a tube along a smooth curve through its joints, as wide as drawn. `between` (0–1, how
    /// far the hand is between gestures) narrows its root into the palm.
    fileprivate static func finger(_ d: Shape, _ m: inout Mesh, _ h: [V3], _ ci: Int, _ chain: [Int], _ r: Double, _ between: Double) {
        let hid = d.hiddenFingers.contains(ci)
        let drawn = hid ? 0 : (ci < d.fingers.count ? d.fingers[ci] : 0)
        let from = chain[0] == 0 ? 1 : 0
        let fr = drawn > r * 0.5 && drawn < r * 1.6 ? drawn : r
        let own: [Double]? = ci < d.keyProfile.count ? d.keyProfile[ci] : nil
        let prof: [Double]?
        if hid {
            prof = nil
        } else if let own {
            prof = own.count >= 2 ? own : nil
        } else {
            prof = ci < d.fingerProfile.count ? d.fingerProfile[ci] : nil
        }
        func width(_ x: Double) -> Double {
            guard let prof, prof.count >= 2 else { return fr * (1.05 - 0.5 * pow(x, 1.2)) }
            let top = Double(prof.count - 1)
            let k = clamp((x - 0.06) / 0.88 * top, 0, top)
            let i = Swift.min(prof.count - 2, asIndex(k.rounded(.down)))
            return clamp(prof[i] + (prof[i + 1] - prof[i]) * (k - Double(i)), r * 0.4, r * 1.7)
        }
        func tipped(_ x: Double) -> Double { width(x) * (1 - 0.4 * pow(clamp((x - 0.72) / 0.28, 0, 1), 1.5)) }
        var pts: [V3] = [], radii: [Double] = [], vs: [Double] = []
        func at(_ i: Int) -> V3 { h[chain[Swift.min(Swift.max(i, from), chain.count - 1)]] }
        let steps = 6
        let inner = ci > 0 ? 1 : 0
        if inner == 1 {
            // Between gestures, deeper and narrowed into the palm: passing edge on, the root's open end stood past the
            // plate as a square stub.
            pts.append(add(h[chain[1]], mul(sub(h[0], h[chain[1]]), 0.15 + 0.2 * between)))
            radii.append(width(0) * (1 - 0.6 * between))
            vs.append(0)
        }
        for i in from..<(chain.count - 1) {
            for s in 0..<steps {
                pts.append(catmull(at(i - 1), at(i), at(i + 1), at(i + 2), Double(s) / Double(steps)))
                radii.append(tipped((Double(i) - Double(from) + Double(s) / Double(steps)) / Double(chain.count - 1 - from)))
                vs.append(0)
            }
        }
        let tipR = tipped(1)
        let tip = h[chain[chain.count - 1]]
        let last = pts[pts.count - 1]
        let tipDir = norm(sub(tip, last))
        pts.append(sub(tip, mul(tipDir, fmin(tipR, len(sub(tip, last)) * 0.8))))
        radii.append(tipR)
        vs.append(0)
        let first = m.count
        tube(&m, pts, radii, vs, 14, true, nil)
        let rings = (m.count - first) / 15
        if m.tip == nil { m.tip = [] }
        if m.along == nil { m.along = [] }
        if m.part == nil { m.part = [] }
        if m.face == nil { m.face = [] }
        for v in first..<m.count {
            let f = fmax(Double((v - first) / 15) - Double(inner), 0) / fmax(Double(rings - 1 - inner), 1)
            m.tip!.append(clamp((f - 0.86) / 0.14, 0, 1))
            m.along!.append(f)
            m.part!.append(Double(ci))
            let i = (v - first) / 15
            let dir = i < pts.count - 1 ? norm(sub(pts[Swift.min(pts.count - 1, i + 1)], pts[Swift.max(i - 1, 0)])) : tipDir
            m.face!.append(abs(dir.z))
        }
    }

    /// `arm3DSameFace`: whether two hands show the same face (palm or back) to the viewer, their knuckle lines turning
    /// the same way about the wrist.
    static func sameFace(_ a: [V3], _ b: [V3]) -> Bool {
        func z(_ h: [V3]) -> Double { (h[5].x - h[0].x) * (h[17].y - h[0].y) - (h[5].y - h[0].y) * (h[17].x - h[0].x) }
        return z(a) * z(b) > 0
    }

    /// The palm's own frame (`u` wrist to middle knuckle, `v` across it as long, toward the little finger's knuckle).
    fileprivate static func palmFrame(_ h: [V3]) -> (u: V3, v: V3, uu: Double) {
        let u = sub(h[9], h[0])
        var v = mul(norm(cross(norm(cross(u, sub(h[17], h[5]))), u)), len(u))
        if dot(v, sub(h[17], h[5])) < 0 { v = mul(v, -1) }
        return (u, v, dot(u, u))
    }

    /// `knucklesAcross`: the knuckles' extent across the palm (least, most), in the palm's own measure (as `palmRing`
    /// lays the outline).
    fileprivate static func knucklesAcross(_ h: [V3]) -> (Double, Double) {
        let (_, v, uu) = palmFrame(h)
        let bs = [5, 9, 13, 17].map { dot(sub(h[$0], h[0]), v) / uu }
        return (bs.reduce(Double.infinity, jsMin), bs.reduce(-Double.infinity, jsMax))
    }

    /// `narrowedPalm`: the drawn palm narrowed to the knuckles as `h` has them, where they lie closer together than on
    /// `drawn` (the hand the outline was drawn on): between two gestures a hand turning from one face to the other
    /// draws its knuckle line in to nothing and out again.
    fileprivate static func narrowedPalm(_ h: [V3], _ palm: [P2], _ drawn: [V3], _ amount: Double) -> [P2] {
        let (l0, h0) = knucklesAcross(drawn)
        let (l1, h1) = knucklesAcross(h)
        let k = (h1 - l1) / jsMax(1e-6, h0 - l0)
        // (`!(k < 0.97) || !(amount > 0)`: NaN leaves it as drawn.)
        if k.isNaN || k >= 0.97 || amount.isNaN || amount <= 0 { return palm }
        let c0 = (l0 + h0) / 2
        let c1 = (l1 + h1) / 2
        let by = (k / 0.97).squareRoot()
        // Comes on as the knuckles draw in past 0.97 (and as `amount` does).
        let g = fmin((0.97 - k) / 0.1, 1) * fmin(amount, 1)
        return palm.map { P2($0.x, $0.y + (c1 + ($0.y - c0) * by - $0.y) * g) }
    }

    /// `arm3DHandMesh`: the fingers, and the palm as a thick plate in the drawn palm's shape, set back a little so a
    /// finger is over it wherever the two meet. With `drawn` (the hand the palm was drawn on and how far between
    /// gestures it is, given only between them), the palm narrowed to the knuckles where they have drawn in, by that
    /// much, and the joins between palm and fingers closed up by as much.
    static func handMesh(_ d: Shape, _ p: Pose, palm: [P2]?, drawn: (hand: [V3], amount: Double)?) -> Mesh {
        var m = Mesh()
        m.along = []; m.tip = []; m.part = []; m.face = []
        let h = p.hand
        let size = len(sub(h[9], h[0]))
        let r = size * 0.085
        let between = drawn.map { clamp($0.amount, 0, 1) } ?? 0
        for (ci, chain) in handChains.enumerated() { finger(d, &m, h, ci, chain, r, between) }
        let thick = 1 + 0.6 * between
        let n = norm(cross(sub(h[5], h[0]), sub(h[17], h[0])))
        var across = norm(cross(n, sub(h[9], h[0])))
        if dot(across, sub(h[1], h[0])) < 0 { across = mul(across, -1) }
        let heel = fmax(size * wristWidth - r * 0.82, 0)
        let ring: [V3], rims: [Double]
        if let palm, palm.count >= 6 {
            let outline = drawn.map { narrowedPalm(h, palm, $0.hand, $0.amount) } ?? palm
            (ring, rims) = palmRing(h, n, outline, r, between)
        } else {
            ring = [add(h[0], mul(across, heel))] + [1, 5, 9, 13, 17].map { h[$0] } + [sub(h[0], mul(across, heel))]
            rims = [Double](repeating: r * 0.82, count: ring.count)
        }
        let c = mul(ring.reduce(V3.zero) { add($0, $1) }, 1 / Double(ring.count))
        let palmFrom = m.count
        for sgn in [1.0, -1.0] {
            let b = m.count
            // Between gestures thicker, nearer the fingers' roots.
            let off = mul(n, sgn * r * 0.8 * thick)
            m.push(add(c, off), mul(n, sgn), 0, 0)
            for q in ring { m.push(add(q, off), norm(add(mul(n, sgn), mul(norm(sub(q, c)), 0.6))), 0, 0) }
            // Wound so the plate's outer side is its front.
            let want = mul(n, sgn)
            for i in ring.indices {
                let i1 = UInt32(b + 1 + i), i2 = UInt32(b + 1 + (i + 1) % ring.count)
                let g = cross(sub(ring[i], c), sub(ring[(i + 1) % ring.count], c))
                if dot(g, want) < 0 {
                    m.idx.append(contentsOf: [UInt32(b), i1, i2])
                } else {
                    m.idx.append(contentsOf: [UInt32(b), i2, i1])
                }
            }
        }
        // The palm's edge, joining the two plates: as much thicker as they are apart.
        let closed = ring + [ring[0]]
        let closedRims = (rims + [rims[0]]).map { $0 * thick }
        tube(&m, closed, closedRims, [Double](repeating: 0, count: ring.count + 1), 12, false, nil)
        while m.part!.count < m.count {
            m.part!.append(5); m.along!.append(0); m.tip!.append(0); m.face!.append(0)
        }
        for i in palmFrom..<m.count { m.pos[i * 3 + 2] -= r * 1.2 }
        return m
    }

    /// `palmRing`: the drawn palm's outline in the palm's plane, taken in by the rim's thickness. `between` (0–1,
    /// between gestures) keeps a little past the knuckle line whatever the fingers do.
    static func palmRing(_ h: [V3], _ n: V3, _ outline: [P2], _ r: Double, _ between: Double) -> (ring: [V3], rims: [Double]) {
        let (u, v, uu) = palmFrame(h)
        struct Knuckle { let a, b, keep: Double }
        let unsorted = [5, 9, 13, 17].map { j -> Knuckle in
            let k = sub(h[j], h[0])
            let bone = norm(sub(h[j + 1], h[j]))
            return Knuckle(a: dot(k, u) / uu, b: dot(k, v) / uu, keep: 1 - smoothstep(0.2, 0.7, abs(dot(bone, n))))
        }
        let kn = stableTotalOrder(unsorted.map(\.b)).map { unsorted[$0] }
        func knAt(_ b: Double) -> Knuckle {
            if b <= kn[0].b { return kn[0] }
            for i in 0..<(kn.count - 1) {
                let p = kn[i], q = kn[i + 1]
                if b <= q.b {
                    let t = (b - p.b) / fmax(q.b - p.b, 1e-6)
                    return Knuckle(a: p.a + (q.a - p.a) * t, b: b, keep: p.keep + (q.keep - p.keep) * t)
                }
            }
            return kn[kn.count - 1]
        }
        let lo = kn[0], hi = kn[kn.count - 1]
        func onPlane(_ j: Int) -> P2 { P2(dot(sub(h[j], h[0]), u) / uu, dot(sub(h[j], h[0]), v) / uu) }
        let t0 = onPlane(2), t1 = onPlane(5)
        let ca = outline.reduce(0.0) { $0 + $1.x } / Double(outline.count)
        let cb = outline.reduce(0.0) { $0 + $1.y } / Double(outline.count)
        let filled = outline.map { q -> P2 in
            let da = q.x - ca, db = q.y - cb
            let ea = t1.x - t0.x, eb = t1.y - t0.y
            let den = da * eb - db * ea
            if abs(den) < 1e-9 { return q }
            let s = ((t0.x - ca) * eb - (t0.y - cb) * ea) / den
            let t = ((t0.x - ca) * db - (t0.y - cb) * da) / den
            return t >= 0 && t <= 1 && s > 1 ? P2(ca + da * s, cb + db * s) : q
        }
        let rims = filled.map { r * 0.82 * (1 - 0.6 * smoothstep(0, 0.08, $0.x - knAt($0.y).a)) }
        let pts = filled.map { q -> V3 in
            let k = knAt(q.y)
            let past = q.x > k.a
            var a2 = q.x
            if past { a2 = k.a + jsMax((q.x - k.a) * k.keep, jsMin(q.x - k.a, between * 0.9 * r / uu.squareRoot())) }
            var b2 = q.y
            if past && q.y > hi.b {
                b2 = hi.b + (q.y - hi.b) * hi.keep
            } else if past && q.y < lo.b {
                b2 = lo.b + (q.y - lo.b) * lo.keep
            }
            return add(h[0], add(mul(u, a2), mul(v, b2)))
        }
        let mid = mul(pts.reduce(V3.zero) { add($0, $1) }, 1 / Double(pts.count))
        let ring = pts.indices.map { i -> V3 in
            let dq = len(sub(pts[i], mid))
            return add(mid, mul(sub(pts[i], mid), fmax(1 - rims[i] / fmax(dq, 1e-6), 0.3)))
        }
        return (ring, rims)
    }
}
