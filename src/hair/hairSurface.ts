const MIN_SECONDARY_AREA_RATIO = 0.2
// Allow painted locks some give, but not elastic-strip elongation. This is an
// art-directed 2D tolerance relative to the current projected pose, not a
// physical hair material constant or a limit on overall movement.
const MAX_SECONDARY_EDGE_RATIO = 1.25
// Shared vertices can re-compress a neighbour corrected earlier in the pass.
// Dense long-hair meshes need more propagation than a single strand; safe
// surfaces still exit on the first pass without changing their amplitude.
const MAX_PROJECTION_PASSES = 32
// Turned-over cells meet at their corners, so opening one can turn a neighbour; what a few passes leave, the
// projection takes.
const MAX_OPENING_PASSES = 12

/** Local shape constraints applied after the hair's own motion; not a second physics clock. */
export interface HairSurface {
  base: Float32Array
  candidate: Float32Array
  mobility: Float32Array
  indices: Uint16Array
  edges: Uint16Array
  maxEdgeLengths: Float32Array
  /** The vertices between, where the hair is drawn in finer cells than it swings by (`swingCells`): none otherwise. */
  between: HairBetween | null
}

/** Drawn vertices the swing is not worked out at, and the triangle of ones it is, that each lies in. */
export interface HairBetween {
  /** Per vertex of the layer, whether it is one of these. */
  is: Uint8Array
  vertices: Uint16Array
  /** Three of the surface's vertices each. */
  corners: Uint16Array
  /** How much of each corner's swing it takes, in parts of `cells`. */
  parts: Uint8Array
  cells: number
}

/**
 * The cells hair swings by, in a grid of `cols` by `rows` that draws each as `cells` by `cells`: their triangles, on the
 * grid's own vertices, and what lies between. A swung cell's two triangles are split as those drawn in it are, so that
 * hair which only swings is drawn as it would be with no more than these.
 */
export function hairSwingCells(cols: number, rows: number, cells: number): { indices: Uint16Array; between: HairBetween } {
  const across = cols + 1
  const indices: number[] = []
  for (let row = 0; row < rows; row += cells) {
    for (let col = 0; col < cols; col += cells) {
      const a = row * across + col
      const c = a + cells * across
      indices.push(a, a + cells, c, a + cells, c + cells, c)
    }
  }
  const is = new Uint8Array(across * (rows + 1))
  const vertices: number[] = []
  const corners: number[] = []
  const parts: number[] = []
  for (let row = 0; row <= rows; row++) {
    for (let col = 0; col <= cols; col++) {
      if (row % cells === 0 && col % cells === 0) continue
      const left = Math.min(col - col % cells, cols - cells)
      const top = Math.min(row - row % cells, rows - cells)
      const u = col - left
      const v = row - top
      const a = top * across + left
      const b = a + cells
      const c = a + cells * across
      is[row * across + col] = 1
      vertices.push(row * across + col)
      if (u + v <= cells) {
        corners.push(a, b, c)
        parts.push(cells - u - v, u, v)
      } else {
        corners.push(b, c + cells, c)
        parts.push(cells - v, u + v - cells, cells - u)
      }
    }
  }
  return {
    indices: Uint16Array.from(indices),
    between: { is, vertices: Uint16Array.from(vertices), corners: Uint16Array.from(corners), parts: Uint8Array.from(parts), cells },
  }
}

/** Carries what lies between the surface's vertices by how far those about it swung, from where it is this frame. */
export function carryHairBetween({ base, candidate, between }: HairSurface): void {
  if (!between) return
  const { vertices, corners, parts, cells } = between
  for (let n = 0; n < vertices.length; n++) {
    const at = vertices[n] * 2
    const a = corners[n * 3] * 2
    const b = corners[n * 3 + 1] * 2
    const c = corners[n * 3 + 2] * 2
    for (let k = 0; k < 2; k++) {
      const swing = (candidate[a + k] - base[a + k]) * parts[n * 3] +
        (candidate[b + k] - base[b + k]) * parts[n * 3 + 1] +
        (candidate[c + k] - base[c + k]) * parts[n * 3 + 2]
      candidate[at + k] = base[at + k] + swing / cells
    }
  }
}

