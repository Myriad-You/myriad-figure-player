import Foundation

/// Runtime attachment selection and rigid surface differential from layerAttachment.ts.
/// Scene IDs distinguish equal-looking fragments; every frame samples the current host mesh.
public struct RigLayerAttachment: Sendable {
    public struct Source: Codable, Sendable {
        public let id: Int
        public let name, role, group: String
        public let side, fade, phys: String?
        public var x, y, w, h: Double
        /// partSplit.ts cutFrom (340aaf38e): the layer a piece was cut out of, which it hangs from whatever its role.
        public var cutFrom: String? = nil
        /// What it is worn on, as the player reads it (RigLayerMount), and the package's layer it is drawn for.
        public var mount: RigLayerMount? = nil
        public var packageName: String? = nil
        /// The key of its own its piece follows (docs/format.md §5.14.5).
        public var ownKey: String? = nil
        /// Where it is drawn among the layers (`z`; without one, its place).
        public var z: Double? = nil
        public init(layer: RigPlaybackDocument.Layer, id: Int) {
            self.id = id; name = layer.name; role = layer.role; group = layer.group
            side = layer.side; fade = layer.fade; phys = layer.phys; x = layer.x; y = layer.y; w = layer.w; h = layer.h; cutFrom = layer.cutFrom
            mount = layer.layerMount; packageName = layer.packageName; ownKey = layer.ownKey; z = layer.z
        }
        public var valid: Bool { [x,y,w,h].allSatisfy(\.isFinite) && w > 0 && h > 0 }
    }
    public struct Anchors: Codable, Sendable {
        public let neckTop, neckBottom: Double
        public init(neckTop: Double, neckBottom: Double) { self.neckTop = neckTop; self.neckBottom = neckBottom }
    }
    public struct Host: Sendable {
        public let source: Source
        public var binding: RigSecondaryDeformation.Binding
        public var mesh: RigAttachmentMesh?
        public init(source: Source, binding: RigSecondaryDeformation.Binding, mesh: RigAttachmentMesh? = nil) { self.source = source; self.binding = binding; self.mesh = mesh }
    }
    public typealias ReadPixels = (Source) -> RigContactRaster?
    public struct Footprint { public let x, y, weight: Double }
    public let hostID: Int, hostName: String, x, y: Double
    public private(set) var binding: RigSecondaryDeformation.Binding
    public let meshSamples: [RigAttachmentMesh.Sample]?
    /// A head ornament on the back hair drawn over the front hair is pinned on the side of the head, and goes across as the
    /// coiffure's surface does as the head turns (layerAttachment.ts `coiffure`, carryWithCoiffure).
    public internal(set) var coiffure = false
    /// On the back hair: points of the hair it lies on, whose turn as a whole it takes (layerAttachment.ts `patch`, hairUnder).
    var patch: [RigAttachmentMesh.Sample]? = nil
    /// Where they rest.
    var patchPoints: [SIMD2<Double>] { patch?.map { SIMD2($0.x,$0.y) } ?? [] }

