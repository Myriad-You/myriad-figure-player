import type { CarriedPiece } from '../arms/armCarried'
import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Steps } from '../bind/steps'
import type { Anime25DPlaybackLayer } from '../package/types'
import type { Anime25DRenderFrame } from '../render/renderer'
import type { AtlasSource, CroppedLayerPixels } from '../render/webglRuntime'
import type { Anime25DSecondaryDeformationFrame } from '../stage/secondaryDeformation'
import type { Arm3DBakePass } from './arm3dBake'
import type { Anime25DWornPoint, Arm3DBone } from './arm3dCarry'
import type { Arm3DWear } from './arm3dLook'
import type { V3 } from './arm3dMath'
import type { Arm3DPose, Arm3DShape } from './arm3dMotion'
import type { Arm3DPicture, Arm3DSourceLayer } from './arm3dPrepare'
import type { Anime25DArmAim, Arm3DHeld, Arm3DStance } from './arm3dReach'
import type { Arm3DBound, Arm3DFrame, Arm3DView } from './arm3dView'
import { armDrapeWeight } from '../arms/armRig'
import { runSteps } from '../bind/steps'
import { applyBodyLift } from '../body/bodyLift'
import { isAnime25DLiningPiece } from '../package/anime25dLayerSemantics'
import { readLayerPixels } from '../render/webglRuntime'
import { ARM3D_ELBOW_FROM } from './arm3dBake'
import { arm3DBoneAt, arm3DCarried, arm3DFolded, arm3DOnUpperArm, arm3DWornAt, arm3DWornHanging, arm3DWornNow, arm3DWornOn } from './arm3dCarry'
import { Arm3DClothLayer } from './arm3dClothLayer'
import { arm3DHungSleeve } from './arm3dHung'
import { ARM3D_BUST_LIFTED, arm3DInLook, arm3DMixedWear, arm3DOneLook, arm3DPlainLifted, arm3DTurnWear, arm3DWearDrawn } from './arm3dLook'
import { add, handExactness, mul, norm, smoothstep, sub } from './arm3dMath'
import { arm3DCapReach, arm3DHandMesh, arm3DKeepWhole, arm3DPalmAsModelled, arm3DSameFace, arm3DShoulderIsBare, arm3DSleeveMesh, arm3DWristMesh, sleeveAside } from './arm3dMesh'
import { arm3DFlatHand, Arm3DMotion, arm3DShape, forearmOver } from './arm3dMotion'
import { ARM3D_INK, arm3DBodyOver, arm3DCutEdge, arm3DForeAside, arm3DGroundClipSteps, arm3DHeldClipSteps, arm3DInk, arm3DMendHandSteps, arm3DProject, arm3DUpperArmAlone, arm3DWholeHand, arm3DWristTone, composeArm3DPictureSteps, splitArm3DLayerSteps } from './arm3dPrepare'
import { arm3DAimBones, arm3DAimHand, arm3DAimOf, arm3DBared, arm3DCarryHand, arm3DHeldOff, arm3DHeldStance, Arm3DTransit } from './arm3dReach'
import { arm3DOneSleeve } from './arm3dSleeveFit'
import { armPoints, createBodyTexture, draped, swung } from './arm3dSwing'
import { arm3DInPicture, arm3DTouched } from './arm3dTouch'

/** `bound` made all that `next` is, keeping nothing `next` has not. */
function become(bound: Arm3DBound, next: Arm3DBound): void {
  for (const key of Object.keys(bound) as (keyof Arm3DBound)[]) {
    if (!(key in next)) delete bound[key]
  }
  Object.assign(bound, next)
}

/** A layer's pixels as the atlas holds them, as readLayerPixels reads them; null where they cannot be read. */
export type ReadLayer = (source: Anime25DPlaybackLayer) => CroppedLayerPixels | null

/** A gesture's textures, made once its arm is taken in: what its pictures are laid on the GPU as. */
interface GestureTextures {
  restArm: WebGLTexture
  whole: WebGLTexture
  armMask: WebGLTexture
  cap: WebGLTexture | undefined
  key: WebGLTexture
  held: WebGLTexture | null
  heldBeside: WebGLTexture | null
  heldFore: WebGLTexture | null
  heldForeFront: WebGLTexture | null
  groundClip: Arm3DBound['groundClip']
}

/**
 * A gesture's pictures, held from working out its arm until each is laid on the GPU as it is taken in, and let go
 * there (one taken in is made only once the arms shown are gone, so all of these wait for that).
 */
interface Kept {
  drawn?: Uint8ClampedArray
  whole?: Uint8ClampedArray
  /** The arm layers drawn over the portrait: its picture at rest, and its mask, are made from them as it is taken in. */
  arm?: Uint8ClampedArray
  cap?: Uint8ClampedArray | null
  key?: Uint8ClampedArray
  hand?: Uint8ClampedArray
  body?: Uint8ClampedArray
  full?: CroppedLayerPixels | null
  alone?: ReturnType<typeof arm3DUpperArmAlone> | null
  ground?: { pixels: Uint8ClampedArray; rect: { x: number; y: number; w: number; h: number } } | null
}

/** A figure's gesture waiting for the one sleeve they all wear, baked from all their pictures. */
interface Waiting {
  lead: boolean
  shape: Arm3DShape
  px: number
  tone: Arm3DBound['wristTone']
  passes: (upTo: number) => Parameters<Arm3DView['bakeSleeve']>[3]
  made: (sleeve: WebGLTexture, lifted: WebGLTexture | undefined, tone: Arm3DBound['wristTone']) => void
  drop: () => void
}

/** A vertex of a layer, followed: where it is now against where it rests. */
export interface Followed { layer: Pick<Anime25DGpuLayer, 'rest' | 'deformed' | 'layerTransform'>; i: number }

interface Gesture {
  layer: Anime25DGpuLayer
  gesture: string
  bound: Arm3DBound
  motion: Arm3DMotion
  touch: Followed | null
  /** Its place among the figure's layers (a higher one is drawn over a lower). */
  order: number
  /** How near the arm is held to this gesture as drawn (its elbow there, its hand near), and how exactly. */
  near: number
  exact: number
  /** Where its own picture draws the sleeve's end along the forearm (elbow 0, wrist 1). */
  cuff: number
  /** Where its hand is held off where it is drawn (`armVariant.held`); null held as drawn. */
  held: Arm3DHeld | null
  /** Its sleeve as its own picture has it (a bust's on the way between gestures is turned from one into another). */
  own: Arm3DWear
}

/** A bust's sleeve slides to where the gesture turned to draws its end in about this long (seconds). */
const CUFF = 0.1
/** A bust's sleeve turns into the one of the gesture turned to in this long (seconds). */
const WEAR = 0.35

/** A standing figure's modelled arm comes in over its drawn one, and goes, in this long (seconds), where it hangs. */
const HANDOVER = 0.12
/** One gesture's picture of the arm gives way to another's in this long (seconds), the arm on its way between them. */
const SWITCH = 0.14

/** Drawn sizes are given for the figure drawn 540 pixels wide: one such pixel on this canvas. */
function trialPixel(view: { width: number }): number {
  return view.width / 540
}

/**
 * Where the figure draws a followed vertex this frame: its layer's `deformed`, through the layer's own transform (a
 * rigid layer's: her breath, its share of her head's turn), as `heldMesh` takes the gesture's drawing.
 */
export function arm3DFollowedAt(f: Followed): [number, number] {
  const m = f.layer.layerTransform
  const x = f.layer.deformed[f.i * 2]
  const y = f.layer.deformed[f.i * 2 + 1]
  // (As `arm3DLayerDrawn`, one vertex.)
  return [
    Math.fround(Math.fround(Math.fround(m[0] * x) + Math.fround(m[3] * y)) + m[6]),
    Math.fround(Math.fround(Math.fround(m[1] * x) + Math.fround(m[4] * y)) + m[7]),
  ]
}

/**
 * Counts an arm in on the layers whose vertices `followed` reads (`followedByArms`): while any arm follows a layer, its
 * vertices are worked out every frame, shown or not (`deformLayers`), so that one hidden (a bust's drawn arm while a
 * gesture's is up) is followed where it would be drawn now. The layers so counted, for `arm3DUnfollow`.
 */
export function arm3DFollow(layers: readonly Anime25DGpuLayer[], followed: ReadonlyArray<Followed | null>): Anime25DGpuLayer[] {
  const read = new Set(followed.map((f) => f?.layer))
  const counted = layers.filter((layer) => read.has(layer))
  for (const layer of counted) layer.followedByArms = (layer.followedByArms ?? 0) + 1
  return counted
}

/** Counts an arm out of the layers `arm3DFollow` counted it in on: the other arm may follow them still. */
export function arm3DUnfollow(counted: readonly Anime25DGpuLayer[]): void {
  for (const layer of counted) layer.followedByArms = Math.max(0, (layer.followedByArms ?? 0) - 1)
}

/**
 * The vertices the picture's foot is followed by, of the layers resting on it (`footY`): all of them, unless a piece that
 * swings on its own does (a split cardigan's front, a pendant whose box comes down to it). Its hem goes up and down past
 * the picture's edge as it swings, and the modelled arm, cut along the foot, would lose its cuff or hang below. Then they
 * are her body's there, and beyond it the outermost of her drawn arms, one a side: the foot goes aslant from the one to
 * the other, which her leaning puts at heights of their own. With nothing else of her body there, they are the foot still.
 */
export function arm3DFootOf(layers: readonly Anime25DGpuLayer[], footY: number): Followed[] {
  const all: Followed[] = []
  const body: Followed[] = []
  const arm: Followed[] = []
  for (const layer of layers) {
    const { role } = layer.source
    const on = role === 'handwear' || role === 'arm-variant' ? arm : body
    const swings = layer.piecePhysics || layer.earwearPhysics
    for (let i = 0; i < layer.rest.length / 2; i += 1) {
      if (layer.rest[i * 2 + 1] < footY - 0.5) continue
      all.push({ layer, i })
      if (!swings) on.push({ layer, i })
    }
  }
  if (!body.length || body.length + arm.length === all.length) return all
  const x = (f: Followed): number => f.layer.rest[f.i * 2]
  let left = Infinity
  let right = -Infinity
  for (const f of body) {
    left = Math.min(left, x(f))
    right = Math.max(right, x(f))
  }
  let outLeft: Followed | undefined
  let outRight: Followed | undefined
  for (const f of arm) {
    if (x(f) < (outLeft ? x(outLeft) : left)) outLeft = f
    if (x(f) > (outRight ? x(outRight) : right)) outRight = f
  }
  if (outLeft) body.push(outLeft)
  if (outRight) body.push(outRight)
  return body
}

/** How far a followed vertex has gone from where it rests, to where it is drawn this frame. */
export function arm3DFollowedMoved(f: Followed): [number, number] {
  const [x, y] = arm3DFollowedAt(f)
  return [x - f.layer.rest[f.i * 2], y - f.layer.rest[f.i * 2 + 1]]
}

/** Where the picture's edge cuts it this frame on one side (`sign` −1 left, 1 right): its vertices there as drawn. */
export function arm3DCutSide(on: readonly Followed[], sign: number): number {
  return on.length ? sign * Math.max(...on.map((f) => sign * arm3DFollowedAt(f)[0])) : sign * Infinity
}

function nearest(layers: readonly Anime25DGpuLayer[], x: number, y: number, keep: (layer: Anime25DGpuLayer) => boolean): { at: Followed | null; d: number } {
  let at: Followed | null = null
  let best = Infinity
  for (const layer of layers) {
    if (!keep(layer)) continue
    for (let i = 0; i < layer.rest.length / 2; i += 1) {
      const d = Math.hypot(layer.rest[i * 2] - x, layer.rest[i * 2 + 1] - y)
      if (d < best) {
        best = d
        at = { layer, i }
      }
    }
  }
  return { at, d: best }
}

