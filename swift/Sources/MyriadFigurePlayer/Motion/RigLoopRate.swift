import Foundation

/// What moves by itself made to come round whole in a loop a recording asks for (src/motion/loopRate.ts).
enum RigLoopRate {
    /// The rate nearest `rate` that comes round a whole number of times, once at least, in `loop` seconds; `rate` itself
    /// without a loop (0). `turn` is what one time round is in the rate's own units: 1 for Hz, 2π for radians a second.
    static func rate(_ rate: Double, loop: Double, turn: Double) -> Double {
        guard loop > 0 else { return rate }
        let times = ((rate * loop) / turn).rounded()
        let looped = max(1, times) * turn / loop
        // (A loop too short or too long for its numbers is none.)
        return looped.isFinite ? looped : rate
    }

    /// What a host asks for as a loop, in seconds; 0 for none, and for anything that is no length of time.
    static func length(_ seconds: Double?) -> Double {
        guard let seconds, seconds.isFinite, seconds > 0 else { return 0 }
        return seconds
    }

    /// The air at `time` for what stands `phase` along it (`breezeAt`): two slow swings that never repeat together, but in a loop.
    static func breeze(_ time: Double, _ phase: Double, loop: Double) -> Double {
        let turn = 2 * Double.pi
        let slow = rate(0.8, loop: loop, turn: turn), quick = rate(1.9, loop: loop, turn: turn)
        return 1.8 * sin(time * slow + phase) + sin(time * quick + phase * 2.3)
    }
}