    public static func image(_ source: Source, _ read: ReadPixels?) -> RigContactRaster? { guard let image = read?(source), image.valid else { return nil }; return image }
    static func footprint(_ source: Source, _ image: RigContactRaster?) -> [Footprint] {
        guard let image, image.valid else { return [] }
        var top = image.height, bottom = -1, opaque = 0
        for y in 0..<image.height { for x in 0..<image.width where image.pixels[(y * image.width + x) * 4 + 3] >= 16 { top = min(top,y); bottom = max(bottom,y); opaque += 1 } }
        guard bottom >= top else { return [] }
        let rootBottom = source.role == "earwear" ? min(Double(bottom),Double(top) + Double(bottom - top + 1) * 0.12) : Double(bottom)
        let stride = max(1,Int(ceil(Double(opaque) / 4096))); var index = 0, samples = [Footprint]()
        for y in top...Int(floor(rootBottom)) { for x in 0..<image.width {
            let alpha = image.pixels[(y * image.width + x) * 4 + 3]; if alpha < 16 { continue }
            let include = index % stride == 0; index += 1; if !include { continue }
            samples.append(.init(x: source.x + (Double(x) + 0.5) / Double(image.width) * source.w,y: source.y + (Double(y) + 0.5) / Double(image.height) * source.h,weight: Double(alpha) / 255))
        } }
        return samples
    }
    public static func coverage(_ samples: [Footprint], source: Source, image: RigContactRaster) -> Double {
        var weight = 0.0, supported = 0.0
        for sample in samples {
            weight += sample.weight
            guard let x = Int(exactly: floor((sample.x - source.x) / source.w * Double(image.width))), let y = Int(exactly: floor((sample.y - source.y) / source.h * Double(image.height))), x >= 0, y >= 0, x < image.width, y < image.height else { continue }
            supported += sample.weight * Double(image.pixels[(y * image.width + x) * 4 + 3]) / 255
        }
        return weight > 0 ? supported / weight : 0
    }
    public static func centroid(_ points: [Footprint]) -> SIMD2<Double>? {
        let mass = points.reduce(0) { $0 + $1.weight }; guard mass > 0 else { return nil }
        return SIMD2(points.reduce(0) { $0 + $1.x * $1.weight } / mass,points.reduce(0) { $0 + $1.y * $1.weight } / mass)
    }
    /// `aliases`: the layers a host stands for (a split figure's top pieces, for the first of them, docs/format.md
    /// §5.14.5): a mount naming any of them holds it.
    public static func bind(source: Source, hosts: [Host], anchors: Anchors, chestWeights: RigChestPhysics.WeightField?, canvasWidth: Double, readPixels: ReadPixels? = nil, aliases: [Int:[Source]] = [:]) throws -> Self? {
        // A standing figure's rigid layer is held where it lies as any other is; what stands on a limb lets go of it
        // after (standOnLimb, RigAttachmentBindings).
        guard source.valid, hosts.allSatisfy({ $0.source.valid }), Set(hosts.map { $0.source.id }).count == hosts.count, canvasWidth.isFinite, canvasWidth > 0, anchors.neckBottom.isFinite else { throw FigureError.invalid(String(localized: "rigAsset.error.attachmentLayerHost", defaultValue: "附着图层或宿主数据无效")) }
        guard RigLayerSemantics.rigidAttachment(role: source.role,fade: source.fade,phys: source.phys) else { return nil }
        let samples = footprint(source,image(source,readPixels))
        var center = centroid(samples) ?? SIMD2(source.x + source.w / 2,source.y + source.h * (source.role == "earwear" ? 0.12 : 0.5))
        // layerAttachment.ts:263 (340aaf38e): a cut piece hangs from the layer it was cut out of; a charm on a
        // stocking or a shoe of a standing figure rides its leg (188649d47).
        let cutHost = source.cutFrom.flatMap { name in hosts.first { $0.source.name == name } }
        // What it is worn on, where the package says (RigLayerMount) and has it: else its host is guessed by its role. A
        // piece cut out of a layer hangs from that layer whatever the layer is worn on.
        let mount = cutHost == nil ? source.mount : nil
        var mounted = [Host]()
        if let m = mount {
            let matches = { (c: Source) -> Bool in c.id != source.id && m.holds(name: c.packageName ?? c.name,role: c.role,side: c.side) }
            mounted = hosts.filter { matches($0.source) || (aliases[$0.source.id]?.contains(where: matches) ?? false) }
        }
        if let first = mount?.roles?.first(where: { role in mounted.contains { $0.source.role == role } }) { mounted = mounted.filter { $0.source.role == first } }
        let mountedIDs = Set(mounted.map(\.source.id))
        var mountedRoles = [String]()
        for candidate in mounted where !mountedRoles.contains(candidate.source.role) { mountedRoles.append(candidate.source.role) }
        let roles = !mounted.isEmpty ? mountedRoles : cutHost.map { [$0.source.role] } ?? (source.group == "head" ? (source.role == "headwear" ? ["front-hair","back-hair","face"] : source.role == "earwear" ? ["ears","face"] : ["face"]) : source.role == "neckwear" && center.y < anchors.neckBottom ? ["neck","topwear","bottomwear"] : ["topwear","bottomwear","neck","legwear","footwear"])
        var host: Host?, fallback: Host?, bestCoverage = -1.0
        for role in roles {
            var distance = Double.infinity, coverage = -1.0, fallbackDistance = Double.infinity, roleFallback: Host?
            for candidate in hosts where candidate.source.id != source.id && candidate.source.role == role && (cutHost == nil || candidate.source.id == cutHost!.source.id) {
                let bounds = candidate.source
                if !mounted.isEmpty { if !mountedIDs.contains(bounds.id) { continue } }
                else if let side = source.side, !side.isEmpty, let other = bounds.side, !other.isEmpty, other != side { continue }
                let dx = max(bounds.x - center.x,0,center.x - bounds.x - bounds.w), dy = max(bounds.y - center.y,0,center.y - bounds.y - bounds.h), nextDistance = dx * dx + dy * dy
                if nextDistance < fallbackDistance { fallbackDistance = nextDistance; roleFallback = candidate }
                let pixels = samples.isEmpty ? nil : image(bounds,readPixels)
                let nextCoverage = pixels.map { Self.coverage(samples,source: bounds,image: $0) } ?? -1
                if nextCoverage == 0 { continue }
                if nextCoverage > coverage || (nextCoverage == coverage && nextDistance < distance) {
                    distance = nextDistance; coverage = nextCoverage
                    if nextCoverage > bestCoverage { host = candidate; bestCoverage = nextCoverage }
                }
            }
            if fallback == nil { fallback = roleFallback }
            if host != nil && readPixels == nil { break }
        }
        guard let host = host ?? fallback else { return nil }
        var supported = [Footprint]()
        if let pixels = image(host.source,readPixels), !samples.isEmpty {
            supported = samples.filter { coverage([$0],source: host.source,image: pixels) > 0.5 }
            if let middle = centroid(supported) { center = middle }
        }
        let chest: [Float]? = host.binding.topwear ? chestWeights.map { [Float($0.sample(x: center.x / canvasWidth,y: center.y / canvasWidth)),Float($0.sample(x: (center.x + 1) / canvasWidth,y: center.y / canvasWidth))] } : nil
        let binding = try host.binding.attachmentSampling(chestWeights: chest,bodyTurnKeyform: host.binding.input.bodyTurnKeyform,figureColumn: host.binding.input.figureColumn)
        var samplesOnMesh: [RigAttachmentMesh.Sample]?, patch: [RigAttachmentMesh.Sample]?
        if let mesh = host.mesh, !host.binding.input.shaderGlobalTransform || mesh.transform != nil,
           let origin = mesh.bind(x: center.x,y: center.y) {
            samplesOnMesh = [origin,try mesh.offset(origin,dx: 1,dy: 0)]
            if cutHost == nil, host.source.role == "back-hair" { patch = hairUnder(mesh,supported) }
        }
        let coiffure = source.role == "headwear" && host.source.role == "back-hair" && overFrontHair(source,samples: samples,hosts: hosts,readPixels: readPixels)
        return .init(hostID: host.source.id,hostName: host.source.name,x: center.x,y: center.y,binding: binding,meshSamples: samplesOnMesh,coiffure: coiffure,patch: patch)
    }
    /// PATCH_POINTS (layerAttachment.ts): how many points across, and down, an ornament's hair is read at.
    static let patchPoints = 5
    /// hairUnder (layerAttachment.ts): the hair an ornament lies on, as points evenly over what of it lies there. As the head
    /// tilts, each lock of the back hair falls its own way: between two of them the drawing shears, and a pixel across the
    /// anchor can stand upright there while the hair about it has turned as the head has. An ornament is wider than that and
    /// stiff, so it takes the turn of the whole.
    static func hairUnder(_ mesh: RigAttachmentMesh, _ supported: [Footprint]) -> [RigAttachmentMesh.Sample]? {
        var left = Double.infinity, right = -Double.infinity, top = Double.infinity, bottom = -Double.infinity
        for p in supported { left = min(left,p.x); right = max(right,p.x); top = min(top,p.y); bottom = max(bottom,p.y) }
        guard !supported.isEmpty else { return nil }
        var samples = [RigAttachmentMesh.Sample](); let last = Double(patchPoints - 1)
        for row in 0..<patchPoints { for column in 0..<patchPoints {
            if let sample = mesh.bind(x: left + (right - left) * Double(column) / last,y: top + (bottom - top) * Double(row) / last) { samples.append(sample) }
        } }
        // Two rows and two columns at least, or it is no better than the one triangle.
        guard let first = samples.first, samples.contains(where: { $0.x != first.x }), samples.contains(where: { $0.y != first.y }) else { return nil }
        return samples
    }
    /// COIFFURE_OVER (layerAttachment.ts:417): the least share of a head ornament lying on the front hair for it to be pinned
    /// on the head's side.
    static let coiffureOver = 0.05
    /// overFrontHair (layerAttachment.ts:424): whether a front hair drawn under it holds at least COIFFURE_OVER of it.
    private static func overFrontHair(_ source: Source, samples: [Footprint], hosts: [Host], readPixels: ReadPixels?) -> Bool {
        guard readPixels != nil, !samples.isEmpty, let own = hosts.firstIndex(where: { $0.source.id == source.id }) else { return false }
        func drawn(_ index: Int) -> Double { hosts[index].source.z ?? Double(index) }
        return hosts.indices.contains { index in
            guard hosts[index].source.role == "front-hair", drawn(index) < drawn(own), let pixels = image(hosts[index].source,readPixels) else { return false }
            return coverage(samples,source: hosts[index].source,image: pixels) >= coiffureOver
        }
    }
    /// carryWithCoiffure (layerAttachment.ts:452): a computed turn for an ornament pinned on the side of the head. Its host is
    /// the back hair, which below the skull's widest row is the back of the ball and stays behind the outline as the head
    /// turns, so the ornament would be left where it was while the head turned under it. It goes across as the coiffure's
    /// surface does instead; the back hair still carries it otherwise. Both on the full crown, so their nods match and only
    /// the turn across differs. Into its transform `m`, in Float as the source's buffer has it.
    func carryWithCoiffure(_ turn: RigHeadTurn.State?, _ m: inout [Float]) {
        guard coiffure, let turn, turn.active, turn.sine != 0 else { return }
        let front = RigHeadTurn.offset(turn,point: SIMD2(x,y),surface: .frontHair,lift: 0,crown: 1)
        let rear = RigHeadTurn.offset(turn,point: SIMD2(x,y),surface: .backHair,lift: 0,crown: 1)
        m[6] = Float(Double(m[6]) + (front.x - rear.x))
        m[7] = Float(Double(m[7]) + (front.y - rear.y))
    }
    /// layerGpuAssembly.ts bindLayerAttachments (aa341cc52): its host's body key, bound per vertex of the
    /// host, is taken again at the anchor and a pixel across (the samples' vertices 0, 1), as chest weights are.
    mutating func carryBodyTurn(_ keyforms: RigTurnKeyforms.Keyforms?, host: Source?, leg: RigBodyTurnKeyforms.StandingLeg?) {
        guard let host else { return }
        binding.carryBodyTurn(RigBodyTurnKeyforms.bind(keyforms,part: .init(host),rest: anchorPoints,leg: leg))
    }
    /// ...and its host's column in a standing figure's turn, which it copied per vertex of the host (bindAttachmentRide).
    mutating func carryColumn(_ limbs: RigAttachmentBindings.Limbs, host: Source?, leg: RigBodyTurnKeyforms.StandingLeg?) {
        guard let host, binding.input.figureColumn != nil else { return }
        binding.carryColumn(limbs.column(rest: anchorPoints,host: host.id,leg: leg))
    }
    /// The anchor and a pixel across, as the host's per-vertex bindings are taken again there (vertices 0, 1).
    private var anchorPoints: [SIMD2<Float>] { [.init(Float(x),Float(y)),.init(Float(x + 1),Float(y))] }
    /// The tangent (or the hair under it) carries rotation only. Scale/shear from a deforming surface do not resize art.
    public func transform(frame: RigSecondaryDeformation.Frame, host: Host) throws -> [Float] {
        guard host.source.id == hostID else { throw FigureError.invalid(String(localized: "rigAsset.error.attachmentHostID", defaultValue: "附着宿主身份不匹配")) }
        let origin: SIMD2<Double>, tangent: SIMD2<Double>
        if let samples = meshSamples {
            guard let hostMesh = host.mesh else { throw FigureError.invalid(String(localized: "rigAsset.error.attachmentHostMesh", defaultValue: "附着宿主网格已失效")) }
            origin = try hostMesh.sample(samples[0]); tangent = try hostMesh.sample(samples[1])
        } else {
            // Source JS shares pose-correction objects with its host. Read the live Swift value
            // so analytic fallback observes the same per-frame weights. Chest samples stay fixed.
            let binding = try host.binding.attachmentSampling(chestWeights: binding.input.chestWeights,bodyTurnKeyform: binding.input.bodyTurnKeyform,figureColumn: binding.input.figureColumn)
            let p = SIMD2(x,y), q = SIMD2(x + 1,y)
            origin = RigSecondaryDeformation.deform(p,rest: p,vertex: 0,binding: binding,frame: frame)
            tangent = RigSecondaryDeformation.deform(q,rest: q,vertex: 1,binding: binding,frame: frame)
        }
        let dx = tangent.x - origin.x, dy = tangent.y - origin.y, length = hypot(dx,dy)
        var cosine = length > 1e-6 ? dx / length : 1, sine = length > 1e-6 ? dy / length : 0
        if let patch, let hostMesh = host.mesh { (cosine,sine) = RigAttachmentMesh.turn(try patch.map { (SIMD2($0.x,$0.y),try hostMesh.sample($0)) }) }
        let result: [Float] = [Float(cosine),Float(sine),0,Float(-sine),Float(cosine),0,Float(origin.x - cosine * x + sine * y),Float(origin.y - sine * x - cosine * y),1]
        guard result.allSatisfy(\.isFinite) else { throw FigureError.invalid(String(localized: "rigAsset.error.attachmentTransform", defaultValue: "附着变换不是有限数值")) }; return result
    }
    /// leanAnime25DAttachment (layerAttachment.ts:474): a standing figure leaning toward the viewer or away shows what it
    /// carries nearer or further. Placed by a point of its host and drawn rigid, it takes its host's size there (as its
    /// host's kind takes the lean), about that point. For its transform once everything else (its swing, its bend) is done.
    public func lean(_ m: inout [Float], frame: RigSecondaryDeformation.Frame) {
        guard let pitch = frame.figure?.pitch, pitch.active, let kind = binding.input.figurePitch else { return }
        let scale = pitch.carry(kind,x,y).scale
        let atX = Double(m[0]) * x + Double(m[3]) * y + Double(m[6]), atY = Double(m[1]) * x + Double(m[4]) * y + Double(m[7])
        m[0] = Float(Double(m[0]) * scale); m[1] = Float(Double(m[1]) * scale)
        m[3] = Float(Double(m[3]) * scale); m[4] = Float(Double(m[4]) * scale)
        m[6] = Float(atX - (Double(m[0]) * x + Double(m[3]) * y))
        m[7] = Float(atY - (Double(m[1]) * x + Double(m[4]) * y))
    }
}