function asSource(layer: Anime25DGpuLayer): Arm3DSourceLayer {
  return layer.source
}

/** A modelled arm's bones on the canvas (`Anime25DStage.armBonesOnCanvas`). */
export interface Anime25DArmBones {
  /** The gesture whose drawn hand it wears: hanging, or just turned to another gesture, not always the one asked for. */
  gesture: string
  shoulder: [number, number]
  elbow: [number, number]
  wrist: [number, number]
  /** 21 points, as `armVariant.model.hand`: the hand's root (not the wrist), then four each of thumb, index, middle, ring and little finger. */
  hand: Array<[number, number]>
}

function bonesOf(gesture: string, { s, e, w, hand }: Arm3DPose): Anime25DArmBones {
  const seen = (q: V3): [number, number] => [q[0], q[1]]
  return { gesture, shoulder: seen(s), elbow: seen(e), wrist: seen(w), hand: hand.map(seen) }
}

/** `pose` with its hand moved in the picture by `by`, its elbow half as far, its shoulder where it is. */
function withHandMoved(pose: Arm3DPose, by: readonly [number, number]): Arm3DPose {
  const move = (q: V3, f: number): V3 => [q[0] + by[0] * f, q[1] + by[1] * f, q[2]]
  return { s: pose.s, e: move(pose.e, 0.5), w: move(pose.w, 1), hand: pose.hand.map((q) => move(q, 1)) }
}

/** The arm of `stance` hung from `anchor`. */
function poseOf(stance: Arm3DStance, anchor: V3): Arm3DPose {
  const e = add(anchor, mul(stance.du, stance.upper))
  const w = add(e, mul(stance.df, stance.fore))
  return { s: anchor, e, w, hand: stance.hand.map((q) => add(w, q)) }
}

function moved({ s, e, w, hand }: Arm3DPose, by: (q: V3) => V3): Arm3DPose {
  return { s: by(s), e: by(e), w: by(w), hand: hand.map(by) }
}

function soundAim(aim: Anime25DArmAim): boolean {
  return [aim.out, aim.up, aim.forward, aim.swivel ?? 0].every((n) => Number.isFinite(n))
}

/**
 * One side's arm as a 3D model: always the arm on that side, hanging too
 * (handed to and from the drawn arm at each start and end, the two would never
 * quite match and every gesture would begin and end with a change), raised to
 * whichever of its gestures is wanted, one at a time.
 */
export class Arm3DSide {
  readonly gestures: Gesture[] = []
  private shown: Gesture | null = null
  /**
   * A standing figure's arm has one look, whatever its gesture: one arm is drawn, never two crossed over. Only
   * the drawn hand's picture is a gesture's own, and the arm wears the one it left (`worn`) until its hand is
   * no longer that drawing's.
   */
  private oneLook = false
  /**
   * A bust's arm is one arm too: going from one gesture to another it is the same arm in another pose, never two
   * crossed over, wearing the hand of the one it left (`worn`: that gesture's picture and fitted fingers) until
   * its hand is no longer that drawing's. Held, its sleeve is the gesture's own as that picture draws it (one
   * sleeve of all its pictures would wear each pose with what another drew, its cuff a flap, streaks where that one
   * sees nothing); on the way it turns from the one into the other on the arm (`wear`), and hangs the leading one's.
   * Not a standing figure's in the rest: its hanging hand is off the picture (none drawn to hang in), the
   * portrait's arm still lies under its sleeve where it hangs, and each gesture keeps its picture of the body
   * beside its arm.
   */
  private bustLook = false
  /** With a bust's one arm: how much its sleeve is each gesture's (shares of `gestures`, summing to 1). */
  private wear: number[] = []
  /** With a bust's one arm: where the sleeve ends along the forearm this frame, and where it does hanging. */
  private cuff: number | null = null
  private hangCuff = 1
  /** With a bust's one arm, the leading gesture: come to rest, the arm is that one's, whichever it last made (else each would hang a hand of its own at the picture's foot). */
  private rests: Gesture | null = null
  /** The gesture whose hand an arm of one look hangs in. */
  private hangs: Gesture | null = null
  private worn: Gesture | null = null
  /** With one look, the gesture whose picture of the body (the arm off it) stands for them all. */
  private led: Gesture | null = null
  /** With one look: layers given the body's picture while binding, before their gesture was made. */
  private given: Anime25DGpuLayer[] = []
  private wanted: string | null = null
  private shoulder: Followed | null = null
  private foot: Followed[] = []
  /** The picture's sides where it is cut off (a bust's arm at its edge), followed; none where the figure ends inside. */
  private sides: [Followed[], Followed[]] = [[], []]
  /** The layers it is counted in on as following (`arm3DFollow`), until it is disposed of. */
  private following: Anime25DGpuLayer[] = []
  /** What the portrait draws in front of the upper arm (hair over the shoulder), drawn again there. */
  front: Anime25DGpuLayer[] = []
  /**
   * A figure's cloth that lies on its upper arm without being the arm's (a cape off the shoulder), each a piece of
   * its own while the arm is away. Left in its layer, the lifted arm would come out from under a cape that stays
   * hanging in the air.
   */
  cloths: Arm3DClothLayer[] = []
  private pose: Arm3DPose | null = null
  private restNear = 1
  /** How near the whole arm is to hanging as drawn, its elbow too (1 there). */
  private restWhole = 1
  private restStayed = 1
  /** How far the sleeve's own line is still held off as the hand first lifts (1 hanging, gone over a moment). */
  private unlined = 1
  /** How far a bust's gesture layers are faded out from under an arm put off its drawing (`arm3DBared`), as of the last frame. */
  private bared = 0
  private time: number | null = null
  private dt = 0
  private body: Arm3DBodyFrame | undefined
  /** How far its hand has gone with the face it is drawn on (`onFace`), and how far it had where its transit set out from. */
  private faced: [number, number] = [0, 0]
  private facedFrom: [number, number] = [0, 0]
  /**
   * How far the arm's hold has moved this frame, how far its shoulder has gone (`gone`: a standing figure's chest does
   * that part), and what the body does with an arm hung from `shoulder` (at rest): its chest's turn, then its lean.
   */
  private placed: { by: [number, number]; gone: [number, number]; onBody: (q: V3, shoulder: V3) => V3 } | null = null
  /** This frame's pose before the body's lean, which what it wears goes with. */
  private unleaned: Arm3DPose | null = null
  /**
   * How far the modelled arm is shown over the drawn one: a bust's always (its portrait's hand is off the picture,
   * and the two would never quite match where they hand over); a standing figure's (its hand drawn hanging) only
   * while it gestures, faded in and out where it hangs. Either is out while it stands aside.
   */
  private presence = 1
  /** The side raises a gesture this arm has no model of: it hangs, then leaves the figure to its drawn arm. */
  private aside = false
  private lastTime: number | null = null
  /** Where the hand is asked to be, in place of a gesture; null, the gestures asked for are followed. */
  private aim: Anime25DArmAim | null = null
  private aiming = false
  /** The drawn hand's turn on an aimed forearm, last frame. */
  private aimTurn = 0
  /** The aim the arm was last stepped to. */
  private aimLast: Anime25DArmAim | null = null
  private transit = new Arm3DTransit()
  /** The arm is wanted elsewhere than it was going: the transit takes it on from where it is, at the next pose. */
  private turned = false
  /** The gesture whose picture the arm wore until it turned to another's, and how long ago: it fades under the new one. */
  private leaving: { g: Gesture; t: number } | null = null
  /** The pieces it wears, layers of their own, each with the bone it goes with (`arm3DCarried`). */
  private pieceBones: { layer: Anime25DGpuLayer; bone: Arm3DBone }[] = []
  /** This frame's arm before the body moves it. */
  private stance: Arm3DStance | null = null

  constructor(
    private view: Arm3DView,
    readonly bases: Anime25DGpuLayer[],
    readonly canvas: { width: number; height: number },
    /** Pieces cut out of the drawn arm into layers of their own (a bracelet): part of it, hidden with it. */
    readonly pieces: Anime25DGpuLayer[] = [],
  ) {}

  /** Each of the side's gestures with a model, made ready to draw (its textures baked); dispose() undoes it. */
  /**
   * The gesture's whole drawn hand (its own layer, never shown) and where it lies on the gesture's layer: held as
   * drawn, the modelled hand wears it, all of it, not only what differs from the portrait. What was painted
   * away of it within its outline is made good.
   */
  private wholeHand(layers: readonly Anime25DGpuLayer[], gesture: Anime25DGpuLayer, read: ReadLayer): { pixels: CroppedLayerPixels | null; fullMap: [number, number, number, number] } {
    const name = `arm-variant-hand-${gesture.source.name.slice('arm-variant-'.length)}`
    const own = layers.find((l) => l.source.role === 'arm-variant-hand' && l.source.name === name)?.source
    const pixels = own ? read(own) : null
    if (!own || !pixels) return { pixels: null, fullMap: [0, 0, 1, 1] }
    const g = gesture.source
    const model = g.armVariant!.model!
    return { pixels: { ...pixels, pixels: arm3DWholeHand(pixels, model, pixels.width / own.w, [own.x - g.x, own.y - g.y]) }, fullMap: [(g.x - own.x) / own.w, (g.y - own.y) / own.h, g.w / own.w, g.h / own.h] }
  }

  /** `bindSteps` straight through. */
  bind(layers: readonly Anime25DGpuLayer[], gl: WebGL2RenderingContext, atlas: HTMLImageElement, drawing?: { texture: WebGLTexture; program: WebGLProgram }): void {
    runSteps(runSteps(this.bindSteps(layers, gl, atlas, drawing))())
  }

