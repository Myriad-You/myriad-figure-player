import type { Anime25DDriver } from '../motion/driver'
import type { OwnEye } from '../package/ownFace'
import type { Anime25DEyeAnchor } from '../package/types'
import type { Line } from './ownCurve'
import { eyeTakeover, eyeTakeoverOpenLimit } from './eyeTakeover'
import { clamp, CURVE_STEPS, lineAt, lineOf, mix, newLine, slopeAt, smoothstep, strokeScale } from './ownCurve'

// An eye closed as a drawn one is: her own lash is carried down to her own closed line, or to her smiling one, the
// white and the iris cut by it all the way, and only once the lash lies on the line is it changed for the line's own
// drawing. A blink and a smile are the one motion to two lines.

export type OwnEyePart = 'lash' | 'white' | 'shut' | 'smile'

/** The lids are closed to this share of the eye's height with `lid` 0, before they shut. */
const SQUINT = 0.85
/** Down to here the lids close as a squint does; below it they shut. */
const SQUINT_LID = 0.35
/** Opening under which the line comes in over the lash, and the one under which the lash then goes: each over SWAP. */
const LINE_FROM = 0.3
const LASH_FROM = 0.16
const SWAP = 0.14
/** The lash is drawn together into the line's own thickness between these openings, so nothing of it is left beside the line. */
const GATHER_FROM = 0.27
const GATHER_BY = 0.14
/** The white is closed by the lash over the last of it. */
const WHITE_SHUT = 0.22
/**
 * Closing, the lower lid comes up to meet the upper one, by this much of what lies between it and the closed line, its
 * own shape kept: a held squint is as narrow as a squint is, and not only the upper lid let down.
 */
const LOWER_MEETS = 0.7
/** At a full smile the open eye's lower lid lies this far down the eye, of its height, at its middle. */
const SMILE_LOWER = 0.64
const SMILE_UPPER_DROP = 0.08
/** Not smiling, the smile's arch waits this far under the lower lid, of the eye's height. */
const SMILE_WAITS = 0.8
/** The two lids run into each other over this much of the eye's height. */
const LID_ROUNDING = 0.06
const WIDE_UPPER_LIFT = 0.2
const WIDE_LOWER_DROP = 0.06
/** Where the lids are nearer than this share of the eye's height is its corner: what the lash has under it there closes with them. */
const CORNER_GAP = 0.5

export interface OwnEyeBinding {
  side: 'L' | 'R'
  eye: Anime25DEyeAnchor
  height: number
  open: Line
  /** The lower lid under the open lash, and the two closed lines, each between the open lash's or its own ends. */
  lower: Line
  shut: Line
  smile: Line
  lashWidth: number
  lineWidth: number
  /** Whether the closed eye has a drawing for each of its lines, or the smiling one for both. */
  two: boolean
  now: OwnEyeNow
}

/** The eye this frame. */
export interface OwnEyeNow {
  /** How open it is: 1 as drawn, 0 shut. */
  open: number
  /** The open eye lies as it is drawn, no lid moved. */
  asDrawn: boolean
  upper: Line
  lower: Line
  /** How little of the lash is gathered into the line: 1 none. */
  loose: number
  /** What the closed eye's own drivers do, by how shut it is. */
  scale: number
  dropY: number
  turn: number
  opacity: Record<OwnEyePart, number>
}

export function bindOwnEye(own: Readonly<OwnEye>, side: 'L' | 'R', eye: Anime25DEyeAnchor): OwnEyeBinding {
  return {
    side,
    eye,
    height: Math.max(1, eye.y1 - eye.y0),
    open: lineOf(own.open),
    lower: lineOf(own.lower, own.open),
    shut: lineOf(own.shutLine),
    smile: lineOf(own.smileLine),
    lashWidth: own.lashWidth,
    lineWidth: own.lineWidth,
    two: own.shut !== undefined,
    now: { open: 1, asDrawn: true, upper: newLine(), lower: newLine(), loose: 1, scale: 1, dropY: 0, turn: 0, opacity: { lash: 1, white: 1, shut: 0, smile: 0 } },
  }
}

