import type { Arm3DSide } from '../arm3d/arm3dArm'
import type { V3 } from '../arm3d/arm3dMath'
import type { Arm3DBound } from '../arm3d/arm3dView'
import type { Anime25DArmVariants, DrawnArm, DrawnArms } from '../arms/armVariantPresenter'
import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Anime25DBodyLift } from '../body/bodyLift'
import type { CollarClipMesh } from '../clothes/collarRuntime'
import type { Anime25DContinuousMouthShape } from '../face/continuousMouth'
import type { ContinuousMouthTexture } from '../face/continuousMouthTexture'
import type { Anime25DSpinnerFrame } from '../face/spinnerSticker'
import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DDrawing } from '../package/drawing'
import type { Anime25DRenderableLayer, Anime25DRenderFrame } from '../render/renderer'
import type { DrawnFrame } from '../stage/drawnFrame'
import type { Anime25DArmPose, Anime25DClothPose, Anime25DDrawnArmPose, Anime25DLayerPose, Anime25DPose } from './pose'
import { cutFrom } from '../clothes/partSplit'
import { POSE_VERSION } from './pose'

// Taking a drawn frame as a pose, and a pose as a frame to draw. The frame drawn for a pose is made of shadows of the
// layers: the same meshes and textures, the pose's place, opacity and colour; the live layers are not touched.

/** The figure a pose is taken of and drawn on. */
export interface PoseFigure {
  layers: readonly Anime25DGpuLayer[]
  collarClip: CollarClipMesh | null
  armVariants: Anime25DArmVariants
  mouth: ContinuousMouthTexture | null
  drawing?: Readonly<Anime25DDrawing>
}

/**
 * What tells one package's poses from another's: its layers as it says them (their modelled arms too), however it has
 * been written out since. A piece cut out of a layer here is told by its name: where it was cut is read from pixels,
 * which no two browsers need give alike. Whether a pose's numbers are as many as this figure's, poseFits says.
 */
export function figureKey({ layers, collarClip, armVariants, mouth }: PoseFigure): string {
  const parts = layers.map(({ source }) => cutFrom(source) === undefined ? told(source) : source.name)
  for (const { side, arm } of armVariants.modelledArms()) parts.push(`${side}:${arm.gestures.map(g => g.gesture).join()}`)
  parts.push(`collar:${collarClip?.deformed.length ?? 0}`, `mouth:${mouth !== null}`)
  let hash = 0x811C9DC5
  for (const char of parts.join('|')) hash = Math.imul(hash ^ char.codePointAt(0)!, 0x01000193) >>> 0
  return `${layers.length}-${hash.toString(16)}`
}

/** A value as one text, whatever order its keys are in and however its numbers end. */
function told(value: unknown): string {
  // (No step a number of few decimals falls just between: its last place would say which way it went.)
  if (typeof value === 'number') return String(Math.round(value * Math.E * 100_000))
  if (typeof value !== 'object' || value === null) return JSON.stringify(value) ?? ''
  if (Array.isArray(value)) return `[${value.map(told).join()}]`
  const own = value as Record<string, unknown>
  return `{${Object.keys(own).filter(key => own[key] !== undefined).sort().map(key => `${key}:${told(own[key])}`).join()}}`
}

/** A moving layer's vertices as the GPU has them between ticks: as the figure is drawn. */
export function onGpu(layer: Anime25DGpuLayer): Float32Array {
  return layer.hangBend ? layer.uploaded ?? layer.rest : layer.deformed
}

/** A layer whose vertices move. */
export function moves(layer: Anime25DGpuLayer): boolean {
  return layer.vertexBuffer !== null && layer.deformed !== layer.rest
}

export function capturePose(
  figure: PoseFigure,
  drawn: DrawnFrame,
  state: { key: string, time: number, driver: Anime25DDriver, mouth: Readonly<Anime25DContinuousMouthShape> | null },
): Anime25DPose {
  const { layers } = figure
  return {
    version: POSE_VERSION,
    figure: state.key,
    time: state.time,
    driver: { ...state.driver },
    frame: { ...drawn.renderFrame, ...(drawn.renderFrame.bodyLift ? { bodyLift: { ...drawn.renderFrame.bodyLift } } : {}) },
    order: Uint16Array.from(drawn.layers, layer => layers.indexOf(layer as Anime25DGpuLayer)),
    layers: layers.map(layer => ({
      transform: layer.layerTransform.slice(),
      opacity: layer.frameOpacity,
      multiply: layer.frameMultiply?.slice() ?? null,
      behindFace: layer.behindFace ?? 0,
      vertices: moves(layer) ? onGpu(layer).slice() : null,
    })),
    collar: figure.collarClip?.deformed.slice() ?? null,
    mouth: state.mouth ? { ...state.mouth } : null,
    // (Every brow shows as much as the others.)
    browOverHair: layers.find(layer => layer.source.role === 'eyebrow')?.overHair ?? 0,
    ...(drawn.switched ? { switched: [...drawn.switched] } : {}),
    sticker: drawn.sticker ? { ...drawn.sticker } : null,
    arms: figure.armVariants.modelledArms().map(({ side, arm }) => captureArms(side, arm, drawn.arms.find(it => it.side === side))),
  }
}

