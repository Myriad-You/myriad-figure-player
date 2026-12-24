/**
 * A rest point carried by its mesh: barycentric in the rest triangle that
 * holds it, or, for a point just off the mesh (a root on its top edge), in
 * the triangle it is least outside of.
 */
export function carryRestPoint(rest: Float32Array, indices: Uint16Array, positions: Float32Array, x: number, y: number): { x: number; y: number } {
  let best = { outside: Infinity, a: 0, b: 0, c: 0, u: 0, v: 0 }
  for (let i = 0; i < indices.length; i += 3) {
    const a = indices[i]!; const b = indices[i + 1]!; const c = indices[i + 2]!
    const ax = rest[a * 2]!; const ay = rest[a * 2 + 1]!
    const e0x = rest[b * 2]! - ax; const e0y = rest[b * 2 + 1]! - ay
    const e1x = rest[c * 2]! - ax; const e1y = rest[c * 2 + 1]! - ay
    const d = e0x * e1y - e1x * e0y
    if (Math.abs(d) < 1e-9) continue
    const u = ((x - ax) * e1y - e1x * (y - ay)) / d
    const v = (e0x * (y - ay) - (x - ax) * e0y) / d
    const outside = Math.max(0, -u) + Math.max(0, -v) + Math.max(0, u + v - 1)
    if (outside < best.outside) best = { outside, a, b, c, u, v }
    if (outside === 0) break
  }
  const { a, b, c, u, v } = best
  const w = 1 - u - v
  return {
    x: positions[a * 2]! * w + positions[b * 2]! * u + positions[c * 2]! * v,
    y: positions[a * 2 + 1]! * w + positions[b * 2 + 1]! * u + positions[c * 2 + 1]! * v,
  }
}
