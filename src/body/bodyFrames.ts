import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { CollarMotionPose } from '../clothes/collarRuntime'
import type { Anime25DHairSpringFrame } from '../hair/hairPhysics'
import type { HeadSilhouette, HeadTurn } from '../head/headTurn'
import type { Anime25DShellRotation } from '../head/shellDeformation'
import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DBodyDriving } from '../motion/driving'
import type { Anime25DMotionEnvelopeProfile } from '../motion/motionEnvelope'
import type { Anime25DPlayback, Anime25DShellProfile } from '../package/types'
import type { Anime25DRenderFrame } from '../render/renderer'
import type { LayerJelly } from '../stage/layerFrameDeformation'
import type { Anime25DSecondaryDeformationFrame } from '../stage/secondaryDeformation'
import type { BodyBinding, JellyPart } from './bodyBinding'
import type {
  ChestDeformationRegion,
  ChestDynamicsTuning,
  ChestMotionGeometry,
} from './chestPhysics'
import type { FigureBody } from './figureSkeleton'
import type { JellyElement } from './jellyVolume'
import type { Anime25DStanding } from './standing'
import type {
  Anime25DTorsoShellRotation,
  Anime25DTorsoYawState,
} from './torsoDeformation'
import { ArmChoreography, HANGING_ARM, resolveDirectedArmIntent } from '../arms/armChoreography'
import { ArmDrape, ArmPendulum, ArmSegment, BUST_ARM_SWING, FIGURE_ARM_SWING, FOREARM, HAND, REACH } from '../arms/armPendulum'
import { writeCollarMotion } from '../clothes/collarRuntime'
import {
  createJawMotionState,
  jawMotionTarget,
  stepJawMotion,
} from '../face/jawMotion'
import { writeHairHang } from '../hair/hairHang'
import { stepAnime25DHairLayerSprings } from '../hair/hairPhysics'
import { writeHairRootMotion } from '../hair/hairRootMotion'
import { stepHairTails } from '../hair/hairTails'
import { createHeadTurn, updateHeadTurn } from '../head/headTurn'
import { writePoseCorrectionWeights } from '../head/poseCorrections'
import { BODY_ROLL_RADIANS, headRollRadians } from '../head/poseScale'
import { writeAnime25DShellRotation } from '../head/shellDeformation'
import { writeAnime25DLayerGlobalTransform } from '../stage/layerTransform'
import { deformAnime25DSecondaryPoint, shellTurnBlend } from '../stage/secondaryDeformation'
import { measureBody, measureBodyLayers } from './bodyBinding'
import { applyBodyLift, BodyLiftResponse } from './bodyLift'
import { bodyTurnAmount, headRidesBody } from './bodyTurnKeyforms'
import {
  carryChestSpring,
  chestBodyExcitationY,
  chestBreathResidual,
  chestBreathTargetY,
  chestFollowMix,
  chestMotionTarget,
  chestResponseMix,
  createChestSpringState,
  stepChestSpring,
  topwearMotionAtChest,
} from './chestPhysics'
import {
  chestVolumeStretch,
  HEAD_JELLY,
  JellyVolume,
} from './jellyVolume'
import { anime25DTorsoNeckOffsetX, anime25DTorsoYawFollow, FIGURE_BODY_YAW, stepAnime25DTorsoShellRotation } from './torsoDeformation'

/** How fast the breath eases out and back in when `breathing` is switched (per second), and where it counts as there. */
const BREATH_EASE_RATE = 3
const BREATH_SETTLED = 1e-4

/**
 * The figure's body between the composed driver and the drawn layers: head, torso and
 * shell pose, breath, the chest spring, the jaw, hanging arms, soft volumes
 * and hair springs. It writes the frames every layer's deformation reads;
 * the player owns the GPU, the mouth and the layers themselves.
 */
export class Anime25DBodyFrames {
  private shellProfile!: Anime25DShellProfile
  private anchors!: Anime25DPlayback['anchors']
  private chestProfile!: Anime25DPlayback['chestProfile']
  /** The frame the secondary (body, shell, hair) deformation of every layer reads. */
  secondaryDeformationFrame!: Anime25DSecondaryDeformationFrame
  collarMotion!: CollarMotionPose
  /** How deep the neck sits, for the collar's aperture mesh. */
  neckDepth = 0

