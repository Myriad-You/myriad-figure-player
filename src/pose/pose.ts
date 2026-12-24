import type { Anime25DArmSide } from '../arms/armVariantPresenter'
import type { Anime25DContinuousMouthShape } from '../face/continuousMouth'
import type { Anime25DSpinnerFrame } from '../face/spinnerSticker'
import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DRenderFrame } from '../render/renderer'
import { HIDDEN_OPACITY } from '../face/mouthRuntime'
import { FigureError } from '../package/errors'

// One drawn frame of the figure as plain data: everything its drawing reads that changes from frame to frame, taken
// after the figure has moved and before it is drawn. Drawn again (Anime25DStage.renderPose), by this player or
// another of the same package, at any size, it is the same picture to the pixel.

/** How one layer is drawn. */
export interface Anime25DLayerPose {
  transform: Float32Array
  opacity: number
  multiply: Float32Array | null
  behindFace: number
  /** Its vertices as they lie on the GPU; null for a layer whose vertices never move, or lie as they rest. */
  vertices: Float32Array | null
}

/** One modelled arm as drawn, in the picture of one gesture. */
export interface Anime25DDrawnArmPose {
  gesture: string
  /** How far round the elbow's rings turned the frame before. */
  twist: number | null
  /** The sleeve as worn this frame. */
  cuff: number
  radius: number[]
  /** How far that sleeve's forearm stands off its bone (`Anime25DArmModel.foreShift`); absent where it lies on it. */
  foreShift?: number[]
  restEnd: number
  ink: number | null
  joints: { s: number[]; e: number[]; w: number[]; hand: number[][] }
  presence: number
  handRest: number
  hanging: number
  restNear: number
  unlined: number
  foot: number[][]
  sides: number[]
  held: { pos: Float32Array; near: number; exact: number; toDrawn: number[] | null } | null
  rest: { corners: number[]; alpha: number } | null
  also: { gesture: string; weight: number }[] | null
  /** How far it still has to go from one gesture to the next, or on from an aim let go, 1 to 0. Absent in a pose written before it was kept: there. */
  switching?: number
}

/** A cloth of an arm as drawn: its nodes, and which of its triangles lie under the forearm and over it. */
export interface Anime25DClothPose {
  nodes: Float32Array
  under: Uint16Array
  front: Uint16Array
}

/** One side's modelled arm: where it is, what it fades from, its cloths (null for one that is its layer's picture). */
export interface Anime25DArmPose {
  side: Anime25DArmSide
  now: Anime25DDrawnArmPose | null
  leaving: Anime25DDrawnArmPose | null
  cloths: (Anime25DClothPose | null)[]
}

export interface Anime25DPose {
  /** POSE_VERSION; poseFromJSON reads earlier versions into it. */
  version: typeof POSE_VERSION
  /** The package it was taken of: it is drawn on no other. */
  figure: string
  time: number
  /** What the figure was asked to be, as every driver stood: the pose's meaning, not read to draw it. */
  driver: Anime25DDriver
  frame: Anime25DRenderFrame
  /** The layers' places in drawing order, before what `switched` moves. */
  order: Uint16Array
  /** How far each of the package's switches has moved its layers, 0 … 1 (docs/format.md §5.15.1). Absent without any, and then none is moved. */
  switched?: number[]
  layers: Anime25DLayerPose[]
  collar: Float32Array | null
  mouth: Anime25DContinuousMouthShape | null
  /** How far her brows show through her front hair. Absent in a pose written before it was kept: as the figure's own then do. */
  browOverHair?: number
  sticker: Anime25DSpinnerFrame | null
  arms: Anime25DArmPose[]
}

/** The version of a pose and of its JSON (docs/format.md); version 1 is read too. */
export const POSE_VERSION = 2

/** The key a pose's JSON of version 1 keeps each of these driver fields under; every other field is kept under its own name. */
export const DRIVER_V1_KEYS = {
  headYaw: 'angleX',
  headPitch: 'angleY',
  headRoll: 'angleZ',
  lidL: 'eyeOpenL',
  lidR: 'eyeOpenR',
  gazeX: 'eyeX',
  gazeY: 'eyeY',
  jaw: 'mouthOpen',
  lipCurve: 'mouthForm',
  browLift: 'brow',
  browTiltL: 'browAngL',
  browTiltR: 'browAngR',
  browTilt: 'browAngSym',
  bodyLean: 'body',
  torsoFollow: 'bodyYaw',
  rearHairSway: 'physAmp',
  torsoBreath: 'idle',
  physics: 'phys',
  idleSway: 'rand',
  autoBlink: 'blink',
  followPointer: 'mouse',
  talking: 'talk',
} as const satisfies Partial<Record<keyof Anime25DDriver, string>>

const DRIVER_FIELDS_BY_V1_KEY: Readonly<Record<string, string>> = Object.fromEntries(
  Object.entries(DRIVER_V1_KEYS).map(([field, key]) => [key, field]),
)

/**
 * A driver as poses of version 1 wrote it before `hairWind` and `breathing` were switches of their own: its `idle`
 * (read as `torsoBreath`) switched the hair's wind as well, and the stage always breathed.
 */
