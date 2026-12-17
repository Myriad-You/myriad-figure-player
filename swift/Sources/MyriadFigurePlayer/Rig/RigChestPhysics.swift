import Foundation

public struct RigChestProfile: Codable, Sendable {
    public enum Source: String, Codable, Sendable { case aiVision = "ai-vision", geometryFallback = "geometry-fallback", genderPolicy = "gender-policy" }
    public var version = 2
    public var enabled = true
    public var source: Source = .geometryFallback
    public var centerX, centerY, radiusX, radiusY: Double
    public var visibleScale = 0.5, motionScale = 1.0, frequencyScale = 1.0
    public var supportScale = 0.45, garmentMotionScale = 0.65, confidence = 0.0
    public init(centerX: Double, centerY: Double, radiusX: Double, radiusY: Double) {
        self.centerX = centerX; self.centerY = centerY; self.radiusX = radiusX; self.radiusY = radiusY
    }
    public func validate(canvasWidth: Double, canvasHeight: Double) throws {
        let fields = [(centerX, 0.0, canvasWidth), (centerY, 0, canvasHeight), (radiusX, 1, canvasWidth / 2), (radiusY, 1, canvasHeight / 2), (visibleScale, 0, 1), (motionScale, 0, 1.25), (frequencyScale, 0.75, 1.25), (supportScale, 0, 1), (garmentMotionScale, 0, 1), (confidence, 0, 1)]
        guard version == 2, fields.allSatisfy({ $0.0.isFinite && $0.0 >= $0.1 && $0.0 <= $0.2 }) else { throw FigureError.invalid(String(localized: "rigAsset.error.chestPhysics", defaultValue: "胸部物理参数无效")) }
    }
    public var usesGeometryWeights: Bool { enabled && source != .aiVision }
}

/// Native port of chestPhysics.ts. Player orchestration, per-vertex application and lifecycle are separate.
public enum RigChestPhysics {
    public struct SpatialField: Codable, Sendable {
        public let source: RigChestProfile.Source
        public let lobeCenter, lobeRadius, centerBridge, depthRatio, nearDepthGain, farDepthGain, silhouetteRatio, breathVolumeGain, breathMotionGain: Double
    }
    public struct Dynamics: Codable, Sendable {
        public let followScale, responseScale, frequencyScale, dampingScale, inertiaGain, bodyExcitationScale, volumeScale, breathMotionScale, breathVolumeScale: Double
    }
    public struct MotionDriver: Codable, Sendable { public let angleX, angleY, angleZ, body: Double }
    public struct MotionGeometry: Codable, Sendable { public let faceScale, faceCenterY, neckX, neckY, centerX, centerY, depth: Double }
    public struct GeometrySource: Decodable, Sendable {
        public struct Canvas: Decodable, Sendable { public let width, height: Double }
        public struct Layer: Decodable, Sendable { public let role: String; public let x, y, w, h: Double; public var name: String? = nil }
        public struct Anchors: Decodable, Sendable {
            public struct Face: Decodable, Sendable { public let x0, y0, x1, y1: Double }
            public let face: Face
            public let neckPivot: RigBodyAnchors.Point
            public let neckBottom: Double
        }
        public let pixelCanvas: Canvas; public let layers: [Layer]; public let anchors: Anchors
    }
    private static func clamp(_ x: Double, _ low: Double, _ high: Double) -> Double { max(low, min(high, x)) }
    private static func smooth(_ x: Double) -> Double { RigShell.smooth(x) }
    private static func mix(_ from: Double, _ to: Double, _ amount: Double) -> Double { from + (to - from) * amount }

