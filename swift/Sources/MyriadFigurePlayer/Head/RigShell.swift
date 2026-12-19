import Foundation

/// Consumed head/hair/torso metadata and validated pose correction patches.
public struct RigShellProfile: Decodable, Sendable {
    public struct Ellipsoid: Decodable, Sendable {
        public let centerX, centerY, radiusX, radiusY, radiusZ: Double
    }
    public struct CurvePoint: Decodable, Sendable { public let v, z: Double }
    public struct Face: Decodable, Sendable {
        public let enabled: Bool
        public let startY, endY: Double
        public let points: [CurvePoint]
    }
    public struct Pin: Decodable, Sendable {
        public let enabled: Bool
        public let mode: String?
        public let centerX, centerY, halfWidth, halfHeight, feather: Double
    }
    public struct Hair: Decodable, Sendable {
        public let ellipsoid: Ellipsoid
        public let frontGap, frontBulge, backDepth, crownRound: Double
        public let hairlinePin: Pin
        private enum CodingKeys: String, CodingKey { case frontGap, frontBulge, backDepth, crownRound, hairlinePin }
        public init(from decoder: Decoder) throws {
            ellipsoid = try Ellipsoid(from: decoder)
            let c = try decoder.container(keyedBy: CodingKeys.self)
            frontGap = try c.decode(Double.self, forKey: .frontGap); frontBulge = try c.decode(Double.self, forKey: .frontBulge)
            backDepth = try c.decode(Double.self, forKey: .backDepth); crownRound = try c.decode(Double.self, forKey: .crownRound)
            hairlinePin = try c.decode(Pin.self, forKey: .hairlinePin)
        }
    }
    public let version: Int
    public let source: String
    public let enabled: Bool
    public let blend: Double
    public let head: Ellipsoid
    public let hair: Hair
    public let faceProfile: Face
    public let torso: RigTorsoProfile?
    public let poseCorrections: [RigPoseCorrection]?
    private enum CodingKeys: String, CodingKey { case version, source, enabled, blend, head, hair, faceProfile, torso, poseCorrections }
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        version = try c.decode(Int.self, forKey: .version); source = try c.decode(String.self, forKey: .source)
        enabled = try c.decode(Bool.self, forKey: .enabled); blend = try c.decode(Double.self, forKey: .blend)
        head = try c.decode(Ellipsoid.self, forKey: .head); hair = try c.decode(Hair.self, forKey: .hair)
        faceProfile = try c.decode(Face.self, forKey: .faceProfile)
        torso = try c.decodeIfPresent(RigTorsoProfile.self, forKey: .torso)
        poseCorrections = c.contains(.poseCorrections) ? try c.decode([RigPoseCorrection].self, forKey: .poseCorrections) : nil
        try validate(canvasWidth: 32768, canvasHeight: 32768)
    }
    public func validate(canvasWidth: Double, canvasHeight: Double) throws {
        func inRange(_ v: Double, _ low: Double, _ high: Double) -> Bool { v.isFinite && v >= low && v <= high }
        func valid(_ e: Ellipsoid) -> Bool {
            inRange(e.centerX, 0, canvasWidth) && inRange(e.centerY, 0, canvasHeight) && inRange(e.radiusX, 1, canvasWidth) && inRange(e.radiusY, 1, canvasHeight) && inRange(e.radiusZ, 1, canvasWidth)
        }
        try torso?.validate(canvasWidth: canvasWidth)
        if let poseCorrections { try RigPoseCorrection.validate(poseCorrections) }
        let p = hair.hairlinePin, f = faceProfile
        guard version == 1, source == "anchor-derived" || source == "authored", inRange(blend, 0, 1), valid(head), valid(hair.ellipsoid),
              inRange(f.startY, 0, canvasHeight), inRange(f.endY, 0, canvasHeight * 1.2), f.endY > f.startY, f.points.count == 5,
              inRange(hair.frontGap, 0, 0.6), inRange(hair.frontBulge, 0, 1.5), inRange(hair.backDepth, 0, 1), inRange(hair.crownRound, 0, 1),
              p.mode == nil || p.mode == "rectangle" || p.mode == "strand-roots",
              inRange(p.centerX, -1.5, 1.5), inRange(p.centerY, -1.5, 1.5), inRange(p.halfWidth, 0.01, 2), inRange(p.halfHeight, 0.01, 2), inRange(p.feather, 0, 0.5)
        else { throw FigureError.invalid(String(localized: "rigAsset.error.headSurface", defaultValue: "头部曲面参数无效")) }
        var previous = -1.0
        for point in f.points {
            guard inRange(point.v, 0, 1), inRange(point.z, -0.4, 0.8), point.v > previous else { throw FigureError.invalid(String(localized: "rigAsset.error.faceDepthCurve", defaultValue: "面部深度曲线须包含五个有序点")) }
            previous = point.v
        }
    }
}