  /**
   * Each of the side's gestures with a model, made ready to draw, in two parts. These steps work out all that is
   * taken from the pictures and make nothing on the GPU, so the figure shown may go on being drawn meanwhile; what
   * they return makes the textures and bakes them (its steps also leave the context as a frame finds it between them).
   */
  * bindSteps(
    layers: readonly Anime25DGpuLayer[],
    gl: WebGL2RenderingContext,
    atlas: HTMLImageElement,
    drawing?: { texture: WebGLTexture; program: WebGLProgram },
    /** The atlas as it is read: its layers' pixels, and what pictures are drawn from (the image, or the same pixels decoded). */
    { read = source => readLayerPixels(atlas, source), from = atlas }: { read?: ReadLayer; from?: AtlasSource } = {},
  ): Steps<() => Steps<void>> {
    const { view, bases, canvas } = this
    /** Each gesture's textures to make, in the order they were made at once. */
    const making: Array<() => Steps<void> | void> = []
    const bustPixel = trialPixel(canvas)
    const still = layers.filter((layer) => layer.source.role !== 'arm-variant' && !layer.source.fade)
    // (A bust's gestures as wide in the forearm as the one sleeve they all wear.)
    const drawnArms = layers.filter((layer) => layer.source.role === 'arm-variant' && layer.source.armVariant?.model && layer.source.side === bases[0]?.source.side)
    const fitted = new Map<Anime25DGpuLayer, NonNullable<NonNullable<Anime25DGpuLayer['source']['armVariant']>['model']>>()
    if (drawnArms.every((layer) => layer.source.armVariant!.model!.restFore === undefined)) {
      arm3DOneSleeve(drawnArms.map((layer) => layer.source.armVariant!.model!)).forEach((model, i) => fitted.set(drawnArms[i], model))
    }
    const arm = (layer: Anime25DGpuLayer) => fitted.get(layer) ?? layer.source.armVariant?.model
    const baseAt = Math.max(...bases.map((b) => layers.indexOf(b)))
    this.front = layers.filter((layer, i) => layer.source.role !== 'arm-variant' && layer.source.role !== 'arm-variant-hand' && layer.source.role !== 'handwear' && !this.pieces.includes(layer)
      && layer.source.role !== 'back-hair' && layer.renderKind === 'ordinary' && (i > baseAt || layer.source.role.includes('hair')))
    const mine = layers.filter((layer) => layer.source.role === 'arm-variant' && arm(layer) && layer.source.side === bases[0]?.source.side)
    const one = arm3DOneLook(mine.map((layer) => ({ gesture: layer.source.armVariant!.gesture, model: arm(layer)! })))
    // What only a standing figure's one look does (a bust's bakes and hangs as a bust's own).
    const standing = one !== null && !one.bust
    const lead = one ? mine[one.lead] : null
    const leadModel = lead ? arm(lead)! : null
    // The palm as the leading gesture draws it, on that gesture's own hand.
    const leadShape = lead && leadModel ? arm3DShape(leadModel, lead.source.x, lead.source.y) : null
    const onePalm = leadShape && leadModel ? arm3DPalmAsModelled(new Arm3DMotion(leadShape, false).keyPose(1, leadShape.rest.s).hand, leadModel.palmOutline) : null
    this.oneLook = standing
    this.hangCuff = one?.look.cuff ?? 1
    this.bustLook = one !== null && one.bust
    // (A bust's hand turns into the next with its bones: come to a gesture's shape before the arm is there, the
    // modelled hand would stand in for the drawn one across the picture, short of it at the fingers' roots.)
    this.transit.handInTime = standing
    const waiting: Waiting[] = []
    /** The first gesture bound (`gestures` has none yet: each is made once this returns). */
    let first: Arm3DShape | undefined
    // The portrait about the hanging arm: a side's gestures mostly hang it alike, and take the very same two pictures.
    // The whole is only read; the arm is written over as a gesture's textures are made (none is before all are bound),
    // so past the first gesture to take it each has a copy. No more is held than with two pictures apiece.
    const hung = new Map<string, { whole: Arm3DPicture; arm: Arm3DPicture }>()
    const hangingIn = function* (pieces: readonly Anime25DGpuLayer[], rect: { x: number; y: number; w: number; h: number }): Steps<{ whole: Arm3DPicture; arm: Arm3DPicture }> {
      const key = `${rect.x} ${rect.y} ${rect.w} ${rect.h}`
      const had = hung.get(key)
      if (had) return { whole: had.whole, arm: { ...had.arm, pixels: had.arm.pixels.slice() } }
      const whole = yield* composeArm3DPictureSteps(from, still.map(asSource), rect)
      const pictures = { whole, arm: yield* composeArm3DPictureSteps(from, [...bases, ...pieces].map(asSource), rect) }
      hung.set(key, pictures)
      return pictures
    }
    for (const layer of layers) {
      const model = arm(layer)
      if (layer.source.role !== 'arm-variant' || !model || layer.source.side !== bases[0]?.source.side) continue
      const pixels = read(layer.source)
      if (!pixels) continue
      const size = { width: pixels.width, height: pixels.height }
      const kept: Kept = { drawn: pixels.pixels }
      yield
      const own = arm3DShape(model, layer.source.x, layer.source.y)
      // (A bust's is its own as its picture draws it: one arm of its gestures by turning from one's into another's.)
      const shape = standing ? arm3DInLook(own, one!.look) : own
      first ??= shape
      // Pieces of the drawings themselves are made for a standing figure's arm only (and laid on it only where it
      // has no one look, handed back to its drawn arm where it hangs). A bust's arm is the modelled one alone, wherever it is:
      // the drawing coming up over it as it reaches its gesture, and gone as it leaves, would be another arm for a moment.
      const laid = own.restFore !== undefined
      // A full body's arm gives its drawn sizes on its own scale; a bust's on its canvas's.
      const px = (standing ? leadModel!.trialPixel : undefined) ?? model.trialPixel ?? bustPixel
      const away = own.rest.s[0] < canvas.width / 2 ? -1 : 1
      const motion = new Arm3DMotion(own, layer.source.armVariant!.gesture === 'wave', own.restFore === undefined ? 0 : away, one !== null, one?.bust && layer !== lead ? leadShape! : undefined, away)
      const hanging = motion.keyPose(0, shape.rest.s)
      const raised = motion.keyPose(1, shape.rest.s)
      // The portrait about its hanging arm, whole and its arm alone (the arm layers say where the arm is).
      const hangWrist = arm3DWristMesh(shape, hanging, 1)
      // The drawn hand lies where the gesture drew it; the modelled one hangs from the portrait's shoulder.
      // (A bust's palm is each gesture's own, as all its hand is.)
      const palm = standing ? onePalm : arm3DPalmAsModelled(raised.hand, model.palmOutline)
      // A standing figure's hangs where the portrait draws it: the picture about the arm takes it in too.
      const hangHand = shape.restHand ? arm3DHandMesh(shape, hanging, palm) : null
      let x0 = Infinity
      let y0 = Infinity
      let x1 = -Infinity
      let y1 = -Infinity
      // (With room for a short sleeve's shoulder piece, should it prove to wear one.)
      const roomy = shape.restFore !== undefined && shape.shortSleeve !== undefined ? { ...shape, worn: true } : shape
      for (const pos of [arm3DSleeveMesh(roomy, hanging, 1, px).pos, hangWrist.pos, ...(hangHand ? [hangHand.pos] : [])]) {
        for (let i = 0; i < pos.length; i += 3) {
          x0 = Math.min(x0, pos[i])
          x1 = Math.max(x1, pos[i])
          y0 = Math.min(y0, pos[i + 1])
          y1 = Math.max(y1, pos[i + 1])
        }
      }
      const pad = 8 * px
      const rect = {
        x: Math.max(0, Math.floor(x0 - pad)),
        y: Math.max(0, Math.floor(y0 - pad)),
        w: 0,
        h: 0,
      }
      rect.w = Math.max(1, Math.min(canvas.width, Math.ceil(x1 + pad)) - rect.x)
      rect.h = Math.max(1, Math.min(canvas.height, Math.ceil(y1 + pad)) - rect.y)
      const { whole, arm: armOnly } = yield* hangingIn(this.pieces, rect)
      const mask = { width: armOnly.width, height: armOnly.height }
      kept.whole = whole.pixels
      kept.arm = armOnly.pixels
      const elbowY = hanging.e[1] - rect.y
      const across = 0.2 * shape.upper
      const tex = {} as GestureTextures
      making.push(() => {
        // The portrait's arm as it hangs, laid under the modelled one at rest: the tube falls short of a sleeve drawn
        // wider (its mouth flaring off the picture's foot), and the arm layer itself is hidden.
        // Below the elbow only, come in across it: above, the tube is the arm, its top fading into the body under it.
        const restPixels = new Uint8ClampedArray(kept.arm!)
        for (let ry = 0; ry < mask.height; ry += 1) {
          const k = smoothstep(elbowY - across, elbowY, (ry + 0.5) * rect.h / mask.height)
          for (let rx = 0; rx < mask.width; rx += 1) restPixels[(ry * mask.width + rx) * 4 + 3] *= k
        }
        tex.restArm = view.picture({ pixels: restPixels, ...mask })
      })
      yield
      // A figure's sleeve wears the arm layer's own drawing: the portrait's over it would take in what hangs in front
      // of the arm (a cape's hem at the elbow), and the lifted arm would carry that off with it, a piece of the cape on the sleeve.
      // A standing figure's shoulder cap: the arm layer where the portrait shows it, nothing worn over it (a
      // pauldron, an epaulette: the arm's skin under one would come out on top of it), nor the pieces the arm carries.
      const capPixels = shape.restFore !== undefined ? (yield* composeArm3DPictureSteps(from, bases.map(asSource), rect)).pixels : null
      const capDrawn = capPixels?.slice()
      if (capPixels) {
        for (let i = 0; i < whole.pixels.length; i += 4) {
          const off = Math.abs(whole.pixels[i] - capPixels[i]) + Math.abs(whole.pixels[i + 1] - capPixels[i + 1]) + Math.abs(whole.pixels[i + 2] - capPixels[i + 2])
          capPixels[i + 3] = capPixels[i + 3] >= 128 && off < 48 ? 255 : 0
          // (Off it the portrait's colour, as the arm's own picture below: its edge is not drawn toward black.)
          if (capPixels[i + 3] === 0) capPixels.set([whole.pixels[i], whole.pixels[i + 1], whole.pixels[i + 2]], i)
        }
        const k = armOnly.width / rect.w
        // (An arm of more than one look has no picture of its own to take it from: no cap.)
        const bare = standing && arm3DShoulderIsBare(capPixels, armOnly.width, armOnly.height, (hanging.s[0] - rect.x) * k, (hanging.s[1] - rect.y) * k, arm3DCapReach(shape) * k)
        if (!bare) capPixels.fill(0)
        // Something worn there over a short sleeve: the arm layer's own drawing of it all, carried flat with the upper arm.
        if (!bare && standing && capDrawn && shape.shortSleeve !== undefined) {
          shape.worn = true
          const hungL = Math.hypot(hanging.e[0] - hanging.s[0], hanging.e[1] - hanging.s[1]) || 1
          const hungX = (hanging.e[0] - hanging.s[0]) / hungL
          const hungY = (hanging.e[1] - hanging.s[1]) / hungL
          for (let i = 0; i < capDrawn.length; i += 4) {
            // (About the shoulder only where the portrait shows it: the arm's skin drawn on under the body's straps
            // stays under them. Further down all of it: what hangs from the body before the sleeve stays behind.)
            const at = i / 4
            const down = (((at % armOnly.width) + 0.5) / k + rect.x - hanging.s[0]) * hungX + ((Math.floor(at / armOnly.width) + 0.5) / k + rect.y - hanging.s[1]) * hungY
            const off = Math.abs(whole.pixels[i] - capDrawn[i]) + Math.abs(whole.pixels[i + 1] - capDrawn[i + 1]) + Math.abs(whole.pixels[i + 2] - capDrawn[i + 2])
            const on = capDrawn[i + 3] >= 128 && (off < 48 || down > 0.2 * shape.upper)
            capPixels.set(on ? [capDrawn[i], capDrawn[i + 1], capDrawn[i + 2], 255] : [whole.pixels[i], whole.pixels[i + 1], whole.pixels[i + 2], 0], i)
          }
          arm3DKeepWhole(capPixels, armOnly.width, armOnly.height, 0.02)
        }
      }
      kept.cap = capPixels
      const atLayer = function* (of: readonly Anime25DGpuLayer[], blur = 0): Steps<Uint8ClampedArray> {
        return (yield* composeArm3DPictureSteps(from, of.map(asSource), layer.source, size, blur)).pixels
      }
      const portraitHere = yield* atLayer(still)
      yield
      const split = yield* splitArm3DLayerSteps(pixels, model, pixels.width / layer.source.w, {
        whole: portraitHere,
        arm: yield* atLayer(bases),
        // About where the portrait's arm lies: its rim, the gesture's arm drawn beside it on the ground, is not body.
        near: yield* atLayer(bases, 4 * px * pixels.width / layer.source.w),
      }, standing)
      kept.key = split.arm
      kept.hand = split.hand
      kept.body = split.body
      const toLayer = (x: number, y: number): [number, number] => [(x - layer.source.x) / layer.source.w * size.width, (y - layer.source.y) / layer.source.h * size.height]
      const share = (r: { x: number; y: number; w: number; h: number }): [number, number, number, number] => [r.x / canvas.width, r.y / canvas.height, r.w / canvas.width, r.h / canvas.height]
      const layerRect = share(layer.source)
      making.push(() => {
        const portrait = kept.whole!
        const arms = kept.arm!
        for (let i = 0; i < portrait.length; i += 4) {
          const drawn = arms[i + 3] >= 128
          // (Off the arm the portrait's colour still: a sample across the arm's edge is not drawn toward black.)
          if (!standing || !drawn) {
            arms[i] = portrait[i]
            arms[i + 1] = portrait[i + 1]
            arms[i + 2] = portrait[i + 2]
          }
          arms[i + 3] = drawn ? 255 : 0
        }
        tex.whole = view.picture({ pixels: portrait, ...mask }, false)
        tex.armMask = view.picture({ pixels: arms, ...mask }, true)
        tex.cap = kept.cap ? view.picture({ pixels: kept.cap, ...mask }, true) : undefined
        tex.key = view.picture({ pixels: kept.key!, ...size }, false)
        kept.whole = kept.arm = kept.cap = kept.key = undefined
      })
      yield
      // A bust's lifted upper sleeve is the gesture's drawing of it only where that shows it: under a forearm folded
      // back up it the drawing has the forearm, and the upper sleeve would wear that (a fan of the forearm's folds,
      // pale on the portrait's sleeve, as the forearm swings off it); there it stays the portrait's.
      const over = forearmOver(shape, raised)
      const passes = (upTo: number, apart = false): Parameters<Arm3DView['bakeSleeve']>[3] => [
        { src: standing ? tex.armMask : tex.whole, rect: share(rect), pose: hanging, rest: 1, minFace: -0.05, maskFrom: standing ? 0 : 2, vmax: Math.min(shape.restEnd, upTo) },
        { src: tex.armMask, rect: share(rect), pose: hanging, rest: 1, minFace: -0.05, maskFrom: 0, vmax: upTo },
        { src: tex.key, rect: layerRect, pose: raised, rest: 0, minFace: 0.15, maskFrom: 0, vmax: 2, ...(apart ? { over } : {}) },
        // (Past the portrait's own edge it has nothing to give either: what the gesture drew there after all.)
        ...(apart
          ? [
              { src: tex.whole, rect: share(rect), pose: hanging, rest: 1, minFace: -0.05, maskFrom: 2, vmax: shape.restEnd },
              { src: tex.key, rect: layerRect, pose: raised, rest: 0, minFace: 0.15, maskFrom: 0, vmax: 2 },
            ]
          : []),
      ]
      const drop = () => {
        gl.deleteTexture(tex.whole)
        gl.deleteTexture(tex.key)
      }
      // A wave's forearm swings off the drawing; the others' is held where drawn.
      yield
      const alone = laid ? arm3DUpperArmAlone(pixels.pixels, portraitHere, yield* atLayer(this.front), pixels.width, pixels.height, model, pixels.width / layer.source.w, split.portraitArm, layer.source.armVariant!.gesture !== 'wave') : null
      kept.alone = alone
      const piece = (of: Uint8ClampedArray | null | undefined) => of ? view.picture({ pixels: of, ...size }) : null
      making.push(() => {
        tex.held = piece(kept.alone?.over)
        tex.heldBeside = piece(kept.alone?.beside)
        tex.heldFore = piece(kept.alone?.fore)
        tex.heldForeFront = piece(kept.alone?.foreFront)
        kept.alone = undefined
      })
      yield
      const R = model.radius
      const half = R.length >> 1
      // What is under a bust's held arm: the figure without its drawn arm, and over that the picture of the body.
      // (A standing figure's drawn arm is itself there, under its gesture's pieces.)
      const beneath = laid ? still : still.filter((l) => !bases.includes(l) && !this.pieces.includes(l))
      const ground = model.ground
        ? yield* arm3DGroundClipSteps(
          model.ground.map((ring) => ring.map(([x, y]) => [x + layer.source.x, y + layer.source.y] as [number, number])),
          shape.raised.s, shape.raised.e, shape.raised.w,
          1.25 * Math.max(...R.slice(0, half + 1)),
          1.1 * R.slice(half).reduce((a, b) => a + b, 0) / (R.length - half),
          function* (r) {
            const on = (yield* composeArm3DPictureSteps(from, beneath.map(asSource), r, undefined, 3)).pixels
            if (!laid) arm3DBodyOver(on, r, split.body, size, layer.source)
            return on
          },
          !laid,
          arm3DForeAside(model),
        )
        : null
      kept.ground = laid
        ? ground
        : yield* arm3DHeldClipSteps(ground, { pixels: pixels.pixels, ...size }, layer.source, split.body, yield* atLayer(beneath), portraitHere,
          layer.source.armVariant!.gesture === 'wave' ? null : shape.raised)
      making.push(() => {
        const clip = kept.ground
        tex.groundClip = clip
          ? { texture: view.picture({ pixels: clip.pixels, width: clip.rect.w, height: clip.rect.h }, false), rect: [clip.rect.x, clip.rect.y, clip.rect.w, clip.rect.h] as [number, number, number, number] }
          : null
        kept.ground = undefined
      })
      yield
      const hangMesh = arm3DSleeveMesh(shape, hanging, 1, px)
      const hangPic = new Float32Array(hangMesh.pos.length / 3 * 2)
      for (let i = 0; i < hangPic.length / 2; i += 1) {
        hangPic[i * 2] = hangMesh.pos[i * 3] / canvas.width
        hangPic[i * 2 + 1] = hangMesh.pos[i * 3 + 1] / canvas.height
      }
      const dx = raised.hand[0][0] - shape.hand[0][0]
      const dy = raised.hand[0][1] - shape.hand[0][1]
      const onLayer = (x: number, y: number): [number, number] => {
        const [lx, ly] = toLayer(x - dx, y - dy)
        return [lx / size.width, ly / size.height]
      }
      const [handPic, handWt] = arm3DProject(arm3DHandMesh(shape, raised, palm), onLayer)
      // The wrist (a bare forearm) wears the drawn skin too: the gesture's raised, the portrait's hanging.
      const [wristPic, wristWt] = arm3DProject(arm3DWristMesh(shape, raised), onLayer)
      const onMask = (x: number, y: number): [number, number] => [(x - rect.x) / rect.w, (y - rect.y) / rect.h]
      const [wristHangPic, wristHangWt] = arm3DProject(hangWrist, onMask)
      // A standing figure's hand hangs where the portrait draws it, and wears that drawing there.
      const [handHangPic, handHangWt] = hangHand ? arm3DProject(hangHand, onMask) : []
      const tone = arm3DWristTone(split.hand, pixels.width, pixels.height, shape, toLayer)
      const order = layers.indexOf(layer)
      // (A bust's sleeve is lined as dark as its own picture lines its arm.)
      const ink = laid ? ARM3D_INK : arm3DInk(split.arm, pixels.width, pixels.height)
      const { pixels: full, fullMap } = this.wholeHand(layers, layer, read)
      kept.full = full
      yield
      // (After the wrist's tone, which the cut-out as drawn says.)
      if (full) {
        const at = (i: number): [number, number] => [model.hand[i][0] * size.width / layer.source.w, model.hand[i][1] * size.height / layer.source.h]
        yield* arm3DMendHandSteps({ pixels: kept.hand!, ...size }, full, fullMap, model, at(0), at(9))
      }
      yield
      const made = (sleeve: WebGLTexture, lifted: WebGLTexture | undefined, wristTone: Arm3DBound['wristTone'], elbow?: WebGLTexture) => {
      const bound: Arm3DBound = {
        shape,
        px,
        sleeve,
        lifted,
        hand: view.picture({ pixels: kept.hand!, ...size }),
        drawn: view.picture({ pixels: kept.drawn!, ...size }),
        // (A bust's too: its modelled fingers leave a curled hand's palm open, the body showing through a fist.)
        full: kept.full ? view.picture(kept.full) : null,
        fullMap,
        armMask: tex.armMask,
        cap: tex.cap,
        maskRect: share(rect),
        handPic,
        handWt,
        wristPic,
        wristWt,
        wristHangPic,
        wristHangWt,
        ...(handHangPic && handHangWt ? { handHangPic, handHangWt } : {}),
        hangPic,
        palm,
        wristTone,
        ...(laid ? {} : { ink }),
        ...(elbow ? { elbow } : {}),
        drawnHand: raised.hand.map((q) => [q[0], q[1], q[2]] as V3),
        drawnFore: [[...raised.e], [...raised.w]],
        drawnCuff: shape.cuff,
        drawnPic: [dx + layer.source.x, dy + layer.source.y, 1 / layer.source.w, 1 / layer.source.h],
        held: tex.held,
        heldBeside: tex.heldBeside,
        heldFore: tex.heldFore,
        heldForeFront: tex.heldForeFront,
        groundClip: tex.groundClip,
        restArm: { texture: tex.restArm, rect: [rect.x, rect.y, rect.w, rect.h], at: armPoints(hanging) },
      }
      kept.hand = kept.drawn = kept.full = undefined
      // The body the portrait's arm leaves bare: drawn in the arm's place.
      this.gestures.push({ layer, gesture: layer.source.armVariant!.gesture, bound, motion, touch: this.touchOf(layers, shape), order, near: 0, exact: 0, cuff: shape.cuff, held: this.heldOff(layer, shape, motion), own: { radius: [...shape.radius], ...(shape.foreShift ? { foreShift: [...shape.foreShift] } : {}), restEnd: shape.restEnd, ink } })
      }
      if (standing) {
        waiting.push({ lead: layer === lead, shape, px, tone, passes, made, drop })
      }
      else {
        making.push(() => (function* () {
          // Lifted, the portrait's sleeve stops short of a band the gestures all draw at the wrist instead.
          // A bust's is the gesture's own drawing about the elbow whether or not a band was found there.
          if (!laid && !shape.restBand) Object.assign(shape, { restBand: [...ARM3D_BUST_LIFTED], restOver: arm3DPlainLifted(shape.restEnd) })
          // Its elbow's own pieces wear the gesture's drawing of the elbow, what the forearm leaves of it: seen through
          // to their far side too (as the elbow turns it is this one drawing all round, not its edge drawn out), and
          // short of the drawing's outline (carried round with the cloth, it would cross the elbow as a dark stroke).
          made(
            yield* view.bakeSleeveSteps(shape, px, canvas, passes(2)),
            shape.restBand ? yield* view.bakeSleeveSteps(shape, px, canvas, passes(shape.restBand[0], !laid)) : undefined,
            tone,
            laid ? undefined : yield* view.bakeElbowSteps(shape, px, canvas, [
              { src: tex.key, rect: layerRect, pose: raised, rest: 0, minFace: -2, maskFrom: 0, vmax: 2, over, inset: 6 * px },
              // Turned past what it drew of the elbow, the forearm's cloth (from up it): that sleeve's folds and pattern
              // go on round the elbow, where one plain tone stood as a bare ball.
              ...ARM3D_ELBOW_FROM.map((along): Arm3DBakePass => {
                const [ax, ay] = sleeveAside(shape, raised, 0.5 + 0.5 * Math.min(1, along / Math.max(1e-6, shape.cuff)), 0)
                return { src: tex.key, rect: layerRect, pose: raised, rest: 0, minFace: -2, maskFrom: 0, vmax: 2, inset: 6 * px, shift: [(raised.w[0] - raised.e[0]) * along + ax, (raised.w[1] - raised.e[1]) * along + ay] }
              }),
            ]),
          )
          drop()
        })())
      }
      making.push(() => {
        layer.ownTexture = createBodyTexture(gl, kept.body!, size.width, size.height)
        kept.body = undefined
        layer.follows = true
        // A bust's vertices go with the arm (`hangSleeves`): its own from the start, so every pose of her says them.
        if (this.bustLook && layer.deformed === layer.rest) layer.deformed = layer.rest.slice()
        this.given.push(layer)
      })
    }
    // Its outer side, where the picture's edge cuts the hanging arm: there the drawn arm stops, and the modelled one, a
    // whole tube, would run on past it into the margin. A standing figure stands inside its margin, never cut.
    // (Read here: what the pictures are drawn from is let go before what is returned is run.)
    // (What is returned would hold on to these: each gesture lets its pictures go as it is made.)
    hung.clear()
    this.sides = [[], []]
    if (first && first.restFore === undefined) {
      const x = Math.min(...bases.map((b) => b.source.x))
      const y = Math.min(...bases.map((b) => b.source.y))
      const rect = { x, y, w: Math.max(...bases.map((b) => b.source.x + b.source.w)) - x, h: Math.max(...bases.map((b) => b.source.y + b.source.h)) - y }
      const out = this.out(first)
      const cut = arm3DCutEdge(bases, yield* composeArm3DPictureSteps(from, bases.map(asSource), rect), layers.filter((layer) => !layer.source.fade), out, canvas.height)
      this.sides[out < 0 ? 0 : 1] = cut.map(([l, i]) => ({ layer: bases[l], i }))
    }
    return () => this.madeSteps(making, () => this.boundSteps(layers, gl, atlas, canvas, waiting, lead, standing, one, drawing))
  }