  private readonly deformationPoint = { x: 0, y: 0 }
  private headTurn: HeadTurn = createHeadTurn(null)
  private readonly shellRotation: Anime25DShellRotation = {
    active: false,
    yawCosine: 1,
    yawSine: 0,
    pitchCosine: 1,
    pitchSine: 0,
  }

  private readonly torsoYaw: Anime25DTorsoYawState = { value: 0, velocity: 0 }
  /** How far the body rises and leans with a nod, raised arms and the breath: shares, the same on any package. */
  private readonly bodyLiftResponse = new BodyLiftResponse()
  private readonly bodyPitchResponse = new BodyLiftResponse()
  private readonly bodyLiftField = { centerX: 0, upperY: 0, lowerY: 1, amount: 0, pitch: 0, depth: 0, shoulderY: 0 }

  /** Each sleeve hangs from its shoulder; its swing is simulated, not authored. */
  private readonly armPendulums = { L: new ArmPendulum(1), R: new ArmPendulum(-1) } as const

  /** Splits the shared arm intent into what each arm does. */
  private readonly armChoreography = new ArmChoreography()
  private readonly armElbows = { L: false, R: false }
  private readonly armDrapes = { L: new ArmDrape(), R: new ArmDrape() } as const
  /** A forearm below a found elbow swings on after its upper arm. */
  private readonly forearms = { L: new ArmSegment(FOREARM), R: new ArmSegment(FOREARM) } as const
  /** A hand below a found wrist swings on after its forearm. */
  private readonly hands = { L: new ArmSegment(HAND), R: new ArmSegment(HAND) } as const
  /** How far each forearm has come forward. */
  private readonly reaches = { L: new ArmSegment(REACH), R: new ArmSegment(REACH) } as const

  private readonly armJoint = { x: 0, y: 0, reach: 0 }
  /** Each shoulder as the arm step last found it, for what else hangs there. */
  private readonly shoulders = { L: { x: 0, y: 0, found: false }, R: { x: 0, y: 0, found: false } }

  /** The head is one soft volume: it squashes and stretches about the chin. */
  private readonly headJelly = new JellyVolume(HEAD_JELLY)
  private headJellyElement: JellyElement | null = null
  /** A package's layers have been taken before: the next is taken in place of it, not first. */
  private moved = false
  /** A package was just taken in place of another: its hair and hanging ornaments start hanging still. */
  private hangsStill = false
  /** Each hanging sleeve wobbles in its own volume as well. */
  private jellyParts = new Map<Anime25DGpuLayer, JellyPart>()
  private readonly jellyAnchor = { x: 0, y: 0 }
  private readonly headWorldTransform = new Float32Array(9)

  private readonly torsoShellRotation: Anime25DTorsoShellRotation = {
    active: false,
    yawCosine: 1,
    yawSine: 0,
  }

  private shellActivation = 0
  /**
   * How much of the breath comes through: 1 while `breathing` is on, easing to 0 (mid-breath) while it is off. The
   * first substep takes it as the driver has it, so a figure that starts with `breathing` off starts still.
   */
  private breathWeight = 1
  private breathStarted = false
  private hairSpringFrame!: Anime25DHairSpringFrame

  private readonly chest = createChestSpringState()
  private readonly chestTarget = { x: 0, y: 0 }
  private readonly chestSpringTarget = { x: 0, y: 0 }
  private readonly chestParentTarget = { x: 0, y: 0 }
  /** What moved the chest at its last step (`breath`, breathResidual), from which another package's targets follow. */
  private readonly chestDrive = { headYaw: 0, headPitch: 0, headRoll: 0, bodyLean: 0, breath: 0 }
  private chestDynamics!: ChestDynamicsTuning
  private chestGeometry!: ChestMotionGeometry
  private chestRegion!: ChestDeformationRegion
  private readonly jaw = createJawMotionState()
  private jawTravel = 0
  /** A full figure's stance on its ground; a bust has none. */
  private standing: Anime25DStanding | null = null
  /** A keyed body turn (bodyTurnKeyforms); without one the torso is a cylinder. */
  /** The share of the torso's turn its body keys show; null without body keys. */
  private bodyKeyShare: number | null = null
  /** A standing figure's bones (figureSkeleton); a bust has none. */
  private figure: FigureBody | null = null

