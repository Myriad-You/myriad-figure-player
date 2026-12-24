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
    /// Its name as the package has it: an iris's highlight in a layer of its own is told by it (`irides-highlight`).
    public var name: String? = nil
    public var center: SIMD2<Double> { SIMD2(x + w / 2, y + h / 2) }
}

/// How the iris wobbles this frame (irisRebound.ts, layerDeformation.ts `Anime25DIrisReboundFrame`): its scale each
/// way, how much more its middle swells, and its highlight's own move (in half the eye's width) and scale.
public struct RigIrisReboundFrame: Codable, Sendable, Equatable {
    public var x = 1.0, y = 1.0, swell = 0.0, highlightX = 0.0, highlightY = 0.0, highlightScale = 1.0
    public init(x: Double = 1, y: Double = 1, swell: Double = 0, highlightX: Double = 0, highlightY: Double = 0, highlightScale: Double = 1) {
        self.x = x; self.y = y; self.swell = swell; self.highlightX = highlightX; self.highlightY = highlightY; self.highlightScale = highlightScale
    }
}

/// eyeTakeover.ts: drawn eyes that take the place of her own (squeezed shut, crying, dizzy, silly) are swapped in while
/// her eye is shut, never faded over it. By `shutBy` of the change her own eye is shut; the drawn one comes in over the
/// `revealOver` after.
public enum RigEyeTakeover {
    static let shutBy = 0.4, revealOver = 0.12
    /// How far a drawn eye has taken hers: the largest of them, the silly eyes only as far as a maniac face lets them.
    public static func amount(eyeDizzy: Double, eyeCry: Double, eyeSqueeze: Double, silly: Double, maniac: Double) -> Double {
        max(share(eyeDizzy), share(eyeCry), share(eyeSqueeze), share(silly) * (1 - smooth(share(maniac))))
    }
    /// How open her own eye may be at `takeover`: shut before anything else is shown.
    public static func openLimit(_ takeover: Double) -> Double { 1 - smooth(takeover / shutBy) }
    /// How much of a drawn eye at `amount` is shown: only once her own is shut.
    public static func shown(_ amount: Double) -> Double { smooth((amount - shutBy) / revealOver) }
    static func share(_ value: Double) -> Double { value.isFinite ? max(0, min(1, value)) : 0 }
    static func smooth(_ value: Double) -> Double { let b = max(0, min(1, value)); return b * b * (3 - 2 * b) }
}