public enum RigShellMode: String, Codable, Sendable, CaseIterable {
    case head, frontHair = "front-hair", backHair = "back-hair"
    public static func forLayer(group: String, role: String) -> Self? {
        guard group == "head" else { return nil }
        if role == "back-hair" { return .backHair }
        if role == "front-hair" || role == "headwear" { return .frontHair }
        return .head
    }
}

/// Exact projection kernel from anime25drig/shellDeformation.ts. This is not the full deformation pipeline.
public enum RigShell {
    public struct Rotation: Codable, Sendable {
        public let active: Bool
        public let yawCosine, yawSine, pitchCosine, pitchSine: Double
        public init(angleX: Double, angleY: Double) {
            active = angleX != 0 || angleY != 0
            yawCosine = cos(angleX * 0.45); yawSine = sin(angleX * 0.45)
            pitchCosine = cos(angleY * 0.32); pitchSine = sin(angleY * 0.32)
        }
    }
    public struct Strand: Decodable, Sendable {
        public let x, rootY: Double
        public init(x: Double, rootY: Double) { self.x = x; self.rootY = rootY }
    }
    public static func clamp(_ x: Double, _ low: Double = 0, _ high: Double = 1) -> Double { max(low, min(high, x)) }
    public static func smooth(_ x: Double) -> Double { let t = clamp(x); return t * t * (3 - 2 * t) }

