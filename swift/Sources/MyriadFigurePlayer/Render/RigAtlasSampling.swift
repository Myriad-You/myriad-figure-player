import Foundation

/// How the layers read the atlas (atlasSampling.ts), by how large an atlas pixel is drawn: drawn larger, through a
/// Catmull-Rom filter of level 0; drawn smaller than 2^−0.4, leaning toward the finer level by a LOD bias; in between,
/// as it always was. Chosen per frame on the CPU, sent with each draw.
public enum RigAtlasSampling {
    /// Above this an atlas pixel is drawn larger than it is (a little over 1, so a canvas drawn 1:1 keeps bilinear).
    public static let magnifyThreshold = 1.05
    /// Anisotropic filtering asked of the atlas.
    public static let maxAnisotropy = 4

    /// What the shader is told: 0 as always, 1 Catmull-Rom, 2 a LOD bias; and the bias (below 0, or 0).
    public static func plan(magnification m: Double) -> (variant: Float, bias: Float) {
        if m > magnifyThreshold { return (1, 0) }
        guard m > 0, m.isFinite else { return (0, 0) }
        // −clamp(log2(1/m) − 0.4, 0, 0.5): none until drawn smaller than 2^−0.4, at most half a level.
        let lean = min(max(log2(1 / m) - 0.4, 0), 0.5)
        return lean > 1e-9 ? (2, Float(-lean)) : (0, 0)
    }

    /// From how many times as fine as the rest a layer counts as finer (FINER_FROM).
    static let finerFrom = 1.9
    /// Drawn up to this many buffer pixels per atlas pixel of the layers at the atlas's own density, a finer layer is read
    /// a level down (FINER_MIX_FROM).
    public static let finerMixFrom = 1.4
    /// From this many it is read at its full size alone; between the two, a mix of both (FINER_FULL_FROM).
    public static let finerFullFrom = 1.95

    /// Whether a layer is packed at about twice the atlas's own density or more, both ways (atlasLayerFiner).
    public static func isFiner(width: Double, height: Double, atlasW: Double, atlasH: Double, atlas: (width: Double, height: Double), texelsPerUnit: Double) -> Bool {
        isFiner(width: width,height: height,texels: (atlas.width * atlasW,atlas.height * atlasH),texelsPerUnit: texelsPerUnit)
    }

    /// The same of a layer whose drawing is so many texels across and down, wherever they are kept (texelsFiner).
    static func isFiner(width: Double, height: Double, texels: (across: Double, down: Double), texelsPerUnit: Double) -> Bool {
        let from = finerFrom * texelsPerUnit
        return width > 0 && height > 0 && texels.across >= from * width && texels.down >= from * height
    }

    /// The level a finer layer is read at, or a mix of the two between 0 and 1; never past 1, whose reads the gutter still
    /// covers (atlasFinerLevel).
    public static func finerLevel(magnification m: Double) -> Float {
        guard m > finerMixFrom else { return 1 }
        return Float(max(log2(finerFullFrom / m) / log2(finerFullFrom / finerMixFrom), 0))
    }

    /// Atlas pixels per canvas unit, from the widest drawing (the least rounded by packing); 1 for none
    /// (atlasTexelsPerUnit).
    public static func texelsPerUnit(layers: [(w: Double, atlasW: Double)], atlasWidth: Double) -> Double {
        var widest: (w: Double, atlasW: Double)?
        for layer in layers where layer.w > 0 && layer.atlasW > 0 && (widest.map { layer.w > $0.w } ?? true) { widest = layer }
        let texels = widest.flatMap { atlasWidth > 0 ? atlasWidth * $0.atlasW / $0.w : nil } ?? 1
        return texels.isFinite && texels > 0 ? texels : 1
    }
}
