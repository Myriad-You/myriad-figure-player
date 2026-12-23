import type { OwnFacePart } from '../face/ownFace'
import type { OwnCurve, OwnEye, OwnMouth } from '../package/ownFace'
import type { Anime25DEyeAnchor, Anime25DPlaybackLayer } from '../package/types'
import type { Anime25DTurnKeyforms, BoundTurnKeyform } from './turnKeyforms'
import { isAnime25DIrisHighlight } from '../face/layerDeformation'
import { clamp, lineAt, slopeAt, smoothstep } from '../face/ownCurve'
import { bindTurnKeyform, turnKeyformOffset } from './turnKeyforms'

// How the own eyes and mouth (docs/format.md §5.15.3) take the head's turn. The package's keys say where an eye goes
// and how wide it is there: its lash and its white. What is inside is this file's alone. A far eye's iris stands
// upright and narrows with its white, which is seen on both sides of it as it is drawn; its highlight goes along and is
// never squeezed; the outer end of its lash is heavier.

/** The far iris is as high as its key has it, within this; the near one, and either nodding, holds within NEAR of its drawn size. */
const FAR_IRIS_HEIGHT = [0.85, 1.03] as const
/** However far its keys draw the white and the iris together, the far iris keeps this share of its width: at none or less it would be a line, or turned over. */
const LEAST_IRIS_WIDTH = 0.05
const NEAR = [0.92, 1.06] as const
/** The far lash's outer end is this much thicker, coming on over the outer half, and hooks down this many lash widths. */
const FAR_LASH = { thicker: 0.45, hook: 0.35 } as const
/** Shut, it is a line already: a little heavier, and no hook. */
const FAR_SHUT = { thicker: 0.2, hook: 0 } as const
/** Places along a shut line its turn is fitted on. */
const SHUT_PROBES = 9

type EyeSide = 'L' | 'R'
/** One key's offsets among a bound part's, and which way it turns the head (0: a nod alone). */
type Key = readonly [get: (bound: Readonly<BoundTurnKeyform>) => Float32Array | null | undefined, turn: -1 | 0 | 1]
const KEYS: readonly Key[] = [
  [bound => bound.plus, 1],
  [bound => bound.minus, -1],
  [bound => bound.up, 0],
  [bound => bound.down, 0],
  [bound => bound.corners?.plusUp, 1],
  [bound => bound.corners?.plusDown, 1],
  [bound => bound.corners?.minusUp, -1],
  [bound => bound.corners?.minusDown, -1],
]

/** A turn toward image right (+) takes the picture's right eye to the far side. */
const isFar = (side: EyeSide, turn: number) => turn === (side === 'R' ? 1 : -1)

/**
 * An iris's (or its highlight's) key as a move and a size, the iris upright. The far one is no wider to its white than it
 * is drawn, or it would fill the eye and go under the hair beside it, unless its own key has it wider: narrower to its
 * height than that it would be a bar. What white is left lies either side of it as drawn.
 * `at` are the points to bind: the layer's own, or its centre alone (the gaze's).
 */