function completeDriver(driver: Record<string, unknown>): Record<string, unknown> {
  if (!Object.hasOwn(driver, 'hairWind') && typeof driver.torsoBreath === 'boolean') driver.hairWind = driver.torsoBreath
  if (!Object.hasOwn(driver, 'breathing')) driver.breathing = true
  return driver
}

/** The driver with its keys renamed, in the order it has them. */
function renameKeys(driver: object, names: Readonly<Record<string, string>>): Record<string, unknown> {
  return Object.fromEntries(Object.entries(driver).map(([key, value]) => [Object.hasOwn(names, key) ? names[key]! : key, value]))
}

/** The pose as JSON of POSE_VERSION: exact to the bit, its vertices as base64, its driver under the driver's own names. */
export function poseToJSON(pose: Readonly<Anime25DPose>): string {
  return JSON.stringify({ ...pose, version: POSE_VERSION }, (_key, value: unknown) => {
    if (value instanceof Float32Array) return { f32: toBase64(value) }
    if (value instanceof Uint16Array) return { u16: toBase64(value) }
    // (What JSON has no word for.)
    if (typeof value === 'number' && (!Number.isFinite(value) || Object.is(value, -0))) return { number: Object.is(value, -0) ? '-0' : String(value) }
    return value
  })
}

/**
 * What poseToJSON wrote, of this version or version 1, back as a pose of POSE_VERSION. Throws on what it never writes
 * (no JSON, no base64), and a FigureError (`anime25dPoseVersion`) on a version it does not read; whether it is of
 * this figure, renderPose says.
 */
export function poseFromJSON(text: string): Anime25DPose {
  const pose = JSON.parse(text, (_key, value: unknown) => {
    if (typeof value !== 'object' || value === null || Array.isArray(value)) return value
    const keys = Object.keys(value)
    if (keys.length !== 1) return value
    const coded = (value as Record<string, unknown>)[keys[0]!]
    if (typeof coded !== 'string') return value
    if (keys[0] === 'f32') return new Float32Array(fromBase64(coded))
    if (keys[0] === 'u16') return new Uint16Array(fromBase64(coded))
    if (keys[0] === 'number') return Number(coded)
    return value
  }) as Anime25DPose | null
  const version: unknown = pose?.version
  if (version === 1) {
    const driver: unknown = pose!.driver
    if (typeof driver === 'object' && driver !== null) pose!.driver = completeDriver(renameKeys(driver, DRIVER_FIELDS_BY_V1_KEY)) as unknown as Anime25DDriver
    pose!.version = POSE_VERSION
  }
  else if (version !== POSE_VERSION) {
    throw new FigureError('anime25dPoseVersion', { version: String(version), read: `1, ${POSE_VERSION}` })
  }
  return pose as Anime25DPose
}

/**
 * Between two poses of one package, `share` of the way from `a` to `b`: for frames between two neighbouring ones
 * (slow motion, another frame rate). What cannot be between (the order, whether an arm is there, a layer hidden in one
 * of them) is the nearer one's; so are two poses of different packages. It may hold parts of either.
 */
export function blendPoses(a: Anime25DPose, b: Anime25DPose, share: number): Anime25DPose {
  if (share <= 0 || a.figure !== b.figure) return share < 0.5 || share <= 0 ? a : b
  if (share >= 1) return b
  return blend(a, b, share) as Anime25DPose
}

const hidden = (opacity: unknown) => (opacity as number) < HIDDEN_OPACITY

function blend(a: unknown, b: unknown, share: number): unknown {
  const nearer = share < 0.5 ? a : b
  if (a === b) return a
  if (typeof a === 'number' && typeof b === 'number') return Number.isFinite(a) && Number.isFinite(b) ? a + (b - a) * share : nearer
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) return nearer
  if (a instanceof Float32Array && b instanceof Float32Array) {
    if (a.length !== b.length) return nearer
    return a.map((value, i) => Number.isFinite(value) && Number.isFinite(b[i]!) ? value + (b[i]! - value) * share : (nearer as Float32Array)[i]!)
  }
  if (ArrayBuffer.isView(a) || ArrayBuffer.isView(b)) return nearer
  if (Array.isArray(a) || Array.isArray(b)) {
    return Array.isArray(a) && Array.isArray(b) && a.length === b.length ? a.map((value, i) => blend(value, b[i], share)) : nearer
  }
  const from = a as Record<string, unknown>
  const to = b as Record<string, unknown>
  // A hidden layer is wherever it was when last seen.
  if ('opacity' in from && 'vertices' in from && hidden(from.opacity) !== hidden(to.opacity)) return nearer
  // An arm on its way between two gestures is in one picture or the other.
  if ('gesture' in from && from.gesture !== to.gesture) return nearer
  return Object.fromEntries(Object.keys(nearer as object).map(key =>
    [key, key in from && key in to ? blend(from[key], to[key], share) : (nearer as Record<string, unknown>)[key]]))
}

function toBase64(values: Float32Array | Uint16Array): string {
  const bytes = new Uint8Array(values.buffer, values.byteOffset, values.byteLength)
  let text = ''
  for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000))
  return btoa(text)
}

function fromBase64(text: string): ArrayBuffer {
  return Uint8Array.from(atob(text), char => char.charCodeAt(0)).buffer
}