public struct RigNeckwearBridge: Sendable {
    public private(set) var upper, lower: RigLayerAttachment
    public let weights: [Float], rest: [SIMD2<Float>]
    public private(set) var upperMatrix = [Float](repeating: 0,count: 9), lowerMatrix = [Float](repeating: 0,count: 9)
    public internal(set) var output: [SIMD2<Float>]
    mutating func carryBodyTurn(_ keyforms: RigTurnKeyforms.Keyforms?, hosts: [Int:RigLayerAttachment.Source], leg: RigBodyTurnKeyforms.StandingLeg?) {
        upper.carryBodyTurn(keyforms,host: hosts[upper.hostID],leg: leg); lower.carryBodyTurn(keyforms,host: hosts[lower.hostID],leg: leg)
    }
    mutating func carryColumn(_ limbs: RigAttachmentBindings.Limbs, hosts: [Int:RigLayerAttachment.Source], leg: RigBodyTurnKeyforms.StandingLeg?) {
        upper.carryColumn(limbs,host: hosts[upper.hostID],leg: leg); lower.carryColumn(limbs,host: hosts[lower.hostID],leg: leg)
    }
    public static func bind(source: RigLayerAttachment.Source, hosts: [RigLayerAttachment.Host], anchors: RigLayerAttachment.Anchors, chestWeights: RigChestPhysics.WeightField?, canvasWidth: Double, rest: [SIMD2<Float>], readPixels: @escaping RigLayerAttachment.ReadPixels) throws -> Self? {
        guard source.valid, anchors.neckTop.isFinite, anchors.neckBottom.isFinite, rest.allSatisfy({ $0.x.isFinite && $0.y.isFinite }) else { throw FigureError.invalid(String(localized: "rigAsset.error.neckwearBridge", defaultValue: "颈饰桥接几何无效")) }
        // One that follows what it is worn on rides that, not the neck and the body both.
        guard source.role == "neckwear", source.mount == nil, source.y < anchors.neckBottom, source.y + source.h > anchors.neckBottom else { return nil }
        let samples = RigLayerAttachment.footprint(source,RigLayerAttachment.image(source,readPixels))
        let upperPoints = samples.filter { $0.y < anchors.neckBottom }, lowerPoints = samples.filter { $0.y >= anchors.neckBottom }
        guard upperPoints.count >= 8, lowerPoints.count >= 8 else { return nil }
        func bind(_ points: [RigLayerAttachment.Footprint], role: String) throws -> RigLayerAttachment? {
            let candidates = hosts.filter { $0.source.role == role }
            guard candidates.count == 1, let pixels = RigLayerAttachment.image(candidates[0].source,readPixels) else { return nil }
            let contact = points.filter { RigLayerAttachment.coverage([$0],source: candidates[0].source,image: pixels) >= 0.8 }
            guard contact.count >= 8, Double(contact.count) >= Double(points.count) * 0.25, let p = RigLayerAttachment.centroid(contact) else { return nil }
            var root = source; root.x = p.x - 0.5; root.y = p.y - 0.5; root.w = 1; root.h = 1
            return try RigLayerAttachment.bind(source: root,hosts: candidates,anchors: anchors,chestWeights: chestWeights,canvasWidth: canvasWidth)
        }
        guard let upper = try bind(upperPoints,role: "neck"), let lower = try bind(lowerPoints,role: "topwear") else { return nil }
        let span = max(1,min(source.h * 0.35,(anchors.neckBottom - anchors.neckTop) * 0.5))
        let weights = rest.map { p -> Float in let t = max(0,min(1,(Double(p.y) - (anchors.neckBottom - span / 2)) / span)); return Float(t * t * (3 - 2 * t)) }
        return .init(upper: upper,lower: lower,weights: weights,rest: rest,output: rest)
    }
    /// A keyed bridge (`turn`) goes by its own key; its upper share rides the neck's carry with the
    /// neck's own key at the anchor taken off, as an attachment does.
    @discardableResult public mutating func deform(frame: RigSecondaryDeformation.Frame, hosts: [Int:RigLayerAttachment.Host], turn: RigTurnKeyforms.AttachmentTurn? = nil) throws -> Bool {
        guard let upperHost = hosts[upper.hostID], let lowerHost = hosts[lower.hostID] else { throw FigureError.invalid(String(localized: "rigAsset.error.neckwearHost", defaultValue: "颈饰宿主已失效")) }
        var a = try upper.transform(frame: frame,host: upperHost), b = try lower.transform(frame: frame,host: lowerHost)
        // Each end at its host's size where it is worn, as a standing figure's lean shows it (layerAttachment.ts:213).
        upper.lean(&a,frame: frame); lower.lean(&b,frame: frame)
        let amount = frame.headTurn?.amount ?? 0, nod = frame.headTurn?.nodAmount ?? 0
        let neckKey = turn.map { RigTurnKeyforms.hostKeyMove($0,amount: amount,nod: nod) }
        var next = output, changed = false
        for i in weights.indices {
            let x = Double(rest[i].x), y = Double(rest[i].y), w = Double(weights[i])
            var keyed = SIMD2<Double>.zero, upperRest = SIMD2(x,y)
            if let turn, let neckKey {
                keyed = RigTurnKeyforms.offset(turn.own,vertex: i,amount: amount,nod: nod)
                upperRest = RigTurnKeyforms.undoHostKey(turn,neckKey,x: x,y: y)
            }
            func point(_ m: [Float], _ x: Double, _ y: Double) -> SIMD2<Double> { SIMD2(Double(m[0]) * x + Double(m[3]) * y + Double(m[6]),Double(m[1]) * x + Double(m[4]) * y + Double(m[7])) }
            let p = point(a,upperRest.x,upperRest.y) * (1 - w) + point(b,x,y) * w + keyed, value = SIMD2(Float(p.x),Float(p.y))
            guard value.x.isFinite, value.y.isFinite else { throw FigureError.invalid(String(localized: "rigAsset.error.neckwearVertices", defaultValue: "颈饰顶点不是有限数值")) }
            if next[i] != value { changed = true; next[i] = value }
        }
        upperMatrix = a; lowerMatrix = b; output = next; return changed
    }
}
