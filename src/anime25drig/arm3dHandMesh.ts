import type { V3 } from './arm3dMath'
import type { Arm3DPose, Arm3DShape } from './arm3dMotion'
import type { Arm3DMesh, Arm3DMeshBuilder } from './arm3dTube'
import { add, catmull, cross, dot, HAND_CHAINS, len, mul, norm, smoothstep, sub } from './arm3dMath'
import { ARM3D_BUILDER, tube } from './arm3dTube'

/** A wrist's half-width against the hand's length (wrist to the middle knuckle). */
export const ARM3D_WRIST = 0.24

/**
 * The drawn palm outline in the modelled palm's own terms at the drawn pose. Measured across in lengths of
 * wrist→middle knuckle as drawn, it would come out much too wide where the hand points toward or away from the
 * viewer; so each point goes as far across as puts it where the drawing has it, then turns with the hand.
 */
export function arm3DPalmAsModelled(h: V3[], palm: Array<[number, number]> | null): Array<[number, number]> | null {
  if (!palm) return null
  const u = sub(h[9], h[0])
  const lu = len(u)
  const lu2 = Math.hypot(u[0], u[1])
  const vh = norm(cross(norm(cross(u, sub(h[17], h[5]))), u))
  const sgn = dot(vh, sub(h[17], h[5])) < 0 ? -1 : 1
  let px = -u[1] / Math.max(1e-6, lu2)
  let py = u[0] / Math.max(1e-6, lu2)
  if (px * (h[17][0] - h[5][0]) + py * (h[17][1] - h[5][1]) < 0) {
    px = -px
    py = -py
  }
  const c = sgn * (vh[0] * px + vh[1] * py)
  const along = sgn * (vh[0] * u[0] + vh[1] * u[1]) / Math.max(1e-6, lu2 * lu2)
  if (lu2 < 1e-6 || c < 0.25) return palm
  return palm.map(([a, b]) => {
    const beta = Math.max(-0.75, Math.min(0.75, (b * lu2) / (c * lu)))
    return [a - beta * lu * along, beta]
  })
}

/**
 * One finger as a tube along a smooth curve through its joints, as wide as the drawing has it. `between` (0–1, how far
 * the hand is between gestures) narrows its root into the palm.
 */
