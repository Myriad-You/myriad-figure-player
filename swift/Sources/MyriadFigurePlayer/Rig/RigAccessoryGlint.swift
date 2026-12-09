import Foundation

/// accessoryGlintSpots.ts and accessoryGlint.ts: jewellery catching the light. The few highlights painted on an earring,
/// a hair ornament or a necklace are found in the layer's own pixels when the package is loaded; now and then one of them
/// flares into a small four-pointed star and fades. It glints as the piece moves (her head turning, the earring
/// swinging) and once in a while when she is still; two at most at once across the figure. The star is a square drawn
/// right after its piece, in the piece's own frame and carried by its transform, so it swings, turns and fades with it,
/// and what is drawn over the piece covers it.
///
/// Values follow the reference's arithmetic: its Float32Arrays are Float here, the rest Double, and `Math.hypot` is its
/// own (`jsHypot`).
public enum RigAccessoryGlint {
    /// The roles that glint: what is worn as jewellery.
    public static let roles: Set<String> = ["earwear","headwear","neckwear"]
    static let lightness = 215.0, saturation = 80.0, contrast = 25.0, surroundSigma = 3.0
    static let solidAlpha: UInt8 = 200, maxShare = 0.03, minPixels = 3, minSolidity = 0.75, inset = 2
    static let maxSpots = 2, minSpacing = 0.15, nextShare = 0.7, pattern = 5

    public struct Spot: Equatable, Sendable {
        /// Its centre on the canvas at rest, its radius there, its own colour (straight, 0–1), how strongly it stands out.
        public let x, y, radius: Double, color: SIMD3<Double>, score: Double
        public init(x: Double, y: Double, radius: Double, color: SIMD3<Double>, score: Double) { self.x = x; self.y = y; self.radius = radius; self.color = color; self.score = score }
    }

    /// `Math.hypot` of two numbers as the reference runtime computes it: scaled by the larger, squares summed with Kahan's
    /// compensation.
    static func jsHypot(_ a: Double, _ b: Double) -> Double {
        let (a, b) = (abs(a), abs(b))
        if a.isInfinite || b.isInfinite { return .infinity }
        if a.isNaN || b.isNaN { return .nan }
        let m = max(a,b)
        if m == 0 { return 0 }
        var sum = 0.0, compensation = 0.0
        for v in [a,b] {
            let n = v / m, summand = n * n - compensation, preliminary = sum + summand
            compensation = (preliminary - sum) - summand; sum = preliminary
        }
        return sum.squareRoot() * m
    }

