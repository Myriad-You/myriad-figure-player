import Foundation

/// bodyLift.ts final-space posture, shared by Metal, picking and physical supports.
public struct RigBodyLift: Codable, Sendable {
    public var centerX, upperY, lowerY, amount: Double
    public var pitch, depth, shoulderY: Double?
    public init(centerX: Double, upperY: Double, lowerY: Double, amount: Double,
                pitch: Double? = nil, depth: Double? = nil, shoulderY: Double? = nil) {
        self.centerX = centerX; self.upperY = upperY; self.lowerY = lowerY; self.amount = amount
        self.pitch = pitch; self.depth = depth; self.shoulderY = shoulderY
    }
    /// Resolve trigonometry once on the CPU; the shader receives Float32 coefficients.
    public var pitchCoefficients: SIMD3<Double> {
        let top = shoulderY ?? upperY, angle = max(-0.18,min(0.18,pitch ?? 0))
        guard angle != 0, let depth, depth > 0 else { return .init(top,0,0) }
        let span = max(1,lowerY - top), z = min(depth,span * 0.45), localY = -span * 0.55
        let rotatedY = localY * cos(angle) - z * sin(angle), rotatedZ = localY * sin(angle) + z * cos(angle)
        let focal = max(span * 6,z * 12), scale = (focal - z) / (focal - rotatedZ)
        return .init(top,scale - 1,rotatedY * scale - localY)
    }
    public func project(_ point: SIMD2<Double>) -> SIMD2<Double> {
        var p = point
        let pose = pitchCoefficients
        if pose.y != 0 || pose.z != 0 {
            let span = max(1,lowerY - pose.x), t = max(0,min(1,(lowerY - p.y) / span)), share = t * t * (3 - 2 * t)
            p.x = centerX + (p.x - centerX) * (1 + pose.y * share)
            p.y += pose.z * share + (p.y < pose.x ? (p.y - pose.x) * pose.y : pose.y * span * t * t * (1 - t))
        }
        if amount != 0 {
            let span = max(1,lowerY - upperY), t = max(0,min(1,(lowerY - p.y) / span))
            let a = max(-span * 0.08,min(span * 0.08,amount)), gradient = a * 6 * t * (1 - t) / span
            // The torso's only: what hangs beside it would swing out above the cut (`applyBodyLift`).
            let away = max(0,min(1,(abs(p.x - centerX) / span - 0.5) / 0.5))
            let widened = (1 / sqrt(1 + gradient) - 1) * (1 - away * away * (3 - 2 * away))
            p.x = centerX + (p.x - centerX) * (1 + widened)
            p.y -= a * t * t * (3 - 2 * t)
        }
        return p
    }
    /// The most `bodyLift` a figure with these anchors takes, either way (over 1, up to the driver's own 2.4): further, she
    /// is drawn as at this. The shorter her body is drawn below her neck, for the size of her face, the less it has to give.
    public static func limit(faceHeight: Double, neckBottom: Double, bodyPivotY: Double) -> Double {
        let span = max(1,bodyPivotY - neckBottom)
        let gives = max(1,bodyPivotY - (neckBottom + min(faceHeight * 0.65,span * 0.5)))
        return min(RigDriver.Key.bodyLift.limits.upperBound,gives * 0.08 / min(faceHeight * 0.05,span * 0.035))
    }
    public struct Motion: Codable, Sendable {
        public private(set) var lift = Response(), pitch = Response()
        public init() {}
        /// `breathWeight`: how much of the breath comes through this step (`RigPhysicalMotion.breath(after:elapsed:)`).
        public mutating func step(authored: RigDriver, current: RigDriver, time: Double, elapsed: Double, breathWeight: Double) {
            let target = authored.bodyLift + current.angleY * 0.45 + current.armY * 0.2 + (current.idle || current.talk || current.singing ? RigChestPhysics.breathResidual(time) * breathWeight * 0.7 : 0)
            lift.step(target: max(-1,min(1,target)),elapsed: elapsed)
            pitch.step(target: max(-1,min(1,authored.bodyPitch + current.angleY * 0.35)),elapsed: elapsed)
        }
        /// Current bodyFrames.ts: directed lift/pitch already has a continuous response.
        public mutating func stepAutomatic(current: RigDriver,time: Double,elapsed: Double,breathWeight: Double) {
            lift.step(target: max(-1,min(1,current.angleY * 0.45 + current.armY * 0.2 + (current.idle || current.talk || current.singing ? RigChestPhysics.breathResidual(time) * breathWeight * 0.7 : 0))),elapsed: elapsed)
            pitch.step(target: max(-1,min(1,current.angleY * 0.35)),elapsed: elapsed)
        }
        /// `pitches`: whether the field pitches her at all; a standing figure leans on her bones instead (bodyFrames.ts:354),
        /// so hers is 0, her lift and depth as a bust's.
        public func field(faceHeight: Double, centerX: Double, neckBottom: Double, bodyPivotY: Double, torsoEnabled: Bool, radiusZ: Double, directedLift: Double = 0, directedPitch: Double = 0, liftShare: Double = 0, pitchShare: Double = 0, pitches: Bool = true) -> RigBodyLift {
            let span = max(1,bodyPivotY - neckBottom)
            // What her body adds of itself takes her no further than 1, or than what is asked past it (`bodyLiftShare`).
            let most = max(1,abs(directedLift))
            return .init(centerX: centerX,upperY: neckBottom + min(faceHeight * 0.65,span * 0.5),lowerY: bodyPivotY,
                amount: max(-most,min(most,directedLift + lift.value * (1 - liftShare))) * min(faceHeight * 0.05,span * 0.035),pitch: pitches ? max(-1,min(1,directedPitch + pitch.value * (1 - pitchShare))) * 0.18 : 0,
                depth: torsoEnabled ? min(radiusZ,span * 0.45) : 0,shoulderY: neckBottom)
        }
    }
    public struct Response: Codable, Sendable {
        public private(set) var value = 0.0
        private var velocity = 0.0
        public init() {}
        @discardableResult public mutating func step(target: Double, elapsed: Double) -> Double {
            guard elapsed > 0, elapsed.isFinite, target.isFinite else { return value }
            let d = value - target, k = velocity + 11 * d, decay = exp(-11 * elapsed)
            value = target + (d + k * elapsed) * decay
            velocity = (velocity - 11 * k * elapsed) * decay
            return value
        }
    }
}
