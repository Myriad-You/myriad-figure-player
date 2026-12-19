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

    /// Atlas pixels per canvas unit, from the widest drawing (the least rounded by packing); 1 for none
    /// (atlasTexelsPerUnit).
    public static func texelsPerUnit(layers: [(w: Double, atlasW: Double)], atlasWidth: Double) -> Double {
        var widest: (w: Double, atlasW: Double)?
        for layer in layers where layer.w > 0 && layer.atlasW > 0 && (widest.map { layer.w > $0.w } ?? true) { widest = layer }
        let texels = widest.flatMap { atlasWidth > 0 ? atlasWidth * $0.atlasW / $0.w : nil } ?? 1
        return texels.isFinite && texels > 0 ? texels : 1
    }
}
