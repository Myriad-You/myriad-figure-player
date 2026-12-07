import Foundation

/// poseInertia.ts (e7dc3ebf2, a36a19c4d): head and body carry weight. Every source (cues, co-speech, the score, face
/// shifts, hand-offs between them) writes the composed pose; this last stage lets the head and torso follow it through a
/// critically damped spring with a speed cap, so no source and no hand-off can jerk them faster than a body moves.
/// Without it a cue reached a 20° tilt in about 0.15 s (over 200°/s).
public struct RigPoseInertia: Sendable {
    /// STIFFNESS (`:12`): natural frequency, rad/s; settles a step in about a fifth of a second.
    public static let stiffness = 24.0
    /// SPEED_CAPS (`:15`): speed caps in driver units per second (head angles: 1 unit is 30°), in the source's key order.
    static let speedCaps: [(key: RigDriver.Key, cap: Double)] = [(.angleX,8.5),(.angleY,7),(.angleZ,6),(.body,5),(.torsoTurn,5),(.bodyLift,5)]
    private var position: [Double?] = Array(repeating: nil,count: speedCaps.count), velocity = Array(repeating: 0.0,count: speedCaps.count)
    public init() {}
    /// Longest single integration step. Native deviation: the source takes one semi-implicit Euler step per animation
    /// substep. At stiffness 24 that step is stable only below about 1/29 s, and at 1/30 s it already zig-zags. The web
    /// draws at display rate, but native also draws at 30 and 10 fps (the latter in 0.05 s substeps), and catch-up frames
    /// take 0.05 s substeps everywhere. At 0.05 s one step overshoots, and the head swings between the speed caps for
    /// good. Steps up to 1/60 s run exactly as the source does, so 60 and 120 fps match it bit for bit. Longer steps are
    /// split into equal pieces of at most 1/60 s, so every rate samples the 60 fps path.
    static let longestStep = 1.0 / 60
    /// step (`:32`): replaces the carried channels of `pose` with where the body has got to.
    public mutating func step(_ pose: inout RigDriver, elapsed dt: Double) {
        if !(dt > 0) { return }
        let pieces = max(1,Int((dt / Self.longestStep - 1e-9).rounded(.up))), h = pieces == 1 ? dt : dt / Double(pieces)
        for (i,channel) in Self.speedCaps.enumerated() {
            let target = pose[channel.key]
            guard var at = position[i] else { position[i] = target; velocity[i] = 0; continue }
            var v = velocity[i]
            for _ in 0..<pieces {
                let accel = Self.stiffness * Self.stiffness * (target - at) - 2 * Self.stiffness * v
                v = RigTurnKeyforms.jsMax(-channel.cap,RigTurnKeyforms.jsMin(channel.cap,v + accel * h)); at += v * h
            }
            velocity[i] = v; position[i] = at
            pose[channel.key] = at
        }
    }
}
