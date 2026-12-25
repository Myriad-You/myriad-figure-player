import type { Anime25DDriver } from '../motion/driver'
import type { OwnCurve, OwnMouth, OwnSize, OwnVowel } from '../package/ownFace'
import type { Anime25DPlaybackAnchors } from '../package/types'
import type { MouthBox, MouthMorphState } from './mouthRuntime'
import type { Line } from './ownCurve'
import { mouthOpenMix } from './mouthRuntime'
import { clamp, CURVE_STEPS, lineAt, lineOf, mix, newLine, slopeAt, smoothstep } from './ownCurve'

// A mouth opened as a drawn one is: one drawing (the figure's own "ah": the inside, the tongue, the upper teeth, the
// outline), its lips run along lines between the closed mouth's own line and the lines of her "ah" and her "ee". Every
// shape is those lines at some size, so nothing is ever changed for another drawing while she speaks.
//
// All of it is worked out upright, along the drawn face's own axes (the eye line, as every other mouth's: faceFrame.ts),
// and tilted with the face at the end. The two vowels come from drawings that hold the mouth at some other tilt, mostly
// nearer level than the face; that is taken off them first.

export type OwnMouthPart = 'closed' | 'fill' | 'line' | 'tongue' | 'teeth'
type Shape = 'open' | 'wide' | 'round' | 'narrow' | 'maniac' | 'cry'

/**
 * What each shape is: how much of the "ee" there is in it, how far it is rounded to an oval, and whether its teeth
 * show. The drawn vowels smile, their corners up at the upper lip. With a still face the corners lie `corner` of the
 * height down from the top of the upper lip instead, and the lower lip is lifted by `lift` of it at its middle.
 */
const SHAPES: Readonly<Record<Shape, { ee: number, oval: number, teeth: number, corner: number, lift: number }>> = {
  open: { ee: 0, oval: 0, teeth: 1, corner: 0.33, lift: 0 },
  wide: { ee: 1, oval: 0, teeth: 1, corner: 0.42, lift: 0 },
  round: { ee: 0, oval: 0.85, teeth: 0, corner: 0.5, lift: 0 },
  narrow: { ee: 0.7, oval: 0.2, teeth: 0, corner: 0.45, lift: 0 },
  maniac: { ee: 0.45, oval: 0, teeth: 1, corner: 0, lift: 0 },
  cry: { ee: 0.35, oval: 0, teeth: 0, corner: 0.92, lift: 0.2 },
}
/** How square a still mouth is: its lips fall to the corners by this power of the way out from the middle. */
const STILL_SQUARE = 2.5
/** The corners are up as drawn from this much of a smile. */
const SMILE_BY = 0.5
/** The teeth come in while the opening grows between these many widths of the outline: in less room they are a smear. */
const TEETH_FROM = 7
const TEETH_BY = 14
/** A still mouth's teeth: this share of a smile's, and at the corners this much less again, their under edge flatter than the lip. */
const STILL_TEETH = 0.55
const STILL_TEETH_CORNER = 0.6
/** Open enough to show any, they show no less than this many widths of the outline: less is a second line under the lip. */
const TEETH_LEAST = 2.6
/** Parted this far, the lips have left the closed line's own wobbles for its plain curve. */
const PLAIN_BY = 0.12
/** The shapes in the order they are summed in. */
const SHAPE_NAMES = ['open', 'wide', 'round', 'narrow', 'maniac', 'cry'] as const satisfies readonly Shape[]
/** The two the package gives no size for, of the wide mouth's width and the open one's height. */
const MANIAC_SIZE = [1.25, 1.8] as const
const CRY_SIZE = [0.95, 1.05] as const
/** A round mouth at its largest, of the "ah" as drawn. */
const ROUND_OF_DRAWN = [0.62, 0.95] as const
/** A plain open mouth's corners reach their width by this much of the opening, a shape's by `PLAIN_BY`; the lips go on parting. */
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

/** The drawn face's axes, and the point they are turned about. */
interface Tilt { cos: number, sin: number, x: number, y: number }

/** Where the drawing of the four flats lies: a point of it on the canvas, the same one upright, and its own slope. */
interface Drawn { x: number, y: number, uprightX: number, uprightY: number, slope: number }