  constructor(
    /** The composed driver; the body only reads it. */
    private readonly current: Anime25DDriver,
    /** The render frame, whose body pivot and roll the body writes. */
    private readonly renderFrame: Anime25DRenderFrame,
    /** What drives the figure, whose directed controls the body's own posture gives way to. */
    private readonly driving: Anime25DBodyDriving,
  ) {}

  /**
   * Measures a new package: anchors, chest, jaw travel and the frames built on them. The body keeps the package it
   * has until bind() takes this one.
   */
  measure(playback: Anime25DPlayback, motionEnvelopeProfile: Anime25DMotionEnvelopeProfile): BodyBinding {
    return measureBody({ current: this.current, shellRotation: this.shellRotation, torsoShellRotation: this.torsoShellRotation }, playback, motionEnvelopeProfile)
  }

  /**
   * Takes a measured package: from here on the body moves it. Its rise and lean, its arms, its chest and its
   * head's volume go on moving as they were, from where this package's shoulders, chest and chin are and at its size.
   */
  bind(binding: BodyBinding): void {
    const chestScale = this.chestProfile?.enabled ? Math.max(0.01, this.anchors.faceScale) : Number.NaN
    this.anchors = binding.anchors
    this.figure = binding.figure
    this.shellProfile = binding.shellProfile
    this.bodyKeyShare = binding.bodyKeyShare
    this.chestProfile = binding.chestProfile
    this.neckDepth = binding.neckDepth
    this.jawTravel = binding.jawTravel
    this.chestDynamics = binding.chestDynamics
    this.chestRegion = binding.chestRegion
    this.chestGeometry = binding.chestGeometry
    this.secondaryDeformationFrame = binding.secondaryDeformationFrame
    this.standing = binding.standing
    this.collarMotion = binding.collarMotion
    this.hairSpringFrame = binding.hairSpringFrame
    this.armPendulums.L.changeSupport()
    this.armPendulums.R.changeSupport()
    this.writeChestTargets(binding.faceScale)
    // A chest that did not move, or is not to, says nothing of how the next one moves: it starts at rest.
    carryChestSpring(this.chest, binding.chestEnabled ? Math.max(0.01, binding.faceScale) / chestScale : Number.NaN,
      this.chestSpringTarget.x, this.chestSpringTarget.y)
    const layers = binding.layers
    if (!layers) return
    this.headJelly.changeElement(this.headJellyElement?.length, layers.headJellyElement?.length)
    // Each sleeve's volume is made anew, at rest. On a standing figure taken in place of another package, it does not
    // start from where the first step finds its shoulder either: her bones are posed only as that step ends, her lean
    // held (Anime25DStanding). A bust's are posed already, and her sleeves sense that step as ever. So do a standing
    // figure's on her first package: her lean eases in from none (poseResponse), and the first step finds her all but
    // unleant.
    if (this.moved && this.standing) {
      for (const part of layers.jellyParts.values()) part.volume.takeUnposed()
    }
    // Nor does what else of hers is made anew start at rest, or as drawn, to be flung toward where the pose she is taken
    // in holds it: her skirt and knees, her parts' sway, her hair and what hangs from her start held there, still. Her
    // first package's start as ever.
    if (this.moved) {
      this.standing?.settleNext()
      this.figure?.sways.takeUnposed()
      this.hangsStill = true
    }
    this.moved = true
    this.headTurn = layers.headTurn
    this.jellyParts = layers.jellyParts
    this.headJellyElement = layers.headJellyElement
  }

  /** Measures the package's compiled layers into its binding: the head turn's silhouette and the soft volumes. */
  measureLayers(binding: BodyBinding, layers: readonly Anime25DGpuLayer[], headSilhouette: HeadSilhouette | null, keyedHead = false): void {
    measureBodyLayers(binding, layers, headSilhouette, keyedHead)
  }

  /** The pose corrections are weighed against this frame. */
  poseCorrectionDriver(): Readonly<Anime25DDriver> {
    return this.current
  }

  /** The share of a pose correction's push the head shows this frame. */
  poseCorrectionGain(): number {
    const frame = this.secondaryDeformationFrame
    return frame.shellProfile.enabled ? shellTurnBlend(frame) : 0
  }