    /// findAccessoryGlintSpots: the highlights worth a glint on a layer of `role` drawn at `rect` (x, y, w, h) on the
    /// canvas, from its pixels as cropped from the atlas (straight RGBA); strongest first.
    public static func spots(role: String, rect: (x: Double, y: Double, w: Double, h: Double), image: RigContactRaster?) -> [Spot] {
        guard let image, roles.contains(role), rect.w > 0, rect.h > 0 else { return [] }
        let width = image.width, height = image.height, count = width * height, pixels = image.pixels
        guard count > 0, pixels.count >= count * 4 else { return [] }
        var solid = [UInt8](repeating: 0,count: count), light = [Float](repeating: 0,count: count)
        var weighted = [Float](repeating: 0,count: count), cover = [Float](repeating: 0,count: count), solidCount = 0
        for i in 0..<count {
            let o = i * 4
            light[i] = Float(lStar(pixels[o],pixels[o + 1],pixels[o + 2]))
            if pixels[o + 3] > solidAlpha { solid[i] = 1; cover[i] = 1; weighted[i] = light[i]; solidCount += 1 }
        }
        guard solidCount > 0 else { return [] }
        let surround = blur(weighted,width,height,surroundSigma), surroundCover = blur(cover,width,height,surroundSigma)
        var candidate = [UInt8](repeating: 0,count: count), standOut = [Float](repeating: 0,count: count)
        for i in 0..<count where solid[i] != 0 && Double(light[i]) > lightness {
            let o = i * 4
            if hsvSaturation(pixels[o],pixels[o + 1],pixels[o + 2]) >= saturation { continue }
            let around = surroundCover[i] > 0 ? Double(surround[i]) / Double(surroundCover[i]) : 0
            standOut[i] = Float(Double(light[i]) - around)
            if Double(standOut[i]) > contrast { candidate[i] = 1 }
        }
        let inside = shrink(solid,width,height,inset)
        let scaleX = rect.w / Double(width), scaleY = rect.h / Double(height)
        var found: [Spot] = []
        for piece in pieces(candidate,width,height) {
            if piece.count < minPixels || Double(piece.count) > max(Double(minPixels),Double(solidCount) * maxShare) { continue }
            if !piece.allSatisfy({ inside[$0] != 0 }) || solidity(piece,width) < minSolidity { continue }
            var x = 0.0, y = 0.0, out = 0.0, color = SIMD3<Double>.zero
            for i in piece {
                x += Double(i % width) + 0.5; y += Double(i / width) + 0.5; out += Double(standOut[i])
                for c in 0..<3 { color[c] += Double(pixels[i * 4 + c]) / 255 }
            }
            let n = Double(piece.count)
            found.append(.init(x: rect.x + (x / n) * scaleX,y: rect.y + (y / n) * scaleY,radius: (n / .pi).squareRoot() * (scaleX * scaleY).squareRoot(),
                               color: color / n,score: (out / n) * n.squareRoot()))
        }
        // Stable, as the reference runtime's sort.
        found = found.enumerated().sorted { $0.element.score != $1.element.score ? $0.element.score > $1.element.score : $0.offset < $1.offset }.map(\.element)
        if let first = found.first, found.filter({ $0.score >= first.score * nextShare }).count >= pattern { return [] }
        let spacing = minSpacing * jsHypot(rect.w,rect.h)
        var kept: [Spot] = []
        for spot in found {
            if kept.count >= maxSpots || (!kept.isEmpty && spot.score < kept[0].score * nextShare) { break }
            if kept.allSatisfy({ jsHypot($0.x - spot.x,$0.y - spot.y) >= spacing }) { kept.append(spot) }
        }
        return kept
    }

    /// Where a point lies in a mesh at rest: a triangle (its first index's place in the indices) and its weights there.
    public struct Place: Equatable, Sendable { public let triangle: Int, weights: SIMD3<Double> }

    /// placeInMesh: the triangle of `indices` over `rest` that holds (x, y), or the nearest one; nil without any.
    public static func place(rest: [SIMD2<Float>], indices: [UInt16], x: Double, y: Double) -> Place? {
        var best: Place?, bestOutside = Double.infinity, t = 0
        while t + 2 < indices.count {
            defer { t += 3 }
            let (ia, ib, ic) = (Int(indices[t]),Int(indices[t + 1]),Int(indices[t + 2]))
            guard ia < rest.count, ib < rest.count, ic < rest.count else { continue }
            let ax = Double(rest[ia].x), ay = Double(rest[ia].y)
            let v0x = Double(rest[ib].x) - ax, v0y = Double(rest[ib].y) - ay, v1x = Double(rest[ic].x) - ax, v1y = Double(rest[ic].y) - ay
            let denominator = v0x * v1y - v1x * v0y
            if abs(denominator) < 1e-9 { continue }
            let px = x - ax, py = y - ay
            let u = (px * v1y - v1x * py) / denominator, v = (v0x * py - px * v0y) / denominator, w = 1 - u - v
            let outside = max(0,-u) + max(0,-v) + max(0,-w)
            if outside < bestOutside {
                bestOutside = outside; best = .init(triangle: t,weights: SIMD3(w,u,v))
                if outside == 0 { break }
            }
        }
        return best
    }

    /// pointAt: the place's point in `positions` (moved as `rest` was laid out).
    public static func point(_ positions: [SIMD2<Float>], _ indices: [UInt16], _ place: Place) -> SIMD2<Double> {
        let a = positions[Int(indices[place.triangle])], b = positions[Int(indices[place.triangle + 1])], c = positions[Int(indices[place.triangle + 2])]
        let w = place.weights
        return SIMD2(Double(a.x) * w.x + Double(b.x) * w.y + Double(c.x) * w.z,Double(a.y) * w.x + Double(b.y) * w.y + Double(c.y) * w.z)
    }

