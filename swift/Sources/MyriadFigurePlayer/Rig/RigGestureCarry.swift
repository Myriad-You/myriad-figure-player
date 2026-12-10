import Foundation

/// Her body answers a raised hand, a little (gestureCarry.ts). Raising a hand, she leans a touch toward it and tips her
/// head that way. A hand to her chin takes her head's weight, and a hand to her chest bows her head a little. Each answer
/// is held small and comes on with the arm's rise. When she lets go, it settles back with a slight give past rest.
///
/// It goes on after the pose's own composition and inertia (`RigPoseInertia`), with what the scene's gesture arms raised
/// (`RigSceneMotion.raisedGestures`). `release` takes it off again before the next step composes, so nothing that
/// composes ever sees it. With no gesture ever raised it adds nothing at all.
public struct RigGestureCarry: Sendable {
    /// The keys it moves: headRoll, headPitch, bodyLean.
    static let keys: [RigDriver.Key] = [.angleZ, .angleY, .body]
    /// ANSWERS: per gesture, for a hand on the picture's right, as `keys`. The left mirrors the tilt and the lean, not
    /// the nod. + tilts her head and leans her body toward that side, and + raises her face.
    static let answers: [String: [Double]] = ["wave": [0.09, 0.02, 0.07], "point": [0.06, 0.03, 0.04], "chest": [0.04, -0.05, 0.02], "chin": [0.1, -0.03, 0.03]]
    /// OMEGA, ZETA: the answer's spring, about the arm's own rise and a little under critical.
    static let omega = 2 * Double.pi * 1.3, zeta = 0.62
    /// REST: back at rest this close, it is put exactly at rest.
    static let rest = 1e-5
    private var x = [0.0, 0.0, 0.0], v = [0.0, 0.0, 0.0], applied = [0.0, 0.0, 0.0]
    public init() {}

    /// Takes off what the last step added, for the composition to go on from its own pose.
    public mutating func release(_ pose: inout RigDriver) {
        for (k, key) in Self.keys.enumerated() {
            if applied[k] != 0 { pose[key] -= applied[k] }
            applied[k] = 0
        }
    }

    /// Moves the answer toward what the gestures `raised` on each side ([L, R]) ask, and adds it to `pose`.
    public mutating func step(_ pose: inout RigDriver, elapsed dt: Double, raised: [String?]) {
        // (Nor a step of no finite length: the reference would never finish its substeps.)
        if !(dt > 0) || !dt.isFinite { return }
        var target = [0.0, 0.0, 0.0]
        for (name, s) in zip(raised, [-1.0, 1.0]) {
            guard let name, let answer = Self.answers[name] else { continue }
            target[0] += s * answer[0]
            target[2] += s * answer[2]
            target[1] += answer[1]
        }
        let n = (dt / (1.0 / 240) - 1e-9).rounded(.up), h = dt / n
        for k in 0..<3 {
            var x = self.x[k], v = self.v[k]
            let t = target[k]
            if x == t && v == 0 { continue }
            for _ in 0..<Int(n) {
                v += (-(Self.omega * Self.omega) * (x - t) - 2 * Self.zeta * Self.omega * v) * h
                x += v * h
            }
            if abs(x - t) < Self.rest && abs(v) < Self.rest * 10 { x = t; v = 0 }
            self.x[k] = x; self.v[k] = v
        }
        for (k, key) in Self.keys.enumerated() where x[k] != 0 {
            pose[key] += x[k]
            applied[k] = x[k]
        }
    }
}