    public static func spatialField(_ profile: RigChestProfile) -> SpatialField {
        let support = clamp(profile.supportScale, 0, 1), garment = clamp(profile.garmentMotionScale, 0, 1)
        let structure = smooth(clamp(support * 0.65 + (1 - garment) * 0.35, 0, 1))
        return SpatialField(source: profile.source, lobeCenter: 0.58, lobeRadius: 0.62,
            centerBridge: mix(0.7, 0.36, structure), depthRatio: mix(0.34, 0.24, structure),
            nearDepthGain: mix(0.35, 0.18, structure), farDepthGain: mix(0.15, 0.08, structure),
            silhouetteRatio: mix(0.065, 0.03, structure), breathVolumeGain: mix(0.08, 0.025, structure) * (0.65 + garment * 0.35),
            breathMotionGain: (1 - structure * 0.72) * (0.55 + garment * 0.45))
    }
    public static func geometryProfile(_ playback: GeometrySource) -> RigChestProfile {
        let w = playback.pixelCanvas.width, h = playback.pixelCanvas.height, a = playback.anchors
        let fw = max(1, abs(a.face.x1 - a.face.x0)), fh = max(1, abs(a.face.y1 - a.face.y0))
        var cx = clamp(a.neckPivot.x, 0, w), cy = clamp(a.neckBottom + fh * 0.5, 0, h)
        if let top = playback.layers.first(where: { $0.role == "topwear" && !RigLayerSemantics.isLiningPiece($0.name ?? "") }), top.w > 0, top.h > 0 {
            cx = clamp(cx, top.x + top.w * 0.15, top.x + top.w * 0.85)
            let lower = clamp(max(top.y + top.h * 0.2, a.neckBottom + fh * 0.12), 0, h)
            let upper = clamp(min(top.y + top.h * 0.62, a.neckBottom + fh * 0.78), lower, h)
            cy = clamp(cy, lower, upper)
        }
        return RigChestProfile(centerX: cx, centerY: cy, radiusX: clamp(fw * 0.6, 1, w * 0.5), radiusY: clamp(fh * 0.32, 1, h * 0.22))
    }
    public static func deformationWeight(_ field: SpatialField, x: Double, y: Double, skinWeight: Double) -> Double {
        let vertical = verticalWeight(y)
        if vertical <= 0 { return 0 }
        if field.source != .aiVision { return clamp(skinWeight, 0, 1) * exp(-(x * x)) * vertical }
        let absolute = abs(x), lobe = (absolute - field.lobeCenter) / field.lobeRadius
        let paired = exp(-(lobe * lobe)) * vertical, bridge = smooth(absolute / field.lobeCenter)
        return paired * (field.centerBridge + (1 - field.centerBridge) * bridge)
    }
    public static func verticalWeight(_ y: Double) -> Double {
        guard y.isFinite else { return 0 }
        let curve: [(Double, Double)] = [(-1.2, 0), (-0.55, 0.62), (0, 1), (0.62, 0.68), (1.35, 0)]
        for i in 1..<curve.count {
            let a = curve[i - 1], b = curve[i]
            if y > b.0 { continue }
            return mix(a.1, b.1, smooth((y - a.0) / max(1e-6, b.0 - a.0)))
        }
        return 0
    }
    public static func breathResidual(_ timeSeconds: Double) -> Double { 0.5 * sin(((timeSeconds.isFinite ? timeSeconds : 0) * .pi * 2) / 3.4) }
    public static func breathTargetY(residual: Double, faceScale: Double, motionScale: Double) -> Double {
        if residual == 0 || motionScale <= 0 { return 0 }
        return -clamp(residual, -0.5, 0.5) * 1.2 * max(0.01, faceScale) * clamp(motionScale, 0, 1)
    }
    public static func motionScale(_ profile: RigChestProfile) -> Double {
        guard profile.enabled else { return 0 }
        let authored = clamp(profile.motionScale, 0, 1.25)
        guard profile.source == .aiVision else { return authored }
        let progress = clamp((clamp(profile.visibleScale, 0, 1) - 0.1) / (0.85 - 0.1), 0, 1)
        return min(authored, 0.22 + (1.14 - 0.22) * smooth(progress))
    }
    public static func dynamics(_ p: RigChestProfile, field explicit: SpatialField? = nil) -> Dynamics {
        guard p.enabled else { return Dynamics(followScale: 0, responseScale: 0, frequencyScale: 1, dampingScale: 1, inertiaGain: 1, bodyExcitationScale: 0, volumeScale: 0, breathMotionScale: 0, breathVolumeScale: 0) }
        let field = explicit ?? spatialField(p), support = clamp(p.supportScale, 0, 1), garment = clamp(p.garmentMotionScale, 0, 1)
        let visible = p.source == .aiVision ? clamp(p.visibleScale, 0, 1) : min(clamp(p.visibleScale, 0, 1), 0.4)
        let progress = clamp((visible - 0.1) / (0.85 - 0.1), 0, 1), boost = clamp((visible - 0.5) / (0.75 - 0.5), 0, 1)
        let size = min(1, (0.04 + (1 - 0.04) * smooth(progress)) * (1 + 0.75 * smooth(boost)))
        let dynamic = smooth(clamp((visible - 0.52) / (0.8 - 0.52), 0, 1))
        let follow = (0.35 + (1 - 0.35) * pow(garment, 0.25)) * (1 - 0.12 * pow(support, 1.1)) * size
        let response = motionScale(p) * (0.55 + (1 - 0.55) * pow(garment, 0.25)) * (1 - 0.08 * pow(support, 1.15)) * size
        return Dynamics(followScale: follow, responseScale: min(follow, response), frequencyScale: clamp(p.frequencyScale * (0.94 + support * 0.08), 0.7, 1.45),
            dampingScale: clamp((0.86 + support * 0.82 + (1 - garment) * 0.18) * (1 - 0.58 * dynamic), 0.4, 1.9),
            inertiaGain: mix(1, 5.5, dynamic), bodyExcitationScale: dynamic, volumeScale: smooth(clamp((visible - 0.55) / (0.8 - 0.55), 0, 1)), breathMotionScale: field.breathMotionGain, breathVolumeScale: field.breathVolumeGain)
    }
    public static func followMix(bust: Double, scale: Double) -> Double { clamp(scale * clamp((bust / 2.5) * 2, 0, 1.6), 0, 0.58) }
    public static func responseMix(bust: Double, scale: Double) -> Double { clamp(scale * clamp((bust / 2.5) * 2, 0, 1.6), 0, 0.94) }
    public static func motionTarget(_ driver: MotionDriver, faceScale: Double) -> SIMD2<Double> {
        let scale = max(0.01, faceScale)
        return SIMD2((driver.angleX * 5.5 - driver.angleZ * 4.5) * scale, 0 - driver.angleY * 4.5 * scale)
    }
    public static func bodyExcitationY(body: Double, faceScale: Double, scale: Double) -> Double { body * 20 * max(0.01, faceScale) * clamp(scale, 0, 1) }
    public static func topwearMotion(_ driver: MotionDriver, geometry g: MotionGeometry) -> SIMD2<Double> {
        let scale = max(0.01, g.faceScale), az = RigBodyPose.headRoll(driver.angleZ), c = cos(az), s = sin(az)
        let rx = g.centerX - g.neckX, ry = g.centerY - g.neckY
        var x = g.centerX + (rx * c - ry * s - rx) * 0.16, y = g.centerY + (rx * s + ry * c - ry) * 0.16
        let depth = g.depth - 1
        x += 0.16 * scale * (driver.angleX * (14 + 40 * depth) + driver.angleX * (g.neckY - y) * 0.028)
        y += 0.16 * scale * (-driver.angleY * (9 + 30 * depth) - driver.angleY * depth * (y - g.faceCenterY) * 0.05)
        return SIMD2(x - g.centerX, y - g.centerY)
    }