function finger(d: Arm3DShape, m: Arm3DMeshBuilder, h: V3[], ci: number, chain: number[], r: number, between: number): void {
  // A finger the drawing hides is as thick as a finger is by rule: measured, it would take in the hand drawn over it.
  const hid = d.hiddenFingers.includes(ci)
  const drawn = hid ? 0 : d.fingers[ci] ?? 0
  const from = chain[0] === 0 ? 1 : 0
  const fr = drawn > r * 0.5 && drawn < r * 1.6 ? drawn : r
  // Measured past believing (a thumb laid on bare skin, its width running on across the chest) it is left out
  // of keyProfile for the rule's width to stand in, not taken back from the measure it was left out of.
  const own = d.keyProfile[ci]
  const prof = hid ? undefined : own ? (own.length >= 2 ? own : undefined) : d.fingerProfile[ci]
  const width = (x: number) => {
    if (!prof || prof.length < 2) return fr * (1.05 - 0.5 * x ** 1.2)
    const k = Math.min(prof.length - 1, Math.max(0, (x - 0.06) / 0.88 * (prof.length - 1)))
    const i = Math.min(prof.length - 2, Math.floor(k))
    return Math.min(r * 1.7, Math.max(r * 0.4, prof[i] + (prof[i + 1] - prof[i]) * (k - i)))
  }
  // Narrowing over the last of the finger into its rounded tip.
  const tipped = (x: number) => width(x) * (1 - 0.4 * Math.min(1, Math.max(0, (x - 0.72) / 0.28)) ** 1.5)
  const pts: V3[] = []
  const radii: number[] = []
  const vs: number[] = []
  const at = (i: number) => h[chain[Math.max(from, Math.min(chain.length - 1, i))]]
  const SUB = 6
  // Rooted a little inside the palm: the knuckles found sit a little out along the fingers. Between gestures, deeper
  // and narrowed into it: the palm passing edge on, the root's open end, wider than the plate is thick, stood past it
  // as a square stub.
  const inner = ci > 0 ? 1 : 0
  if (inner) {
    pts.push(add(h[chain[1]], mul(sub(h[0], h[chain[1]]), 0.15 + 0.2 * between)))
    radii.push(width(0) * (1 - 0.6 * between))
    vs.push(0)
  }
  for (let i = from; i < chain.length - 1; i += 1) {
    for (let s = 0; s < SUB; s += 1) {
      pts.push(catmull(at(i - 1), at(i), at(i + 1), at(i + 2), s / SUB))
      radii.push(tipped((i - from + s / SUB) / (chain.length - 1 - from)))
      vs.push(0)
    }
  }
  // The tip point is the drawn fingertip, the rounded cap within it (past it, a blunt square end).
  const tipR = tipped(1)
  const tip = h[chain[chain.length - 1]]
  const tipDir = norm(sub(tip, pts[pts.length - 1]))
  pts.push(sub(tip, mul(tipDir, Math.min(tipR, len(sub(tip, pts[pts.length - 1])) * 0.8))))
  radii.push(tipR)
  vs.push(0)
  const first = m.n
  tube(m, pts, radii, vs, 14, true)
  const rings = (m.n - first) / 15
  // Ring by ring (15 vertices round each): how far along the finger, and how squarely that stretch faces the viewer.
  for (let i = 0; i < rings; i += 1) {
    const f = Math.max(0, i - inner) / Math.max(1, rings - 1 - inner)
    const tip = Math.min(1, Math.max(0, (f - 0.86) / 0.14))
    const dir = i < pts.length - 1 ? norm(sub(pts[Math.min(pts.length - 1, i + 1)], pts[Math.max(0, i - 1)])) : tipDir
    const face = Math.abs(dir[2])
    m.mark(15, f, tip, ci, face)
  }
}

/** Whether two hands show the same face (palm or back) to the viewer: their knuckle lines turn the same way about the wrist. */
export function arm3DSameFace(a: readonly V3[], b: readonly V3[]): boolean {
  const z = (h: readonly V3[]) => (h[5][0] - h[0][0]) * (h[17][1] - h[0][1]) - (h[5][1] - h[0][1]) * (h[17][0] - h[0][0])
  return z(a) * z(b) > 0
}

/** The knuckles' extent across the palm (least, most), in the palm's own measure (as palmRing lays the outline). */
function knucklesAcross(h: readonly V3[]): [number, number] {
  const u = sub(h[9], h[0])
  let v = mul(norm(cross(norm(cross(u, sub(h[17], h[5]))), u)), len(u))
  if (dot(v, sub(h[17], h[5])) < 0) v = mul(v, -1)
  const uu = dot(u, u)
  const bs = [5, 9, 13, 17].map((j) => dot(sub(h[j], h[0]), v) / uu)
  return [Math.min(...bs), Math.max(...bs)]
}

/**
 * The drawn palm narrowed to the knuckles as `h` has them, where they lie closer together than on `drawn` (the hand
 * the outline was drawn on). Between two gestures, a hand turning from one face to the other draws its knuckle line
 * in to nothing and out again: the drawn palm, full width on it, stood out past the fingers as a flat pale slab.
 * Narrowed less than the knuckles (by the root of it), so the fingers' roots stay on the plate.
 */
function narrowedPalm(h: readonly V3[], palm: Array<[number, number]>, drawn: readonly V3[], amount: number): Array<[number, number]> {
  const [l0, h0] = knucklesAcross(drawn)
  const [l1, h1] = knucklesAcross(h)
  const k = (h1 - l1) / Math.max(1e-6, h0 - l0)
  if (!(k < 0.97) || !(amount > 0)) return palm
  const c0 = (l0 + h0) / 2
  const c1 = (l1 + h1) / 2
  const by = Math.sqrt(k / 0.97)
  // Comes on as the knuckles draw in past 0.97 (and as `amount` does): at once, the move to their middle would jump.
  const g = Math.min(1, (0.97 - k) / 0.1) * Math.min(1, amount)
  return palm.map(([a, b]) => [a, b + (c1 + (b - c0) * by - b) * g])
}