  jawDrop(): number {
    return this.jaw.value * this.jawTravel
  }

  jawOpen(): number {
    return Math.max(0, this.jaw.value)
  }

  /** The head's soft volume while physics runs, and how far it is squashed. */
  headJellyFor(physics: boolean): JellyElement | null {
    return physics ? this.headJellyElement : null
  }

  headStretch(): number {
    return this.headJelly.stretch
  }

  /** The breath's swing about mid-breath at `time`, as much of it as `breathing` lets through. */
  private breathResidual(time: number): number {
    return chestBreathResidual(time) * this.breathWeight
  }

  /** A hanging sleeve's soft volume. */
  jellyFor(layer: Anime25DGpuLayer): LayerJelly | undefined {
    return this.jellyParts.get(layer)
  }

  /** Posture after the driver moved: torso yaw, the shell coming in, lift and pitch. */
  stepPosture(dt: number, time: number): void {
    this.shellActivation = Math.min(1, this.shellActivation + dt * 8)
    const breathWanted = this.current.breathing ? 1 : 0
    if (!this.breathStarted) {
      this.breathStarted = true
      this.breathWeight = breathWanted
    }
    else if (this.breathWeight !== breathWanted) {
      const eased = this.breathWeight + (breathWanted - this.breathWeight) * (1 - Math.exp(-BREATH_EASE_RATE * dt))
      this.breathWeight = Math.abs(eased - breathWanted) < BREATH_SETTLED ? breathWanted : eased
    }
    stepAnime25DTorsoShellRotation(
      this.torsoYaw,
      // The head's own turn: what it took from the directed torso turn is not followed back.
      this.current.headYaw - this.current.torsoTurn * headRidesBody(this.bodyKeyShare, this.secondaryDeformationFrame.keyedHead === true),
      this.current.bodyLean,
      dt,
      this.torsoShellRotation,
      anime25DTorsoYawFollow(this.shellProfile.torso, this.current.torsoFollow),
      this.current.torsoTurn,
      this.driving.directedBodyWeight('torsoTurn'),
      this.figure ? FIGURE_BODY_YAW : undefined,
    )
    // Explicit posture can be directed independently. A nod, the arms and the breath (torsoBreath, talking,
    // singing) also recruit the upper body, without adding an unrelated periodic oscillator.
    this.bodyLiftResponse.step(Math.max(-1, Math.min(1,
      this.current.headPitch * 0.45 + this.current.armY * 0.2 +
      (this.current.torsoBreath || this.current.talking || this.current.singing ? this.breathResidual(time) * 0.7 : 0),
    )), dt)
    this.bodyPitchResponse.step(Math.max(-1, Math.min(1,
      this.current.headPitch * 0.35,
    )), dt)
  }

  /** The torso's own turn this frame. */
  torsoTurn(): number { return this.torsoYaw.value }

  /** Where `chestDrive` carries this package's chest and its top there, and where its spring goes with the body's push. */
  private writeChestTargets(faceScale = this.anchors.faceScale): void {
    const drive = this.chestDrive
    const chestTarget = chestMotionTarget(drive, faceScale, this.chestTarget)
    chestTarget.y += chestBreathTargetY(drive.breath, faceScale, this.chestDynamics.breathMotionScale)
    this.chestSpringTarget.x = chestTarget.x
    this.chestSpringTarget.y =
      chestTarget.y + chestBodyExcitationY(drive.bodyLean, faceScale, this.chestDynamics.bodyExcitationScale)
    topwearMotionAtChest(drive, this.chestGeometry, this.chestParentTarget)
  }

