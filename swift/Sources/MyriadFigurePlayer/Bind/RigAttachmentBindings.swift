import Foundation

/// The attachment/dependent pass of layerGpuBinding.ts and the final pass of player.ts.
/// Hosts are evaluated first by the scene; this owner consumes their current, final surfaces.
public struct RigAttachmentBindings: Sendable {
    public struct Entry: Sendable {
        public let source: RigLayerAttachment.Source
        public fileprivate(set) var attachment: RigLayerAttachment?
        public fileprivate(set) var bridge: RigNeckwearBridge?
        /// A keyed accessory's own turn, less what its host's key already carries it at the anchor.
        public fileprivate(set) var turn: RigTurnKeyforms.AttachmentTurn? = nil
        /// The keyed vertices of an attachment that is not a bridge (the source's `deformed` copy of rest).
        fileprivate var keyed: [SIMD2<Float>]? = nil
        fileprivate let rest: [SIMD2<Float>]
        /// What swings from the attachment (bindHangingPhysics, layerGpuAssembly.ts:484): bound here, before the key,
        /// because a piece that hangs and swings is rigid and takes no key of its own (d620481b8).
        public fileprivate(set) var earwear: RigEarwearPhysics? = nil
        /// An earring's side of the head, +1 on the right of the picture (52c0b0c7b): it goes behind the face as the head
        /// turns that side away. 0 for one that never does: in front of the face or drawn over it, or on a long ear.
        public fileprivate(set) var earSide = 0.0
        /// Whether it is behind the face now (turnEarrings).
        public fileprivate(set) var behindFace = false
        /// A cut piece's per-vertex share of its swing (bindHangBend, 188649d47).
        public fileprivate(set) var hangBend: [Float]? = nil
        /// A head ornament whose chains swing still turns by its keys, as drawn (pinnedTurn): its key, and its keyed vertices,
        /// which its chains then swing from.
        public fileprivate(set) var pinnedTurn: RigTurnKeyforms.AttachmentTurn? = nil
        fileprivate var pinnedKeyed: [SIMD2<Float>]? = nil
        /// Its vertices bent from rest by its swing (bindHangBend sets layer.deformed to rest).
        fileprivate var bent: [SIMD2<Float>]? = nil
        /// A piece drawn on a standing figure's lower leg or shoe that lets go of its anchor there and stands with that
        /// limb point by point (standOnLimb): what it takes of the limb, and the limb it is drawn with (`rides`).
        public fileprivate(set) var limb: RigSecondaryDeformation.Binding.Limb? = nil
        public fileprivate(set) var rides: String? = nil
        /// One standing that keeps its anchor (it swings from it, or no limb's column is under it) rides it whole: its
        /// vertices stay as drawn, its own bones no longer carrying it (standOnLimb's `localDynamic = false`).
        public fileprivate(set) var hangsWhole = false
        /// Its swing by the chains it is given, over its carry, not over its own vertices as her body deforms them
        /// (`swingsWhole`): what is worn, but for one that stands with its limb, and a garment's piece carried whole.
        /// None or one, and in a list, which keeps it off the stack: unoptimized, each of the large functions here holds many
        /// copies of an entry on it.
        public fileprivate(set) var swing: [RigPieceSwing] = []
        /// Whether it would hang from where it is worn but for the chains it is given.
        fileprivate var wouldHang = false
    }
    /// What swings by chains it is given (RigPieceSwing `given`), and whether, worn on nothing, it is carried whole.
    public struct Chained: Sendable {
        public let swing: RigPieceSwing, whole: Bool
        public init(swing: RigPieceSwing, whole: Bool) { self.swing = swing; self.whole = whole }
    }
    /// A standing figure's limbs as what is drawn on one reads them (bindLimbColumn): the package's layers, each scene
    /// layer as a limb by its id, and their pixels.
    public struct Limbs: Sendable {
        public let layers: [RigFigureColumns.Limb], sources: [Int:RigFigureColumns.Limb], images: [Int:RigContactRaster]
        public init(layers: [RigFigureColumns.Limb], sources: [Int:RigFigureColumns.Limb], images: [Int:RigContactRaster]) { self.layers = layers; self.sources = sources; self.images = images }
        /// The column of the limb `host` under the points `rest` (its pixels for the limb's own, as bindLimbColumn reads
        /// the host's); nil where it is no limb.
        func column(rest: [SIMD2<Float>], host: Int, leg: RigBodyTurnKeyforms.StandingLeg?) -> RigFigureColumns.Binding? {
            guard let limb = sources[host] else { return nil }
            return RigFigureColumns.bindLimb(rest: rest,source: limb,layers: layers,art: { $0.map { $0.id.flatMap { images[$0] } } ?? images[host] },ground: leg)
        }
    }
    /// The pendulums' clock and pose this frame (settleDependentLayers's `time`, `current`).
    public struct Swing: Sendable {
        public let time, yaw, nod: Double, enabled, wind: Bool, loop: Double
        /// `wind`: whether idle air stirs what swings by chains it is given (`hairWind`), coming round whole in `loop` seconds (0: never).
        public init(time: Double, yaw: Double, nod: Double, enabled: Bool, wind: Bool, loop: Double) { self.loop = loop; self.time = time; self.yaw = yaw; self.nod = nod; self.enabled = enabled; self.wind = wind }
    }
    /// What hanging physics reads at binding: the inventory, the face for pendulum scale and side, and pixels.
    public struct Hanging: Sendable {
        public let parts: RigPlaybackDocument.PartProfile?, face: RigFacialAnchor
        public init(parts: RigPlaybackDocument.PartProfile?, face: RigFacialAnchor) { self.parts = parts; self.face = face }
    }
    public struct Frame: Sendable {
        /// Bridge and keyed-attachment vertices; other attachments keep their host-mesh vertices.
        public let transforms: [Int:[Float]], bridgeVertices: [Int:[SIMD2<Float>]], dirtyGeometry: Set<Int>
    }
    public private(set) var entries: [Entry]
    public let dependents: [Int:[Int]]
    /// The entries in the order they are laid (layAttached, layerFrameDeformation.ts): as drawn, but what holds another
    /// before it, wherever it is drawn. A pin drawn behind a ribbon goes with it as it swings now.
    private let order: [Int]
    /// `splitTop`: the ids of a split figure's top pieces (RigPieces.splitTop), which deform as one surface (docs/format.md
    /// §5.14.5): to what rides it they are one host, the first piece (`readPixels` giving it as the surface's pixels), and
    /// a mount naming any of them holds it; the pieces themselves ride nothing, as the one top layer rode nothing.
    /// `chained`: the layers given chains, by id.
    public init(hosts: [RigLayerAttachment.Host], rest: [Int:[SIMD2<Float>]], anchors: RigLayerAttachment.Anchors, chestWeights: RigChestPhysics.WeightField?, canvasWidth: Double, readPixels: @escaping RigLayerAttachment.ReadPixels, turnKeyforms: RigTurnKeyforms.Keyforms? = nil, bodyTurnKeyforms: RigTurnKeyforms.Keyforms? = nil, standingLeg: RigBodyTurnKeyforms.StandingLeg? = nil, hanging: Hanging? = nil, splitTop: [Int]? = nil, limbs: Limbs, chained: [Int:Chained] = [:]) throws {
        guard Set(hosts.map { $0.source.id }).count == hosts.count else { throw FigureError.invalid(String(localized: "rigAsset.error.sceneLayerDuplicate", defaultValue: "场景图层身份重复")) }
        var entries = [Entry]()
        let sources = Dictionary(uniqueKeysWithValues: hosts.map { ($0.source.id,$0.source) })
        let split = splitTop ?? [], hidden = Set(split.dropFirst())
        var candidates = hosts.filter { !hidden.contains($0.source.id) }
        let aliases = split.first.map { [$0: split.compactMap { sources[$0] }] } ?? [:]
        // (Each in a function of its own, as RigSceneBindings' layers are: off the stack before the shared anchors below.)
        for host in hosts { entries.append(try Self.bind(host,rest: rest,anchors: anchors,chestWeights: chestWeights,canvasWidth: canvasWidth,readPixels: readPixels,turnKeyforms: turnKeyforms,bodyTurnKeyforms: bodyTurnKeyforms,standingLeg: standingLeg,hanging: hanging,split: split,limbs: limbs,sources: sources,aliases: aliases,chained: chained[host.source.id]?.swing,candidates: &candidates)) }
        Self.shareEarringHosts(&entries,sources: sources,hanging: hanging,turnKeyforms: turnKeyforms,readPixels: readPixels)
        Self.shareHatAnchor(&entries,sources: sources,turnKeyforms: turnKeyforms)
        for i in entries.indices { Self.swingOwn(&entries[i],chained) }
        let ids = hosts.map(\.source.id), held = entries.map { Self.held($0,ids) }
        var dependents = [Int:[Int]]()
        for (i, on) in held.enumerated() { for parent in on { dependents[ids[parent],default: []].append(ids[i]) } }
        self.entries = entries; self.dependents = dependents; order = Self.hostsFirst(held)
    }
    /// Worn on nothing and deformed by its own vertices, it swings over those (RigSceneMotion presentLayer).
    private static func swingOwn(_ entry: inout Entry, _ chained: [Int:Chained]) {
        if entry.attachment == nil && entry.bridge == nil && chained[entry.source.id]?.whole != true { entry.swing = [] }
    }
    /// Which of the layers `ids` `entry` is held on.
    private static func held(_ entry: Entry, _ ids: [Int]) -> [Int] {
        let parents = Set([entry.attachment?.hostID,entry.bridge?.upper.hostID,entry.bridge?.lower.hostID].compactMap { $0 })
        return ids.indices.filter { parents.contains(ids[$0]) }
    }
    /// `held`: what each entry is held on.
    private static func hostsFirst(_ held: [[Int]]) -> [Int] {
        var order = [Int](), seen = Set<Int>()
        func lay(_ index: Int) {
            guard seen.insert(index).inserted else { return }
            for host in held[index] { lay(host) }
            order.append(index)
        }
        for index in held.indices { lay(index) }
        return order
    }
    /// What one layer of `init` hangs from, and how it swings and turns there. `candidates`: what it may hang from, written
    /// on when it lets go of its anchor.
    private static func bind(_ host: RigLayerAttachment.Host, rest: [Int:[SIMD2<Float>]], anchors: RigLayerAttachment.Anchors, chestWeights: RigChestPhysics.WeightField?, canvasWidth: Double, readPixels: @escaping RigLayerAttachment.ReadPixels, turnKeyforms: RigTurnKeyforms.Keyforms?, bodyTurnKeyforms: RigTurnKeyforms.Keyforms?, standingLeg: RigBodyTurnKeyforms.StandingLeg?, hanging: Hanging?, split: [Int], limbs: Limbs, sources: [Int:RigLayerAttachment.Source], aliases: [Int:[RigLayerAttachment.Source]], chained: RigPieceSwing?, candidates: inout [RigLayerAttachment.Host]) throws -> Entry {
        guard let rest = rest[host.source.id], !rest.isEmpty else { throw FigureError.invalid(String(localized: "rigAsset.error.sceneLayerMissingMesh", defaultValue: "场景图层缺少原始网格")) }
        let worn = split.contains(host.source.id)
        let bridge = worn ? nil : try RigNeckwearBridge.bind(source: host.source,hosts: candidates,anchors: anchors,chestWeights: chestWeights,canvasWidth: canvasWidth,rest: rest,readPixels: readPixels)
        let attachment = worn ? nil : try RigLayerAttachment.bind(source: host.source,hosts: candidates,anchors: anchors,chestWeights: chestWeights,canvasWidth: canvasWidth,readPixels: readPixels,aliases: aliases)
        var entry = Entry(source: host.source,attachment: attachment,bridge: bridge,rest: rest)
        if let chained { entry.swing = [chained] }
        if host.source.role == "earwear", let attachment, let face = hanging?.face {
            entry.earSide = earringSide(attachment.x,[host.source],face: face,sources: sources,readPixels: readPixels)
        }
        if let hanging, bridge == nil, let attachment {
            // A piece that hangs and swings is rigid: it rides its anchor and turns with its swing, not by a key
            // warping it like a patch of its host (d620481b8).
            // (By chains it is given it bends instead, over its keys.)
            let hangs = RigEarwearPhysics.bindHanging(host.source,cutHost: cutHost(host.source,sources),attachment: .init(attachment.x,attachment.y),parts: hanging.parts,face: hanging.face,image: RigLayerAttachment.image(host.source,readPixels))
            if chained == nil { entry.earwear = hangs } else { entry.wouldHang = hangs != nil }
            if let earwear = entry.earwear { entry.hangBend = RigEarwearPhysics.hangBend(host.source,rest: rest,attachmentY: attachment.y,parts: hanging.parts,from: earwear.from) }
            // A head ornament whose chains swing still turns by its keys, as drawn; only its chains swing.
            if entry.earwear?.from != nil {
                entry.pinnedTurn = RigTurnKeyforms.bindAttachment(turnKeyforms,part: .init(host.source),rest: rest,host: sources[attachment.hostID].map { .init($0) },anchor: .init(attachment.x,attachment.y),patch: attachment.patchPoints)
                if entry.pinnedTurn != nil { entry.pinnedKeyed = rest }
            }
        }
        // A keyed bridge rides the neck at its upper anchor.
        if let carry = bridge?.upper ?? attachment, entry.earwear == nil {
            entry.turn = RigTurnKeyforms.bindAttachment(turnKeyforms,part: .init(host.source),rest: rest,host: sources[carry.hostID].map { .init($0) },anchor: .init(carry.x,carry.y),patch: carry.patchPoints)
            if bridge == nil, entry.turn != nil { entry.keyed = rest }
        }
        Self.standOnLimb(&entry,own: host.binding.input,sources: sources,limbs: limbs,leg: standingLeg)
        // What is bound after it on it copies its binding as it now stands (the source writes the layer's own binding in place).
        if let limb = entry.limb, let at = candidates.firstIndex(where: { $0.source.id == host.source.id }) { candidates[at].binding.stand(on: limb) }
        // Its host's body key is taken at the anchor and a pixel across (aa341cc52), a standing leg's from its sole
        // (layerGpuAssembly.ts:491, 512c58b37), and its host's column there too (bindAttachmentRide).
        let carrier = entry.attachment.flatMap { sources[$0.hostID] }
        entry.attachment?.carryBodyTurn(bodyTurnKeyforms,host: carrier,leg: standingLeg)
        entry.attachment?.carryColumn(limbs,host: carrier,leg: standingLeg)
        entry.bridge?.carryBodyTurn(bodyTurnKeyforms,hosts: sources,leg: standingLeg)
        entry.bridge?.carryColumn(limbs,hosts: sources,leg: standingLeg)
        return entry
    }
    /// The role of what a piece was cut out of, the first layer of that name: a charm of her hair or of a head ornament rings
    /// out as they do. (A loop in a function of its own: off the stack of `bind`.)
    private static func cutHost(_ source: RigLayerAttachment.Source, _ sources: [Int:RigLayerAttachment.Source]) -> String? {
        guard let from = source.cutFrom else { return nil }
        var first: Int?
        for id in sources.keys where sources[id]?.name == from && id < first ?? .max { first = id }
        return first.flatMap { sources[$0]?.role }
    }
    /// standOnLimb (layerGpuAssembly.ts:743): a piece drawn on a standing figure's lower leg or shoe (laces, a buckle)
    /// stands with that leg's own bones, point by point. Carried by an anchor on the leg as well, it would go twice as far
    /// as what it is drawn on. Unless it swings from that anchor, it lets it go and is a patch of its limb, turning as the
    /// limb's column does under it, and drawn with that leg still (`rides`). One that keeps its anchor because it swings
    /// from it, or because no limb's column is under it, rides it whole: its own bones no longer carry it. (One turning by
    /// keys of its own is left as it was.) `own`: its own binding.
    private static func standOnLimb(_ entry: inout Entry, own: RigSecondaryDeformation.Input, sources: [Int:RigLayerAttachment.Source], limbs: Limbs, leg: RigBodyTurnKeyforms.StandingLeg?) {
        guard let attachment = entry.attachment, let host = sources[attachment.hostID], own.standing != nil, own.figureSkin != nil, entry.turn == nil else { return }
        guard entry.earwear == nil, let column = limbs.column(rest: entry.rest,host: host.id,leg: leg) else {
            // Its vertices stay as drawn; its anchor's carry and its swing place it.
            entry.hangsWhole = true
            return
        }
        // (By the limb's own bones and stance, not the ones its own box would give it: a point of it goes where the limb's there does.)
        let limb = attachment.binding.input
        entry.limb = .init(figureSkin: limb.figureSkin,figurePitch: limb.figurePitch,standing: limb.standing,column: column)
        entry.rides = host.name
        entry.attachment = nil
    }
    /// shareEarringHosts: one earring drawn as several touching layers hangs from one ear. Every piece
    /// rides the piece hung on the ear (else the largest), so a turning head never pulls them apart.
    private static func shareEarringHosts(_ entries: inout [Entry], sources: [Int:RigLayerAttachment.Source], hanging: Hanging?, turnKeyforms: RigTurnKeyforms.Keyforms?, readPixels: @escaping RigLayerAttachment.ReadPixels) {
        // (What reads or writes an entry is a function of its own, as for hats below: this is where making her goes deepest.)
        let earrings = entries.indices.filter { earring(entries[$0]) }, of = entries.map(\.source)
        func touches(_ a: RigLayerAttachment.Source, _ b: RigLayerAttachment.Source) -> Bool { a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h }
        var placed = Set<Int>()
        for earring in earrings where !placed.contains(earring) {
            var group = [earring], i = 0
            while i < group.count {
                for other in earrings where !group.contains(other) && touches(of[group[i]],of[other]) { group.append(other) }
                i += 1
            }
            placed.formUnion(group)
            guard group.count >= 2 else { continue }
            // toSorted by area is stable: the first of the largest.
            var lead = group[0]
            if let onEar = group.first(where: { sources[hungOn(entries[$0]).on.hostID]?.role == "ears" }) { lead = onEar } else {
                for member in group.dropFirst() where of[member].w * of[member].h > of[lead].w * of[lead].h { lead = member }
            }
            var carry = hungOn(entries[lead])
            if let face = hanging?.face { carry.side = earringSide(carry.on.x,group.map { of[$0] },face: face,sources: sources,readPixels: readPixels) }
            side(&entries[lead],carry.side)
            for member in group where member != lead { hang(&entries[member],carry,sources: sources,hanging: hanging,turnKeyforms: turnKeyforms,readPixels: readPixels) }
        }
    }
    /// One that follows what it is worn on rides that itself (RigLayerMount).
    private static func earring(_ entry: Entry) -> Bool { entry.source.role == "earwear" && entry.source.mount == nil && entry.attachment != nil }
    private static func hungOn(_ entry: Entry) -> (on: RigLayerAttachment, side: Double) { (entry.attachment!,entry.earSide) }
    private static func side(_ entry: inout Entry, _ side: Double) { entry.earSide = side }
    /// earringSide (layerGpuAssembly.ts): the side an earring hung at `x` goes behind the face on, by all its layers.
    private static func earringSide(_ x: Double, _ pieces: [RigLayerAttachment.Source], face: RigFacialAnchor, sources: [Int:RigLayerAttachment.Source], readPixels: @escaping RigLayerAttachment.ReadPixels) -> Double {
        let side = RigEarwearPhysics.earSide(x,face: face)
        if RigEarwearPhysics.longEar(side,face: face,layers: sources.values) { return 0 }
        let skin = sources.filter { $0.value.role == "face" }.min { $0.key < $1.key }?.value
        return skin.map { RigEarwearPhysics.liesOnFace(pieces,face: $0,readPixels: readPixels) } ?? false ? 0 : side
    }
    /// The earrings the face hides what it covers of, the head turned by `sine` (RigEarwearPhysics.behindFace), by their
    /// places among the entries.
    mutating func turnEarrings(_ sine: Double) -> Set<Int> {
        var behind = Set<Int>()
        for i in entries.indices where entries[i].earSide != 0 {
            entries[i].behindFace = RigEarwearPhysics.behindFace(side: entries[i].earSide,turnSine: sine,before: entries[i].behindFace)
            if entries[i].behindFace { behind.insert(i) }
        }
        return behind
    }
    /// An earring re-hung from the ear of the one it is of a pair with.
    private static func hang(_ entry: inout Entry, _ carry: (on: RigLayerAttachment, side: Double), sources: [Int:RigLayerAttachment.Source], hanging: Hanging?, turnKeyforms: RigTurnKeyforms.Keyforms?, readPixels: @escaping RigLayerAttachment.ReadPixels) {
        entry.attachment = carry.on; entry.earSide = carry.side
        // By its own chains it is turned by its keys still, from where it hangs now.
        if !entry.swing.isEmpty { turn(&entry,sources: sources,turnKeyforms: turnKeyforms); return }
        // Re-hung from the lead's ear: its own swing again, and no key once it swings (d620481b8).
        guard let hanging else { return }
        let s = entry.source
        entry.earwear = .bind(role: s.role,phys: s.phys,fade: s.fade,side: s.side,y: s.y,w: s.w,h: s.h,attachmentY: carry.on.y,image: RigLayerAttachment.image(s,readPixels),faceHeight: hanging.face.y1 - hanging.face.y0)
        if entry.earwear != nil { entry.turn = nil; entry.keyed = nil }
    }
    /// shareHatAnchor (layerGpuAssembly.ts:694): a hat drawn in more than one layer (its crown, its brim's front, its
    /// band) is one rigid thing. Each piece anchored at its own point on the hair under it would go as the hair bends
    /// there, and the pieces part along their seam. Pieces that touch ride the largest one's anchor, when it is on the
    /// same host; one that swings on its own (a ribbon), or would but for the chains it is given, or follows what it is
    /// worn on (RigLayerMount), keeps its own.
    private static func shareHatAnchor(_ entries: inout [Entry], sources: [Int:RigLayerAttachment.Source], turnKeyforms: RigTurnKeyforms.Keyforms?) {
        // (An entry is large, and unoptimized code gives every read of one its own copy on the stack: what reads or
        // writes one here is a function of its own.)
        let pieces = entries.indices.filter { hatPiece(entries[$0]) }, of = entries.map(\.source)
        func touches(_ a: RigLayerAttachment.Source, _ b: RigLayerAttachment.Source) -> Bool { a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h }
        var placed = Set<Int>()
        for piece in pieces where !placed.contains(piece) {
            var group = [piece], i = 0
            while i < group.count {
                for other in pieces where !group.contains(other) && touches(of[group[i]],of[other]) { group.append(other) }
                i += 1
            }
            placed.formUnion(group)
            guard group.count >= 2 else { continue }
            // toSorted by area is stable: the first of the largest.
            var lead = group[0]
            for member in group.dropFirst() where of[member].w * of[member].h > of[lead].w * of[lead].h { lead = member }
            let carry = entries[lead].attachment!
            for member in group where member != lead { ride(&entries[member],carry,sources: sources,turnKeyforms: turnKeyforms) }
        }
    }
    private static func hatPiece(_ entry: Entry) -> Bool {
        let source = entry.source
        return source.group == "head" && source.role == "headwear" && source.mount == nil && entry.attachment != nil && entry.earwear == nil && !entry.wouldHang
    }
    private static func ride(_ entry: inout Entry, _ carry: RigLayerAttachment, sources: [Int:RigLayerAttachment.Source], turnKeyforms: RigTurnKeyforms.Keyforms?) {
        guard entry.attachment!.hostID == carry.hostID else { return }
        entry.attachment = carry
        turn(&entry,sources: sources,turnKeyforms: turnKeyforms)
    }
    /// Its own keys again, about the anchor it now rides.
    private static func turn(_ entry: inout Entry, sources: [Int:RigLayerAttachment.Source], turnKeyforms: RigTurnKeyforms.Keyforms?) {
        let carry = entry.attachment!
        entry.turn = RigTurnKeyforms.bindAttachment(turnKeyforms,part: .init(entry.source),rest: entry.rest,host: sources[carry.hostID].map { .init($0) },anchor: .init(carry.x,carry.y),patch: carry.patchPoints)
        if entry.turn != nil { entry.keyed = entry.rest }
    }
    /// For a package taken in place of another: every pendulum it hangs (an earring, a charm, a head ornament's chains, a
    /// piece cut out of its host), and what is worn and swings by chains it is given, hangs still from where its next two
    /// frames find its host (`hangStill`).
    public mutating func hangStill() {
        for i in entries.indices where entries[i].earwear != nil { entries[i].earwear!.hangStill() }
        for i in entries.indices where !entries[i].swing.isEmpty && (entries[i].attachment != nil || entries[i].bridge != nil) { entries[i].swing[0].hangStill() }
    }
    /// A hidden host remains live when a directly attached child needs this frame's geometry.
    public func requiredHosts(visible: Set<Int>) -> Set<Int> { Set(dependents.compactMap { id,children in children.contains(where: visible.contains) ? id : nil }) }
    /// settleDependentLayers (layerFrameDeformation.ts:296) in `order`: each attachment's carry, then its pendulum,
    /// a cut piece's bend and a keyed accessory's own turn. A layer that hangs from another attachment (a pendant cut out
    /// of a choker, 340aaf38e) reads its host as already settled this frame. `worked`: what is worked out this frame, shown
    /// or not (RigSurfaceBindings.resolve); nil, what is visible.
    public mutating func resolve(frame: RigSecondaryDeformation.Frame, hosts input: [Int:RigLayerAttachment.Host], visible: Set<Int>, worked: Set<Int>? = nil, swing: Swing? = nil) throws -> Frame {
        let worked = worked ?? visible
        var next = entries, hosts = input, transforms = [Int:[Float]](), vertices = [Int:[SIMD2<Float>]](), dirty = Set<Int>()
        let amount = frame.headTurn?.amount ?? 0, nod = frame.headTurn?.nodAmount ?? 0
        for index in order where next[index].bridge != nil || next[index].attachment != nil || !next[index].swing.isEmpty {
            try Self.resolve(&next[index],frame: frame,amount: amount,nod: nod,hosts: &hosts,visible: visible,swing: swing,transforms: &transforms,vertices: &vertices,dirty: &dirty)
            // What swings by chains it is given goes over that, while it is worked out (`drawnFor`): a bridge only while it
            // is shown.
            guard !next[index].swing.isEmpty, let swing else { continue }
            let id = next[index].source.id
            if next[index].bridge != nil ? visible.contains(id) : worked.contains(id) || dependents[id]?.contains(where: worked.contains) == true {
                try Self.swingOver(&next[index],swing,hosts: &hosts,transforms: &transforms,vertices: &vertices,dirty: &dirty)
            }
        }
        entries = next
        return .init(transforms: transforms,bridgeVertices: vertices,dirtyGeometry: dirty)
    }
    /// One piece of `resolve`, on its own as its swing is: unoptimized code gives every read of a member its own stack copy.
    private static func resolve(_ entry: inout Entry, frame: RigSecondaryDeformation.Frame, amount: Double, nod: Double, hosts: inout [Int:RigLayerAttachment.Host], visible: Set<Int>, swing: Swing?, transforms: inout [Int:[Float]], vertices: inout [Int:[SIMD2<Float>]], dirty: inout Set<Int>) throws {
        let id = entry.source.id
        if var bridge = entry.bridge, visible.contains(id) {
            if try bridge.deform(frame: frame,hosts: hosts,turn: entry.turn) { dirty.insert(id) }
            vertices[id] = bridge.output; transforms[id] = [1,0,0,0,1,0,0,0,1]; entry.bridge = bridge
        } else if let attachment = entry.attachment {
            guard let host = hosts[attachment.hostID] else { throw FigureError.invalid(String(localized: "rigAsset.error.attachmentHostGone", defaultValue: "附着宿主已失效")) }
            var matrix = try attachment.transform(frame: frame,host: host)
            // An ornament on the head's side turns with it; a keyed head's takes its keys.
            if frame.keyedHead != true { attachment.carryWithCoiffure(frame.headTurn,&matrix) }
            // A pinned ornament takes its keys first; its chains then swing from that.
            if var pinned = entry.pinnedTurn, var keyed = entry.pinnedKeyed {
                _ = RigTurnKeyforms.deform(&pinned,amount: amount,nod: nod,rest: entry.rest,deformed: &keyed)
                entry.pinnedTurn = pinned; entry.pinnedKeyed = keyed
            }
            if let swing { swingEarwear(&entry,on: attachment,swing,frame: frame,amount: amount,nod: nod,matrix: &matrix,vertices: &vertices,dirty: &dirty) }
            // Last, the size a standing figure's lean shows its host at the anchor (layerFrameDeformation.ts:346).
            attachment.lean(&matrix,frame: frame)
            transforms[id] = matrix
            // The source writes a hidden bridge's own buffer here too.
            if var turn = entry.turn, var output = entry.keyed ?? entry.bridge?.output {
                if RigTurnKeyforms.deform(&turn,amount: amount,nod: nod,rest: entry.rest,deformed: &output) { dirty.insert(id) }
                entry.turn = turn
                if entry.bridge != nil { entry.bridge!.output = output } else { entry.keyed = output }
                vertices[id] = output
            }
        } else { return }
        if var mesh = hosts[id]?.mesh, let transform = transforms[id] { try mesh.update(deformed: vertices[id] ?? mesh.deformed,transform: transform); hosts[id]!.mesh = mesh }
    }
    /// swingOver (layerFrameDeformation.ts): a layer carried whole swung by the chains it is given, over where its host has
    /// carried it and its keys have turned it.
    private static func swingOver(_ entry: inout Entry, _ swing: Swing, hosts: inout [Int:RigLayerAttachment.Host], transforms: inout [Int:[Float]], vertices: inout [Int:[SIMD2<Float>]], dirty: inout Set<Int>) throws {
        let id = entry.source.id
        guard var mesh = hosts[id]?.mesh, let transform = transforms[id] ?? mesh.transform else { return }
        var at = vertices[id] ?? entry.rest
        entry.swing[0].apply(time: swing.time,physics: swing.enabled,wind: swing.wind,rest: entry.rest,deformed: &at,transform: transform,loop: swing.loop)
        transforms[id] = transform; vertices[id] = at; dirty.insert(id)
        try mesh.update(deformed: at,transform: transform); hosts[id]!.mesh = mesh
    }
    private static func swingEarwear(_ entry: inout Entry, on attachment: RigLayerAttachment, _ swing: Swing, frame: RigSecondaryDeformation.Frame, amount: Double, nod: Double, matrix: inout [Float], vertices: inout [Int:[SIMD2<Float>]], dirty: inout Set<Int>) {
        if var earwear = entry.earwear {
            let keyRoll = entry.turn.map { RigTurnKeyforms.hostKeyRoll($0,amount: amount,nod: nod) }, carried = matrix
            earwear.apply(anchor: .init(attachment.x,attachment.y),matrix: &matrix,time: swing.time,yaw: swing.yaw,nod: swing.nod,enabled: swing.enabled,keyRoll: keyRoll,ahead: frame.figure?.pitch?.headAhead ?? 0)
            entry.earwear = earwear
            if let weights = entry.hangBend {
                // A cut piece stays on its host at its cut and bends by its swing below (188649d47).
                var bent = entry.bent ?? entry.rest
                if RigEarwearPhysics.bend(weights,host: carried,swung: matrix,rest: entry.pinnedKeyed ?? entry.rest,deformed: &bent) { dirty.insert(entry.source.id) }
                entry.bent = bent; vertices[entry.source.id] = bent; matrix = carried
            }
        }
    }
}
