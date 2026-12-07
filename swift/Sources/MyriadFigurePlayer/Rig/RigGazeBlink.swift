import Foundation

/// gazeBlink.ts: a look carried a long way, head and eyes together, usually takes a blink as it sets off.
public struct RigGazeBlink: Codable, Sendable {
    public static let travel = 0.32, chance = 0.75
    private static let eyeShare = 0.5, movingSpeed = 0.6, arrivedSpeed = 0.25, restSeconds = 0.9
    /// Nil before the first frame (the source's NaN).
    private var lastX: Double?, lastY: Double?
    private var moving = false, travelled = 0.0, decided = false
    /// Nil until the first blink (the source's +Infinity).
    private var sinceBlink: Double?
    public init() {}
    /// True when this look should start a blink now. `random` is drawn only once a long look is decided.
    public mutating func step(angleX: Double, angleY: Double, eyeX: Double, eyeY: Double, elapsed: Double, blinking: Bool, random: () -> Double) -> Bool {
        let x = Self.finite(angleX) + Self.eyeShare * Self.finite(eyeX), y = Self.finite(angleY) + Self.eyeShare * Self.finite(eyeY)
        let step = elapsed.isFinite ? max(0,elapsed) : 0
        sinceBlink = blinking ? 0 : sinceBlink.map { $0 + step }
        let moved = lastX.flatMap { px in lastY.map { hypot(x - px,y - $0) } } ?? 0
        lastX = x; lastY = y
        guard step > 0 else { return false }
        let speed = moved / step
        if !moving {
            if speed < Self.movingSpeed { return false }
            moving = true; travelled = 0; decided = false
        } else if speed < Self.arrivedSpeed { moving = false; return false }
        travelled += moved
        if decided || travelled < Self.travel { return false }
        decided = true
        return (sinceBlink ?? .infinity) >= Self.restSeconds && random() < Self.chance
    }
    private static func finite(_ value: Double) -> Double { value.isFinite ? value : 0 }
}
