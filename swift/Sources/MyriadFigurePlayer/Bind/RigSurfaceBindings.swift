import Foundation

/// Ordered final-surface passes from layerGpuBinding.ts/player.ts, before GPU upload.
/// The caller supplies compiled host meshes and fresh primary geometry on every frame.
public struct RigSurfaceBindings: Sendable {
    public struct Layer: Sendable {
        public let host: RigLayerAttachment.Host, policy: RigLayerDeformationPolicy
        public init(host: RigLayerAttachment.Host, policy: RigLayerDeformationPolicy) { self.host = host; self.policy = policy }
    }
    public struct Frame: Sendable {
        public let hosts: [Int:RigLayerAttachment.Host], transforms: [Int:[Float]], dirtyGeometry: Set<Int>
    }
    public private(set) var contacts: [Int:RigSurfaceContact], crops: [Int:RigCropBoundary], attachments: RigAttachmentBindings
    public let contactHosts: [Int:Int], dependents: [Int:[Int]], uncacheable: Set<Int>
    private let order: [Int]
    /// For a package taken in place of another: what hangs from her hangs still from her next frames (`RigAttachmentBindings.hangStill`).
    public mutating func hangStill() { attachments.hangStill() }
    mutating func turnEarrings(_ sine: Double) -> Set<Int> { attachments.turnEarrings(sine) }
    private var finalContactGeometry: [Int:[SIMD2<Float>]]
    public init(layers: [Layer], images: [Int:RigContactRaster], anchors: RigLayerAttachment.Anchors, chestWeights: RigChestPhysics.WeightField?, canvasWidth: Double, turnKeyforms: RigTurnKeyforms.Keyforms? = nil, bodyTurnKeyforms: RigTurnKeyforms.Keyforms? = nil, standingLeg: RigBodyTurnKeyforms.StandingLeg? = nil, hanging: RigAttachmentBindings.Hanging? = nil, torsoImages: [Int:RigContactRaster] = [:], wornTop: [Int]? = nil, limbs: RigAttachmentBindings.Limbs, chained: [Int:RigAttachmentBindings.Chained] = [:]) throws {
        let hosts = layers.map(\.host)
        guard !hosts.isEmpty, hosts.allSatisfy({ $0.mesh != nil }) else { throw FigureError.invalid(String(localized: "rigAsset.error.sceneSurfaceMesh", defaultValue: "场景表面缺少网格")) }
        let rest = Dictionary(hosts.map { ($0.source.id,$0.mesh!.rest) },uniquingKeysWith: { first,_ in first })
        // The top as one worn surface (`wornTop`, RigPreparedArtwork.wornTop; without it, the one top layer there is): a
        // split figure's pieces are one host to what rides them, the first read as the surface they draw (§5.14.5).
        let surface = wornTop ?? {
            let torsos = hosts.filter { $0.source.role == "topwear" && !RigLayerSemantics.isLiningPiece($0.source.name) }
            return torsos.count == 1 ? [torsos[0].source.id] : nil
        }()
        let split = surface.flatMap { $0.count > 1 ? $0 : nil }
        let splitImage = split.flatMap { RigPieces.surfacePixels($0,read: { images[$0] }) }
        attachments = try .init(hosts: hosts,rest: rest,anchors: anchors,chestWeights: chestWeights,canvasWidth: canvasWidth,readPixels: { split?.first == $0.id ? splitImage : images[$0.id] },turnKeyforms: turnKeyforms,bodyTurnKeyforms: bodyTurnKeyforms,standingLeg: standingLeg,hanging: hanging,splitTop: split,limbs: limbs,chained: chained)
        var contacts = [Int:RigSurfaceContact](), contactHosts = [Int:Int](), crops = [Int:RigCropBoundary](), dependents = [Int:[Int]]()
        let torso = surface.flatMap { s in hosts.first { $0.source.id == s[0] } }
        // Preserve the compiler's torso-raster eligibility: it reads this surface for split arms.
        // The top as read before its collar's inside is plained (`torsoImages`, b698ab4be).
        let torsoImage = hosts.contains { $0.source.role == "handwear" } ? surface.flatMap { RigPieces.surfacePixels($0,read: { torsoImages[$0] ?? images[$0] }) } : nil
        func bounds(_ source: RigLayerAttachment.Source) -> RigLayerBounds { .init(x: source.x,y: source.y,w: source.w,h: source.h,side: source.side) }
        if let torso, let body = torsoImage, let mesh = torso.mesh {
            for host in hosts where host.source.role == "handwear" {
                guard let weights = RigShoulder.contactWeights(arm: bounds(host.source),image: images[host.source.id],torso: bounds(torso.source),body: body,rest: host.mesh!.rest) else { continue }
                contacts[host.source.id] = try .init(host: mesh,rest: host.mesh!.rest,weights: weights); contactHosts[host.source.id] = torso.source.id
                dependents[torso.source.id,default: []].append(host.source.id)
            }
        }
        // Compiler order is contacts, rigid/bridge dependents, then crop dependents.
        for (parent,children) in attachments.dependents { dependents[parent,default: []].append(contentsOf: children) }
        if let torso, let body = torsoImage, let mesh = torso.mesh, !torso.binding.input.shaderGlobalTransform {
            let bottom = hosts.map { $0.source.y + $0.source.h }.max()!
            for (i,layer) in layers.enumerated() {
                let host = layer.host, entry = attachments.entries[i], p = layer.policy
                guard p.localDynamic, !p.shaderGlobalTransform, entry.attachment == nil, entry.bridge == nil else { continue }
                if let crop = try RigCropBoundary.bind(source: host.source,rest: host.mesh!.rest,hostSource: torso.source,host: mesh,image: images[host.source.id],hostImage: body,contentBottom: bottom) {
                    crops[host.source.id] = crop; dependents[torso.source.id,default: []].append(host.source.id)
                }
            }
        }
        finalContactGeometry = contacts.mapValues(\.output)
        self.contacts = contacts; self.contactHosts = contactHosts; self.crops = crops; self.dependents = dependents; uncacheable = Set(crops.keys); order = hosts.map { $0.source.id }
    }
    public func requiredHosts(visible: Set<Int>) -> Set<Int> { Set(dependents.compactMap { id,children in children.contains(where: visible.contains) ? id : nil }) }
    /// `visible` is the player's shouldDeformLayer set, including retained eye-white masks; `worked` (layerFrameDeformation.ts
    /// `worked`), what of it and besides is worked out this frame: also a layer a modelled arm follows, shown or not, which
    /// lies on its surface and is cut at the picture's foot as when shown. (A neck bridge goes by `visible`, as the source's.)
    /// Input hosts already contain this frame's primary deformation, hair and body-local effects.
    public mutating func resolve(frame: RigSecondaryDeformation.Frame, primary: [Int:RigLayerAttachment.Host], visible: Set<Int>, worked: Set<Int>, dirtyPrimary: Set<Int>, swing: RigAttachmentBindings.Swing? = nil) throws -> Frame {
        guard order.allSatisfy({ primary[$0]?.mesh != nil }) else { throw FigureError.invalid(String(localized: "rigAsset.error.sceneFrameHost", defaultValue: "场景帧缺少宿主表面")) }
        var next = self, hosts = primary, dirty = dirtyPrimary
        for id in order where worked.contains(id) {
            guard var contact = next.contacts[id], let parent = contactHosts[id] else { continue }
            try contact.apply(unconstrained: hosts[id]!.mesh!.deformed,host: hosts[parent]!.mesh!)
            // Crop passes may have changed last frame's final arm after its contact pass.
            if contact.output != next.finalContactGeometry[id] { dirty.insert(id) } else { dirty.remove(id) }
            try hosts[id]!.mesh!.update(deformed: contact.output,transform: hosts[id]!.mesh!.transform); next.contacts[id] = contact
        }
        for id in order where worked.contains(id) {
            guard var crop = next.crops[id] else { continue }
            var vertices = hosts[id]!.mesh!.deformed
            if try crop.apply(to: &vertices,host: hosts[crop.hostID]!.mesh!) { dirty.insert(id) }
            try hosts[id]!.mesh!.update(deformed: vertices,transform: hosts[id]!.mesh!.transform); next.crops[id] = crop
        }
        let attached = try next.attachments.resolve(frame: frame,hosts: hosts,visible: visible,worked: worked,swing: swing)
        for (id,transform) in attached.transforms {
            let vertices = attached.bridgeVertices[id] ?? hosts[id]!.mesh!.deformed
            try hosts[id]!.mesh!.update(deformed: vertices,transform: transform)
            if attached.bridgeVertices[id] != nil {
                if attached.dirtyGeometry.contains(id) { dirty.insert(id) } else { dirty.remove(id) }
            }
        }
        for id in next.contacts.keys { next.finalContactGeometry[id] = hosts[id]!.mesh!.deformed }
        self = next; return .init(hosts: hosts,transforms: attached.transforms,dirtyGeometry: dirty)
    }
}