  /** What `bindSteps` returns: its textures made, one gesture's piece at a time, and then what is bound with them. */
  private* madeSteps(making: ReadonlyArray<() => Steps<void> | void>, then: () => Steps<void>): Steps<void> {
    for (const make of making) {
      const steps = make()
      if (steps) yield* steps
      yield
    }
    yield* then()
  }

  /** Once the gestures' own textures are made: a figure's one sleeve baked, its cloth cut out, and where it is cut. */
  private* boundSteps(layers: readonly Anime25DGpuLayer[], gl: WebGL2RenderingContext, atlas: HTMLImageElement, canvas: { width: number; height: number }, waiting: Waiting[], lead: Anime25DGpuLayer | null, standing: boolean, one: ReturnType<typeof arm3DOneLook>, drawing?: { texture: WebGLTexture; program: WebGLProgram }): Steps<void> {
    const { view, bases } = this
    const led = waiting.find((w) => w.lead) ?? waiting[0]
    if (led) {
      // The portrait's sleeve as it hangs, then every gesture's picture of it raised, the leading one's first.
      const bake = (upTo: number) => view.bakeSleeveSteps(led.shape, led.px, canvas, [...led.passes(upTo), ...waiting.filter((w) => w !== led).map((w) => w.passes(upTo)[2])])
      const sleeve = yield* bake(2)
      const lifted = led.shape.restBand ? yield* bake(led.shape.restBand[0]) : undefined
      for (const w of waiting) {
        w.made(sleeve, lifted, led.tone)
        w.drop()
      }
    }
    const first = this.gestures[0]?.bound.shape
    const host = bases.reduce<Anime25DGpuLayer | null>((last, layer) => (!last || layers.indexOf(layer) > layers.indexOf(last) ? layer : last), null)
    if (host) host.followers = this.gestures.map((g) => g.layer)
    if (first && this.oneLook && drawing) {
      const half = first.radius.length >> 1
      const hanging = { ...first.rest, upper: Math.max(...first.radius.slice(0, half + 1)), fore: Math.max(...first.radius.slice(half)), side: this.out(first) }
      const gpu = { gl, ...drawing, atlasWidth: atlas.naturalWidth, atlasHeight: atlas.naturalHeight }
      const mine = (layer: Anime25DGpuLayer) => layer.source.role === 'arm-variant' || layer.source.role === 'arm-variant-hand' || layer.source.role === 'handwear' || this.pieces.includes(layer)
      for (const layer of this.front) {
        if (layer.source.role !== 'topwear' || isAnime25DLiningPiece(layer.source.name) || layer.ownTexture || !layer.vao) continue
        try {
          const over = layers.slice(layers.indexOf(layer) + 1).filter((l) => l.renderKind === 'ordinary' && !mine(l))
          const cloth = Arm3DClothLayer.bind(gpu, layer, over, hanging)
          if (cloth) this.cloths.push(cloth)
        } catch (error) {
          console.warn('[figure] cloth over the arm left in its layer: it could not be cut out', error)
        }
      }
    }
    if (first) {
      this.shoulder = nearest(layers, first.rest.s[0], first.rest.s[1], (l) => l.source.role !== 'arm-variant' && l.source.role !== 'arm-variant-hand' && l.source.role !== 'handwear' && !l.source.role.startsWith('hair') && !l.source.role.includes('hair')).at
    }
    // The picture's foot: the layers' lowest points as they rest, followed (not a gesture's hand, never shown).
    const shown = layers.filter((layer) => layer.source.role !== 'arm-variant-hand')
    let footY = -Infinity
    for (const layer of shown) {
      for (let i = 1; i < layer.rest.length; i += 2) footY = Math.max(footY, layer.rest[i])
    }
    this.foot.push(...arm3DFootOf(shown, footY))
    // What it follows is worked out every frame, shown or not (`deformLayers`): a bust's drawn arm, hidden while a
    // gesture's is up, is still the picture's foot there, where it would be drawn now. And the drawn arm itself, which
    // the hanging one is touched by (`touchedAt`).
    this.following = arm3DFollow(layers, [this.shoulder, ...this.foot, ...this.sides[0], ...this.sides[1], ...[...this.bases, ...this.pieces].map((layer) => ({ layer, i: 0 }))])
    // One of one look hangs in a gesture's hand from the first frame: the one that hangs most like a hand at rest.
    const hangs = this.oneLook ? ['chest', 'chin', 'wave', 'point'].map((name) => this.gestures.find((g) => g.gesture === name)).find((g) => g) : undefined
    this.hangs = hangs ?? null
    if (hangs) { for (const g of this.gestures) g.motion.hangIn(hangs.motion.hangHand)
}
    this.shown = hangs ?? this.gestures[0] ?? null
    this.worn = this.shown
    this.led = lead && standing ? this.gestures.find((g) => g.layer === lead) ?? null : null
    this.rests = lead && one?.bust ? this.gestures.find((g) => g.layer === lead) ?? null : null
  }

