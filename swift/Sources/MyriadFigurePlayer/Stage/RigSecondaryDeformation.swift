import Foundation

/// Ordered CPU stage from secondaryDeformation.ts. Local facial deformation precedes this stage;
/// hair lag follows it, and the GPU applies the layer/body transform afterward.
public enum RigSecondaryDeformation {
    public struct Driver: Codable, Sendable {
        public var angleX, armY, bangC, bangL, bangR, fhAmp, fhSoft, physAmp, soft: Double
        public var phys: Bool
    }
    public struct Frame: Decodable, Sendable {
        public var bodyLift: RigBodyLift? = nil
        public var standing: RigStanding.Frame? = nil
        public var headTurn: RigHeadTurn.State? = nil
        /// The head turns and nods by keys measured on pictures in which the body, collar and all, holds
        /// still: a collar then takes no part of the turn or the nod (the roll, which the keys lack, still carries it).
        public var keyedHead: Bool? = nil
        /// How far through its keyed turn the body is (−1…1), where the body is keyed (bodyTurnKeyforms, aa341cc52).
        public var bodyTurn: Double? = nil
        /// The share of the torso's turn its body keys show (bodyFrames.ts `bodyKeyShare`); nil without body keys.
        public var bodyKeyShare: Double? = nil
        /// A standing figure's bones and this frame's pose (figureSkeleton.ts, e235667a5): they carry every layer after
        /// its own deformation, in place of the shader's lean and stance. A bust has none.
        public var figure: RigFigureBody? = nil
        public var expression: Driver
        public var faceScale, headAngleY, headRotationCosine, headRotationSine: Double
        public var headRoll, hairDrapeLength, bodyPivotY, bodyBendHeight: Double?
        public var bodyRotationCosine, bodyRotationSine, neckPivotX, neckPivotY, neckBottom, neckFollowTop, neckFollowSpan, faceCenterY: Double
        public var bodyBreathOffset, headBreathOffset, specialHeadOffset: Double
        public var highCollar: Bool
        public var breath, armAngleL, armAngleR, armDrapeL, armDrapeR: Double
        @RigDefaultZero public var forearmL: Double = 0
        @RigDefaultZero public var forearmR: Double = 0
        @RigDefaultZero public var handL: Double = 0
        @RigDefaultZero public var handR: Double = 0
        /// How far each forearm is raised toward the viewer, 0 hanging to 1 fully reached.
        @RigDefaultZero public var reachL: Double = 0
        @RigDefaultZero public var reachR: Double = 0
        public var chestCenterX, chestRegionCenterY, chestMotionCenterY, chestRadiusY, inverseChestRadiusX, inverseChestRadiusY, chestOffsetX, chestOffsetY: Double
        public var chestStretch: Double?
        public var chestField: RigChestPhysics.SpatialField
        public var chestVolumeScale: Double
        public var shellProfile: RigShellProfile
        public var shellBlend, shellActivation: Double
        public var shellRotation: RigShell.Rotation
        public var torsoProfile: RigTorsoProfile
        public var torsoChestShape: RigTorso.ChestShape?
        public var torsoShellBlend, torsoNeckOffsetX: Double
        public var torsoShellRotation: RigTorso.Rotation
    }
    public struct Source: Codable, Sendable {
        public let depth: Double
        public let group, role: String
        public let side: String?
        public let x, y, w, h: Double
    }
    /// Positions sampled from the spring solver, not a replacement for its velocity/state.
    public struct SpringSample: Codable, Sendable {
        public struct Offset: Codable, Sendable { public let dx: Double }
        public let stiff, soft, vertical: Offset
        public let rootX, amplitudeScale: Double?
        public let chain: RigHairChain?
        public init(stiff: Offset, soft: Offset, vertical: Offset, rootX: Double? = nil, amplitudeScale: Double? = nil, chain: RigHairChain? = nil) {
            self.stiff = stiff; self.soft = soft; self.vertical = vertical
            self.rootX = rootX; self.amplitudeScale = amplitudeScale; self.chain = chain
        }
        private enum CodingKeys: String, CodingKey { case stiff, soft, vertical, rootX, amplitudeScale, chain }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            stiff = try c.decodeIfPresent(Offset.self,forKey: .stiff) ?? .init(dx: 0)
            soft = try c.decodeIfPresent(Offset.self,forKey: .soft) ?? .init(dx: 0)
            vertical = try c.decodeIfPresent(Offset.self,forKey: .vertical) ?? .init(dx: 0)
            rootX = try c.decodeIfPresent(Double.self,forKey: .rootX)
            amplitudeScale = try c.decodeIfPresent(Double.self,forKey: .amplitudeScale)
            chain = try c.decodeIfPresent(RigHairChain.self,forKey: .chain)
            guard valid else { throw FigureError.invalid(String(localized: "rigAsset.error.hairChainSamples", defaultValue: "发束链采样无效")) }
        }
        public var valid: Bool {
            guard [stiff.dx,soft.dx,vertical.dx].allSatisfy(\.isFinite) else { return false }
            guard let chain else { return rootX == nil && amplitudeScale == nil }
            return chain.valid && rootX?.isFinite == true && amplitudeScale.map { $0.isFinite && $0 > 0 } == true
        }
    }
    public struct Input: Decodable, Sendable {
        public let source: Source
        public let baseRole: String
        public let shaderGlobalTransform, collarContact, frontHair: Bool
        public let frontHairParallaxScale, chestWeights, bangWeights, strandWeights, alongStrand: [Float]?
        public var springs: [SpringSample]?
        public let shellMode: RigShellMode?
        public let hairlinePinWeights: [Float]?
        public let torsoShellMode: RigTorso.Mode?
        public let arm: RigArm?
        public let armMesh: RigArm.Mesh?
        public let handwearAnchorX: Double?
        public var standing: RigStanding.Binding? = nil
        public var turnFeature: RigHeadTurn.Feature? = nil
        /// Where a neck stops going with the head, if not at the neck's bottom: the top of the strip
        /// that fades into the skin drawn on the body below.
        public var neckFollowBottom: Double? = nil
        /// The part's keyed turn per vertex (turnKeyforms); absent, the turn is computed.
        public var turnKeyform: RigTurnKeyforms.Bound? = nil
        /// The part's keyed body turn per vertex; it then takes no torso cylinder (aa341cc52).
        public var bodyTurnKeyform: RigTurnKeyforms.Bound? = nil
        /// Which of a standing figure's bones carry this layer, and the regions of it that sway on their own (e235667a5, d321f5e28).
        public var figureSkin: RigFigureSkeleton.Skin? = nil
        /// How it takes a standing figure's lean toward the viewer or away (bindFigurePitch); with its bones only.
        public var figurePitch: RigFigurePitch.Kind? = nil
        public var partSways: [RigPartSway.Binding]? = nil
        /// A front collar's share of the neck's motion per vertex (frontCollarNeckWeights, 685546a77); all of it when absent.
        public var collarNeckWeights: [Float]? = nil
        /// A standing figure's limb as a column of its own in its turn, per vertex (bindLimbColumn, figureColumns.ts).
        public var figureColumn: RigFigureColumns.Binding? = nil
        /// How the hair hangs back from a tilt of the head, this frame (hairHang.ts); nil for hair that goes round with it.
        public var hairHang: RigHairHang? = nil
    }
    public struct Binding: Sendable {
        public private(set) var input: Input
        public let facialSurface, head, topwear, frontCollar, rearCollar, handwear: Bool
        public let handwearSide: String?
        public let handwearAnchorX: Double
        public let arm: RigArm?
        public let armMesh: RigArm.Mesh?
        public private(set) var poseCorrections: [RigPoseCorrection.Binding]?
        public init(_ input: Input, vertexCount: Int, poseCorrections: [RigPoseCorrection.Binding]? = nil) throws {
            guard vertexCount > 0, vertexCount <= 1_000_000 else { throw FigureError.invalid(String(localized: "rigAsset.error.secondaryVertexCount", defaultValue: "次级变形顶点数量无效")) }
            let strandCount = input.springs?.count ?? 0
            let (strandSize, overflow) = vertexCount.multipliedReportingOverflow(by: strandCount)
            guard !overflow else { throw FigureError.invalid(String(localized: "rigAsset.error.secondaryStrandWeightCount", defaultValue: "次级变形发束权重数量无效")) }
            let fields: [([Float]?, Int)] = [(input.frontHairParallaxScale,vertexCount), (input.chestWeights,vertexCount), (input.collarNeckWeights,vertexCount), (input.bangWeights,vertexCount * 3), (input.strandWeights,strandCount > 0 ? strandSize : input.strandWeights?.count ?? 0), (input.alongStrand,vertexCount), (input.hairlinePinWeights,vertexCount), (input.armMesh?.weights,vertexCount)]
            guard fields.allSatisfy({ values, count in values.map { $0.count == count && $0.allSatisfy(\.isFinite) } ?? true }),
                  input.springs?.allSatisfy(\.valid) ?? true,
                  input.standing?.valid ?? true,
                  input.turnFeature?.valid ?? true,
                  input.turnKeyform?.fits(vertexCount) ?? true,
                  input.bodyTurnKeyform?.fits(vertexCount) ?? true,
                  input.figureColumn?.fits(vertexCount) ?? true,
                  poseCorrections?.allSatisfy({ $0.offsets.count == vertexCount }) ?? true
            else { throw FigureError.invalid(String(localized: "rigAsset.error.secondaryMeshWeights", defaultValue: "次级变形网格权重不匹配或无效")) }
            self.input = input; self.poseCorrections = poseCorrections
            let source = input.source
            head = source.group == "head"
            facialSurface = Self.usesFaceSurface(group: source.group, role: source.role)
            topwear = input.baseRole == "topwear"; frontCollar = input.baseRole == "collar_front"
            rearCollar = input.baseRole == "collar_back"; handwear = input.baseRole == "handwear"
            handwearSide = handwear ? source.side : nil
            handwearAnchorX = input.handwearAnchorX ?? (source.x + source.w / 2)
            arm = handwear ? input.arm : nil; armMesh = handwear ? input.armMesh : nil
        }
        /// Refresh live solver samples without rebuilding vertex weights. Strand topology is fixed at binding.
        public mutating func updateSprings(_ samples: [SpringSample]?) throws {
            guard samples?.count == input.springs?.count,
                  samples?.allSatisfy(\.valid) ?? true
            else { throw FigureError.invalid(String(localized: "rigAsset.error.hairSpringSamples", defaultValue: "发束弹簧采样数量或数值无效")) }
            input.springs = samples
        }
        /// This frame's hang, by the frame its locks step in (bodyFrames.ts `updateSprings`).
        mutating func updateHairHang(frame: Frame) { input.hairHang?.write(frame: frame) }
        public var headTurnRequest: RigHeadTurn.Request? {
            guard input.shellMode == .head, let feature = input.turnFeature else { return nil }
            return .init(feature: feature,depth: input.source.depth,facialSurface: facialSurface)
        }
        mutating func carryBodyTurn(_ bound: RigTurnKeyforms.Bound?) { input.bodyTurnKeyform = bound }
        /// Its host's column at its anchor (layerGpuAssembly.ts bindAttachmentRide): taken again there and a pixel across.
        mutating func carryColumn(_ column: RigFigureColumns.Binding?) { input.figureColumn = column }
        /// What a piece drawn on a standing figure's limb takes of it to stand with it point by point (standOnLimb,
        /// layerGpuAssembly.ts:757): the limb's bones, lean and stance, not the ones its own box would give it, and the
        /// limb's column under it.
        public struct Limb: Sendable {
            public let figureSkin: RigFigureSkeleton.Skin?, figurePitch: RigFigurePitch.Kind?, standing: RigStanding.Binding?
            public let column: RigFigureColumns.Binding
        }
        mutating func stand(on limb: Limb) {
            input.figureSkin = limb.figureSkin; input.figurePitch = limb.figurePitch; input.standing = limb.standing; input.figureColumn = limb.column
        }
        mutating func replacePoseCorrections(_ corrections: [RigPoseCorrection.Binding]?) { poseCorrections = corrections }
        public mutating func updatePoseCorrections(driver: RigPoseCorrection.Driver) {
            guard poseCorrections != nil else { return }
            for index in poseCorrections!.indices { poseCorrections![index].update(driver: driver) }
        }
        /// layerAttachment.ts copies the host binding for two differential samples. Hair pinning
        /// and parallax belong to the host mesh, while chest weights are sampled at the contact. The host's
        /// body key is taken at the anchor and a pixel across (layerGpuAssembly.ts bindLayerAttachments,
        /// aa341cc52), and so is its column in a standing figure's turn (bindAttachmentRide); its weight key stays the
        /// host's, as the source copies it.
        func attachmentSampling(chestWeights: [Float]?, bodyTurnKeyform: RigTurnKeyforms.Bound?, figureColumn: RigFigureColumns.Binding?) throws -> Self {
            guard chestWeights.map({ $0.count == 2 && $0.allSatisfy(\.isFinite) }) ?? true,
                  poseCorrections?.allSatisfy({ $0.offsets.count >= 2 }) ?? true,
                  armMesh.map({ $0.weights.count >= 2 }) ?? true else { throw FigureError.invalid(String(localized: "rigAsset.error.attachmentHostSamples", defaultValue: "附着宿主采样数据不足")) }
            var copy = self; let i = input
            copy.input = .init(source: i.source,baseRole: i.baseRole,shaderGlobalTransform: false,collarContact: i.collarContact,frontHair: i.frontHair,frontHairParallaxScale: nil,chestWeights: chestWeights,bangWeights: i.bangWeights,strandWeights: i.strandWeights,alongStrand: i.alongStrand,springs: i.springs,shellMode: i.shellMode,hairlinePinWeights: nil,torsoShellMode: i.torsoShellMode,arm: i.arm,armMesh: i.armMesh,handwearAnchorX: i.handwearAnchorX,standing: i.standing,turnFeature: i.turnFeature,neckFollowBottom: i.neckFollowBottom,turnKeyform: i.turnKeyform,bodyTurnKeyform: bodyTurnKeyform,figureSkin: i.figureSkin,figurePitch: i.figurePitch,partSways: i.partSways,figureColumn: figureColumn)
            return copy
        }
        /// anime25dLayerSemantics.ts: painted features share the face relief.
        public static func usesFaceSurface(group: String, role: String) -> Bool {
            group == "head" && (faceRoles.contains(role) || role.hasPrefix("mouth-") || role.hasPrefix("eye-"))
        }
        private static let faceRoles: Set<String> = ["face", "facedetail", "nose", "eyewhite", "eyelash", "eyebrow", "irides", "iris-silly", "lovestruck-heart", "lovestruck-face-effect", "lovestruck-drool", "maniac-eye-shadow", "maniac-mouth-shadow"]
    }
    /// Each stage is its own function. Unoptimized code gives every read of a Frame or Binding member its own
    /// stack copy, and with all stages in one function the frame under the head projection grew to 57 KB, enough
    /// for a debug test thread's 512 KB stack to overflow there. The arithmetic and its order are unchanged.
    public static func deform(_ input: SIMD2<Double>, rest: SIMD2<Double>, vertex: Int, binding b: Binding, frame f: Frame) -> SIMD2<Double> {
        var p = input, collarBodyWeight = 1.0, torsoNeckFollow = 0.0
        if !b.input.shaderGlobalTransform { (collarBodyWeight,torsoNeckFollow) = neckAndHead(&p,rest: rest,vertex: vertex,binding: b,frame: f) }
        if b.topwear { breathe(&p,rest: rest,vertex: vertex,binding: b,frame: f) }
        turnTorso(&p,rest: rest,vertex: vertex,binding: b,frame: f,collarBodyWeight: collarBodyWeight)
        if b.handwear { swingArm(&p,rest: rest,vertex: vertex,binding: b,frame: f) }
        p.x += f.torsoNeckOffsetX * torsoNeckFollow
        return carry(p,rest: rest,binding: b,frame: f)
    }
    /// The neck, collars and head following the head; returns the collar's body weight and its share of the torso's neck offset.
    private static func neckAndHead(_ p: inout SIMD2<Double>, rest: SIMD2<Double>, vertex: Int, binding b: Binding, frame f: Frame) -> (collarBodyWeight: Double, torsoNeckFollow: Double) {
        var collarBodyWeight = 1.0, torsoNeckFollow = 0.0
        let i = b.input, source = i.source
        let contourCollar = b.rearCollar || (b.frontCollar && i.collarContact)
        let vertical = i.baseRole == "neck" || contourCollar
        let followBottom = i.neckFollowBottom ?? f.neckBottom
        let progress = vertical ? RigShell.clamp((followBottom - rest.y) / max(1,followBottom - f.neckBottom + f.neckFollowSpan)) : 0
        let neckBlend = (vertical ? (f.highCollar ? RigCollarMotion.neckBlend(y: rest.y, top: f.neckFollowTop, span: f.neckFollowSpan) : RigShell.smooth(progress)) : 0)
            * (b.frontCollar ? Double(i.collarNeckWeights?[vertex] ?? 1) : 1)
        let freeFront = b.frontCollar && !i.collarContact
        let frontProgress = freeFront ? RigShell.clamp(1 - (rest.y - source.y) / max(1, source.h * RigCollarMotion.frontFlexRegion)) : 0
        let frontX = freeFront ? abs((rest.x - (source.x + source.w / 2)) / max(1, source.w / 2)) : 1
        let innerWeight = freeFront ? RigShell.smooth((1 - frontX) / RigCollarMotion.frontInnerRegion) : 0
        let frontNeckWeight = RigShell.smooth(frontProgress) * innerWeight
        let frontBlend = frontNeckWeight * RigCollarMotion.frontHeadFollow
        torsoNeckFollow = b.head ? 1 : vertical ? neckBlend : freeFront ? frontBlend : 0
        if vertical { collarBodyWeight = 1 - neckBlend }
        else if b.frontCollar { collarBodyWeight = 1 - frontNeckWeight }
        var headFollow = b.head ? 1 : source.group == "body" ? RigCollarMotion.bodyHeadFollow : 0
        if vertical { headFollow = RigCollarMotion.bodyHeadFollow + (1 - RigCollarMotion.bodyHeadFollow) * neckBlend }
        else if freeFront { headFollow = RigCollarMotion.bodyHeadFollow + (1 - RigCollarMotion.bodyHeadFollow) * frontBlend }
        if headFollow > 0 { followHead(&p,rest: rest,vertex: vertex,binding: b,frame: f,headFollow: headFollow,vertical: vertical,neckBlend: neckBlend,frontBlend: frontBlend) }
        if !i.collarContact, f.specialHeadOffset != 0 {
            let follow = b.head ? 1 : i.baseRole == "neck" ? neckBlend : b.frontCollar ? frontBlend : 0
            p.y += f.specialHeadOffset * follow
        }
        if !i.collarContact || contourCollar {
            let breath = b.head ? f.headBreathOffset : vertical ? f.bodyBreathOffset + (f.headBreathOffset - f.bodyBreathOffset) * neckBlend : b.frontCollar ? f.bodyBreathOffset + (f.headBreathOffset - f.bodyBreathOffset) * frontBlend : f.bodyBreathOffset
            p.y -= breath * f.faceScale
        }
        return (collarBodyWeight,torsoNeckFollow)
    }
    /// The head's roll and turn as far as this vertex follows it: on the head shell, or carried below it.
    private static func followHead(_ p: inout SIMD2<Double>, rest: SIMD2<Double>, vertex: Int, binding b: Binding, frame f: Frame, headFollow: Double, vertical: Bool, neckBlend: Double, frontBlend: Double) {
        // Read once: each nested read, and each closure over the frame, would be another copy (see deform).
        let i = b.input, source = i.source, shell = f.shellProfile, headTurn = f.headTurn
        let sharedSurface = b.facialSurface && i.shellMode == .head && shell.enabled && shell.blend > 0 && shell.faceProfile.enabled
        let surfaceDepth = sharedSurface ? source.depth + (1 - source.depth) * f.shellActivation : source.depth
        let local = p
        var c = f.headRotationCosine, s = f.headRotationSine
        if let roll = f.headRoll, roll != 0, rest.y > f.neckBottom {
            let share = RigHairHang.rollShare(y: rest.y,frame: f,head: b.head)
            if share < 1 { c = cos(roll * share); s = sin(roll * share) }
        }
        let rx = p.x - f.neckPivotX, ry = p.y - f.neckPivotY
        p.x += (rx * c - ry * s - rx) * headFollow
        p.y += (rx * s + ry * c - ry) * headFollow
        var depthOffset = (surfaceDepth - 1) * Double(i.frontHairParallaxScale?[vertex] ?? 1)
        if vertical { depthOffset *= 1 - neckBlend }
        else if b.frontCollar { depthOffset *= 1 - frontBlend }
        // A collar under a keyed head holds still in turns and nods.
        let collarStill = f.keyedHead == true && (b.rearCollar || b.frontCollar), turnFollow = collarStill ? 0 : headFollow
        let legacyX = p.x + turnFollow * f.faceScale * (f.expression.angleX * (14 + 40 * depthOffset) + f.expression.angleX * (f.neckPivotY - p.y) * 0.028)
        let legacyY = p.y + turnFollow * f.faceScale * (-f.headAngleY * (9 + 30 * depthOffset) - f.headAngleY * depthOffset * (p.y - f.faceCenterY) * 0.05)
        if let mode = i.shellMode, shell.enabled {
            let turn = i.turnKeyform.map { keyform in headTurn.map { RigTurnKeyforms.unkeyed($0,keyform) } } ?? headTurn
            p = RigShell.project(local, restY: rest.y, mode: mode, profile: shell, rotation: f.shellRotation, depth: surfaceDepth,turn: turn,feature: i.turnFeature,onSide: i.baseRole == "ears" || i.baseRole == "earwear")
            if let keyform = i.turnKeyform, let t = headTurn { p += RigTurnKeyforms.offset(keyform,vertex: vertex,amount: t.amount,nod: t.nodAmount) }
            if let corrections = b.poseCorrections { p = RigPoseCorrection.apply(p, vertex: vertex, bindings: corrections) }
            let sx = p.x - f.neckPivotX, sy = p.y - f.neckPivotY
            p.x += (sx * c - sy * s - sx) * headFollow
            p.y += (sx * s + sy * c - sy) * headFollow
            let turnBlend = RigShell.turnBlend(turning: headTurn?.silhouette != nil,activation: f.shellActivation,blend: f.shellBlend)
            p.x = legacyX + (p.x - legacyX) * turnBlend
            p.y = legacyY + (p.y - legacyY) * turnBlend
        } else { p = RigNeckFollow.followHeadBelow(p,keyform: i.turnKeyform,turn: headTurn,vertex: vertex,x: local.x,y: rest.y,carried: SIMD2(legacyX,legacyY),blend: vertical && !collarStill ? neckBlend : 0) }
    }
    /// Topwear rising with the breath and pushed by the chest.
    private static func breathe(_ p: inout SIMD2<Double>, rest: SIMD2<Double>, vertex: Int, binding b: Binding, frame f: Frame) {
        if p.y < f.chestRegionCenterY { p.y -= f.breath * 2.2 * f.faceScale * RigShell.smooth((f.chestRegionCenterY - p.y) / (f.chestRadiusY * 2)) }
        p.x = f.neckPivotX + (p.x - f.neckPivotX) * (1 + f.breath * 0.003)
        if f.chestOffsetX != 0 || f.chestOffsetY != 0 {
            let nx = (rest.x - f.chestCenterX) * f.inverseChestRadiusX, ny = (rest.y - f.chestMotionCenterY) * f.inverseChestRadiusY
            let weight = RigChestPhysics.deformationWeight(f.chestField, x: nx, y: ny, skinWeight: Double(b.input.chestWeights?[vertex] ?? 1))
            p.x += f.chestOffsetX * weight; p.y += f.chestOffsetY * weight
            if let stretch = f.chestStretch, stretch != 0 {
                let scale = 1 + stretch * weight
                p.x += (rest.x - f.chestCenterX) * (1 / scale - 1)
                p.y += (rest.y - f.chestMotionCenterY) * (scale - 1)
            }
        }
    }
    /// The torso's turn: measured by body keys, a hanging sleeve, or the torso cylinder.
    static func turnTorso(_ p: inout SIMD2<Double>, rest: SIMD2<Double>, vertex: Int, binding b: Binding, frame f: Frame, collarBodyWeight: Double) {
        let i = b.input
        // The neck and collar take the body's share of the torso's turn.
        let torsoWeight = i.torsoShellMode == .collar || i.torsoShellMode == .neck ? collarBodyWeight : 1
        let frontDepth = i.torsoShellMode != nil ? RigTorso.figureFrontDepth(f.torsoProfile,restY: rest.y,neckBottom: f.neckBottom,chestY: f.chestRegionCenterY) : 1
        // A standing figure's directed turn is led by its chest: this point's part of it may be behind that yet, or past
        // it (torsoTurn.ts:33, figureTurn). (A leg's top, which goes with the trunk over it, is as far behind as the trunk there.)
        let turn = f.figure?.turn.flatMap { $0.active ? $0 : nil }
        let onTrunk = i.figureColumn?.trunkShare(vertex) ?? 0
        let lag = turn.map { i.torsoShellMode == .sleeve ? $0.armLag(rest.y,shoulderY: f.neckBottom)
            : i.figureColumn != nil ? $0.legLag + ($0.trunkLag(rest.y) - $0.legLag) * onTrunk
            : i.torsoShellMode != nil ? $0.trunkLag(rest.y) : 0 } ?? 0
        let rotation = f.torsoShellRotation.behind(lag)
        // A standing figure's arm, leg or shoe is a column of its own about the turn's axis (RigFigureColumns).
        let column = f.figure != nil ? i.figureColumn.map { RigFigureColumns.offsetX(rest.x,vertex: vertex,column: $0,profile: f.torsoProfile,rotation: rotation,blend: f.torsoShellBlend) } : nil
        if let column, i.torsoShellMode != .sleeve {
            // (A leg's top goes with the trunk's cylinder, like the skirt or the trousers' seat over it.)
            p.x += onTrunk > 0 ? column + (RigTorso.offsetX(rest.x,profile: f.torsoProfile,rotation: rotation,blend: f.torsoShellBlend) - column) * onTrunk : column
        } else if let keyform = i.bodyTurnKeyform {
            // Measured, not projected (aa341cc52); but a leg's top, inside the skirt, turns with it (secondaryDeformation.ts:479,
            // d834dc22a).
            let cylinder = RigTorso.addShellShare(&p,share: keyform.cylinder.map { vertex < $0.count ? Double($0[vertex]) : 0 } ?? 0,frame: f,restY: rest.y)
            RigBodyTurnKeyforms.add(&p,keyform,vertex: vertex,amount: (f.bodyTurn ?? 0) * torsoWeight * (1 - cylinder))
        } else if i.torsoShellMode == .sleeve {
            // A bust's sleeve is one rigid drawing hanging beside the cylinder, not a patch of its surface; a figure's lies
            // on the body where it covers it and is the arm's column beyond (torsoTurn.ts:59). (Where it lies on the body it
            // is as far round as the body under it, not as its arm.)
            if let column, let figureColumn = i.figureColumn {
                p.x += RigTorso.figureSleeveOffsetX(rest.x, column: column, profile: f.torsoProfile, rotation: turn.map { f.torsoShellRotation.lagged($0.trunkLag(rest.y)) } ?? rotation,
                                                    blend: f.torsoShellBlend, depthScale: frontDepth, behindAt: figureColumn.whole ? figureColumn.middleX : nil)
            } else {
                p.x += RigTorso.offsetX(RigTorso.sleeveAnchor(b.handwearAnchorX, profile: f.torsoProfile), profile: f.torsoProfile, rotation: rotation, blend: f.torsoShellBlend * RigTorso.sleeveTransmission)
            }
        } else if i.torsoShellMode != nil {
            p = RigTorso.project(p, profile: f.torsoProfile, rotation: rotation, blend: f.torsoShellBlend * torsoWeight, chest: b.topwear ? f.torsoChestShape : nil, skinWeight: b.topwear ? Double(i.chestWeights?[vertex] ?? 1) : 1, volumeScale: f.chestVolumeScale, depthScale: frontDepth)
        }
    }
    /// Handwear shrugging and swinging with its arm.
    private static func swingArm(_ p: inout SIMD2<Double>, rest: SIMD2<Double>, vertex: Int, binding b: Binding, frame f: Frame) {
        let shrug = f.expression.armY * RigArm.shrug * f.faceScale
        p.y -= shrug
        let left = b.handwearSide == "L", arm = b.arm
        let swing = arm.map { (left ? f.armAngleL : f.armAngleR) * $0.scale } ?? 0
        let drape = arm?.drape == true ? (left ? f.armDrapeL : f.armDrapeR) * arm!.scale : swing
        if let arm {
            let angle = swing * Double(b.armMesh?.weights[vertex] ?? 1) + (drape - swing) * arm.drapeWeight(y: rest.y)
            let forearm = arm.elbow == nil ? 0 : (left ? f.forearmL : f.forearmR) * arm.scale
            let hand = arm.wrist == nil ? 0 : (left ? f.handL : f.handR) * arm.scale
            let reach = arm.wrist == nil ? 0 : (left ? f.reachL : f.reachR) * arm.scale
            let shares = arm.elbow == nil ? (fore: 0.0,hand: 0.0) : arm.segmentShares(mesh: b.armMesh,vertex: vertex,x: rest.x,y: rest.y)
            let armPoint = arm.segmentPoint(rest: rest,forearm: forearm,hand: hand,reach: reach,shares: shares)
            p += armPoint - rest
            if angle != 0 {
                let dx = armPoint.x - arm.pivotX, dy = armPoint.y - arm.pivotY
                p.x += dx * cos(angle) - dy * sin(angle) - dx
                p.y += dx * sin(angle) + dy * cos(angle) - dy
            }
            if let cut = arm.cutY {
                let band = (cut - arm.pivotY) * RigArm.cutBand
                let blend = RigShell.smooth((rest.y - cut + band) / band)
                if blend > 0 {
                    let dy = cut - arm.pivotY, angle = swing + (drape - swing) * arm.drapeWeight(y: cut)
                    let lifted = dy - ((rest.x - arm.pivotX) * sin(angle) + dy * cos(angle))
                    p.y += (lifted + shrug) * blend
                }
            }
        }
    }
    /// A standing figure's bones stand it (secondaryDeformation.ts, e235667a5); a bust has none.
    private static func carry(_ p: SIMD2<Double>, rest: SIMD2<Double>, binding b: Binding, frame f: Frame) -> SIMD2<Double> {
        guard let figure = f.figure else { return p }
        let i = b.input
        return RigFigureSkeleton.carry(p,standing: i.standing,skin: i.figureSkin,pitch: i.figurePitch,sways: i.partSways,shaderGlobalTransform: i.shaderGlobalTransform,rest: rest,frame: f,figure: figure)
    }
    public static func hair(_ input: SIMD2<Double>, vertex: Int, binding b: Binding, frame f: Frame, restX: Double? = nil, restY: Double? = nil) -> SIMD2<Double> {
        let i = b.input
        var p = input
        let pin = Double(i.hairlinePinWeights?[vertex] ?? 0) * f.shellActivation, motion = 1 - pin
        if let bangs = i.bangWeights, let along = i.alongStrand {
            let amplitude = pow(Double(along[vertex]), 1.4) * 22 * f.faceScale
            p.x += (f.expression.bangL * Double(bangs[vertex * 3]) + f.expression.bangC * Double(bangs[vertex * 3 + 1]) + f.expression.bangR * Double(bangs[vertex * 3 + 2])) * amplitude * motion
        }
        guard let springs = i.springs, !springs.isEmpty, let weights = i.strandWeights, let along = i.alongStrand, f.expression.phys else { return p }
        if springs.allSatisfy({ $0.chain != nil }) {
            let amplitude = i.frontHair ? f.expression.fhAmp : f.expression.physAmp / 0.5
            var x = 0.0, y = 0.0
            for (strand,spring) in springs.enumerated() {
                let chain = spring.chain!, weight = Double(weights[vertex * springs.count + strand]) / spring.amplitudeScale!
                if weight < 0.001 { continue }
                let offset = chain.offset(along: Double(along[vertex]))
                x += weight * offset.x; y += weight * offset.y
                if let restX {
                    let reach = 0.15 * chain.linkLength * Double(chain.links)
                    let across = RigShell.clamp(restX - spring.rootX!,-reach,reach), turn = chain.turn(along: Double(along[vertex]))
                    x += weight * across * (cos(turn) - 1); y += weight * across * sin(turn)
                }
            }
            let scale = amplitude * motion
            p.x += (x * f.bodyRotationCosine + y * f.bodyRotationSine) * scale
            p.y += (-x * f.bodyRotationSine + y * f.bodyRotationCosine) * scale
            // (In this mesh's coordinates already.)
            if let hang = i.hairHang, let restY { p += hang.offset(y: restY) * scale }
            return p
        }
        // Historical spring samples remain readable by the pure component API.
        // Production RigLayerMesh/RigHairMotion always supply a current particle chain.
        let eased = i.frontHair ? min(1, Double(along[vertex]) * 1.6) : Double(along[vertex])
        let amplitude = pow(eased, i.frontHair ? 1.8 : 2.1) * (i.frontHair ? f.expression.fhAmp : f.expression.physAmp)
        let soft = RigShell.clamp(pow(eased, 1.2) * (i.frontHair ? f.expression.fhSoft : f.expression.soft))
        var x = 0.0, y = 0.0
        for (strand,spring) in springs.enumerated() {
            let weight = Double(weights[vertex * springs.count + strand])
            if weight < 0.001 { continue }
            x += weight * (spring.stiff.dx * (1 - soft) + spring.soft.dx * soft)
            y += weight * spring.vertical.dx
        }
        let scale = amplitude * motion
        p.x += (x * f.bodyRotationCosine + y * f.bodyRotationSine) * scale
        p.y += (-x * f.bodyRotationSine + y * f.bodyRotationCosine) * scale
        return p
    }
}
extension RigSecondaryDeformation.Frame {
    /// bodyFrames.ts headTilt (9619330da): the head's tilt in the picture, its roll on the body's lean and a figure's
    /// chest.
    public var headTilt: Double { (headRoll ?? 0) + bodyTilt }
    /// bodyFrames.ts bodyTilt: what the head tilts by in the picture beyond its own roll.
    public var bodyTilt: Double { atan2(bodyRotationSine,bodyRotationCosine) + (figure?.pose.chestAngle ?? 0) }
}