/**
 * The hand: the fingers, and the palm as a thick plate in the drawn palm's shape (`palm`, from
 * arm3DPalmAsModelled), set back a little so a finger is over it wherever the two meet. With `drawn` (the hand the
 * palm was drawn on; given only between gestures), the palm narrowed to the knuckles where they have drawn in, by
 * `amount` (0–1) of that; and by as much, the joins between palm and fingers closed up (held, the drawing worn over
 * the hand hides them; between gestures the bare model shows them).
 */
export function arm3DHandMesh(d: Arm3DShape, p: Arm3DPose, palm: Array<[number, number]> | null, drawn?: readonly V3[], amount = 1): Arm3DMesh {
  const m = ARM3D_BUILDER.begin()
  const h = p.hand
  const size = len(sub(h[9], h[0]))
  const r = size * 0.085
  // How far between gestures (none held or hanging): the drawing worn over the hand hides its joins there.
  const between = drawn ? Math.max(0, Math.min(1, amount)) : 0
  for (const [ci, chain] of HAND_CHAINS.entries()) finger(d, m, h, ci, chain, r, between)
  const thick = 1 + 0.6 * between
  const n = norm(cross(sub(h[5], h[0]), sub(h[17], h[0])))
  let across = norm(cross(n, sub(h[9], h[0])))
  if (dot(across, sub(h[1], h[0])) < 0) across = mul(across, -1)
  const heel = Math.max(0, size * ARM3D_WRIST - r * 0.82)
  let ring = [add(h[0], mul(across, heel)), ...[1, 5, 9, 13, 17].map((i) => h[i]), sub(h[0], mul(across, heel))]
  let rims = ring.map(() => r * 0.82)
  if (palm && palm.length >= 6) ({ ring, rims } = palmRing(h, n, drawn ? narrowedPalm(h, palm, drawn, amount) : palm, r, between))
  const c = mul(ring.reduce((acc, q) => add(acc, q), [0, 0, 0] as V3), 1 / ring.length)
  const palmFrom = m.n
  for (const sgn of [1, -1]) {
    const b = m.n
    // Between gestures thicker, nearer the fingers' roots (its face then about level with the palm's middle, no longer
    // set back): passing edge on, a plate thinner than they are steps at each.
    const off = mul(n, sgn * r * 0.8 * thick)
    const middle = add(c, off)
    const facing = mul(n, sgn)
    m.vertex(middle[0], middle[1], middle[2], facing[0], facing[1], facing[2], 0, 0)
    for (const q of ring) {
      const at = add(q, off)
      const out = norm(add(mul(n, sgn), mul(norm(sub(q, c)), 0.6)))
      m.vertex(at[0], at[1], at[2], out[0], out[1], out[2], 0, 0)
    }
    // Wound so the plate's outer side is its front, as the tubes are: else its outline covers it.
    const want = mul(n, sgn)
    for (let i = 0; i < ring.length; i += 1) {
      const i1 = b + 1 + i
      const i2 = b + 1 + ((i + 1) % ring.length)
      const g = cross(sub(ring[i], c), sub(ring[(i + 1) % ring.length], c))
      if (dot(g, want) < 0) m.triangle(b, i1, i2)
      else m.triangle(b, i2, i1)
    }
  }
  // The palm's edge, joining the two plates: as much thicker as they are apart, else a band between them along the side.
  tube(m, [...ring, ring[0]], [...rims, rims[0]].map((x) => x * thick), Array.from({ length: ring.length + 1 }, () => 0), 12)
  m.mark(m.n - m.markedCount, 0, 0, 5, 0)
  for (let i = palmFrom; i < m.n; i += 1) m.pos[i * 3 + 2] -= r * 1.2
  return m.mesh(true)
}

/**
 * The drawn palm's outline in the palm's plane, taken in by the rim's thickness. Past the knuckle line only
 * as far as its finger still lies in the palm's plane (a finger curled away would leave the plate standing over
 * where it goes), nor out to the side past the outermost knuckles (a pale tab beside the hand). `between` (0–1, between
 * gestures) keeps a little past the line whatever the fingers do.
 */
