// Whether a modelled arm, up or put somewhere, is under a touch: told by its bones and how thick it is about them, as
// seen. (Where it is drawn exactly is known only to the GPU; a finger on a screen asks for no more than this.)
import type { V3 } from './arm3dMath'
import type { Arm3DPose, Arm3DShape } from './arm3dMotion'
import { ARM3D_WRIST } from './arm3dHandMesh'
import { sleeveAside } from './arm3dMesh'

/** The hand's bones by its points: the thumb from the wrist, the fingers from their roots. */
const FINGERS = [[0, 1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11, 12], [13, 14, 15, 16], [17, 18, 19, 20]] as const
/** The palm's outline: the wrist, then the fingers' roots across. */
const PALM = [0, 1, 5, 9, 13, 17] as const
/** A finger is this thick (its half), and the palm's rim, shares of the palm's length (the wrist to the middle finger's root). */
const FINGER = 0.085
const RIM = 0.12

/** How far (`x`, `y`) is from the line between `a` and `b` as seen, and how far along that it is nearest (0–1). */
function toLine(x: number, y: number, a: V3, b: V3): [distance: number, along: number] {
  const ux = b[0] - a[0]
  const uy = b[1] - a[1]
  const along = Math.min(1, Math.max(0, ((x - a[0]) * ux + (y - a[1]) * uy) / Math.max(1e-9, ux * ux + uy * uy)))
  return [Math.hypot(x - a[0] - ux * along, y - a[1] - uy * along), along]
}

/** What of the arm of `shape` at `pose` (`rest`, how much of it hangs) is at (`x`, `y`) of the canvas: its forearm or hand, or its upper arm alone; null for none. */
export function arm3DTouched(shape: Pick<Arm3DShape, 'radius' | 'cuff' | 'foreShift'>, { s, e, w, hand }: Arm3DPose, x: number, y: number, rest = 0): 'fore' | 'upper' | null {
  const { radius, cuff } = shape
  const last = radius.length - 1
  // The sleeve's radius at `v` (the shoulder 0, the elbow 0.5, its end 1).
  const sleeve = (v: number) => {
    const at = Math.min(1, Math.max(0, v)) * last
    const i = Math.min(last - 1, Math.floor(at))
    return radius[i] + (radius[i + 1] - radius[i]) * (at - i)
  }
  const palm = Math.hypot(hand[9][0] - hand[0][0], hand[9][1] - hand[0][1], hand[9][2] - hand[0][2])
  const [fromBone, on] = toLine(x, y, e, w)
  const down = 0.5 + 0.5 * on / Math.max(1e-6, cuff)
  let fromFore = fromBone
  if (shape.foreShift && on <= cuff) {
    const [ax, ay] = sleeveAside(shape, { e, w }, down, rest)
    fromFore = toLine(x - ax, y - ay, e, w)[0]
  }
  if (fromFore <= (on <= cuff ? sleeve(down) : Math.min(palm * ARM3D_WRIST, radius[last]))) return 'fore'
  if (FINGERS.some(chain => chain.slice(1).some((k, i) => toLine(x, y, hand[chain[i]], hand[k])[0] <= palm * FINGER))) return 'fore'
  let inside = false
  for (let i = 0, j = PALM.length - 1; i < PALM.length; j = i++) {
    const a = hand[PALM[i]]
    const b = hand[PALM[j]]
    if (toLine(x, y, a, b)[0] <= palm * RIM) return 'fore'
    if (a[1] > y !== b[1] > y && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0]) inside = !inside
  }
  if (inside) return 'fore'
  const [fromUpper, along] = toLine(x, y, s, e)
  return fromUpper <= sleeve(along * 0.5) ? 'upper' : null
}

/** Whether (`x`, `y`) is within the picture an arm is cut by: above its foot (left to right), between its sides (`Arm3DFrame`). */
export function arm3DInPicture(foot: ReadonlyArray<readonly [number, number]>, sides: readonly [number, number], x: number, y: number): boolean {
  if (x < sides[0] || x > sides[1]) return false
  const next = foot.findIndex(([at]) => at >= x)
  if (foot.length === 0) return true
  if (next <= 0) return y < foot[next < 0 ? foot.length - 1 : 0][1]
  const [ax, ay] = foot[next - 1]
  const [bx, by] = foot[next]
  return y < ay + (by - ay) * (x - ax) / Math.max(1e-9, bx - ax)
}
