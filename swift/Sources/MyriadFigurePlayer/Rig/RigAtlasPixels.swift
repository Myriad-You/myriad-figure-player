import Foundation

/// CPU view of a decoded atlas. Straight RGBA is used for evidence; GPU bytes stay premultiplied.
public struct RigAtlasPixels: Sendable {
    public struct Patch: Sendable {
        public let x, y: Int, image: RigContactRaster
        public init(x: Int, y: Int, image: RigContactRaster) { self.x = x; self.y = y; self.image = image }
    }
    public let straight: RigContactRaster, premultiplied: Data
    public init(straight: RigContactRaster) throws {
        guard straight.valid else { throw FigureError.invalid(String(localized: "rigAsset.error.atlasStraightPixels", defaultValue: "图集直通色像素无效")) }
        self.straight = straight; premultiplied = Self.premultiply(straight.pixels)
    }
    public init(asset: RigPreviewAsset) {
        let source = [UInt8](asset.pixels); var pixels = source
        for i in stride(from: 0,to: source.count,by: 4) {
            let alpha = Int(source[i + 3])
            for c in 0..<3 { pixels[i + c] = alpha == 0 ? 0 : UInt8(min(255,(Int(source[i + c]) * 255 + alpha / 2) / alpha)) }
        }
        straight = .init(width: asset.width,height: asset.height,pixels: pixels); premultiplied = asset.pixels
    }
    /// Same integer crop coordinates and minimum dimensions as webglRuntime.ts readLayerPixels.
    public func crop(_ rect: RigCollarMotion.AtlasRect) throws -> RigContactRaster {
        guard [rect.x,rect.y,rect.w,rect.h].allSatisfy(\.isFinite) else { throw FigureError.invalid(String(localized: "rigAsset.error.atlasCropCoordinates", defaultValue: "图集裁片坐标无效")) }
        let sw = max(1,floor(rect.w * Double(straight.width) + 0.5)), sh = max(1,floor(rect.h * Double(straight.height) + 0.5))
        guard sw <= 8192, sh <= 8192 else { throw FigureError.invalid(String(localized: "rigAsset.error.atlasCropTooLarge", defaultValue: "图集裁片超过尺寸限制")) }
        let w = Int(sw), h = Int(sh), sx = max(0,floor(rect.x * Double(straight.width) + 0.5)), sy = max(0,floor(rect.y * Double(straight.height) + 0.5))
        var output = [UInt8](repeating: 0,count: w * h * 4)
        if sx < Double(straight.width), sy < Double(straight.height) {
            let left = Int(sx), top = Int(sy), columns = min(w,straight.width - left), rows = min(h,straight.height - top)
            for y in 0..<rows {
                let from = ((top + y) * straight.width + left) * 4, to = y * w * 4
                output.replaceSubrange(to..<(to + columns * 4),with: straight.pixels[from..<(from + columns * 4)])
            }
        }
        return .init(width: w,height: h,pixels: output)
    }
    public func patch(rect: RigCollarMotion.AtlasRect, image: RigContactRaster) throws -> Patch {
        guard let x = Int(exactly: floor(rect.x * Double(straight.width) + 0.5)), let y = Int(exactly: floor(rect.y * Double(straight.height) + 0.5)) else { throw FigureError.invalid(String(localized: "rigAsset.error.texturePatchCoordinates", defaultValue: "纹理补丁坐标无效")) }
        return .init(x: x,y: y,image: image)
    }
    /// Ordered subimage replacement, using the source's explicit typed-array premultiplication.
    public func textureData(patches: [Patch]) throws -> Data {
        for patch in patches {
            guard patch.image.valid, patch.x >= 0, patch.y >= 0, patch.image.width <= straight.width, patch.image.height <= straight.height,
                  patch.x <= straight.width - patch.image.width, patch.y <= straight.height - patch.image.height else { throw FigureError.invalid(String(localized: "rigAsset.error.texturePatchOutside", defaultValue: "纹理补丁超出图集或像素无效")) }
        }
        var result = premultiplied
        for patch in patches {
            let bytes = Self.premultiply(patch.image.pixels), count = patch.image.width * 4
            for y in 0..<patch.image.height {
                let from = y * count, to = ((patch.y + y) * straight.width + patch.x) * 4
                result.replaceSubrange(to..<(to + count),with: bytes[from..<(from + count)])
            }
        }
        return result
    }
    public static func maxMipLevel(gutter: Double) -> Int { gutter.isFinite && gutter >= 2 ? max(0,Int(floor(log2(gutter))) - 1) : 0 }
    public static func maxLod(gutter: Double) -> Double { let level = maxMipLevel(gutter: gutter); return level > 0 ? Double(level) - 0.5 : 0 }
    static func premultiply(_ rgba: [UInt8]) -> Data {
        var result = rgba
        for i in stride(from: 0,to: rgba.count,by: 4) { for c in 0..<3 { result[i + c] = UInt8((Int(rgba[i + c]) * Int(rgba[i + 3]) + 127) / 255) } }
        return Data(result)
    }
}

