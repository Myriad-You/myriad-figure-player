import type { CroppedLayerPixels } from '../render/webglRuntime'
import { chamfer, resampleClosed, sampleDepth, sampleFromSolid, simplifyClosed, traceLoops } from './garmentOutline'

// A garment's mesh laid along what is drawn, not as even cells over its rectangle: cells cut across a hem, a lapel or
// a ribbon's edge wherever they fall, and the edge bends as a row of straight pieces. Its points: a ring on the
// outline (a little outside it, so no drawn pixel falls outside the mesh), a second ring just inside the outline's
// drawn line where the line can be told (so the line bends as one band rather than being cut across by cells), and
// points on a triangular lattice inside, as far apart as the even cells would be. They are joined by a Delaunay
// triangulation, and a triangle is kept only where it lies on the drawing.
//
// Everything is measured in the layer's own pixels, then laid on its canvas rectangle as the even cells are, so a
// point at the layer's edge lies exactly on its rectangle's edge (the crop edge a bust's garment is cut at).

export interface GarmentMeshRect {
  x: number
  y: number
  w: number
  h: number
}

export interface GarmentMeshOptions {
  /** The interior lattice's spacing, in canvas px: the even cell the layer would otherwise have. */
  cell: number
  /** Spacing of the outline's points, in canvas px. Default half the cell. */
  edge?: number
  /** A pixel at least this opaque (of 255) is drawn. Default 8. */
  alpha?: number
  /** The outline ring lies this many layer px outside the drawn pixels. Default 3. */
  margin?: number
  /** Lay the second ring inside the outline's drawn line. Default true. */
  strokeRing?: boolean
}

export interface GarmentMesh {
  /** Canvas x, y per vertex. */
  rest: Float32Array
  /** u, v per vertex over the layer's rectangle (0..1), as the even cells' local coordinates. */
  local: Float32Array
  indices: Uint16Array
  /** Where the second ring lies, in layer px in from the outline ring (0: none). */
  stroke: number
  /** Drawn pixels no triangle covers (they would not be drawn). */
  uncovered: number
  /** Drawn pixels. */
  drawn: number
}

/** A mesh with more vertices than this is not made (the even cells are used). */
export const GARMENT_MESH_MAX_VERTICES = 6000
const MAX_VERTICES = GARMENT_MESH_MAX_VERTICES
/**
 * The vertices a figure's garments may come to along what is drawn, over what their even cells come to (which
 * validation counts, layerMeshVertexBound): a garment that could pass it takes its even cells alone.
 */
export const GARMENT_MESH_VERTEX_BUDGET = 65535
/** Outline simplification tolerance, layer px. */
const SIMPLIFY = 1.2
/** The drawn line is looked for this far in from the outline, layer px. */
const STROKE_LOOK = 24
/** The second ring lies at most this far in, layer px. */
const MAX_STROKE = 14
/** Left-out drawn pixels get a point among each block of this many px a side. */
const REPAIR_BLOCK = 4

