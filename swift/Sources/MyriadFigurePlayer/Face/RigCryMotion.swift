import Foundation

/// cryMotion.ts, sampled using the player's finite clock and expression values.
public enum RigCryMotion {
    public struct Mouth: Codable, Sendable {
        public var mouthOpen = 0.0, mouthForm = 0.0, mouthCY = 0.0, mouthScale = 0.0
    }
    public static func mouth(intensity: Double, time: Double) -> Mouth {
        let amount = RigShell.clamp(intensity)
        if amount <= 0.001 { return Mouth() }
        let sob = 0.5 + 0.5 * sin(time * 2.55 + 0.35), tremble = sin(time * 4.4 + 0.3), uneven = sin(time * 2.15 + 1.1)
        return Mouth(mouthOpen: amount * (0.415 + sob * 0.055 + tremble * 0.018),
                     mouthForm: amount * (-0.58 + sin(time * 3.2 + 0.8) * 0.022),
                     mouthCY: amount * (uneven * 0.012 + sin(time * 5.9 + 1.6) * 0.004),
                     mouthScale: amount * (0.1 + sob * 0.025))
    }
    public static func tears(time: Double, side: String?, intensity: Double, faceScale: Double) -> SIMD2<Double> {
        let phase = side == "L" ? 0.35 : 2.05
        let flow = 1.8 + sin(time * 2.15 + phase) * 0.75 + sin(time * 0.83 + phase * 1.7) * 0.35
        let drift = sin(time * 1.27 + phase) + sin(time * 0.61 + phase * 1.4) * 0.35
        let amount = RigShell.clamp(intensity), scale = max(0,faceScale)
        return SIMD2(drift * 0.45 * amount * scale,flow * amount * scale)
    }
}