  /** One physics substep: jaw, chest, hair roots and springs, arms, soft volumes. The wind comes round in `loop` seconds (0: never). */
  updateSprings(dt: number, layers: readonly Anime25DGpuLayer[], time: number, loop = 0): void {
    const anchors = this.anchors
    const e = this.current
    stepJawMotion(this.jaw, jawMotionTarget(e, this.driving.jawBoost), dt)
    const chestProfile = this.chestProfile
    if (chestProfile.enabled) {
      const drive = this.chestDrive
      drive.headYaw = e.headYaw
      drive.headPitch = e.headPitch
      drive.headRoll = e.headRoll
      drive.bodyLean = e.bodyLean
      drive.breath = this.breathResidual(time)
      this.writeChestTargets()
      stepChestSpring(
        this.chest,
        this.chestSpringTarget.x,
        this.chestSpringTarget.y,
        dt,
        this.chestDynamics.frequencyScale,
        this.chestDynamics.dampingScale,
      )
    }
    const hairSpringFrame = this.hairSpringFrame
    hairSpringFrame.enabled = e.physics
    hairSpringFrame.wind = e.hairWind
    hairSpringFrame.frontSoft = e.fhSoft
    hairSpringFrame.rearSoft = e.soft
    if (e.physics) {
      this.prepareHeadFrame(time)
      for (const layer of layers) {
        const roots = layer.hairRoots
        if (!roots) continue
        if (roots.deformation.poseCorrections) writePoseCorrectionWeights(roots.deformation.poseCorrections, e)
        writeHairRootMotion(roots, this.secondaryDeformationFrame,
          anchors.bodyPivot.x, anchors.bodyPivot.y,
          this.renderFrame.bodyRotationCosine, this.renderFrame.bodyRotationSine, this.bodyLiftField)
        if (roots.deformation.hairHang) writeHairHang(roots.deformation.hairHang, this.secondaryDeformationFrame, this.bodyTilt())
      }
    }
    if (this.hangsStill) {
      this.hangsStill = false
      // Without physics they are drawn where her pose holds them anyway: left to hang still, they would wait for it.
      if (e.physics) {
        for (const layer of layers) {
          for (const spring of layer.springs ?? []) spring.chain.hanging = 2
          layer.earwearPhysics?.hangStill()
          if (layer.attachment || layer.neckwearBridge) layer.piecePhysics?.hangStill()
        }
      }
    }
    hairSpringFrame.time = time
    hairSpringFrame.loop = loop
    stepAnime25DHairLayerSprings(layers, hairSpringFrame, dt)
    for (const layer of layers) {
      if (layer.hairTails) stepHairTails(layer.hairTails, e.headYaw, dt, e.physics)
    }
    this.stepArms(dt, layers, time)
    this.figure?.stepParts(dt, e.bodyLean, e.physics)
    this.stepJelly(dt)
    if (this.standing) this.secondaryDeformationFrame.standing = this.standing.step(dt, this.current.bodyLean, this.current.physics, this.figure?.pitch?.hipsAcross, this.figure?.pitch?.hipsDown)
  }

