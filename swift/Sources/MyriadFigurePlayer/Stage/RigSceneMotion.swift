import Foundation

/// The complete CPU scene update in player.ts:1216/1420, before GPU upload.
/// Keep this value across attention changes. A new asset replaces geometry, not physical history.
public struct RigSceneMotion: Sendable {
    public struct Layer: Sendable {
        public let id: Int, positions: [SIMD2<Float>], transform: [Float], opacity: Double
        public let geometryChanged: Bool
        /// The keyed multiply colour this frame (r, g, b); white without one.
        public var multiply: SIMD3<Float> = .one
        /// 1 while it is seen from behind the face, 0 otherwise: the face hides what of it they share; past the face it is
        /// drawn in its own place, whole. (Any other but 0, as an older pose may have, is drawn as 1.)
        public var behindFace = 0.0
    }
    public struct Frame: Sendable {
        public internal(set) var layers: [Layer]
        public let collar: RigCollarMotion.Clip?, visible: Set<Int>, evaluated: Set<Int>
        public let deformationChanges: Int, presentation: RigVisibleMotion.Sample
        public var work: RigPerformanceSample? = nil
        public var bodyLift: RigBodyLift? = nil
        public var mouthTexture: RigMouthTextureSnapshot? = nil
        public var thinkingSticker: RigThinkingSticker.Sample? = nil
        public let bodyPivot: SIMD2<Double>, bodyBendHeight: Double, bodyRoll: Double
        /// The layer ids in the order to draw them: a standing figure's freer leg over the other (legOrder.ts drawOrder,
        /// player.ts:652, 49af12386). Nil draws them as bound.
        public var order: [Int]? = nil
        /// How far each of the package's switches has moved its layers from their place in `order`, 0…1 (docs/format.md
        /// §5.15.1); empty for a package without any, and then none is moved.
        public var switched: [Double] = []
        /// How much of her brows shows through her front hair this frame (faceFrames.ts browOverHairShown), 0 at rest.
        public var browsOverHair = 0.0
        /// Her jewellery's glints showing now, each drawn right after its piece (accessoryGlint.ts).
        public var glints: [RigAccessoryGlint.Draw] = []
        /// Her modelled gesture arms to draw over her this frame (`drawModelled`), each side's leaving one under its own;
        /// and the gesture layers they leave her body bare in, each drawn in its host's place with a picture of its own.
        var arms: [Arm3D.Draw] = []
        var follows: [Arm3D.Follow] = []
        /// Her layers a cloth is lifted off with a modelled arm, each drawn in its place without it (`Arm3D.Arms.worn`).
        var worn: [Arm3D.Own] = []
        /// Every picture her modelled arms are drawn with while she wears them, drawn this frame or not
        /// (`Arm3D.Arms.pictures`): what her renderer keeps uploaded.
        var armPictures: Set<UInt64> = []
        /// A pose's clock and tears (`RigSceneMotion.frame(of:)`), in place of its presentation's.
        var posed: (time: Double, eyeCry: Double)? = nil
        /// Her clock as it was drawn, and how hard she cries (the render frame's `time`, `eyeCry`).
        var time: Double { posed?.time ?? presentation.frame.mouth.time }
        var eyeCry: Double { posed?.eyeCry ?? presentation.frame.mouth.expression.eyeCry }
    }
    public private(set) var bindings: RigSceneBindings, physics: RigPhysicalMotion, secondary: RigSecondaryDeformation.Frame
    public private(set) var presentation: RigVisibleMotion, changes = RigDeformationCache.Changes(), collar: RigCollarMotion.Clip?
    public private(set) var positions: [Int:[SIMD2<Float>]], transforms: [Int:[Float]]
    /// layer.frameMultiply: set once a keyed multiply colour is reached, kept until the next binding.
    public private(set) var multiplies: [Int:SIMD3<Float>] = [:]
    public var document: RigPlaybackDocument { bindings.geometry.artwork.document }
    /// motionComposer.ts setFigure (aa341cc52): how much head turn a directed torso turn adds.
    /// Whether she leans in depth (a standing figure, figurePitch): a host's pose inertia carries her `bodyPitch` then
    /// (`RigPoseInertia.step(leans:)`, stage.ts:769 `Boolean(figure?.pitch)`), and lets it go on a bust.
    public var leans: Bool { secondary.figure?.pitch != nil }
    /// The most `bodyLift` she takes, either way (`RigBodyLift.limit`).
    public var bodyLiftLimit: Double {
        let c = physics.configuration
        return RigBodyLift.limit(faceHeight: c.face.y1 - c.face.y0,neckBottom: secondary.neckBottom,bodyPivotY: c.bodyPivot.y)
    }
    public var headRidesBody: Double { RigBodyTurnKeyforms.headRidesBody(share: RigBodyTurnKeyforms.bodyKeyShare(document),headKeyed: document.turnKeyforms != nil) }
    public private(set) var outfit: RigMotionEnvelope.Outfit?
    public var profile: RigMotionEnvelope.Profile { Self.profile(bindings,outfit: outfit) }
    private(set) var continuousMouth: RigContinuousMouth?
    public private(set) var standing: RigStanding?
    /// A package just taken in place of another (`bind`): her hair and what hangs from her, made anew, are left to hang
    /// still from where her next step finds them (bodyFrames.ts `hangsStill`), once.
    private(set) var hangsStill = false
    /// Whether a frame of this package has been presented yet. (Beside the other, where it takes no room of its own: each of
    /// her copies is on the stack, StackTests.)
    private var shown = false
    /// Which of a standing figure's legs draws over the other; rebuilt with the layers, as upstream keys it by them.
    public private(set) var legOrder: RigLegOrder?
    private(set) var brows = RigBrowsOverHair()
    /// How far the package's switches have moved its layers.
    private(set) var switches = RigDrawSwitches()
    /// Her jewellery catching the light now and then (accessoryGlint.ts), for the outfit taken.
    public private(set) var glints = RigAccessoryGlint.Glints(found: [],faceWidth: 0)
    /// Her drawn gesture arms, raised as her driver asks (armVariantPresenter.ts): those of the sides not modelled, and
    /// what a modelled one has no model of.
    public private(set) var gestures: RigGestureArms
    /// The sides whose gesture arms carry a 3D model, played as it (`Anime25DArmVariants`, Arm3D.Arms).
    private(set) var modelled: Arm3D.Arms
    /// Whose poses she gives and draws (`figureKey`).
    let poseKey: RigFigureKey
    /// What each side ([L, R]) shows or is raising now, modelled or drawn, as of the last frame presented: what her body
    /// answers (`RigGestureCarry`; stage.rs `raised`).
    public var raisedGestures: [String?] {
        zip(modelled.raised,gestures.raised).map { $0 ?? $1 }
    }
    /// What each side ([L, R]) shows or is raising now of the gestures raised flat, not modelled (stage.rs `raised_drawn`).
    public var raisedDrawnGestures: [String?] { gestures.raised }
    private static let identity: [Float] = [1,0,0,0,1,0,0,0,1]
    private static func profile(_ b: RigSceneBindings, outfit: RigMotionEnvelope.Outfit?) -> RigMotionEnvelope.Profile {
        RigMotionEnvelope.derive(roles: b.geometry.artwork.document.layers.map(\.role),outfit: outfit,hands: .init(linked: b.geometry.armsLinked,touchingHead: b.geometry.handTouchesHead),keyedTurn: b.geometry.artwork.document.turnKeyforms != nil)
    }
    private static func softLayers(_ b: RigSceneBindings) -> [RigSoftBodyMotion.Layer] {
        zip(b.geometry.layers,b.layers).map { .init(rest: $0.0.rest,binding: $0.1.local.secondary) }
    }
    // What `init` makes her of, each part a function of its own: its stack copies, large in unoptimized code, are gone
    // before her arms are bound.
    private static func figureBody(_ doc: RigPlaybackDocument) -> RigFigureBody? {
        let lean = doc.shellProfile.torso.map { RigFigureBody.Lean(anchors: doc.anchors,torso: $0,chestY: doc.chestProfile.centerY) }
        return RigFigureBody(anchors: doc.anchors,parts: doc.partProfile,stance: doc.figureStance,canvas: .init(layers: doc.layers.map { ($0.x,$0.y,$0.w,$0.h) },width: doc.pixelCanvas.width),lean: lean)
    }
    private static func legOrder(_ bindings: RigSceneBindings) -> RigLegOrder? {
        RigLegOrder(zip(bindings.geometry.layers,bindings.surfaces.attachments.entries).map { g,entry in
            var side = g.entry.source.side
            if case .leg(let leg)? = bindings.hosts[g.id]?.binding.input.standing { side = leg.side }
            return .init(name: g.entry.source.name,role: g.entry.source.role,side: side,hostName: entry.attachment?.hostName,rides: entry.rides) })
    }
    private static func glints(_ bindings: RigSceneBindings) -> RigAccessoryGlint.Glints {
        let artwork = bindings.geometry.artwork, face = artwork.document.anchors.face
        return .init(found: bindings.geometry.layers.compactMap { g in
            let s = g.entry.source
            guard RigAccessoryGlint.roles.contains(s.role), !g.entry.cut else { return nil }
            let spots = RigAccessoryGlint.spots(role: s.role,rect: (s.x,s.y,s.w,s.h),image: artwork.images[g.id])
            return spots.isEmpty ? nil : (g.id,s.name,g.rest,g.indices,spots)
        },faceWidth: face.x1 - face.x0)
    }
    /// Her body's frame before her physics has it.
    private static func frameAtRest(_ bindings: RigSceneBindings, outfit: RigMotionEnvelope.Outfit?, standing: RigStanding.Frame?, figure: RigFigureBody?) -> RigSecondaryDeformation.Frame {
        let doc = bindings.geometry.artwork.document
        var frame = doc.secondaryFrame(highCollar: profile(bindings,outfit: outfit).highCollar)
        frame.standing = standing
        frame.figure = figure
        // A figure's trunk turns deep while its neck stays near the axis (figureShellProfile, bodyBinding.ts:81).
        if figure != nil { frame.torsoProfile = RigTorso.figureProfile(frame.torsoProfile) }
        frame.headTurn = bindings.makeHeadTurn()
        frame.keyedHead = doc.turnKeyforms != nil
        // The share of the torso's turn its body keys show; a standing figure turns by its legs' and shoes' keys only,
        // at the torso's whole turn (bodyFrames.ts, 1196e1684, 13e30083f, 8a73bdb5d).
        frame.bodyKeyShare = RigBodyTurnKeyforms.bodyKeyShare(doc)
        return frame
    }
    public init(bindings: RigSceneBindings, outfit: RigMotionEnvelope.Outfit? = nil) throws {
        // A side whose gesture arms carry a model plays them as it, taken from the atlas as the package gives it, her cloths
        // from it as her renderer uploads it (read only when one does). Bound out here, before the rest of her: binding them
        // goes deepest of all that makes her, and a debug build holds all of the other `init`'s temporaries while in it. Its
        // picture's foot is not followed by what swings on its own (`arm3DFootOf`).
        let atlas = bindings.geometry.artwork.atlas
        try self.init(bindings: bindings,outfit: outfit,modelled: try Arm3D.Arms.bind(geometry: bindings.geometry,swinging: bindings.swingingOnTheirOwn,atlas: { (try atlas.textureData(patches: []),try atlas.textureData(patches: bindings.texturePatches)) }))
    }
    private init(bindings: RigSceneBindings, outfit: RigMotionEnvelope.Outfit?, modelled: Arm3D.Arms) throws {
        self.bindings = bindings; self.outfit = outfit; self.modelled = modelled
        let doc = bindings.geometry.artwork.document
        // bodyFrames.ts:180/268 (e235667a5, 318ecb73b, 80ceeb944): a standing figure's bones; with them the figure sways
        // from its feet, hips and shoulders together, and its skirt trails as its material sets it.
        // The sway a figure has room for on its canvas (bodyFrames.ts:174, 8632852fd).
        // With its trunk's shell and chest it leans in depth and comes after a directed turn (FigureBody.of: figurePitchOf, FigureTurn).
        let figure = Self.figureBody(doc)
        standing = .init(anchors: doc.anchors,withLean: figure != nil,skirt: RigPartPhysics.skirtTuning(RigPartPhysics.movingPart(doc.partProfile,layer: "bottomwear")),shiftShare: figure?.hipShift)
        continuousMouth = try RigContinuousMouth.Setup.prepare(bindings.geometry.artwork).map { try RigContinuousMouth($0) }
        var frame = Self.frameAtRest(bindings,outfit: outfit,standing: standing?.frame,figure: figure)
        physics = try .init(configuration: doc.physicalConfiguration,frame: &frame,layers: Self.softLayers(bindings))
        secondary = frame; presentation = try .init(configuration: doc.visibleConfiguration,own: .init(doc)); collar = bindings.geometry.collar?.mesh
        // A leg or a shoe is on the leg it stands on (bindStanding): one its package gives no side, on the side it is drawn on.
        legOrder = Self.legOrder(bindings)
        let rests = Dictionary(uniqueKeysWithValues: bindings.geometry.layers.map { ($0.id,$0.rest) })
        positions = rests
        gestures = RigGestureArms(layers: doc.layers.enumerated().map { ($0.offset,$0.element,rests[$0.offset] ?? []) },canvasHeight: doc.pixelCanvas.height,modelled: modelled.gestures)
        transforms = Dictionary(uniqueKeysWithValues: bindings.layers.map { ($0.id,Self.identity) })
        poseKey = .init(geometry: bindings.geometry,arms: modelled.named,collar: (bindings.geometry.collar?.mesh.deformed.count ?? 0) * 2,mouth: continuousMouth != nil)
        // The highlights on each piece of jewellery drawn from the atlas, read off its pixels as bound (layerGpuBinding.ts):
        // a piece cut out of a layer it shared draws pixels of its own and does not glint.
        glints = Self.glints(bindings)
    }
    /// Compile the replacement first. If binding fails, the current outfit remains usable. What the web's stage keeps
    /// across a package taken in place of its own (stage.ts `commitSwap`) goes on as it was: her jaw, chest spring,
    /// breath and arms' swing and her head's volume (`RigPhysicalMotion.bind`), and her brows' show through her hair
    /// (faceFrames.ts `browShown`); the rest is the next package's, from rest.
    public mutating func bind(_ bindings: RigSceneBindings, outfit: RigMotionEnvelope.Outfit? = nil) throws {
        var next = try Self(bindings: bindings,outfit: outfit), physical = physics
        try physical.bind(configuration: next.document.physicalConfiguration,frame: &next.secondary,layers: Self.softLayers(bindings))
        // Nor does what else of hers is made anew start at rest, or as drawn, to be flung toward where the pose she is
        // taken in holds it (bodyFrames.ts `bind`, `moved`): her skirt and knees, her parts' sway, her hair and what hangs
        // from her start held there, still. Her first package (`init`) starts as ever.
        next.standing?.settleNext(); next.secondary.figure?.takeUnposed(); next.hangsStill = true
        next.physics = physical; next.changes = changes; next.brows = brows; self = next
    }
    /// The gestures each side ([L, R]) was drawn with (`armVariantGestures`).
    public var armGestures: [[String]] { zip(gestures.raisable,modelled.gestures).map { ($1 ?? []) + $0 } }
    /// Puts `side`'s hand where `aim` says (from its shoulder, in arm lengths), from wherever the arm is and whatever the
    /// driver asks; nil lets it follow the driver again (`aimArm`). Led a little each frame the hand is there at once;
    /// moved far at once the arm goes there. A hand drawn on the face goes with the face too, near where it was drawn on it.
    /// Only a modelled gesture arm can.
    public mutating func aimArm(_ side: RigArmChoreography.Side, _ aim: RigArmAim?) { modelled.aim(side == .left ? 0 : 1,aim) }
    /// The aim that holds `side`'s arm where its `gesture` holds it (as drawn, or its `held` off that), a place to start an aim from (`armGestureAim`); nil for
    /// a gesture it was not drawn with, or an arm not modelled.
    public func armGestureAim(_ side: RigArmChoreography.Side, gesture: String) -> RigArmAim? { modelled.aimOf(side == .left ? 0 : 1,gesture) }
    /// Workbench override; nil restores saved corrections without rebuilding physical history.
    public mutating func previewPoseCorrections(_ corrections: [RigPoseCorrection]?) throws {
        if let corrections { try RigPoseCorrection.validate(corrections) }
        let profile = document.shellProfile
        for i in bindings.layers.indices {
            let entry = bindings.surfaces.attachments.entries[i]
            guard entry.attachment == nil, entry.bridge == nil, !bindings.layers[i].policy.shaderGlobalTransform else { continue }
            let g = bindings.geometry.layers[i], mode = bindings.layers[i].local.secondary.input.shellMode
            let bound = RigPoseCorrection.bind(corrections ?? profile.poseCorrections,surface: mode,rest: g.rest,head: profile.head)
            bindings.layers[i].local.replacePoseCorrections(bound)
            bindings.layers[i].hair?.replacePoseCorrections(bound)
        }
    }
    /// bodyFrames.poseCorrectionGain: the share of a pose correction's push the head shows this frame.
    public var poseCorrectionGain: Double {
        Self.poseCorrectionGain(enabled: secondary.shellProfile.enabled,turning: secondary.headTurn?.silhouette != nil,activation: secondary.shellActivation,blend: secondary.shellBlend)
    }
    static func poseCorrectionGain(enabled: Bool, turning: Bool, activation: Double, blend: Double) -> Double {
        enabled ? RigShell.turnBlend(turning: turning,activation: activation,blend: blend) : 0
    }
    /// player.poseStage: a presented frame as correction picking reads it, on the layers previewPoseCorrections binds.
    public func poseStage(_ frame: Frame, atlas: RigTouchPicking.Atlas?, driver: RigPoseCorrection.Driver) -> RigPoseCorrectionStage.Source? {
        guard frame.layers.count == bindings.layers.count else { return nil }
        var layers: [RigPoseCorrectionStage.Layer] = []
        for i in bindings.layers.indices {
            let entry = bindings.surfaces.attachments.entries[i], g = bindings.geometry.layers[i], f = frame.layers[i]
            guard f.id == g.id else { return nil }
            guard entry.attachment == nil, entry.bridge == nil, !bindings.layers[i].policy.shaderGlobalTransform else { continue }
            layers.append(.init(rest: g.rest,deformed: f.positions,atlasUvs: g.atlasUvs,indices: g.indices,layerTransform: f.transform,frameOpacity: f.opacity,surface: bindings.layers[i].local.secondary.input.shellMode))
        }
        let stage = RigPoseCorrectionStage.Frame(bodyPivotX: frame.bodyPivot.x,bodyPivotY: frame.bodyPivot.y,bodyRotationCosine: cos(frame.bodyRoll),bodyRotationSine: sin(frame.bodyRoll),bodyBendHeight: frame.bodyBendHeight,bodyLift: frame.bodyLift)
        return .init(frame: stage,viewWidth: document.pixelCanvas.width,viewHeight: document.pixelCanvas.height,layers: layers,head: document.shellProfile.head,atlas: atlas,gain: poseCorrectionGain,driver: driver)
    }
    /// The fastest any lock of her hair swings against its roots now (`RigHairChain.swing`), in canvas
    /// heights per second, for native frame pacing.
    public var hairSwing: Double {
        var fastest = 0.0
        for layer in bindings.layers { for spring in layer.hair?.springs ?? [] { fastest = max(fastest,spring.chain.swing) } }
        let height = document.pixelCanvas.height
        return height > 0 ? fastest / height : 0
    }
    public mutating func step(_ input: RigPhysicalMotion.Input, elapsed: Double) throws {
        var next = self, hair = bindings.layers.compactMap(\.hair)
        // Its first step after a swap, before her hair steps (bodyFrames.ts `updateSprings`): with her physics, her locks
        // and what hangs from her hang still from where it finds them; without it they are drawn where her pose holds them
        // anyway, and are not left to wait for it.
        if next.hangsStill {
            next.hangsStill = false
            if input.driver.phys {
                for i in hair.indices { hair[i].hangStill() }
                next.bindings.surfaces.hangStill()
            }
        }
        try next.physics.step(input,elapsed: elapsed,frame: &next.secondary,hair: &hair,layers: Self.softLayers(bindings))
        // After her lean has come after what was asked (bodyFrames.ts:333): her hem trails her hips as far across and down as it has them.
        if next.standing != nil {
            let pitch = next.secondary.figure?.pitch
            next.secondary.standing = next.standing!.step(elapsed: elapsed,body: input.driver.body,physics: input.driver.phys,across: pitch?.hipsAcross ?? 0,down: pitch?.hipsDown ?? 0)
        }
        // (At once until she has been drawn: what is first seen is not seen changing places.)
        next.moveLayers(input.driver,elapsed: shown ? elapsed : .infinity)
        var index = 0
        for i in next.bindings.layers.indices where next.bindings.layers[i].hair != nil {
            next.bindings.layers[i].hair = hair[index]; next.bindings.layers[i].local = hair[index].binding; index += 1
        }
        self = next
    }
    /// Moves on what the package's switches have moved, as her head is turned. (A function of its own: its copy of the document is gone
    /// before anything deeper.)
    private mutating func moveLayers(_ driver: RigDriver, elapsed: Double) {
        guard let drawing = bindings.geometry.artwork.document.drawing else { return }
        switches.step(drawing.switches,yaw: driver.angleX,pitch: driver.angleY,dt: elapsed)
    }
    public mutating func present(physical input: RigPhysicalMotion.Input, visible: RigVisibleMotion.Input) throws -> Frame {
        var next = self
        let result = try next.evaluate(physical: input,visible: visible)
        self = next; return result
    }
    /// Puts how much shows of each layer of her own face in place of what its fade has of it. (On its own: a debug build
    /// keeps a copy of each layer looked at in the frame it is looked at in.)
    private func showOwnFace(_ sample: RigVisibleMotion.Sample, _ opacities: inout [Int: Double]) {
        for i in bindings.layers.indices { if let own = sample.opacity(own: bindings.layers[i].local.own) { opacities[bindings.layers[i].id] = own } }
    }
    /// Each stage is its own function. Unoptimized code gives every read of a member of the secondary frame or a
    /// binding its own stack copy; with every stage in one function this frame was 166 KB and sat under each
    /// vertex's deformation, so a debug test thread's 512 KB stack overflowed in the head projection.
    private mutating func evaluate(physical input: RigPhysicalMotion.Input, visible: RigVisibleMotion.Input) throws -> Frame {
        let jaw = physics.prepareVisibleFrame(input,frame: &secondary)
        let sample = presentation.sample(visible,secondary: secondary,jaw: jaw,continuousMouth: continuousMouth != nil), change = try sample.captureChanges(&changes)
        if sample.mouth.morph.openMix > 0 {
            let m = sample.mouth.morph
            try continuousMouth?.paint(.init(wide: m.wide,round: m.round,narrow: m.narrow))
        }
        let geometry = bindings.geometry
        var opacities = Dictionary(uniqueKeysWithValues: geometry.layers.map { ($0.id,sample.opacity(for: $0.entry.source.feature)) })
        showOwnFace(sample,&opacities)
        // Her gesture arms: raised on each side as her driver asks, her drawn arm fading under the one that comes up.
        // (Her modelled arm first: a gesture arm comes up in the frame that is gone.)
        modelled.request(gestures.follow(visible.driver,modelled: modelled.gestures))
        modelled.makeWay(gestures.calls)
        modelled.applyOpacity(time: visible.time,loop: input.loopSeconds,&opacities)
        gestures.applyOpacity(time: visible.time,&opacities,free: modelled.leaves)
        let visibleIDs = Set(geometry.layers.filter { RigMouthRuntime.shouldDeform(name: $0.entry.source.name,opacity: opacities[$0.id]!) }.map(\.id))
        // Worked out this frame (`worked`, deformLayers): shown, or others cut to its drawing whatever its own opacity
        // (clipMasks.ts), or followed by a modelled arm (its shoulder, the picture's foot and cut sides), shown or not. Required: those and what they are held on.
        let worked = visibleIDs.union(modelled.followed).union(geometry.cutsOthers)
        let required = worked.union(bindings.surfaces.requiredHosts(visible: worked))
        if collar != nil { try presentCollar(driver: input.driver) }
        var dirty = Set<Int>(), evaluated = Set<Int>()
        for i in bindings.layers.indices { try presentLayer(i,sample: sample,change: change,required: required,driver: input.driver,time: input.time,loop: input.loopSeconds,dirty: &dirty,evaluated: &evaluated) }
        var frame = try settle(input,sample: sample,change: change,opacities: opacities,visible: visibleIDs,worked: worked,dirty: dirty,evaluated: evaluated,lifts: gestures.lifts(time: visible.time))
        frame.browsOverHair = brows.step(RigBrowsOverHair.target(visible.driver),time: visible.time)
        // (Shown before she is ever stepped: where her head has them.)
        if !shown, switches.shares.isEmpty { moveLayers(input.driver,elapsed: .infinity) }
        frame.switched = switches.shares; shown = true
        presentArms(&frame)
        // The glints once she is deformed and her layers' opacities are known (stage.ts: deform, then glints.update).
        if glints.shining {
            let pieces = Dictionary(uniqueKeysWithValues: frame.layers.map { ($0.id,RigAccessoryGlint.Piece(id: $0.id,deformed: $0.positions,transform: $0.transform,opacity: $0.opacity,multiply: $0.multiply)) })
            frame.glints = glints.update(time: visible.time,pieces: pieces)
        }
        return frame
    }
    /// Her modelled arms, once she is drawn (stage.rs): hung from her shoulder as her body carries it, swung as her drawn
    /// arm would be, and put on her body as her shader puts every layer; read from where her layers are drawn this frame
    /// (a drawn gesture arm's lift and a layer's own transform on), which the scene keeps as they were.
    private mutating func presentArms(_ frame: inout Frame) {
        frame.armPictures = modelled.pictures
        guard modelled.modelled.left || modelled.modelled.right else { return }
        var drawn = [Int: [SIMD2<Float>]]()
        for l in frame.layers {
            let m = l.transform
            if m.count < 9 || m == Self.identity { drawn[l.id] = l.positions; continue }
            drawn[l.id] = l.positions.map { p in SIMD2(m[0] * p.x + m[3] * p.y + m[6], m[1] * p.x + m[4] * p.y + m[7]) }
        }
        let pivot = frame.bodyPivot, height = frame.bodyBendHeight, roll = frame.bodyRoll, lift = frame.bodyLift
        let onBody: (Arm3D.V3) -> Arm3D.V3 = { q in
            let ox = q.x - pivot.x, oy = q.y - pivot.y
            let share = height > 0 ? RigShell.smooth(-oy / height) : 1
            let s = sin(roll * share), c = cos(roll * share)
            var p = SIMD2(pivot.x + ox * c - oy * s, pivot.y + ox * s + oy * c)
            if let lift { p = lift.project(p) }
            return Arm3D.V3(p.x, p.y, q.z)
        }
        // The drawn arm a modelled one stands for, as it swings this frame (`ArmRig` and its turns).
        let f = secondary, layers = bindings.geometry.layers
        let swing: (Int) -> Arm3D.Swing? = { id in
            guard let g = layers.first(where: { $0.id == id }), let arm = g.arm else { return nil }
            let left = g.entry.source.side == "L"
            let angles = left ? SIMD4(f.armAngleL, f.armDrapeL, f.forearmL, f.handL) : SIMD4(f.armAngleR, f.armDrapeR, f.forearmR, f.handR)
            return Arm3D.Swing(scale: arm.scale, elbow: arm.elbow != nil, wrist: arm.wrist != nil, drape: arm.drape, angles: angles, drapeWeight: { arm.drapeWeight(y: $0) })
        }
        // A standing figure's chest's turn, and how much nearer her lean has her shoulders (arm3dArm.ts:950).
        let chest = f.figure.map { (turn: $0.pose.chestAngle, near: $0.pitch.flatMap { $0.active ? $0.hung.scale : nil } ?? 1.0) }
        modelled.applyLift(positions: drawn,swing: swing,chest: chest,onBody: onBody)
        Self.hang(modelled.hangSleeves(positions: drawn,onBody: onBody), on: &frame, &drawn)
        // What an arm shown wears goes with it, its vertices as they rest (arm3dArm.ts carryTo), or as its chains swing it.
        let carrying = modelled.carrying
        if !carrying.isEmpty {
            for (i, g) in bindings.geometry.layers.enumerated() {
                guard let transform = carrying[g.id], frame.layers[i].id == g.id else { continue }
                let l = frame.layers[i], own = bindings.surfaces.attachments.entries[i].swing.isEmpty ? g.rest : l.positions
                frame.layers[i] = .init(id: l.id,positions: own,transform: transform,opacity: l.opacity,geometryChanged: l.geometryChanged || l.positions != own,multiply: l.multiply,behindFace: l.behindFace)
            }
        }
        frame.arms = modelled.draws(positions: drawn,onBody: onBody)
        frame.follows = modelled.follows()
        frame.worn = modelled.wornPictures()
    }
    /// What a bust gesture's picture of the body keeps of her sleeve hangs with the arm (arm3dArm.ts hangSleeves): put back
    /// before the layer's own transform.
    private static func hang(_ sleeves: [Int: [SIMD2<Float>]], on frame: inout Frame, _ drawn: inout [Int: [SIMD2<Float>]]) {
        for (id, at) in sleeves {
            guard let i = frame.layers.firstIndex(where: { $0.id == id }) else { continue }
            drawn[id] = at
            let l = frame.layers[i], m = l.transform
            var own = at
            if m.count >= 9 && m != Self.identity {
                let det = m[0] * m[4] - m[3] * m[1]
                if det == 0 { continue }
                own = at.map { p in
                    let x = p.x - m[6], y = p.y - m[7]
                    return SIMD2((m[4] * x - m[3] * y) / det, (m[0] * y - m[1] * x) / det)
                }
            }
            frame.layers[i] = .init(id: id,positions: own,transform: m,opacity: l.opacity,geometryChanged: true,multiply: l.multiply,behindFace: l.behindFace)
        }
    }
    /// The high collar's aperture, deformed with the neck and carried by a standing figure's bones.
    private mutating func presentCollar(driver e: RigDriver) throws {
        let geometry = bindings.geometry, doc = document, f = secondary
        collar!.deform(pose: .init(neckPivotX: f.neckPivotX,neckPivotY: f.neckPivotY,neckFollowTop: f.neckFollowTop,neckFollowSpan: f.neckFollowSpan,faceCenterY: f.faceCenterY,faceScale: f.faceScale,angleX: e.angleX,angleY: e.angleY,headRotationCosine: f.headRotationCosine,headRotationSine: f.headRotationSine,bodyBreathOffset: f.bodyBreathOffset,headBreathOffset: f.headBreathOffset,torsoProfile: f.torsoProfile,torsoShellRotation: f.torsoShellRotation,torsoShellBlend: f.torsoShellBlend,torsoNeckOffsetX: f.torsoNeckOffsetX,neckBottom: f.neckBottom,chestRegionCenterY: f.chestRegionCenterY,headTurn: f.headTurn,keyedHead: f.keyedHead),neckDepth: doc.layers.first { $0.role == "neck" }?.depth ?? 0.95)
        // A standing figure's bones carry the neck the clip draws through (player.ts, 8274f43ec); a bust has none.
        if let figure = f.figure, let neck = geometry.layers.firstIndex(where: { $0.entry.source.role == "neck" }) {
            let i = bindings.layers[neck].local.secondary.input
            collar!.carry { RigFigureSkeleton.carry($0,standing: i.standing,skin: i.figureSkin,pitch: i.figurePitch,sways: i.partSways,shaderGlobalTransform: i.shaderGlobalTransform,rest: $1,frame: f,figure: figure) }
        }
        for g in geometry.layers where g.entry.source.renderKind == .neck {
            try bindings.hosts[g.id]!.mesh!.update(deformed: collar!.deformed,transform: Self.identity)
        }
    }
    /// One primary layer this frame: its keyed multiply colour, its shader transform, and its vertices when they move.
    private mutating func presentLayer(_ i: Int, sample: RigVisibleMotion.Sample, change: Int, required: Set<Int>, driver e: RigDriver, time: Double, loop: Double, dirty: inout Set<Int>, evaluated: inout Set<Int>) throws {
        let g = bindings.geometry.layers[i], s = g.entry.source, id = g.id
        var layer = bindings.layers[i]
        // A swinging piece moves every frame, whatever else changed.
        let update = layer.deformationPlan.cacheable && layer.pieceSwing == nil ? layer.deformationPlan.shouldUpdate(changes: change,visible: required.contains(id)) : true
        defer { bindings.layers[i] = layer }
        // A rigid layer's carry, hidden or not (deformLayers): what follows it (a modelled arm's cut at the picture's
        // edge, the gesture's drawing laid under the arm) reads where it is drawn this frame. (A hidden layer's own
        // vertices stay as last drawn, unless a modelled arm follows them or others are cut to it: `worked`.)
        if bindings.surfaces.attachments.entries[i].attachment == nil, layer.policy.shaderGlobalTransform {
            transforms[id] = layerTransform(s,figureSkin: layer.local.secondary.input.figureSkin,pitch: layer.local.secondary.input.figurePitch,driver: e)
            // What rides it reads that carry through its mesh, whose transform is the layer's own (layerAttachment.ts).
            if !required.contains(id), bindings.surfaces.attachments.dependents[id] != nil { try bindings.hosts[id]!.mesh!.update(deformed: bindings.hosts[id]!.mesh!.deformed,transform: transforms[id]!) }
        }
        guard required.contains(id) else { return }
        // The keyed multiply colour, whether or not the vertices move this frame.
        if let keyform = layer.local.secondary.input.turnKeyform, keyform.multiply != nil, let turn = secondary.headTurn {
            multiplies[id] = RigTurnKeyforms.multiply(keyform,amount: turn.amount,nod: turn.nodAmount)
        }
        // A high-collar aperture replaces the neck draw mesh; the old rectangle has no vertex buffer.
        if collar != nil && s.renderKind == .neck { return }
        if layer.localDynamic && update {
            var vertices: [SIMD2<Float>]
            if var hair = layer.hair {
                hair.updatePoseCorrections(driver: e.poseCorrectionInput)
                try hair.deform(frame: sample.frame(for: s.feature),layerIndex: i,softBody: physics.softBody)
                vertices = hair.positions; layer.local = hair.binding; layer.hair = hair
            } else { vertices = sample.deform(rest: g.rest,layerIndex: i,binding: &layer.local,softBody: physics.softBody).map(\.position) }
            // A split garment's piece swings from where its garment carried it (layerFrameDeformation.ts), its screen the
            // layer's own transform.
            if var swing = layer.pieceSwing {
                swing.apply(time: time,physics: e.phys,wind: e.hairWind,rest: g.rest,deformed: &vertices,transform: transforms[id]!,loop: loop)
                layer.pieceSwing = swing
            }
            if vertices != positions[id] { dirty.insert(id) }
            positions[id] = vertices; evaluated.insert(id)
            if layer.deformationPlan.cacheable { layer.deformationPlan.didUpdate() }
        }
        bindings.hosts[id]!.binding = layer.local.secondary
        if collar == nil || s.renderKind != .neck { try bindings.hosts[id]!.mesh!.update(deformed: positions[id]!,transform: transforms[id]!) }
    }
    /// A shader-transformed layer's matrix: the head's follow, roll and breath, then a standing figure's bones.
    private func layerTransform(_ s: RigPlaybackDocument.Layer, figureSkin: RigFigureSkeleton.Skin?, pitch: RigFigurePitch.Kind?, driver e: RigDriver) -> [Float] {
        let a = document.anchors, f = secondary
        let head = s.group == "head", share = head ? 1 : RigBodyPose.share(y: s.y + s.h / 2,pivotY: a.bodyPivot.y,bendHeight: f.bodyBendHeight ?? 0), roll = (f.headRoll ?? 0) * share
        var m = RigLayerTransform(.init(headFollow: head ? 1 : s.group == "body" ? RigCollarMotion.bodyHeadFollow : 0,headRotationCosine: share == 1 ? f.headRotationCosine : cos(roll),headRotationSine: share == 1 ? f.headRotationSine : sin(roll),neckPivotX: f.neckPivotX,neckPivotY: f.neckPivotY,faceScale: f.faceScale,angleX: e.angleX,angleY: e.angleY,depthOffset: s.depth - 1,faceCenterY: f.faceCenterY,specialOffsetY: head ? f.specialHeadOffset : 0,breathOffset: head ? f.headBreathOffset : f.bodyBreathOffset)).matrix
        if head {
            m[6] = Float(Double(m[6]) + f.torsoNeckOffsetX)
            if let shift = physics.softBody.headDisplacement(rest: SIMD2(s.x + s.w / 2,s.y + s.h / 2),dynamic: e.phys) {
                m[6] = Float(Double(m[6]) + (Double(m[0]) * shift.x + Double(m[3]) * shift.y))
                m[7] = Float(Double(m[7]) + (Double(m[1]) * shift.x + Double(m[4]) * shift.y))
            }
        }
        // Then the bones carry it, as drawn at its middle (layerFrameDeformation.ts:109, e235667a5).
        if let figure = f.figure, let skin = figureSkin {
            m = RigFigureSkeleton.multiply(RigFigureSkeleton.affine(at: s.y + s.h / 2,skin: skin,rest: figure.rest,pose: figure.pose),m)
            // And lean it toward the viewer or away, as drawn at its middle too (layerFrameDeformation.ts:116).
            if let kind = pitch, let lean = figure.pitch, lean.active { lean.carryAffine(&m,kind,restX: s.x + s.w / 2,restY: s.y + s.h / 2) }
        }
        return m
    }
    /// Attachments settle on the primary layers, then the frame is put together in draw order.
    private mutating func settle(_ input: RigPhysicalMotion.Input, sample: RigVisibleMotion.Sample, change: Int, opacities: [Int:Double], visible visibleIDs: Set<Int>, worked: Set<Int>, dirty: Set<Int>, evaluated: Set<Int>, lifts: [Int:RigGestureArms.Lift]) throws -> Frame {
        let geometry = bindings.geometry, a = document.anchors, e = input.driver
        // Attachments settle in draw order with their pendulums (settleDependentLayers): a piece hung from another
        // attachment reads it as already swung this frame.
        let final = try bindings.surfaces.resolve(frame: secondary,primary: bindings.hosts,visible: visibleIDs,worked: worked,dirtyPrimary: dirty,swing: .init(time: input.time,yaw: e.angleX,nod: e.angleY,enabled: e.phys,wind: e.hairWind,loop: input.loopSeconds))
        let finalHosts = final.hosts, finalTransforms = final.transforms, finalDirty = final.dirtyGeometry
        for i in bindings.layers.indices { bindings.layers[i].earwear = bindings.surfaces.attachments.entries[i].earwear }
        bindings.hosts = finalHosts
        for g in geometry.layers {
            if collar == nil || g.entry.source.renderKind != .neck { positions[g.id] = finalHosts[g.id]!.mesh!.deformed }
            if let m = finalTransforms[g.id] { transforms[g.id] = m }
        }
        // The freer leg over the other, while the figure stands (drawOrder with the stance this frame).
        var order: [Int]?
        if let stance = secondary.standing, legOrder != nil {
            legOrder!.step(bendL: stance.bendL,bendR: stance.bendR)
            order = legOrder!.front == nil ? nil : legOrder!.order(geometry.layers.count).map { geometry.layers[$0].id }
        }
        let behind = bindings.surfaces.turnEarrings(secondary.headTurn?.sine ?? 0)
        return .init(layers: geometry.layers.enumerated().map { i,g in
            let lift = lifts[g.id]
            // A gesture arm coming up or going down, from below where it is worn (applyLift).
            return .init(id: g.id,positions: lift.map { RigGestureArms.lifted(positions[g.id]!,by: $0) } ?? positions[g.id]!,transform: transforms[g.id]!,opacity: opacities[g.id]!,
                         geometryChanged: finalDirty.contains(g.id) || lift != nil,multiply: multiplies[g.id] ?? .one,
                         behindFace: behind.contains(i) ? 1 : 0)
        },collar: collar,visible: visibleIDs,evaluated: evaluated,deformationChanges: change,presentation: sample,bodyLift: secondary.bodyLift,mouthTexture: continuousMouth?.snapshot,bodyPivot: SIMD2(a.bodyPivot.x,a.bodyPivot.y),bodyBendHeight: secondary.bodyBendHeight ?? 0,bodyRoll: secondary.figure == nil ? e.body * 0.05 : 0,order: order)
    }
}
