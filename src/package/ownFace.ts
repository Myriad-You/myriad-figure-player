import type { Anime25DDrawClip, Anime25DDrawing } from './drawing'
import type { Anime25DPlaybackLayer } from './types'
import { everyItem } from './manifest/lists'
import { isCoordinate, isRecord, isShare, isText, MAX_NAME, saysOnly } from './playbackValidation'

// The figure's own eyes and mouth (docs/format.md §5.15.3): the lines a closed, a smiling and a speaking face are drawn
// along, taken from drawings of this one figure, and which layers are drawn along them.

/** A line across the canvas: `y` at even steps from `x0` to `x1`. */
export interface OwnCurve {
  x0: number
  x1: number
  y: number[]
}

/** One eye, closed by carrying its own lash down to its own closed line. */
export interface OwnEye {
  lash: string[]
  white: string[]
  /** The closed eye's line at rest, when it has a drawing of its own, and smiling. Without the first the smiling one is laid along both. */
  shut?: string[]
  smile: string[]
  /** The under edge of the upper lash, open as drawn; of the closed line; of the smiling one. */
  open: OwnCurve
  shutLine: OwnCurve
  smileLine: OwnCurve
  /** The lower lid: the white's under edge. */
  lower: OwnCurve
  /** How thick the lash and the two lines are drawn. */
  lashWidth: number
  lineWidth: number
}

/** The mouth opened on one vowel, as drawn: its outline's outer edges between its corners. */
export interface OwnVowel {
  x0: number
  x1: number
  upper: number[]
  lower: number[]
  /** How far the teeth come down from the upper lip and the tongue up from the lower one, of the opening's height. */
  teeth: number
  tongue: number
}

/** A width and a height, canvas px. */
export type OwnSize = [number, number]

/** The mouth, one drawing in four flats, opened along the lines of two vowels. */
export interface OwnMouth {
  /** The closed mouth's line, its layers and where it runs. */
  closed: string[]
  rest: OwnCurve
  /** What is inside, its outline, the tongue and the upper teeth, all drawn on the `ah`. */
  fill: string
  line: string
  tongue: string
  teeth: string
  lineWidth: number
  ah: OwnVowel
  ee: OwnVowel
  /** How large the mouth speaks: each shape fully open. The drawn size is for a laugh and a start. */
  talk: { open: OwnSize, wide: OwnSize, round: OwnSize, narrow: OwnSize }
}

export interface OwnFace {
  version: 1
  eyes?: { L?: OwnEye, R?: OwnEye }
  mouth?: OwnMouth
}

const MAX_SAMPLES = 65
const MAX_LAYERS = 8
const VOWEL_SAMPLES = 3
/** A stroke thinner than this is none. */
const LEAST_WIDTH = 0.1

/** What each part of an own face may say (`saysOnly`). */
const FACE_FIELDS = new Set(['version', 'eyes', 'mouth'])
const SIDES = new Set(['L', 'R'])
const EYE_FIELDS = new Set(['lash', 'white', 'shut', 'smile', 'open', 'shutLine', 'smileLine', 'lower', 'lashWidth', 'lineWidth'])
const MOUTH_FIELDS = new Set(['closed', 'rest', 'fill', 'line', 'tongue', 'teeth', 'lineWidth', 'ah', 'ee', 'talk'])
const LINE_FIELDS = new Set(['x0', 'x1', 'y'])
const VOWEL_FIELDS = new Set(['x0', 'x1', 'upper', 'lower', 'teeth', 'tongue'])
const TALK_SHAPES = ['open', 'wide', 'round', 'narrow']
const TALK_FIELDS = new Set(TALK_SHAPES)

/** What draws a mouth speaking or shut: all of it is the own mouth's, once there is one. */
const MOUTH_FADES = new Set<unknown>(['mouthClose', 'mouthOpen', 'mouthWide', 'mouthRound', 'mouthNarrow'])

/**
 * The own face a package's drawing holds, every layer it names in the package once and every line one that can be run
 * along; the tongue and the teeth cut to the mouth's inside by `clips`; and no other drawing left of what it draws: a
 * second shut eye or open mouth would lie over its own.
 */
