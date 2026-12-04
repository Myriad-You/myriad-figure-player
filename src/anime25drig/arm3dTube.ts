import type { V3 } from './arm3dMath'
import { cross, len, mul, norm, sub } from './arm3dMath'

/**
 * One of the arm's meshes, as it is made: every array its own, of just its length, and never changed once made. The
 * numbers are whole doubles (a place is moved after it is first put, and what is put on the GPU is each rounded
 * once, as sent).
 */
export interface Arm3DMesh {
  pos: Float64Array
  nrm: Float64Array
  uv: Float64Array
  idx: Uint32Array
  /** Hand only: 0 off the fingers, else how far along its finger (knuckle 0, tip 1). */
  along?: Float64Array
  /** Hand only: how much of the rounded fingertip this vertex is (its texture fades there). */
  tip?: Float64Array
  /** Hand only: which finger (thumb 0) or the palm (5). */
  part?: Float64Array
  /** Hand only: how squarely its stretch of finger points at the viewer. */
  face?: Float64Array
  /** Sleeve only: where in `idx` what it gains past a bent elbow starts. */
  gained?: number
  /** Sleeve only: how far round its elbow's rings turn from the upper arm's front to the forearm's (`near` for the next frame). */
  twist?: number
  /** Where its two tubes' triangles start in idx: after a standing figure's shoulder cap. */
  tubes?: number
  /** Sleeve only: where in `idx` the elbow's own pieces start, and each vertex's place in their own texture (`ARM3D_ELBOW_CHART`; 0, 0 off them). */
  elbow?: number
  own?: Float64Array
}

/**
 * Where a mesh is put together: arrays with room to spare, written in place (each vertex and triangle pushed onto
 * plain arrays, a sleeve took about twice as long to make), and `mesh` copies out what was written. One mesh at a
 * time: `begin` starts the next over the last, and no mesh is begun while another is being put together.
 */
export class Arm3DMeshBuilder {
  pos: Float64Array
  nrm: Float64Array
  uv: Float64Array
  idx: Uint32Array
  /** The hand's own, a number a vertex: `along`, `tip`, `part`, `face`. */
  private along: Float64Array
  private tip: Float64Array
  private part: Float64Array
  private face: Float64Array

  /** With room for `room` vertices and six indices to each to begin with; it grows past them. */
  constructor(room = 4096) {
    this.pos = new Float64Array(3 * room)
    this.nrm = new Float64Array(3 * room)
    this.uv = new Float64Array(2 * room)
    this.idx = new Uint32Array(6 * room)
    this.along = new Float64Array(room)
    this.tip = new Float64Array(room)
    this.part = new Float64Array(room)
    this.face = new Float64Array(room)
  }

  /** Vertices so far, indices so far, and vertices given the hand's own numbers so far. */
  n = 0
  indices = 0
  private marked = 0

  begin(): this {
    this.n = 0
    this.indices = 0
    this.marked = 0
    return this
  }

  vertex(x: number, y: number, z: number, nx: number, ny: number, nz: number, u: number, v: number): void {
    const i = this.n
    if (i * 3 + 3 > this.pos.length) this.growVertices()
    const { pos, nrm, uv } = this
    pos[i * 3] = x
    pos[i * 3 + 1] = y
    pos[i * 3 + 2] = z
    nrm[i * 3] = nx
    nrm[i * 3 + 1] = ny
    nrm[i * 3 + 2] = nz
    uv[i * 2] = u
    uv[i * 2 + 1] = v
    this.n = i + 1
  }

  triangle(a: number, b: number, c: number): void {
    const k = this.indices
    if (k + 3 > this.idx.length) this.idx = grown(this.idx, new Uint32Array(this.idx.length * 2))
    const idx = this.idx
    idx[k] = a
    idx[k + 1] = b
    idx[k + 2] = c
    this.indices = k + 3
  }

  /** The two triangles of the quad between a, a + 1 on one ring and b, b + 1 on the next. */
  quad(a: number, b: number): void {
    const k = this.indices
    if (k + 6 > this.idx.length) this.idx = grown(this.idx, new Uint32Array(this.idx.length * 2))
    const idx = this.idx
    idx[k] = a
    idx[k + 1] = b
    idx[k + 2] = a + 1
    idx[k + 3] = a + 1
    idx[k + 4] = b
    idx[k + 5] = b + 1
    this.indices = k + 6
  }

