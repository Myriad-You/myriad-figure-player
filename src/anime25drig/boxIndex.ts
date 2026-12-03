/**
 * Boxes (x0, y0, x1, y1 each, in `bounds`) filed by where they lie, so the boxes that may hold a point are found
 * without testing every one. A uniform grid of buckets over `extent`: each box is filed in every bucket its box,
 * widened by `widen` and one bucket more, overlaps (clamped to the grid, so a box reaching past it is filed at the
 * edge). A point in the extent gets its bucket's boxes, in ascending order, a superset of those that hold it; a
 * point outside gets null, to test them all. What it leaves out is only what a test of the box would.
 */
export interface BoxIndex {
  candidates: (x: number, y: number) => Int32Array | null
}

export function indexBoxes(
  bounds: Float64Array,
  extent: readonly [number, number, number, number],
  columns: number,
  widen: (x0: number, y0: number, x1: number, y1: number) => number,
): BoxIndex {
  const [ex0, ey0, ex1, ey1] = extent
  const count = bounds.length / 4
  const cellW = (ex1 - ex0) / columns
  const cellH = (ey1 - ey0) / columns
  if (!(cellW > 0 && cellH > 0) || !Number.isFinite(cellW) || !Number.isFinite(cellH)) return { candidates: () => null }
  const column = (x: number) => Math.max(0, Math.min(columns - 1, Math.floor((x - ex0) / cellW)))
  const row = (y: number) => Math.max(0, Math.min(columns - 1, Math.floor((y - ey0) / cellH)))
  const filed: number[][] = Array.from({ length: columns * columns }, () => [])
  for (let k = 0; k < count; k++) {
    const b = k * 4
    const slack = widen(bounds[b], bounds[b + 1], bounds[b + 2], bounds[b + 3])
    // A box with no place (NaN) fails no test of it: it is in every bucket.
    if ([bounds[b], bounds[b + 1], bounds[b + 2], bounds[b + 3], slack].some(Number.isNaN)) {
      for (const list of filed) list.push(k)
      continue
    }
    const c0 = Math.max(0, column(bounds[b] - slack) - 1)
    const c1 = Math.min(columns - 1, column(bounds[b + 2] + slack) + 1)
    const r0 = Math.max(0, row(bounds[b + 1] - slack) - 1)
    const r1 = Math.min(columns - 1, row(bounds[b + 3] + slack) + 1)
    for (let r = r0; r <= r1; r++) {
      for (let c = c0; c <= c1; c++) filed[r * columns + c].push(k)
    }
  }
  const buckets = filed.map(list => Int32Array.from(list))
  return {
    candidates: (x, y) => (x >= ex0 && x < ex1 && y >= ey0 && y < ey1 ? buckets[row(y) * columns + column(x)] : null),
  }
}
