import type { V3 } from './arm3dMath'
// A piece worn on an arm (`mount` handwear, docs/format.md §5.3.7) while that arm is a modelled one: flat, as it is
// drawn, it goes with the bone of the arm it lies nearest where the portrait's arm hangs.
import type { Arm3DMotion, Arm3DPose, Arm3DShape } from './arm3dMotion'
import { add, spin, sub } from './arm3dMath'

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

/** The hand at `pose` from its wrist, turned in the picture as its forearm is to lie along `along`'s, and put there. */
function handAlong({ e, w, hand }: Arm3DPose, along: Arm3DPose): V3[] {
  const turn = Math.atan2(along.w[1] - along.e[1], along.w[0] - along.e[0]) - Math.atan2(w[1] - e[1], w[0] - e[0])
  return hand.map(q => add(along.w, spin(sub(q, w), turn)))
}

/** Whether a model is a bust's: its arm hangs out of the picture, its hand undrawn. */
function isBust(shape: Arm3DShape): boolean {
  return !shape.restHand && shape.restFore === undefined
}

/**
 * The arm as the portrait hangs it, which what it wears is drawn on. A bust's motion keeps its hand as the gesture is
 * drawn, up over the forearm, out of the picture: for what is worn it is turned down with that.
 */
export function arm3DWornOn(motion: Arm3DMotion, shape: Arm3DShape): Arm3DPose {
  const hung = motion.keyPose(0, shape.rest.s)
  return isBust(shape) ? { ...hung, hand: handAlong(motion.restPose(shape.rest.s), hung) } : hung
}

/**
 * The arm at `pose` for what it wears, `hanging` as `arm3DWornOn` has it: a bust's come to where it hangs (`atRest`) has
 * its hand down as there, so what is worn stays where it is given.
 */
export function arm3DWornAt(pose: Arm3DPose, hanging: Arm3DPose, shape: Arm3DShape, atRest: boolean): Arm3DPose {
  return atRest && isBust(shape) ? { ...pose, hand: handAlong(hanging, pose) } : pose
}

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

/** The point of `bone` nearest (`x`, `y`) with the arm at `pose`, as seen. */
function onBone(x: number, y: number, bone: Arm3DBone, pose: Arm3DPose): [number, number] {
  const a = point(pose, bone[0])
  const b = point(pose, bone[1])
  const ux = b[0] - a[0]
  const uy = b[1] - a[1]
  const along = Math.min(1, Math.max(0, ((x - a[0]) * ux + (y - a[1]) * uy) / Math.max(1e-9, ux * ux + uy * uy)))
  return [a[0] + ux * along, a[1] + uy * along]
}

/** How far (`x`, `y`) is from `bone` with the arm at `pose`, as seen. */
function offBone(x: number, y: number, bone: Arm3DBone, pose: Arm3DPose): number {
  const [nx, ny] = onBone(x, y, bone, pose)
  return Math.hypot(x - nx, y - ny)
}