export function bindHairSurface(
  rest: Float32Array,
  indices: Uint16Array,
  along: Float32Array,
  pins: Float32Array | null,
  between: HairBetween | null = null,
): HairSurface {
  const edges: number[] = []
  const seen = new Set<number>()
  for (let t = 0; t < indices.length; t += 3) {
    for (let k = 0; k < 3; k++) {
      const a = Math.min(indices[t + k], indices[t + (k + 1) % 3])
      const b = Math.max(indices[t + k], indices[t + (k + 1) % 3])
      const key = a * 65536 + b
      if (a === b || seen.has(key)) continue
      seen.add(key)
      edges.push(a, b)
    }
  }
  return {
    base: rest.slice(),
    candidate: rest.slice(),
    mobility: along.map((v, i) => v * (1 - (pins?.[i] ?? 0))),
    indices,
    edges: new Uint16Array(edges),
    maxEdgeLengths: new Float32Array(edges.length / 2),
    between,
  }
}

/**
 * Weighted position projection: Müller et al., doi:10.1016/j.jvcir.2007.01.005.
 * Only secondary-motion compression/overstretch is corrected. The reference is THIS frame's
 * head-projected surface, not the neutral drawing. Roots with zero mobility stay put.
 */
export function constrainHairSurface(surface: HairSurface): void {
  const { base, candidate: p, mobility: w, indices, edges, maxEdgeLengths } = surface
  for (let e = 0; e < edges.length; e += 2) {
    const a = edges[e] * 2; const b = edges[e + 1] * 2
    maxEdgeLengths[e / 2] = Math.hypot(base[b] - base[a], base[b + 1] - base[a + 1]) * MAX_SECONDARY_EDGE_RATIO
  }
  openTurnedCells(surface)
  // Length projection can re-compress neighbouring triangles. In strongly
  // tangled inputs finish with orientation-only relaxation: preserving topology
  // takes priority over the soft 2D stretch tolerance. Ordinary poses exit early.
  for (let pass = 0; pass < MAX_PROJECTION_PASSES * 2; pass++) {
    let corrected = false
    const edgeCount = pass < MAX_PROJECTION_PASSES ? edges.length : 0
    for (let n = 0; n < edgeCount; n += 2) {
      const e = pass % 2 ? edges.length - 2 - n : n
      const a = edges[e] * 2; const b = edges[e + 1] * 2
      const dx = p[b] - p[a]; const dy = p[b + 1] - p[a + 1]
      const squared = dx * dx + dy * dy
      const maximum = maxEdgeLengths[e / 2]
      const wa = w[a / 2]; const wb = w[b / 2]
      if (maximum < 1e-6 || squared <= maximum * maximum * 1.00002 || wa + wb <= 1e-12) continue
      const length = Math.sqrt(squared)
      const scale = (length - maximum) / (length * (wa + wb))
      p[a] += dx * scale * wa
      p[a + 1] += dy * scale * wa
      p[b] -= dx * scale * wb
      p[b + 1] -= dy * scale * wb
      corrected = true
    }
    // Fixed alternating order avoids a persistent left/right propagation bias.
    for (let n = 0; n < indices.length; n += 3) {
      const t = pass % 2 ? indices.length - 3 - n : n
      const a = indices[t] * 2
      const b = indices[t + 1] * 2
      const c = indices[t + 2] * 2
      const reference = area(base, a, b, c)
      if (reference <= 1e-6) continue
      const deficit = reference * MIN_SECONDARY_AREA_RATIO - area(p, a, b, c)
      if (deficit <= reference * 1e-5) continue
      const ax = p[b + 1] - p[c + 1]
      const ay = p[c] - p[b]
      const bx = p[c + 1] - p[a + 1]
      const by = p[a] - p[c]
      const cx = p[a + 1] - p[b + 1]
      const cy = p[b] - p[a]
      const wa = w[a / 2]
      const wb = w[b / 2]
      const wc = w[c / 2]
      const denominator = wa * (ax * ax + ay * ay) + wb * (bx * bx + by * by) + wc * (cx * cx + cy * cy)
      if (denominator <= 1e-12) continue
      const lambda = deficit / denominator
      p[a] += lambda * wa * ax
      p[a + 1] += lambda * wa * ay
      p[b] += lambda * wb * bx
      p[b + 1] += lambda * wb * by
      p[c] += lambda * wc * cx
      p[c + 1] += lambda * wc * cy
      corrected = true
    }
    if (!corrected) break
  }
}

