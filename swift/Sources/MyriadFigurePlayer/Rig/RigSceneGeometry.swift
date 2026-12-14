import Foundation

/// Geometry compilation from imported playback/artwork. GPU allocation and live bindings follow this stage.
public struct RigSceneGeometry: Sendable {
    public struct Layer: Sendable {
        public let entry: RigArtworkPlan.Entry, grid: RigLayerMesh
        public let rest, atlasUvs: [SIMD2<Float>], indices: [UInt16]
        public let collarContact: RigCollarContact?, conformedToTorso: Bool
        public let arm: RigArm?, armMesh: RigArm.Mesh?
        public var id: Int { entry.id }
    }
    public struct Collar: Sendable { public let neckID, collarID: Int, mesh: RigCollarMotion.Clip }
    public struct Crown: Sendable { public let hostID: Int, band: RigCrownOcclusion.Band }
    public let artwork: RigPreparedArtwork, layers: [Layer], collar: Collar?, crowns: [Int:Crown]
    public let armsLinked, handTouchesHead: Bool, linkedArmAnchorX: Double?
    public let headSilhouette: RigHeadTurn.Silhouette?, turnFeatures: [Int:RigHeadTurn.Feature]
    public init(artwork: RigPreparedArtwork) throws {
        let document = artwork.document, sources = document.layers, entries = artwork.plan.renderSources, images = artwork.images, anchors = document.anchors
        func bounds(_ l: RigPlaybackDocument.Layer) -> RigLayerBounds { .init(x: l.x,y: l.y,w: l.w,h: l.h,side: l.side) }
        let faceID = sources.firstIndex { $0.role == "face" }
        // The face's outline as drawn: layerGpuBinding.ts measures it (:186) before it plains the skin under the hair and
        // clears the temples the side locks cover, outline and all (:249).
        headSilhouette = try faceID.flatMap { RigHeadTurn.Silhouette(layer: bounds(sources[$0]),image: try artwork.atlas.crop(sources[$0].atlas)) }
        turnFeatures = RigHeadTurn.features(layers: sources)
        // Whether her hands hold each other and whether one is at her face, from her sleeves as drawn: layerGpuBinding.ts
        // reads them (:176, :179) before it cuts out what hangs from them to a layer of its own. (Each read once.)
        var sleeves = [Int:RigContactRaster]()
        for id in sources.indices where sources[id].role == "handwear" { sleeves[id] = try artwork.atlas.crop(sources[id].atlas) }
        let left = sources.firstIndex { $0.role == "handwear" && $0.side == "L" }, right = sources.firstIndex { $0.role == "handwear" && $0.side == "R" }
        if let left, let right { armsLinked = RigArm.touching(first: bounds(sources[left]),firstImage: sleeves[left],second: bounds(sources[right]),secondImage: sleeves[right]) } else { armsLinked = false }
        linkedArmAnchorX = armsLinked ? (min(sources[left!].x,sources[right!].x) + max(sources[left!].x + sources[left!].w,sources[right!].x + sources[right!].w)) / 2 : nil
        let face = anchors.face, faceBounds = RigFaceBounds(x0: face.x0,y0: face.y0,x1: face.x1,y1: face.y1)
        handTouchesHead = RigArm.handTouchesHead(arms: sources.indices.filter { sources[$0].role == "handwear" }.map { (bounds(sources[$0]),sleeves[$0]) },face: faceBounds)
        sleeves = [:]
        let contentBottom = sources.map { $0.y + $0.h }.max() ?? 0, contactAnchors = RigContactAnchors(face: faceBounds,neckPivot: anchors.neckPivot,neckBottom: anchors.neckBottom,skeleton: anchors.skeleton)
        var contacts = [Int:RigCollarContact](), collar: Collar?
        for (id,source) in sources.enumerated() where source.role == "collar-front" {
            // The source compiler reads the original atlas for explicit collar topology.
            let art = try artwork.atlas.crop(source.atlas)
            if let contact = RigCollarContact.build(image: art,layer: bounds(source),neckCenterX: anchors.neckPivot.x) { contacts[id] = contact }
        }
        if let neckID = sources.firstIndex(where: { $0.role == "neck" }), let collarID = sources.indices.first(where: { contacts[$0] != nil }), let contact = contacts[collarID] {
            collar = .init(neckID: neckID,collarID: collarID,mesh: try .init(model: contact,neck: bounds(sources[neckID]),collar: bounds(sources[collarID]),atlas: sources[neckID].atlas))
        }
        var grids = [Int:RigLayerMesh]()
        func grid(_ entry: RigArtworkPlan.Entry) throws -> RigLayerMesh {
            if let mesh = grids[entry.id] { return mesh }
            let c = contacts[entry.id], mesh = try RigLayerMesh(.init(source: entry.source.meshSource,canvasWidth: document.pixelCanvas.width,face: .init(cx: face.cx,x0: face.x0,x1: face.x1,y0: face.y0,y1: face.y1),layerZ: entry.source.z ?? Double(entry.originalID),extraGridX: c?.gridX,extraGridY: c?.gridY,faceShell: document.shellProfile.enabled && document.shellProfile.blend > 0 ? document.shellProfile : nil,figure: RigFigureSkeleton.rest(document.anchors) != nil))
            grids[entry.id] = mesh; return mesh
        }
        // A lining is a piece of the top, not the torso the arms are sewn to (12f8708d4). A split figure's top pieces are
        // one torso, the first standing for them, read as the surface they draw (docs/format.md §5.14.5).
        let torsoID = artwork.wornTop?.first
        let torsoImage = sources.contains { $0.role == "handwear" } ? artwork.wornTopImage() : nil
        var compiled = [Int:Layer]()
        for entry in entries {
            let source = entry.source, mesh = try grid(entry); var surface: RigContactSurfaceMesh?
            if source.role == "handwear", source.phys != "hair", let torsoID, let torsoImage,
               RigShoulder.contactWeights(arm: bounds(source),image: images[entry.id],torso: bounds(sources[torsoID]),body: torsoImage,rest: mesh.rest) != nil {
                let host = try grid(.init(id: torsoID,originalID: torsoID,source: sources[torsoID]))
                surface = RigContactSurfaceMesh.build(host: host.rest,indices: host.indices,source: bounds(source),atlas: source.atlas)
            }
            let rest = surface?.rest ?? mesh.rest, arm = source.role == "handwear" && !armsLinked ? RigArm.bind(layer: bounds(source),image: images[entry.id],anchors: contactAnchors,contentBottom: contentBottom) : nil
            compiled[entry.id] = .init(entry: entry,grid: mesh,rest: rest,atlasUvs: surface?.atlasUvs ?? mesh.atlasUvs,indices: surface?.indices ?? mesh.indices,collarContact: contacts[entry.id],conformedToTorso: surface != nil,arm: arm,armMesh: arm?.bindMesh(rest: rest))
        }
        var crowns = [Int:Crown]()
        // Front hair cut into locks covers the scalp together.
        let fringe = RigCrownOcclusion.union(entries.filter { $0.source.role == "front-hair" }.map { ($0.source,images[$0.id]) })
        if let faceIndex = entries.firstIndex(where: { $0.source.role == "face" }), let backIndex = entries.firstIndex(where: { $0.source.role == "back-hair" }), let fringe, backIndex < faceIndex {
            let f = entries[faceIndex], b = entries[backIndex], eyeTop = min(anchors.eyeL?.y0 ?? .infinity,anchors.eyeR?.y0 ?? .infinity)
            if let band = RigCrownOcclusion.derive(face: f.source,front: fringe.layer,back: b.source,eyeTop: eyeTop,facePixels: images[f.id],frontPixels: fringe.image,backPixels: images[b.id]) { crowns[f.id] = .init(hostID: b.id,band: band) }
        }
        guard artwork.neckLayout.drawOrder.count == compiled.count, artwork.neckLayout.drawOrder.allSatisfy({ compiled[$0] != nil }) else { throw FigureError.invalid(String(localized: "rigAsset.error.sceneDrawOrderMesh", defaultValue: "场景绘制顺序与编译网格不一致")) }
        self.artwork = artwork; layers = artwork.neckLayout.drawOrder.map { compiled[$0]! }; self.collar = collar; self.crowns = crowns
    }
}
extension RigPreviewAsset {
    public func prepareSceneGeometry() throws -> RigSceneGeometry { try .init(artwork: prepareArtwork()) }
}