export function bindOwnIris(
  keyforms: Readonly<Anime25DTurnKeyforms> | undefined,
  source: Pick<Anime25DPlaybackLayer, 'group' | 'role' | 'side' | 'x' | 'y' | 'w' | 'h'> & { name?: string },
  iris: Pick<Anime25DPlaybackLayer, 'x' | 'y' | 'w' | 'h'>,
  eye: Readonly<Anime25DEyeAnchor>,
  at: Float32Array,
): BoundTurnKeyform | null {
  const side = source.side as EyeSide
  const centre = { x: iris.x + iris.w / 2, y: iris.y + iris.h / 2 }
  const probes = Float32Array.of(
    centre.x, centre.y, iris.x, centre.y, iris.x + iris.w, centre.y, centre.x, iris.y, centre.x, iris.y + iris.h)
  const bound = bindTurnKeyform(keyforms, source, at)
  const own = bindTurnKeyform(keyforms, { ...source, name: 'irides', role: 'irides' }, probes)
  const middle = (eye.y0 + eye.y1) / 2
  const corners = bindTurnKeyform(keyforms, { group: source.group, role: 'eyewhite', side }, Float32Array.of(eye.x0, middle, eye.x1, middle))
  if (!bound || !own || !corners) return bound
  const span = Math.max(1, eye.x1 - eye.x0)
  // How the white beside the iris is shared between its two sides.
  const left = Math.max(0, iris.x - eye.x0)
  const right = Math.max(0, eye.x1 - iris.x - iris.w)
  const share = left + right > 0 ? left / (left + right) : 0.5
  const highlight = isAnime25DIrisHighlight(source)
  const glint = { x: source.x + source.w / 2, y: source.y + source.h / 2 }
  for (const [get, turn] of KEYS) {
    const out = get(bound)
    const key = get(own)
    const white = get(corners)
    if (!out || !key || !white) continue
    const far = isFar(side, turn)
    const width = 1 + (key[4]! - key[2]!) / iris.w
    const height = 1 + (key[9]! - key[7]!) / iris.h
    const narrowed = 1 + (white[2]! - white[0]!) / span
    const sx = far ? Math.min(1, Math.max(LEAST_IRIS_WIDTH, narrowed, width)) : clamp(width, ...NEAR)
    const sy = far ? clamp(height, ...FAR_IRIS_HEIGHT) : clamp(height, ...NEAR)
    const beside = Math.max(0, span * narrowed - iris.w * sx)
    const mx = far ? eye.x0 + white[0]! + beside * share + iris.w * sx / 2 - centre.x : key[0]!
    const my = key[1]!
    for (let i = 0; i < at.length; i += 2) {
      const px = highlight ? glint.x : at[i]!
      const py = highlight ? glint.y : at[i + 1]!
      out[i] = mx + (sx - 1) * (px - centre.x)
      out[i + 1] = my + (sy - 1) * (py - centre.y)
    }
  }
  return bound
}

/**
 * The key of one of the own face's layers. The near eye's closed lines take the turn of the open lash they are drawn
 * over while they change places; the far eye's are carried whole (`carryShut`), and the lash and the white come to
 * them as the eye shuts (`bindOwnShutting`). So the two lie together in every pose. The four flats of the mouth take
 * one move and one size.
 */
export function bindOwnPart(
  keyforms: Readonly<Anime25DTurnKeyforms> | undefined,
  source: Pick<Anime25DPlaybackLayer, 'group' | 'role' | 'side' | 'x' | 'y' | 'w' | 'h'> & { name?: string },
  rest: Float32Array,
  part: Readonly<OwnFacePart>,
  own: { eyes?: { L?: OwnEye, R?: OwnEye }, mouth?: OwnMouth },
): BoundTurnKeyform | null {
  if ('mouth' in part) {
    if (part.mouth === 'closed' || !own.mouth) return bindTurnKeyform(keyforms, source, rest)
    return bindTurnKeyform(keyforms, source, rest, mouthGrid(own.mouth))
  }
  const eye = own.eyes?.[part.eye]
  if (!eye || part.part === 'white') return bindTurnKeyform(keyforms, source, rest)
  const line = part.part === 'lash' ? eye.open : part.part === 'shut' ? eye.shutLine : eye.smileLine
  const { open } = eye
  const width = line.x1 - line.x0
  const at = rest.slice()
  if (part.part !== 'lash') {
    for (let i = 0; i < rest.length; i += 2) {
      const t = (rest[i]! - line.x0) / width
      at[i] = open.x0 + (open.x1 - open.x0) * t
      at[i + 1] = lineAt(open.y, t) + rest[i + 1]! - lineAt(line.y, t)
    }
  }
  const bound = bindTurnKeyform(keyforms, source, at)
  if (!bound) return bound
  if (part.part !== 'lash') carryShut(keyforms, source, bound, part.eye, rest, line, eye)
  thickenFarLash(bound, part.eye, rest, line, eye.lashWidth, part.part === 'lash' ? FAR_LASH : FAR_SHUT)
  return bound
}

