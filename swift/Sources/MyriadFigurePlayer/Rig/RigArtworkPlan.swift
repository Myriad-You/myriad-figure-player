import Foundation

/// Accessory and hidden-material preparation in layerGpuBinding.ts, before meshes and attachment footprints are built.
public struct RigArtworkPlan: Sendable {
    public struct Entry: Sendable {
        public let id, originalID: Int; public let source: RigPlaybackDocument.Layer
        public init(id: Int, originalID: Int, source: RigPlaybackDocument.Layer) { self.id = id; self.originalID = originalID; self.source = source }
        /// A hanging piece cut out of the layer `originalID` (partSplit, 340aaf38e): it draws its own pixels and is no
        /// part of that layer's turn.
        public var cut: Bool { source.cutFrom != nil }
    }
    public struct Patch: Sendable { public let sourceID: Int; public let atlas: RigCollarMotion.AtlasRect; public let image: RigContactRaster }
    public let renderSources: [Entry], suppressedIDs: Set<Int>, patches: [Patch]
    /// Each cut piece's own pixels (createCutTexture): its layer draws them whole, not the atlas.
    public let cutPixels: [Int:RigContactRaster]
    /// Every piece cut out, by its layer's name, in her inventory's order (`RigPartSplit.split`), those of a layer
    /// suppressed as a duplicate too: as the Rust port's split lays them below her atlas before it drops those
    /// (`Arm3D.Arms.laidBelow`).
    public let laidCuts: [(name: String, pixels: RigContactRaster)]
    /// Cleaned original crops. Split entries must be cropped from their adjusted atlas rects.
    public let bindingImages: [Int:RigContactRaster]
    /// `turnKeyforms`: a keyed head carries the hair its turn uncovers, and a keyed neck what its turns
    /// uncover, drawn from the turned pictures; the generic fills stand in only without them. `eyes`: her eyes, by
    /// which her temples are cleared of the skin drawn under her side locks.
    public init(layers: [RigAccessoryArtwork.Layer], images: [Int:RigContactRaster], neckTop: Double, faceCenterX: Double, turnKeyforms: RigTurnKeyforms.Keyforms? = nil, parts: RigPlaybackDocument.PartProfile? = nil, canvas: RigPlaybackDocument.Size? = nil, eyes: (left: RigEyeAnchor, right: RigEyeAnchor)? = nil) throws {
        guard layers.count <= 512, Set(layers.map(\.id)).count == layers.count, neckTop.isFinite, faceCenterX.isFinite,
              images.values.allSatisfy(\.valid) else { throw FigureError.invalid(String(localized: "rigAsset.error.accessoryLayers", defaultValue: "饰品图层身份、锚点或像素无效")) }
        var bindingImages = images, patches = [Patch]()
        // A piece that follows what it is worn on (RigLayerMount) is one piece, as the editor that added it drew it: none
        // is taken out of it, nor is it taken out of another.
        let ornaments = layers.filter { $0.source.role == "neckwear" && $0.source.layerMount == nil }
        if !ornaments.isEmpty {
            for layer in layers where layer.source.role == "headwear" && layer.source.layerMount == nil {
                guard ornaments.contains(where: { RigAccessoryArtwork.overlaps(layer.source,$0.source) }), let art = bindingImages[layer.id] else { continue }
                let targets = ornaments.compactMap { target -> RigAccessoryArtwork.Target? in bindingImages[target.id].map { .init(layer: target.source,image: $0) } }
                if let patch = RigAccessoryArtwork.removeNeckComponents(layer.source,image: art,targets: targets,neckTop: neckTop) {
                    bindingImages[layer.id] = patch; patches.append(.init(sourceID: layer.id,atlas: layer.source.atlas,image: patch))
                }
            }
        }
        // What a turning head uncovers: the neck behind the face, the back hair behind the head, the face under the fringe.
        func bounds(_ l: RigAccessoryArtwork.Layer) -> RigLayerBounds { .init(x: l.source.x,y: l.source.y,w: l.source.w,h: l.source.h,side: l.source.side) }
        func covers(_ match: (RigPlaybackDocument.Layer) -> Bool) -> [RigHiddenMaterial.Cover] { layers.filter { match($0.source) }.compactMap { l in bindingImages[l.id].map { (bounds(l),$0) } } }
        let face = layers.first { $0.source.role == "face" }, faceImage = face.flatMap { bindingImages[$0.id] }
        if turnKeyforms?["neck"] == nil, let neck = layers.first(where: { $0.source.role == "neck" }), let image = bindingImages[neck.id], let face, let faceImage,
           let trimmed = RigHiddenMaterial.trimNeck(neck: bounds(neck),image: image,face: bounds(face),faceImage: faceImage) {
            bindingImages[neck.id] = trimmed; patches.append(.init(sourceID: neck.id,atlas: neck.source.atlas,image: trimmed))
        }
        let hairCovers = covers { $0.group == "head" && ($0.role == "front-hair" || $0.role == "headwear") }
        if turnKeyforms == nil, let back = layers.first(where: { $0.source.group == "head" && $0.source.role == "back-hair" }), let image = bindingImages[back.id],
           let shaded = RigHiddenMaterial.shadeBackHair(hair: bounds(back),image: image,head: covers { ["face","ears","neck"].contains($0.role) }) {
            bindingImages[back.id] = shaded; patches.append(.init(sourceID: back.id,atlas: back.source.atlas,image: shaded))
        }
        // The face under the hair is plain skin either way, as a rigger paints it.
        // Above the eyes beside them it is hair: what the side locks cover there goes, and the back hair shows.
        if let face, let faceImage {
            let filled = RigHiddenMaterial.fillSkin(face: bounds(face),image: faceImage,covers: hairCovers)
            if let plain = eyes.flatMap({ RigHiddenMaterial.clearTemples(face: bounds(face),image: filled ?? faceImage,covers: hairCovers,eyeL: $0.left,eyeR: $0.right) }) ?? filled {
                bindingImages[face.id] = plain; patches.append(.init(sourceID: face.id,atlas: face.source.atlas,image: plain))
            }
        }
        // Hanging pieces drawn into a layer they share swing on layers of their own (layerGpuBinding.ts:203, 340aaf38e).
        let cuts = canvas.map { canvas in RigPartSplit.split(layers: layers.map { ($0.id,$0.source) },profile: parts,canvas: canvas,read: { bindingImages[$0] }) } ?? []
        for cut in cuts {
            bindingImages[cut.hostID] = cut.hostPixels
            if let host = layers.first(where: { $0.id == cut.hostID }) { patches.append(.init(sourceID: cut.hostID,atlas: host.source.atlas,image: cut.hostPixels)) }
        }
        let duplicates = RigAccessoryArtwork.duplicates(layers,read: { bindingImages[$0.id] })
        var render = [Entry](), nextID = layers.map(\.id).max() ?? -1, cutPixels = [Int:RigContactRaster]()
        func nextEntryID() throws -> Int {
            let (id,overflow) = nextID.addingReportingOverflow(1); guard !overflow else { throw FigureError.invalid(String(localized: "rigAsset.error.accessorySublayerID", defaultValue: "饰品子层身份超出范围")) }; nextID = id; return id
        }
        for (index,layer) in layers.enumerated() where !duplicates.contains(layer.id) {
            let parts = RigAccessoryArtwork.splitPairedHeadAccessory(layer.source,image: bindingImages[layer.id],faceCenterX: faceCenterX,fallbackZ: Double(index))
            if let parts {
                for part in parts { render.append(.init(id: try nextEntryID(),originalID: layer.id,source: part)) }
            } else { render.append(.init(id: layer.id,originalID: layer.id,source: layer.source)) }
            for cut in cuts where cut.hostID == layer.id {
                let id = try nextEntryID()
                var piece = cut.source
                // A piece cut from a pair hangs from the one of the two it lies on (layerGpuBinding.ts:218, partSplit.ts:68 hangCutFrom, ccad8ac89).
                if let parts {
                    let middle = piece.x + piece.w / 2
                    piece.cutFrom = (parts.first { middle >= $0.x && middle < $0.x + $0.w } ?? parts[0]).name
                }
                render.append(.init(id: id,originalID: layer.id,source: piece)); bindingImages[id] = cut.pixels; cutPixels[id] = cut.pixels
            }
        }
        renderSources = render; suppressedIDs = duplicates; self.patches = patches; self.bindingImages = bindingImages; self.cutPixels = cutPixels
        laidCuts = cuts.map { (name: $0.source.name, pixels: $0.pixels) }
    }
}
