import Foundation

/// Material hysteresis, timed drawing handoff and symmetric bridges from mouthTransition.ts.
public struct RigMouthTransition: Codable, Sendable {
    public struct Input: Codable, Sendable { public var mouthOpen, mouthWide, mouthRound, mouthNarrow, maniac, mouthSeal, mouthEase: Double }
    public struct Sample: Codable, Sendable {
        public let material, from, to: RigMouthMaterial
        public let bridge, widthScale, heightScale, shapeNeutralization, centerOffsetX, centerOffsetY: Double
        public var previous: RigMouthMaterial
        public var handoff: Double
        private enum CodingKeys: String, CodingKey { case material, from, to, bridge, widthScale, heightScale, shapeNeutralization, centerOffsetX, centerOffsetY, previous, handoff }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            material = try c.decode(RigMouthMaterial.self,forKey: .material)
            from = try c.decode(RigMouthMaterial.self,forKey: .from); to = try c.decode(RigMouthMaterial.self,forKey: .to)
            bridge = try c.decode(Double.self,forKey: .bridge); widthScale = try c.decode(Double.self,forKey: .widthScale); heightScale = try c.decode(Double.self,forKey: .heightScale)
            shapeNeutralization = try c.decode(Double.self,forKey: .shapeNeutralization); centerOffsetX = try c.decode(Double.self,forKey: .centerOffsetX); centerOffsetY = try c.decode(Double.self,forKey: .centerOffsetY)
            previous = try c.decodeIfPresent(RigMouthMaterial.self,forKey: .previous) ?? material
            handoff = try c.decodeIfPresent(Double.self,forKey: .handoff) ?? 1
        }
        fileprivate init(material: RigMouthMaterial, from: RigMouthMaterial, to: RigMouthMaterial, bridge: Double, widthScale: Double, heightScale: Double, shapeNeutralization: Double, centerOffsetX: Double, centerOffsetY: Double, previous: RigMouthMaterial, handoff: Double) {
            self.material = material; self.from = from; self.to = to; self.bridge = bridge; self.widthScale = widthScale; self.heightScale = heightScale; self.shapeNeutralization = shapeNeutralization; self.centerOffsetX = centerOffsetX; self.centerOffsetY = centerOffsetY; self.previous = previous; self.handoff = handoff
        }
    }
    public static let handoffSeconds = 0.08
    private struct Coefficients: Sendable {
        public var width: Float = 0, height: Float = 0, neutral: Float = 0, x: Float = 0, y: Float = 0
    }
    private let profile: RigMouthProfile
    private var table: [Coefficients]
    public private(set) var active: RigMouthMaterial = .mouthClose
    private var previous: RigMouthMaterial = .mouthClose
    // nil represents the upstream's -Infinity, and remains JSON encodable.
    private var switchedAt: Double?
    public init(profile: RigMouthProfile) throws {
        // Runtime profiles come from the bounded playback importer, not arbitrary bridge lists.
        try profile.validate(canvasWidth: 32768, canvasHeight: 32768)
        self.profile = profile
        table = Array(repeating: Coefficients(), count: 36)
        for i in 0..<6 { table[i * 6 + i] = Coefficients(width: 1,height: 1) }
        for b in profile.bridges {
            let value = Coefficients(width: Float(b.widthScale), height: Float(b.heightScale), neutral: Float(b.neutralization), x: Float(b.centerOffsetX), y: Float(b.centerOffsetY))
            table[b.first.index * 6 + b.second.index] = value; table[b.second.index * 6 + b.first.index] = value
        }
    }
    private enum CodingKeys: String, CodingKey { case profile, active, previous, switchedAt }
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        try self.init(profile: c.decode(RigMouthProfile.self, forKey: .profile))
        active = try c.decode(RigMouthMaterial.self, forKey: .active)
        previous = try c.decodeIfPresent(RigMouthMaterial.self,forKey: .previous) ?? active
        switchedAt = try c.decodeIfPresent(Double.self,forKey: .switchedAt)
        if let switchedAt, !switchedAt.isFinite { throw FigureError.invalid(String(localized: "rigAsset.error.mouthSwitchTime", defaultValue: "嘴形交接时间无效")) }
    }
    public func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: CodingKeys.self)
        try c.encode(profile, forKey: .profile); try c.encode(active, forKey: .active)
        try c.encode(previous,forKey: .previous); try c.encodeIfPresent(switchedAt,forKey: .switchedAt)
    }
    public mutating func sample(_ input: Input, time: Double? = nil) -> Sample {
        let time = time.flatMap { $0.isFinite ? $0 : nil }
        let scores = Self.scores(input)
        var strongest = 0, runner = 1
        if scores[runner] > scores[strongest] { strongest = 1; runner = 0 }
        for i in 2..<6 {
            if scores[i] > scores[strongest] { runner = strongest; strongest = i }
            else if scores[i] > scores[runner] { runner = i }
        }
        let materials = RigMouthMaterial.allCases, target = materials[strongest]
        if target != active, Double(scores[strongest]) > Double(scores[active.index]) + Self.margin(target,active) {
            let early = time.map { ($0 - (switchedAt ?? -.infinity)) / Self.handoffSeconds < 0.5 } ?? false
            previous = early ? previous : active
            active = target; switchedAt = time
        }
        let handoff = time.map { RigShell.clamp(($0 - (switchedAt ?? -.infinity)) / Self.handoffSeconds) } ?? 1
        let first = Double(scores[strongest]), second = Double(scores[runner]), total = first + second
        let balance = total > 1e-5 ? 1 - abs(first - second) / total : 0
        let bridge = Self.smoother((balance - 0.28) / 0.72), c = table[strongest * 6 + runner]
        return Sample(material: active, from: materials[runner], to: target, bridge: bridge, widthScale: 1 - (1 - Double(c.width)) * bridge, heightScale: 1 - (1 - Double(c.height)) * bridge, shapeNeutralization: Double(c.neutral) * bridge, centerOffsetX: Double(c.x) * bridge, centerOffsetY: Double(c.y) * bridge,previous: handoff < 1 ? previous : active,handoff: handoff)
    }
    public static func regular(_ input: Input, active: RigMouthMaterial?) -> RigMouthMaterial {
        if let active, active != .mouthManiac { return active }
        var regular = input; regular.maniac = 0
        let scores = scores(regular)
        var strongest = 0
        for i in 1..<scores.count where scores[i] > scores[strongest] { strongest = i }
        return RigMouthMaterial.allCases[strongest]
    }
    private static func unit(_ x: Double) -> Double { x.isFinite ? RigShell.clamp(x) : 0 }
    private static func smoother(_ x: Double) -> Double { let t = unit(x); return t * t * t * (t * (t * 6 - 15) + 10) }
    private static func scores(_ input: Input) -> [Float] {
        let presence = smoother((unit(input.mouthOpen) - 0.035) / (0.14 + unit(input.mouthEase) * 0.04)) * (1 - smoother(unit(input.mouthSeal)))
        let total = unit(input.mouthWide) + unit(input.mouthRound) + unit(input.mouthNarrow), scale = total > 1 ? 1 / total : 1
        let wide = unit(input.mouthWide) * scale, round = unit(input.mouthRound) * scale, narrow = unit(input.mouthNarrow) * scale
        let ordinary = max(0,1 - wide - round - narrow), maniac = smoother(unit(input.maniac)), regular = 1 - maniac
        return [(1 - presence) * regular,presence * ordinary * regular,presence * wide * regular,presence * round * regular,presence * narrow * regular,maniac].map(Float.init)
    }
    private static func margin(_ first: RigMouthMaterial, _ second: RigMouthMaterial) -> Double {
        if first == .mouthClose || second == .mouthClose { return 0.04 }
        if first == .mouthNarrow, second != .mouthManiac { return 0.3 }
        if first == .mouthManiac || second == .mouthManiac { return 0.055 }
        if first == .mouthRound || second == .mouthRound { return 0.08 }
        if first == .mouthNarrow || second == .mouthNarrow { return 0.07 }
        return 0.08
    }
}