export function isOwnFace(value: unknown, layers: readonly Anime25DPlaybackLayer[], clips: readonly Anime25DDrawClip[] = []): value is OwnFace {
  if (!isRecord(value) || value.version !== 1 || !saysOnly(value, FACE_FIELDS)) return false
  const taken = new Set<string>()
  // (A name stands for every layer that has it.)
  const take = (name: unknown, fade: string, side?: string): boolean => {
    if (!isText(name, MAX_NAME) || taken.has(name)) return false
    const named = layers.filter(layer => layer.name === name)
    if (named.length === 0 || !named.every(layer => layer.fade === fade && (side === undefined || layer.side === side))) return false
    taken.add(name)
    return true
  }
  const alone = (others: (layer: Anime25DPlaybackLayer) => boolean) => layers.every(layer => taken.has(layer.name) || !others(layer))
  const list = (names: unknown, fade: string, side?: string) =>
    Array.isArray(names) && names.length > 0 && names.length <= MAX_LAYERS && everyItem(names, name => take(name, fade, side))
  const eye = (own: unknown, side: string) => own === undefined || (isRecord(own) && saysOnly(own, EYE_FIELDS) &&
    list(own.lash, 'eyeOpen', side) && list(own.white, 'eyeOpen', side) &&
    (own.shut === undefined || list(own.shut, 'eyeClose', side)) && list(own.smile, 'eyeClose', side) &&
    isCurve(own.open) && isCurve(own.shutLine) && isCurve(own.smileLine) && isCurve(own.lower) &&
    isWidth(own.lashWidth) && isWidth(own.lineWidth) && alone(layer => layer.fade === 'eyeClose' && layer.side !== (side === 'L' ? 'R' : 'L')))
  if (value.eyes !== undefined && !(isRecord(value.eyes) && saysOnly(value.eyes, SIDES) && eye(value.eyes.L, 'L') && eye(value.eyes.R, 'R'))) return false
  if (value.mouth === undefined) return true
  const mouth = value.mouth
  if (!isRecord(mouth) || !saysOnly(mouth, MOUTH_FIELDS)) return false
  const cut = (name: unknown) => clips.some(clip => clip.layers.includes(name as string) && clip.inside?.length === 1 && clip.inside[0] === mouth.fill)
  return list(mouth.closed, 'mouthClose') && isCurve(mouth.rest) &&
    [mouth.fill, mouth.line, mouth.tongue, mouth.teeth].every(name => take(name, 'mouthOpen')) &&
    alone(layer => MOUTH_FADES.has(layer.fade)) && cut(mouth.tongue) && cut(mouth.teeth) &&
    isWidth(mouth.lineWidth) && isVowel(mouth.ah) && isVowel(mouth.ee) && isTalk(mouth.talk)
}

function isSpan(value: Record<string, unknown>): boolean {
  return isCoordinate(value.x0) && isCoordinate(value.x1) && (value.x1 as number) - (value.x0 as number) >= 1
}

function isLine(value: unknown, least = 2): value is number[] {
  return Array.isArray(value) && value.length >= least && value.length <= MAX_SAMPLES && everyItem(value, isCoordinate)
}

function isCurve(value: unknown): value is OwnCurve {
  return isRecord(value) && saysOnly(value, LINE_FIELDS) && isSpan(value) && isLine(value.y)
}

function isVowel(value: unknown): value is OwnVowel {
  return isRecord(value) && saysOnly(value, VOWEL_FIELDS) && isSpan(value) && isLine(value.upper, VOWEL_SAMPLES) && isLine(value.lower, VOWEL_SAMPLES) &&
    value.upper.length === value.lower.length && value.upper.every((y, i) => y <= (value.lower as number[])[i]!) &&
    isShare(value.teeth) && isShare(value.tongue)
}

function isTalk(value: unknown): boolean {
  return isRecord(value) && saysOnly(value, TALK_FIELDS) && TALK_SHAPES.every((shape) => {
    const size = value[shape]
    return Array.isArray(size) && size.length === 2 && everyItem(size, side => isWidth(side) && side >= 1)
  })
}

function isWidth(value: unknown): value is number {
  return typeof value === 'number' && value >= LEAST_WIDTH && value <= 8192
}

/** Cells an own layer's mesh has at least: its lines bend between its cells' corners. */
export type OwnCells = readonly [cols: number, rows: number]
const EYE_LINE_CELLS: OwnCells = [32, 8]
const EYE_CELLS: OwnCells = [32, 12]
/** The inside and the outline, whose rows go with the lips; the tongue and the teeth bend across alone. */
const MOUTH_CELLS: OwnCells = [32, 12]
const FLAT_CELLS: OwnCells = [32, 6]
const CLOSED_MOUTH_CELLS: OwnCells = [24, 4]

/** The cells each layer the own face draws has at least, by name. */
export function ownFaceCells(drawing: Readonly<Anime25DDrawing> | undefined): ReadonlyMap<string, OwnCells> {
  const cells = new Map<string, OwnCells>()
  const face = drawing?.ownFace
  for (const eye of [face?.eyes?.L, face?.eyes?.R]) {
    if (!eye) continue
    for (const name of [...eye.lash, ...eye.white]) cells.set(name, EYE_CELLS)
    for (const name of [...eye.shut ?? [], ...eye.smile]) cells.set(name, EYE_LINE_CELLS)
  }
  if (face?.mouth) {
    const { closed, fill, line, tongue, teeth } = face.mouth
    for (const name of [fill, line]) cells.set(name, MOUTH_CELLS)
    for (const name of [tongue, teeth]) cells.set(name, FLAT_CELLS)
    for (const name of closed) cells.set(name, CLOSED_MOUTH_CELLS)
  }
  return cells
}
