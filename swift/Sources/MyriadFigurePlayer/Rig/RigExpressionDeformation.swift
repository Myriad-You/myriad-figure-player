import Foundation

/// expressionDeformation.ts, with the display-size kernels from rig/{cry,dizzy,squeeze}Eye.ts.
/// Bitmap generation and temporal stylized-motion synthesis are separate stages.
public enum RigExpressionDeformation {
    public enum Kind: String, Codable, Sendable {
        case angerMark = "anger-mark", cryEye = "cry-eye", dizzyEye = "dizzy-eye", drool = "lovestruck-drool", face = "lovestruck-face", heart = "lovestruck-heart", noseLift = "nose-lift", sillyEye = "silly-eye", sweat = "speechless-sweat", squeezeEye = "squeeze-eye"
    }
    public struct Driver: Codable, Sendable { public var eyeOpenL, eyeOpenR, eyeX, eyeY, irisScale: Double }
    public struct Motion: Codable, Sendable {
        public var angerMarkOffsetY, angerMarkRotation, angerMarkScale, lovestruckDroolOffsetY, lovestruckFaceScale, lovestruckHeartScale, maniac, sillyEyeScale, sillyIrisOffsetXL, sillyIrisOffsetXR, sillyIrisOffsetYL, sillyIrisOffsetYR, speechlessSweatOffsetX, speechlessSweatOffsetY, speechlessSweatRotation, speechlessSweatScale: Double
    }
    public struct Frame: Codable, Sendable {
        public var expression: Driver
        public var faceAxes: RigFaceAxes
        public var faceScale: Double
        public var mouthMorph: RigMouthMorph
        public var stylizedMotion: Motion?
    }
    public struct Binding: Sendable {
        public let kind: Kind
        public let source: RigFeatureLayer
        public let eye: RigEyeAnchor?
        public init?(source: RigFeatureLayer, eye: RigEyeAnchor?) {
            guard let kind = RigExpressionDeformation.resolve(source, hasEye: eye != nil) else { return nil }
            self.kind = kind; self.source = source; self.eye = eye
        }
    }
    public static func resolve(_ source: RigFeatureLayer, hasEye: Bool) -> Kind? {
        let role = source.role, fade = source.fade
        if hasEye {
            if role == "eye-dizzy" || role == "eye_dizzy" || fade == "eyeDizzy" { return .dizzyEye }
            if role == "eye-squeeze" || role == "eye_squeeze" || fade == "eyeSqueeze" { return .squeezeEye }
            if role == "eye-cry" || role == "eye_cry" || fade == "eyeCry" { return .cryEye }
            if fade == "eyeSilly" { return .sillyEye }
            if fade == "lovestruckHeart" { return .heart }
        }
        switch fade {
        case "lovestruckFace": return .face
        case "lovestruckDrool": return .drool
        case "angerMark": return .angerMark
        case "speechlessSweat": return .sweat
        default: return role == "nose" ? .noseLift : nil
        }
    }
    public static func displayScale(kind: Kind, width: Double, height: Double, eye: RigEyeAnchor) -> Double {
        let layer = kind == .dizzyEye ? max(width,height) : width
        let span = kind == .dizzyEye ? max(eye.x1 - eye.x0,eye.y1 - eye.y0) : eye.x1 - eye.x0
        guard layer > 0, span > 0 else { return 1 }
        let fit = kind == .dizzyEye ? 0.92 : kind == .cryEye ? 1.1 : 1.04
        return RigShell.clamp(span * fit / layer,1,2.2)
    }
    public static func deform(_ input: SIMD2<Double>, restY: Double, binding b: Binding, tearHorizontal: Double, tearVertical: Double, frame f: Frame) -> SIMD2<Double> {
        var p = input
        let s = b.source, center = s.center, kind = b.kind
        if kind == .dizzyEye || kind == .squeezeEye || kind == .cryEye {
            let e = b.eye!, scale = displayScale(kind: kind, width: s.w, height: s.h, eye: e)
            if scale != 1 {
                let pivot = kind == .dizzyEye ? SIMD2(e.icx,e.icy) : center
                p = pivot + (p - pivot) * scale
            }
            if kind == .cryEye {
                let localY = (restY - s.y) / max(1,s.h), weight = RigShell.smooth((localY - 0.31) / 0.62)
                p.x += tearHorizontal * weight; p.y += tearVertical * weight
            }
            return p
        }
        guard let m = f.stylizedMotion else { return p }
        switch kind {
        case .sillyEye:
            let e = b.eye!, pivot = SIMD2(e.icx,e.icy), scale = 0.84 + m.sillyEyeScale * 0.16
            p = pivot + (p - pivot) * scale
            if s.role == "iris-silly" {
                let left = s.side == "L"
                p.x += (left ? m.sillyIrisOffsetXL : m.sillyIrisOffsetXR) * max(1,e.x1 - e.x0)
                p.y += (left ? m.sillyIrisOffsetYL : m.sillyIrisOffsetYR) * max(1,e.y1 - e.y0)
            }
        case .heart:
            let e = b.eye!, d = f.expression, open = s.side == "L" ? d.eyeOpenL : d.eyeOpenR
            p.x = e.icx + (p.x - e.icx) * d.irisScale; p.y = e.icy + (p.y - e.icy) * d.irisScale
            p.x += d.eyeX * 11 * f.faceScale; p.y += d.eyeY * 6 * f.faceScale
            p.y = e.closeY + (p.y - e.closeY) * (1 - 0.8 * RigShell.smooth((0.32 - open) / 0.32))
            p = center + (p - center) * m.lovestruckHeartScale
        case .face: p = center + (p - center) * m.lovestruckFaceScale
        case .drool:
            let a = f.faceAxes, along = f.mouthMorph.width * 0.48, down = f.mouthMorph.height * 0.18, drip = m.lovestruckDroolOffsetY * f.faceScale
            let x = f.mouthMorph.centerX + along * a.cos - down * a.sin, y = f.mouthMorph.centerY + along * a.sin + down * a.cos
            p.x += x - center.x - drip * a.sin; p.y += y - center.y + drip * a.cos
        case .noseLift:
            p.y -= m.maniac * 10 * f.faceScale * RigShell.smooth((restY - s.y) / max(1,s.h))
        case .angerMark, .sweat:
            let anger = kind == .angerMark, scale = anger ? m.angerMarkScale : m.speechlessSweatScale
            let angle = anger ? m.angerMarkRotation : m.speechlessSweatRotation
            let x = anger ? 0 : m.speechlessSweatOffsetX * f.faceScale
            let y = (anger ? m.angerMarkOffsetY : m.speechlessSweatOffsetY) * f.faceScale
            let local = (p - center) * scale, c = cos(angle), sn = sin(angle)
            p.x = center.x + local.x * c - local.y * sn + x
            p.y = center.y + local.x * sn + local.y * c + y
        default: break // The three display-only eye kinds returned above.
        }
        return p
    }
}
