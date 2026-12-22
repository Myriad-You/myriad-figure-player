import type { Anime25DDriver } from '../motion/driver'
import type { OwnMouth, OwnSize, OwnVowel } from '../package/ownFace'
import type { Anime25DPlaybackAnchors } from '../package/types'
import type { MouthBox, MouthMorphState } from './mouthRuntime'
import type { Line } from './ownCurve'
import { clamp, CURVE_STEPS, lineAt, lineOf, mix, newLine, slopeAt, smoothstep, strokeScale } from './ownCurve'

// A mouth opened as a drawn one is: one drawing (the figure's own "ah": the inside, the tongue, the upper teeth, the
// outline), its lips run along lines between the closed mouth's own line and the lines of her "ah" and her "ee". Every
// shape is those lines at some size, so nothing is ever changed for another drawing while she speaks.

export type OwnMouthPart = 'closed' | 'fill' | 'line' | 'tongue' | 'teeth'
type Shape = 'open' | 'wide' | 'round' | 'narrow' | 'maniac' | 'cry'

/** What each shape is: how much of the "ee" there is in it, how far it is rounded to an oval, and how its corners hang (of its height). */
const SHAPES: Readonly<Record<Shape, { ee: number, oval: number, hang: number }>> = {
  open: { ee: 0, oval: 0, hang: 0 },
  wide: { ee: 1, oval: 0, hang: 0 },
  round: { ee: 0, oval: 0.8, hang: 0 },
  narrow: { ee: 0.7, oval: 0.35, hang: 0 },
  maniac: { ee: 0.45, oval: 0, hang: -0.1 },
  cry: { ee: 0.35, oval: 0.1, hang: 0.42 },
}
const SHAPE_NAMES = Object.keys(SHAPES) as Shape[]
/** The two the package gives no size for, of the wide mouth's width and the open one's height. */
const MANIAC_SIZE = [1.25, 1.8] as const
const CRY_SIZE = [0.95, 1.05] as const
/** A round mouth at its largest, of the "ah" as drawn. */
const ROUND_OF_DRAWN = [0.62, 0.95] as const
/** The corners reach their width by this much of the opening; the lips go on parting. */
const CORNERS_BY = 1 / 1.6
/** The closed line goes and the open mouth comes, over these openings. */
const CLOSED_BY = 0.35
const OPEN_FROM = 0.02
const SWAP = 0.16
/** How much of their depth the teeth and the tongue have with the lips just parted. */
const TEETH_PARTED = 0.15
const TONGUE_PARTED = 0
/** The outline is laid out to this many of its widths from the edge, and what is inside stretched between. */
const RIM = 1.3

export interface OwnMouthBinding {
  rest: Line
  /** The drawing's lips: its "ah" as drawn. */
  upper: Line
  lower: Line
  vowels: readonly [Vowel, Vowel]
  lineWidth: number
  talk: OwnMouth['talk']
  /** How large a maniac's mouth is without a drawing of its own. */
  maniacSize: OwnSize
  /** The drawing's own teeth and tongue, px at its middle. */
  teeth: number
  tongue: number
  now: OwnMouthNow
}

interface Vowel { upper: Line, lower: Line, width: number, height: number, centre: number, teeth: number, tongue: number }

/** The mouth this frame. */
export interface OwnMouthNow {
  /** 0 shut … 1 the shape fully open. */
  open: number
  upper: Line
  lower: Line
  teeth: number
  tongue: number
  closedShown: number
  openShown: number
  lipCurve: number
  scale: number
  dropY: number
  turn: number
  sob: number
  jawDrop: number
}

export function bindOwnMouth(own: Readonly<OwnMouth>): OwnMouthBinding {
  const vowels = [vowelOf(own.ah), vowelOf(own.ee)] as const
  return {
    rest: lineOf(own.rest),
    upper: vowels[0].upper,
    lower: vowels[0].lower,
    vowels,
    lineWidth: own.lineWidth,
    talk: own.talk,
    maniacSize: maniacSize(own.talk, vowels),
    teeth: Math.max(1, vowels[0].teeth * vowels[0].height),
    tongue: Math.max(1, vowels[0].tongue * vowels[0].height),
    now: { open: 0, upper: newLine(), lower: newLine(), teeth: 0, tongue: 0, closedShown: 1, openShown: 0, lipCurve: 0, scale: 1, dropY: 0, turn: 0, sob: 0, jawDrop: 0 },
  }
}

