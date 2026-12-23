import Metal

/// The masks that cut layers to others (clipMasks.ts, docs/format.md §5.15.2; rust/src/render/clip_masks.rs): for each clip
/// with something of it showing, how much of each pixel its layers may be drawn on, a texel a pixel of the target, the right
/// way up as the eye mask is. Two clips go into one texture, in the channels an iris reads of the eye mask, and a clipped
/// layer is drawn with that texture in the eye mask's place: nothing else of drawing it differs. Made only for a package
/// with clips, its textures when first needed.
@MainActor final class RigClipMasks {
    /// What the layers a clip lies inside of are painted with, and those it lies outside of, by channel (0 red, 1 green).
    let inside, outside: [MTLRenderPipelineState]
    private let device: MTLDevice, drawing: RigDrawing.Bound
    private var textures: [MTLTexture] = []
    /// The clips showing this frame, in the order they lie in the textures.
    private var shown: [Int] = []
    /// Where a clipped layer reads its mask: the texture, and the channel as an iris's side is numbered (1 red, 2 green).
    struct Mask { let texture: MTLTexture, side: Float }

    /// `pipeline`: one that paints a layer's coverage into `format` as `blend` (the source's and destination's factor) has it.
    init(_ drawing: RigDrawing.Bound, device: MTLDevice, pipeline: (_ channel: MTLColorWriteMask, _ source: MTLBlendFactor, _ format: MTLPixelFormat) throws -> MTLRenderPipelineState) rethrows {
        self.device = device; self.drawing = drawing
        inside = try [.red, .green].map { try pipeline($0, .one, .rg8Unorm) }
        outside = try [.red, .green].map { try pipeline($0, .zero, .rg8Unorm) }
    }

    /// Finds which clips have a layer `showing`, and makes what textures they need; false if there is no room for one.
    func show(width: Int, height: Int, _ showing: (Int) -> Bool) -> Bool {
        shown = drawing.clips.indices.filter { drawing.clips[$0].layers.contains(where: showing) }
        if let texture = textures.first, texture.width != width || texture.height != height { textures = [] }
        while textures.count * 2 < shown.count {
            let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rg8Unorm, width: width, height: height, mipmapped: false)
            d.storageMode = .private; d.usage = [.shaderRead, .renderTarget]
            guard let texture = device.makeTexture(descriptor: d) else { return false }
            texture.label = "clip masks"
            textures.append(texture)
        }
        return true
    }

    /// This frame's textures, each with its clips by channel.
    var painted: [(texture: MTLTexture, clips: [RigDrawing.Bound.Clip])] {
        stride(from: 0, to: shown.count, by: 2).map { at in (textures[at / 2], shown[at..<min(at + 2, shown.count)].map { drawing.clips[$0] }) }
    }

    /// What `layer` is cut to; nil for one drawn whole.
    func of(_ layer: Int) -> Mask? {
        guard let clip = drawing.clipOf[layer], let at = shown.firstIndex(of: clip) else { return nil }
        return Mask(texture: textures[at / 2], side: at % 2 == 0 ? 1 : 2)
    }
}