  /** The two triangles of each quad between `rings` + 1 rings of `around` + 1 vertices each, from vertex `base`. */
  strips(base: number, rings: number, around: number): void {
    for (let i = 0; i < rings; i += 1) {
      for (let j = 0; j < around; j += 1) {
        const a = base + i * (around + 1) + j
        this.quad(a, a + around + 1)
      }
    }
  }

  /** The hand's own numbers for its next `count` vertices not yet given them. */
  mark(count: number, along: number, tip: number, part: number, face: number): void {
    const from = this.marked
    if (from + count > this.along.length) this.growVertices(from + count)
    this.along.fill(along, from, from + count)
    this.tip.fill(tip, from, from + count)
    this.part.fill(part, from, from + count)
    this.face.fill(face, from, from + count)
    this.marked = from + count
  }

  /** How many vertices have the hand's own numbers. */
  get markedCount(): number {
    return this.marked
  }

  private growVertices(least = 0): void {
    const room = Math.max(this.along.length * 2, least)
    this.pos = grown(this.pos, new Float64Array(room * 3))
    this.nrm = grown(this.nrm, new Float64Array(room * 3))
    this.uv = grown(this.uv, new Float64Array(room * 2))
    this.along = grown(this.along, new Float64Array(room))
    this.tip = grown(this.tip, new Float64Array(room))
    this.part = grown(this.part, new Float64Array(room))
    this.face = grown(this.face, new Float64Array(room))
  }

  /** What was written, as a mesh of its own arrays; with the hand's own numbers if it is a `hand`. */
  mesh(hand = false): Arm3DMesh {
    const n = this.n
    const made: Arm3DMesh = { pos: this.pos.slice(0, n * 3), nrm: this.nrm.slice(0, n * 3), uv: this.uv.slice(0, n * 2), idx: this.idx.slice(0, this.indices) }
    if (hand) {
      made.along = this.along.slice(0, n)
      made.tip = this.tip.slice(0, n)
      made.part = this.part.slice(0, n)
      made.face = this.face.slice(0, n)
    }
    return made
  }
}

function grown<T extends Float64Array | Uint32Array>(from: T, to: T): T {
  to.set(from)
  return to
}

/** The arm's meshes are each made in one go, one after another: the one place they are put together. */
export const ARM3D_BUILDER = new Arm3DMeshBuilder()

/** A tube through `points`; its v per ring, u round it. A round tip at the end if `closeEnd`, its v by how far round the tip (`tipV`) or the last ring's. */
export function tube(mesh: Arm3DMeshBuilder, points: V3[], radii: number[], vs: number[], around: number, closeEnd = false, tipV?: (turned: number) => number): void {
  const base = mesh.n
  let prevSide: V3 | null = null
  const frame = (d: V3): [V3, V3] => {
    let front = sub([0, 0, 1], mul(d, d[2]))
    if (len(front) < 0.2 && prevSide) front = cross(prevSide, d)
    front = norm(front)
    return [front, norm(cross(d, front))]
  }
  const { cos, sin } = turns(around)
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
      mesh.vertex(at[0] + nx * r, at[1] + ny * r, at[2] + nz * r, nx, ny, nz, j / around, v)
    }
  }
  mesh.strips(base, points.length - 1, around)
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
    const next = mesh.n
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
      // (Its normal made unit length as `norm` makes it.)
      const ox = x * ca + d[0] * sa
      const oy = y * ca + d[1] * sa
      const oz = z * ca + d[2] * sa
      const unit = 1 / (Math.hypot(ox, oy, oz) || 1)
      mesh.vertex(end[0] + (x * rc + d[0] * rs), end[1] + (y * rc + d[1] * rs), end[2] + (z * rc + d[2] * rs), ox * unit, oy * unit, oz * unit, j / around, v)
    }
    for (let j = 0; j < around; j += 1) mesh.quad(ring + j, next + j)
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