function vowelOf(own: Readonly<OwnVowel>): Vowel {
  const upper = lineOf({ x0: own.x0, x1: own.x1, y: own.upper })
  const lower = lineOf({ x0: own.x0, x1: own.x1, y: own.lower })
  let height = 1
  for (let i = 0; i <= CURVE_STEPS; i++) height = Math.max(height, lower.y[i]! - upper.y[i]!)
  return { upper, lower, width: own.x1 - own.x0, height, centre: (own.x0 + own.x1) / 2, teeth: own.teeth, tongue: own.tongue }
}

/**
 * How far past speaking size the mouth opens, 0 … 1: only wide open in a laugh (her eyes smile) or a start (they are
 * wide). However loud she speaks with a still face, it keeps the size a speaking mouth has.
 */
export function ownMouthFull(driver: Readonly<Pick<Anime25DDriver, 'jaw' | 'eyeSmile' | 'eyeWide'>>): number {
  return smoothstep((driver.jaw - 0.6) / 0.35) * Math.max(smoothstep((driver.eyeSmile - 0.55) / 0.35), smoothstep((driver.eyeWide - 0.2) / 0.25))
}

function maniacSize(talk: OwnMouth['talk'], [ah, ee]: readonly [Vowel, Vowel]): OwnSize {
  return [Math.min(talk.wide[0] * MANIAC_SIZE[0], Math.max(ah.width, ee.width) * 1.1), Math.min(talk.open[1] * MANIAC_SIZE[1], ah.height)]
}

export interface OwnMouthInput {
  driver: Readonly<Anime25DDriver>
  morph: Readonly<MouthMorphState>
  /** How far a maniac's and a crying face have taken the mouth. */
  maniac: number
  cry: number
  jawDrop: number
  time: number
  anchors: Pick<Anime25DPlaybackAnchors, 'mouth' | 'faceScale'>
}

/** Takes the driver's mouth for this frame. */
export function poseOwnMouth(own: OwnMouthBinding, input: Readonly<OwnMouthInput>): void {
  const { now, rest, talk } = own
  const { driver, morph } = input
  const maniac = clamp(input.maniac, 0, 1)
  const cry = clamp(input.cry, 0, 1) * (1 - maniac)
  // (What a maniac's and a crying mouth leave: the shapes are places, and have to come to one whole.)
  const speaking = 1 - maniac - cry
  const full = ownMouthFull(driver)
  // (morph.openMix already takes a maniac's in.)
  const open = Math.max(morph.openMix * (1 - cry), maniac, cry * 0.9)
  weights.wide = morph.wide * speaking
  weights.round = morph.round * speaking
  weights.narrow = morph.narrow * speaking
  weights.open = Math.max(0, 1 - morph.wide - morph.round - morph.narrow) * speaking
  weights.maniac = maniac
  weights.cry = cry
  const [ah, ee] = own.vowels
  sizeOf(sizes.open, talk.open, ah.width, ah.height, full)
  sizeOf(sizes.wide, talk.wide, ee.width, ee.height, full)
  sizeOf(sizes.round, talk.round, ah.width * ROUND_OF_DRAWN[0], ah.height * ROUND_OF_DRAWN[1], full)
  sizeOf(sizes.narrow, talk.narrow, 0, 0, 0)
  sizes.maniac[0] = own.maniacSize[0]
  sizes.maniac[1] = own.maniacSize[1]
  sizes.cry[0] = talk.wide[0] * CRY_SIZE[0]
  sizes.cry[1] = talk.open[1] * CRY_SIZE[1]
  // The lips' lines, the shapes mixed by how much of each there is.
  let x0 = 0
  let x1 = 0
  let teeth = 0
  let tongue = 0
  const { upper, lower } = now
  upper.y.fill(0)
  lower.y.fill(0)
  const middle = rest.y[CURVE_STEPS / 2]!
  for (const name of SHAPE_NAMES) {
    const weight = weights[name]
    if (weight <= 0) continue
    const shape = SHAPES[name]
    const [width, height] = sizes[name]
    const centre = mix(ah.centre, ee.centre, shape.ee)
    x0 += weight * (centre - width / 2)
    x1 += weight * (centre + width / 2)
    teeth += weight * mix(ah.teeth, ee.teeth, shape.ee) * height
    tongue += weight * mix(ah.tongue, ee.tongue, shape.ee) * height
    const byAh = height / ah.height
    const byEe = height / ee.height
    const at = (line: 'upper' | 'lower', i: number) => middle + mix((ah[line].y[i]! - middle) * byAh, (ee[line].y[i]! - middle) * byEe, shape.ee)
    const top = at('upper', CURVE_STEPS / 2)
    const bottom = at('lower', CURVE_STEPS / 2)
    for (let i = 0; i <= CURVE_STEPS; i++) {
      const u = 2 * i / CURVE_STEPS - 1
      const oval = Math.sqrt(Math.max(0, 1 - u * u)) * (bottom - top) / 2
      const hang = shape.hang * height * (u * u - 0.35)
      upper.y[i]! += weight * (mix(at('upper', i), (top + bottom) / 2 - oval, shape.oval) + hang)
      lower.y[i]! += weight * (mix(at('lower', i), (top + bottom) / 2 + oval, shape.oval) + hang)
    }
  }
  const corners = Math.min(1, open / CORNERS_BY)
  upper.x0 = lower.x0 = mix(rest.x0, x0, corners)
  upper.x1 = lower.x1 = mix(rest.x1, x1, corners)
  for (let i = 0; i <= CURVE_STEPS; i++) {
    upper.y[i] = mix(rest.y[i]! - own.lineWidth / 2, upper.y[i]!, open)
    lower.y[i] = mix(rest.y[i]! + own.lineWidth / 2, lower.y[i]!, open)
  }
  now.open = open
  now.teeth = teeth * mix(TEETH_PARTED, 1, open)
  now.tongue = tongue * mix(TONGUE_PARTED, 1, open)
  now.closedShown = smoothstep((CLOSED_BY - open) / SWAP)
  now.openShown = smoothstep((open - OPEN_FROM) / SWAP)
  const articulation = 1 - open * (0.2 + 0.4 * full + morph.round * 0.45 + morph.narrow * 0.1)
  now.lipCurve = driver.lipCurve * (upper.x1 - upper.x0) * 0.28 * articulation * (1 - cry)
  now.scale = driver.mouthScale
  const held = Math.max(1 - open, maniac, cry)
  now.dropY = driver.mouthCY * 14 * input.anchors.faceScale * held
  now.turn = driver.mouthCAng * 0.35 * held
  now.sob = cry * Math.sin(input.time * 2.55 + 0.35) * 0.42 * input.anchors.faceScale
  now.jawDrop = input.jawDrop
}