/** How open the eye is at a lid: narrowing as a squint does, then shut where the closed drawing takes over (`eyeEase`). */
export function ownEyeOpening(lid: number, ease: number): number {
  const shutAt = 0.05 + ease * 0.45
  const squint = 1 - SQUINT * (1 - lid)
  return squint * smoothstep((lid - shutAt) / Math.max(0.08, SQUINT_LID - shutAt))
}

/** How far the turned-away eye's lids have come to where its shut line is carried: all the way once the line comes in. */
export function ownEyeShutting(open: number): number {
  return 1 - smoothstep((open - LINE_FROM) / (1 - LINE_FROM))
}

/** Takes the driver's eye for this frame. */
export function poseOwnEye(own: OwnEyeBinding, driver: Readonly<Anime25DDriver>, faceScale: number): void {
  const { now, open, lower, shut, smile, height, eye } = own
  const left = own.side === 'L'
  const lid = clamp(Math.min(left ? driver.lidL : driver.lidR, eyeTakeoverOpenLimit(eyeTakeover(driver))), 0, 1)
  const g = ownEyeOpening(lid, driver.eyeEase)
  const s = share(driver.eyeSmile)
  const wide = share(driver.eyeWide)
  now.open = g
  now.asDrawn = g === 1 && s === 0 && wide === 0
  // The corners are drawn in to the line's ends late, when there is little left between the lids for them to pull along.
  const spread = 1 - (1 - g) ** 2
  now.upper.x0 = now.lower.x0 = mix(mix(shut.x0, smile.x0, s), open.x0, spread)
  now.upper.x1 = now.lower.x1 = mix(mix(shut.x1, smile.x1, s), open.x1, spread)
  // The smile comes up from under the eye as an arch, her smiling line's own, and meets the lash as it comes down.
  const lowered = eye.y0 + height * SMILE_LOWER - smile.y[CURVE_STEPS / 2]!
  const waits = g * mix(height * SMILE_WAITS + lowered, lowered, s) + (1 - g) * (1 - s) * height * SMILE_WAITS
  const rounding = height * LID_ROUNDING
  const middle = CURVE_STEPS / 2
  const meets = (1 - g) * (1 - s) * LOWER_MEETS * Math.max(0, lower.y[middle]! - shut.y[middle]!)
  const white = smoothstep(g / WHITE_SHUT)
  for (let i = 0; i <= CURVE_STEPS; i++) {
    const across = (2 * i / CURVE_STEPS - 1) / 1.25
    const arch = 1 - 0.55 * across * across
    const drop = height * arch * (s * SMILE_UPPER_DROP - wide * WIDE_UPPER_LIFT)
    const upper = mix(mix(shut.y[i]!, smile.y[i]!, s), open.y[i]! + drop, g)
    let under = lower.y[i]! + wide * height * WIDE_LOWER_DROP * arch - meets * arch
    if (s > 0) under = higher(under, smile.y[i]! + waits, rounding)
    now.upper.y[i] = upper
    // At the corners the two lids are one line as drawn; nowhere does the lower one come over the upper.
    const drawn = lower.y[i]! - open.y[i]!
    now.lower.y[i] = upper + Math.max(Math.min(0, drawn), under - upper) * (drawn > 0 ? white : 1)
  }
  now.loose = smoothstep((g - GATHER_BY) / (GATHER_FROM - GATHER_BY))
  const closed = 1 - g
  now.scale = mix(1, left ? driver.eyeScaleL : driver.eyeScaleR, closed)
  now.dropY = driver.eyeCY * 14 * faceScale * closed
  now.turn = driver.eyeCAng * 0.3 * (left ? 1 : -1) * closed
  const line = 1 - smoothstep((g - (LINE_FROM - SWAP)) / SWAP)
  now.opacity.lash = smoothstep((g - (LASH_FROM - SWAP)) / SWAP)
  now.opacity.white = smoothstep(g / 0.06)
  // One closed drawing comes over the other while both lie on the same line, then the one under it goes.
  now.opacity.smile = line * (own.two ? smoothstep((s - 0.35) / 0.15) : 1)
  now.opacity.shut = !own.two ? 0 : line * (1 - smoothstep((s - 0.5) / 0.15))
}