export function buildGarmentMesh(
  image: Readonly<CroppedLayerPixels>,
  rect: Readonly<GarmentMeshRect>,
  options: Readonly<GarmentMeshOptions>,
): GarmentMesh | null {
  const { width: W, height: H, pixels } = image
  if (W < 2 || H < 2 || rect.w <= 0 || rect.h <= 0) return null
  const threshold = options.alpha ?? 8
  const margin = options.margin ?? 3
  // Canvas px per layer px.
  const scale = Math.sqrt((rect.w / W) * (rect.h / H))
  const cell = Math.max(2, options.cell / scale)
  const edge = Math.max(2, (options.edge ?? options.cell / 2) / scale)

  const solid = new Uint8Array(W * H)
  let drawn = 0
  for (let i = 0; i < W * H; i++) {
    if (pixels[i * 4 + 3]! >= threshold) {
      solid[i] = 1
      drawn++
    }
  }
  if (drawn === 0) return null
  const fromSolid = chamfer(solid, W, H, false)
  const mask = new Uint8Array(W * H)
  for (let i = 0; i < W * H; i++) mask[i] = fromSolid[i]! <= margin ? 1 : 0
  const empty = new Uint8Array(W * H)
  for (let i = 0; i < W * H; i++) empty[i] = mask[i] ? 0 : 1
  // Depth inside the mask: to its nearest empty pixel or the layer's edge.
  const depth = chamfer(empty, W, H, true)

  const xs: number[] = []
  const ys: number[] = []
  const loops = traceLoops(mask, W, H)
  let strokeSum = 0
  let strokeCount = 0
  const rings: Array<{ points: Array<[number, number]>, normals: Array<[number, number]> }> = []
  for (const loop of loops) {
    const simplified = simplifyClosed(loop, SIMPLIFY)
    if (simplified.length < 3) continue
    const points = resampleClosed(simplified, edge, Math.max(0.5, margin - SIMPLIFY))
    if (points.length < 3) continue
    const normals = inwardNormals(points, mask, W, H)
    rings.push({ points, normals })
    if (options.strokeRing === false) continue
    for (let i = 0; i < points.length; i++) {
      const run = darkRun(image, solid, points[i]!, normals[i]!, margin)
      if (run !== null) {
        strokeSum += run
        strokeCount++
      }
    }
  }
  // One inset for the layer: its drawn line's usual width, beyond the margin.
  const stroke = options.strokeRing === false || strokeCount === 0
    ? 0
    : Math.min(MAX_STROKE, margin + Math.max(2, strokeSum / strokeCount) + 1)
  for (const { points, normals } of rings) {
    for (let i = 0; i < points.length; i++) {
      const [px, py] = points[i]!
      xs.push(px)
      ys.push(py)
      if (stroke === 0) continue
      const [nx, ny] = normals[i]!
      const qx = px + nx * stroke
      const qy = py + ny * stroke
      // Only where the garment is thick enough for a band either side of its line.
      if (sampleDepth(depth, W, H, qx, qy) >= stroke * 0.8) {
        xs.push(qx)
        ys.push(qy)
      }
    }
  }
  // The inside, on a triangular lattice, kept clear of the rings.
  const rowStep = cell * Math.sqrt(3) / 2
  const clear = stroke + cell * 0.5
  for (let row = 0, y = cell / 2; y < H; row++, y += rowStep) {
    for (let x = row % 2 === 0 ? cell / 2 : cell; x < W; x += cell) {
      if (sampleDepth(depth, W, H, x, y) >= clear) {
        xs.push(x)
        ys.push(y)
      }
    }
  }
  if (xs.length < 3 || xs.length > MAX_VERTICES) return null

  const inside = (x: number, y: number, slack: number) => sampleFromSolid(fromSolid, W, H, x, y) <= margin + slack
  const triangulate = () => {
    const triangles = delaunay(xs, ys)
    const kept: number[] = []
    for (let t = 0; t < triangles.length; t += 3) {
      const a = triangles[t]!
      const b = triangles[t + 1]!
      const c = triangles[t + 2]!
      const area = (xs[b]! - xs[a]!) * (ys[c]! - ys[a]!) - (xs[c]! - xs[a]!) * (ys[b]! - ys[a]!)
      if (Math.abs(area) < 1e-6) continue
      const cx = (xs[a]! + xs[b]! + xs[c]!) / 3
      const cy = (ys[a]! + ys[b]! + ys[c]!) / 3
      if (!inside(cx, cy, 0.5)) continue
      if (!inside((xs[a]! + xs[b]!) / 2, (ys[a]! + ys[b]!) / 2, 1.5)) continue
      if (!inside((xs[b]! + xs[c]!) / 2, (ys[b]! + ys[c]!) / 2, 1.5)) continue
      if (!inside((xs[c]! + xs[a]!) / 2, (ys[c]! + ys[a]!) / 2, 1.5)) continue
      // Wound as the even cells' triangles are.
      if (area > 0) kept.push(a, b, c)
      else kept.push(a, c, b)
    }
    return kept
  }
  let kept = triangulate()
  let covered = coverage(W, H, xs, ys, kept)
  // Drawn pixels left out (a thin part the filter dropped a triangle across): a point among each few of them, and
  // the points joined again.
  for (let pass = 0; pass < 3; pass++) {
    const before = xs.length
    for (let by = 0; by < H; by += REPAIR_BLOCK) {
      for (let bx = 0; bx < W; bx += REPAIR_BLOCK) {
        let found = -1
        for (let y = by; y < Math.min(H, by + REPAIR_BLOCK) && found < 0; y++) {
          for (let x = bx; x < Math.min(W, bx + REPAIR_BLOCK); x++) {
            const i = y * W + x
            if (solid[i] && !covered[i]) {
              found = i
              break
            }
          }
        }
        if (found >= 0) {
          xs.push((found % W) + 0.5)
          ys.push(Math.floor(found / W) + 0.5)
        }
      }
    }
    if (xs.length === before || xs.length > MAX_VERTICES) break
    kept = triangulate()
    covered = coverage(W, H, xs, ys, kept)
  }
  // Pixels those points still leave out: along a narrow gap a point set on one pixel can leave the next to a triangle
  // that lies across the gap, which is dropped. Each is laid as a square of its own after the rest, two triangles over
  // its four corners (one corner's vertex for all the squares that meet there). So every drawn pixel is covered,
  // nothing is laid across a gap, and what was joined before stays as it is. No more of them than a mesh may have
  // vertices for, and none when the points before have passed that already: a large drawing may leave millions out.
  if (xs.length > MAX_VERTICES) return null
  const corners = new Map<number, number>()
  const corner = (x: number, y: number) => {
    const key = y * (W + 1) + x
    const seen = corners.get(key)
    if (seen !== undefined) return seen
    corners.set(key, xs.length)
    xs.push(x)
    ys.push(y)
    return xs.length - 1
  }
  for (let i = 0; i < W * H; i++) {
    if (!solid[i] || covered[i]) continue
    const x = i % W
    const y = Math.floor(i / W)
    const [a, b, c, d] = [corner(x, y), corner(x + 1, y), corner(x + 1, y + 1), corner(x, y + 1)]
    kept.push(a, b, c, a, c, d)
    if (xs.length > MAX_VERTICES) return null
  }
  if (corners.size > 0) covered = coverage(W, H, xs, ys, kept)
  if (kept.length === 0) return null
  let uncovered = 0
  for (let i = 0; i < W * H; i++) { if (solid[i] && !covered[i]) uncovered++
}

  // Drop points no triangle uses.
  const remap = new Int32Array(xs.length).fill(-1)
  let count = 0
  for (const index of kept) {
    if (remap[index] === -1) remap[index] = count++
  }
  const rest = new Float32Array(count * 2)
  const local = new Float32Array(count * 2)
  for (let i = 0; i < xs.length; i++) {
    const j = remap[i]!
    if (j < 0) continue
    const u = xs[i]! / W
    const v = ys[i]! / H
    local[j * 2] = u
    local[j * 2 + 1] = v
    rest[j * 2] = rect.x + u * rect.w
    rest[j * 2 + 1] = rect.y + v * rect.h
  }
  const indices = Uint16Array.from(kept, index => remap[index]!)
  return { rest, local, indices, stroke, uncovered, drawn }
}

