import type { V3 } from './arm3dMath'
import { cross, len, mul, norm, sub } from './arm3dMath'

export interface Arm3DMesh {
  pos: number[]
  nrm: number[]
  uv: number[]
  idx: number[]
  /** Hand only: 0 off the fingers, else how far along its finger (knuckle 0, tip 1). */
  along?: number[]
  /** Hand only: how much of the rounded fingertip this vertex is (its texture fades there). */
  tip?: number[]
  /** Hand only: which finger (thumb 0) or the palm (5). */
  part?: number[]
  /** Hand only: how squarely its stretch of finger points at the viewer. */
  face?: number[]
  /** Sleeve only: where in `idx` what it gains past a bent elbow starts. */
  gained?: number
  /** Sleeve only: how far round its elbow's rings turn from the upper arm's front to the forearm's (`near` for the next frame). */
  twist?: number
  /** Where its two tubes' triangles start in idx: after a standing figure's shoulder cap. */
  tubes?: number
  /** Sleeve only: where in `idx` the elbow's own pieces start, and each vertex's place in their own texture (`ARM3D_ELBOW_CHART`; 0, 0 off them). */
  elbow?: number
  own?: number[]
}

export function emptyMesh(): Arm3DMesh {
  return { pos: [], nrm: [], uv: [], idx: [] }
}

/** A tube through `points`; its v per ring, u round it. A round tip at the end if `closeEnd`, its v by how far round the tip (`tipV`) or the last ring's. */
export function tube(mesh: Arm3DMesh, points: V3[], radii: number[], vs: number[], around: number, closeEnd = false, tipV?: (turned: number) => number): void {
  const base = mesh.pos.length / 3
  let prevSide: V3 | null = null
  const frame = (d: V3): [V3, V3] => {
    let front = sub([0, 0, 1], mul(d, d[2]))
    if (len(front) < 0.2 && prevSide) front = cross(prevSide, d)
    front = norm(front)
    return [front, norm(cross(d, front))]
  }
  const { cos, sin } = turns(around)
  const { pos, nrm, uv } = mesh
  for (let i = 0; i < points.length; i += 1) {
    const d = norm(sub(points[Math.min(points.length - 1, i + 1)], points[Math.max(0, i - 1)]))
    const [front, side] = frame(d)
    prevSide = side
    const at = points[i]
    const r = radii[i]
    const v = vs[i]
    for (let j = 0; j <= around; j += 1) {
      const c = cos[j]
      const s = sin[j]
      const nx = front[0] * c + side[0] * s
      const ny = front[1] * c + side[1] * s
      const nz = front[2] * c + side[2] * s
      pos.push(at[0] + nx * r, at[1] + ny * r, at[2] + nz * r)
      nrm.push(nx, ny, nz)
      uv.push(j / around, v)
    }
  }
  strips(mesh, base, points.length - 1, around)
  if (!closeEnd) return
  // A round tip: rings shrinking along a quarter circle. A flat or pointed end reads as a cut or a claw.
  const end = points[points.length - 1]
  const d = norm(sub(end, points[points.length - 2]))
  const r = radii[radii.length - 1]
  const [front, side] = frame(d)
  let ring = base + (points.length - 1) * (around + 1)
  const CAP = 4
  for (let k = 1; k <= CAP; k += 1) {
    const a = (k / CAP) * Math.PI / 2
    const next = pos.length / 3
    const ca = Math.cos(a)
    const sa = Math.sin(a)
    const rc = r * ca
    const rs = r * sa
    const v = tipV ? tipV(a) : vs[vs.length - 1]
    for (let j = 0; j <= around; j += 1) {
      const c = cos[j]
      const s = sin[j]
      const x = front[0] * c + side[0] * s
      const y = front[1] * c + side[1] * s
      const z = front[2] * c + side[2] * s
      pos.push(end[0] + (x * rc + d[0] * rs), end[1] + (y * rc + d[1] * rs), end[2] + (z * rc + d[2] * rs))
      pushNorm(nrm, x * ca + d[0] * sa, y * ca + d[1] * sa, z * ca + d[2] * sa)
      uv.push(j / around, v)
    }
    for (let j = 0; j < around; j += 1) {
      const a0 = ring + j
      const b0 = next + j
      mesh.idx.push(a0, b0, a0 + 1, a0 + 1, b0, b0 + 1)
    }
    ring = next
  }
}

/** cos and sin of each step round a ring of `around` (and of its first again), as `(j / around) * Math.PI * 2`. */
export const TURNS = new Map<number, { cos: Float64Array; sin: Float64Array }>()

export function turns(around: number): { cos: Float64Array; sin: Float64Array } {
  let t = TURNS.get(around)
  if (!t) {
    t = { cos: new Float64Array(around + 1), sin: new Float64Array(around + 1) }
    for (let j = 0; j <= around; j += 1) {
      const th = (j / around) * Math.PI * 2
      t.cos[j] = Math.cos(th)
      t.sin[j] = Math.sin(th)
    }
    TURNS.set(around, t)
  }
  return t
}

/** (x, y, z) made unit length as `norm` makes it, pushed onto `to`. */
export function pushNorm(to: number[], x: number, y: number, z: number): void {
  const k = 1 / (Math.hypot(x, y, z) || 1)
  to.push(x * k, y * k, z * k)
}

/** The two triangles of each quad between `rings` + 1 rings of `around` + 1 vertices each, from vertex `base`. */
export function strips(m: Arm3DMesh, base: number, rings: number, around: number): void {
  for (let i = 0; i < rings; i += 1) {
    for (let j = 0; j < around; j += 1) {
      const a = base + i * (around + 1) + j
      const b = a + around + 1
      m.idx.push(a, b, a + 1, a + 1, b, b + 1)
    }
  }
}