    /// `onSide`: ears and earrings sit on the side of the head, behind the cheek.
    public static func project(_ input: SIMD2<Double>, restY: Double, mode: RigShellMode, profile: RigShellProfile, rotation r: Rotation, depth: Double, turn: RigHeadTurn.State? = nil, feature: RigHeadTurn.Feature? = nil, onSide: Bool = false) -> SIMD2<Double> {
        guard profile.enabled, profile.blend > 0, r.active else { return input }
        let e = mode == .head ? profile.head : profile.hair.ellipsoid
        let nx = (input.x - e.centerX) / e.radiusX, ny = (input.y - e.centerY) / e.radiusY
        let radial = sqrt(max(0, 1 - min(1, nx * nx + ny * ny)))
        let crownSurface = mode == .backHair ? 1 - smooth((ny + 0.05) / 0.65) : 1
        let normalizedDepth: Double
        switch mode {
        case .frontHair: normalizedDepth = profile.hair.frontBulge * radial + profile.hair.frontGap
        case .backHair:
            let rear = -profile.hair.backDepth * radial - 0.05
            let front = profile.hair.frontBulge * radial + profile.hair.frontGap
            normalizedDepth = rear * (1 - crownSurface) + front * crownSurface
        case .head: normalizedDepth = radial + faceRelief(input,profile: profile,depthOffset: depth - 1)
        }
        if let turn, turn.silhouette != nil {
            if mode == .head, let feature { return turn.move(input,feature: feature,lift: featureLift(feature,profile: profile,depth: depth)) }
            let surface: RigHeadTurn.Surface = onSide ? .side : mode == .head ? .skin : mode == .frontHair ? .frontHair : .backHair
            let lift = (mode == .head ? normalizedDepth - radial : profile.hair.frontGap) * e.radiusZ
            return input + RigHeadTurn.offset(turn,point: input,surface: surface,lift: lift,crown: crownSurface)
        }
        let x = input.x - e.centerX, y = input.y - e.centerY, z = normalizedDepth * e.radiusZ
        let yawX = x * r.yawCosine + z * r.yawSine, yawZ = -x * r.yawSine + z * r.yawCosine
        let pitchY = y * r.pitchCosine - yawZ * r.pitchSine, pitchZ = y * r.pitchSine + yawZ * r.pitchCosine
        let focal = max(1, e.radiusZ * 5), rotatedScale = focal / max(1, focal - pitchZ * 0.5), restScale = focal / max(1, focal - z * 0.5)
        var point = input + SIMD2(yawX * rotatedScale - x * restScale, pitchY * rotatedScale - y * restScale)
        if mode != .head, profile.hair.crownRound > 0 {
            let start = profile.head.centerY - profile.head.radiusY * 0.18, span = max(1, profile.head.radiusY * 0.62)
            let crown = smooth((start - restY) / span) * sqrt(max(0, 1 - nx * nx))
            let fullTurn = 1 - cos(0.45) * cos(0.32)
            let mix = clamp(profile.hair.crownRound * crown * crownSurface * 0.3 * smooth((1 - r.yawCosine * r.pitchCosine) / fullTurn), 0, 0.6)
            let target = SIMD2(profile.head.centerX + (input.x - profile.head.centerX) * 0.55, profile.head.centerY - profile.head.radiusY * 0.88)
            point += (target - point) * mix
        }
        return point
    }
    /// shellTurnBlend: a head turning on its outline is all ball, no flat slide.
    static func turnBlend(turning: Bool, activation: Double, blend: Double) -> Double { turning ? activation : blend }
    /// Feature lift is sampled at its shared centre, never separately at every vertex.
    static func featureLift(_ feature: RigHeadTurn.Feature, profile: RigShellProfile, depth: Double) -> Double {
        faceRelief(SIMD2(feature.centerX,feature.centerY),profile: profile,depthOffset: depth - 1) * profile.head.radiusZ
    }
    private static func faceRelief(_ point: SIMD2<Double>, profile: RigShellProfile, depthOffset: Double) -> Double {
        guard profile.faceProfile.enabled else { return depthOffset * 0.55 }
        let vertical = (point.y - profile.faceProfile.startY) / max(1,profile.faceProfile.endY - profile.faceProfile.startY)
        let x = (point.x - profile.head.centerX) / max(1,profile.head.radiusX * 0.34)
        return curve(profile.faceProfile.points,at: vertical) * exp(-(x * x)) + depthOffset * 0.55
    }
    private static func curve(_ points: [RigShellProfile.CurvePoint], at raw: Double) -> Double {
        let v = clamp(raw)
        if v <= points[0].v { return points[0].z }
        if v >= points[points.count - 1].v { return points[points.count - 1].z }
        var i = 0
        while i < points.count - 2 && v > points[i + 1].v { i += 1 }
        let first = points[i], second = points[i + 1], span = max(1e-6, second.v - first.v)
        let t = (v - first.v) / span, squared = t * t, cubed = squared * t
        return (2 * cubed - 3 * squared + 1) * first.z + (cubed - 2 * squared + t) * slope(points, i) * span + (-2 * cubed + 3 * squared) * second.z + (cubed - squared) * slope(points, i + 1) * span
    }
    private static func slope(_ points: [RigShellProfile.CurvePoint], _ i: Int) -> Double {
        if i == 0 || i == points.count - 1 { return 0 }
        let a = points[i - 1], b = points[i], c = points[i + 1]
        let leftSpan = max(1e-6, b.v - a.v), rightSpan = max(1e-6, c.v - b.v)
        let left = (b.z - a.z) / leftSpan, right = (c.z - b.z) / rightSpan
        if left * right <= 0 { return 0 }
        let lw = 2 * rightSpan + leftSpan, rw = rightSpan + 2 * leftSpan
        return (lw + rw) / (lw / left + rw / right)
    }
    public static func rectanglePinWeight(_ point: SIMD2<Double>, profile: RigShellProfile) -> Double {
        let pin = profile.hair.hairlinePin, head = profile.head
        guard profile.enabled, pin.enabled else { return 0 }
        let cx = head.centerX + pin.centerX * head.radiusX, cy = head.centerY + pin.centerY * head.radiusY
        let outsideX = max(0, abs(point.x - cx) - pin.halfWidth * head.radiusX) / head.radiusX
        let outsideY = max(0, abs(point.y - cy) - pin.halfHeight * head.radiusY) / head.radiusY
        let outside = hypot(outsideX, outsideY)
        if pin.feather <= 0.001 { return outside <= 1e-6 ? 1 : 0 }
        return 1 - smooth(outside / pin.feather)
    }
    public static func pinWeights(rest: [SIMD2<Float>], strands: [Strand], width: Double, height: Double, rows: Int, profile: RigShellProfile) -> [Float]? {
        let pin = profile.hair.hairlinePin
        guard profile.enabled, pin.enabled else { return nil }
        let mode = pin.mode ?? (profile.source == "anchor-derived" ? "strand-roots" : "rectangle")
        let ordered = strands.filter { $0.x.isFinite && $0.rootY.isFinite }.sorted { $0.x < $1.x }
        var gaps: [Double] = []
        for i in ordered.indices.dropFirst() { let gap = ordered[i].x - ordered[i - 1].x; if gap > 0 { gaps.append(gap) } }
        gaps.sort()
        let spacing = gaps.isEmpty ? max(1, width / Double(max(1, ordered.count))) : gaps[gaps.count / 2]
        let sigma = max(1, spacing * 0.6), release = max(1, height / Double(max(1, rows)) * 2)
        let fallback = profile.head.centerY - profile.head.radiusY * 0.45
        let weights = rest.map { p -> Float in
            if mode == "rectangle" { return Float(rectanglePinWeight(SIMD2(Double(p.x), Double(p.y)), profile: profile)) }
            var total = 0.0, sum = 0.0, nearestDistance = Double.infinity, nearestRoot = fallback
            for strand in ordered {
                let distance = abs(Double(p.x) - strand.x)
                if distance < nearestDistance { nearestDistance = distance; nearestRoot = strand.rootY }
                let weight = exp(-pow(distance / sigma, 2)); total += weight; sum += strand.rootY * weight
            }
            let root = total > 1e-6 ? sum / total : nearestRoot
            return Float(1 - smooth((Double(p.y) - root) / release))
        }
        return weights.contains(where: { $0 > 0 }) ? weights : nil
    }
}
