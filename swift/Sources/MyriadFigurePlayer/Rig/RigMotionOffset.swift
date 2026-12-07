import Foundation

/// Additive channels consumed by driverComposition.ts; source producers own their timing.
public struct RigMotionOffset: Codable, Sendable {
    public var angleX = 0.0
    public var angleY = 0.0
    public var angleZ = 0.0
    public var body = 0.0
    public var armY = 0.0
    public var armPos = 0.0
    public var eyeX = 0.0
    public var eyeY = 0.0
    public var brow = 0.0
    public var browAngSym = 0.0
    public var wink = 0.0
    public var eyeOpen = 0.0
    public var eyeDizzy = 0.0
    public var eyeSqueeze = 0.0
    public var eyeCry = 0.0
    public var mouthForm = 0.0
    public var irisScale = 0.0
    public var bust = 0.0
    public var eyeWide = 0.0
    public var eyeSmile = 0.0
    public var anger = 0.0
    public var speechless = 0.0
    public var maniac = 0.0
    public var silly = 0.0
    public var lovestruck = 0.0
    public var mouthOpen = 0.0
    public var mouthRound = 0.0
    public var mouthCY = 0.0
    public var mouthCAng = 0.0
    public var mouthScale = 0.0
    public var mouthWide = 0.0
    public var mouthNarrow = 0.0
    public var mouthSeal = 0.0
    public init() {}
    public enum CodingKeys: String, CodingKey { case wink, angleX, angleY, angleZ, body, armY, armPos, eyeX, eyeY, brow, browAngSym, eyeOpen, eyeDizzy, eyeSqueeze, eyeCry, mouthForm, irisScale, bust, eyeWide, eyeSmile, anger, speechless, maniac, silly, lovestruck, mouthOpen, mouthRound, mouthCY, mouthCAng, mouthScale, mouthWide, mouthNarrow, mouthSeal }
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        wink = try c.decodeIfPresent(Double.self, forKey: .wink) ?? 0
        angleX = try c.decodeIfPresent(Double.self, forKey: .angleX) ?? 0
        angleY = try c.decodeIfPresent(Double.self, forKey: .angleY) ?? 0
        angleZ = try c.decodeIfPresent(Double.self, forKey: .angleZ) ?? 0
        body = try c.decodeIfPresent(Double.self, forKey: .body) ?? 0
        armY = try c.decodeIfPresent(Double.self, forKey: .armY) ?? 0
        armPos = try c.decodeIfPresent(Double.self, forKey: .armPos) ?? 0
        eyeX = try c.decodeIfPresent(Double.self, forKey: .eyeX) ?? 0
        eyeY = try c.decodeIfPresent(Double.self, forKey: .eyeY) ?? 0
        brow = try c.decodeIfPresent(Double.self, forKey: .brow) ?? 0
        browAngSym = try c.decodeIfPresent(Double.self, forKey: .browAngSym) ?? 0
        eyeOpen = try c.decodeIfPresent(Double.self, forKey: .eyeOpen) ?? 0
        eyeDizzy = try c.decodeIfPresent(Double.self, forKey: .eyeDizzy) ?? 0
        eyeSqueeze = try c.decodeIfPresent(Double.self, forKey: .eyeSqueeze) ?? 0
        eyeCry = try c.decodeIfPresent(Double.self, forKey: .eyeCry) ?? 0
        mouthForm = try c.decodeIfPresent(Double.self, forKey: .mouthForm) ?? 0
        irisScale = try c.decodeIfPresent(Double.self, forKey: .irisScale) ?? 0
        bust = try c.decodeIfPresent(Double.self, forKey: .bust) ?? 0
        eyeWide = try c.decodeIfPresent(Double.self, forKey: .eyeWide) ?? 0
        eyeSmile = try c.decodeIfPresent(Double.self, forKey: .eyeSmile) ?? 0
        anger = try c.decodeIfPresent(Double.self, forKey: .anger) ?? 0
        speechless = try c.decodeIfPresent(Double.self, forKey: .speechless) ?? 0
        maniac = try c.decodeIfPresent(Double.self, forKey: .maniac) ?? 0
        silly = try c.decodeIfPresent(Double.self, forKey: .silly) ?? 0
        lovestruck = try c.decodeIfPresent(Double.self, forKey: .lovestruck) ?? 0
        mouthOpen = try c.decodeIfPresent(Double.self, forKey: .mouthOpen) ?? 0
        mouthRound = try c.decodeIfPresent(Double.self, forKey: .mouthRound) ?? 0
        mouthCY = try c.decodeIfPresent(Double.self, forKey: .mouthCY) ?? 0
        mouthCAng = try c.decodeIfPresent(Double.self, forKey: .mouthCAng) ?? 0
        mouthScale = try c.decodeIfPresent(Double.self, forKey: .mouthScale) ?? 0
        mouthWide = try c.decodeIfPresent(Double.self, forKey: .mouthWide) ?? 0
        mouthNarrow = try c.decodeIfPresent(Double.self, forKey: .mouthNarrow) ?? 0
        mouthSeal = try c.decodeIfPresent(Double.self, forKey: .mouthSeal) ?? 0
    }
    public subscript(_ key: RigPoseKey) -> Double {
        get {
            switch key {
            case .angleX: return angleX
            case .angleY: return angleY
            case .angleZ: return angleZ
            case .body: return body
            case .armY: return armY
            case .armPos: return armPos
            case .eyeX: return eyeX
            case .eyeY: return eyeY
            case .brow: return brow
            }
        }
        set {
            switch key {
            case .angleX: angleX = newValue
            case .angleY: angleY = newValue
            case .angleZ: angleZ = newValue
            case .body: body = newValue
            case .armY: armY = newValue
            case .armPos: armPos = newValue
            case .eyeX: eyeX = newValue
            case .eyeY: eyeY = newValue
            case .brow: brow = newValue
            }
        }
    }
}
public enum RigPoseKey: String, CaseIterable, Codable, Sendable {
    case angleX, angleY, angleZ, body, armY, armPos, eyeX, eyeY, brow
    public var driverKey: RigDriver.Key { RigDriver.Key(rawValue: rawValue)! }
}
