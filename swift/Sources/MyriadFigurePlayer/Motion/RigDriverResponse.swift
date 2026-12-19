import Foundation

/// poseResponse.ts third-order response. Velocity and acceleration survive goal changes and restoration.
public struct RigPoseResponse: Codable, Sendable {
    private var velocity = RigMotionOffset(), acceleration = RigMotionOffset()
    private var independentVelocity: [String:Double] = [:], independentAcceleration: [String:Double] = [:]
    public static let independentKeys: [RigDriver.Key] = [.torsoTurn,.bodyLift,.bodyPitch,.armRaiseL,.armRaiseR,.armSwingL,.armSwingR]
    private enum CodingKeys: String,CodingKey { case velocity,acceleration,independentVelocity,independentAcceleration }
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        velocity = try c.decode(RigMotionOffset.self,forKey: .velocity); acceleration = try c.decode(RigMotionOffset.self,forKey: .acceleration)
        independentVelocity = try c.decodeIfPresent([String:Double].self,forKey: .independentVelocity) ?? [:]
        independentAcceleration = try c.decodeIfPresent([String:Double].self,forKey: .independentAcceleration) ?? [:]
        let known = Set(Self.independentKeys.map(\.rawValue))
        guard Set(independentVelocity.keys).isSubset(of: known),Set(independentAcceleration.keys).isSubset(of: known),independentVelocity.values.allSatisfy(\.isFinite),independentAcceleration.values.allSatisfy(\.isFinite) else { throw FigureError.invalid("身体响应状态无效") }
    }
    public init() {}
    public mutating func step(current: inout RigDriver, target: RigDriver, elapsed: Double, scale: Double = 1) {
        let dt = elapsed.isFinite ? max(0,elapsed) : 0
        if dt == 0 { return }
        let scale = scale.isFinite ? RigShell.clamp(scale,0.75,1.35) : 1
        for key in RigPoseKey.allCases where key != .brow {
            let hz = key == .eyeX || key == .eyeY ? 16.0 : key == .body ? 7 : key == .armY || key == .armPos ? 8 : 9.5
            let omega = 2 * Double.pi * hz * scale
            let value = current[key.driverKey], requested = target[key.driverKey], goal = requested.isFinite ? requested : value
            let offset = value - goal, c1 = velocity[key] + omega * offset
            let c2 = acceleration[key] + 2 * omega * velocity[key] + omega * omega * offset
            let polynomial = offset + c1 * dt + c2 * dt * dt / 2, derivative = c1 + c2 * dt, decay = exp(-omega * dt)
            current[key.driverKey] = goal + polynomial * decay
            velocity[key] = (derivative - omega * polynomial) * decay
            acceleration[key] = (c2 - 2 * omega * derivative + omega * omega * polynomial) * decay
        }
        stepIndependent(current: &current,target: target,elapsed: elapsed,scale: scale)
    }
    public mutating func stepIndependent(current: inout RigDriver,target: RigDriver,elapsed: Double,scale: Double = 1) {
        let dt = elapsed.isFinite ? max(0,elapsed) : 0
        guard dt > 0 else { return }
        let scale = scale.isFinite ? RigShell.clamp(scale,0.75,1.35) : 1
        for key in Self.independentKeys {
            let hz = key == .torsoTurn || key == .bodyLift || key == .bodyPitch ? 7.0 : 8.0,omega = 2 * Double.pi * hz * scale
            let value = current[key],requested = target[key],goal = requested.isFinite ? requested : value,v = independentVelocity[key.rawValue] ?? 0,a = independentAcceleration[key.rawValue] ?? 0
            let offset = value - goal,c1 = v + omega * offset,c2 = a + 2 * omega * v + omega * omega * offset
            let polynomial = offset + c1 * dt + c2 * dt * dt / 2,derivative = c1 + c2 * dt,decay = exp(-omega * dt)
            current[key] = goal + polynomial * decay
            independentVelocity[key.rawValue] = (derivative - omega * polynomial) * decay
            independentAcceleration[key.rawValue] = (c2 - 2 * omega * derivative + omega * omega * polynomial) * decay
        }
    }
    public struct Quality: Codable, Sendable {
        public var tempo: Double?, directness: Double?, fluidity: Double?, power: Double?
        public init(tempo: Double? = nil, directness: Double? = nil, fluidity: Double? = nil, power: Double? = nil) {
            self.tempo = tempo; self.directness = directness; self.fluidity = fluidity; self.power = power
        }
        public var responseScale: Double {
            func value(_ n: Double?, _ fallback: Double, _ lower: Double, _ upper: Double) -> Double {
                RigShell.clamp(n.flatMap { $0.isFinite ? $0 : nil } ?? fallback,lower,upper)
            }
            let tempo = value(tempo,1,0.45,1.7), directness = value(directness,0.72,0.2,1.4)
            let fluidity = value(fluidity,0.8,0.2,1.4), power = value(power,1,0.2,1.6)
            return RigShell.clamp(1 + (tempo - 1) * 0.34 + (directness - 0.72) * 0.3 + (power - 1) * 0.16 - (fluidity - 0.8) * 0.28,0.75,1.35)
        }
    }
    public struct Candidate: Codable, Sendable {
        public var weight: Double; public var quality: Quality?
        public init(weight: Double, quality: Quality?) { self.weight = weight; self.quality = quality }
    }
    public static func resolveScale(_ candidates: [Candidate]) -> Double {
        var total = 0.0, weighted = 0.0
        for candidate in candidates {
            guard let quality = candidate.quality else { continue }
            let weight = RigDriverMath.unit(candidate.weight)
            if weight <= 0 { continue }
            total += weight; weighted += weight * quality.responseScale
        }
        if total <= 0 { return 1 }
        return 1 + (weighted / total - 1) * min(1,total)
    }
}
/// speechResponse.ts: mouth channels intentionally use different attack/release rates.
public enum RigSpeechResponse {
    public static func open(_ current: Double, _ target: Double, _ elapsed: Double) -> Double { step(current,target,elapsed,target > current ? 20 : 10) }
    public static func form(_ current: Double, _ target: Double, _ elapsed: Double) -> Double { step(current,target,elapsed,10) }
    public static func shape(_ current: Double, _ target: Double, _ elapsed: Double) -> Double { step(current,target,elapsed,18) }
    public static func seal(_ current: Double, _ target: Double, _ elapsed: Double) -> Double { step(current,target,elapsed,target > current ? 32 : 19) }
    private static func step(_ current: Double, _ target: Double, _ elapsed: Double, _ rate: Double) -> Double {
        if !current.isFinite || !target.isFinite { return target }
        let difference = target - current
        if abs(difference) <= 1e-5 { return target }
        let dt = elapsed.isFinite ? max(0,elapsed) : 0
        if dt == 0 { return current }
        return current + difference * (1 - exp(-rate * dt))
    }
}
public struct RigDriverResponse: Codable, Sendable {
    private var pose = RigPoseResponse()
    public init() {}
    /// Full driver composition supplies finite elapsed seconds, as in the upstream player.
    public mutating func step(current: inout RigDriver, authored: RigDriver, target: RigDriver, elapsed: Double, scale: Double = 1) {
        pose.step(current: &current,target: target,elapsed: elapsed,scale: scale)
        let rate = min(1,elapsed * 14)
        for key in RigDriver.Key.allCases {
            if RigPoseResponse.independentKeys.contains(key) { continue }
            if let poseKey = RigPoseKey(rawValue: key.rawValue), poseKey != .brow { continue }
            let from = current[key], to = target[key]
            switch key {
            case .mouthOpen: current[key] = RigSpeechResponse.open(from,to,elapsed)
            case .mouthForm: current[key] = RigSpeechResponse.form(from,to,elapsed)
            case .mouthSeal: current[key] = RigSpeechResponse.seal(from,to,elapsed)
            case .mouthWide, .mouthRound, .mouthNarrow: current[key] = RigSpeechResponse.shape(from,to,elapsed)
            case .eyeCry, .maniac, .silly, .lovestruck:
                let rates: (Double,Double) = key == .eyeCry ? (6,4.5) : key == .maniac ? (7.2,4.4) : key == .silly ? (7,4.2) : (6.6,3.8)
                current[key] = from + (to - from) * (1 - exp(-(to > from ? rates.0 : rates.1) * elapsed))
            default: current[key] = from + (to - from) * rate
            }
        }
        current.copyAutomation(from: authored)
    }
}
extension RigDriver {
    public var mouthRuntimeDriver: RigMouthRuntime.Driver {
        .init(mouthOpen: mouthOpen,mouthWide: mouthWide,mouthRound: mouthRound,mouthNarrow: mouthNarrow,mouthSeal: mouthSeal,mouthEase: mouthEase,
              eyeDizzy: eyeDizzy,eyeCry: eyeCry,eyeSqueeze: eyeSqueeze,anger: anger,speechless: speechless,maniac: maniac,silly: silly,lovestruck: lovestruck,
              eyeOpenL: eyeOpenL,eyeOpenR: eyeOpenR,eyeEase: eyeEase,accentNotes: accentNotes,accentQuestion: accentQuestion,accentSleep: accentSleep,accentSparkle: accentSparkle,accentBlush: accentBlush)
    }
}
extension RigDriver {
    public var featureDriver: RigFeatureDeformation.Driver {
        .init(brow: brow,browAngL: browAngL,browAngR: browAngR,browAngSym: browAngSym,eyeCAng: eyeCAng,eyeCY: eyeCY,
              eyeOpenL: eyeOpenL,eyeOpenR: eyeOpenR,eyeScaleL: eyeScaleL,eyeScaleR: eyeScaleR,eyeX: eyeX,eyeY: eyeY,
              irisScale: irisScale,eyeSmile: eyeSmile,eyeWide: eyeWide,
              eyeDizzy: eyeDizzy,eyeCry: eyeCry,eyeSqueeze: eyeSqueeze,silly: silly,maniac: maniac)
    }
}
