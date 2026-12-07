import Foundation

public struct RigEyeAnchor: Codable, Sendable {
    public init(x0: Double, y0: Double, x1: Double, y1: Double, icx: Double, icy: Double, closeY: Double) { self.x0 = x0; self.y0 = y0; self.x1 = x1; self.y1 = y1; self.icx = icx; self.icy = icy; self.closeY = closeY }
    public let x0, y0, x1, y1, icx, icy, closeY: Double
}
public struct RigFaceAxes: Codable, Sendable { public let cos, sin: Double }
public struct RigFeatureLayer: Codable, Sendable {
    public let role: String
    public let fade, side: String?
    public let x, y, w, h: Double
    public var center: SIMD2<Double> { SIMD2(x + w / 2, y + h / 2) }
}

/// layerDeformation.ts: local eye/eyebrow geometry, before shell and body transforms.
public enum RigFeatureDeformation {
    public enum Kind: String, Codable, Sendable { case eyeClose = "eye-close", iris = "eye-open-iris", lid = "eye-open-lid", eyebrow }
    public struct Driver: Codable, Sendable {
        public var brow, browAngL, browAngR, browAngSym, eyeCAng, eyeCY, eyeOpenL, eyeOpenR, eyeScaleL, eyeScaleR, eyeX, eyeY, irisScale: Double
        // Older serialized deformation frames omit these channels; upstream treats missing values as zero.
        public var eyeSmile: Double? = nil, eyeWide: Double? = nil
    }
    public struct Binding: Sendable {
        public let kind: Kind
        public let source: RigFeatureLayer
        public let eye: RigEyeAnchor?
        public init?(source: RigFeatureLayer, eye: RigEyeAnchor?) {
            guard let kind = RigFeatureDeformation.resolve(source, hasEye: eye != nil) else { return nil }
            self.kind = kind; self.source = source; self.eye = eye
        }
    }
    public static func resolve(_ source: RigFeatureLayer, hasEye: Bool) -> Kind? {
        if (source.role == "eye-close" || source.role == "eye-close2"), hasEye { return .eyeClose }
        if source.fade == "eyeOpen", hasEye { return source.role == "irides" ? .iris : .lid }
        return source.role == "eyebrow" ? .eyebrow : nil
    }
    /// `keyedGazeShift`: an iris of a keyed head moves by its keyed gaze this frame, kept inside the white (RigKeyedGaze).
    public static func deform(_ input: SIMD2<Double>, binding b: Binding, faceScale: Double, driver d: Driver, irisRebound: SIMD2<Double>? = nil, keyedGazeShift: SIMD2<Double>? = nil) -> SIMD2<Double> {
        var p = input
        let left = b.source.side == "L", open = left ? d.eyeOpenL : d.eyeOpenR
        switch b.kind {
        case .eyeClose:
            let e = b.eye!, scale = left ? d.eyeScaleL : d.eyeScaleR
            if scale != 1 { let center = SIMD2((e.x0 + e.x1) / 2,(e.y0 + e.y1) / 2); p = center + (p - center) * scale }
            p.y -= open * 3
            let smile = RigDriverMath.unit(d.eyeSmile ?? 0)
            if smile > 0 {
                let half = max(1,(e.x1 - e.x0) / 2), across = (p.x - (e.x0 + e.x1) / 2) / half
                // CLOSED_SMILE_BOW (layerDeformation.ts:183, 8bcdba129): a fully smiling closed lid bows up by this share of
                // the eye's height at its middle.
                p.y -= smile * (e.y1 - e.y0) * 0.22 * (1 - across * across)
            }
            p.y += d.eyeCY * 14 * faceScale
            return rotate(p, center: b.source.center, radians: d.eyeCAng * 0.3 * (left ? 1 : -1))
        case .iris:
            let e = b.eye!, visible = RigShell.smooth((open - 0.4) / 0.6)
            let sx = 1 + ((irisRebound?.x ?? 1) - 1) * visible, sy = 1 + ((irisRebound?.y ?? 1) - 1) * visible
            p.x = e.icx + (p.x - e.icx) * d.irisScale * sx
            p.y = e.icy + (p.y - e.icy) * d.irisScale * sy
            if let keyedGazeShift { p.x += keyedGazeShift.x; p.y += keyedGazeShift.y }
            else { p.x += d.eyeX * RigKeyedGaze.reachX * faceScale; p.y += d.eyeY * RigKeyedGaze.reachY * faceScale }
            p.y = e.closeY + (p.y - e.closeY) * (1 - 0.8 * RigShell.smooth((0.32 - open) / 0.32))
            p.y -= RigDriverMath.unit(d.eyeSmile ?? 0) * (e.y1 - e.y0) * 0.06
            let wide = RigDriverMath.unit(d.eyeWide ?? 0)
            if wide > 0 {
                let tighten = 1 - 0.12 * wide
                p.x = e.icx + (p.x - e.icx) * tighten; p.y = e.icy + (p.y - e.icy) * tighten
            }
            return p
        case .lid:
            let e = b.eye!
            Self.closeLid(&p,e,open: 1 - 0.85 * (1 - open))
            let height = max(1,e.y1 - e.y0), half = max(1,(e.x1 - e.x0) / 2)
            let across = min(1,abs(p.x - (e.x0 + e.x1) / 2) / (half * 1.25))
            let smile = RigDriverMath.unit(d.eyeSmile ?? 0), wide = RigDriverMath.unit(d.eyeWide ?? 0)
            if smile > 0 {
                let middle = e.y0 + height * 0.45, arch = 1 - 0.55 * across * across
                if p.y > middle {
                    let lower = RigShell.smooth((p.y - middle) / (e.y1 + height * 0.2 - middle))
                    p.y -= smile * height * 0.36 * lower * arch
                } else {
                    let upper = RigShell.smooth((middle - p.y) / (middle - e.y0 + height * 0.3))
                    p.y += smile * height * 0.08 * upper * arch
                }
            }
            if wide > 0 {
                let middle = e.y0 + height * 0.5, arch = 1 - 0.5 * across * across
                if p.y < middle {
                    let upper = RigShell.smooth((middle - p.y) / (middle - e.y0 + height * 0.3))
                    p.y -= wide * height * 0.2 * upper * arch
                } else {
                    let lower = RigShell.smooth((p.y - middle) / (e.y1 + height * 0.2 - middle))
                    p.y += wide * height * 0.06 * lower * arch
                }
            }
            return p
        case .eyebrow:
            p.y += (-d.brow * 9 + (1 - open) * 3.5) * faceScale
            return rotate(p, center: b.source.center, radians: (left ? d.browAngL + d.browAngSym : d.browAngR - d.browAngSym) * 0.3)
        }
    }
    /// closeLid (layerDeformation.ts:169, 62be2e9a3): the upper lid comes down hinged at the corners. Below its edge
    /// (an arch over the eye, at the closing line at the corners) the eye is drawn together toward the closing line,
    /// `open` of its height kept; above it the lashes ride down with the edge under them, keeping their thickness.
    static func closeLid(_ p: inout SIMD2<Double>, _ e: RigEyeAnchor, open: Double) {
        let halfWidth = max(1,(e.x1 - e.x0) / 2), across = min(1,abs(p.x - (e.x0 + e.x1) / 2) / halfWidth)
        let edge = e.closeY - (e.closeY - e.y0) * (1 - across * across).squareRoot()
        if p.y >= edge { p.y = e.closeY + (p.y - e.closeY) * open } else { p.y += (e.closeY - edge) * (1 - open) }
    }
    public static func rotate(_ p: SIMD2<Double>, center: SIMD2<Double>, radians: Double) -> SIMD2<Double> {
        guard radians != 0 else { return p }
        let c = cos(radians), s = sin(radians), r = p - center
        return SIMD2(center.x + r.x * c - r.y * s, center.y + r.x * s + r.y * c)
    }
}