/** The lines are upright; `tilt` and `drawn` lead from the canvas and back. */
export interface OwnMouthBinding {
  tilt: Tilt
  drawn: Drawn
  rest: Line
  /** The same line without its wobbles: what the parted lips leave from. */
  plain: Line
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
  /** How far the lips have left the closed line's own wobbles for its plain curve. */
  parted: number
  upper: Line
  lower: Line
  teeth: number
  /** How much less of the teeth there is at the corners. */
  teethTaper: number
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

/** `axes`: the drawn face's, `roll` 0 without. */
export function bindOwnMouth(own: Readonly<OwnMouth>, axes: Readonly<{ cos: number, sin: number }> = { cos: 1, sin: 0 }): OwnMouthBinding {
  const tilt = { cos: axes.cos, sin: axes.sin, x: (own.rest.x0 + own.rest.x1) / 2, y: lineAt(own.rest.y, 0.5) }
  const drawn = drawnAt(own.ah, tilt)
  const vowels = [vowelOf(own.ah, drawn), vowelOf(own.ee, drawnAt(own.ee, tilt))] as const
  const rest = uprightLine(own.rest, tilt)
  return {
    tilt,
    drawn,
    rest,
    plain: plainOf(rest),
    upper: vowels[0].upper,
    lower: vowels[0].lower,
    vowels,
    lineWidth: own.lineWidth,
    talk: own.talk,
    maniacSize: maniacSize(own.talk, vowels),
    teeth: Math.max(1, vowels[0].teeth * vowels[0].height),
    tongue: Math.max(1, vowels[0].tongue * vowels[0].height),
    now: { open: 0, parted: 0, upper: newLine(), lower: newLine(), teeth: 0, teethTaper: 0, tongue: 0, closedShown: 1, openShown: 0, lipCurve: 0, scale: 1, dropY: 0, turn: 0, sob: 0, jawDrop: 0 },
  }
}

/** The parabola nearest a line. */
function plainOf(line: Readonly<Line>): Line {
  const plain = newLine()
  plain.x0 = line.x0
  plain.x1 = line.x1
  let [n, uu, uuuu, y, uy, uuy] = [0, 0, 0, 0, 0, 0]
  for (let i = 0; i <= CURVE_STEPS; i++) {
    const u = 2 * i / CURVE_STEPS - 1
    const at = line.y[i]!
    n++
    uu += u * u
    uuuu += u ** 4
    y += at
    uy += u * at
    uuy += u * u * at
  }
  const bend = (n * uuy - uu * y) / (n * uuuu - uu * uu)
  for (let i = 0; i <= CURVE_STEPS; i++) {
    const u = 2 * i / CURVE_STEPS - 1
    plain.y[i] = (y - bend * uu) / n + uy / uu * u + bend * u * u
  }
  return plain
}

/** Turns a point about the tilt's own: back to upright, or down with the face. */
function turned(point: { x: number, y: number }, tilt: Readonly<Tilt>, way: 1 | -1): void {
  if (tilt.sin === 0) return
  const dx = point.x - tilt.x
  const dy = point.y - tilt.y
  const sin = tilt.sin * way
  point.x = tilt.x + dx * tilt.cos - dy * sin
  point.y = tilt.y + dx * sin + dy * tilt.cos
}

/** A line stood upright, read again at even steps. */
function uprightLine(own: Readonly<OwnCurve>, tilt: Readonly<Tilt>): Line {
  const line = lineOf(own)
  if (tilt.sin === 0) return line
  const at = Array.from(line.y, (y, i) => {
    const point = { x: line.x0 + (line.x1 - line.x0) * i / CURVE_STEPS, y }
    turned(point, tilt, -1)
    return point
  })
  line.x0 = at[0]!.x
  line.x1 = Math.max(line.x0 + 1, at[CURVE_STEPS]!.x)
  let from = 0
  for (let i = 0; i <= CURVE_STEPS; i++) {
    const x = line.x0 + (line.x1 - line.x0) * i / CURVE_STEPS
    while (from < CURVE_STEPS - 1 && at[from + 1]!.x < x) from++
    const [a, b] = [at[from]!, at[from + 1]!]
    line.y[i] = a.y + (b.y - a.y) * clamp((x - a.x) / Math.max(1e-6, b.x - a.x), 0, 1)
  }
  return line
}

/** Where a vowel's drawing stands upright, and how it slopes: the line nearest the middle between its lips. */
function drawnAt({ x0, x1, upper, lower }: Readonly<OwnVowel>, tilt: Readonly<Tilt>): Drawn {
  const last = upper.length - 1
  let along = 0
  let spread = 0
  for (let i = 0; i <= last; i++) {
    const u = i / last - 0.5
    along += u * (upper[i]! + lower[i]!) / 2
    spread += u * u
  }
  const at = { x: (x0 + x1) / 2, y: lineAt(upper, 0.5) }
  const { x, y } = at
  turned(at, tilt, -1)
  return { x, y, uprightX: at.x, uprightY: at.y, slope: along / spread / (x1 - x0) }
}

/** (Its slope is taken off as a slant: its own strokes stay as they are, and its columns columns.) */
function vowelOf(own: Readonly<OwnVowel>, drawn: Readonly<Drawn>): Vowel {
  const x0 = drawn.uprightX + own.x0 - drawn.x
  const x1 = drawn.uprightX + own.x1 - drawn.x
  const lip = (y: number[]) => {
    const line = lineOf({ x0, x1, y })
    for (let i = 0; i <= CURVE_STEPS; i++) line.y[i]! += drawn.uprightY - drawn.y - drawn.slope * (own.x1 - own.x0) * (i / CURVE_STEPS - 0.5)
    return line
  }
  const upper = lip(own.upper)
  const lower = lip(own.lower)
  let height = 1
  for (let i = 0; i <= CURVE_STEPS; i++) height = Math.max(height, lower.y[i]! - upper.y[i]!)
  return { upper, lower, width: x1 - x0, height, centre: (x0 + x1) / 2, teeth: own.teeth, tongue: own.tongue }
}

/**
 * How far past speaking size the mouth opens, 0 … 1: only wide open in a laugh (her eyes smile) or a start (they are
 * wide). However loud she speaks with a still face, it keeps the size a speaking mouth has.
 */
export function ownMouthFull(driver: Readonly<Pick<Anime25DDriver, 'jaw' | 'eyeSmile' | 'eyeWide'>>): number {
  return smoothstep((driver.jaw - 0.6) / 0.35) * Math.max(smoothstep((driver.eyeSmile - 0.55) / 0.35), smoothstep((driver.eyeWide - 0.2) / 0.25))
}

/** How far her face smiles: how far her speaking mouth's corners are up. */
function smiling(driver: Readonly<Pick<Anime25DDriver, 'lipCurve' | 'eyeSmile'>>): number {
  return smoothstep(Math.max(driver.lipCurve, driver.eyeSmile) / SMILE_BY)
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
  const { now, rest, plain, talk } = own
  const { driver, morph } = input
  const maniac = clamp(input.maniac, 0, 1)
  const cry = clamp(input.cry, 0, 1) * (1 - maniac)
  // (What a maniac's and a crying mouth leave: the shapes are places, and have to come to one whole.)
  const speaking = 1 - maniac - cry
  const full = ownMouthFull(driver)
  const smile = Math.max(full, smiling(driver))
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
  let toothed = 0
  let tongue = 0
  const { upper, lower } = now
  upper.y.fill(0)
  lower.y.fill(0)
  const middle = rest.y[CURVE_STEPS / 2]!
  const corners = Math.min(1, open / CORNERS_BY)
  const parted = smoothstep(open / PLAIN_BY)
  // (By her speech's own parting: a face coming over shut lips does not purse them.)
  const shaped = Math.max(corners, smoothstep(mouthOpenMix(driver) / PLAIN_BY))
  for (const name of SHAPE_NAMES) {
    const weight = weights[name]
    if (weight <= 0) continue
    const shape = SHAPES[name]
    const [width, height] = sizes[name]
    const centre = mix(ah.centre, ee.centre, shape.ee)
    const reach = name === 'wide' || name === 'round' || name === 'narrow' ? shaped : corners
    x0 += weight * mix(rest.x0, centre - width / 2, reach)
    x1 += weight * mix(rest.x1, centre + width / 2, reach)
    teeth += weight * mix(ah.teeth, ee.teeth, shape.ee) * height * shape.teeth
    toothed += weight * shape.teeth
    tongue += weight * mix(ah.tongue, ee.tongue, shape.ee) * height
    const byAh = height / ah.height
    const byEe = height / ee.height
    const at = (line: 'upper' | 'lower', i: number) => middle + mix((ah[line].y[i]! - middle) * byAh, (ee[line].y[i]! - middle) * byEe, shape.ee)
    const top = at('upper', CURVE_STEPS / 2)
    const bottom = at('lower', CURVE_STEPS / 2)
    for (let i = 0; i <= CURVE_STEPS; i++) {
      const u = 2 * i / CURVE_STEPS - 1
      const oval = Math.sqrt(Math.max(0, 1 - u * u)) * (bottom - top) / 2
      const out = Math.abs(u) ** STILL_SQUARE
      const stillUpper = top + (bottom - top) * shape.corner * out
      const stillLower = bottom - (bottom - top) * ((1 - shape.corner) * out + shape.lift * (1 - u * u))
      const up = name === 'maniac' ? 1 : name === 'cry' ? 0 : smile
      upper.y[i]! += weight * mix(mix(stillUpper, at('upper', i), up), (top + bottom) / 2 - oval, shape.oval)
      lower.y[i]! += weight * mix(mix(stillLower, at('lower', i), up), (top + bottom) / 2 + oval, shape.oval)
    }
  }
  upper.x0 = lower.x0 = x0
  upper.x1 = lower.x1 = x1
  let room = 0
  for (let i = 0; i <= CURVE_STEPS; i++) {
    const from = mix(rest.y[i]!, plain.y[i]!, parted)
    upper.y[i] = mix(from - own.lineWidth / 2, upper.y[i]!, open)
    lower.y[i] = mix(from + own.lineWidth / 2, lower.y[i]!, open)
    room = Math.max(room, lower.y[i]! - upper.y[i]!)
  }
  now.open = open
  now.parted = parted
  const up = Math.max(smile, maniac)
  now.teethTaper = STILL_TEETH_CORNER * (1 - up)
  now.teeth = Math.max(teeth * mix(STILL_TEETH, 1, up) * mix(TEETH_PARTED, 1, open), toothed * TEETH_LEAST * own.lineWidth) * smoothstep((room / own.lineWidth - TEETH_FROM) / (TEETH_BY - TEETH_FROM))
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
    boxOf(own.tilt, vowel.centre, middle + (vowel.upper.y[CURVE_STEPS / 2]! - middle) * h / vowel.height + h / 2, w, h)
  return {
    ordinary: box(ah, talk.open),
    wide: box(ee, talk.wide),
    round: box(ah, talk.round),
    narrow: box(ee, talk.narrow),
    maniac: box(ee, own.maniacSize),
  }
}

/** The box on the canvas of a mouth so wide and high upright, about (x, y) there: that of an oval, as a trimmed drawing of one has. */
function boxOf(tilt: Readonly<Tilt>, x: number, y: number, width: number, height: number): MouthBox {
  const at = { x, y }
  turned(at, tilt, 1)
  const w = Math.hypot(width * tilt.cos, height * tilt.sin)
  const h = Math.hypot(width * tilt.sin, height * tilt.cos)
  return { x: at.x - w / 2, y: at.y - h / 2, w, h }
}

/** Takes `share` of the way from what `morph` holds of the mouth's place and size to the lips as they are: a laugh is past any speaking mouth. */
export function readOwnMouth({ now, tilt }: Readonly<OwnMouthBinding>, morph: MouthMorphState, share: number): void {
  if (share <= 0) return
  const { upper, lower } = now
  let top = Infinity
  let bottom = -Infinity
  for (let i = 0; i <= CURVE_STEPS; i++) {
    top = Math.min(top, upper.y[i]!)
    bottom = Math.max(bottom, lower.y[i]!)
  }
  const { x, y, w, h } = boxOf(tilt, (upper.x0 + upper.x1) / 2, (top + bottom) / 2, Math.max(1, upper.x1 - upper.x0), Math.max(1, bottom - top))
  morph.centerX = mix(morph.centerX, x + w / 2, share)
  morph.width = mix(morph.width, w, share)
  morph.centerY = mix(morph.centerY, y + h / 2, share)
  morph.height = mix(morph.height, h, share)
  morph.openCenterY = mix(morph.openCenterY, y + h / 2, share)
  morph.openHeight = mix(morph.openHeight, h, share)
}

/** Moves a point of one of the mouth's layers, at rest at `point`, to where the mouth has it this frame. */
export function deformOwnMouthPoint(own: Readonly<OwnMouthBinding>, part: OwnMouthPart, point: { x: number, y: number }, mouth: Readonly<{ cx: number, cy: number }>): void {
  const { now, drawn: at } = own
  const { upper, lower } = now
  const width = upper.x1 - upper.x0
  if (part === 'closed') { turned(point, own.tilt, -1) }
  else {
    const dx = point.x - at.x
    point.x = at.uprightX + dx
    point.y += at.uprightY - at.y - at.slope * dx
  }
  let t: number
  let x: number
  let y: number
  if (part === 'closed') {
    const { rest } = own
    const span = rest.x1 - rest.x0
    t = (point.x - rest.x0) / span
    x = upper.x0 + width * t
    // Its wobbles are the drawing's: it keeps them as it goes. Laid straight along the lips, what the line under it has
    // that the ink has not (a hook at its end) would be bent into the ink the other way.
    y = (lineAt(upper.y, t) + lineAt(lower.y, t)) / 2 + point.y - mix(lineAt(rest.y, t), lineAt(own.plain.y, t), now.parted)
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
    if (part === 'teeth') { y = upperY + (point.y - upperRest) * now.teeth * (1 - now.teethTaper * Math.min(1, Math.abs(2 * t - 1)) ** STILL_SQUARE) / own.teeth
}
    else if (part === 'tongue') { y = lowerY + (point.y - lowerRest) * (now.tongue / own.tongue)
}
    else {
      const height = Math.max(0.01, lowerY - upperY)
      const drawn = Math.max(0.01, lowerRest - upperRest)
      // Down the canvas a stroke is as much taller as its lip is steep, there where it was drawn and here where it lies.
      const topRest = upright(slopeAt(own.upper.y, span, from))
      const bottomRest = upright(slopeAt(own.lower.y, span, from))
      const top = upright(slopeAt(upper.y, width, t))
      const bottom = upright(slopeAt(lower.y, width, t))
      const down = point.y - upperRest
      if (down <= 0) { y = upperY + down * top / topRest
}
      else if (down >= drawn) { y = lowerY + (down - drawn) * bottom / bottomRest
}
      else {
        y = upperY + stretched(down, drawn, height, Math.min(rim * top, height / 2), Math.min(rim * topRest, drawn / 2),
          Math.min(rim * bottom, height / 2), Math.min(rim * bottomRest, drawn / 2))
      }
    }
  }
  const u = 2 * t - 1
  y -= now.lipCurve * (mix(Math.min(1, Math.abs(u)) ** 1.5, Math.min(1, u * u), now.open) - 0.4)
  if (now.sob !== 0) y += now.sob * (0.45 + 0.55 * (1 - Math.min(1, Math.abs(u))))
  let dropped = 0
  if (now.jawDrop !== 0) {
    const across = clamp(t, 0, 1)
    const top = lineAt(upper.y, across)
    const down = clamp((y - top) / Math.max(1, lineAt(lower.y, across) - top), 0, 1)
    dropped = now.jawDrop * (0.08 + 0.72 * (part === 'closed' ? 0.5 : smoothstep((down - 0.18) / 0.82)))
  }
  point.x = x
  point.y = y
  turned(point, own.tilt, 1)
  x = point.x
  // (The jaw goes straight down, as the face under the mouth does.)
  y = point.y + dropped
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

/** How much taller than thick a stroke along `slope` is, down the canvas. */
function upright(slope: number): number {
  return Math.min(6, Math.sqrt(1 + slope * slope))
}

/**
 * A place `at` along a length `from` laid on a length `to`: within `edge` of the start it is laid out over `kept`, within
 * `endEdge` of the end over `endKept`, and between them evenly. Past the ends it goes on unstretched.
 */
function stretched(at: number, from: number, to: number, kept: number, edge: number, endKept = kept, endEdge = edge): number {
  if (at <= 0) return at
  if (at >= from) return to + at - from
  if (at < edge) return at * kept / edge
  if (at > from - endEdge) return to - (from - at) * endKept / endEdge
  return kept + (at - edge) * (to - kept - endKept) / Math.max(0.01, from - edge - endEdge)
}

function sizeOf(out: [number, number], talk: readonly [number, number], width: number, height: number, full: number): void {
  out[0] = mix(talk[0], Math.max(talk[0], width), full)
  out[1] = mix(talk[1], Math.max(talk[1], height), full)
}

const weights: Record<Shape, number> = { open: 0, wide: 0, round: 0, narrow: 0, maniac: 0, cry: 0 }
const sizes: Record<Shape, [number, number]> = { open: [0, 0], wide: [0, 0], round: [0, 0], narrow: [0, 0], maniac: [0, 0], cry: [0, 0] }