/** Each point's unit normal pointing into the mask. */
function inwardNormals(points: ReadonlyArray<[number, number]>, mask: Uint8Array, W: number, H: number): Array<[number, number]> {
  const n = points.length
  const at = (x: number, y: number) => {
    const px = Math.floor(x)
    const py = Math.floor(y)
    return px >= 0 && py >= 0 && px < W && py < H && mask[py * W + px] === 1
  }
  return points.map((_, i) => {
    const [ax, ay] = points[(i - 1 + n) % n]!
    const [cx, cy] = points[(i + 1) % n]!
    let tx = cx - ax
    let ty = cy - ay
    const length = Math.hypot(tx, ty) || 1
    tx /= length
    ty /= length
    let nx = -ty
    let ny = tx
    const [px, py] = points[i]!
    // Whichever side the mask is on, a couple of px off the outline.
    let votes = 0
    for (const step of [1.5, 3, 5]) votes += (at(px + nx * step, py + ny * step) ? 1 : 0) - (at(px - nx * step, py - ny * step) ? 1 : 0)
    if (votes < 0) {
      nx = -nx
      ny = -ny
    }
    return [nx, ny] as [number, number]
  })
}

/**
 * How wide the drawn line is at an outline point: walking in, the run of drawn pixels much darker than the fill
 * beyond them. Null where no such run is found (a garment drawn without a dark line there, or too thin to tell).
 */