function captureArms(side: Anime25DArmPose['side'], arm: Arm3DSide, drawn: DrawnArms | undefined): Anime25DArmPose {
  return {
    side,
    now: drawn?.now ? captureArm(arm, drawn.now) : null,
    leaving: drawn?.leaving ? captureArm(arm, drawn.leaving) : null,
    cloths: arm.cloths.map((cloth) => {
      const fold = drawn?.cloths.find(it => it.cloth === cloth)?.fold
      return fold ? { nodes: fold.nodes.slice(), under: fold.under.slice(), front: fold.front.slice() } : null
    }),
  }
}

function captureArm(arm: Arm3DSide, { bound, frame, twist }: DrawnArm): Anime25DDrawnArmPose {
  const named = (of: unknown) => arm.gestures.find(g => g.bound === of)!.gesture
  const { shape } = bound
  return {
    gesture: named(bound),
    twist: twist ?? null,
    cuff: shape.cuff,
    radius: [...shape.radius],
    ...(shape.foreShift ? { foreShift: [...shape.foreShift] } : {}),
    restEnd: shape.restEnd,
    ink: bound.ink ?? null,
    joints: { s: [...frame.pose.s], e: [...frame.pose.e], w: [...frame.pose.w], hand: frame.pose.hand.map(point => [...point]) },
    presence: frame.presence,
    handRest: frame.handRest,
    hanging: frame.hanging,
    restNear: frame.restNear,
    unlined: frame.unlined,
    foot: frame.foot.map(point => [...point]),
    sides: [...frame.sides],
    held: frame.held ? { pos: frame.held.pos.slice(), near: frame.held.near, exact: frame.held.exact, toDrawn: frame.held.toDrawn ? [...frame.held.toDrawn] : null } : null,
    rest: frame.rest ? { corners: [...frame.rest.corners], alpha: frame.rest.alpha } : null,
    also: frame.also?.map(other => ({ gesture: named(other.bound), weight: other.weight })) ?? null,
    switching: frame.switching ?? 0,
  }
}

const finite = (value: unknown): value is number => Number.isFinite(value)
const floats = (value: unknown, length: number) => value instanceof Float32Array && value.length === length && value.every(finite)
/** A list of that many (a hole in it is something that is not one of them). */
const each = (value: unknown, length: number, is: (it: unknown, i: number) => boolean) => Array.isArray(value) && value.length === length && Array.from<unknown>(value).every(is)
const list = (value: unknown, length: number) => each(value, length, finite)
const record = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null
/** Every one of `like`'s numbers is a number of the value's. */
const has = (value: unknown, like: object): boolean => record(value) && Object.keys(like).every(key => finite(value[key]))

/** Whether a pose is of this figure, whole: every layer, vertex and arm it is drawn with. Anything may be asked. */
export function poseFits(figure: PoseFigure, key: string, pose: Readonly<Anime25DPose>): boolean {
  const { layers, collarClip } = figure
  // A pose of version 1 held as it was made differs only in its driver's keys, which drawing does not read.
  if (!record(pose) || (pose.version !== POSE_VERSION && pose.version !== 1) || pose.figure !== key) return false
  if (!(pose.order instanceof Uint16Array) || pose.order.length !== layers.length || new Set(pose.order).size !== layers.length || pose.order.some(at => at >= layers.length)) return false
  if (!has(pose.frame, FRAME) || (pose.frame.bodyLift !== undefined && !liftFits(pose.frame.bodyLift))) return false
  if (!each(pose.layers, layers.length, (own, i) => layerFits(layers[i]!, own))) return false
  if (collarClip ? !floats(pose.collar, collarClip.deformed.length) : pose.collar !== null) return false
  if (figure.mouth ? !has(pose.mouth, MOUTH) : pose.mouth !== null) return false
  if (pose.browOverHair !== undefined && !finite(pose.browOverHair)) return false
  if (pose.switched !== undefined && !list(pose.switched, figure.drawing?.switches?.length ?? 0)) return false
  if (pose.sticker !== null && !has(pose.sticker, STICKER)) return false
  const arms = figure.armVariants.modelledArms()
  return each(pose.arms, arms.length, (own, i) => armFits(arms[i]!.side, arms[i]!.arm, own))
}

