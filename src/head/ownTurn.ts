import type { OwnFacePart } from '../face/ownFace'
import type { OwnCurve, OwnEye, OwnMouth } from '../package/ownFace'
import type { Anime25DEyeAnchor, Anime25DPlaybackLayer } from '../package/types'
import type { Anime25DTurnKeyforms, BoundTurnKeyform } from './turnKeyforms'
import { isAnime25DIrisHighlight } from '../face/layerDeformation'
import { clamp, lineAt, slopeAt, smoothstep } from '../face/ownCurve'
import { bindTurnKeyform } from './turnKeyforms'

// How the own eyes and mouth (docs/format.md §5.15.3) take the head's turn. The package's keys say where an eye goes
// and how wide it is there: its lash and its white. What is inside is this file's alone. A drawn far eye keeps its
// iris upright and nearly whole, against the nose; its highlight goes along and is never squeezed; the outer end of
// its lash is heavier. The iris's own key is read for where the iris is, never for its shape.

/** The far iris is no narrower than this, turned fully; the near one, and either nodding, holds within NEAR of its drawn size. */
const FAR_IRIS_WIDTH = 0.8
const FAR_IRIS_HEIGHT = [0.97, 1.03] as const
const NEAR = [0.92, 1.06] as const
/** The far iris stands this share of its drawn distance off the inner corner. */
const FAR_INNER_GAP = 0.35
/** The far lash's outer end is this much thicker, coming on over the outer half, and hooks down this many lash widths. */
const FAR_LASH_THICKER = 0.45
const FAR_LASH_HOOK = 0.35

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
 * An iris's (or its highlight's) key as a move and a size: the iris stays upright, and is as wide as a drawn one is.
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
  const inner = side === 'R' ? eye.x0 : eye.x1
  const corner = bindTurnKeyform(keyforms, { group: source.group, role: 'eyewhite', side }, Float32Array.of(inner, (eye.y0 + eye.y1) / 2))
  if (!bound || !own || !corner) return bound
  const inward = side === 'R' ? 1 : -1
  const gap = Math.max(0, inward * ((side === 'R' ? iris.x : iris.x + iris.w) - inner))
  const highlight = isAnime25DIrisHighlight(source)
  const glint = { x: source.x + source.w / 2, y: source.y + source.h / 2 }
  for (const [get, turn] of KEYS) {
    const out = get(bound)
    const key = get(own)
    const cornerKey = get(corner)
    if (!out || !key || !cornerKey) continue
    const far = isFar(side, turn)
    const width = 1 + (key[4]! - key[2]!) / iris.w
    const height = 1 + (key[9]! - key[7]!) / iris.h
    const sx = far ? clamp(width, FAR_IRIS_WIDTH, 1) : clamp(width, ...NEAR)
    const sy = far ? clamp(height, ...FAR_IRIS_HEIGHT) : clamp(height, ...NEAR)
    // Off the inner corner, as that corner is turned.
    const mx = far ? inner + cornerKey[0]! + inward * (gap * FAR_INNER_GAP + iris.w * sx / 2) - centre.x : key[0]!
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
 * The key of one of the own face's layers. The closed lines take the turn of the open lash they are drawn over while
 * they change places, so the two lie together in every pose; the four flats of the mouth take one move and one size.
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
  if (bound) thickenFarLash(bound, part.eye, rest, line, eye.lashWidth)
  return bound
}

/** The far lash's outer end, as a drawn one is: thicker over the lid line, and hooking down past it. */
function thickenFarLash(bound: BoundTurnKeyform, side: EyeSide, rest: Float32Array, line: Readonly<OwnCurve>, lashWidth: number): void {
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
      out[i + 1]! += FAR_LASH_HOOK * lashWidth * clamp((outer - 0.7) / 0.3, 0, 1.3) ** 2 - FAR_LASH_THICKER * over * smoothstep((outer - 0.45) / 0.5)
    }
  }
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