/**
 * What the far eye's lash and white take on top of their own key as the eye shuts, in full with it shut: from there to
 * where its shut line is carried. Null where the head has no keys.
 */
export function bindOwnShutting(
  keyforms: Readonly<Anime25DTurnKeyforms> | undefined,
  source: Pick<Anime25DPlaybackLayer, 'group' | 'role' | 'side' | 'x' | 'y' | 'w' | 'h'> & { name?: string },
  rest: Float32Array,
  part: Readonly<OwnFacePart>,
  own: { eyes?: { L?: OwnEye, R?: OwnEye }, mouth?: OwnMouth },
): BoundTurnKeyform | null {
  if ('mouth' in part || part.part === 'shut' || part.part === 'smile') return null
  const eye = own.eyes?.[part.eye]
  const open = bindOwnPart(keyforms, source, rest, part, own)
  const shut = open && bindTurnKeyform(keyforms, source, rest)
  if (!eye || !shut) return null
  carryShut(keyforms, source, shut, part.eye, rest, eye.open, eye)
  if (part.part === 'lash') thickenFarLash(shut, part.eye, rest, eye.open, eye.lashWidth, FAR_SHUT)
  for (const [get, turn] of KEYS) {
    const out = get(shut)
    const from = get(open)
    if (!out || !from) continue
    const far = isFar(part.eye, turn)
    for (let i = 0; i < out.length; i++) out[i] = far ? out[i]! - from[i]! : 0
  }
  return shut
}

/**
 * The far eye's shut line, turned: as wide to the eye as it is drawn and reaching as far past its inner corner, which
 * is all that is seen of it where hair hangs over the outer half; and down, its key where the line lies, as a move and
 * a lean. An open eye's key folds its outer end down round the ball; a shut one is a single arc, drawn whole however
 * narrow, and that fold in it would leave a hook at one end and a stub at the other. `line` is the one `rest` lies along.
 */
function carryShut(
  keyforms: Readonly<Anime25DTurnKeyforms> | undefined,
  source: Pick<Anime25DPlaybackLayer, 'group' | 'side'>,
  bound: BoundTurnKeyform,
  side: EyeSide,
  rest: Float32Array,
  line: Readonly<OwnCurve>,
  eye: Readonly<OwnEye>,
): void {
  const { shutLine, smileLine, lower } = eye
  const probes = new Float32Array(SHUT_PROBES * 4)
  for (let i = 0; i < SHUT_PROBES * 2; i++) {
    const curve = i < SHUT_PROBES ? shutLine : smileLine
    const t = i % SHUT_PROBES / (SHUT_PROBES - 1)
    probes[i * 2] = curve.x0 + (curve.x1 - curve.x0) * t
    probes[i * 2 + 1] = lineAt(curve.y, t)
  }
  const white = { group: source.group, role: 'eyewhite', side } as const
  const skin = bindTurnKeyform(keyforms, white, probes)
  const corners = bindTurnKeyform(keyforms, white, Float32Array.of(lower.x0, lower.y[0]!, lower.x1, lower.y.at(-1)!))
  if (!skin || !corners) return
  // The two lines lie nearly one over the other, and what goes to them goes to either: between them.
  const x0 = (shutLine.x0 + smileLine.x0) / 2
  const x1 = (shutLine.x1 + smileLine.x1) / 2
  const inner = side === 'R' ? lower.x0 : lower.x1
  for (const [get, turn] of KEYS) {
    const out = get(bound)
    const key = get(skin)
    const corner = get(corners)
    if (!isFar(side, turn) || !out || !key || !corner) continue
    const narrowing = (corner[2]! - corner[0]!) / (lower.x1 - lower.x0)
    const aside = corner[side === 'R' ? 0 : 2]!
    let down = 0
    let lean = 0
    let spread = 0
    for (let i = 0; i < SHUT_PROBES * 2; i++) {
      const from = i % SHUT_PROBES / (SHUT_PROBES - 1) - 0.5
      down += key[i * 2 + 1]! / (SHUT_PROBES * 2)
      lean += from * key[i * 2 + 1]!
      spread += from * from
    }
    for (let i = 0; i < rest.length; i += 2) {
      const t = (rest[i]! - line.x0) / (line.x1 - line.x0)
      out[i] = aside + narrowing * (x0 + (x1 - x0) * t - inner)
      out[i + 1] = down + lean / spread * (t - 0.5)
    }
  }
}

