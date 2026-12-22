// A piece worn on an arm (`mount` handwear, docs/format.md §5.3.7) while that arm is a modelled one: flat, as it is
// drawn, it goes with the bone of the arm it lies nearest where the portrait's arm hangs.
import type { Arm3DPose } from './arm3dMotion'

/** A bone by its two ends, as places among the arm's points (`points`). */
export type Arm3DBone = readonly [number, number]

/** The upper arm, the forearm, the palm (to the middle finger's root), then each finger's bones from its root. */
const BONES: readonly Arm3DBone[] = [
  [0, 1],
  [1, 2],
  [2, 3 + 9],
  ...[1, 5, 9, 13, 17].flatMap((root): Arm3DBone[] => [0, 1, 2].map(k => [3 + root + k, 4 + root + k])),
]

/** Seen end on, a bone is all but a point: what is worn on it is drawn no shorter along it than this, of its length hanging. */
const SHORTEST = 0.35

/** Whether a bone is the upper arm: what is worn there goes under a forearm folded up in front of it. */
export function arm3DOnUpperArm(bone: Arm3DBone): boolean {
  return bone[0] === 0
}

/** Whether the arm is bent enough (past 60°) for its forearm to come in front of its upper arm; less, a band by the elbow would be cut at it. */
export function arm3DFolded({ s, e, w }: Arm3DPose): boolean {
  const u = [e[0] - s[0], e[1] - s[1], e[2] - s[2]]
  const f = [w[0] - e[0], w[1] - e[1], w[2] - e[2]]
  return u[0] * f[0] + u[1] * f[1] + u[2] * f[2] < 0.5 * Math.hypot(u[0], u[1], u[2]) * Math.hypot(f[0], f[1], f[2])
}

function point({ s, e, w, hand }: Arm3DPose, at: number): readonly number[] {
  return at === 0 ? s : at === 1 ? e : at === 2 ? w : hand[at - 3]
}

/** The bone of the arm as it hangs (`hanging`) nearest to (`x`, `y`); of two as near, the one nearer the shoulder. */
export function arm3DBoneAt(x: number, y: number, hanging: Arm3DPose): Arm3DBone {
  let best = BONES[0]
  let nearest = Infinity
  for (const bone of BONES) {
    const a = point(hanging, bone[0])
    const b = point(hanging, bone[1])
    const ux = b[0] - a[0]
    const uy = b[1] - a[1]
    const along = Math.min(1, Math.max(0, ((x - a[0]) * ux + (y - a[1]) * uy) / Math.max(1e-9, ux * ux + uy * uy)))
    const d = Math.hypot(x - a[0] - ux * along, y - a[1] - uy * along)
    if (d < nearest) {
      nearest = d
      best = bone
    }
  }
  return best
}

/**
 * What takes a point beside `bone` as the arm hangs to where it is with the arm at `pose`, as an affine map
 * (x' = m0 x + m1 y + m2, y' = m3 x + m4 y + m5): turned with the bone, as long along it as the bone is seen,
 * as wide across it as it was.
 */
export function arm3DCarried(bone: Arm3DBone, hanging: Arm3DPose, pose: Arm3DPose): [number, number, number, number, number, number] {
  const a = point(hanging, bone[0])
  const b = point(hanging, bone[1])
  const c = point(pose, bone[0])
  const d = point(pose, bone[1])
  const before = Math.max(1e-6, Math.hypot(b[0] - a[0], b[1] - a[1]))
  const now = Math.hypot(d[0] - c[0], d[1] - c[1])
  const ux = (b[0] - a[0]) / before
  const uy = (b[1] - a[1]) / before
  // (Seen exactly end on it has no way of its own: kept as it hung.)
  const vx = now > 1e-6 ? (d[0] - c[0]) / now : ux
  const vy = now > 1e-6 ? (d[1] - c[1]) / now : uy
  const k = Math.max(SHORTEST, now / before)
  // Along the bone u → k v; across it (−uy, ux) → (−vy, vx).
  const m0 = k * vx * ux + vy * uy
  const m1 = k * vx * uy - vy * ux
  const m3 = k * vy * ux - vx * uy
  const m4 = k * vy * uy + vx * ux
  return [m0, m1, c[0] - m0 * a[0] - m1 * a[1], m3, m4, c[1] - m3 * a[0] - m4 * a[1]]
}