/// Actual imported artwork feeds cleanup, split crops and texture patches without preview defaults.
public struct RigPreparedArtwork: Sendable {
    public let document: RigPlaybackDocument, atlas: RigAtlasPixels, plan: RigArtworkPlan, images: [Int:RigContactRaster]
    public let neckLayout: RigNeckSurfaceLayout
    /// The garments behind the neck with the inside of their collar plained (hiddenCollar.ts), patched after the plan's.
    public let collarPatches: [RigArtworkPlan.Patch]
    /// The garments' pixels from before that: the top's shoulder seam, contacts and crops read them, as upstream reads
    /// `torsoPixels` before the collar is plained (layerGpuBinding.ts, b698ab4be).
    public let unplained: [Int:RigContactRaster]
    /// What shoulder seams, contacts and crops read for the top.
    public func torsoImage(_ id: Int) -> RigContactRaster? { unplained[id] ?? images[id] }
    /// The top as one worn surface (RigPieces.wornSurface, docs/format.md §5.14.5): the one top layer, or a split figure's
    /// top pieces, the first standing for them; nil for none and for several tops of a figure not split.
    public var wornTop: [Int]? { RigPieces.wornSurface(document.layers) }
    /// The top as shoulder seams, contacts and crops read it (`torsoImage`): a split figure's pieces drawn together.
    public func wornTopImage() -> RigContactRaster? { wornTop.flatMap { RigPieces.surfacePixels($0,read: torsoImage) } }
    public init(document: RigPlaybackDocument, atlas: RigAtlasPixels) throws {
        let layers = document.layers.enumerated().map { RigAccessoryArtwork.Layer(id: $0.offset,source: $0.element) }
        var images = [Int:RigContactRaster]()
        for layer in layers { images[layer.id] = try atlas.crop(layer.source.atlas) }
        plan = try .init(layers: layers,images: images,neckTop: document.anchors.neckTop,faceCenterX: document.anchors.face.cx,turnKeyforms: document.turnKeyforms,parts: document.partProfile,canvas: document.pixelCanvas,
                         eyes: document.anchors.eyeL.flatMap { l in document.anchors.eyeR.map { (l,$0) } })
        images = plan.bindingImages
        // A cut piece reads its own pixels, not the atlas under it.
        for entry in plan.renderSources where entry.id != entry.originalID && !entry.cut { images[entry.id] = try atlas.crop(entry.source.atlas) }
        // What the garments have behind the neck is the inside of their collar: plain cloth, read around the neck from
        // them and from the front collar. Through a collar the neck shows only within the clip (279900044).
        var collarPatches = [RigArtworkPlan.Patch](), unplained = [Int:RigContactRaster]()
        let sources = document.layers
        if let neckID = sources.firstIndex(where: { $0.role == "neck" }), let neckImage = images[neckID] {
            func bounds(_ l: RigPlaybackDocument.Layer) -> RigLayerBounds { .init(x: l.x,y: l.y,w: l.w,h: l.h,side: l.side) }
            var clip: [SIMD2<Float>]?
            for (id,source) in sources.enumerated() where source.role == "collar-front" {
                guard let contact = RigCollarContact.build(image: try atlas.crop(source.atlas),layer: bounds(source),neckCenterX: document.anchors.neckPivot.x) else { continue }
                clip = try RigCollarMotion.Clip(model: contact,neck: bounds(sources[neckID]),collar: bounds(source),atlas: sources[neckID].atlas).rest; _ = id; break
            }
            let collarIDs = sources.indices.filter { sources[$0].role == "collar-front" || ((sources[$0].role == "topwear" || sources[$0].role == "collar-back") && $0 < neckID) }
            let garments = collarIDs.compactMap { id -> (Int, RigHiddenMaterial.CollarGarment)? in
                images[id].map { (id,.init(layer: bounds(sources[id]),image: $0,inFront: sources[id].role == "collar-front",backing: sources[id].role == "collar-back")) }
            }
            for (index,plain) in RigHiddenMaterial.plainCollars(garments.map(\.1),neck: bounds(sources[neckID]),neckImage: neckImage,clip: clip) {
                let id = garments[index].0
                unplained[id] = images[id]; images[id] = plain
                collarPatches.append(.init(sourceID: id,atlas: sources[id].atlas,image: plain))
            }
        }
        self.collarPatches = collarPatches; self.unplained = unplained
        neckLayout = try .init(original: layers,render: plan.renderSources.map { .init(id: $0.id,source: $0.source) },images: images,faceBottom: document.anchors.face.y1,neckBottom: document.anchors.neckBottom)
        self.document = document; self.atlas = atlas; self.images = images
    }
    /// Only arms with a bound shoulder contact can contribute a skin donor, as in layerGpuBinding.ts.
    public func texturePatches(shoulderContactIDs: Set<Int>) throws -> [RigAtlasPixels.Patch] {
        var patches = try (plan.patches + collarPatches).map { try atlas.patch(rect: $0.atlas,image: $0.image) }
        // A split figure's top is repainted as one surface, each pixel written to the piece drawn on top there
        // (shareSurfacePatch, docs/format.md §5.14.5).
        if let surface = wornTop, let body = RigPieces.surfacePixels(surface,read: torsoImage) {
            let torso = document.layers[surface[0]]
            let arms = plan.renderSources.filter { $0.source.role == "handwear" && shoulderContactIDs.contains($0.id) }.compactMap { entry -> RigAccessoryArtwork.Target? in images[entry.id].map { .init(layer: entry.source,image: $0) } }
            if let fused = RigShoulderSurface.fuse(torso: torso,body: body,arms: arms) {
                // Each piece's share on its drawing as it is drawn now, its collar's inside plained (shareSurfacePatch reads
                // the binding's pixels after hiddenCollar.ts has plained them).
                let shares = surface.count == 1 ? [(id: surface[0],image: fused)] : RigPieces.sharePatch(surface,before: body,after: fused,read: { images[$0] })
                for share in shares { patches.append(try atlas.patch(rect: document.layers[share.id].atlas,image: share.image)) }
            }
        }
        return patches
    }
}
extension RigPreviewAsset {
    public func prepareArtwork() throws -> RigPreparedArtwork { try .init(document: runtimeDocument(),atlas: .init(asset: self)) }
}