  /** Where the gesture of `layer` is held off where it is drawn. */
  private heldOff(layer: Anime25DGpuLayer, shape: Arm3DShape, motion: Arm3DMotion): Arm3DHeld | null {
    const drawn = motion.keyPose(1, [0, 0, 0])
    return arm3DHeldOff(layer.source.armVariant?.held, { du: norm(drawn.e), df: norm(sub(drawn.w, drawn.e)) }, this.out(shape), shape.upper, shape.fore)
  }

  /** A hand drawn touching the face (at the chin) stays on it while the head turns. */
  private touchOf(layers: readonly Anime25DGpuLayer[], shape: Arm3DShape): Followed | null {
    const tip = shape.hand[8]
    const found = nearest(layers, tip[0], tip[1], (l) => l.source.role === 'face')
    const size = Math.hypot(shape.hand[9][0] - shape.hand[0][0], shape.hand[9][1] - shape.hand[0][1])
    return found.d <= size * 0.6 ? found.at : null
  }

  /**
   * How much a hand drawn on the face is still on it, aimed as `aimed` or (null) as its gesture holds it: 1 near where it
   * was drawn, 0 a hand and a half's length off. Of where the gesture holds it, not of its motion about there: a wave
   * would come on the face and off it with each swing. By its wrist, where an aim puts it: its elbow swung round
   * (`swivel`) turns the hand there, and would take it off the face by its fingertips.
   */
  private onFace(g: Gesture, aimed: Arm3DStance | null): number {
    if (!g.touch || (!aimed && !g.held)) return 1
    const { e, w, hand: drawn } = g.motion.keyPose(1, [0, 0, 0])
    const { w: at } = poseOf(aimed ?? arm3DHeldStance({ du: norm(e), df: norm(sub(w, e)), upper: Math.hypot(e[0], e[1], e[2]), fore: Math.hypot(w[0] - e[0], w[1] - e[1], w[2] - e[2]), hand: drawn.map((q) => sub(q, w)), handRest: 0, hanging: 0 }, g.held!, this.oneLook), [0, 0, 0])
    const { hand } = g.bound.shape
    const size = Math.max(1e-6, Math.hypot(hand[9][0] - hand[0][0], hand[9][1] - hand[0][1]))
    return 1 - smoothstep(0.5 * size, 1.5 * size, Math.hypot(at[0] - w[0], at[1] - w[1], at[2] - w[2]))
  }

  /** How far `share` of the face's going takes `g`'s hand, from where the shoulder has gone (the chest carries the arm after this). */
  private faceShift(g: Gesture, share: number, mx: number, my: number): [number, number] {
    if (!g.touch) return [0, 0]
    const [fx, fy] = arm3DFollowedMoved(g.touch)
    return [(fx - mx) * share, (fy - my) * share]
  }

  request(gesture: string | null): void {
    this.wanted = gesture && this.gestures.some((g) => g.gesture === gesture) ? gesture : null
  }

  /**
   * Put the hand where `aim` says, from wherever the arm is; null lets it follow the gestures asked for again.
   * An aim that is not numbers is none.
   */
  aimAt(aim: Anime25DArmAim | null): void {
    this.aim = aim !== null && soundAim(aim) && this.gestures.length > 0 ? aim : null
  }

  /** Go down and leave the figure to its drawn arm, whatever is asked of it, for as long as `aside`. */
  standAside(aside: boolean): void {
    this.aside = aside
  }

  /** Stood aside, and wholly out: the drawn arm is the one shown. */
  get gone(): boolean {
    return this.aside && this.presence <= 0
  }

  /** Whether it is asked to put its hand somewhere (`aimAt`). */
  get aimAsked(): boolean {
    return this.aim !== null
  }

  /** An aim moved further in one frame than a hand is led (arm lengths, radians): the arm goes there, it is not put there. */
  private aimLeapt(aim: Anime25DArmAim): boolean {
    const last = this.aimLast
    if (!last || last === aim) return false
    return Math.hypot(aim.out - last.out, aim.up - last.up, aim.forward - last.forward) > 0.06
      || Math.abs((aim.swivel ?? 0) - (last.swivel ?? 0)) > 0.15
  }

  /** The aim that holds the arm as `gesture` holds it (as drawn, or off it: `held`); null without that gesture. */
  aimOf(gesture: string): Anime25DArmAim | null {
    const g = this.gestures.find((it) => it.gesture === gesture)
    if (!g) return null
    return { ...this.drawnAim(g), hand: gesture }
  }

  private drawnAim(g: Gesture): Required<Omit<Anime25DArmAim, 'hand'>> {
    if (g.held) return g.held.aim
    const d = g.bound.shape
    const drawn = g.motion.keyPose(1, [0, 0, 0])
    return arm3DAimOf(norm(drawn.e), norm(sub(drawn.w, drawn.e)), this.out(d), d.upper, d.fore)
  }

  /** Which way is out from the body for this arm: 1 the picture's right, -1 its left. */
  private out(d: Arm3DShape): number {
    return d.rest.s[0] < this.canvas.width / 2 ? -1 : 1
  }

  /** The gesture whose picture an aimed arm wears: the one named, else the one it has, else the one drawn nearest. */
  private aimLook(aim: Anime25DArmAim, shown: Gesture): Gesture {
    const named = aim.hand ? this.gestures.find((g) => g.gesture === aim.hand) : undefined
    if (named) return named
    if (this.aiming) return shown
    let best = shown
    let nearest = Infinity
    for (const g of this.gestures) {
      const at = this.drawnAim(g)
      const off = Math.hypot(at.out - aim.out, at.up - aim.up, at.forward - aim.forward)
      if (off < nearest) {
        nearest = off
        best = g
      }
    }
    return best
  }

  /** An aimed arm wearing `g`'s picture, before the body moves it; `turnedNow`, the turn its hand has now (`aimTurn`). */
  private aimed(aim: Anime25DArmAim, g: Gesture, turnedNow: number): { stance: Arm3DStance; turned: number } {
    const d = g.bound.shape
    const { du, df } = arm3DAimBones(aim, this.out(d), d.upper, d.fore)
    const drawn = g.motion.keyPose(1, [0, 0, 0])
    const depth = (du[2] * d.upper + df[2] * d.fore - drawn.w[2]) / (d.upper + d.fore)
    const from = drawn.hand.map((q) => sub(q, drawn.w))
    // A figure's hand is the arm's own, modelled whole: it turns with its forearm. A bust's is its drawing.
    const { hand, turned } = this.oneLook
      ? { hand: arm3DCarryHand(from, norm(sub(drawn.w, drawn.e)), df, depth), turned: turnedNow }
      : arm3DAimHand(from, norm(sub(drawn.w, drawn.e)), df, depth, turnedNow)
    return { stance: { du, df, upper: d.upper, fore: d.fore, hand, handRest: 0, hanging: 0 }, turned }
  }