/** The bone of the arm as it hangs (`hanging`) nearest to (`x`, `y`); of two as near, the one nearer the shoulder. */
export function arm3DBoneAt(x: number, y: number, hanging: Arm3DPose): Arm3DBone {
  let best = BONES[0]
  let nearest = Infinity
  for (const bone of BONES) {
    const d = offBone(x, y, bone, hanging)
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

/** A point of what an arm wears, in one of the two places it has: as the arm hangs, or as it is drawn now. */
export interface Anime25DWornPoint {
  x: number
  y: number
  /** The bone it goes with, by its number. */
  bone: number
  /** How far what is worn there is turned from where the arm hangs to where it is now, the way the canvas turns x to y (radians, −π to π). */
  turn: number
  /** How long it is now along the bone, of its length hanging; across it, it is as wide. */
  stretch: number
}

/** The figure's lean over a point the arm is carried to, as its shader gives it to every layer. */
export type Arm3DLean = (x: number, y: number) => readonly [number, number]

/** The arm where it hangs, and as it is now before the body's lean, and that lean. */
export interface Arm3DWearing {
  hanging: Arm3DPose
  pose: Arm3DPose
  lean: Arm3DLean
}

/** Where a point worn at (`x`, `y`) as the arm hangs is drawn now, on `bone`: the one what is drawn about it goes with, without. */
export function arm3DWornNow(x: number, y: number, { hanging, pose, lean }: Arm3DWearing, bone?: number): Anime25DWornPoint {
  const on = BONES[bone ?? -1] ?? arm3DBoneAt(x, y, hanging)
  const m = arm3DCarried(on, hanging, pose)
  const drawn = (px: number, py: number) => lean(m[0] * px + m[1] * py + m[2], m[3] * px + m[4] * py + m[5])
  const at = drawn(x, y)
  // A pixel along the bone, and where that goes.
  const a = point(hanging, on[0])
  const b = point(hanging, on[1])
  const long = Math.max(1e-6, Math.hypot(b[0] - a[0], b[1] - a[1]))
  const ux = (b[0] - a[0]) / long
  const uy = (b[1] - a[1]) / long
  const next = drawn(x + ux, y + uy)
  const vx = next[0] - at[0]
  const vy = next[1] - at[1]
  return { x: at[0], y: at[1], bone: BONES.indexOf(on), turn: Math.atan2(ux * vy - uy * vx, ux * vx + uy * vy), stretch: Math.hypot(vx, vy) }
}

/**
 * Where the middle of a piece is as the arm hangs, for it to be drawn at (`x`, `y`) now: on the bone it will go with
 * there (`arm3DBoneAt`). Beside a bend two bones may both bring one there: `bone` where it is one of them, else the
 * nearer now. Past the outside of a bend none may: then about the place that comes nearest.
 */
export function arm3DWornHanging(x: number, y: number, wearing: Arm3DWearing, bone?: number): Anime25DWornPoint {
  const { hanging, pose, lean } = wearing
  // Before the lean, which moves a point little and smoothly: put right by what it is still off.
  let px = x
  let py = y
  for (let i = 0; i < 40; i++) {
    const [qx, qy] = lean(px, py)
    px += x - qx
    py += y - qy
    if (Math.hypot(x - qx, y - qy) < 1e-6) break
  }
  let best: Anime25DWornPoint | null = null
  let least = Infinity
  const starts: Array<[number, number]> = []
  for (const [i, on] of BONES.entries()) {
    const [m0, m1, m2, m3, m4, m5] = arm3DCarried(on, hanging, pose)
    const over = m0 * m4 - m1 * m3
    const hx = (m4 * (px - m2) - m1 * (py - m5)) / over
    const hy = (m0 * (py - m5) - m3 * (px - m2)) / over
    const now = arm3DWornNow(hx, hy, wearing)
    // (On its own bone it comes back to the point itself.)
    if (now.bone === i) {
      const off = i === bone ? -1 : offBone(px, py, on, pose)
      if (off < least) {
        least = off
        best = { ...now, x: hx, y: hy }
      }
    }
    else if (!best) { starts.push([hx, hy], onBone(hx, hy, on, hanging)) }
  }
  if (best) return best
  // None does: from the best few of what each came to and of the bones themselves, on to where it is drawn nearest.
  const at = (hx: number, hy: number) => {
    const now = arm3DWornNow(hx, hy, wearing)
    return { put: { ...now, x: hx, y: hy }, off: Math.hypot(now.x - x, now.y - y) }
  }
  const nearest = starts.map(([hx, hy]) => at(hx, hy)).sort((a, b) => a.off - b.off).slice(0, 6).map((from) => {
    let it = from
    for (let step = from.off; step > 0.01 && step < Infinity; step /= 2) {
      for (let more = true, tries = 0; more && tries < 20; tries++) {
        more = false
        const { x: hx, y: hy } = it.put
        for (let k = 0; k < 16; k++) {
          const next = at(hx + step * Math.cos(k * Math.PI / 8), hy + step * Math.sin(k * Math.PI / 8))
          if (next.off < it.off) {
            it = next
            more = true
          }
        }
      }
    }
    return it
  })
  return nearest.reduce((a, b) => b.off < a.off ? b : a).put
}
