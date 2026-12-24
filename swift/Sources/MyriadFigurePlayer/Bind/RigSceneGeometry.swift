import Foundation

/// Geometry compilation from imported playback/artwork. GPU allocation and live bindings follow this stage.
public struct RigSceneGeometry: Sendable {
    public struct Layer: Sendable {
        public let entry: RigArtworkPlan.Entry, grid: RigLayerMesh
        public let rest, atlasUvs: [SIMD2<Float>], indices: [UInt16]
        public let collarContact: RigCollarContact?, conformedToTorso: Bool
        public let arm: RigArm?, armMesh: RigArm.Mesh?
        /// The triangles what rides it finds its place on (a sleeve, an accessory, the edge a bust is cut at), where they are
        /// not those drawn (layerBinding.ts `hostIndices`): a garment meshed along its drawing (`RigGarmentMesh`) keeps its
        /// even cells for that, their vertices after the drawn ones in `rest`, deformed with them and not drawn.
        public let hostIndices: [UInt16]?
        public var id: Int { entry.id }
    }
    public struct Collar: Sendable { public let neckID, collarID: Int, mesh: RigCollarMotion.Clip }
    public struct Crown: Sendable { public let hostID: Int, band: RigCrownOcclusion.Band }
    public let artwork: RigPreparedArtwork, layers: [Layer], collar: Collar?, crowns: [Int:Crown]
    public let armsLinked, handTouchesHead: Bool, linkedArmAnchorX: Double?
    public let headSilhouette: RigHeadTurn.Silhouette?, turnFeatures: [Int:RigHeadTurn.Feature]
    /// The layers the package's clips cut others to: their vertices are worked out every frame, shown or not.
    let cutsOthers: Set<Int>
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
        let figure = RigFigureSkeleton.rest(document.anchors) != nil
        func grid(_ entry: RigArtworkPlan.Entry) throws -> RigLayerMesh {
            if let mesh = grids[entry.id] { return mesh }
            let c = contacts[entry.id], own = document.drawing?.ownFace
            let mesh = try RigLayerMesh(.init(source: entry.source.meshSource,canvasWidth: document.pixelCanvas.width,face: .init(cx: face.cx,x0: face.x0,x1: face.x1,y0: face.y0,y1: face.y1),layerZ: entry.source.z ?? Double(entry.originalID),extraGridX: c?.gridX,extraGridY: c?.gridY,faceShell: document.shellProfile.enabled && document.shellProfile.blend > 0 ? document.shellProfile : nil,figure: figure,hairKeyed: RigTurnKeyforms.turnsAndNodsByKey(document.turnKeyforms,.init(entry.source)),leastCells: own?.cells(entry.source.name).map { .init($0.across,$0.down) } ?? RigGivenChains.cells(entry.source,document.partProfile))).laid(entry.source.name,entry.source.meshSource,in: own)
            grids[entry.id] = mesh; return mesh
        }
        // A layer as it is bound (layerGpuBinding.ts bindingFor): its even cells, or a garment along its drawing with its
        // even cells after (`garmentBinding`), while the garments so far leave room for one more (`garmentPixelsOf`).
        struct Bound { let rest, atlasUvs: [SIMD2<Float>], indices: [UInt16], hostIndices: [UInt16]? }
        var bound = [Int:Bound](), budget = RigGarmentMesh.Budget()
        func binding(_ entry: RigArtworkPlan.Entry) throws -> Bound {
            if let known = bound[entry.id] { return known }
            let source = entry.source, mesh = try grid(entry), cells = Bound(rest: mesh.rest,atlasUvs: mesh.atlasUvs,indices: mesh.indices,hostIndices: nil)
            // Its pixels as bound (`readBindingPixels`): as a canvas gives them back, or, where her collar's inside was
            // plained (hiddenCollar.ts), that plain drawing as it was made, not read back again.
            let pixels = RigGarmentMesh.roles.contains(source.role) && budget.hasRoom ? images[entry.id].map { artwork.unplained[entry.id] != nil ? $0 : RigGarmentMesh.asRead($0) } : nil
            let contact = contacts[entry.id], cut = source.meshSource.cutPiece == true
            var result = cells
            if let pixels, !cut, source.strands.isEmpty, contact?.gridX.isEmpty ?? true, contact?.gridY.isEmpty ?? true,
               let along = RigGarmentMesh.build(pixels,rect: (source.x,source.y,source.w,source.h),options: .init(cell: RigGarmentMesh.evenCell(phys: source.phys,face: face.x1 - face.x0,canvasWidth: document.pixelCanvas.width,figure: figure))),
               along.uncovered == 0, budget.admit(along.rest.count,cells: mesh.rest.count) {
                let drawn = UInt16(along.rest.count), atlas = source.atlas
                result = .init(rest: along.rest + mesh.rest,atlasUvs: along.local.map { SIMD2(Float(atlas.x + Double($0.x) * atlas.w),Float(atlas.y + Double($0.y) * atlas.h)) } + mesh.atlasUvs,
                               indices: along.indices,hostIndices: mesh.indices.map { $0 + drawn })
            }
            bound[entry.id] = result; return result
        }
        // A lining is a piece of the top, not the torso the arms are sewn to (12f8708d4). A split figure's top pieces are
        // one torso, the first standing for them, read as the surface they draw (docs/format.md §5.14.5).
        let torsoID = artwork.wornTop?.first
        let torsoImage = sources.contains { $0.role == "handwear" } ? artwork.wornTopImage() : nil
        var compiled = [Int:Layer]()
        for entry in entries {
            let source = entry.source, own = try binding(entry), mesh = try grid(entry); var surface: RigContactSurfaceMesh?
            if source.role == "handwear", source.phys != "hair", let torsoID, let torsoImage,
               RigShoulder.contactWeights(arm: bounds(source),image: images[entry.id],torso: bounds(sources[torsoID]),body: torsoImage,rest: own.rest) != nil {
                // Laid on the triangles what rides her top finds its place on (layerGpuAssembly.ts hostMesh).
                let host = try binding(.init(id: torsoID,originalID: torsoID,source: sources[torsoID]))
                surface = RigContactSurfaceMesh.build(host: host.rest,indices: host.hostIndices ?? host.indices,source: bounds(source),atlas: source.atlas)
            }
            let rest = surface?.rest ?? own.rest, arm = source.role == "handwear" && !armsLinked ? RigArm.bind(layer: bounds(source),image: images[entry.id],anchors: contactAnchors,contentBottom: contentBottom) : nil
            compiled[entry.id] = .init(entry: entry,grid: mesh,rest: rest,atlasUvs: surface?.atlasUvs ?? own.atlasUvs,indices: surface?.indices ?? own.indices,collarContact: contacts[entry.id],conformedToTorso: surface != nil,arm: arm,armMesh: arm?.bindMesh(rest: rest),
                                       hostIndices: surface == nil ? own.hostIndices : nil)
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
        let clips = document.drawing?.bound(to: layers.map { ($0.id, $0.entry.source.packageName) }).clips ?? []
        cutsOthers = clips.reduce(into: []) { $0.formUnion($1.inside ?? []); $0.formUnion($1.outside) }
    }
}
extension RigPreviewAsset {
    public func prepareSceneGeometry() throws -> RigSceneGeometry { try .init(artwork: prepareArtwork()) }
}
