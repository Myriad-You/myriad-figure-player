// A drawing's outline, for meshing a garment along it (garmentMesh.ts): how far each pixel is from the drawing, the
// loops round it, and those loops as a few points evenly spaced. Everything is in the layer's own pixels.

/** A turn sharper than this (radians) keeps its point on the outline. */
const CORNER = 0.6

/**
 * Distance (px, 8-neighbour chamfer) from each pixel's centre to the nearest pixel marked in `seed`. With `edgeSeeds`
 * the layer's own edge counts as marked too (half a pixel past the outermost centres).
 */
export function chamfer(seed: Uint8Array, W: number, H: number, edgeSeeds: boolean): Float32Array {
  const INF = 1e9
  const d = new Float32Array(W * H)
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      const i = y * W + x
      d[i] = seed[i] ? 0 : edgeSeeds ? Math.min(x + 0.5, y + 0.5, W - x - 0.5, H - y - 0.5) : INF
    }
  }
  const D = Math.SQRT2
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      const i = y * W + x
      let v = d[i]!
      if (x > 0) v = Math.min(v, d[i - 1]! + 1)
      if (y > 0) {
        v = Math.min(v, d[i - W]! + 1)
        if (x > 0) v = Math.min(v, d[i - W - 1]! + D)
        if (x < W - 1) v = Math.min(v, d[i - W + 1]! + D)
      }
      d[i] = v
    }
  }
  for (let y = H - 1; y >= 0; y--) {
    for (let x = W - 1; x >= 0; x--) {
      const i = y * W + x
      let v = d[i]!
      if (x < W - 1) v = Math.min(v, d[i + 1]! + 1)
      if (y < H - 1) {
        v = Math.min(v, d[i + W]! + 1)
        if (x < W - 1) v = Math.min(v, d[i + W + 1]! + D)
        if (x > 0) v = Math.min(v, d[i + W - 1]! + D)
      }
      d[i] = v
    }
  }
  return d
}

export function sampleDepth(depth: Float32Array, W: number, H: number, x: number, y: number): number {
  const px = Math.floor(x)
  const py = Math.floor(y)
  if (px < 0 || py < 0 || px >= W || py >= H) return 0
  return depth[py * W + px]!
}

export function sampleFromSolid(fromSolid: Float32Array, W: number, H: number, x: number, y: number): number {
  // A point on the layer's edge (the crop edge) is read from the pixel inside it.
  const px = Math.min(W - 1, Math.max(0, Math.floor(x)))
  const py = Math.min(H - 1, Math.max(0, Math.floor(y)))
  if (x < -0.01 || y < -0.01 || x > W + 0.01 || y > H + 0.01) return Infinity
  return fromSolid[py * W + px]!
}

/**
 * The mask's outlines as closed loops of pixel corners: each pixel side between the mask and what is not is an edge,
 * walked so the mask is on one side; outlines and holes alike.
 */
export function traceLoops(mask: Uint8Array, W: number, H: number): Array<Array<[number, number]>> {
  const at = (x: number, y: number) => x >= 0 && y >= 0 && x < W && y < H && mask[y * W + x] === 1
  const key = (x: number, y: number) => y * (W + 1) + x
  // Each corner has at most two edges leaving it.
  const outA = new Int32Array((W + 1) * (H + 1)).fill(-1)
  const outB = new Int32Array((W + 1) * (H + 1)).fill(-1)
  const ends: number[] = []
  const starts: number[] = []
  const add = (x0: number, y0: number, x1: number, y1: number) => {
    const e = starts.length
    const k = key(x0, y0)
    starts.push(k)
    ends.push(key(x1, y1))
    if (outA[k] === -1) outA[k] = e
    else outB[k] = e
  }
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      if (!at(x, y)) continue
      if (!at(x, y - 1)) add(x + 1, y, x, y)
      if (!at(x - 1, y)) add(x, y, x, y + 1)
      if (!at(x, y + 1)) add(x, y + 1, x + 1, y + 1)
      if (!at(x + 1, y)) add(x + 1, y + 1, x + 1, y)
    }
  }
  const used = new Uint8Array(starts.length)
  const loops: Array<Array<[number, number]>> = []
  for (let first = 0; first < starts.length; first++) {
    if (used[first]) continue
    const loop: Array<[number, number]> = []
    let e = first
    while (!used[e]) {
      used[e] = 1
      const k = starts[e]!
      loop.push([k % (W + 1), Math.floor(k / (W + 1))])
      const next = ends[e]!
      const a = outA[next]!
      const b = outB[next]!
      e = a !== -1 && !used[a] ? a : b !== -1 && !used[b] ? b : first
    }
    if (loop.length >= 4) loops.push(loop)
  }
  return loops
}