  /** Shared primary pose for physics substeps and the final visible mesh. */
  prepareHeadFrame(time: number): void {
    const e = this.current
    const frame = this.secondaryDeformationFrame
    const anchors = this.anchors
    const breath = 0.5 + this.breathResidual(time)
    const breathHead = 0.5 + 0.5 * Math.sin((time * Math.PI * 2) / 3.4 - 0.6) * this.breathWeight
    const faceHeight = anchors.face.y1 - anchors.face.y0
    const span = Math.max(1, anchors.bodyPivot.y - anchors.neckBottom)
    const recruited = this.bodyPitchResponse.value * (1 - this.driving.directedBodyWeight('torsoPitch'))
    Object.assign(this.bodyLiftField, {
      centerX: anchors.neckPivot.x,
      upperY: anchors.neckBottom + Math.min(faceHeight * 0.65, span * 0.5),
      lowerY: anchors.bodyPivot.y,
      // Directed pose is already continuous in driverComposition: don't filter it
      // a second time here. Only the automatic body recruitment has a spring.
      amount: Math.max(-1, Math.min(1, e.bodyLift + this.bodyLiftResponse.value * (1 - this.driving.directedBodyWeight('torsoRise')))) * Math.min(faceHeight * 0.05, span * 0.035),
      // A bust's posture is its shader's 2D correction; a figure leans in depth on its bones (figurePitch).
      pitch: this.figure ? 0 : Math.max(-1, Math.min(1, e.bodyPitch + recruited)) * 0.18,
      depth: this.shellProfile.torso.enabled ? Math.min(this.shellProfile.torso.radiusZ, span * 0.45) : 0,
      shoulderY: anchors.neckBottom,
    })
    this.renderFrame.bodyLift = this.bodyLiftField
    frame.headAngleY = e.headPitch
    frame.headRollAngle = headRollRadians(e.headRoll)
    frame.headRotationCosine = Math.cos(frame.headRollAngle)
    frame.headRotationSine = Math.sin(frame.headRollAngle)
    frame.bodyBreathOffset = breath * 2
    frame.headBreathOffset = breathHead * 1.6
    frame.specialHeadOffset = this.driving.stickerFaceMotion
      ? (this.driving.stickerFaceMotion.maniacHeadPulse * 80 +
          this.driving.stickerFaceMotion.sillyHeadPulse * 8 +
          this.driving.stickerFaceMotion.lovestruckHeadPulse * 5) * this.driving.stickerFaceHeadShare * anchors.faceScale
      : 0
    frame.breath = breath
    frame.shellBlend = this.shellProfile.blend * this.shellActivation
    frame.shellActivation = this.shellActivation
    // A figure turns on the whole cylinder (playbackBodyKeys); a bust's shell is a partial guess.
    frame.torsoShellBlend = this.shellProfile.enabled && this.shellProfile.torso.enabled
      ? (this.figure ? this.shellActivation : frame.shellBlend * this.shellProfile.torso.blend) : 0
    if (this.bodyKeyShare !== null) frame.bodyTurn = bodyTurnAmount(this.torsoShellRotation, this.shellActivation, this.bodyKeyShare)
    frame.torsoNeckOffsetX = anime25DTorsoNeckOffsetX(anchors.neckPivot.x, this.shellProfile.torso, this.torsoShellRotation, frame.torsoShellBlend)
    writeAnime25DShellRotation(e.headYaw, e.headPitch, this.shellRotation)
    updateHeadTurn(this.headTurn, e.headYaw, e.headPitch)
    this.renderFrame.bodyPivotX = anchors.bodyPivot.x
    this.renderFrame.bodyPivotY = anchors.bodyPivot.y
    this.renderFrame.bodyBendHeight = frame.bodyBendHeight ?? 0
    // With bones, they sway the figure as each layer's own deformation ends.
    // ...and lean it in depth: as directed, and a little as its head nods (looking down, in).
    this.figure?.step(e.bodyLean, this.standing?.frame, e.bodyPitch, -recruited, this.torsoShellRotation, frame.torsoShellBlend, e.torsoTurn)
    const lean = this.figure ? 0 : e.bodyLean * BODY_ROLL_RADIANS
    this.renderFrame.bodyRotationCosine = Math.cos(lean)
    this.renderFrame.bodyRotationSine = Math.sin(lean)
    frame.bodyRotationCosine = this.renderFrame.bodyRotationCosine
    frame.bodyRotationSine = this.renderFrame.bodyRotationSine
  }

  /** The chest's place and swing in this frame, for the torso deformation. */
  prepareChestFrame(time: number): void {
    const e = this.current
    const fs = this.anchors.faceScale
    const breathResidual = this.breathResidual(time)
    const chestCy = this.chestRegion.centerY
    const chestRx = this.chestRegion.radiusX
    const chestRy = this.chestRegion.radiusY
    const chestMotionMix = chestResponseMix(
      e.bust,
      this.chestDynamics.responseScale,
    )
    const chestFollow = chestFollowMix(e.bust, this.chestDynamics.followScale)
    const chestCenterY = chestCy + (e.bustY - 1) * 70 * fs
    const chestOffsetX =
      (this.chestTarget.x - this.chestParentTarget.x) * chestFollow +
      this.chest.offsetX * chestMotionMix * this.chestDynamics.inertiaGain
    const chestOffsetY =
      (this.chestTarget.y - this.chestParentTarget.y) * chestFollow +
      this.chest.offsetY * chestMotionMix * this.chestDynamics.inertiaGain
    const inverseChestRx = 1 / chestRx
    const inverseChestRy = 1 / chestRy
    const secondaryDeformationFrame = this.secondaryDeformationFrame
    secondaryDeformationFrame.chestMotionCenterY = chestCenterY
    if (secondaryDeformationFrame.torsoChestShape) {
      secondaryDeformationFrame.torsoChestShape.centerY = chestCenterY
    }
    secondaryDeformationFrame.inverseChestRadiusX = inverseChestRx
    secondaryDeformationFrame.inverseChestRadiusY = inverseChestRy
    secondaryDeformationFrame.chestOffsetX = chestOffsetX
    secondaryDeformationFrame.chestOffsetY = chestOffsetY
    secondaryDeformationFrame.chestStretch = e.physics
      ? chestVolumeStretch(this.chest.offsetY * chestMotionMix * this.chestDynamics.inertiaGain, chestRy) *
        this.chestDynamics.volumeScale
      : 0
    secondaryDeformationFrame.chestVolumeScale =
      1 + breathResidual * this.chestDynamics.breathVolumeScale
  }