function layerFits(layer: Anime25DGpuLayer, value: unknown): boolean {
  const own = value as Readonly<Anime25DLayerPose>
  return record(value) && floats(own.transform, 9) && finite(own.opacity) && finite(own.behindFace)
    && (own.multiply === null || floats(own.multiply, 3))
    // (A bust's gesture layer did not move up to 0.5.1: a pose of then has none, and lay as it rests.)
    && ((moves(layer) && floats(own.vertices, layer.rest.length)) || (own.vertices === null && (!moves(layer) || layer.source.role === 'arm-variant')))
}

const liftFits = (lift: Readonly<Anime25DBodyLift>) => has(lift, LIFT) && [lift.pitch, lift.depth, lift.shoulderY].every(value => value === undefined || finite(value))

const LIFT: Anime25DBodyLift = { centerX: 0, upperY: 0, lowerY: 0, amount: 0 }
const FRAME: Omit<Anime25DRenderFrame, 'bodyLift'> = { viewWidth: 0, viewHeight: 0, bodyPivotX: 0, bodyPivotY: 0, bodyRotationCosine: 0, bodyRotationSine: 0, bodyBendHeight: 0, time: 0, eyeCry: 0 }
const MOUTH: Anime25DContinuousMouthShape = { wide: 0, round: 0, narrow: 0 }
const STICKER: Anime25DSpinnerFrame = { time: 0, amount: 0, x: 0, y: 0, size: 0 }

function armFits(side: string, arm: Arm3DSide, value: unknown): boolean {
  const own = value as Readonly<Anime25DArmPose>
  return record(value) && own.side === side && [own.now, own.leaving].every(it => it === null || drawnFits(arm, it))
    && each(own.cloths, arm.cloths.length, (cloth, i) => cloth === null || (record(cloth) && arm.cloths[i]!.fits(cloth as unknown as Anime25DClothPose)))
}

function drawnFits(arm: Arm3DSide, it: Readonly<Anime25DDrawnArmPose>): boolean {
  const gesture = record(it) && arm.gestures.find(g => g.gesture === it.gesture)
  if (!gesture) return false
  const { joints, held, rest, also } = it
  return (it.twist === null || finite(it.twist)) && (it.ink === null || finite(it.ink))
    && (it.switching === undefined || finite(it.switching))
    && [it.cuff, it.restEnd, it.presence, it.handRest, it.hanging, it.restNear, it.unlined].every(finite)
    // (A bust's arm between gestures wears the sleeve of another of them.)
    && arm.gestures.some(g => list(it.radius, g.own.radius.length))
    && (it.foreShift === undefined || (it.radius.length >= 4 && list(it.foreShift, it.radius.length / 2)))
    && record(joints) && [joints.s, joints.e, joints.w].every(at => list(at, 3))
    && each(joints.hand, gesture.bound.shape.hand.length, at => list(at, 3))
    && Array.isArray(it.foot) && it.foot.length <= 16 && each(it.foot, it.foot.length, at => list(at, 2))
    && each(it.sides, 2, at => typeof at === 'number' && !Number.isNaN(at))
    && (held === null || (record(held) && floats(held.pos, gesture.layer.rest.length) && finite(held.near) && finite(held.exact) && (held.toDrawn === null || list(held.toDrawn, 6))))
    && (rest === null || (record(rest) && list(rest.corners, 8) && finite(rest.alpha)))
    && (also === null || each(also, 2, other => record(other) && finite(other.weight) && arm.gestures.some(g => g.gesture === other.gesture)))
}

/** A pose as it is drawn, for as long as it is shown. */
export interface PoseFrame extends DrawnFrame {
  /** Takes the arms' pictures from the figure again: an arm was made in other colours, and those it had are gone. */
  retake: () => void
}