  /** What it shows or is raising now; null while down or going down. */
  raised(): string | null {
    return this.shown?.motion.wanted ? this.shown.gesture : null
  }

  /**
   * From wherever the arm is straight to `to` held (an aim's look, another gesture), or to hanging (null): what
   * is wanted changes at once, and the transit takes the arm there.
   */
  private turnTo(to: Gesture | null): void {
    const from = this.shown!
    const next = to ?? from
    if (next !== from) {
      this.leaving = { g: from, t: 0 }
      from.motion.snap(false)
      this.shown = next
    }
    if (!this.aiming && this.aim) this.aimTurn = 0
    this.aiming = this.aim !== null
    next.motion.snap(to !== null)
    this.turned = true
  }

  /**
   * Steps the arm to `time`. Hanging, it is raised to the gesture wanted along that gesture's own way; already
   * up (or aimed), it goes straight on to the next thing wanted. Writes the layers' opacity. `loop`: the seconds
   * what it does held comes round in (0: none).
   */
  applyOpacity(time: number, loop = 0): void {
    const shown = this.shown
    if (!shown) return
    for (const g of this.gestures) g.motion.loop = loop
    this.dt = this.time === null ? 0 : Math.min(0.1, Math.max(0, time - this.time))
    this.time = time
    // A standing figure's, its whole arm drawn hanging (its hand too, or not found sure enough).
    // (One of one look is the modelled arm from the first frame on and stays it: handed back to the drawn one where
    // it hangs, the two would never quite match, and the hand would be another picture each time.)
    const handover = shown.bound.shape.restFore !== undefined && !this.oneLook
    const up = this.presence >= 1
    const aim = this.aside ? null : this.aim
    const wanted = this.aside ? null : this.wanted
    const want = this.gestures.find((g) => g.gesture === wanted) ?? null
    if (aim) {
      const look = this.aimLook(aim, shown)
      if (up && (!this.aiming || look !== shown)) this.turnTo(look)
      else if (this.aiming && this.aimLeapt(aim)) this.turned = true
      if (this.aiming) this.aimLast = aim
    }
    // (On its way out or in it stays where it hangs till it is wholly in.)
    else if (this.aiming || (up && want && want !== shown && !(shown.motion.resting && this.transit.idle))) {
      this.turnTo(want)
    }
    const now = this.shown!
    if (!this.aiming) now.motion.wanted = now.gesture === wanted
    if (!now.motion.wanted && wanted && now.motion.resting && this.transit.idle) {
      this.shown = want ?? now
    }
    else if (this.rests && !aim && !wanted && now !== this.rests && now.motion.resting && this.transit.idle) {
      this.shown = this.rests
    }
    return this.show(time, !handover || wanted !== null || aim !== null)
  }

  /** `called`: it is to be shown, moving or not. */
  private show(time: number, called: boolean): void {
    const now = this.shown!
    const dt = this.lastTime === null ? 0 : Math.min(1 / 30, Math.max(0, time - this.lastTime))
    // Turned to hanging this frame, it is still on its way (the transit takes it up once posed): for that one
    // frame nothing would hold the arm, and the drawn one would show hanging beside it.
    // (Standing aside it does not wait for its wrist to settle: the gesture it makes way for would come late. But for
    // its cloths, which are drawn with it till their layers have them back.)
    const still = this.aside ? now.motion.down && !this.cloths.some((cloth) => cloth.awake) : now.motion.resting
    const active = (called && !this.aside) || this.turned || !still || !this.transit.idle
    this.presence = this.lastTime === null
      ? active ? 1 : 0
      : Math.min(1, Math.max(0, this.presence + (active ? 1 : -1) * dt / HANDOVER))
    // It sets off once wholly in, faded in over the drawn arm where that hangs.
    if (this.presence < 1 && !this.aiming) now.motion.wanted = false
    this.lastTime = time
    now.motion.step(time)
    const leaving = this.leaving
    if (leaving) {
      leaving.t += dt
      if (leaving.t >= SWITCH || leaving.g === now) this.leaving = null
    }
    const own = this.presence >= 1
    for (const g of this.gestures) g.layer.frameOpacity = g === now && own ? 1 : 0
    // Coming in or going, the drawn arm stays whole under it: two half-shown arms darken.
    if (!own) return
    // One look: one picture of the body under the arm whatever it turns to (each gesture's draws the clothes about
    // the arm its own way, and one fading into the next would stand as a second picture beside the moving arm).
    if (this.oneLook && this.led) {
      for (const g of this.gestures) g.layer.frameOpacity = g === this.led ? 1 : 0
    }
    else
    // Between two gestures' pictures the upper layer fades over the lower, whole (two half-shown would let the body through).
    if (this.leaving) {
      const over = now.order > this.leaving.g.order
      this.leaving.g.layer.frameOpacity = over ? 1 : 1 - this.switched
      now.layer.frameOpacity = over ? this.switched : 1
    }
    for (const g of this.gestures) g.layer.frameOpacity *= 1 - this.bared
    for (const base of this.bases) base.frameOpacity = 0
    for (const piece of this.pieces) piece.frameOpacity = 0
  }

  /** How far the picture of the gesture turned to has come in over the one left (1 with none left). */
  private get switched(): number {
    return this.leaving ? smoothstep(0, 1, this.leaving.t / SWITCH) : 1
  }

  /**
   * This frame's pose, once the layers are deformed: hung from the shoulder as the body carries it, and, hanging,
   * swung as the drawn arm it stands for would be (`sway`, this frame's arm turns; the drawn arm is hidden and
   * not deformed). Left still, the arm would hang stiff beside a body that breathes and sways.
   */
  applyLift(sway?: Anime25DSecondaryDeformationFrame, body?: Arm3DBodyFrame): void {
    const g = this.shown
    if (!g) return
    const [mx, my] = this.shoulder ? arm3DFollowedMoved(this.shoulder) : [0, 0]
    // A standing figure's chest carries its arm whole, turned with it, as its bones carry the drawn sleeve: the arm
    // is posed about its resting shoulder and carried after. A bust's moves with its shoulder and its shader's lean.
    const chest = sway?.figure?.pose.chest
    const [dx, dy] = chest ? [0, 0] : [mx, my]
    const a = g.bound.shape.rest.s
    const anchor: V3 = [a[0] + dx, a[1] + dy, a[2]]
    // What the arm is asked to be this frame (its gesture's own motion, or an aim), and the transit's way there
    // from whatever it was asked before; nothing of that left, it is the gesture's motion to the last bit.
    const asked = g.motion.pose(anchor)
    const aimed = this.aiming && this.aim ? this.aimed(this.aim, g, this.aimTurn) : null
    if (aimed) this.aimTurn = aimed.turned
    const own: Arm3DStance = aimed
      ? aimed.stance
      : { du: norm(sub(asked.e, asked.s)), df: norm(sub(asked.w, asked.e)), upper: g.motion.upper, fore: Math.hypot(asked.w[0] - asked.e[0], asked.w[1] - asked.e[1], asked.w[2] - asked.e[2]), hand: asked.hand.map((q) => sub(q, asked.w)), handRest: g.motion.handRest, hanging: g.motion.hanging }
    const wanted = g.held && !this.aiming ? arm3DHeldStance(own, g.held, this.oneLook) : own
    if (this.turned) {
      this.transit.retarget(wanted)
      this.facedFrom = this.faced
    }
    this.turned = false
    const stance = this.transit.pose(wanted, Math.min(1 / 30, this.dt))
    this.stance = stance
    if (this.bustLook) {
      const at = this.gestures.indexOf(g)
      this.wear = this.wear.length === this.gestures.length ? arm3DTurnWear(this.wear, at, this.dt / WEAR) : this.gestures.map((_, i) => (i === at ? 1 : 0))
      const to = this.hangCuff + (g.cuff - this.hangCuff) * (1 - stance.hanging)
      this.cuff = this.cuff === null ? to : this.cuff + (to - this.cuff) * Math.min(1, this.dt / CUFF)
    }
    let pose = asked
    // The arm as it hangs, whatever it does: what is left of the portrait's sleeve goes with it.
    let hung = g.motion.keyPose(0, anchor)
    if (stance !== own || this.aiming) {
      pose = poseOf(stance, anchor)
    }
    const hang = g.motion.keyPose(0, anchor)
    const fore = g.bound.shape.fore
    this.restNear = 1 - smoothstep(0.03 * fore, 0.25 * fore, Math.hypot(pose.w[0] - hang.w[0], pose.w[1] - hang.w[1], pose.w[2] - hang.w[2]))
    // The sleeve's own line held off a moment as the hand first lifts, however fast: round, the sleeve is short of a
    // flared cuff's drawn mouth, and the step that leaves (a light seam) would come out lined, a stroke across the
    // body. The portrait's arm kept under it that long instead would stand beside a bending arm as a dark wedge.
    this.unlined = sleeveLineHeldOff(this.unlined, this.restNear, this.dt)
    if (g.bound.shape.restFore === undefined) this.bared = arm3DBared(this.bared, pose.e, hang.e, g.motion.restPose(anchor).e, g.bound.shape.upper, this.aiming || !!g.held, Math.min(1 / 30, this.dt))
    // A standing figure's arm is the portrait's only with its elbow there too: its hand near hanging on an arm bent
    // another way, the portrait's arm fitted to it would stand beside it a frame or two, sheared.
    const upper = g.bound.shape.upper
    this.restWhole = this.oneLook
      ? this.restNear * (1 - smoothstep(0.03 * upper, 0.25 * upper, Math.hypot(pose.e[0] - hang.e[0], pose.e[1] - hang.e[1], pose.e[2] - hang.e[2])))
      : this.restNear
    // And only once it has stayed there: an arm let fall swings through where it hangs and a little past, and the
    // portrait's arm would show for the frame it passes.
    this.restStayed = this.oneLook && this.restWhole < 0.85 ? 0 : Math.min(1, this.restStayed + this.dt / STAYED)
    // Held as drawn: its elbow where the gesture has it, its hand near (a wave swings the hand, not the elbow).
    // (An arm of one look is the modelled one wherever it is: a gesture's drawn pieces, laid on as it comes to rest
    // where that gesture draws it, would be another sleeve of another cut coming up over this one, and gone as it leaves.)
    // (A bust's one arm wears its gesture's drawn hand whole, held as drawn: of the one it wears, too.)
    for (const it of this.oneLook ? [] : new Set([g, ...(this.leaving ? [this.leaving.g] : []), ...(this.bustLook && this.worn ? [this.worn] : [])])) {
      const drawn = it.motion.restPose(anchor)
      const upper = it.bound.shape.upper
      const reach = it.bound.shape.fore
      it.near = (1 - smoothstep(0.01 * upper, 0.05 * upper, Math.hypot(pose.e[0] - drawn.e[0], pose.e[1] - drawn.e[1], pose.e[2] - drawn.e[2])))
        * (1 - smoothstep(0.35 * reach, 0.6 * reach, Math.hypot(pose.w[0] - drawn.w[0], pose.w[1] - drawn.w[1], pose.w[2] - drawn.w[2])))
      it.exact = it.near * (1 - smoothstep(0.06 * reach, 0.2 * reach, Math.hypot(pose.w[0] - drawn.w[0], pose.w[1] - drawn.w[1], pose.w[2] - drawn.w[2])))
    }
    // The arm takes the hand's picture of the gesture it has turned to once its hand is no longer the last one's.
    const worn = this.worn
    // Near hanging its hand is the one it hangs in, and wears that one's picture.
    const wears = this.oneLook && !this.aiming && this.hangs && g.motion.handTurned < 0.5 ? this.hangs : g
    if (!(this.oneLook || this.bustLook) || !worn || this.transit.idle) { this.worn = wears
}
    else if (wears !== g) {
      if (this.transit.left < 0.5) this.worn = wears
    }
    // Nor while it still shows the face the last one did and this one does not (a pointing hand's palm turning into
    // a chin rest's back): the new drawing laid on it would be the wrong way round, its palm a slab past the fingers.
    // (Arrived, it takes the picture anyway: above.)
    else if (worn !== g && worn.near <= 0.004 && handExactness(worn.bound.drawnHand, pose.hand, worn.bound.px, 2, 12, arm3DFlatHand(worn.bound.shape)) <= 0.004 && arm3DSameFace(g.bound.drawnHand, pose.hand)) { this.worn = g
}
    this.body = body
    const binding = this.bases.find((b) => b.secondaryDeformation?.arm)?.secondaryDeformation
    const rig = binding?.arm
    const k = rig ? rig.scale * stance.hanging : 0
    if (sway && rig && k > 0) {
      const left = binding.handwearSide === 'L'
      const swing = (left ? sway.armAngleL : sway.armAngleR) * k
      pose = swung(pose,
        swing,
        rig.elbow ? (left ? sway.forearmL : sway.forearmR) * k : 0,
        rig.wrist ? (left ? sway.handL : sway.handR) * k : 0)
      hung = swung(hung, swing, rig.elbow ? (left ? sway.forearmL : sway.forearmR) * k : 0, 0)
      // Lower down it hangs off the swing as the drawn arm's cloth does, lagging and swinging on (its drape):
      // without, the arm would swing about two thirds as far as the drawn one does.
      const drape = rig.drape ? (left ? sway.armDrapeL : sway.armDrapeR) * k - swing : 0
      if (drape !== 0) {
        const rest = g.bound.shape.rest
        const atElbow = drape * armDrapeWeight(rig, rest.e[1])
        const atWrist = drape * armDrapeWeight(rig, rest.w[1])
        pose = draped(pose, atElbow, atWrist)
        hung = draped(hung, atElbow, atWrist)
      }
    }
    // An arm raised to its gesture comes to the face with it. Put elsewhere (aimed, or held off its drawing), its hand is
    // on the face as far as it is where it was drawn on it. On its way, it leaves the face or comes to it with the arm.
    const raised = this.aiming ? 1 : Math.min(1, Math.max(0, (g.motion.progress - 0.85) / 0.15))
    const { left } = this.transit
    const [tx, ty] = this.faceShift(g, raised * this.onFace(g, this.aiming ? wanted : null) * (1 - left), mx, my)
    this.faced = [tx + this.facedFrom[0] * left, ty + this.facedFrom[1] * left]
    if (this.faced[0] !== 0 || this.faced[1] !== 0) pose = withHandMoved(pose, this.faced)
    let carried = (q: V3, _shoulder: V3): V3 => q
    if (chest) {
      const turn = Math.atan2(chest.b, chest.a)
      // Leaning toward the viewer or away, the arm is nearer or further with its shoulder, and shows it (figurePitch).
      const pitch = sway?.figure?.pitch
      const near = pitch?.active ? pitch.hung.scale : 1
      const c = Math.cos(turn) * near
      const sn = Math.sin(turn) * near
      carried = (q, [ax, ay]) => {
        const x = q[0] - ax
        const y = q[1] - ay
        return [ax + mx + x * c - y * sn, ay + my + x * sn + y * c, q[2]]
      }
      pose = moved(pose, (q) => carried(q, a))
    }
    // (With nothing worn yet as well: an editor asks where its first piece goes, `wornPoint`.)
    this.unleaned = arm3DWornAt(pose, this.hanging!, g.bound.shape, this.restNear >= 1)
    this.carryTo(this.unleaned)
    // (Before the body's lean: the cloth's vertices get it from the shader, as every layer's do.)
    for (const cloth of this.cloths) cloth.step(pose.s, pose.e, pose.w, 1 - this.restNear, Math.min(1 / 30, this.dt))
    // The body's lean and lift, which the figure's shader gives every layer after its own deformation: left out,
    // the arm would stand upright beside a leaning body, its shoulder parting from the sleeve's.
    const leaned = (q: V3): V3 => body ? arm3DOnBody(q, body) : q
    if (body) pose = moved(pose, leaned)
    this.placed = { by: [dx, dy], gone: [mx, my], onBody: (q, shoulder) => leaned(carried(q, shoulder)) }
    this.pose = pose
    if (this.bustLook) this.hangSleeves(g, hung, stance.hanging)
  }