  /** The collar follows the head and torso the same way their layers do. */
  prepareCollarMotion(): CollarMotionPose {
    return writeCollarMotion(this.collarMotion, this.current, this.secondaryDeformationFrame)
  }

  /** Where a point drawn on the head is now, head carry and body lean included. */
  headPointNow(x: number, y: number): { x: number; y: number } {
    this.writeHeadWorldTransform(this.headWorldTransform)
    this.headWorldPoint(x, y, this.jellyAnchor)
    return this.jellyAnchor
  }

  private stepJelly(dt: number): void {
    const element = this.headJellyElement
    if (!element) return
    const dynamic = this.current.physics
    this.writeHeadWorldTransform(this.headWorldTransform)
    // Directions in the drawing turn with the head and body roll.
    const roll = this.headTilt()
    const downX = -Math.sin(roll)
    const downY = Math.cos(roll)
    this.headWorldPoint(element.anchorX, element.anchorY, this.jellyAnchor)
    this.headJelly.step(this.jellyAnchor.x, this.jellyAnchor.y, -downX, -downY, element.length, dt, dynamic)
    for (const part of this.jellyParts.values()) {
      const shoulder = this.shoulders[part.side]
      if (!shoulder.found) continue
      part.volume.step(shoulder.x, shoulder.y, downX, downY, part.element.length, dt, dynamic)
    }
  }

  /** The head's tilt in the picture: its roll on the body's lean and a figure's chest. */
  private headTilt(): number {
    return (this.secondaryDeformationFrame.headRollAngle ?? 0) + this.bodyTilt()
  }

  /** What the head tilts by in the picture beyond its own roll: the body's lean and a figure's chest. */
  private bodyTilt(): number {
    const frame = this.secondaryDeformationFrame
    return Math.atan2(frame.bodyRotationSine, frame.bodyRotationCosine) + (this.figure?.pose.chestAngle ?? 0)
  }

  private writeHeadWorldTransform(m: Float32Array): void {
    const f = this.secondaryDeformationFrame
    writeAnime25DLayerGlobalTransform({
      headFollow: 1, headRotationCosine: f.headRotationCosine,
      headRotationSine: f.headRotationSine, neckPivotX: f.neckPivotX,
      neckPivotY: f.neckPivotY, faceScale: f.faceScale,
      headYaw: this.current.headYaw, headPitch: f.headAngleY, depthOffset: 0.3,
      faceCenterY: f.faceCenterY, specialOffsetY: f.specialHeadOffset,
      breathOffset: f.headBreathOffset,
    }, m)
    m[6] += f.torsoNeckOffsetX
    // The head hangs from the chest.
    this.figure?.carryHead(m)
  }

  /** A head point through `headWorldTransform`, then the body lean the shoulders take. */
  private headWorldPoint(x: number, y: number, out: { x: number; y: number }): void {
    const m = this.headWorldTransform
    const frame = this.renderFrame
    const px = m[0] * x + m[3] * y + m[6] - frame.bodyPivotX
    const py = m[1] * x + m[4] * y + m[7] - frame.bodyPivotY
    out.x = frame.bodyPivotX + px * frame.bodyRotationCosine - py * frame.bodyRotationSine
    out.y = frame.bodyPivotY + px * frame.bodyRotationSine + py * frame.bodyRotationCosine
    applyBodyLift(out, this.bodyLiftField)
  }