    public struct Spring: Codable, Sendable {
        public private(set) var x = 0.0, y = 0.0, vx = 0.0, vy = 0.0, previousTargetX = 0.0, previousTargetY = 0.0, offsetX = 0.0, offsetY = 0.0
        public private(set) var initialized = false
        public init() {}
        /// Another package's chest from here on (`carryChestSpring`), its face `scale` times as large, whose target would
        /// have been `target` at the last step: the spring lags as it did and moves on as it was, its pixels this
        /// package's. Left where the last package had it, it would take one target's jump to the other for her moving.
        /// Nil: no such chest to go on from, or to; it starts at rest.
        public mutating func carry(scale: Double?, target: SIMD2<Double>) {
            guard initialized else { return }
            guard let scale, scale.isFinite, scale > 0, target.x.isFinite, target.y.isFinite else { self = .init(); return }
            offsetX *= scale; offsetY *= scale; x = target.x + offsetX; y = target.y + offsetY; vx *= scale; vy *= scale
            previousTargetX = target.x; previousTargetY = target.y
        }
        public mutating func step(targetX: Double, targetY: Double, deltaSeconds: Double, frequencyScale: Double = 1, dampingScale: Double = 1) throws {
            guard [targetX, targetY, deltaSeconds, frequencyScale, dampingScale].allSatisfy(\.isFinite) else { throw FigureError.invalid(String(localized: "rigAsset.error.springInput", defaultValue: "弹簧输入必须是有限数值")) }
            if !initialized { x = targetX; y = targetY; previousTargetX = targetX; previousTargetY = targetY; initialized = true }
            let dt = RigChestPhysics.clamp(deltaSeconds, 0.001, 0.05)
            let tvx = (targetX - previousTargetX) / dt, tvy = (targetY - previousTargetY) / dt
            let frequency = RigChestPhysics.clamp(frequencyScale, 0.7, 1.45), damping = RigChestPhysics.clamp(dampingScale, 0.4, 2), stiffness = frequency * frequency
            let steps = Int(ceil(dt / (1.0 / 120))), stepTime = dt / Double(steps), fromX = previousTargetX, fromY = previousTargetY
            for i in 0..<steps {
                let blend = Double(i + 1) / Double(steps), sx = fromX + (targetX - fromX) * blend, sy = fromY + (targetY - fromY) * blend
                let ax = -68 * stiffness * (x - sx) - 7.4 * frequency * damping * (vx - tvx)
                let ay = -82 * stiffness * (y - sy) - 8 * frequency * damping * (vy - tvy)
                vx += ax * stepTime; vy += ay * stepTime; x += vx * stepTime; y += vy * stepTime
            }
            previousTargetX = targetX; previousTargetY = targetY; offsetX = x - targetX; offsetY = y - targetY
        }
    }

