import Foundation

/// Current hairPhysics.ts: each authored lock owns a fixed-length particle chain.
public enum RigHairPhysics {
    public struct Strand: Codable, Sendable { public var x, rootY, tipY: Double }
    /// hairStrandDynamics (hairPhysics.ts:126); `lengthRatio` (9619330da) is the lock's length over the face's height, 1 when
    /// it cannot be read: the same clamped value as `amplitudeScale`, kept apart as upstream keeps it.
    public struct Dynamics: Codable, Sendable { public var lengthRatio, amplitudeScale, stiffnessScale, dampingScale: Double }
    /// Retained for the recorded historical single-spring numerical regression.
    /// Production bindings and motion use Spring.chain exclusively.
    public struct State: Codable, Sendable {
        public var x = 0.0, v = 0.0, dx = 0.0
        public mutating func step(target: Double, stiffness: Double, damping: Double, elapsed: Double) {
            guard elapsed.isFinite, elapsed > 0 else { return }
            let bounded = min(elapsed,0.05), steps = max(1,Int(ceil(bounded / (1 / 120.0)))), dt = bounded / Double(steps)
            for _ in 0..<steps { let a = -stiffness * (x - target) - damping * v; v += a * dt; x += v * dt }
            dx = x - target
        }
    }
    public struct Spring: Codable, Sendable {
        public var supportX = 0.0, supportY = 0.0
        public var rootX, rootY: Double
        public var chain: RigHairChain
        public var phase, amplitudeScale, stiffnessScale, dampingScale: Double
        /// hairPhysics.ts:47 (9619330da): the lock's length over the face's height; how far it hangs back from a tilt.
        /// Absent in a spring stored before it, which reads its equal `amplitudeScale`.
        public var lengthRatio: Double?
        /// hairPhysics.ts:67: the lock's own share of frequency and damping ratio: a lock of front hair's, or one of a pair of
        /// twin tails'.
        public var frequencyScale, dampingRatioScale: Double?
        public init(strand: Strand, dynamics: Dynamics, phase: Double, character: Character? = nil) throws {
            rootX = strand.x; rootY = strand.rootY
            chain = try .init(rootX: strand.x,rootY: strand.rootY,tipX: strand.x,tipY: max(strand.tipY,strand.rootY + 1),links: Double(RigHairPhysics.chainLinks))
            self.phase = phase; lengthRatio = dynamics.lengthRatio; amplitudeScale = dynamics.amplitudeScale; stiffnessScale = dynamics.stiffnessScale; dampingScale = dynamics.dampingScale
            frequencyScale = character?.frequencyScale; dampingRatioScale = character?.dampingRatioScale
        }
        public var sample: RigSecondaryDeformation.SpringSample {
            .init(stiff: .init(dx: 0),soft: .init(dx: 0),vertical: .init(dx: 0),rootX: rootX,amplitudeScale: amplitudeScale,chain: chain)
        }
        public mutating func step(frontHair: Bool, wind: Bool, faceScale: Double, time: Double, frontSoft: Double, rearSoft: Double, elapsed: Double) {
            let breeze = (wind ? 1.0 : 0) * (1.8 * sin(time * 0.8 + phase) + sin(time * 1.9 + phase * 2.3))
            let base = frontHair ? RigHairPhysics.frontChain : RigHairPhysics.rearChain
            let softness = frontHair ? frontSoft : rearSoft
            let soft = softness.isNaN ? Double.nan : max(0,softness)
            // hairPhysics.ts:184–185 (9619330da, 71eb59534): its limit.
            let tuning = RigHairChain.Tuning(omega: base.omega * sqrt(stiffnessScale) * (frequencyScale ?? 1),damping: base.damping * (dampingRatioScale ?? 1),carry: base.carry,tipStiffness: base.tipStiffness / (1 + 0.3 * soft),drag: base.drag,limit: base.limit)
            chain.step(rootX: rootX + supportX,rootY: rootY + supportY,tuning: tuning,
                       windX: breeze * (frontHair ? 0.2 : 0.4) * faceScale * tuning.omega * tuning.omega,elapsed: elapsed)
        }
    }
    public static let chainLinks = 5
    /// FRONT_HAIR_CHAIN, REAR_HAIR_CHAIN (hairPhysics.ts:82–83); a bang swings at most 30°, rear hair 45° (71eb59534).
    private static let frontChain = RigHairChain.Tuning(omega: 24,damping: 0.7,carry: 0.8,tipStiffness: 0.8,drag: 10,limit: 0.52)
    private static let rearChain = RigHairChain.Tuning(omega: 12,damping: 0.9,carry: 0.55,tipStiffness: 0.6,drag: 3,limit: 0.79)
    /// hairHangShare (hairPhysics.ts:102, 9619330da): how much of a tilt a lock hangs back from, toward the vertical. Bangs
    /// are short and held at the hairline, so they go round with the head; a lock longer than the face hangs free like a
    /// rigger's droop-by-AngleZ sway.
    public static func hangShare(lengthRatio: Double, frontHair: Bool) -> Double {
        let t = RigShell.clamp((lengthRatio - 0.5) / (1.3 - 0.5))
        return (frontHair ? 0.5 : 0.7) * t * t * (3 - 2 * t)
    }
    public static func dynamics(rootY: Double, tipY: Double, referenceHeight: Double) -> Dynamics {
        let length = tipY - rootY
        guard length.isFinite, referenceHeight.isFinite, length > 0, referenceHeight > 0 else { return .init(lengthRatio: 1,amplitudeScale: 1,stiffnessScale: 1,dampingScale: 1) }
        let ratio = max(0.5,min(2.5,length / referenceHeight)), frequency = pow(ratio,-0.5)
        return .init(lengthRatio: ratio,amplitudeScale: ratio,stiffnessScale: pow(frequency,2),dampingScale: frequency)
    }
    public struct Character: Codable, Sendable { public var frequencyScale, dampingRatioScale: Double }
    /// hairPhysics.ts:92: front-hair-N detunes by its number on the golden ratio; a tuft wholly above the face is quicker and bouncier.
    public static func lockCharacter(name: String?, y: Double, h: Double, faceTop: Double, faceBottom: Double) -> Character {
        let detune = lockNumber(name).map { 1 + 0.12 * (2 * ($0 * 0.6180339887).truncatingRemainder(dividingBy: 1) - 1) } ?? 1
        let tuft = y + h < faceTop + (faceBottom - faceTop) * 0.1
        return .init(frequencyScale: detune * (tuft ? 1.5 : 1),dampingRatioScale: tuft ? 0.8 : 1)
    }
    /// rearStrandCharacters (hairPhysics.ts:144, 3406d06): each strand of rear hair's character apart from its length; nil
    /// for hair falling from the crown.
    ///
    /// A pair of twin tails swings from its ties, not from the scalp: looser, and they swing past and back once before they
    /// settle (TIED_FREQUENCY 0.85, TIED_DAMPING 0.4). A twin tail is rooted beside the face, below 0.3 of its height
    /// (TIED_ROOT_DROP) and above its chin, with one on the other side rooted within 0.25 of the face's height of it
    /// (TIED_PAIR_SPREAD). Hair spreading out below the chin, or a braid on one side, is not.
    public static func rearStrandCharacters(_ strands: [Strand], faceLeft: Double, faceRight: Double, faceTop: Double, faceBottom: Double) -> [Character?] {
        let height = faceBottom - faceTop
        func tied(_ s: Strand) -> Bool { (s.x < faceLeft || s.x > faceRight) && s.rootY > faceTop + height * 0.3 && s.rootY < faceBottom }
        let left = strands.filter { tied($0) && $0.x < faceLeft }, right = strands.filter { tied($0) && $0.x > faceRight }
        return strands.map { s in
            let paired = (s.x < faceLeft ? right : left).contains { abs($0.rootY - s.rootY) <= height * 0.25 }
            return tied(s) && paired ? Character(frequencyScale: 0.85,dampingRatioScale: 0.4) : nil
        }
    }
    /// layerBinding.ts STRAY_STRAND: a strand of rear hair shorter than this, in face heights, is a stray end. A vertex has
    /// one depth down the hair, averaged over the strands it follows; averaged with a strand a few pixels long, it ran from
    /// root to end within a row or two of the mesh, and the swing of the long lock beside it folded the hair there. So depth
    /// beside a stray end is measured along a longer strand: longer by strayRun times what it is short of this length,
    /// strayRise of that above its root and the rest below its end. Most of the way down to its root the hair still stays
    /// with her head; its own end is less than the whole way down, and swings less than it did.
    static let strayStrand = 0.45, strayRun = 3.0, strayRise = 0.15
    /// layerBinding.ts depthStrands: rear hair's strands as depth is measured along them: stray ends made longer, unless
    /// every strand is one.
    static func depthStrands(_ strands: [Strand], faceHeight: Double) -> [Strand] {
        func missing(_ s: Strand) -> Double { strayStrand * faceHeight - (s.tipY - s.rootY) }
        if strands.allSatisfy({ missing($0) > 0 }) { return strands }
        return strands.map { s in
            let more = strayRun * max(0,missing(s))
            return Strand(x: s.x,rootY: s.rootY - strayRise * more,tipY: s.tipY + (1 - strayRise) * more)
        }
    }
    /// `/^front-hair-(\d+)$/` then `Number(...)`.
    private static func lockNumber(_ name: String?) -> Double? {
        let prefix = "front-hair-"
        guard let name, name.hasPrefix(prefix) else { return nil }
        let digits = name.dropFirst(prefix.count)
        guard !digits.isEmpty, digits.unicodeScalars.allSatisfy({ $0.value >= 48 && $0.value <= 57 }) else { return nil }
        return Double(String(digits))
    }
    public static func frontParallax(vertexY: Double, layerY: Double, layerHeight: Double, faceTop: Double, faceBottom: Double) -> Double {
        let progress = RigShell.clamp((vertexY - layerY) / max(1,layerHeight))
        let release = RigShell.smooth((progress - 0.45) / (0.75 - 0.45)), scale = 0.2 + (1 - 0.2) * release
        let tail = max(0,layerY + layerHeight - faceBottom) / max(1,faceBottom - faceTop)
        return 1 - RigShell.smooth((tail - 0.2) / (0.45 - 0.2)) * (1 - scale)
    }
}