function darkRun(
  image: Readonly<CroppedLayerPixels>,
  solid: Uint8Array,
  [px, py]: [number, number],
  [nx, ny]: [number, number],
  margin: number,
): number | null {
  const { width: W, height: H, pixels } = image
  const lum: number[] = []
  for (let t = 0; t <= STROKE_LOOK; t++) {
    const x = Math.floor(px + nx * (margin + t))
    const y = Math.floor(py + ny * (margin + t))
    if (x < 0 || y < 0 || x >= W || y >= H || !solid[y * W + x]) {
      lum.push(Number.NaN)
      continue
    }
    const i = (y * W + x) * 4
    lum.push(0.299 * pixels[i]! + 0.587 * pixels[i + 1]! + 0.114 * pixels[i + 2]!)
  }
  const tail = lum.slice(STROKE_LOOK - 6).filter(Number.isFinite)
  if (tail.length < 3) return null
  const fill = tail.toSorted((a, b) => a - b)[tail.length >> 1]!
  let start = -1
  for (let t = 0; t < lum.length; t++) {
    if (!Number.isFinite(lum[t]!)) continue
    if (lum[t]! < fill * 0.65) {
      start = t
      break
    }
    if (t > 6) return null
  }
  if (start < 0) return null
  let end = start
  while (end + 1 < lum.length && Number.isFinite(lum[end + 1]!) && lum[end + 1]! < fill * 0.65) end++
  const run = end - start + 1
  return run >= 1 && run <= MAX_STROKE ? start + run : null
}

/**
 * Delaunay triangulation (Bowyer–Watson), deterministic: points are nudged by a fixed sub-pixel pattern so that
 * lattice points on one circle do not tie. Triangles as index triples.
 */
