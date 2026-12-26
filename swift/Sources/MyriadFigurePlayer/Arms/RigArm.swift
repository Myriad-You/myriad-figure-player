import Foundation

public struct RigArm: Codable, Sendable {
    public struct Joint: Codable, Sendable, Equatable {
        public let x, y: Double
        public init(x: Double, y: Double) { self.x = x; self.y = y }
    }
    public let outward: Int
    public let pivotX, pivotY, radius, reach, length, scale: Double
    public let cutY: Double?
    public let drape: Bool
    public let elbow, wrist: Joint?
    public init(outward: Int, pivotX: Double, pivotY: Double, radius: Double, reach: Double, length: Double, scale: Double, cutY: Double?, drape: Bool, elbow: Joint? = nil, wrist: Joint? = nil) {
        self.outward = outward; self.pivotX = pivotX; self.pivotY = pivotY; self.radius = radius; self.reach = reach; self.length = length; self.scale = scale
        self.cutY = cutY; self.drape = drape; self.elbow = elbow; self.wrist = wrist
    }
    public static let shrug = 8.0, cutBand = 0.45
    /// `largestPatch`: the pixels of the largest patch of `marked`, rows of `width`: touching side by side or up and down.
    static func largestPatch(_ marked: [Bool], width: Int) -> Int {
        var left = marked, open: [Int] = [], largest = 0
        for start in left.indices where left[start] {
            left[start] = false; open.append(start)
            var size = 0
            while let at = open.popLast() {
                size += 1
                let x = at % width
                for next in [x > 0 ? at - 1 : -1, x < width - 1 ? at + 1 : -1, at - width, at + width] where left.indices.contains(next) && left[next] {
                    left[next] = false; open.append(next)
                }
            }
            largest = max(largest, size)
        }
        return largest
    }
    public static func bind(layer: RigLayerBounds, image: RigContactRaster?, anchors: RigContactAnchors, contentBottom: Double) -> Self? {
        guard let image, image.valid, image.width >= 2, image.height >= 2, layer.valid, layer.side == "L" || layer.side == "R" else { return nil }
        let face = anchors.face, fw = face.x1 - face.x0, fh = face.y1 - face.y0
        guard [fw, fh, anchors.neckPivot.x, anchors.neckBottom, contentBottom].allSatisfy(\.isFinite), fw > 0, fh > 0 else { return nil }
        let w = image.width, h = image.height, sx = layer.w / Double(w), sy = layer.h / Double(h)
        let found = anchors.skeleton?.joints["shoulder" + layer.side!]
        let shoulderX = found?.x ?? (anchors.neckPivot.x + (layer.side == "L" ? -1.0 : 1.0) * fw * 0.72)
        let shoulderY = found?.y ?? (anchors.neckBottom + fh * 0.04), shoulderTop = anchors.neckBottom - fh * 0.05
        var nearest = Double.infinity, hitX = -1, hitY = -1, area = 0
        for y in 0..<h {
            let above = layer.y + (Double(y) + 0.5) * sy < shoulderTop
            for x in 0..<w where image.opaque(x, y) {
                area += 1
                if above { continue }
                let distance = hypot(layer.x + (Double(x) + 0.5) * sx - shoulderX, layer.y + (Double(y) + 0.5) * sy - shoulderY)
                if distance < nearest { nearest = distance; hitX = x; hitY = y }
            }
        }
        guard area >= 16, hitX >= 0 else { return nil }
        func run(_ y: Int) -> (Int, Int)? {
            var seed = -1
            for d in 0..<w {
                if hitX - d >= 0, image.opaque(hitX - d, y) { seed = hitX - d }
                else if hitX + d < w, image.opaque(hitX + d, y) { seed = hitX + d }
                if seed >= 0 { break }
            }
            guard seed >= 0 else { return nil }
            var left = seed, right = seed
            while left > 0 && image.opaque(left - 1, y) { left -= 1 }
            while right < w - 1 && image.opaque(right + 1, y) { right += 1 }
            return (left, right)
        }
        let girth = run(min(h - 1, hitY + max(1, Int((Double(h) * 0.06).rounded())))) ?? (hitX, hitX)
        let radius = max(2, Double(girth.1 - girth.0 + 1) * sx / 2)
        // Saturate before conversion: valid but extremely thin raster scales must not overflow Int.
        let jointDelta = min(Double(h), (radius * 0.7 / sy).rounded())
        let jointRow = min(h - 1, hitY + Int(jointDelta)), span = run(min(h - 1, hitY + Int(jointDelta))) ?? girth
        let onSleeve = found.map { $0.x >= layer.x - radius && $0.x <= layer.x + layer.w + radius && $0.y >= layer.y - radius && $0.y <= layer.y + layer.h } ?? false
        let px = onSleeve ? found!.x : layer.x + Double(span.0 + span.1 + 1) / 2 * sx
        let py = onSleeve ? found!.y : layer.y + (Double(jointRow) + 0.5) * sy
        var raised = 0
        let raisedLimit = Int(max(0, min(Double(h), floor((py - radius - layer.y) / sy))))
        for y in 0..<raisedLimit { for x in 0..<w where image.opaque(x, y) { raised += 1 } }
        let posed = Double(raised) / Double(area) > 0.05
        var cutColumns = 0
        for x in 0..<w where image.opaque(x, max(0, h - 2)) && image.opaque(x, max(0, h - 4)) { cutColumns += 1 }
        let cut = abs(layer.y + layer.h - contentBottom) <= 0.5 && Double(cutColumns) * sx >= radius * 0.5
        var lower = 0
        let lowerStart = Int(max(0, min(Double(h), floor((py + (layer.y + layer.h - py) * 0.5 - layer.y) / sy))))
        var skin = [Bool](repeating: false, count: (h - lowerStart) * w)
        for y in lowerStart..<h { for x in 0..<w where image.opaque(x, y) {
            lower += 1; let i = (y * w + x) * 4
            if RigShoulder.isSkinTone(Int(image.pixels[i]), Int(image.pixels[i + 1]), Int(image.pixels[i + 2])) { skin[(y - lowerStart) * w + x] = true }
        } }
        // One patch of skin is a hand or a forearm showing; the many small spots of a pale printed fabric are not.
        let drape = !posed && lower > 0 && Double(largestPatch(skin, width: w)) / Double(lower) < 0.05
        // armRig.ts:187: elbow and wrist wherever the arm is posed, inside the sleeve's box, a bone apart, with drawing past each.
        func inBox(_ x: Double, _ y: Double) -> Bool {
            x >= layer.x - radius * 0.5 && x <= layer.x + layer.w + radius * 0.5 && y >= layer.y - radius * 0.5 && y <= layer.y + layer.h + radius * 0.5
        }
        func pastJoint(_ jx: Double, _ jy: Double, _ dx: Double, _ dy: Double, _ beyond: Double) -> Int {
            let length = hypot(dx,dy)
            guard length > 0 else { return 0 }
            var count = 0
            for y in 0..<h { for x in 0..<w where image.opaque(x, y) {
                if ((layer.x + (Double(x) + 0.5) * sx - jx) * dx + (layer.y + (Double(y) + 0.5) * sy - jy) * dy) / length > beyond { count += 1 }
            } }
            return count
        }
        func shown(_ pixels: Int) -> Bool { Double(pixels) * sx * sy >= radius * radius * 0.5 }
        let elbowJoint = anchors.skeleton?.joints["elbow" + layer.side!], wristJoint = anchors.skeleton?.joints["wrist" + layer.side!]
        var elbow: Joint?
        if !cut, let e = elbowJoint, inBox(e.x,e.y), hypot(e.x - px,e.y - py) > radius * 1.5 {
            let ahead = wristJoint.map { ($0.x - e.x,$0.y - e.y) } ?? (e.x - px,e.y - py)
            if shown(pastJoint(e.x,e.y,ahead.0,ahead.1,radius * 0.5)) { elbow = Joint(x: e.x,y: e.y) }
        }
        // A hand hidden in a draped sleeve is cloth, which trails on its own.
        var wrist: Joint?
        if let elbow, !drape, let j = wristJoint, inBox(j.x,j.y), hypot(j.x - elbow.x,j.y - elbow.y) > radius,
           shown(pastJoint(j.x,j.y,j.x - elbow.x,j.y - elbow.y,radius * 0.25)) { wrist = Joint(x: j.x,y: j.y) }
        return Self(outward: layer.side == "L" ? 1 : -1, pivotX: px, pivotY: py, radius: radius, reach: max(layer.y + layer.h - py, fh * 2.2), length: layer.y + layer.h - py, scale: posed ? 0.3 : 1, cutY: cut ? layer.y + layer.h : nil, drape: drape, elbow: elbow, wrist: wrist)
    }
    public func drapeWeight(y: Double) -> Double { drape ? RigShell.smooth((y - pivotY - length * 0.35) / (length * (1 - 0.35))) : 0 }
    /// armRig.ts:251 armSegmentShares: a point's share of the forearm's and the hand's own turns, by the nearer bone,
    /// blended across the joint's thickness; holds for a hanging, bent or raised arm.
    public func segmentShares(x: Double, y: Double) -> (fore: Double, hand: Double) {
        guard let elbow else { return (0,0) }
        let aheadX = wrist.map { $0.x - elbow.x } ?? elbow.x - pivotX, aheadY = wrist.map { $0.y - elbow.y } ?? elbow.y - pivotY
        let band = max(1,radius), upper = Self.segmentDistance(x,y,pivotX,pivotY,elbow.x,elbow.y)
        let fore = RigShell.smooth((upper - Self.rayDistance(x,y,elbow.x,elbow.y,aheadX,aheadY)) / band + 0.5)
        guard let wrist else { return (fore,0) }
        let forearm = Self.segmentDistance(x,y,elbow.x,elbow.y,wrist.x,wrist.y)
        return (fore,RigShell.smooth((forearm - Self.rayDistance(x,y,wrist.x,wrist.y,aheadX,aheadY)) / max(1,band * 0.6) + 0.5))
    }
    /// secondaryDeformation.ts armShares: the shares bound with the mesh, or worked out for a point bound without one.
    public func segmentShares(mesh: Mesh?, vertex: Int, x: Double, y: Double) -> (fore: Double, hand: Double) {
        if let mesh, vertex >= 0, vertex < mesh.fore.count { return (Double(mesh.fore[vertex]),Double(mesh.hand[vertex])) }
        return segmentShares(x: x,y: y)
    }
    private static func segmentDistance(_ x: Double, _ y: Double, _ ax: Double, _ ay: Double, _ bx: Double, _ by: Double) -> Double {
        let dx = bx - ax, dy = by - ay, length2 = dx * dx + dy * dy
        let t = length2 > 0 ? max(0,min(1,((x - ax) * dx + (y - ay) * dy) / length2)) : 0
        return hypot(x - ax - dx * t,y - ay - dy * t)
    }
    /// Distance to the ray from (ax, ay) along (dx, dy).
    private static func rayDistance(_ x: Double, _ y: Double, _ ax: Double, _ ay: Double, _ dx: Double, _ dy: Double) -> Double {
        let length2 = dx * dx + dy * dy
        let t = length2 > 0 ? max(0,((x - ax) * dx + (y - ay) * dy) / length2) : 0
        return hypot(x - ax - dx * t,y - ay - dy * t)
    }
    /// secondaryDeformation.ts:477: a forearm reached toward the viewer is drawn shorter, its hand nearer and larger;
    /// then the hand turns about the (moved) wrist and the forearm about the elbow, in rest space.
    public func segmentPoint(rest: SIMD2<Double>, forearm: Double, hand: Double, reach: Double, shares: (fore: Double, hand: Double)) -> SIMD2<Double> {
        var point = rest, wristPoint = SIMD2(wrist?.x ?? 0,wrist?.y ?? 0)
        if let elbow, let wrist, reach > 0 {
            let ux = wrist.x - elbow.x, uy = wrist.y - elbow.y, length = hypot(ux,uy)
            if length > 0 {
                let shorten = 0.35 * reach, grow = 0.15 * reach, ax = ux / length, ay = uy / length
                let along = (rest.x - elbow.x) * ax + (rest.y - elbow.y) * ay, across = (rest.x - elbow.x) * -ay + (rest.y - elbow.y) * ax
                let wristAlong = length * (1 - shorten)
                var seen = along <= length ? along * (1 - shorten) : along - shorten * length
                seen += (seen - wristAlong) * grow * shares.hand
                seen = along + (seen - along) * shares.fore
                let width = across * (1 + grow * shares.hand)
                point = SIMD2(elbow.x + ax * seen - ay * width,elbow.y + ay * seen + ax * width)
                wristPoint = SIMD2(elbow.x + ax * wristAlong,elbow.y + ay * wristAlong)
            }
        }
        if wrist != nil, hand != 0 {
            let angle = hand * shares.hand, x = point.x - wristPoint.x, y = point.y - wristPoint.y
            if angle != 0 { point = SIMD2(wristPoint.x + x * cos(angle) - y * sin(angle),wristPoint.y + x * sin(angle) + y * cos(angle)) }
        }
        if let elbow, forearm != 0 {
            let angle = forearm * shares.fore, x = point.x - elbow.x, y = point.y - elbow.y
            if angle != 0 { point = SIMD2(elbow.x + x * cos(angle) - y * sin(angle),elbow.y + x * sin(angle) + y * cos(angle)) }
        }
        return point
    }
    public struct Mesh: Codable, Sendable {
        public let weights: [Float]; public let jointVertex: Int
        /// Each vertex's share of its forearm's and its hand's own turns. Empty in meshes recorded before per-bone shares.
        public let fore, hand: [Float]
        public init(weights: [Float], jointVertex: Int, fore: [Float] = [], hand: [Float] = []) {
            self.weights = weights; self.jointVertex = jointVertex; self.fore = fore; self.hand = hand
        }
        private enum CodingKeys: String, CodingKey { case weights, jointVertex, fore, hand }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            weights = try c.decode([Float].self,forKey: .weights); jointVertex = try c.decode(Int.self,forKey: .jointVertex)
            fore = try c.decodeIfPresent([Float].self,forKey: .fore) ?? []; hand = try c.decodeIfPresent([Float].self,forKey: .hand) ?? []
        }
    }
    public func bindMesh(rest: [SIMD2<Float>]) -> Mesh {
        var weights: [Float] = [], fore: [Float] = [], hand: [Float] = [], nearest = Double.infinity, joint = 0
        for (i,p) in rest.enumerated() {
            let d = hypot(Double(p.x) - pivotX, Double(p.y) - pivotY)
            weights.append(Float(RigShell.smooth((d - radius * 0.25) / (radius * 1.5 - radius * 0.25))))
            let shares = segmentShares(x: Double(p.x),y: Double(p.y)); fore.append(Float(shares.fore)); hand.append(Float(shares.hand))
            if d < nearest { nearest = d; joint = i }
        }
        return Mesh(weights: weights, jointVertex: joint, fore: fore, hand: hand)
    }
    public static func touching(first: RigLayerBounds, firstImage: RigContactRaster?, second: RigLayerBounds, secondImage: RigContactRaster?, reach: Double = 2) -> Bool {
        guard let a = firstImage, let b = secondImage, reach.isFinite else { return false }
        struct Cell: Hashable { let x, y: Double }
        let cell = max(1, reach)
        var occupied = Set<Cell>(), count = 0
        b.eachOpaque(second) { x,y in occupied.insert(Cell(x: floor(x / cell), y: floor(y / cell))) }
        a.eachOpaque(first) { x,y in
            if count >= 6 { return }
            let cx = floor(x / cell), cy = floor(y / cell)
            for dy in -1...1 { for dx in -1...1 {
                if occupied.contains(Cell(x: cx + Double(dx), y: cy + Double(dy))) { count += 1; return }
            } }
        }
        return count >= 6
    }
    public static func handTouchesHead(arms: [(RigLayerBounds, RigContactRaster?)], face: RigFaceBounds) -> Bool {
        let rx = (face.x1 - face.x0) / 2 * 1.25, ry = (face.y1 - face.y0) / 2 * 1.2
        guard rx > 0, ry > 0 else { return false }
        let cx = (face.x0 + face.x1) / 2, cy = (face.y0 + face.y1) / 2
        var covered = 0.0
        for (layer, image) in arms {
            guard let image, image.valid else { continue }
            let area = layer.w / Double(image.width) * (layer.h / Double(image.height))
            image.eachOpaque(layer) { x,y in
                let dx = (x - cx) / rx, dy = (y - cy) / ry
                if dx * dx + dy * dy <= 1 { covered += area }
            }
        }
        return covered >= (face.x1 - face.x0) * (face.y1 - face.y0) * 0.02
    }
}