export function palmRing(h: V3[], n: V3, outline: Array<[number, number]>, r: number, between = 0): { ring: V3[]; rims: number[] } {
  const u = sub(h[9], h[0])
  let v = mul(norm(cross(norm(cross(u, sub(h[17], h[5]))), u)), len(u))
  if (dot(v, sub(h[17], h[5])) < 0) v = mul(v, -1)
  const uu = dot(u, u)
  const kn = [5, 9, 13, 17].map((j) => {
    const k = sub(h[j], h[0])
    const bone = norm(sub(h[j + 1], h[j]))
    return { a: dot(k, u) / uu, b: dot(k, v) / uu, keep: 1 - smoothstep(0.2, 0.7, Math.abs(dot(bone, n))) }
  }).sort((p, q) => p.b - q.b)
  const knAt = (b: number) => {
    if (b <= kn[0].b) return kn[0]
    for (let i = 0; i < kn.length - 1; i += 1) {
      const p = kn[i]
      const q = kn[i + 1]
      if (b <= q.b) {
        const t = (b - p.b) / Math.max(1e-6, q.b - p.b)
        return { a: p.a + (q.a - p.a) * t, b, keep: p.keep + (q.keep - p.keep) * t }
      }
    }
    return kn[kn.length - 1]
  }
  const lo = kn[0]
  const hi = kn[kn.length - 1]
  // Out to the line from the thumb's knuckle to the forefinger's: the drawn palm stops where a thumb lies over it,
  // and the modelled thumb, thinner than drawn, would leave a crack there between itself, the forefinger and the palm.
  const onPlane = (j: number): [number, number] => [dot(sub(h[j], h[0]), u) / uu, dot(sub(h[j], h[0]), v) / uu]
  const [t0, t1] = [onPlane(2), onPlane(5)]
  const ca = outline.reduce((s, q) => s + q[0], 0) / outline.length
  const cb = outline.reduce((s, q) => s + q[1], 0) / outline.length
  const filled = outline.map(([a, b]): [number, number] => {
    // Where the ray from the middle through this point crosses the line, if it does, at s along the ray.
    const da = a - ca
    const db = b - cb
    const ea = t1[0] - t0[0]
    const eb = t1[1] - t0[1]
    const den = da * eb - db * ea
    if (Math.abs(den) < 1e-9) return [a, b]
    const s = ((t0[0] - ca) * eb - (t0[1] - cb) * ea) / den
    const t = ((t0[0] - ca) * db - (t0[1] - cb) * da) / den
    return t >= 0 && t <= 1 && s > 1 ? [ca + da * s, cb + db * s] : [a, b]
  })
  // Past the knuckle line (between the fingers' roots) the rim thin: a full one would round the narrow foot of each
  // gap between fingers into a pale bump.
  const rims = filled.map(([a, b]) => r * 0.82 * (1 - 0.6 * smoothstep(0, 0.08, a - knAt(b).a)))
  const pts = filled.map(([a, b]) => {
    const k = knAt(b)
    const past = a > k.a
    // Between gestures (the drawing off the hand) a little past the knuckle line whatever the fingers do: the web
    // between two roots, else open where splayed fingers curl out of the plane, a hole the gap pass leaves dark.
    const a2 = past ? k.a + Math.max((a - k.a) * k.keep, Math.min(a - k.a, between * 0.9 * r / Math.sqrt(uu))) : a
    const b2 = !past ? b : b > hi.b ? hi.b + (b - hi.b) * hi.keep : b < lo.b ? lo.b + (b - lo.b) * lo.keep : b
    return add(h[0], add(mul(u, a2), mul(v, b2)))
  })
  const mid = mul(pts.reduce((acc, q) => add(acc, q), [0, 0, 0] as V3), 1 / pts.length)
  const ring = pts.map((q, i) => {
    const dq = len(sub(q, mid))
    return add(mid, mul(sub(q, mid), Math.max(0.3, 1 - rims[i] / Math.max(1e-6, dq))))
  })
  return { ring, rims }
}