export function delaunay(xs: readonly number[], ys: readonly number[]): number[] {
  const n = xs.length
  const px = new Float64Array(n + 3)
  const py = new Float64Array(n + 3)
  let minX = Infinity
  let minY = Infinity
  let maxX = -Infinity
  let maxY = -Infinity
  for (let i = 0; i < n; i++) {
    // A fixed nudge per point, 1e-4 px at most.
    const h = Math.imul(i + 1, 2654435761) >>> 0
    px[i] = xs[i]! + ((h & 0xFFFF) / 0xFFFF - 0.5) * 2e-4
    py[i] = ys[i]! + ((h >>> 16) / 0xFFFF - 0.5) * 2e-4
    minX = Math.min(minX, px[i]!)
    minY = Math.min(minY, py[i]!)
    maxX = Math.max(maxX, px[i]!)
    maxY = Math.max(maxY, py[i]!)
  }
  const span = Math.max(maxX - minX, maxY - minY, 1)
  const midX = (minX + maxX) / 2
  const midY = (minY + maxY) / 2
  px[n] = midX - 20 * span
  py[n] = midY - span
  px[n + 1] = midX
  py[n + 1] = midY + 20 * span
  px[n + 2] = midX + 20 * span
  py[n + 2] = midY - span

  let ta: number[] = [n]
  let tb: number[] = [n + 1]
  let tc: number[] = [n + 2]
  let ccx: number[] = []
  let ccy: number[] = []
  let cr2: number[] = []
  const circle = (a: number, b: number, c: number) => {
    const ax = px[a]!
    const ay = py[a]!
    const bx = px[b]!
    const by = py[b]!
    const cx = px[c]!
    const cy = py[c]!
    const d = 2 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by))
    if (Math.abs(d) < 1e-18) return [midX, midY, Infinity] as const
    const a2 = ax * ax + ay * ay
    const b2 = bx * bx + by * by
    const c2 = cx * cx + cy * cy
    const ux = (a2 * (by - cy) + b2 * (cy - ay) + c2 * (ay - by)) / d
    const uy = (a2 * (cx - bx) + b2 * (ax - cx) + c2 * (bx - ax)) / d
    return [ux, uy, (ax - ux) ** 2 + (ay - uy) ** 2] as const
  }
  {
    const [x, y, r] = circle(n, n + 1, n + 2)
    ccx = [x]
    ccy = [y]
    cr2 = [r]
  }
  // Insert in a spread order (by a fixed shuffle), which keeps the bad cavity small.
  const order = Array.from({ length: n }, (_, i) => i)
  for (let i = n - 1; i > 0; i--) {
    const j = (Math.imul(i + 7, 2246822519) >>> 0) % (i + 1)
    const t = order[i]!
    order[i] = order[j]!
    order[j] = t
  }
  for (const p of order) {
    const x = px[p]!
    const y = py[p]!
    const edges = new Map<string, [number, number, number]>()
    const keepA: number[] = []
    const keepB: number[] = []
    const keepC: number[] = []
    const keepX: number[] = []
    const keepY: number[] = []
    const keepR: number[] = []
    for (let t = 0; t < ta.length; t++) {
      const dx = x - ccx[t]!
      const dy = y - ccy[t]!
      if (dx * dx + dy * dy < cr2[t]!) {
        for (const [u, v] of [[ta[t]!, tb[t]!], [tb[t]!, tc[t]!], [tc[t]!, ta[t]!]] as const) {
          const k = u < v ? `${u},${v}` : `${v},${u}`
          const seen = edges.get(k)
          if (seen) seen[2]++
          else edges.set(k, [u, v, 1])
        }
      } else {
        keepA.push(ta[t]!)
        keepB.push(tb[t]!)
        keepC.push(tc[t]!)
        keepX.push(ccx[t]!)
        keepY.push(ccy[t]!)
        keepR.push(cr2[t]!)
      }
    }
    for (const [u, v, times] of edges.values()) {
      if (times !== 1) continue
      const [cxn, cyn, r] = circle(u, v, p)
      keepA.push(u)
      keepB.push(v)
      keepC.push(p)
      keepX.push(cxn)
      keepY.push(cyn)
      keepR.push(r)
    }
    ta = keepA
    tb = keepB
    tc = keepC
    ccx = keepX
    ccy = keepY
    cr2 = keepR
  }
  const out: number[] = []
  for (let t = 0; t < ta.length; t++) {
    if (ta[t]! >= n || tb[t]! >= n || tc[t]! >= n) continue
    out.push(ta[t]!, tb[t]!, tc[t]!)
  }
  return out
}

/** Which pixels' centres some triangle covers. */
function coverage(W: number, H: number, xs: readonly number[], ys: readonly number[], triangles: readonly number[]): Uint8Array {
  const covered = new Uint8Array(W * H)
  for (let t = 0; t < triangles.length; t += 3) {
    const a = triangles[t]!
    const b = triangles[t + 1]!
    const c = triangles[t + 2]!
    const x0 = Math.max(0, Math.floor(Math.min(xs[a]!, xs[b]!, xs[c]!) - 0.5))
    const x1 = Math.min(W - 1, Math.ceil(Math.max(xs[a]!, xs[b]!, xs[c]!)))
    const y0 = Math.max(0, Math.floor(Math.min(ys[a]!, ys[b]!, ys[c]!) - 0.5))
    const y1 = Math.min(H - 1, Math.ceil(Math.max(ys[a]!, ys[b]!, ys[c]!)))
    const det = (ys[b]! - ys[c]!) * (xs[a]! - xs[c]!) + (xs[c]! - xs[b]!) * (ys[a]! - ys[c]!)
    if (Math.abs(det) < 1e-12) continue
    for (let y = y0; y <= y1; y++) {
      for (let x = x0; x <= x1; x++) {
        const cx = x + 0.5
        const cy = y + 0.5
        const u = ((ys[b]! - ys[c]!) * (cx - xs[c]!) + (xs[c]! - xs[b]!) * (cy - ys[c]!)) / det
        const v = ((ys[c]! - ys[a]!) * (cx - xs[c]!) + (xs[a]! - xs[c]!) * (cy - ys[c]!)) / det
        if (u >= -1e-6 && v >= -1e-6 && 1 - u - v >= -1e-6) covered[y * W + x] = 1
      }
    }
  }
  return covered
}
