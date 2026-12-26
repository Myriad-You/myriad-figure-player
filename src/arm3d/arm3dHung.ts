import type { V3 } from './arm3dMath'
import { smoothstep } from './arm3dMath'

/** An arm's bones on the canvas: shoulder, elbow, wrist. */
export interface Arm3DBones {
  s: V3
  e: V3
  w: V3
}

/** How the bone from `a` to `b` is carried to where that runs from `c` to `d`: (cos, sin, x, y), a point there (cos·x − sin·y + x, sin·x + cos·y + y). */
export function arm3DBoneCarry(a: ArrayLike<number>, b: ArrayLike<number>, c: ArrayLike<number>, d: ArrayLike<number>): [number, number, number, number] {
  const ux = b[0] - a[0]
  const uy = b[1] - a[1]
  const vx = d[0] - c[0]
  const vy = d[1] - c[1]
  const n = ux * ux + uy * uy || 1
  const cos = (ux * vx + uy * vy) / n
  const sin = (ux * vy - uy * vx) / n
  return [cos, sin, c[0] - a[0] * cos + a[1] * sin, c[1] - a[0] * sin - a[1] * cos]
}

/**
 * A point (x, y) beside the bone from `a` to `b` where that runs from `c` to `d`: as far along it for its length, and as
 * far off it as before. (`arm3DBoneCarry` makes a longer bone's arm wider too: her body lifted, the picture's sleeve
 * would come out past the modelled one, which only lengthens.)
 */
export function arm3DBoneBorne(a: ArrayLike<number>, b: ArrayLike<number>, c: ArrayLike<number>, d: ArrayLike<number>, x: number, y: number): [number, number] {
  const ux = b[0] - a[0]
  const uy = b[1] - a[1]
  const vx = d[0] - c[0]
  const vy = d[1] - c[1]
  const px = x - a[0]
  const py = y - a[1]
  const along = (px * ux + py * uy) / (ux * ux + uy * uy || 1)
  const off = (ux * py - uy * px) / (Math.sqrt((ux * ux + uy * uy) * (vx * vx + vy * vy)) || 1)
  return [c[0] + vx * along - vy * off, c[1] + vy * along + vx * off]
}

/**
 * Which side of the elbow's middle a point of the canvas lies: `n·p + c` over 0 on the upper arm's (s to e), under on the
 * forearm's (e to w), as [nx, ny, c]. Of an arm folded onto itself, neither.
 */
export function arm3DUpperSide({ s, e, w }: Arm3DBones): [number, number, number] {
  const u = Math.hypot(s[0] - e[0], s[1] - e[1]) || 1
  const f = Math.hypot(w[0] - e[0], w[1] - e[1]) || 1
  const x = (s[0] - e[0]) / u - (w[0] - e[0]) / f
  const y = (s[1] - e[1]) / u - (w[1] - e[1]) / f
  const n = Math.hypot(x, y)
  if (n < 0.01) return [0, 0, 0]
  return [x / n, y / n, -(x * e[0] + y * e[1]) / n]
}

/**
 * A bust gesture's picture of the body keeps the portrait's hanging sleeve, under the modelled one: here with that arm
 * as it hangs now (`now`, on the canvas), from where the portrait hung it (`was`). Left where it was drawn, it would
 * stand beside the arm as a second sleeve whenever she leans or the arm swings. The shoulder stays the body's, whose
 * sleeve goes on from it. `share`, how much of the way (the arm hanging, 1; raised, 0: there it lies as drawn);
 * `placed`, where the figure draws a point of the layer this frame. Says whether any point went elsewhere than it was.
 */
export function arm3DHungSleeve(rest: ArrayLike<number>, to: Float32Array, was: Arm3DBones, now: Arm3DBones, share: number, placed: (x: number, y: number) => readonly [number, number]): boolean {
  const ux = was.e[0] - was.s[0]
  const uy = was.e[1] - was.s[1]
  const n = ux * ux + uy * uy || 1
  let moved = false
  for (let i = 0; i < rest.length; i += 2) {
    const x = rest[i]
    const y = rest[i + 1]
    const along = ((x - was.s[0]) * ux + (y - was.s[1]) * uy) / n
    const k = share * smoothstep(0, 0.25, along)
    let px = x
    let py = y
    if (k > 0) {
      const low = smoothstep(0.85, 1.15, along)
      const [ax, ay] = arm3DBoneBorne(was.s, was.e, now.s, now.e, x, y)
      const [bx, by] = arm3DBoneBorne(was.e, was.w, now.e, now.w, x, y)
      const tx = ax + (bx - ax) * low
      const ty = ay + (by - ay) * low
      // Back through what the figure does to it (a small turn, near a shift): each step leaves a twentieth of the error.
      px = tx
      py = ty
      for (let step = 0; step < 5; step += 1) {
        const at = placed(px, py)
        px += tx - at[0]
        py += ty - at[1]
      }
    }
    const hx = Math.fround(x + (px - x) * k)
    const hy = Math.fround(y + (py - y) * k)
    moved ||= hx !== to[i] || hy !== to[i + 1]
    to[i] = hx
    to[i + 1] = hy
  }
  return moved
}