    static func pieces(_ mask: [UInt8], _ width: Int, _ height: Int) -> [[Int]] {
        let count = width * height
        var seen = [UInt8](repeating: 0,count: mask.count), stack: [Int] = [], result: [[Int]] = []
        for start in mask.indices where mask[start] != 0 && seen[start] == 0 {
            var piece: [Int] = []
            seen[start] = 1; stack.append(start)
            while let i = stack.popLast() {
                piece.append(i)
                let x = i % width
                for next in [x > 0 ? i - 1 : -1,x < width - 1 ? i + 1 : -1,i - width,i + width] {
                    if next < 0 || next >= count || seen[next] != 0 || mask[next] == 0 { continue }
                    seen[next] = 1; stack.append(next)
                }
            }
            result.append(piece)
        }
        return result
    }

    static func shrink(_ mask: [UInt8], _ width: Int, _ height: Int, _ by: Int) -> [UInt8] {
        var current = mask
        for _ in 0..<by {
            var next = [UInt8](repeating: 0,count: current.count)
            for y in 0..<height {
                for x in 0..<width {
                    let i = y * width + x
                    if current[i] == 0 || x == 0 || y == 0 || x == width - 1 || y == height - 1 { continue }
                    next[i] = current[i - 1] & current[i + 1] & current[i - width] & current[i + width]
                        & current[i - width - 1] & current[i - width + 1] & current[i + width - 1] & current[i + width + 1]
                }
            }
            current = next
        }
        return current
    }

    /// A separable Gaussian, edges clamped, through Float as the reference's arrays hold it.
    static func blur(_ image: [Float], _ width: Int, _ height: Int, _ sigma: Double) -> [Float] {
        let radius = Int((sigma * 3).rounded(.up))
        var kernel = [Float](repeating: 0,count: radius * 2 + 1), sum = 0.0
        for i in -radius...radius {
            let value = exp(-Double(i * i) / (2 * sigma * sigma))
            kernel[i + radius] = Float(value); sum += value
        }
        for i in kernel.indices { kernel[i] = Float(Double(kernel[i]) / sum) }
        var across = [Float](repeating: 0,count: image.count), out = across
        for y in 0..<height {
            for x in 0..<width {
                var value = 0.0
                for i in -radius...radius { value += Double(image[y * width + min(width - 1,max(0,x + i))]) * Double(kernel[i + radius]) }
                across[y * width + x] = Float(value)
            }
        }
        for y in 0..<height {
            for x in 0..<width {
                var value = 0.0
                for i in -radius...radius { value += Double(across[min(height - 1,max(0,y + i)) * width + x]) * Double(kernel[i + radius]) }
                out[y * width + x] = Float(value)
            }
        }
        return out
    }

    /// The piece's area over the area of the convex hull of its pixels' squares.
    static func solidity(_ piece: [Int], _ width: Int) -> Double {
        var corners: [SIMD2<Int>] = []
        corners.reserveCapacity(piece.count * 4)
        for i in piece { let x = i % width, y = i / width; corners += [SIMD2(x,y),SIMD2(x + 1,y),SIMD2(x,y + 1),SIMD2(x + 1,y + 1)] }
        corners.sort { $0.x != $1.x ? $0.x < $1.x : $0.y < $1.y }
        func cross(_ o: SIMD2<Int>, _ a: SIMD2<Int>, _ b: SIMD2<Int>) -> Int { (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x) }
        func hull(_ points: [SIMD2<Int>]) -> [SIMD2<Int>] {
            var chain: [SIMD2<Int>] = []
            for p in points {
                while chain.count >= 2, cross(chain[chain.count - 2],chain[chain.count - 1],p) <= 0 { chain.removeLast() }
                chain.append(p)
            }
            return Array(chain.dropLast())
        }
        let outline = hull(corners) + hull(corners.reversed())
        var area = 0
        for (i, a) in outline.enumerated() { let b = outline[(i + 1) % outline.count]; area += a.x * b.y - b.x * a.y }
        return area != 0 ? Double(piece.count) / (Double(abs(area)) / 2) : 0
    }