/**
 * The boxes the speaking mouths would be drawn in: what other drawings of the mouth (a maniac's, a tongue out, a drool)
 * are placed and sized by. Its own four layers are cut at a laugh's size, and are no measure of it.
 */
export function ownMouthBoxes(own: Readonly<OwnMouthBinding>): Record<'ordinary' | 'wide' | 'round' | 'narrow' | 'maniac', MouthBox> {
  const [ah, ee] = own.vowels
  const { talk } = own
  const middle = own.rest.y[CURVE_STEPS / 2]!
  const box = (vowel: Vowel, [w, h]: Readonly<OwnSize>): MouthBox =>
    ({ x: vowel.centre - w / 2, y: middle + (vowel.upper.y[CURVE_STEPS / 2]! - middle) * h / vowel.height, w, h })
  return {
    ordinary: box(ah, talk.open),
    wide: box(ee, talk.wide),
    round: box(ah, talk.round),
    narrow: box(ee, talk.narrow),
    maniac: box(ee, own.maniacSize),
  }
}

/** Takes `share` of the way from what `morph` holds of the mouth's place and size to the lips as they are: a laugh is past any speaking mouth. */
export function readOwnMouth({ now }: Readonly<OwnMouthBinding>, morph: MouthMorphState, share: number): void {
  if (share <= 0) return
  const { upper, lower } = now
  let top = Infinity
  let bottom = -Infinity
  for (let i = 0; i <= CURVE_STEPS; i++) {
    top = Math.min(top, upper.y[i]!)
    bottom = Math.max(bottom, lower.y[i]!)
  }
  const height = Math.max(1, bottom - top)
  morph.centerX = mix(morph.centerX, (upper.x0 + upper.x1) / 2, share)
  morph.width = mix(morph.width, Math.max(1, upper.x1 - upper.x0), share)
  morph.centerY = mix(morph.centerY, (top + bottom) / 2, share)
  morph.height = mix(morph.height, height, share)
  morph.openCenterY = mix(morph.openCenterY, (top + bottom) / 2, share)
  morph.openHeight = mix(morph.openHeight, height, share)
}

