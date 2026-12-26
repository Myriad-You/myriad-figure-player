import Foundation

/// Complete driver.ts numeric channels, automation flags and patch limits.
public struct RigDriver: Codable, Sendable {
    public var angleX: Double = 0
    public var angleY: Double = 0
    public var angleZ: Double = 0
    public var eyeOpenL: Double = 1
    public var eyeOpenR: Double = 1
    public var eyeDizzy: Double = 0
    public var eyeSqueeze: Double = 0
    public var eyeCry: Double = 0
    public var anger: Double = 0
    public var speechless: Double = 0
    public var accentNotes: Double = 0
    public var accentQuestion: Double = 0
    public var accentSleep: Double = 0
    public var accentSparkle: Double = 0
    public var accentBlush: Double = 0
    /// driver.ts: her drawn gesture arms, one per side of the picture (RigGestureArms); past 0.5 raises one.
    public var handWaveL: Double = 0
    public var handPointL: Double = 0
    public var handChestL: Double = 0
    public var handChinL: Double = 0
    public var handWaveR: Double = 0
    public var handPointR: Double = 0
    public var handChestR: Double = 0
    public var handChinR: Double = 0
    public var maniac: Double = 0
    public var silly: Double = 0
    public var lovestruck: Double = 0
    public var eyeX: Double = 0
    public var eyeY: Double = 0
    public var brow: Double = 0
    public var mouthOpen: Double = 0
    public var mouthWide: Double = 0
    public var mouthRound: Double = 0
    public var mouthNarrow: Double = 0
    public var mouthSeal: Double = 0
    public var mouthForm: Double = 0
    public var mouthCY: Double = 0
    public var body: Double = 0
    public var bodyLift: Double = 0
    public var bodyPitch: Double = 0
    public var bodyYaw: Double = 1
    public var torsoTurn: Double = 0
    public var physAmp: Double = 0.5
    public var soft: Double = 2
    public var browAngL: Double = 0
    public var browAngR: Double = 0
    public var browAngSym: Double = 0
    public var bangL: Double = 0
    public var bangC: Double = 0
    public var bangR: Double = 0
    public var armY: Double = 0
    public var armPos: Double = 0
    public var armRaiseL: Double = 0
    public var armRaiseR: Double = 0
    public var armSwingL: Double = 0
    public var armSwingR: Double = 0
    public var bust: Double = 2.5
    public var bustY: Double = 1
    public var irisScale: Double = 1
    public var eyeWide: Double = 0
    public var eyeSmile: Double = 0
    public var mouthEase: Double = 0.45
    public var eyeEase: Double = 0.3
    public var fhAmp: Double = 1
    public var fhSoft: Double = 0.4
    public var eyeCY: Double = 0
    public var eyeCAng: Double = 0
    public var mouthCAng: Double = 0
    public var eyeScaleL: Double = 1
    public var eyeScaleR: Double = 1
    public var mouthScale: Double = 1
    /// driver.ts `torsoBreath`: her upper body rises and falls with the breath.
    public var idle: Bool = true
    /// driver.ts `hairWind`: a breeze stirs her hair and her garment's hanging pieces. A driver written before it was a
    /// switch of its own reads it as `idle` (pose.ts `completeDriver`).
    public var hairWind: Bool = true
    /// driver.ts `breathing`: the stage's breath, one every 3.4 s. Off, her head and body ease to mid-breath and stay
    /// there (one made with it off starts there), her chest holds, and `idle`, `talk` and `singing` lift nothing.
    public var breathing: Bool = true
    public var blink: Bool = true
    public var rand: Bool = true
    public var thinking: Bool = false
    public var singing: Bool = false
    public var talk: Bool = true
    public var mouse: Bool = false
    public var phys: Bool = true
    public init() {}
    private struct Name: CodingKey {
        public let stringValue: String
        public var intValue: Int? { nil }
        init(_ name: String) { stringValue = name }
        init?(stringValue: String) { self.init(stringValue) }
        init?(intValue: Int) { return nil }
    }
    public init(from decoder: any Decoder) throws {
        self.init()
        let c = try decoder.container(keyedBy: Name.self)
        for key in Key.allCases {
            if key == .bodyLift || key == .bodyPitch || [.torsoTurn,.armRaiseL,.armRaiseR,.armSwingL,.armSwingR,.accentNotes,.accentQuestion,.accentSleep,.accentSparkle,.accentBlush].contains(key) || Self.handKeys.contains(key) { self[key] = try c.decodeIfPresent(Double.self,forKey: Name(key.rawValue)) ?? 0 }
            else { self[key] = try c.decode(Double.self,forKey: Name(key.rawValue)) }
        }
        idle = try c.decode(Bool.self,forKey: Name("idle")); blink = try c.decode(Bool.self,forKey: Name("blink"))
        rand = try c.decode(Bool.self,forKey: Name("rand")); thinking = try c.decode(Bool.self,forKey: Name("thinking"))
        singing = try c.decode(Bool.self,forKey: Name("singing")); talk = try c.decode(Bool.self,forKey: Name("talk"))
        mouse = try c.decode(Bool.self,forKey: Name("mouse")); phys = try c.decode(Bool.self,forKey: Name("phys"))
        breathing = try c.decodeIfPresent(Bool.self,forKey: Name("breathing")) ?? true
        hairWind = try c.decodeIfPresent(Bool.self,forKey: Name("hairWind")) ?? idle
    }
    /// Its switches, by the names this player has them under.
    var switches: [(name: String, on: Bool)] {
        [("idle",idle),("hairWind",hairWind),("breathing",breathing),("blink",blink),("rand",rand),("thinking",thinking),("singing",singing),("talk",talk),("mouse",mouse),("phys",phys)]
    }
    /// The gesture arms' numbers, newer than the rest: a driver written without them reads them at rest.
    static let handKeys: Set<Key> = [.handWaveL,.handPointL,.handChestL,.handChinL,.handWaveR,.handPointR,.handChestR,.handChinR]
    public static var workbench: Self { var d = Self(); d.idle = false; d.hairWind = false; d.rand = false; d.talk = false; return d }
    public enum Key: String, CaseIterable, Codable, Sendable {
        case angleX, angleY, angleZ, eyeOpenL, eyeOpenR, eyeDizzy, eyeSqueeze, eyeCry, anger, speechless, accentNotes, accentQuestion, accentSleep, accentSparkle, accentBlush, handWaveL, handPointL, handChestL, handChinL, handWaveR, handPointR, handChestR, handChinR, maniac, silly, lovestruck, eyeX, eyeY, brow, mouthOpen, mouthWide, mouthRound, mouthNarrow, mouthSeal, mouthForm, mouthCY, body, bodyLift, bodyPitch, bodyYaw, torsoTurn, physAmp, soft, browAngL, browAngR, browAngSym, bangL, bangC, bangR, armY, armPos, armRaiseL, armRaiseR, armSwingL, armSwingR, bust, bustY, irisScale, eyeWide, eyeSmile, mouthEase, eyeEase, fhAmp, fhSoft, eyeCY, eyeCAng, mouthCAng, eyeScaleL, eyeScaleR, mouthScale
        public var path: WritableKeyPath<RigDriver, Double> {
            switch self {
            case .accentNotes: return \RigDriver.accentNotes
            case .accentQuestion: return \RigDriver.accentQuestion
            case .accentSleep: return \RigDriver.accentSleep
            case .accentSparkle: return \RigDriver.accentSparkle
            case .accentBlush: return \RigDriver.accentBlush
            case .handWaveL: return \RigDriver.handWaveL
            case .handPointL: return \RigDriver.handPointL
            case .handChestL: return \RigDriver.handChestL
            case .handChinL: return \RigDriver.handChinL
            case .handWaveR: return \RigDriver.handWaveR
            case .handPointR: return \RigDriver.handPointR
            case .handChestR: return \RigDriver.handChestR
            case .handChinR: return \RigDriver.handChinR
            case .angleX: return \RigDriver.angleX
            case .angleY: return \RigDriver.angleY
            case .angleZ: return \RigDriver.angleZ
            case .eyeOpenL: return \RigDriver.eyeOpenL
            case .eyeOpenR: return \RigDriver.eyeOpenR
            case .eyeDizzy: return \RigDriver.eyeDizzy
            case .eyeSqueeze: return \RigDriver.eyeSqueeze
            case .eyeCry: return \RigDriver.eyeCry
            case .anger: return \RigDriver.anger
            case .speechless: return \RigDriver.speechless
            case .maniac: return \RigDriver.maniac
            case .silly: return \RigDriver.silly
            case .lovestruck: return \RigDriver.lovestruck
            case .eyeX: return \RigDriver.eyeX
            case .eyeY: return \RigDriver.eyeY
            case .brow: return \RigDriver.brow
            case .mouthOpen: return \RigDriver.mouthOpen
            case .mouthWide: return \RigDriver.mouthWide
            case .mouthRound: return \RigDriver.mouthRound
            case .mouthNarrow: return \RigDriver.mouthNarrow
            case .mouthSeal: return \RigDriver.mouthSeal
            case .mouthForm: return \RigDriver.mouthForm
            case .mouthCY: return \RigDriver.mouthCY
            case .body: return \RigDriver.body
            case .bodyLift: return \RigDriver.bodyLift
            case .bodyPitch: return \RigDriver.bodyPitch
            case .bodyYaw: return \RigDriver.bodyYaw
            case .torsoTurn: return \RigDriver.torsoTurn
            case .physAmp: return \RigDriver.physAmp
            case .soft: return \RigDriver.soft
            case .browAngL: return \RigDriver.browAngL
            case .browAngR: return \RigDriver.browAngR
            case .browAngSym: return \RigDriver.browAngSym
            case .bangL: return \RigDriver.bangL
            case .bangC: return \RigDriver.bangC
            case .bangR: return \RigDriver.bangR
            case .armY: return \RigDriver.armY
            case .armPos: return \RigDriver.armPos
            case .armRaiseL: return \RigDriver.armRaiseL
            case .armRaiseR: return \RigDriver.armRaiseR
            case .armSwingL: return \RigDriver.armSwingL
            case .armSwingR: return \RigDriver.armSwingR
            case .bust: return \RigDriver.bust
            case .bustY: return \RigDriver.bustY
            case .irisScale: return \RigDriver.irisScale
            case .eyeWide: return \RigDriver.eyeWide
            case .eyeSmile: return \RigDriver.eyeSmile
            case .mouthEase: return \RigDriver.mouthEase
            case .eyeEase: return \RigDriver.eyeEase
            case .fhAmp: return \RigDriver.fhAmp
            case .fhSoft: return \RigDriver.fhSoft
            case .eyeCY: return \RigDriver.eyeCY
            case .eyeCAng: return \RigDriver.eyeCAng
            case .mouthCAng: return \RigDriver.mouthCAng
            case .eyeScaleL: return \RigDriver.eyeScaleL
            case .eyeScaleR: return \RigDriver.eyeScaleR
            case .mouthScale: return \RigDriver.mouthScale
            }
        }
        public var limits: ClosedRange<Double> {
            switch self {
            case .accentNotes, .accentQuestion, .accentSleep, .accentSparkle, .accentBlush: return 0...1
            case .handWaveL, .handPointL, .handChestL, .handChinL, .handWaveR, .handPointR, .handChestR, .handChinR: return 0...1
            case .angleX: return -1...1
            case .angleY: return -1...1
            case .angleZ: return -1...1
            case .eyeOpenL: return 0...1
            case .eyeOpenR: return 0...1
            case .eyeDizzy: return 0...1
            case .eyeSqueeze: return 0...1
            case .eyeCry: return 0...1
            case .anger: return 0...1
            case .speechless: return 0...1
            case .maniac: return 0...1
            case .silly: return 0...1
            case .lovestruck: return 0...1
            case .eyeX: return -1...1
            case .eyeY: return -1...1
            case .brow: return -1...1
            case .mouthOpen: return 0...1
            case .mouthWide: return 0...1
            case .mouthRound: return 0...1
            case .mouthNarrow: return 0...1
            case .mouthSeal: return 0...1
            case .mouthForm: return -1...1
            case .mouthCY: return -1...1
            case .body: return -1...1
            // Past 1 (all a performance asks for) is for a host that asks, as far as the figure can go: `RigSceneMotion.bodyLiftLimit`.
            case .bodyLift: return -2.4...2.4
            case .bodyPitch, .torsoTurn, .armRaiseL, .armRaiseR, .armSwingL, .armSwingR: return -1...1
            case .bodyYaw: return 0...1
            case .physAmp: return 0...3
            case .soft: return 0...3
            case .browAngL: return -1...1
            case .browAngR: return -1...1
            case .browAngSym: return -1...1
            case .bangL: return -1...1
            case .bangC: return -1...1
            case .bangR: return -1...1
            case .armY: return -1...1
            case .armPos: return -1...1
            case .bust: return 0...4
            case .bustY: return -3...3
            case .irisScale: return 0.5...1.3
            case .eyeWide: return 0...1
            case .eyeSmile: return 0...1
            case .mouthEase: return 0...1
            case .eyeEase: return 0...1
            case .fhAmp: return 0...3
            case .fhSoft: return 0...2
            case .eyeCY: return -1...1
            case .eyeCAng: return -1...1
            case .mouthCAng: return -1...1
            case .eyeScaleL: return 0.5...1.5
            case .eyeScaleR: return 0.5...1.5
            case .mouthScale: return 0.5...1.5
            }
        }
    }
    public subscript(_ key: Key) -> Double {
        get { self[keyPath: key.path] }
        set { self[keyPath: key.path] = newValue }
    }
    public static func sanitize(_ patch: [String: JSONValue]) -> [String: JSONValue] {
        var result: [String: JSONValue] = [:]
        let flags: Set<String> = ["idle", "hairWind", "breathing", "blink", "rand", "thinking", "singing", "talk", "mouse", "phys"]
        for (name,value) in patch {
            if flags.contains(name) { if case .bool = value { result[name] = value }; continue }
            let number: Double
            switch value {
            case .number(let n): number = n
            case .integer(let literal):
                guard let n = Double(literal) else { continue }; number = n
            default: continue
            }
            guard number.isFinite else { continue }
            if let key = Key(rawValue: name) { result[name] = .number(min(key.limits.upperBound,max(key.limits.lowerBound,number))) }
            else { result[name] = value } // Source sanitization retains unknown finite numeric fields.
        }
        return result
    }
    public mutating func apply(_ patch: [String: JSONValue]) {
        for (name,value) in Self.sanitize(patch) {
            if let key = Key(rawValue: name), case .number(let number) = value { self[key] = number }
            if case .bool(let flag) = value {
                switch name {
                case "idle": idle = flag
                case "hairWind": hairWind = flag
                case "breathing": breathing = flag
                case "blink": blink = flag
                case "rand": rand = flag
                case "thinking": thinking = flag
                case "singing": singing = flag
                case "talk": talk = flag
                case "mouse": mouse = flag
                case "phys": phys = flag
                default: break
                }
            }
        }
    }
    mutating func copyAutomation(from d: Self) {
        idle = d.idle
        hairWind = d.hairWind
        breathing = d.breathing
        blink = d.blink
        rand = d.rand
        thinking = d.thinking
        singing = d.singing
        talk = d.talk
        mouse = d.mouse
        phys = d.phys
    }
}