    /// CIE L* of an sRGB colour, as 0–255.
    static func lStar(_ r: UInt8, _ g: UInt8, _ b: UInt8) -> Double {
        func linear(_ c: UInt8) -> Double { let c = Double(c) / 255; return c <= 0.04045 ? c / 12.92 : pow((c + 0.055) / 1.055,2.4) }
        let y = 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
        let f = y > 216.0 / 24389.0 ? cbrt(y) : (24389.0 / 27.0 * y + 16) / 116
        return (116 * f - 16) * 2.55
    }

    /// HSV saturation, as 0–255.
    static func hsvSaturation(_ r: UInt8, _ g: UInt8, _ b: UInt8) -> Double {
        let m = Double(max(r,g,b))
        return m == 0 ? 0 : (m - Double(min(r,g,b))) / m * 255
    }

    static let rise = 0.09, hold = 0.05, fall = 0.31, duration = rise + hold + fall
    static let peak = 0.9, startSize = 0.4, endSize = 0.7
    static let reach = 6.0, minReach = 0.04, maxReach = 0.08, tint = 0.3
    static let idleMin = 6.0, idleMax = 14.0, firstMin = 3.0, firstMax = 8.0
    static let budget = 3.0, refill = 6.0, sweep = 10.0, sweepFloor = 0.04
    static let cooldown = 1.5, stagger = 0.4, maxAtOnce = 2, jump = 0.5
    /// The star texture's size, in pixels.
    public static let starSize = 64

    /// glintEnvelope: how bright and how large a glint `elapsed` seconds into it is; 0 before and after.
    public static func envelope(_ elapsed: Double) -> (strength: Double, size: Double) {
        if !(elapsed >= 0) || elapsed >= duration { return (0,0) }
        if elapsed < rise {
            let k = elapsed / rise, eased = 1 - (1 - k) * (1 - k)
            return (peak * eased,startSize + (1 - startSize) * eased)
        }
        if elapsed < rise + hold { return (peak,1) }
        let k = (elapsed - rise - hold) / fall
        return (peak * (1 - k) * (1 - k),1 - (1 - endSize) * k)
    }

    /// glintStarPixels: the star, premultiplied white RGBA: a soft core, a halo, a long upright ray and a shorter level one.
    public static func starPixels(size: Int = starSize) -> [UInt8] {
        var pixels = [UInt8](repeating: 0,count: size * size * 4)
        func ray(_ across: Double, _ along: Double, _ length: Double) -> Double {
            let t = abs(along) / length
            if t >= 1 { return 0 }
            let width = max(0.006,0.07 * (1 - t))
            return exp(-((across / width) * (across / width))) * pow(1 - t,1.2)
        }
        for y in 0..<size {
            for x in 0..<size {
                let u = ((Double(x) + 0.5) / Double(size)) * 2 - 1, v = ((Double(y) + 0.5) / Double(size)) * 2 - 1, r2 = u * u + v * v
                let core = exp(-r2 / (2 * 0.12 * 0.12)), halo = 0.25 * exp(-r2 / (2 * 0.3 * 0.3))
                let value = min(1,core + halo + max(ray(u,v,1),ray(v,u,0.6)))
                let level = UInt8((value * 255 + 0.5).rounded(.down))
                for c in 0..<4 { pixels[(y * size + x) * 4 + c] = level }
            }
        }
        return pixels
    }

    /// figureLightRandom, kept as a value.
    struct Random: Sendable {
        var state: UInt32
        mutating func next() -> Double {
            state = state &+ 0x6D2B79F5
            var t = (state ^ (state >> 15)) &* (1 | state)
            t = (t &+ ((t ^ (t >> 7)) &* (61 | t))) ^ t
            return Double(t ^ (t >> 14)) / 4294967296
        }
    }

