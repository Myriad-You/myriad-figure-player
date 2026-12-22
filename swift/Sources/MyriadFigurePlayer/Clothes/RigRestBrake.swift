import Foundation

/// restBrake.ts (docs/format.md §5.10.1): what brings a hanging thing to rest once what carries it is still. A thing swings
/// as its own spring says for as long as its support moves, and is thrown past as far when the support stops; only on its
/// way back from there, with the support still, is it braked: sprung harder and all but critically damped. Still is told by
/// share: the support moves slower than `stillShare` of how fast it did in the last second.
struct RigRestBrake: Codable, Sendable {
    /// STILL, HOLD, MEMORY, HEADING, ON, OFF, LASTS, BRAKED_RATE, BRAKED_DAMPING.
    static let stillShare = 0.25, hold = 0.12, memory = 1.0, headingShare = 0.3, onset = 0.06, offset = 0.04, lasts = 1.2
    static let brakedRate = 2.5, brakedDamping = 0.9

    /// 0, off; 1, full on.
    private(set) var amount = 0.0
    private var level = 0.0, fastest = 0.0
    /// The support's speed alone, remembered the same.
    private var swiftest = 0.0
    private var still = false
    /// Still this frame, held or not.
    private var paused = false
    private var braked = 0.0
    /// The way the support last went.
    private var headingX = 0.0, headingY = 0.0
    /// Whether it has swung out that way, past where it rests, since the support stopped.
    private var thrown = false

    init() {}

    /// carry: the support this frame, how fast it goes (any two axes the thing swings on), and how fast that changes, as
    /// the speed the thing's own spring would make of it (÷ its ω).
    mutating func carry(_ dt: Double, _ vx: Double, _ vy: Double, change: Double) {
        let speed = RigGarmentOutline.jsHypot(vx,vy), now = RigGarmentOutline.jsHypot(speed,change)
        level = max(now,level * exp(-dt / Self.hold))
        fastest = max(now,fastest * exp(-dt / Self.memory))
        swiftest = max(speed,swiftest * exp(-dt / Self.memory))
        if speed > Self.headingShare * swiftest { headingX = vx; headingY = vy }
        still = level < Self.stillShare * fastest
        paused = now < Self.stillShare * fastest
        if !still { braked = 0 }
        if !paused { thrown = false }
    }

    /// step: one step of the thing's motion, how far it is from where it rests, and its velocity, on the axes of `carry`.
    mutating func step(_ h: Double, x: Double, y: Double, vx: Double, vy: Double) {
        let returning = x * vx + y * vy < 0
        if paused && !returning && x * headingX + y * headingY > 0 { thrown = true }
        let on = still && braked < Self.lasts && (braked > 0 || (thrown && returning))
        if on { braked += h }
        amount += ((on ? 1 : 0) - amount) * (1 - exp(-h / (on ? Self.onset : Self.offset)))
    }

    /// A spring's rate (ω) under the brake.
    func rate(_ omega: Double) -> Double { omega * (1 + (Self.brakedRate - 1) * amount) }
    /// A damping ratio under the brake: never less than its own.
    func damping(_ ratio: Double) -> Double { ratio + max(0,Self.brakedDamping - ratio) * amount }
}
