import Foundation

/// poseInertia.ts: head and body carry weight. Every source (cues, co-speech, the score, face
/// shifts, hand-offs between them) writes the composed pose; this last stage lets the head and torso follow it through a
/// critically damped spring with a speed cap, so no source and no hand-off can jerk them faster than a body moves.
/// Without it a cue reached a 20° tilt in about 0.15 s (over 200°/s).
public struct RigPoseInertia: Sendable {
    /// STIFFNESS: natural frequency, rad/s; settles a step in about a fifth of a second.
    public static let stiffness = 24.0
    /// SPEED_CAPS: speed caps in driver units per second (head angles: 1 unit is 30°), in the source's key order. A
    /// standing figure's lean toward the viewer (`bodyPitch`) is her whole trunk's, at most 3 a second; a bust's is a
    /// nudge in its shader and is not carried (`step`'s `leans`).
    static let speedCaps: [(key: RigDriver.Key, cap: Double)] = [(.angleX,8.5),(.angleY,7),(.angleZ,6),(.body,5),(.torsoTurn,5),(.bodyLift,5),(.bodyPitch,3)]
    private var position: [Double?] = Array(repeating: nil,count: speedCaps.count), velocity = Array(repeating: 0.0,count: speedCaps.count)
    public init() {}
    /// MAX_STEP: the longest integration step; a step is split in equal pieces no longer, so every frame rate moves
    /// alike.
    static let longestStep = 1.0 / 240
    /// step: replaces the carried channels of `pose` with where the body has got to after `dt` seconds. `leans`: whether
    /// she is a standing figure, whose lean toward the viewer is carried (`figurePitch`). When she is not, her `bodyPitch`
    /// stays as composed, and a lean carried before is let go (as the web's player, kept across packages, lets a figure's
    /// go on a bust).
    ///
    /// The pose given is the composed one each step, not one carried before: a host keeps its composition apart from
    /// what this gives (poseInertia.ts `release`), or its spring starts over from a lagging point every step.
    public mutating func step(_ pose: inout RigDriver, elapsed dt: Double, leans: Bool = false) {
        if !(dt > 0) { return }
        let pieces = max(1,Int((dt / Self.longestStep - 1e-9).rounded(.up))), h = dt / Double(pieces)
        for (i,channel) in Self.speedCaps.enumerated() {
            if channel.key == .bodyPitch && !leans { position[i] = nil; velocity[i] = 0; continue }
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
