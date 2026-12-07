import Foundation

/// Shared mouthRuntime.ts state. Material selection and temporal transitions are separate stages.
public struct RigMouthMorph: Codable, Sendable {
    public var centerX, centerY, width, height, openMix, wide, round, narrow, openCenterY, openHeight: Double
}
public struct RigFacialAnchor: Codable, Sendable { public let x0, y0, x1, y1, cx, cy: Double
    public init(x0: Double, y0: Double, x1: Double, y1: Double, cx: Double, cy: Double) { self.x0 = x0; self.y0 = y0; self.x1 = x1; self.y1 = y1; self.cx = cx; self.cy = cy }
}

public enum RigMouthDeformation {
    public enum Kind: String, Codable, Sendable { case continuous, cry }
    public struct Driver: Codable, Sendable { public var eyeCry, mouthCAng, mouthCY, mouthForm, mouthScale: Double }
    public struct Motion: Codable, Sendable { public var maniacUpperMouthPulse, sillyMouthOpen: Double }
    public struct Frame: Codable, Sendable {
        public var mouth, face: RigFacialAnchor
        public var faceAxes: RigFaceAxes?
        public var faceScale: Double
        public var morph: RigMouthMorph
        public var expression: Driver
        public var jawDrop, jawOpen, time: Double
        public var stylizedMotion: Motion?
    }
    private static let continuous: Set<String> = ["mouthOpen", "mouthWide", "mouthRound", "mouthNarrow", "mouthClose", "mouthManiac", "mouthSilly"]
    private static let speaking: Set<String> = ["mouthOpen", "mouthWide", "mouthRound", "mouthNarrow"]
    public static func resolve(fade: String?) -> Kind? {
        guard let fade else { return nil }
        return fade == "mouthCry" ? .cry : continuous.contains(fade) ? .continuous : nil
    }
    public static func deform(_ input: SIMD2<Double>, rest: SIMD2<Double>, source s: RigFeatureLayer, frame f: Frame, kind: Kind) -> SIMD2<Double> {
        var p = input
        let d = f.expression, m = f.morph, mouth = f.mouth, fade = s.fade ?? "", continuous = kind == .continuous
        if continuous {
            let speaking = Self.speaking.contains(fade), cy = speaking ? m.openCenterY : m.centerY, height = speaking ? m.openHeight : m.height
            let tilted = f.faceAxes.map { $0.sin != 0 } ?? false
            var ox = rest.x - (s.x + s.w / 2), oy = rest.y - (s.y + s.h / 2)
            if tilted, let a = f.faceAxes { let along = ox * a.cos + oy * a.sin; oy = oy * a.cos - ox * a.sin; ox = along }
            let lx = ox / max(1,s.w / 2), ly = oy / max(1,s.h / 2)
            let xm = min(1,abs(lx)), ym = min(1,abs(ly))
            let pinch = 1 - m.round * 0.13 * (0.28 + pow(ym,1.35)) + m.wide * 0.035 * (1 - ym)
            p.x = m.centerX + lx * (m.width / 2) * pinch
            let curve = (0.075 + m.round * 0.14 - m.wide * 0.025) * pow(xm,1.65)
            let cupid = m.openMix * height * 0.034 * pow(1 - xm,2)
            let lower = height * (0.018 + m.openMix * 0.018) * (1 - pow(xm,1.7))
            let upperRail = cy - height / 2 + height * curve - cupid
            let lowerRail = cy + height / 2 - height * curve * 0.82 + lower
            let progress = RigShell.clamp((ly + 1) / 2), anchored = pow(progress,1 + m.openMix * 0.12)
            let tracked = upperRail + (lowerRail - upperRail) * anchored, resting = cy + ly * (height / 2)
            p.y = resting + (tracked - resting) * RigShell.smooth(m.openMix)
            if tilted, let a = f.faceAxes {
                let along = p.x - m.centerX, down = p.y - cy
                p.x = m.centerX + along * a.cos - down * a.sin; p.y = cy + along * a.sin + down * a.cos
            }
        }
        if (continuous || fade == "mouthCry"), fade != "mouthSilly" {
            if d.mouthScale != 1 { p.x = mouth.cx + (p.x - mouth.cx) * d.mouthScale; p.y = mouth.cy + (p.y - mouth.cy) * d.mouthScale }
            let jawY = RigShell.clamp((rest.y - s.y) / max(1,s.h))
            p.y += f.jawDrop * (0.08 + RigShell.smooth((jawY - 0.18) / 0.82) * 0.72)
        }
        if Self.speaking.contains(fade) || fade == "mouthClose" || fade == "mouthManiac" {
            if fade == "mouthManiac" {
                let q = abs(p.x - mouth.cx) / ((mouth.x1 - mouth.x0) / 2 + 4)
                p.y -= d.mouthForm * 0.28 * 6 * f.faceScale * (pow(q,1.5) - 0.35)
            } else {
                let lx = RigShell.clamp((rest.x - s.x - s.w / 2) / max(1,s.w / 2),-1,1)
                let articulation = 1 - m.openMix * (0.2 + m.round * 0.45 + m.narrow * 0.1)
                let amplitude = m.width * d.mouthScale * 0.28 * articulation
                p.y -= d.mouthForm * amplitude * (pow(abs(lx),1.5) - 0.4)
            }
        }
        if fade == "mouthCry" {
            let lx = abs(rest.x - mouth.cx) / ((mouth.x1 - mouth.x0) / 2 + 4), sob = sin(f.time * 2.55 + 0.35)
            p.y += d.mouthCY * 14 * f.faceScale
            p.y += RigShell.smooth(d.eyeCry) * sob * 0.42 * f.faceScale * (0.45 + 0.55 * (1 - min(1,lx)))
        }
        if fade == "mouthManiac" {
            p.y += d.mouthCY * 14 * f.faceScale
            if let motion = f.stylizedMotion {
                let ly = RigShell.clamp((rest.y - s.y) / max(1,s.h)), pulse = motion.maniacUpperMouthPulse
                let anchor = m.centerY - m.height * 0.045
                let sx = m.centerX + (p.x - m.centerX) * (1 - pulse * 0.5), sy = anchor + (p.y - anchor) * (1 + pulse * 3.4)
                let weight = 1 - RigShell.smooth((ly - 0.16) / 0.31)
                p.x += (sx - p.x) * weight; p.y += (sy - p.y) * weight
            }
            p = RigFeatureDeformation.rotate(p, center: SIMD2(mouth.cx,mouth.cy), radians: d.mouthCAng * 0.24)
        }
        if fade == "mouthSilly", let motion = f.stylizedMotion {
            let lx = RigShell.clamp((rest.x - (s.x + s.w / 2)) / max(1,s.w / 2),-1,1)
            let ly = RigShell.clamp((rest.y - (s.y + s.h / 2)) / max(1,s.h / 2),-1,1)
            let opening = RigShell.clamp(motion.sillyMouthOpen), lobe = sin(.pi * abs(lx)), scale = max(1,s.h)
            let x = m.centerX + (p.x - m.centerX) * 0.88
            let y = m.centerY - scale * 0.04 + lobe * scale * 0.12 + ly * scale * 0.025
            p.x = x + (p.x - x) * opening; p.y = y + (p.y - y) * opening
        }
        if fade == "mouthClose" {
            p.y += d.mouthCY * 14 * f.faceScale
            p = RigFeatureDeformation.rotate(p, center: SIMD2(mouth.cx,mouth.cy), radians: d.mouthCAng * 0.35)
        }
        return p
    }
    public static func jaw(_ input: SIMD2<Double>, restY: Double, frame f: Frame) -> SIMD2<Double> {
        var p = input
        let start = f.mouth.cy - (f.face.y1 - f.face.y0) * 0.025
        let weight = RigShell.smooth((restY - start) / max(1,f.face.y1 - start))
        p.y += f.jawDrop * weight
        p.x += (f.face.cx - p.x) * f.jawOpen * 0.006 * weight * weight
        return p
    }
}