    /// seedOf: FNV-1a over the name's UTF-16 units.
    static func seed(_ name: String) -> UInt32 { name.utf16.reduce(0x811C9DC5 as UInt32) { ($0 ^ UInt32($1)) &* 0x01000193 } }

    /// A glint to draw right after its piece: its square's corners in the piece's own frame (top left, top right, bottom
    /// left, bottom right), how opaque (its piece's opacity in it) and its colour multiple (its piece's in it).
    public struct Draw: Equatable, Sendable {
        public let layerID: Int, corners: [SIMD2<Float>], opacity: Double, multiply: SIMD3<Float>
    }

    /// What a piece's glints read of it this frame.
    public struct Piece: Sendable {
        public let id: Int, deformed: [SIMD2<Float>], transform: [Float], opacity: Double, multiply: SIMD3<Float>
        public init(id: Int, deformed: [SIMD2<Float>], transform: [Float], opacity: Double, multiply: SIMD3<Float>) {
            self.id = id; self.deformed = deformed; self.transform = transform; self.opacity = opacity; self.multiply = multiply
        }
    }

    /// Anime25DAccessoryGlints: her jewellery's glints across the figure.
    public struct Glints: Sendable {
        struct OnMesh: Sendable { let spot: Spot, place: Place, tint: SIMD3<Double> }
        struct Shining: Sendable {
            let id: Int, indices: [UInt16], spots: [OnMesh]
            var random: Random, sweep: Double, last: SIMD2<Double>? = nil, cooldownUntil = 0.0, glint: (spot: Int, start: Double)? = nil
        }
        var pieces: [Shining] = []
        let faceWidth: Double
        var lastStart = -Double.infinity, lastTime: Double?, budget = RigAccessoryGlint.budget, nextIdle = Double.infinity
        var random: Random?
        /// What showed last, kept through a frame without a time (the reference leaves its followers).
        var shown: [Draw] = []

        /// For the pieces `found` (layer id, name, its rest and triangles, its spots), in drawing order; `faceWidth` her face's.
        public init(found: [(id: Int, name: String, rest: [SIMD2<Float>], indices: [UInt16], spots: [Spot])], faceWidth: Double) {
            self.faceWidth = faceWidth
            guard faceWidth > 0 else { return }
            var names: [String] = []
            for f in found {
                let spots = f.spots.compactMap { spot in RigAccessoryGlint.place(rest: f.rest,indices: f.indices,x: spot.x,y: spot.y).map { OnMesh(spot: spot,place: $0,tint: SIMD3(repeating: 1 - tint) + tint * spot.color) } }
                if spots.isEmpty { continue }
                var random = Random(state: seed(f.name))
                let sweep = random.next()
                names.append(f.name)
                pieces.append(.init(id: f.id,indices: f.indices,spots: spots,random: random,sweep: sweep))
            }
            if !pieces.isEmpty { random = Random(state: seed(names.joined(separator: "\n"))) }
        }

        /// Whether any piece of hers can glint.
        public var shining: Bool { !pieces.isEmpty }

        mutating func nextRandom() -> Double { random?.next() ?? 0 }