  /**
   * What each picture of the body keeps of the portrait's sleeve, hung where the arm hangs (`hung`, before the body's
   * lean). A bust's are carried whole: nothing else moves their vertices. Shown or not: the picture's cut sides are
   * followed on them (`following`), and would stay where the arm was when one was last seen.
   */
  private hangSleeves(g: Gesture, hung: Arm3DPose, hanging: number): void {
    const { body } = this
    const on = (q: V3): V3 => body ? arm3DOnBody(q, body) : q
    const was = g.motion.keyPose(0, g.bound.shape.rest.s)
    const now = { s: on(hung.s), e: on(hung.e), w: on(hung.w) }
    for (const { layer } of this.gestures) {
      const m = layer.layerTransform
      const moved = arm3DHungSleeve(layer.rest, layer.deformed, was, now, hanging, (x, y) => {
        const q = on([m[0] * x + m[3] * y + m[6], m[1] * x + m[4] * y + m[7], 0])
        return [q[0], q[1]]
      })
      if (moved) layer.geometryDirty = true
    }
  }

  /**
   * What of this arm a touch at (`x`, `y`) of the canvas is told by: `hanging`, by the portrait's own layers of it
   * (`bases`, `pieces`), which it is drawn as; up or put somewhere, by where it is, the gesture's layer it is `on` there
   * (null beside it), its `upper` arm alone, or its forearm `crossed` over that. Null while it is not whole: what is drawn is the portrait's.
   */
  touchedAt(x: number, y: number): { hanging: boolean; on: Anime25DGpuLayer | null; upper: boolean; crossed: boolean } | null {
    const g = this.oneLook || this.bustLook ? this.worn : this.shown
    const now = this.presence < 1 ? null : this.frame()
    if (!g || !now) return null
    const { pose, foot, sides, hanging } = now.frame
    if (hanging > 0.5) return { hanging: true, on: null, upper: false, crossed: false }
    const part = arm3DInPicture(foot, sides, x, y) ? arm3DTouched(g.bound.shape, pose, x, y, hanging) : null
    return { hanging: false, on: part && g.layer, upper: part === 'upper', crossed: part === 'fore' && arm3DFolded(pose) }
  }

  /** This frame's arm, for the view; null before the first lift. */
  frame(): { bound: Arm3DBound; frame: Arm3DFrame } | null {
    if (this.oneLook || this.bustLook) return this.worn ? this.frameOf(this.worn, this.presence) : null
    return this.shown ? this.frameOf(this.shown, this.presence * this.switched) : null
  }

  /** The arm in the picture of the gesture it just turned from, drawn under this frame's while that comes in; null else. */
  leavingFrame(): { bound: Arm3DBound; frame: Arm3DFrame } | null {
    return this.leaving && !this.oneLook && !this.bustLook ? this.frameOf(this.leaving.g, this.presence) : null
  }

  private frameOf(g: Gesture, presence: number): { bound: Arm3DBound; frame: Arm3DFrame } | null {
    const stance = this.stance
    if (!this.pose || !stance || presence <= 0) return null
    let also: Arm3DFrame['also']
    if (this.bustLook) {
      if (this.cuff !== null) g.bound.shape.cuff = this.cuff
      // Its sleeve this frame: its gestures' by their shares, hanging the leading one's.
      const lead = this.rests ? this.gestures.indexOf(this.rests) : -1
      const hung = lead >= 0 ? smoothstep(0.55, 0.995, stance.hanging) : 0
      const wears = this.gestures.map((it) => it.own)
      const shown = Math.max(0, this.gestures.indexOf(this.shown ?? g))
      const wear = arm3DMixedWear(wears, this.wear, shown, lead, hung)
      Object.assign(g.bound.shape, { radius: wear.radius, foreShift: wear.foreShift, restEnd: wear.restEnd })
      g.bound.ink = wear.ink
      const drawn = arm3DWearDrawn(this.wear, this.gestures.indexOf(g), lead, hung)
      also = [{ bound: (drawn.other ? this.gestures[drawn.other[0]] : g).bound, weight: drawn.other ? drawn.other[1] : 0 }, { bound: (this.rests ?? g).bound, weight: drawn.lead }]
      if (also.every((a) => a.weight <= 0)) also = undefined
    }
    const pts = this.foot.map(arm3DFollowedAt).sort((a, b) => a[0] - b[0])
    const foot = pts.length <= 16 ? pts : Array.from({ length: 16 }, (_, k) => pts[Math.round(k * (pts.length - 1) / 15)])
    const sides: [number, number] = [arm3DCutSide(this.sides[0], -1), arm3DCutSide(this.sides[1], 1)]
    // Gone soon as it lifts: a still copy of the hanging arm beside the moving one.
    const to = this.restWhole > 0.85 && !this.oneLook ? affineFit(g.bound.restArm.at, armPoints(this.pose)) : null
    const [x, y, w, h] = g.bound.restArm.rect
    const rest = to && { corners: [[x, y], [x + w, y], [x + w, y + h], [x, y + h]].flatMap(([cx, cy]) => [to[0] * cx + to[1] * cy + to[2], to[3] * cx + to[4] * cy + to[5]]), alpha: smoothstep(0.85, 1, this.restWhole) * (this.oneLook ? smoothstep(0.55, 1, this.restStayed) : 1) }
    // The portrait's own hand comes onto a hand turning into it over the middle of the turn only: half on, the
    // lines of its curled fingers would lie across the back of an open hand for as long as the arm takes to fall.
    const handRest = this.oneLook ? smoothstep(0.3, 0.7, stance.handRest) : stance.handRest
    // (Not while aiming: an aimed hand is its drawing grown or shrunk with the reach, its own picture all the way.)
    const switching = this.transit.idle || this.aiming ? 0 : this.transit.left
    return { bound: g.bound, frame: { pose: this.pose, presence, handRest, hanging: stance.hanging, restNear: this.restNear, unlined: this.unlined, view: this.canvas, foot, sides, held: this.heldMesh(g), rest, ...(also ? { also } : {}), ...(switching > 0 ? { switching } : {}) } }
  }

  /** The gesture layer's mesh where the figure draws it this frame, for its drawn upper arm under the arm held there. */
  private heldMesh(g: Gesture): Arm3DFrame['held'] {
    if (g.near <= 0.004) return undefined
    const { rest } = g.layer
    // Where the figure draws it: its own transform too (a rigid layer's: her breath, in the body's group its share of
    // her head's turn, nod and roll, and a standing figure's bones and lean). (A layer hidden this frame keeps the
    // transform it was last drawn with, as its `deformed`.)
    const drawn = arm3DLayerDrawn(g.layer.deformed, g.layer.layerTransform)
    const n = rest.length / 2
    const pos = new Float32Array(n * 2)
    for (let i = 0; i < n; i += 1) {
      const q = this.body ? arm3DOnBody([drawn[i * 2], drawn[i * 2 + 1], 0], this.body) : [drawn[i * 2], drawn[i * 2 + 1]]
      pos[i * 2] = q[0]
      pos[i * 2 + 1] = q[1]
    }
    return { pos, ...this.heldPicture(g.layer), near: g.near, exact: g.exact, toDrawn: affineFit(pos, rest) }
  }