/// layerDeformation.ts: local eye/eyebrow geometry, before shell and body transforms.
public enum RigFeatureDeformation {
    public enum Kind: String, Codable, Sendable { case eyeClose = "eye-close", iris = "eye-open-iris", highlight = "eye-open-highlight", lid = "eye-open-lid", eyebrow }
    public struct Driver: Codable, Sendable {
        public var brow, browAngL, browAngR, browAngSym, eyeCAng, eyeCY, eyeOpenL, eyeOpenR, eyeScaleL, eyeScaleR, eyeX, eyeY, irisScale: Double
        // Older serialized deformation frames omit these channels; upstream treats missing values as zero.
        public var eyeSmile: Double? = nil, eyeWide: Double? = nil
        /// The drawn eyes that take hers (eyeTakeover), which shut her own first.
        public var eyeDizzy: Double? = nil, eyeCry: Double? = nil, eyeSqueeze: Double? = nil, silly: Double? = nil, maniac: Double? = nil
        var takeoverOpenLimit: Double {
            RigEyeTakeover.openLimit(RigEyeTakeover.amount(eyeDizzy: eyeDizzy ?? 0, eyeCry: eyeCry ?? 0, eyeSqueeze: eyeSqueeze ?? 0, silly: silly ?? 0, maniac: maniac ?? 0))
        }
    }
    /// A swell is held within these, so the pupil neither turns inside out nor fills the iris.
    static let swellRange = -0.3...0.4
    /// At a full smile the lower lid's middle sits `smileLidMiddle` of the eye's height below its middle line, bowing down
    /// by `smileLidBow` toward the corners until it meets the lid as drawn; the upper lid comes down `smileUpperDrop`.
    static let smileLidMiddle = 0.19, smileLidBow = 0.18, smileUpperDrop = 0.08
    /// isAnime25DIrisHighlight: an iris's main highlight lifted into a layer of its own (format.md §5.3.1).
    public static func isIrisHighlight(_ source: RigFeatureLayer) -> Bool {
        guard source.role == "irides", let name = source.name else { return false }
        return RigLayerSemantics.parts(RigLayerSemantics.canonicalName(name)).base == "irides-highlight"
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
        if source.fade == "eyeOpen", hasEye { return source.role != "irides" ? .lid : isIrisHighlight(source) ? .highlight : .iris }
        return source.role == "eyebrow" ? .eyebrow : nil
    }
    /// `keyedGazeShift`: an iris of a keyed head moves by its keyed gaze this frame, kept inside the white (RigKeyedGaze).
    /// `ownLids`: what closes the eye is its own lids (RigOwnEye), not a squash toward the line they meet on.
    public static func deform(_ input: SIMD2<Double>, binding b: Binding, faceScale: Double, driver d: Driver, irisRebound: RigIrisReboundFrame? = nil, keyedGazeShift: SIMD2<Double>? = nil, ownLids: Bool = false) -> SIMD2<Double> {
        var p = input
        // A drawn eye taking hers shuts her own first (eyeTakeover).
        let left = b.source.side == "L", open = min(left ? d.eyeOpenL : d.eyeOpenR, d.takeoverOpenLimit)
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
        case .iris, .highlight:
            let e = b.eye!, visible = RigShell.smooth((open - 0.4) / 0.6)
            let sx = 1 + ((irisRebound?.x ?? 1) - 1) * visible, sy = 1 + ((irisRebound?.y ?? 1) - 1) * visible
            // The highlight moves on its own, then with the iris's outline, unstretched by its middle.
            if b.kind == .highlight { glintHighlight(&p, e, b.source, irisRebound, visible: visible) }
            else { swellIris(&p, e, b.source, (irisRebound?.swell ?? 0) * visible) }
            p.x = e.icx + (p.x - e.icx) * d.irisScale * sx
            p.y = e.icy + (p.y - e.icy) * d.irisScale * sy
            if let keyedGazeShift { p.x += keyedGazeShift.x; p.y += keyedGazeShift.y }
            else { p.x += d.eyeX * RigKeyedGaze.reachX * faceScale; p.y += d.eyeY * RigKeyedGaze.reachY * faceScale }
            if !ownLids { p.y = e.closeY + (p.y - e.closeY) * (1 - 0.8 * RigShell.smooth((0.32 - open) / 0.32)) }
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
                    // The lower lid rises into an upward bow, so the open eye reads as a crescent: highest in the middle,
                    // easing back to the lid as drawn at the corners. Between the middle line and the lid the column is
                    // drawn together; the lower lashes beyond the lid ride along whole.
                    let side = min(1,abs(p.x - (e.x0 + e.x1) / 2) / half)
                    let drawn = (e.y1 - middle) * (1 - side * side).squareRoot()
                    if drawn > 0 {
                        let bowed = min(drawn,height * (Self.smileLidMiddle + Self.smileLidBow * side * side))
                        let toCorner = pow(1 - side * side,1.5)
                        p.y -= smile * (drawn - bowed) * toCorner * min(1,(p.y - middle) / drawn)
                    }
                } else {
                    let upper = RigShell.smooth((middle - p.y) / (middle - e.y0 + height * 0.3))
                    p.y += smile * height * Self.smileUpperDrop * upper * arch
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
    /// The highlight scaled about its own centre and moved, as much as the eye is open to show it (`glintHighlight`).
    static func glintHighlight(_ p: inout SIMD2<Double>, _ e: RigEyeAnchor, _ source: RigFeatureLayer, _ rebound: RigIrisReboundFrame?, visible: Double) {
        let scale = 1 + ((rebound?.highlightScale ?? 1) - 1) * visible
        let reach = max(1,(e.x1 - e.x0) / 2) * visible
        let moveX = rebound?.highlightX ?? 0, moveY = rebound?.highlightY ?? 0
        if scale == 1 && moveX == 0 && moveY == 0 { return }
        guard scale.isFinite, moveX.isFinite, moveY.isFinite else { return }
        let c = source.center
        p.x = c.x + (p.x - c.x) * scale + moveX * reach
        p.y = c.y + (p.y - c.y) * scale + moveY * reach
    }
    /// The middle of the iris (its pupil) swells more than its rim (`swellIris`): a point is pushed out from the iris's
    /// centre by `swell` of its distance there, less the further out it lies, and the rim not at all.
    static func swellIris(_ p: inout SIMD2<Double>, _ e: RigEyeAnchor, _ source: RigFeatureLayer, _ swell: Double) {
        let radiusX = source.w / 2, radiusY = source.h / 2
        guard swell != 0, swell.isFinite, radiusX > 0, radiusY > 0 else { return }
        let dx = p.x - e.icx, dy = p.y - e.icy
        let r2 = (dx / radiusX) * (dx / radiusX) + (dy / radiusY) * (dy / radiusY)
        guard r2 < 1 else { return }
        let amount = max(swellRange.lowerBound, min(swellRange.upperBound, swell)) * (1 - r2) * (1 - r2)
        p.x = e.icx + dx * (1 + amount); p.y = e.icy + dy * (1 + amount)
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