/** The far lash's outer end, as a drawn one is: thicker over the lid line, and with the eye open hooking down past it. */
function thickenFarLash(bound: BoundTurnKeyform, side: EyeSide, rest: Float32Array, line: Readonly<OwnCurve>, lashWidth: number, { thicker, hook }: Readonly<{ thicker: number, hook: number }>): void {
  const width = line.x1 - line.x0
  for (const [get, turn] of KEYS) {
    if (!isFar(side, turn)) continue
    const out = get(bound)
    if (!out) continue
    for (let i = 0; i < rest.length; i += 2) {
      const t = (rest[i]! - line.x0) / width
      const outer = side === 'R' ? t : 1 - t
      if (outer < 0.45) continue
      const above = lineAt(line.y, t) - rest[i + 1]!
      const steep = Math.sqrt(1 + slopeAt(line.y, width, t) ** 2)
      const over = clamp(above, 0, lashWidth * 1.5 * steep)
      out[i + 1]! += hook * lashWidth * clamp((outer - 0.7) / 0.3, 0, 1.3) ** 2 - thicker * over * smoothstep((outer - 0.45) / 0.5)
    }
  }
}

/** The two places a mouth's stretch is read between, px apart. */
const STRETCH_SPAN = 100

/**
 * What a mouth's layer takes beside its key: the key's stretch alone, read by `ownMouthStretch`. The key holds what each
 * point goes at rest, where the mouth lies as large as it is drawn; lips drawn in to a speaking size would be narrowed
 * by all the pixels the whole drawing is.
 */
export function bindOwnMouthStretch(
  keyforms: Readonly<Anime25DTurnKeyforms> | undefined,
  source: Pick<Anime25DPlaybackLayer, 'group' | 'role' | 'side' | 'x' | 'y' | 'w' | 'h'> & { name?: string },
  rest: Float32Array,
  part: Readonly<OwnFacePart>,
  own: { mouth?: OwnMouth },
): BoundTurnKeyform | null {
  if (!('mouth' in part) || !own.mouth) return null
  const at = Float32Array.of(source.x, source.y, source.x + STRETCH_SPAN, source.y + STRETCH_SPAN)
  return bindTurnKeyform(keyforms, source, at, part.mouth === 'closed' ? rest : mouthGrid(own.mouth))
}

const near = { x: 0, y: 0 }
/** How much of a point's way from its rest the turned mouth adds to it, along each axis. */
export function ownMouthStretch(bound: Readonly<BoundTurnKeyform>, amount: number, nod: number, out: { x: number, y: number }): void {
  turnKeyformOffset(bound, 0, amount, near, nod)
  turnKeyformOffset(bound, 1, amount, out, nod)
  out.x = (out.x - near.x) / STRETCH_SPAN
  out.y = (out.y - near.y) / STRETCH_SPAN
}

/** Points over the whole mouth as drawn, which all its flats' keys are fitted on alike. */
function mouthGrid(mouth: Readonly<OwnMouth>): Float32Array {
  const { x0, x1, upper, lower } = mouth.ah
  const top = Math.min(...upper)
  const bottom = Math.max(...lower)
  const points = new Float32Array(50)
  for (let row = 0; row < 5; row++) {
    for (let col = 0; col < 5; col++) {
      points[(row * 5 + col) * 2] = x0 + (x1 - x0) * col / 4
      points[(row * 5 + col) * 2 + 1] = top + (bottom - top) * row / 4
    }
  }
  return points
}