    public struct RigSource: Decodable, Sendable {
        public struct Bone: Decodable, Sendable { public let id: String }
        public struct Vertex: Decodable, Sendable { public let position: RigBodyAnchors.Point; public let joints: [Int]; public let weights: [Double] }
        public struct Part: Decodable, Sendable { public let id: String; public let vertices: [Vertex] }
        public let bones: [Bone]; public let parts: [Part]
    }
    public struct WeightField: Codable, Sendable {
        public let xs, ys, weights: [Float]
        public static func build(_ source: RigSource?) -> Self? {
            guard let source, let joint = source.bones.firstIndex(where: { $0.id == "a25d-chest" }), let topwear = source.parts.first(where: { $0.id == "a25d-topwear" }), !topwear.vertices.isEmpty else { return nil }
            func unique(_ values: [Double]) -> [Double] {
                var result: [Double] = []
                for v in values.filter(\.isFinite).sorted() { if result.last.map({ abs(v - $0) > 1e-5 }) ?? true { result.append(v) } }
                return result
            }
            let xs = unique(topwear.vertices.map(\.position.x)), ys = unique(topwear.vertices.map(\.position.y))
            guard xs.count * ys.count == topwear.vertices.count else { return nil }
            var weights = [Float](repeating: 0, count: xs.count * ys.count), populated = Set<Int>()
            for v in topwear.vertices {
                guard let col = xs.firstIndex(where: { abs($0 - v.position.x) <= 1e-5 }), let row = ys.firstIndex(where: { abs($0 - v.position.y) <= 1e-5 }) else { return nil }
                let index = row * xs.count + col
                var weight = 0.0
                for (i, j) in v.joints.enumerated() where j == joint { weight += i < v.weights.count ? v.weights[i] : 0 }
                weights[index] = Float(RigChestPhysics.clamp(weight, 0, 1)); populated.insert(index)
            }
            guard populated.count == weights.count else { return nil }
            return Self(xs: xs.map(Float.init), ys: ys.map(Float.init), weights: weights)
        }
        public func sample(x: Double, y: Double) -> Double {
            guard !xs.isEmpty, !ys.isEmpty, weights.count == xs.count * ys.count else { return 0 }
            func interval(_ coords: [Float], _ v: Double) -> (Int, Int, Double) {
                if coords.count <= 1 || v <= Double(coords[0]) { return (0, 0, 0) }
                let last = coords.count - 1
                if v >= Double(coords[last]) { return (last, last, 0) }
                for upper in 1..<coords.count {
                    if v > Double(coords[upper]) { continue }
                    let lower = upper - 1, span = max(1e-5, Double(coords[upper]) - Double(coords[lower]))
                    return (lower, upper, RigChestPhysics.clamp((v - Double(coords[lower])) / span, 0, 1))
                }
                return (last, last, 0)
            }
            let a = interval(xs, x), b = interval(ys, y), columns = xs.count
            let top = RigChestPhysics.mix(Double(weights[b.0 * columns + a.0]), Double(weights[b.0 * columns + a.1]), a.2)
            let bottom = RigChestPhysics.mix(Double(weights[b.1 * columns + a.0]), Double(weights[b.1 * columns + a.1]), a.2)
            return RigChestPhysics.clamp(RigChestPhysics.mix(top, bottom, b.2), 0, 1)
        }
    }
}