/** Moves a point of one of the eye's layers, at rest at `point`, to where the eye has it this frame. */
export function deformOwnEyePoint(own: Readonly<OwnEyeBinding>, part: OwnEyePart, point: { x: number, y: number }): void {
  const { now } = own
  const { upper } = now
  const rest = part === 'shut' ? own.shut : part === 'smile' ? own.smile : own.open
  const width = rest.x1 - rest.x0
  const at = (point.x - rest.x0) / width
  // Gathered into the line, the lash's ends come in to the line's.
  const t = part === 'lash' ? mix(clamp(at, 0, 1), at, now.loose) : at
  const over = lineAt(rest.y, at)
  const upperY = lineAt(upper.y, t)
  let x = upper.x0 + (upper.x1 - upper.x0) * t
  let y: number
  if (part === 'white') { y = whiteY(own, at, point.y, over, upperY)
}
  else {
    const offset = point.y - over
    const drawn = offset * strokeScale(slopeAt(rest.y, width, at), slopeAt(upper.y, upper.x1 - upper.x0, t))
    y = upperY + drawn
    if (part === 'lash') y = upperY + (offset > 0 ? underLash(own, at, t, offset) : mix(Math.max(-own.lineWidth * 0.6, drawn), drawn, now.loose))
  }
  if (now.scale !== 1 || now.turn !== 0 || now.dropY !== 0) {
    const cx = (own.eye.x0 + own.eye.x1) / 2
    const cy = (own.eye.y0 + own.eye.y1) / 2
    const dx = (x - cx) * now.scale
    const dy = (y - cy) * now.scale
    const cosine = Math.cos(now.turn)
    const sine = Math.sin(now.turn)
    x = cx + dx * cosine - dy * sine
    y = cy + dx * sine + dy * cosine + now.dropY
  }
  point.x = x
  point.y = y
}

/**
 * How far under the upper lid what the lash drawing has `offset` under it now is. It keeps its share of the way between
 * the lids, as the white beside it does, so the outer corner's ink folds up as one piece; the lower lashes go with the
 * lower lid, and keep their length but in the corners.
 */
function underLash(own: Readonly<OwnEyeBinding>, at: number, t: number, offset: number): number {
  const { now } = own
  const gap = Math.max(0, lineAt(own.lower.y, at) - lineAt(own.open.y, at))
  const gapNow = Math.max(0, lineAt(now.lower.y, t) - lineAt(now.upper.y, t))
  const corner = 1 - smoothstep(gap / (own.height * CORNER_GAP))
  // (Eyes opened wider than drawn part the lids, not the corner's ink: there is no way between them to keep a share of.)
  const between = gap > 0 ? Math.min(offset, gap) / gap * (Math.min(gapNow, gap) + Math.max(0, gapNow - gap) * (1 - corner)) : 0
  return between * mix(1, now.loose, corner) + Math.max(0, offset - gap) * mix(smoothstep(now.open / GATHER_BY), now.open * now.loose, corner)
}

/**
 * The white fills what is between the lids: its upper edge goes with the lash's under edge and its lower one with the
 * lower lid. What is drawn of it above the lash's under edge lies under the lash, and is kept there from the first
 * of the closing: the iris is cut to the white, and would be seen through anything of it left above the lash.
 */
function whiteY(own: Readonly<OwnEyeBinding>, at: number, y: number, over: number, upperY: number): number {
  const { now } = own
  const lowerRest = lineAt(own.lower.y, at)
  const lowerY = lineAt(now.lower.y, at)
  const offset = y - over
  if (offset <= 0) {
    const kept = Math.max(offset, -own.lashWidth * 0.5)
    const thin = Math.max(offset, -own.lineWidth * 0.3)
    return upperY + mix(mix(offset, kept, smoothstep((1 - now.open) / 0.1)), thin, 1 - now.loose)
  }
  const gap = lowerRest - over
  if (gap < 1) return upperY + offset * now.loose
  if (offset >= gap) return lowerY + (offset - gap) * now.loose
  return upperY + (lowerY - upperY) * offset / gap
}

/** The higher of two lines on the canvas (the lesser y), rounded where they meet. */
function higher(a: number, b: number, rounding: number): number {
  return (a + b - Math.sqrt((a - b) ** 2 + rounding * rounding)) / 2
}

function share(value: number): number {
  return Number.isFinite(value) ? clamp(value, 0, 1) : 0
}