  /** Where each vertex of a gesture's layer lies in its picture, and its triangles. */
  heldPicture({ rest, indices, source }: Anime25DGpuLayer): { uv: Float32Array; idx: ArrayLike<number> } {
    const uv = new Float32Array(rest.length)
    for (let i = 0; i < rest.length; i += 2) {
      uv[i] = (rest[i] - source.x) / source.w
      uv[i + 1] = (rest[i + 1] - source.y) / source.h
    }
    return { uv, idx: indices }
  }

  /** The arm as the portrait hangs it, which what it wears is drawn on. */
  private get hanging(): Arm3DPose | null {
    const g = this.rests ?? this.hangs ?? this.gestures[0]
    return g ? arm3DWornOn(g.motion, g.bound.shape) : null
  }

  /** Wears `pieces` in place of what it wore: they go with it, drawn over it. */
  carry(pieces: readonly CarriedPiece[]): void {
    for (const { layer } of this.pieceBones) layer.follows = false
    const hanging = pieces.length ? this.hanging : null
    this.pieceBones = hanging
      ? pieces.map(({ layer, x, y }) => ({ layer, bone: arm3DBoneAt(x, y, hanging) }))
      : []
    const on = (upper: boolean) => this.pieceBones.filter(({ bone }) => arm3DOnUpperArm(bone) === upper).map(({ layer }) => layer)
    this.carried = { upper: on(true), lower: on(false) }
  }

  /** What it wears, on its upper arm and past it, each in the order she is drawn. */
  carried: { readonly upper: readonly Anime25DGpuLayer[]; readonly lower: readonly Anime25DGpuLayer[] } = { upper: [], lower: [] }

  /** What it wears where the arm at `pose` (before the body's lean) has it; not shown, it leaves them to the drawn arm. */
  private carryTo(pose: Arm3DPose): void {
    if (this.pieceBones.length === 0) return
    const hanging = this.hanging!
    const shown = this.presence > 0
    for (const { layer, bone } of this.pieceBones) {
      layer.follows = shown
      if (!shown) continue
      layer.layerTransform.set(columns(arm3DCarried(bone, hanging, pose)))
      // Its vertices as they rest, or as the chains it is given swing it.
      if (layer.piecePhysics?.given) continue
      if (layer.deformed.every((value, i) => value === layer.rest[i])) continue
      layer.deformed.set(layer.rest)
      layer.geometryDirty = true
    }
  }

  /**
   * For a point of what it wears: as the arm hangs → where that is drawn now (`now`), or the other way, for the middle
   * of a piece (`hanging`); on `bone`, or the one it goes with. Null while it leaves them to the drawn arm, and before
   * its first frame.
   */
  wornPoint(to: 'now' | 'hanging', x: number, y: number, bone?: number): Anime25DWornPoint | null {
    const { hanging, unleaned: pose, body } = this
    if (!hanging || !pose || this.presence <= 0 || !Number.isFinite(x) || !Number.isFinite(y)) return null
    const lean = (px: number, py: number): readonly [number, number] => {
      if (!body) return [px, py]
      const [qx, qy] = arm3DOnBody([px, py, 0], body)
      return [qx, qy]
    }
    return (to === 'now' ? arm3DWornNow : arm3DWornHanging)(x, y, { hanging, pose, lean }, bone)
  }

  /**
   * Where its bones are drawn now (null while the drawn arm is shown), or, with `aim`, where they would be with the
   * hand there (`aimAt`), the body as it is now: worked out only, nothing of the arm changed or drawn. Null for an aim
   * that is not numbers, and before the first frame.
   */
  bones(aim?: Anime25DArmAim): Anime25DArmBones | null {
    const { placed, shown, pose } = this
    if (!placed || !shown) return null
    if (!aim) return pose && this.presence > 0 ? bonesOf(((this.oneLook || this.bustLook) && this.worn || shown).gesture, pose) : null
    if (!soundAim(aim)) return null
    const g = this.aimLook(aim, shown)
    const { stance } = this.aimed(aim, g, this.aiming ? this.aimTurn : 0)
    const shoulder = g.bound.shape.rest.s
    const there = poseOf(stance, [shoulder[0] + placed.by[0], shoulder[1] + placed.by[1], shoulder[2]])
    const onFace = withHandMoved(there, this.faceShift(g, this.onFace(g, stance), ...placed.gone))
    return bonesOf(g.gesture, moved(onFace, (q) => placed.onBody(q, shoulder)))
  }

  /** Whether it hands back to the drawn arm where it hangs: its gestures do not share one look (`arm3DOneLook`). */
  get handsBack(): boolean {
    return !this.oneLook && !this.bustLook
  }

  /** Of each of its gestures' layers, the picture it is drawn from now: to be put back (`undo`), or let go (`takeTextures`). */
  worn3D(): Map<Anime25DGpuLayer, Anime25DGpuLayer['ownTexture']> {
    return new Map(this.given.map((layer) => [layer, layer.ownTexture]))
  }

  /**
   * Takes the textures of `next`, the same side made again from other pixels, in place of its own, which go; its pose,
   * its motion and what it follows stay. `next` is not to be used after. `worn`: its layers' pictures before.
   */
  takeTextures(next: Arm3DSide, worn: ReturnType<Arm3DSide['worn3D']>): void {
    for (const g of this.gestures) {
      const made = next.gestures.find((it) => it.layer === g.layer)
      if (!made) continue
      const before = { ...g.bound }
      const { shape, elbowTwist } = g.bound
      // (The same objects still: a frame's drawing and a pose name the gesture by its bound arm, its motion holds the shape.)
      Object.assign(shape, { worn: made.bound.shape.worn, restBand: made.bound.shape.restBand, restOver: made.bound.shape.restOver })
      become(g.bound, { ...made.bound, shape, elbowTwist })
      g.own.ink = made.own.ink
      this.view.release(before)
    }
    for (const [layer, texture] of worn) {
      if (texture && texture !== layer.ownTexture) this.view.releaseTexture(texture.texture)
    }
    arm3DUnfollow(next.following)
    next.following = []
  }

  /** Lets go what a side made again had made when it failed or was stopped, the layers' pictures (`worn`) as they were. */
  undo(worn: ReturnType<Arm3DSide['worn3D']>): void {
    const followers = this.bases.map((base) => base.followers)
    for (const [layer, texture] of worn) {
      if (layer.ownTexture === texture) layer.ownTexture = null
    }
    this.dispose()
    for (const [layer, texture] of worn) {
      layer.ownTexture = texture
      layer.follows = true
    }
    this.bases.forEach((base, i) => { base.followers = followers[i] })
  }

  dispose(): void {
    for (const { layer } of this.pieceBones) layer.follows = false
    arm3DUnfollow(this.following)
    this.following = []
    for (const layer of this.given) {
      if (this.gestures.some((g) => g.layer === layer)) continue
      layer.follows = false
      if (layer.ownTexture) {
        this.view.releaseTexture(layer.ownTexture.texture)
        layer.ownTexture = null
      }
    }
    this.given = []
    for (const g of this.gestures) {
      this.view.release(g.bound)
      g.layer.follows = false
      if (g.layer.ownTexture) {
        this.view.releaseTexture(g.layer.ownTexture.texture)
        g.layer.ownTexture = null
      }
    }
    for (const base of this.bases) base.followers = undefined
    for (const cloth of this.cloths) cloth.dispose()
    this.cloths = []
  }
}

/** An affine map (`affineFit`'s six) as a layer's transform, column by column. */
function columns([a, b, x, c, d, y]: readonly number[]): number[] {
  return [a, c, 0, b, d, 0, x, y, 1]
}

/** The figure's whole-body motion this frame, as its shader applies it to every layer. */
export type Arm3DBodyFrame = Pick<Anime25DRenderFrame, 'bodyPivotX' | 'bodyPivotY' | 'bodyRotationCosine' | 'bodyRotationSine' | 'bodyBendHeight' | 'bodyLift'>

/**
 * A layer's vertices (`deformed`) where the renderer draws them: through its transform (`m`, column-major, as
 * `u_layer_transform`), written as the vertex shader writes it, in single precision (a GPU may fuse or order its sums
 * otherwise, within a float's last place).
 */
export function arm3DLayerDrawn(deformed: ArrayLike<number>, m: ArrayLike<number>): Float32Array {
  const out = new Float32Array(deformed.length)
  for (let i = 0; i < deformed.length; i += 2) {
    const x = deformed[i]
    const y = deformed[i + 1]
    out[i] = Math.fround(Math.fround(Math.fround(m[0] * x) + Math.fround(m[3] * y)) + m[6])
    out[i + 1] = Math.fround(Math.fround(Math.fround(m[1] * x) + Math.fround(m[4] * y)) + m[7])
  }
  return out
}

/** `q` as the figure's shader moves a layer's point: leaned about the pivot (the torso bending into it), then lifted. */
export function arm3DOnBody(q: V3, body: Arm3DBodyFrame): V3 {
  const x = q[0] - body.bodyPivotX
  const y = q[1] - body.bodyPivotY
  let share = 1
  if (body.bodyBendHeight > 0) {
    const t = Math.max(0, Math.min(1, -y / body.bodyBendHeight))
    share = t * t * (3 - 2 * t)
  }
  const angle = Math.atan2(body.bodyRotationSine, body.bodyRotationCosine) * share
  const c = Math.cos(angle)
  const sn = Math.sin(angle)
  const point = { x: body.bodyPivotX + x * c - y * sn, y: body.bodyPivotY + x * sn + y * c }
  applyBodyLift(point, body.bodyLift)
  return [point.x, point.y, q[2]]
}

/** How long an arm has hung before the portrait's own arm is all there again (seconds). */
const STAYED = 0.3

/**
 * How far the sleeve's own line is still held off (1 hanging): let go over a fifth of a second from when the hand
 * starts to leave hanging, however fast it goes; back only as the hand comes back to hanging.
 */
export function sleeveLineHeldOff(previous: number, restNear: number, dt: number): number {
  return Math.max(smoothstep(0.85, 1, restNear), previous - dt / 0.2)
}

/**
 * The affine map taking each `from` point (x, y pairs) nearest its `to` point, least squares, as the rows
 * [a, b, c, d, e, f] of x' = a·x + b·y + c, y' = d·x + e·y + f; null when the points are all on one line.
 */
export function affineFit(from: ArrayLike<number>, to: ArrayLike<number>): [number, number, number, number, number, number] | null {
  const n = Math.min(from.length, to.length) >> 1
  let sxx = 0; let sxy = 0; let syy = 0; let sx = 0; let sy = 0
  let ux = 0; let uy = 0; let u1 = 0; let vx = 0; let vy = 0; let v1 = 0
  for (let i = 0; i < n; i += 1) {
    const x = from[i * 2]
    const y = from[i * 2 + 1]
    const u = to[i * 2]
    const v = to[i * 2 + 1]
    sxx += x * x; sxy += x * y; syy += y * y; sx += x; sy += y
    ux += u * x; uy += u * y; u1 += u; vx += v * x; vy += v * y; v1 += v
  }
  // Normal equations, [sxx sxy sx; sxy syy sy; sx sy n] · coefficients = right.
  const m = [sxx, sxy, sx, sxy, syy, sy, sx, sy, n]
  const det = m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6]) + m[2] * (m[3] * m[7] - m[4] * m[6])
  if (Math.abs(det) < 1e-9) return null
  const solve = (r0: number, r1: number, r2: number): [number, number, number] => {
    const at = (c: number[]) => c[0] * (c[4] * c[8] - c[5] * c[7]) - c[1] * (c[3] * c[8] - c[5] * c[6]) + c[2] * (c[3] * c[7] - c[4] * c[6])
    return [
      at([r0, m[1], m[2], r1, m[4], m[5], r2, m[7], m[8]]) / det,
      at([m[0], r0, m[2], m[3], r1, m[5], m[6], r2, m[8]]) / det,
      at([m[0], m[1], r0, m[3], m[4], r1, m[6], m[7], r2]) / det,
    ]
  }
  return [...solve(ux, uy, u1), ...solve(vx, vy, v1)]
}