/** Douglas–Peucker on a closed loop. */
export function simplifyClosed(loop: ReadonlyArray<[number, number]>, tolerance: number): Array<[number, number]> {
  const n = loop.length
  if (n < 4) return loop.slice()
  let far = 0
  let best = -1
  for (let i = 1; i < n; i++) {
    const d = (loop[i]![0] - loop[0]![0]) ** 2 + (loop[i]![1] - loop[0]![1]) ** 2
    if (d > best) {
      best = d
      far = i
    }
  }
  const keep = new Uint8Array(n)
  keep[0] = 1
  keep[far] = 1
  const stack: Array<[number, number]> = [[0, far], [far, n]]
  while (stack.length > 0) {
    const [s, e] = stack.pop()!
    const [ax, ay] = loop[s]!
    const [bx, by] = loop[e % n]!
    const dx = bx - ax
    const dy = by - ay
    const length = Math.hypot(dx, dy)
    let worst = -1
    let index = -1
    for (let i = s + 1; i < e; i++) {
      const [px, py] = loop[i]!
      const d = length < 1e-9 ? Math.hypot(px - ax, py - ay) : Math.abs(dx * (ay - py) - dy * (ax - px)) / length
      if (d > worst) {
        worst = d
        index = i
      }
    }
    if (index >= 0 && worst > tolerance) {
      keep[index] = 1
      stack.push([s, index], [index, e])
    }
  }
  return loop.filter((_, i) => keep[i] === 1)
}

/**
 * Points along a closed polyline: its corners, and between them points no further apart than `spacing`, and closer
 * where the polyline bends away from the straight line between two of them by more than `tolerance`.
 */
export function resampleClosed(polyline: ReadonlyArray<[number, number]>, spacing: number, tolerance = Infinity): Array<[number, number]> {
  const n = polyline.length
  // Arc length at each vertex, so a turn is measured over a stretch of outline (half the spacing either way), not
  // between the near neighbours a pixel staircase leaves.
  const at = new Float64Array(n + 1)
  for (let i = 1; i <= n; i++) at[i] = at[i - 1]! + Math.hypot(polyline[i % n]![0] - polyline[i - 1]![0], polyline[i % n]![1] - polyline[i - 1]![1])
  const total = at[n]!
  if (total <= 0) return []
  const wrap = (s: number) => ((s % total) + total) % total
  const indexAt = (s: number) => {
    let lo = 0
    let hi = n
    while (hi - lo > 1) {
      const mid = (lo + hi) >> 1
      if (at[mid]! <= s) lo = mid
      else hi = mid
    }
    return lo
  }
  const pointAt = (s: number): [number, number] => {
    s = wrap(s)
    const lo = indexAt(s)
    const [ax, ay] = polyline[lo]!
    const [bx, by] = polyline[(lo + 1) % n]!
    const t = (s - at[lo]!) / Math.max(1e-9, at[lo + 1]! - at[lo]!)
    return [ax + (bx - ax) * t, ay + (by - ay) * t]
  }
  const reach = Math.min(spacing / 2, total / 6)
  const turns = Array.from({ length: n }, (_, i) => {
    const [ax, ay] = pointAt(at[i]! - reach)
    const [bx, by] = polyline[i]!
    const [cx, cy] = pointAt(at[i]! + reach)
    const a = Math.atan2(by - ay, bx - ax)
    const b = Math.atan2(cy - by, cx - bx)
    let turn = Math.abs(b - a)
    if (turn > Math.PI) turn = 2 * Math.PI - turn
    return turn
  })
  // A corner: sharp at that scale, and the sharpest within that stretch.
  const corners: number[] = []
  for (let i = 0; i < n; i++) {
    if (turns[i]! <= CORNER) continue
    let sharpest = true
    for (let j = 0; j < n && sharpest; j++) {
      if (j === i) continue
      const gap = Math.min(Math.abs(at[j]! - at[i]!), total - Math.abs(at[j]! - at[i]!))
      if (gap <= reach && (turns[j]! > turns[i]! || (turns[j]! === turns[i]! && j < i))) sharpest = false
    }
    if (sharpest) corners.push(i)
  }
  if (corners.length === 0) corners.push(0)
  // How far the polyline strays from the chord between arc positions s0 < s1 (unwrapped).
  const stray = (s0: number, s1: number) => {
    const [ax, ay] = pointAt(s0)
    const [bx, by] = pointAt(s1)
    const dx = bx - ax
    const dy = by - ay
    const length = Math.hypot(dx, dy)
    let worst = 0
    for (let k = 0; k < n; k++) {
      // Each vertex once, at its arc position in [s0, s1).
      let s = at[k]!
      while (s < s0) s += total
      if (s >= s1) continue
      const [px, py] = polyline[k]!
      const d = length < 1e-9 ? Math.hypot(px - ax, py - ay) : Math.abs(dx * (ay - py) - dy * (ax - px)) / length
      worst = Math.max(worst, d)
    }
    return worst
  }
  const positions: number[] = []
  const refine = (s0: number, s1: number, depth: number) => {
    if (depth < 12 && s1 - s0 > 2 && stray(s0, s1) > tolerance) {
      const mid = (s0 + s1) / 2
      refine(s0, mid, depth + 1)
      positions.push(mid)
      refine(mid, s1, depth + 1)
    }
  }
  for (let c = 0; c < corners.length; c++) {
    const from = at[corners[c]!]!
    let to = at[corners[(c + 1) % corners.length]!]!
    if (to <= from) to += total
    const pieces = Math.max(1, Math.round((to - from) / spacing))
    for (let k = 0; k < pieces; k++) {
      const s0 = from + ((to - from) * k) / pieces
      const s1 = from + ((to - from) * (k + 1)) / pieces
      positions.push(s0)
      refine(s0, s1, 0)
    }
  }
  return positions.map(s => wrap(s) === at[indexAt(wrap(s))]! ? polyline[indexAt(wrap(s))]!.slice() as [number, number] : pointAt(s))
}