        /// update: moves the glints on to `time` (her own seconds) once she is deformed for it: starts the ones due, places
        /// and fades the ones under way. The glints showing, each to draw right after its piece.
        public mutating func update(time: Double, pieces frame: [Int:Piece]) -> [Draw] {
            guard !pieces.isEmpty else { return [] }
            guard time.isFinite else { return shown }
            if lastTime == nil || time < lastTime! {
                lastTime = time; budget = RigAccessoryGlint.budget
                nextIdle = time + firstMin + (firstMax - firstMin) * nextRandom()
                lastStart = -.infinity
                for i in pieces.indices { pieces[i].glint = nil; pieces[i].cooldownUntil = time; pieces[i].last = nil }
            }
            let dt = time - lastTime!
            lastTime = time
            budget = min(RigAccessoryGlint.budget,budget + dt / refill)
            var showing = 0
            for i in pieces.indices {
                if let g = pieces[i].glint, time - g.start >= duration { pieces[i].glint = nil }
                if pieces[i].glint != nil { showing += 1 }
            }
            func ready(_ p: Shining) -> Bool { p.glint == nil && time >= p.cooldownUntil && (frame[p.id]?.opacity ?? 0) > 0.05 }
            func room() -> Bool { showing < maxAtOnce && time - lastStart >= stagger && budget >= 1 }
            func start(_ i: Int) {
                let spot = Self.pick(&pieces[i])
                pieces[i].glint = (spot,time); pieces[i].cooldownUntil = time + cooldown
                lastStart = time; budget -= 1; showing += 1
            }
            for i in pieces.indices {
                pieces[i].sweep += max(0,movement(i,frame) - sweepFloor * dt) * sweep
                if pieces[i].sweep < 1 { continue }
                pieces[i].sweep -= pieces[i].sweep.rounded(.down)
                if ready(pieces[i]) && room() { start(i) }
            }
            if time >= nextIdle {
                let candidates = room() ? pieces.indices.filter { ready(pieces[$0]) } : []
                if candidates.isEmpty { nextIdle = time + stagger }
                else {
                    start(pickPiece(candidates))
                    nextIdle = time + idleMin + (idleMax - idleMin) * nextRandom()
                }
            }
            shown = pieces.compactMap { present($0,time,frame) }
            return shown
        }

        mutating func pickPiece(_ candidates: [Int]) -> Int {
            let total = candidates.reduce(0.0) { $0 + pieces[$1].spots[0].spot.score }
            var left = nextRandom() * total
            for i in candidates {
                left -= pieces[i].spots[0].spot.score
                if left <= 0 { return i }
            }
            return candidates[0]
        }

        static func pick(_ piece: inout Shining) -> Int {
            let total = piece.spots.reduce(0.0) { $0 + $1.spot.score }
            var left = piece.random.next() * total
            for (i, s) in piece.spots.enumerated() {
                left -= s.spot.score
                if left <= 0 { return i }
            }
            return 0
        }

        /// How far the piece's first highlight moved since the last frame, as a share of her face's width.
        mutating func movement(_ i: Int, _ frame: [Int:Piece]) -> Double {
            guard let f = frame[pieces[i].id], f.transform.count >= 9 else { return 0 }
            let at = point(f.deformed,pieces[i].indices,pieces[i].spots[0].place), m = f.transform
            let x = Double(m[0]) * at.x + Double(m[3]) * at.y + Double(m[6]), y = Double(m[1]) * at.x + Double(m[4]) * at.y + Double(m[7])
            let last = pieces[i].last
            pieces[i].last = SIMD2(x,y)
            guard let last else { return 0 }
            let moved = jsHypot(x - last.x,y - last.y) / faceWidth
            return moved < jump && moved.isFinite ? moved : 0
        }

        func present(_ piece: Shining, _ time: Double, _ frame: [Int:Piece]) -> Draw? {
            guard let g = piece.glint, let f = frame[piece.id] else { return nil }
            let (strength, size) = envelope(time - g.start)
            guard strength > 0 else { return nil }
            let on = piece.spots[g.spot]
            let r = min(maxReach * faceWidth,max(minReach * faceWidth,reach * on.spot.radius)) * size
            let at = point(f.deformed,piece.indices,on.place)
            // Float32Array, as the reference's quad positions are.
            let corners = [SIMD2(Float(at.x - r),Float(at.y - r)),SIMD2(Float(at.x + r),Float(at.y - r)),SIMD2(Float(at.x - r),Float(at.y + r)),SIMD2(Float(at.x + r),Float(at.y + r))]
            let multiply = SIMD3<Float>(Float(on.tint.x * Double(f.multiply.x)),Float(on.tint.y * Double(f.multiply.y)),Float(on.tint.z * Double(f.multiply.z)))
            return .init(layerID: piece.id,corners: corners,opacity: strength * f.opacity,multiply: multiply)
        }
    }
}