/** Moves a point of one of the mouth's layers, at rest at `point`, to where the mouth has it this frame. */
export function deformOwnMouthPoint(own: Readonly<OwnMouthBinding>, part: OwnMouthPart, point: { x: number, y: number }, mouth: Readonly<{ cx: number, cy: number }>): void {
  const { now } = own
  const { upper, lower } = now
  const width = upper.x1 - upper.x0
  let t: number
  let x: number
  let y: number
  if (part === 'closed') {
    const { rest } = own
    const span = rest.x1 - rest.x0
    t = (point.x - rest.x0) / span
    x = upper.x0 + width * t
    y = (lineAt(upper.y, t) + lineAt(lower.y, t)) / 2 + point.y - lineAt(rest.y, t)
  } else {
    // Across, the outline keeps its width at the corners and what is between them is stretched.
    const span = own.upper.x1 - own.upper.x0
    const rim = own.lineWidth * RIM
    const from = (point.x - own.upper.x0) / span
    x = upper.x0 + stretched(point.x - own.upper.x0, span, width, Math.min(rim, span / 4, width / 4), Math.min(rim, span / 4))
    t = (x - upper.x0) / width
    const upperRest = lineAt(own.upper.y, from)
    const lowerRest = lineAt(own.lower.y, from)
    const upperY = lineAt(upper.y, t)
    const lowerY = lineAt(lower.y, t)
    if (part === 'teeth') { y = upperY + (point.y - upperRest) * now.teeth / own.teeth
}
    else if (part === 'tongue') { y = lowerY + (point.y - lowerRest) * (now.tongue / own.tongue)
}
    else {
      const height = Math.max(0.01, lowerY - upperY)
      const drawn = Math.max(0.01, lowerRest - upperRest)
      y = upperY + stretched(point.y - upperRest, drawn, height,
        Math.min(rim, drawn / 2, height / 2) * strokeScale(slopeAt(own.upper.y, span, from), slopeAt(upper.y, width, t)), Math.min(rim, drawn / 2))
    }
  }
  const u = 2 * t - 1
  y -= now.lipCurve * (mix(Math.min(1, Math.abs(u)) ** 1.5, Math.min(1, u * u), now.open) - 0.4)
  if (now.sob !== 0) y += now.sob * (0.45 + 0.55 * (1 - Math.min(1, Math.abs(u))))
  if (now.jawDrop !== 0) {
    const across = clamp(t, 0, 1)
    const top = lineAt(upper.y, across)
    const down = clamp((y - top) / Math.max(1, lineAt(lower.y, across) - top), 0, 1)
    y += now.jawDrop * (0.08 + 0.72 * (part === 'closed' ? 0.5 : smoothstep((down - 0.18) / 0.82)))
  }
  if (now.scale !== 1 || now.turn !== 0 || now.dropY !== 0) {
    const dx = (x - mouth.cx) * now.scale
    const dy = (y - mouth.cy) * now.scale
    const cosine = Math.cos(now.turn)
    const sine = Math.sin(now.turn)
    x = mouth.cx + dx * cosine - dy * sine
    y = mouth.cy + dx * sine + dy * cosine + now.dropY
  }
  point.x = x
  point.y = y
}

/**
 * A place `at` along a length `from` laid on a length `to`: within `edge` of either end it is laid out over `kept`,
 * and between them evenly. Past the ends it goes on unstretched.
 */
function stretched(at: number, from: number, to: number, kept: number, edge: number): number {
  if (at <= 0) return at
  if (at >= from) return to + at - from
  if (at < edge) return at * kept / edge
  if (at > from - edge) return to - (from - at) * kept / edge
  return kept + (at - edge) * (to - 2 * kept) / Math.max(0.01, from - 2 * edge)
}

function sizeOf(out: [number, number], talk: readonly [number, number], width: number, height: number, full: number): void {
  out[0] = mix(talk[0], Math.max(talk[0], width), full)
  out[1] = mix(talk[1], Math.max(talk[1], height), full)
}

const weights: Record<Shape, number> = { open: 0, wide: 0, round: 0, narrow: 0, maniac: 0, cry: 0 }
const sizes: Record<Shape, [number, number]> = { open: [0, 0], wide: [0, 0], round: [0, 0], narrow: [0, 0], maniac: [0, 0], cry: [0, 0] }
