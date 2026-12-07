import Foundation

/// motionEnvelope.ts: fitted drawing limits redistribute excess motion in source order.
public enum RigMotionEnvelope {
    public struct Axis: Codable, Sendable {
        public let startsAt, limit: Double
        public init(startsAt: Double, limit: Double) {
            let safe = RigDriverMath.unit(limit)
            self.limit = safe; self.startsAt = RigDriverMath.bounded(startsAt,0,safe)
        }
    }
    public struct Profile: Codable, Sendable {
        public let highCollar, armMotion: Bool
        /// Head turn and tilt; narrow only while a hand rests on the head.
        public let pitch, torso, rigidArm, headTurn, headTilt: Axis
        public init(highCollar: Bool, armMotion: Bool, pitch: Axis, torso: Axis, rigidArm: Axis, headTurn: Axis, headTilt: Axis) {
            self.highCollar = highCollar; self.armMotion = armMotion; self.pitch = pitch; self.torso = torso; self.rigidArm = rigidArm; self.headTurn = headTurn; self.headTilt = headTilt
        }
        private enum CodingKeys: CodingKey { case highCollar, armMotion, pitch, torso, rigidArm, headTurn, headTilt }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            highCollar = try c.decode(Bool.self,forKey: .highCollar); armMotion = try c.decode(Bool.self,forKey: .armMotion)
            pitch = try c.decode(Axis.self,forKey: .pitch); torso = try c.decode(Axis.self,forKey: .torso); rigidArm = try c.decode(Axis.self,forKey: .rigidArm)
            headTurn = try c.decode(Axis.self,forKey: .headTurn)
            // Profiles saved before the separate tilt limit shared the turn's.
            headTilt = try c.decodeIfPresent(Axis.self,forKey: .headTilt) ?? headTurn
        }
    }
    /// With a hand on the head the head keeps to about a third of its range, and turns at most about 5°.
    static let headContactStartsAt = 0.2, headContactLimit = 0.35, headContactTurnStartsAt = 0.052, headContactTurnLimit = 0.091
    public struct Outfit: Codable, Sendable {
        public var torsoTwistScale: Double?, secondaryMotionScale: Double?
        public init(torsoTwistScale: Double? = nil, secondaryMotionScale: Double? = nil) {
            self.torsoTwistScale = torsoTwistScale; self.secondaryMotionScale = secondaryMotionScale
        }
    }
    public struct Hands: Codable, Sendable {
        public var linked: Bool, touchingHead: Bool
        public init(linked: Bool = false, touchingHead: Bool = false) { self.linked = linked; self.touchingHead = touchingHead }
        private enum CodingKeys: CodingKey { case linked, touchingHead }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            linked = try c.decodeIfPresent(Bool.self,forKey: .linked) ?? false
            touchingHead = try c.decodeIfPresent(Bool.self,forKey: .touchingHead) ?? false
        }
    }
    public struct Result: Codable, Sendable {
        public private(set) var clippedEnergy = 0.0, transferredEnergy = 0.0
        public mutating func note(_ amount: Double) { clippedEnergy += amount; transferredEnergy += amount }
    }
    /// `keyedTurn`: keyed turns go to about 30°, others 11° (RigHeadTurn.turnRadians(keyed:)).
    public static func derive(roles: [String], outfit: Outfit? = nil, hands: Hands = .init(), keyedTurn: Bool = false) -> Profile {
        func finiteOrOne(_ n: Double?) -> Double { n.flatMap { $0.isFinite ? $0 : nil } ?? 1 }
        let highCollar = roles.contains("collar-back") || roles.contains("collar-front"), armMotion = roles.contains("handwear")
        let torso = RigShell.clamp(finiteOrOne(outfit?.torsoTwistScale),0.25,1)
        let arm = armMotion && !hands.linked ? RigShell.clamp(finiteOrOne(outfit?.secondaryMotionScale),0.2,1) : 0
        return Profile(highCollar: highCollar,armMotion: armMotion,
                       pitch: hands.touchingHead ? .init(startsAt: headContactStartsAt,limit: headContactLimit) : .init(startsAt: highCollar ? 0.56 : 1,limit: highCollar ? 0.8 : 1),
                       torso: .init(startsAt: torso * 0.78,limit: torso),rigidArm: .init(startsAt: arm * 0.78,limit: arm),
                       headTurn: hands.touchingHead ? .init(startsAt: headContactTurnStartsAt / RigHeadTurn.turnRadians(keyed: keyedTurn),limit: headContactTurnLimit / RigHeadTurn.turnRadians(keyed: keyedTurn)) : .init(startsAt: 1,limit: 1),
                       headTilt: hands.touchingHead ? .init(startsAt: headContactStartsAt,limit: headContactLimit) : .init(startsAt: 1,limit: 1))
    }
    @discardableResult public static func project(_ target: inout RigDriver, profile p: Profile) -> Result {
        var result = Result()
        let pitch = RigDriverMath.finite(target.angleY)
        target.angleY = softLimit(pitch,p.pitch)
        let pitchResidual = pitch - target.angleY, pitchAmount = abs(pitchResidual)
        if pitchAmount > 1e-6 {
            result.note(pitchAmount)
            let side = preferredSide(target), direction = sign(pitchResidual)
            target.angleX = add(target.angleX,side * pitchAmount * 0.34)
            target.angleZ = add(target.angleZ,side * pitchAmount * 0.2)
            target.eyeX = add(target.eyeX,side * pitchAmount * 0.16)
            target.eyeY = add(target.eyeY,direction * pitchAmount * 0.12)
            target.body = add(target.body,direction * pitchAmount * 0.26)
            if p.armMotion {
                target.armY = add(target.armY,pitchAmount * 0.24)
                target.armPos = add(target.armPos,side * pitchAmount * 0.18)
            }
        }
        if p.armMotion {
            let y = RigDriverMath.finite(target.armY)
            target.armY = softLimit(y,p.rigidArm)
            transferArm(&target,residual: y - target.armY,vertical: true,result: &result)
            let pos = RigDriverMath.finite(target.armPos)
            target.armPos = softLimit(pos,p.rigidArm)
            transferArm(&target,residual: pos - target.armPos,vertical: false,result: &result)
        }
        target.torsoTurn = softLimit(RigDriverMath.finite(target.torsoTurn),p.torso)
        for key in [RigDriver.Key.armRaiseL,.armRaiseR,.armSwingL,.armSwingR] { target[key] = softLimit(RigDriverMath.finite(target[key]),p.rigidArm) }
        let body = RigDriverMath.finite(target.body)
        target.body = softLimit(body,p.torso)
        let bodyResidual = body - target.body, bodyAmount = abs(bodyResidual)
        if bodyAmount > 1e-6 {
            result.note(bodyAmount)
            let direction = sign(bodyResidual), side = preferredSide(target)
            target.angleX = add(target.angleX,direction * bodyAmount * 0.42)
            target.angleZ = add(target.angleZ,side * bodyAmount * 0.3)
            target.eyeX = add(target.eyeX,side * bodyAmount * 0.14)
            target.eyeY = add(target.eyeY,-direction * bodyAmount * 0.08)
        }
        if p.headTurn.limit < 1 || p.headTilt.limit < 1 {
            let yaw = RigDriverMath.finite(target.angleX)
            target.angleX = softLimit(yaw,p.headTurn)
            let residual = yaw - target.angleX, amount = abs(residual)
            if amount > 1e-6 {
                result.note(amount)
                target.body = add(target.body,residual * 0.45); target.eyeX = add(target.eyeX,residual * 0.4)
            }
            let roll = RigDriverMath.finite(target.angleZ)
            target.angleZ = softLimit(roll,p.headTilt)
            result.note(abs(roll - target.angleZ))
            target.body = softLimit(add(target.body,(roll - target.angleZ) * 0.3),p.torso)
        }
        return result
    }
    private static func transferArm(_ target: inout RigDriver, residual: Double, vertical: Bool, result: inout Result) {
        let amount = abs(residual)
        if amount <= 1e-6 { return }
        result.note(amount)
        let side = preferredSide(target), direction = sign(residual)
        target.angleX = add(target.angleX,direction * amount * (vertical ? 0.18 : 0.3))
        target.angleZ = add(target.angleZ,side * amount * (vertical ? 0.28 : 0.16))
        target.body = add(target.body,direction * amount * 0.24)
        target.eyeX = add(target.eyeX,side * amount * 0.08)
    }
    private static func sign(_ value: Double) -> Double { value < 0 ? -1 : value > 0 ? 1 : 0 }
    private static func preferredSide(_ d: RigDriver) -> Double { RigShell.clamp(RigDriverMath.finite(d.angleZ * 0.7 + d.angleX * 0.3) / 0.08,-1,1) }
    private static func add(_ value: Double, _ offset: Double) -> Double { RigShell.clamp(RigDriverMath.finite(value) + RigDriverMath.finite(offset),-1,1) }
    private static func softLimit(_ value: Double, _ axis: Axis) -> Double {
        let limit = RigDriverMath.unit(axis.limit)
        if limit <= 0 { return 0 }
        let start = RigDriverMath.bounded(axis.startsAt,0,limit), sign = value < 0 ? -1.0 : 1.0, amount = RigDriverMath.unit(abs(RigDriverMath.finite(value)))
        if amount <= start { return value }
        if limit >= 1 - 1e-6 { return sign * amount }
        let inputSpan = max(1e-6,1 - start), outputSpan = max(1e-6,limit - start)
        let progress = RigShell.clamp((amount - start) / inputSpan), exponent = inputSpan / outputSpan
        return sign * (start + outputSpan * (1 - pow(1 - progress,exponent)))
    }
}
