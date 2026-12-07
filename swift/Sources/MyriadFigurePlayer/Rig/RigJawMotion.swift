import Foundation

/// jawMotion.ts: an analytic damped spring with different opening/release responses.
public struct RigJawMotion: Codable, Sendable {
    public private(set) var value = 0.0, velocity = 0.0
    public init() {}
    public struct Input: Codable, Sendable { public var mouthOpen, mouthWide, mouthRound, mouthNarrow, mouthSeal: Double }
    public static func target(_ input: Input, emphasis: Double) -> Double {
        let wide = unit(input.mouthWide), round = unit(input.mouthRound), narrow = unit(input.mouthNarrow)
        let total = wide + round + narrow, scale = total > 1 ? 1 / total : 1
        let w = wide * scale, r = round * scale, n = narrow * scale
        let contribution = max(0,1 - w - r - n) + w * 0.76 + r * 0.92 + n * 0.58
        let seal = unit(input.mouthSeal), smooth = seal * seal * seal * (seal * (seal * 6 - 15) + 10)
        return unit(unit(input.mouthOpen) * contribution * (1 - smooth * 0.08) * (1 + unit(emphasis) * 0.1))
    }
    public mutating func step(target: Double, elapsed: Double) {
        let dt = elapsed.isFinite ? max(0,min(0.05,elapsed)) : 0
        guard dt != 0 else { return }
        let target = Self.unit(target), opening = target > value
        let omega = Double.pi * 2 * (opening ? 7.4 : 5.4), damping = opening ? 0.86 : 0.72
        let decay = damping * omega, dampedOmega = omega * sqrt(max(1e-5,1 - pow(damping,2))), omegaSquared = pow(omega,2)
        let displacement = value - target, exponential = exp(-decay * dt), cosine = cos(dampedOmega * dt), sine = sin(dampedOmega * dt)
        let next = exponential * (displacement * cosine + ((velocity + decay * displacement) / dampedOmega) * sine)
        let nextVelocity = exponential * (velocity * cosine - ((decay * velocity + omegaSquared * displacement) / dampedOmega) * sine)
        value = max(-0.045,min(1.04,target + next)); velocity = nextVelocity
        if abs(value - target) < 1e-5 && abs(velocity) < 1e-4 { value = target; velocity = 0 }
    }
    public static func travel(faceTop: Double, faceBottom: Double, profile: RigMouthProfile) -> Double {
        let height = max(1,faceBottom - faceTop)
        let open = profile.silhouettes.first { $0.material == .mouthOpen }?.height ?? 0
        let round = profile.silhouettes.first { $0.material == .mouthRound }?.height ?? 0
        return max(height * 0.011,min(height * 0.019,max(open,round * 0.88) * 0.08))
    }
    private static func unit(_ value: Double) -> Double { value.isFinite ? max(0,min(1,value)) : 0 }
}
extension RigDriver {
    public var secondaryMotionInput: RigSecondaryDeformation.Driver { .init(angleX: angleX,armY: armY,bangC: bangC,bangL: bangL,bangR: bangR,fhAmp: fhAmp,fhSoft: fhSoft,physAmp: physAmp,soft: soft,phys: phys) }
    public var jawMotionInput: RigJawMotion.Input { .init(mouthOpen: mouthOpen,mouthWide: mouthWide,mouthRound: mouthRound,mouthNarrow: mouthNarrow,mouthSeal: mouthSeal) }
    public var chestMotionInput: RigChestPhysics.MotionDriver { .init(angleX: angleX,angleY: angleY,angleZ: angleZ,body: body) }
    public var poseCorrectionInput: RigPoseCorrection.Driver { .init(angleX: angleX,angleY: angleY,eyeOpenL: eyeOpenL,eyeOpenR: eyeOpenR,mouthOpen: mouthOpen) }
}