/** The frame that draws a pose that fits: it holds nothing of the pose's own. */
export function poseFrame(figure: PoseFigure, pose: Readonly<Anime25DPose>): PoseFrame {
  const { layers } = figure
  const arms = figure.armVariants.modelledArms()
  // A cloth away from its layer: the layer wears its picture without it.
  const without = new Map(arms.flatMap(({ arm }, i) => arm.cloths.flatMap((cloth, at) => pose.arms[i]!.cloths[at] ? [[cloth.host, cloth.without] as const] : [])))
  const worn = new Set(arms.flatMap(({ arm }) => arm.cloths.map(cloth => cloth.host)))
  const shadows = new Map<Anime25DRenderableLayer, Anime25DGpuLayer>(layers.map((layer, i) => {
    const own = pose.layers[i]!
    return [layer, {
      ...layer,
      layerTransform: own.transform.slice(),
      frameOpacity: own.opacity,
      frameMultiply: own.multiply?.slice(),
      behindFace: own.behindFace,
      ...(pose.browOverHair !== undefined && layer.source.role === 'eyebrow' ? { overHair: pose.browOverHair } : {}),
      ...(worn.has(layer) ? { ownTexture: without.get(layer) ?? null } : {}),
    }]
  }))
  const shadow = <T extends Anime25DRenderableLayer>(layer: T): Anime25DGpuLayer => shadows.get(layer)!
  for (const own of shadows.values()) {
    // A glint on a piece of jewellery passes and is not part of the pose: it is drawn only live.
    if (own.followers) own.followers = own.followers.flatMap(follower => shadows.has(follower) ? [shadow(follower)] : [])
    if (own.crownOccluders) own.crownOccluders = own.crownOccluders.map(crown => ({ ...crown, layer: shadow(crown.layer) }))
  }
  // What a modelled arm wears goes with it as the pose has that arm, up or not, not as she now stands.
  for (const [i, { arm }] of arms.entries()) {
    for (const layer of [...arm.carried.upper, ...arm.carried.lower]) shadow(layer).follows = pose.arms[i]!.now !== null
  }
  const bound: Array<() => void> = []
  const drawn = (arm: Arm3DSide, canvas: { width: number, height: number }, own: Readonly<Anime25DDrawnArmPose>): DrawnArm => {
    const as = boundAs(arm, own)
    const made = drawnArm(arm, canvas, own, as())
    bound.push(() => { made.bound = as() })
    return made
  }
  return {
    retake: () => {
      for (const layer of layers) {
        if (!worn.has(layer)) shadow(layer).ownTexture = layer.ownTexture
      }
      for (const take of bound) take()
    },
    layers: Array.from(pose.order, at => shadow(layers[at]!)),
    drawing: figure.drawing,
    switched: pose.switched && [...pose.switched],
    collarClip: figure.collarClip,
    renderFrame: { ...pose.frame, ...(pose.frame.bodyLift ? { bodyLift: { ...pose.frame.bodyLift } } : {}) },
    arms: arms.map(({ side, arm, canvas }, i) => {
      const own = pose.arms[i]!
      return {
        side,
        leaving: own.leaving && drawn(arm, canvas, own.leaving),
        now: own.now && drawn(arm, canvas, own.now),
        carried: { upper: arm.carried.upper.map(shadow), lower: arm.carried.lower.map(shadow) },
        front: arm.front.map(shadow),
        cloths: arm.cloths.flatMap((cloth, at) => {
          const fold = own.cloths[at]
          return fold ? [{ cloth, fold: { nodes: fold.nodes.slice(), under: fold.under.slice(), front: fold.front.slice() }, host: shadow(cloth.host), over: cloth.over.map(shadow) }] : []
        }),
      }
    }),
    sticker: pose.sticker && { ...pose.sticker },
  }
}

/** The arm as its gesture binds it when asked, with the sleeve and elbow the pose wears: a copy, which drawing may turn. */
function boundAs(arm: Arm3DSide, own: Readonly<Anime25DDrawnArmPose>): () => Arm3DBound {
  const { bound } = arm.gestures.find(g => g.gesture === own.gesture)!
  const { cuff, restEnd } = own
  const radius = [...own.radius]
  const foreShift = own.foreShift && [...own.foreShift]
  const ink = own.ink ?? undefined
  const elbowTwist = own.twist ?? undefined
  return () => ({ ...bound, shape: { ...bound.shape, cuff, radius: [...radius], foreShift: foreShift && [...foreShift], restEnd }, ink, elbowTwist })
}

function drawnArm(arm: Arm3DSide, canvas: { width: number, height: number }, own: Readonly<Anime25DDrawnArmPose>, bound: Arm3DBound): DrawnArm {
  const of = (name: string) => arm.gestures.find(g => g.gesture === name)!
  const { layer } = of(own.gesture)
  const point = (at: readonly number[]) => [at[0], at[1], at[2]] as V3
  return {
    bound,
    twist: own.twist ?? undefined,
    frame: {
      pose: { s: point(own.joints.s), e: point(own.joints.e), w: point(own.joints.w), hand: own.joints.hand.map(point) },
      presence: own.presence,
      handRest: own.handRest,
      hanging: own.hanging,
      restNear: own.restNear,
      unlined: own.unlined,
      view: canvas,
      foot: own.foot.map(at => [at[0], at[1]] as [number, number]),
      sides: [own.sides[0]!, own.sides[1]!],
      held: own.held ? { ...arm.heldPicture(layer), pos: own.held.pos.slice(), near: own.held.near, exact: own.held.exact, toDrawn: own.held.toDrawn && [...own.held.toDrawn] as [number, number, number, number, number, number] } : undefined,
      rest: own.rest && { corners: [...own.rest.corners], alpha: own.rest.alpha },
      ...(own.also ? { also: own.also.map(other => ({ bound: of(other.gesture).bound, weight: other.weight })) } : {}),
      ...(own.switching ? { switching: own.switching } : {}),
    },
  }
}