  private stepArms(dt: number, layers: readonly Anime25DGpuLayer[], time: number): void {
    const e = this.current
    const frame = this.secondaryDeformationFrame
    if (!e.physics) this.prepareHeadFrame(time)
    // Which way is down for an arm: the chest it hangs from.
    const bodyRoll = this.figure ? this.figure.pose.chestAngle : e.bodyLean * BODY_ROLL_RADIANS
    const swing = this.figure ? FIGURE_ARM_SWING : BUST_ARM_SWING
    const sleeves = {
      L: layers.find((layer) => layer.secondaryDeformation.arm && layer.secondaryDeformation.handwearSide === 'L'),
      R: layers.find((layer) => layer.secondaryDeformation.arm && layer.secondaryDeformation.handwearSide === 'R'),
    }
    this.armElbows.L = Boolean(sleeves.L?.secondaryDeformation.arm?.elbow)
    this.armElbows.R = Boolean(sleeves.R?.secondaryDeformation.arm?.elbow)
    const choreography = this.armChoreography
    choreography.step(
      {
        open: e.armY,
        sway: e.armPos,
        headTurn: e.headYaw,
        dynamic: e.physics,
      },
      this.armElbows,
      dt,
    )
    for (const side of ['L', 'R'] as const) {
      const joint = this.writeArmJoint(sleeves[side]) ? this.armJoint : null
      const shoulder = this.shoulders[side]
      shoulder.found = joint !== null
      shoulder.x = this.armJoint.x
      shoulder.y = this.armJoint.y
      const own = choreography[side]
      const raiseShare = this.driving.directedBodyWeight(side === 'L' ? 'leftArmRaise' : 'rightArmRaise')
      const swingShare = this.driving.directedBodyWeight(side === 'L' ? 'leftArmSwing' : 'rightArmSwing')
      const [raised, swung] = side === 'L' ? [e.armRaiseL, e.armSwingL] : [e.armRaiseR, e.armSwingR]
      // A standing figure's arms hang and go as the body carries them (HANGING_ARM).
      const intent = this.figure ? HANGING_ARM
        : resolveDirectedArmIntent(own, e.armPos, raised, swung, raiseShare, swingShare, this.armElbows[side])
      const input = { ...swing, open: intent.open, sway: intent.sway, bodyRoll, dynamic: e.physics }
      const angle = this.armPendulums[side].step(input, joint, dt)
      const drape = this.armDrapes[side].step(angle, input.bodyRoll, input.dynamic, dt)
      // Away from the body is the arm's own outward turn.
      const outward = side === 'L' ? 1 : -1
      const forearm = this.forearms[side].step(angle, input.bodyRoll, input.dynamic, dt, outward * intent.bend)
      const hand = this.hands[side].step(angle + forearm, input.bodyRoll, input.dynamic, dt)
      const reach = Math.max(0, this.reaches[side].step(0, 0, input.dynamic, dt, intent.reach))
      if (side === 'L') {
        frame.armAngleL = angle
        frame.armDrapeL = drape
        frame.forearmL = forearm
        frame.handL = hand
        frame.reachL = reach
      } else {
        frame.armAngleR = angle
        frame.armDrapeR = drape
        frame.forearmR = forearm
        frame.handR = hand
        frame.reachR = reach
      }
    }
  }

  /** The shoulder joint after all primary motion, including the shader's body roll. */
  private writeArmJoint(layer: Anime25DGpuLayer | undefined): boolean {
    const binding = layer?.secondaryDeformation
    if (!layer || !binding?.arm || !binding.armMesh) return false
    const vertex = binding.armMesh.jointVertex
    const restX = layer.rest[vertex * 2]
    const restY = layer.rest[vertex * 2 + 1]
    const point = this.deformationPoint
    point.x = restX
    point.y = restY
    deformAnime25DSecondaryPoint(point, restX, restY, vertex, binding, this.secondaryDeformationFrame)
    const x = binding.arm.pivotX + point.x - restX
    const y = binding.arm.pivotY + point.y - restY
    const { bodyPivotX, bodyPivotY, bodyRotationCosine: c, bodyRotationSine: s } = this.renderFrame
    this.armJoint.x = bodyPivotX + (x - bodyPivotX) * c - (y - bodyPivotY) * s
    this.armJoint.y = bodyPivotY + (x - bodyPivotX) * s + (y - bodyPivotY) * c
    applyBodyLift(this.armJoint, this.bodyLiftField)
    this.armJoint.reach = binding.arm.reach
    return true
  }
}