public enum RigShoulder {
    public static func isSkinTone(_ r: Int, _ g: Int, _ b: Int) -> Bool { r > 100 && r > g + 3 && g > b - 12 && r - b > 8 && r - g < 85 }
    public static func contactWeights(arm: RigLayerBounds, image: RigContactRaster?, torso: RigLayerBounds, body: RigContactRaster?, rest: [SIMD2<Float>]) -> [Float]? {
        guard let image, let body, image.valid, body.valid, arm.valid, torso.valid, arm.side != nil, arm.side != "" else { return nil }
        func matching(_ a: [Int]?, _ b: [Int]?) -> Bool {
            guard let a, let b, isSkinTone(a[0],a[1],a[2]), isSkinTone(b[0],b[1],b[2]) else { return false }
            return zip(a,b).map { abs($0 - $1) }.max()! < 35
        }
        let innerRight = arm.x + arm.w / 2 < torso.x + torso.w / 2
        let step = max(1, arm.h / 80), reach = max(2, arm.w * 0.08)
        var contacts: [(Double,Double,Double)] = [], y = arm.y
        while y < arm.y + arm.h * 0.65 {
            for n in 0..<40 {
                let x = arm.x + arm.w * (innerRight ? 1 - Double(n) / 80 : Double(n) / 80)
                guard let color = image.color(arm, x: x, y: y) else { continue }
                if isSkinTone(color[0],color[1],color[2]) {
                    var d = 0.0
                    while d <= reach {
                        if matching(color, body.color(torso, x: x + (innerRight ? d : -d), y: y)) {
                            let direction = innerRight ? -1.0 : 1.0, stride = max(1, arm.w / 160)
                            var outerX = x, distance = stride
                            while distance <= arm.w {
                                let candidate = x + distance * direction
                                if !matching(image.color(arm, x: candidate, y: y), body.color(torso, x: candidate, y: y)) { break }
                                outerX = candidate; distance += stride
                            }
                            contacts.append((min(x,outerX),max(x,outerX),y)); break
                        }
                        d += max(1,reach / 4)
                    }
                }
                break
            }
            y += step
        }
        guard contacts.count >= 10, contacts.last!.2 - contacts[0].2 >= arm.h * 0.18 else { return nil }
        return rest.map { p in
            var distance = Double.infinity
            for (left,right,y) in contacts { distance = min(distance, hypot(max(left - Double(p.x), 0, Double(p.x) - right), Double(p.y) - y)) }
            return Float(1 - RigShell.smooth((distance - arm.w * 0.12) / (arm.w * 0.7)))
        }
    }
}
