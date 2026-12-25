import Foundation

/// player.ts updateSprings and the physical part of deform. Retain this owner across attention changes.
/// Layer geometry/material ownership and remaining contact constraints are outside this coordinator.
public struct RigPhysicalMotion: Sendable {
    public struct Configuration: Decodable, Sendable {
        public var face, mouth: RigFacialAnchor
        public var faceScale: Double, neckPivot: RigBodyAnchors.Point, bodyPivot: RigBodyAnchors.Point
        public var mouthProfile: RigMouthProfile, chestProfile: RigChestProfile, topwearDepth: Double
    }
    /// One substep's driving, read by `RigSceneMotion.step` (a StageFrame in the Rust player).
    public struct Input: Sendable {
        public var driver: RigDriver, time: Double, jawEmphasis: Double, shellActivation: Double, torsoRotation: RigTorso.Rotation
        public var stylized: RigStylizedSample?, stylizedHeadShare: Double
        public var bodyPosture = RigBodyLift.Motion()
        /// How much of each independently directed body control is directed (`directedAuthority`), by the driver key
        /// it moves: `torsoTurn`, `bodyLift`, `bodyPitch`, `armRaiseL`/`R`, `armSwingL`/`R`. None is undirected.
        public var directedAuthority: [RigDriver.Key:Double] = [:]
        /// The loop a modelled arm's held sway and wave and the breeze come round in, seconds; 0 for none
        /// (`RigFigurePlayer.setLoop`).
        public var loopSeconds = 0.0
        /// Her driver at a time, everything else at rest: no jaw emphasis, no shell turned on, no sticker face, nothing directed.
        public init(driver: RigDriver, time: Double, jawEmphasis: Double = 0, shellActivation: Double = 0, torsoRotation: RigTorso.Rotation = .init(yaw: 0),
                    stylized: RigStylizedSample? = nil, stylizedHeadShare: Double = 1, bodyPosture: RigBodyLift.Motion = .init(), directedAuthority: [RigDriver.Key:Double] = [:]) {
            self.driver = driver; self.time = time; self.jawEmphasis = jawEmphasis; self.shellActivation = shellActivation; self.torsoRotation = torsoRotation
            self.stylized = stylized; self.stylizedHeadShare = stylizedHeadShare; self.bodyPosture = bodyPosture; self.directedAuthority = directedAuthority
        }
    }
    public struct JawPresentation: Codable, Sendable {
        public let jawDrop, jawOpen: Double
        public func write(to frame: inout RigMouthDeformation.Frame) { frame.jawDrop = jawDrop; frame.jawOpen = jawOpen }
    }
    public private(set) var configuration: Configuration
    public private(set) var jaw = RigJawMotion(), chest = RigChestPhysics.Spring(), softBody: RigSoftBodyMotion
    public private(set) var chestTarget = SIMD2<Double>.zero, chestSpringTarget = SIMD2<Double>.zero, chestParentTarget = SIMD2<Double>.zero
    /// What moved the chest at its last step (`breath`, breathResidual), from which another package's targets follow.
    private struct ChestDrive: Sendable { var head = RigChestPhysics.MotionDriver(angleX: 0,angleY: 0,angleZ: 0,body: 0), breath = 0.0 }
    private var chestDrive = ChestDrive()
    public private(set) var dynamics: RigChestPhysics.Dynamics, field: RigChestPhysics.SpatialField, geometry: RigChestPhysics.MotionGeometry
    public private(set) var jawTravel: Double
    /// bodyFrames.ts `breathWeight`: how much of the breath comes through, 1 while `breathing` is on, easing to 0
    /// (mid-breath) while it is off; nil until the first step, which takes it as the driver has it.
    public private(set) var breathWeight: Double?
    /// How fast the breath eases out and back in (per second), and where it counts as there (`BREATH_EASE_RATE`).
    static let breathEaseRate = 3.0, breathSettled = 1e-4
    public init(configuration: Configuration, frame: inout RigSecondaryDeformation.Frame, layers: [RigSoftBodyMotion.Layer]) throws {
        try Self.validate(configuration)
        self.configuration = configuration; softBody = try .init()
        field = RigChestPhysics.spatialField(configuration.chestProfile); dynamics = RigChestPhysics.dynamics(configuration.chestProfile,field: field)
        geometry = Self.geometry(configuration); jawTravel = RigJawMotion.travel(faceTop: configuration.face.y0,faceBottom: configuration.face.y1,profile: configuration.mouthProfile)
        bindFrame(&frame,layers: layers)
    }
    /// Asset changes recompute geometry/tuning and sleeve bindings; jaw, chest, head and arms go on moving as they were, at
    /// the new asset's size and from where its chest, chin and shoulders are.
    /// The caller supplies the newly bound primary frame and layer topology for the new asset.
    public mutating func bind(configuration: Configuration, frame: inout RigSecondaryDeformation.Frame, layers: [RigSoftBodyMotion.Layer]) throws {
        try Self.validate(configuration)
        let chestScale = self.configuration.chestProfile.enabled && configuration.chestProfile.enabled
            ? max(0.01,configuration.faceScale) / max(0.01,self.configuration.faceScale) : nil
        self.configuration = configuration; field = RigChestPhysics.spatialField(configuration.chestProfile)
        dynamics = RigChestPhysics.dynamics(configuration.chestProfile,field: field); geometry = Self.geometry(configuration)
        jawTravel = RigJawMotion.travel(faceTop: configuration.face.y0,faceBottom: configuration.face.y1,profile: configuration.mouthProfile)
        writeChestTargets()
        chest.carry(scale: chestScale,target: chestSpringTarget)
        bindFrame(&frame,layers: layers)
        // A standing figure's bones are posed only as the first step ends, her lean held; a bust's are posed already.
        if frame.standing != nil { softBody.takeUnposed() }
    }
    private mutating func bindFrame(_ frame: inout RigSecondaryDeformation.Frame, layers: [RigSoftBodyMotion.Layer]) {
        let c = configuration, p = c.chestProfile
        frame.chestCenterX = p.centerX; frame.chestRegionCenterY = p.centerY; frame.chestMotionCenterY = p.centerY; frame.chestRadiusY = p.radiusY
        frame.inverseChestRadiusX = 1 / p.radiusX; frame.inverseChestRadiusY = 1 / p.radiusY
        frame.chestOffsetX = 0; frame.chestOffsetY = 0; frame.chestField = field; frame.chestVolumeScale = 1
        frame.torsoChestShape = RigTorso.ChestShape.resolve(p,field: field)
        frame.armAngleL = 0; frame.armAngleR = 0; frame.armDrapeL = 0; frame.armDrapeR = 0
        frame.forearmL = 0; frame.forearmR = 0; frame.handL = 0; frame.handR = 0; frame.reachL = 0; frame.reachR = 0
        // applyPackage replaces the secondary frame; its optional stretch starts absent.
        frame.chestStretch = nil
        softBody.bind(faceCenterX: c.face.cx,faceTop: c.face.y0,faceBottom: c.face.y1,layers: layers)
    }
    /// Where `chestDrive` carries this package's chest and its top there, and where its spring goes with the body's push.
    private mutating func writeChestTargets() {
        let drive = chestDrive, scale = configuration.faceScale
        chestTarget = RigChestPhysics.motionTarget(drive.head,faceScale: scale)
        chestTarget.y += RigChestPhysics.breathTargetY(residual: drive.breath,faceScale: scale,motionScale: dynamics.breathMotionScale)
        chestSpringTarget.x = chestTarget.x
        chestSpringTarget.y = chestTarget.y + RigChestPhysics.bodyExcitationY(body: drive.head.body,faceScale: scale,scale: dynamics.bodyExcitationScale)
        chestParentTarget = RigChestPhysics.topwearMotion(drive.head,geometry: geometry)
    }
    public mutating func step(_ input: Input, elapsed: Double, frame: inout RigSecondaryDeformation.Frame,
                              hair: inout [RigHairMotion], layers: [RigSoftBodyMotion.Layer]) throws {
        let e = input.driver, c = configuration
        // stepPosture: the breath eases toward `breathing` before anything reads it.
        breathWeight = breath(after: e,elapsed: elapsed)
        jaw.step(target: RigJawMotion.target(e.jawMotionInput,emphasis: input.jawEmphasis),elapsed: elapsed)
        if c.chestProfile.enabled {
            chestDrive = .init(head: e.chestMotionInput,breath: RigChestPhysics.breathResidual(input.time) * breath(e))
            writeChestTargets()
            try chest.step(targetX: chestSpringTarget.x,targetY: chestSpringTarget.y,deltaSeconds: elapsed,frequencyScale: dynamics.frequencyScale,dampingScale: dynamics.dampingScale)
        }
        // updateSprings prepares enabled physics; stepArms prepares the disabled path.
        preparePrimary(input,frame: &frame)
        if e.phys {
            for i in hair.indices {
                hair[i].updatePoseCorrections(driver: e.poseCorrectionInput)
                try hair[i].step(frame: frame,bodyPivot: SIMD2(c.bodyPivot.x,c.bodyPivot.y),wind: e.hairWind,time: input.time,elapsed: elapsed,loop: input.loopSeconds)
            }
        } else {
            // Without her physics her hair's tails hang still, wherever her head turns.
            for i in hair.indices { hair[i].tails?.step(turn: e.angleX,elapsed: elapsed,swinging: false) }
        }
        softBody.step(driver: e,frame: &frame,bodyPivot: SIMD2(c.bodyPivot.x,c.bodyPivot.y),layers: layers,elapsed: elapsed,armIntent: .init(open: e.armY,sway: e.armPos,headTurn: e.angleX,dynamic: e.phys),directedAuthority: input.directedAuthority)
        // Then a floating figure's legs, the swaying parts, and her turn and lean coming after what was asked, after the
        // bones moved (bodyFrames.ts:331, FigureBody.stepParts). TS steps the head's jelly after this, here it is before (in
        // softBody): the same, as the jelly reads only the carry `step` posed, and what `stepParts` moves is read by the next
        // `step`, as the hair roots and the arms read it.
        frame.figure?.stepParts(elapsed: elapsed,body: e.body,dynamic: e.phys)
    }
    /// Run once before visible local vertices, after every physics substep has finished.
    @discardableResult public func prepareVisibleFrame(_ input: Input, frame: inout RigSecondaryDeformation.Frame) -> JawPresentation {
        preparePrimary(input,frame: &frame)
        let e = input.driver, p = configuration.chestProfile
        let response = RigChestPhysics.responseMix(bust: e.bust,scale: dynamics.responseScale), follow = RigChestPhysics.followMix(bust: e.bust,scale: dynamics.followScale)
        let centerY = p.centerY + (e.bustY - 1) * 70 * configuration.faceScale
        frame.chestMotionCenterY = centerY; frame.torsoChestShape?.centerY = centerY
        frame.inverseChestRadiusX = 1 / p.radiusX; frame.inverseChestRadiusY = 1 / p.radiusY
        frame.chestOffsetX = (chestTarget.x - chestParentTarget.x) * follow + chest.offsetX * response * dynamics.inertiaGain
        frame.chestOffsetY = (chestTarget.y - chestParentTarget.y) * follow + chest.offsetY * response * dynamics.inertiaGain
        frame.chestStretch = e.phys ? RigJellyVolume.chestStretch(lagY: chest.offsetY * response * dynamics.inertiaGain,radiusY: p.radiusY) * dynamics.volumeScale : 0
        frame.chestVolumeScale = 1 + RigChestPhysics.breathResidual(input.time) * breath(e) * dynamics.breathVolumeScale
        return .init(jawDrop: jaw.value * jawTravel,jawOpen: max(0,jaw.value))
    }
    private func preparePrimary(_ input: Input, frame: inout RigSecondaryDeformation.Frame) {
        let pitchShare = input.directedAuthority[.bodyPitch] ?? 0
        frame.bodyLift = input.bodyPosture.field(faceHeight: configuration.face.y1 - configuration.face.y0,centerX: configuration.neckPivot.x,
            neckBottom: frame.neckBottom,bodyPivotY: configuration.bodyPivot.y,torsoEnabled: frame.torsoProfile.enabled,radiusZ: frame.torsoProfile.radiusZ,directedLift: input.driver.bodyLift,directedPitch: input.driver.bodyPitch,liftShare: input.directedAuthority[.bodyLift] ?? 0,pitchShare: pitchShare,
            // A bust's posture is its shader's 2D correction; a figure leans in depth on its bones (bodyFrames.ts:354).
            pitches: frame.figure == nil)
        RigPrimaryMotion.prepare(&frame,driver: input.driver,time: input.time,shellActivation: input.shellActivation,torsoRotation: input.torsoRotation,stylized: input.stylized,stylizedHeadShare: input.stylizedHeadShare,breathWeight: breath(input.driver),
                                 recruited: input.bodyPosture.pitch.value * (1 - pitchShare))
    }
    /// The breath's weight now; before the first step, as the driver has it.
    public func breath(_ e: RigDriver) -> Double { breathWeight ?? (e.breathing ? 1 : 0) }
    /// The breath's weight the next step of `elapsed` with `e` comes to (bodyFrames.ts stepPosture): what a host steps
    /// `RigBodyLift.Motion` with before that step, as the reference lifts her with the weight of the same substep.
    public func breath(after e: RigDriver, elapsed: Double) -> Double {
        let wanted = e.breathing ? 1.0 : 0.0
        guard let w = breathWeight else { return wanted }
        if w == wanted { return w }
        let eased = w + (wanted - w) * (1 - exp(-Self.breathEaseRate * elapsed))
        return abs(eased - wanted) < Self.breathSettled ? wanted : eased
    }
    private static func geometry(_ c: Configuration) -> RigChestPhysics.MotionGeometry {
        .init(faceScale: c.faceScale,faceCenterY: c.face.cy,neckX: c.neckPivot.x,neckY: c.neckPivot.y,centerX: c.chestProfile.centerX,centerY: c.chestProfile.centerY,depth: c.topwearDepth)
    }
    private static func validate(_ c: Configuration) throws {
        try c.chestProfile.validate(canvasWidth: 32768,canvasHeight: 32768)
        try c.mouthProfile.validate(canvasWidth: 32768,canvasHeight: 32768)
        guard [c.face.x0,c.face.x1,c.face.y0,c.face.y1,c.face.cx,c.face.cy,c.mouth.x0,c.mouth.x1,c.mouth.y0,c.mouth.y1,c.mouth.cx,c.mouth.cy,c.faceScale,c.neckPivot.x,c.neckPivot.y,c.bodyPivot.x,c.bodyPivot.y,c.topwearDepth].allSatisfy(\.isFinite), c.faceScale > 0 else { throw FigureError.invalid(String(localized: "rigAsset.error.physicsAnchors", defaultValue: "物理绑定锚点无效")) }
    }
}