/**
 * A fast swing can carry a row of cells past one another, inside out. There are two ways to turn such a cell back, and
 * the projection above took one or the other on a hair's difference: a lock's end jumped for a single frame. So a cell
 * that is inside out first has its corners' swing drawn together, about where they swing between them, just as far as it
 * takes to lie flat. How far follows from how far it has turned, continuously but for one case, and a cell that is not
 * inside out is left as it is.
 *
 * The one case: a cell swung wholly the other way across, and just then flattened to nothing along as well. A hair
 * before that it is inside out, and drawn back to where it first lay flat, well short of its full swing; a hair past it
 * both ways are reversed, it is the right side out again, turned half round, and is left there. Its corners still jump
 * between the two.
 */
function openTurnedCells({ base, candidate: p, mobility: w, indices }: HairSurface): void {
  for (let pass = 0; pass < MAX_OPENING_PASSES; pass++) {
    let opened = false
    for (let n = 0; n < indices.length; n += 3) {
      const t = pass % 2 ? indices.length - 3 - n : n
      const a = indices[t] * 2
      const b = indices[t + 1] * 2
      const c = indices[t + 2] * 2
      const reference = area(base, a, b, c)
      if (reference <= 1e-6 || area(p, a, b, c) >= reference * -1e-5) continue
      const ax = p[a] - base[a]
      const ay = p[a + 1] - base[a + 1]
      const bx = p[b] - base[b]
      const by = p[b + 1] - base[b + 1]
      const cx = p[c] - base[c]
      const cy = p[c + 1] - base[c + 1]
      // The less a corner may move, the more the others come to it.
      const wa = 1 / Math.max(w[a / 2], 1e-6)
      const wb = 1 / Math.max(w[b / 2], 1e-6)
      const wc = 1 / Math.max(w[c / 2], 1e-6)
      const mx = (ax * wa + bx * wb + cx * wc) / (wa + wb + wc)
      const my = (ay * wa + by * wb + cy * wc) / (wa + wb + wc)
      // Its area with a share s of the swing between its corners is reference + linear s + square s^2: s at the first 0.
      const square = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
      const linear = area(p, a, b, c) - reference - square
      const share = 2 * reference / (Math.sqrt(Math.max(0, linear * linear - 4 * square * reference)) - linear)
      if (w[a / 2] > 0) {
        p[a] = base[a] + mx + share * (ax - mx)
        p[a + 1] = base[a + 1] + my + share * (ay - my)
      }
      if (w[b / 2] > 0) {
        p[b] = base[b] + mx + share * (bx - mx)
        p[b + 1] = base[b + 1] + my + share * (by - my)
      }
      if (w[c / 2] > 0) {
        p[c] = base[c] + mx + share * (cx - mx)
        p[c + 1] = base[c + 1] + my + share * (cy - my)
      }
      opened = true
    }
    if (!opened) break
  }
}

function area(p: Float32Array, a: number, b: number, c: number): number {
  return (p[b] - p[a]) * (p[c + 1] - p[a + 1]) - (p[b + 1] - p[a + 1]) * (p[c] - p[a])
}
