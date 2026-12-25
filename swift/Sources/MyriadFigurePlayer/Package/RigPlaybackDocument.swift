import Foundation

/// Complete runtime fields of a figure package of version 7, 8, 9 or 10, read in version 8's form (RigPackageFormat;
/// version 9's and 10's is the same, its pieces played as docs/format.md §5.14.5 says, RigPieces),
/// preserving the original JSON, in the version it is written in, for export.
/// The preview reader remains compatible with partial preview documents; animation requires this reader.
public struct RigPlaybackDocument: Sendable {
    public struct Size: Decodable, Sendable { public let width, height: Double }
    public struct Anchors: Decodable, Sendable {
        public let face, mouth: RigFacialAnchor
        public let neckPivot, bodyPivot: RigBodyAnchors.Point
        public let neckTop, neckBottom, faceScale: Double
        public let eyeL, eyeR: RigEyeAnchor?
        public var groundY: Double? = nil
        public var skeleton: RigSkeletonPlayback? = nil
    }
    public struct Layer: Decodable, Sendable {
        public let name: String
        public var synthetic: Bool? = nil
        public private(set) var role, group: String
        public let z: Double?, depth: Double, phys, fade, side: String?
        public let x, y, w, h: Double, atlas: RigCollarMotion.AtlasRect, strands: [RigHairPhysics.Strand]
        /// The tails a layer of rear hair is tied in, which a turn of her head bends besides (docs/format.md §5.3.8, RigHairTails).
        public internal(set) var tails: [Tail]? = nil
        /// partSplit.ts cutFrom (340aaf38e): a hanging piece cut out at load from the layer named here; never read from a package.
        public internal(set) var cutFrom: String? = nil
        /// What a piece worn or held is worn on (docs/format.md §5.3.7, RigLayerMount): read as it came, kept by a piece cut
        /// out of it.
        public internal(set) var mount: RigLayerMount.Raw? = nil
        /// The package's layer this one is drawn for (packageLayerOf): a half of a pair's, a cut piece's host's; nil for itself.
        public internal(set) var drawnFor: String? = nil
        /// For a half of a pair drawn in one layer: how wide the whole is.
        public internal(set) var wholeWidth: Double? = nil
        /// From version 9: the piece it is of (`piece`, docs/format.md §5.14.2); nil, its role's class. Not read in versions 7
        /// and 8, which carry it apart; anything but a string is none.
        public internal(set) var piece: String? = nil
        /// The piece whose own turn key it takes, where its piece follows its own key (ownPieceKey, §5.14.5); set at load
        /// (RigPieces.play), never read from a package.
        public internal(set) var ownKey: String? = nil
        /// `piece` as it came, read as `piece` from version 9 on only.
        var pieceAsCame: RigLayerMount.Raw? = nil
        /// A gesture arm's own (`armVariant`, docs/format.md §5.3.5): the gesture it draws and how it lifts; one that
        /// cannot be read is none.
        public internal(set) var armVariant: RigGestureArms.Variant.Raw? = nil
        private enum CodingKeys: String, CodingKey { case name, synthetic, role, group, z, depth, phys, fade, side, x, y, w, h, atlas, strands, tails, mount, pieceAsCame = "piece", armVariant }
        /// What it is worn on, as the player reads it (layerMount.ts).
        public var layerMount: RigLayerMount? { RigLayerMount.of(role: role,fade: fade,phys: phys,mount: mount?.value) }
        /// The name of the package's layer it is drawn for.
        public var packageName: String { drawnFor ?? name }
        public var feature: RigFeatureLayer { .init(role: role,fade: fade,side: side,x: x,y: y,w: w,h: h,name: name) }
        public var meshSource: RigLayerMesh.Source { .init(role: role,group: group,phys: phys,fade: fade,x: x,y: y,w: w,h: h,atlas: atlas,strands: strands,name: name,side: side,cutPiece: cutFrom == nil ? nil : true) }
        public var secondarySource: RigSecondaryDeformation.Source { .init(depth: depth,group: group,role: role,side: side,x: x,y: y,w: w,h: h) }
        public var baseRole: String { RigLayerSemantics.baseName(role: role) }
        public var renderKind: RigLayerSemantics.RenderKind { RigLayerSemantics.renderKind(name: name,role: role) }
        public var rigidAttachment: Bool { RigLayerSemantics.rigidAttachment(role: role,fade: fade,phys: phys) }
        fileprivate mutating func resolve() { let s = RigLayerSemantics.resolved(name: name,role: role,group: group); role = s.role; group = s.group }
        /// The same drawing over another box (crown occlusion's joint fringe).
        func spanning(x: Double, y: Double, w: Double, h: Double) -> Self {
            .init(name: name,synthetic: synthetic,role: role,group: group,z: z,depth: depth,phys: phys,fade: fade,side: side,x: x,y: y,w: w,h: h,atlas: atlas,strands: strands)
        }
        /// partSplit.ts splitHangingParts: a piece cut out of this layer, as an `objects` layer over it with no side,
        /// physics or fade, keeping the rest of this layer's fields.
        func cutPiece(name: String, z: Double, x: Double, y: Double, w: Double, h: Double, atlas: RigCollarMotion.AtlasRect) -> Self {
            var piece = Self(name: name,synthetic: synthetic,role: "objects",group: group,z: z,depth: depth,phys: nil,fade: nil,side: nil,x: x,y: y,w: w,h: h,atlas: atlas,strands: strands)
            piece.cutFrom = self.name; piece.mount = mount; piece.drawnFor = packageName; piece.piece = self.piece; piece.ownKey = ownKey; return piece
        }
        func earwearPart(side: String, start: Double, end: Double, fallbackZ: Double?) -> Self {
            var part = Self(name: name + "-" + side,synthetic: synthetic,role: role,group: group,z: z ?? fallbackZ,depth: depth,phys: phys,fade: fade,side: side,x: x + w * start,y: y,w: w * (end - start),h: h,
                            atlas: .init(x: atlas.x + atlas.w * start,y: atlas.y,w: atlas.w * (end - start),h: atlas.h),strands: strands)
            part.mount = mount; part.drawnFor = packageName; part.wholeWidth = w; part.piece = piece; part.ownKey = ownKey; return part
        }
    }
    /// types.ts Anime25DTail: hair tied in a tail, canvas pixels: where it is tied, where the middle of its end hangs, and how
    /// wide it is at its widest.
    public struct Tail: Codable, Sendable, Equatable {
        public let tie, tip: [Double], width: Double
        /// The most tails a layer has.
        static let most = 8
        /// The shortest and the narrowest a tail is, canvas pixels.
        static let least = 1.0
        var valid: Bool { hasSize && (tie + tip + [width]).allSatisfy { abs($0) <= 16_384 } }
        /// From its tie to its tip.
        var long: Double { let x = tip[0] - tie[0], y = tip[1] - tie[1]; return (x * x + y * y).squareRoot() }
        var hasSize: Bool { tie.count == 2 && tip.count == 2 && long >= Self.least && width >= Self.least }
    }
    /// types.ts Anime25DPart (upstream 318ecb73b): a part that moves on its own, as a rigger would give it a bone and a
    /// swing: where it hangs from, which bone carries it, how it moves and what it is made of. Canvas pixels.
    public struct Part: Codable, Sendable, Equatable {
        public enum Motion: String, Codable, Sendable { case rigid, sway, dangle, flutter }
        public let name: String
        /// The layer it is drawn in, or nil when none fits; `separate`: that layer is the part alone.
        public let layer: String?
        public let separate: Bool
        public let box: [Double], anchor: [Double]
        public let bone: String, motion: Motion, material: String
        /// 0 limp … 1 stiff; 0 very light … 1 heavy.
        public let stiffness, weight: Double
        /// The chains of joints it swings by, in place of those the player works out (docs/format.md §5.10, RigGivenChains).
        public let chains: [Chain]?
        /// Its joints from its root to its tip, each its x and y in canvas pixels.
        public struct Chain: Codable, Sendable, Equatable {
            public let joints: [[Double]]
            public init(joints: [[Double]]) { self.joints = joints }
            var valid: Bool {
                (2...RigGivenChains.maxJoints).contains(joints.count) && joints.allSatisfy { $0.count == 2 && $0.allSatisfy { abs($0) <= RigGivenChains.farthest } }
            }
        }
        public init(name: String, layer: String?, separate: Bool, box: [Double], anchor: [Double], bone: String, motion: Motion, material: String, stiffness: Double, weight: Double, chains: [Chain]? = nil) {
            self.name = name; self.layer = layer; self.separate = separate; self.box = box; self.anchor = anchor; self.bone = bone; self.motion = motion; self.material = material; self.stiffness = stiffness; self.weight = weight; self.chains = chains
        }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            name = try c.decode(String.self,forKey: .name); layer = try c.decodeIfPresent(String.self,forKey: .layer); separate = try c.decode(Bool.self,forKey: .separate)
            box = try c.decode([Double].self,forKey: .box); anchor = try c.decode([Double].self,forKey: .anchor)
            bone = try c.decode(String.self,forKey: .bone); motion = try c.decode(Motion.self,forKey: .motion); material = try c.decode(String.self,forKey: .material)
            stiffness = try c.decode(Double.self,forKey: .stiffness); weight = try c.decode(Double.self,forKey: .weight)
            // Left out, or chains: null is refused (format.md §2.6).
            chains = c.contains(.chains) ? try c.decode([Chain].self,forKey: .chains) : nil
        }
        public var valid: Bool {
            box.count == 4 && anchor.count == 2 && (box + anchor + [stiffness,weight]).allSatisfy(\.isFinite)
                && (chains.map { (1...RigGivenChains.maxChains).contains($0.count) && $0.allSatisfy(\.valid) } ?? true)
        }
    }
    /// types.ts Anime25DPartProfile: the parts the import's vision inventory named; `source` "none" when it found none or did not run.
    public struct PartProfile: Codable, Sendable, Equatable {
        public let version: Int, source: String, parts: [Part]
        public init(version: Int = 1, source: String, parts: [Part]) { self.version = version; self.source = source; self.parts = parts }
    }
    /// types.ts `figureStance` (80ceeb944): a full figure stands on its soles (the default) or floats with its legs hanging.
    public enum FigureStance: String, Codable, Sendable { case ground, float }
    private struct Raw: Decodable {
        public let pixelCanvas: Size, layers: [Layer], anchors: Anchors
        public let mouthProfile: RigMouthProfile, chestProfile: RigChestProfile, shellProfile: RigShellProfile
    }
    public let originalData: Data
    /// The version the package is written in; what an edit writes back into originalData is written in it.
    public let version: RigPackageFormat.Version
    /// The works the package credits (version 8's `credits`; version 7's `engine`, `engineUrl`, `license` and
    /// `copyright` as one credit, format.md §4.3).
    public let credits: [RigPackageFormat.Credit]
    /// The first credit's url, licence and copyright: version 7's `engineUrl`, `license` and `copyright` as stored.
    public var engineUrl: String? { credits.first?.url }
    public var license: String? { credits.first?.license }
    public var copyright: String? { credits.first?.copyright }
    public let pixelCanvas: Size, layers: [Layer], anchors: Anchors
    public let mouthProfile: RigMouthProfile, chestProfile: RigChestProfile, shellProfile: RigShellProfile
    /// The head's turn as keyed shapes per part; absent (documents before keyforms), the turn is computed.
    public let turnKeyforms: RigTurnKeyforms.Keyforms?
    /// A standing figure's body turn as keyed shapes per body part (aa341cc52); absent, the torso is a cylinder.
    public let bodyTurnKeyforms: RigTurnKeyforms.Keyforms?
    /// Its weight shift onto either leg as keyed shapes ('plus': onto the right of the picture, f15121dc1); used beside body keys.
    /// The parts that move on their own, as the import's vision inventory named them; absent before it ran (318ecb73b).
    public let partProfile: PartProfile?
    /// From version 9, its table of its pieces as the player reads it (`pieces`, §5.14.3); nil in versions 7 and 8 and for one
    /// that does not read.
    public let pieces: [RigPieces.Piece]?
    /// Version 10's `drawing` (§5.15): layers that change places as her head turns, layers cut to others, and her own eyes and mouth; nil without.
    let drawing: RigDrawing?
    /// A full figure floats with its legs hanging (figureFloat.ts) when "float"; any other value stands it (FigureBody.of).
    public let figureStance: FigureStance?
    public var torsoProfile: RigTorsoProfile { shellProfile.torso! }
    public init(data: Data) throws {
        // Reuse the existing import boundary for version, canvas, layer/atlas size and resource limits.
        let preview = try RigPreviewDocument(data: data), current = preview.currentData
        let raw = try JSONDecoder().decode(Raw.self,from: current), a = raw.anchors
        guard raw.shellProfile.torso != nil, raw.shellProfile.hair.hairlinePin.mode != nil else { throw FigureError.invalid(String(localized: "rigAsset.error.playbackTorsoHairline", defaultValue: "完整播放数据缺少躯干或发根模式")) }
        // Match source's optional-but-not-null yawFollowScale contract at the full runtime boundary.
        let json = try JSONDecoder().decode(JSONValue.self,from: current)
        if case .object(let torso) = json["shellProfile"]["torso"], torso["yawFollowScale"] == .null { throw FigureError.invalid(String(localized: "rigAsset.error.torsoFollowNull", defaultValue: "躯干跟随值不能为 null")) }
        // So with neckDepth (types.ts:623): the decoder would read null as absent, a neck on the front.
        if case .object(let torso) = json["shellProfile"]["torso"], torso["neckDepth"] == .null { throw FigureError.invalid(String(localized: "rigAsset.error.torsoNeckNull", defaultValue: "躯干颈部深度不能为 null")) }
        // Present means valid keys: null or a malformed lattice refuses the document, as the source does.
        turnKeyforms = try json.object["turnKeyforms"].map(RigTurnKeyforms.decode)
        bodyTurnKeyforms = try json.object["bodyTurnKeyforms"].map(RigTurnKeyforms.decode)
        // Present means well formed: the runtime indexes boxes and anchors without checking them again.
        if let raw = json.object["partProfile"] {
            guard let profile = try? JSONDecoder().decode(PartProfile.self,from: JSONEncoder().encode(raw)), profile.parts.allSatisfy(\.valid) else { throw FigureError.invalid(String(localized: "rigAsset.error.partProfile", defaultValue: "部件档案无效")) }
            partProfile = profile
        } else { partProfile = nil }
        figureStance = json.object["figureStance"]?.string == "float" ? .float : json.object["figureStance"] == nil ? nil : .ground
        let points = [a.face.x0,a.face.x1,a.face.y0,a.face.y1,a.face.cx,a.face.cy,a.mouth.x0,a.mouth.x1,a.mouth.y0,a.mouth.y1,a.mouth.cx,a.mouth.cy,a.neckPivot.x,a.neckPivot.y,a.bodyPivot.x,a.bodyPivot.y,a.neckTop,a.neckBottom,a.faceScale]
        guard a.skeleton?.valid ?? true, a.groundY.map(\.isFinite) ?? true, points.allSatisfy(\.isFinite), a.faceScale > 0, a.face.x1 > a.face.x0, a.face.y1 > a.face.y0,
              // (A mouth drawn as a line has its edges in one place: `isBox`.)
              a.mouth.x1 >= a.mouth.x0, a.mouth.y1 >= a.mouth.y0,
              [a.eyeL,a.eyeR].compactMap({ $0 }).allSatisfy({ [$0.x0,$0.x1,$0.y0,$0.y1,$0.icx,$0.icy,$0.closeY].allSatisfy(\.isFinite) }) else { throw FigureError.invalid(String(localized: "rigAsset.error.playbackAnchors", defaultValue: "完整播放锚点无效")) }
        for l in raw.layers {
            guard l.depth.isFinite, l.z.map(\.isFinite) ?? true, l.phys == nil || l.phys == "hair", l.strands.count <= 512,
                  l.strands.allSatisfy({ [$0.x,$0.rootY,$0.tipY].allSatisfy(\.isFinite) }) else { throw FigureError.invalid(String(localized: "rigAsset.error.layerDepthPhysics", defaultValue: "图层深度、物理标记或发束无效")) }
        }
        // Left out, or tails: null is refused (format.md §2.6), which the decoder would read as absent.
        guard raw.layers.allSatisfy({ $0.tails.map { (1...Tail.most).contains($0.count) && $0.allSatisfy(\.valid) } ?? true }),
              json["layers"].array.allSatisfy({ $0.object["tails"] != .null }) else { throw FigureError.invalid(String(localized: "rigAsset.error.hairTails", defaultValue: "头发的扎束无效")) }
        // Present means one the player draws by: null or one that names what is not there refuses the document (isDrawing).
        if preview.version == .v10, let said = json.object["drawing"] {
            guard let read = RigDrawing(said,layers: raw.layers.map { ($0.name,$0.role,$0.fade,$0.side) }) else { throw FigureError.invalid(String(localized: "rigAsset.error.drawing", defaultValue: "绘制顺序或裁剪无效")) }
            drawing = read
        } else { drawing = nil }
        originalData = data; version = preview.version; credits = RigPackageFormat.credits(json)
        pixelCanvas = raw.pixelCanvas; anchors = a; mouthProfile = raw.mouthProfile; chestProfile = raw.chestProfile; shellProfile = raw.shellProfile
        // Pieces are version 9's and 10's (§5.14): 7 and 8 carry such fields under other names, unread. Then her pieces as the
        // player plays them (§5.14.5), each layer's role resolved first.
        let nine = preview.version.rawValue >= RigPackageFormat.Version.v9.rawValue
        pieces = nine ? RigPieces.table(json.object["pieces"]) : nil
        layers = RigPieces.play(raw.layers.map { var layer = $0; layer.resolve(); layer.piece = nine ? layer.pieceAsCame?.value : nil; return layer },table: pieces)
    }
    public var features: [RigFeatureLayer] { layers.map(\.feature) }
    public var physicalConfiguration: RigPhysicalMotion.Configuration {
        .init(face: anchors.face,mouth: anchors.mouth,faceScale: anchors.faceScale,neckPivot: anchors.neckPivot,bodyPivot: anchors.bodyPivot,mouthProfile: mouthProfile,chestProfile: chestProfile,topwearDepth: layers.first { $0.role == "topwear" }?.depth ?? 0.9)
    }
    public var visibleConfiguration: RigVisibleMotion.Configuration {
        .init(face: anchors.face,mouth: anchors.mouth,eyeL: anchors.eyeL,eyeR: anchors.eyeR,faceScale: anchors.faceScale,mouthProfile: mouthProfile,layers: features)
    }
    public func meshInput(layer index: Int, extraGridX: [Double]? = nil, extraGridY: [Double]? = nil) throws -> RigLayerMesh.Input {
        guard layers.indices.contains(index) else { throw FigureError.invalid(String(localized: "rigAsset.error.layerIndex", defaultValue: "图层索引无效")) }
        let l = layers[index], f = anchors.face
        return .init(source: l.meshSource,canvasWidth: pixelCanvas.width,face: .init(cx: f.cx,x0: f.x0,x1: f.x1,y0: f.y0,y1: f.y1),layerZ: l.z ?? Double(index),extraGridX: extraGridX,extraGridY: extraGridY,faceShell: shellProfile.enabled && shellProfile.blend > 0 ? shellProfile : nil,figure: RigFigureSkeleton.rest(anchors) != nil,hairKeyed: RigTurnKeyforms.turnsAndNodsByKey(turnKeyforms,.init(l)))
    }
    public func deformationPolicy(layer index: Int, mesh: RigLayerMesh, collarContact: Bool) throws -> RigLayerDeformationPolicy {
        guard layers.indices.contains(index) else { throw FigureError.invalid(String(localized: "rigAsset.error.layerIndex", defaultValue: "图层索引无效")) }
        let l = layers[index], shell = shellProfile.enabled && shellProfile.blend > 0
        let standing = RigStanding.bind(baseRole: l.baseRole,layer: l,anchors: anchors) != nil
        return .init(.init(baseRole: l.baseRole,fade: l.fade,hairPhysics: l.phys == "hair",hasBangWeights: mesh.bangWeights != nil,hasFrontHairParallax: mesh.frontHairParallaxScale != nil,hasCollarContact: collarContact,
            shellDeformation: RigShellMode.forLayer(group: l.group,role: l.role) != nil && shell,
            torsoShellDeformation: RigTorso.mode(group: l.group,role: l.role) != nil && shell && torsoProfile.enabled && torsoProfile.blend > 0,rigidAttachment: !standing && l.rigidAttachment,standing: standing))
    }
    /// player.ts applyPackage's initial secondary frame; no fixture-derived geometry is required.
    public func secondaryFrame(driver: RigDriver = .init(), highCollar: Bool) -> RigSecondaryDeformation.Frame {
        let a = anchors, c = chestProfile, field = RigChestPhysics.spatialField(c)
        let top = min(a.neckBottom - 1,max(a.neckTop,a.face.y1 + a.faceScale * 5))
        return .init(expression: driver.secondaryMotionInput,faceScale: a.faceScale,headAngleY: 0,headRotationCosine: 1,headRotationSine: 0,
            headRoll: 0,hairDrapeLength: (a.face.y1 - a.face.y0) * 1.5,bodyPivotY: a.bodyPivot.y,bodyBendHeight: max(1,a.bodyPivot.y - a.neckBottom),
            bodyRotationCosine: 1,bodyRotationSine: 0,neckPivotX: a.neckPivot.x,neckPivotY: a.neckPivot.y,neckBottom: a.neckBottom,neckFollowTop: top,neckFollowSpan: max(1,a.neckBottom - top),faceCenterY: a.face.cy,
            bodyBreathOffset: 0,headBreathOffset: 0,specialHeadOffset: 0,highCollar: highCollar,breath: 0,armAngleL: 0,armAngleR: 0,armDrapeL: 0,armDrapeR: 0,
            chestCenterX: c.centerX,chestRegionCenterY: c.centerY,chestMotionCenterY: c.centerY,chestRadiusY: c.radiusY,inverseChestRadiusX: 1 / c.radiusX,inverseChestRadiusY: 1 / c.radiusY,chestOffsetX: 0,chestOffsetY: 0,chestStretch: nil,chestField: field,chestVolumeScale: 1,
            shellProfile: shellProfile,shellBlend: 0,shellActivation: 0,shellRotation: .init(angleX: 0,angleY: 0),torsoProfile: torsoProfile,torsoChestShape: RigTorso.ChestShape.resolve(c,field: field),torsoShellBlend: 0,torsoNeckOffsetX: 0,torsoShellRotation: .init(yaw: 0))
    }
}
extension RigPreviewAsset {
    /// Reads the preserved full payload rather than promoting preview defaults to animation data.
    public func runtimeDocument() throws -> RigPlaybackDocument { try .init(data: playbackData) }
}
