import type { CroppedLayerPixels } from '../render/webglRuntime'
import assert from 'node:assert/strict'
import test from 'node:test'
import { buildGarmentMesh, delaunay } from './garmentMesh'

/** A w×h layer painted by `paint`: [r, g, b, a] or null for clear. */
function art(w: number, h: number, paint: (x: number, y: number) => readonly number[] | null): CroppedLayerPixels {
  const pixels = new Uint8ClampedArray(w * h * 4)
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const c = paint(x, y)
      if (c) pixels.set(c, (y * w + x) * 4)
    }
  }
  return { pixels, width: w, height: h }
}

const LINE = [40, 30, 40, 255]
const CLOTH = [220, 200, 230, 255]

/** A C-shaped garment with a 3 px dark outline, cut at the layer's bottom edge. */
function cShape(): CroppedLayerPixels {
  const inC = (x: number, y: number) => {
    const d = Math.hypot(x - 100, y - 100)
    return d < 90 && d > 40 && !(x > 100 && Math.abs(y - 100) < 25)
  }
  return art(200, 200, (x, y) => {
    if (!inC(x, y) && !(y >= 150 && x >= 60 && x < 140)) return null
    const nearEdge = [[-3, 0], [3, 0], [0, -3], [0, 3]].some(([dx, dy]) => {
      const xx = x + dx!
      const yy = y + dy!
      if (yy >= 200) return false
      return !(inC(xx, yy) || (yy >= 150 && xx >= 60 && xx < 140))
    })
    return nearEdge ? LINE : CLOTH
  })
}

const RECT = { x: 300, y: 400, w: 400, h: 400 }

test('a garment mesh covers every drawn pixel and keeps off the gaps', () => {
  const image = cShape()
  const mesh = buildGarmentMesh(image, RECT, { cell: 40 })
  assert.ok(mesh)
  assert.equal(mesh.uncovered, 0)
  // Nothing in the hole in the middle, nor in the C's opening.
  for (let t = 0; t < mesh.indices.length; t += 3) {
    const [a, b, c] = [mesh.indices[t]!, mesh.indices[t + 1]!, mesh.indices[t + 2]!]
    const u = (mesh.local[a * 2]! + mesh.local[b * 2]! + mesh.local[c * 2]!) / 3 * 200
    const v = (mesh.local[a * 2 + 1]! + mesh.local[b * 2 + 1]! + mesh.local[c * 2 + 1]!) / 3 * 200
    assert.ok(Math.hypot(u - 100, v - 100) > 34 || v >= 148, `triangle in the hole at ${u}, ${v}`)
    assert.ok(!(u > 130 && Math.abs(v - 100) < 18), `triangle across the opening at ${u}, ${v}`)
  }
})

test('a garment cut at its layer edge has vertices exactly on that edge', () => {
  const mesh = buildGarmentMesh(cShape(), RECT, { cell: 40 })!
  const bottom = RECT.y + RECT.h
  let onEdge = 0
  for (let i = 1; i < mesh.rest.length; i += 2) {
    if (Math.abs(mesh.rest[i]! - bottom) < 0.5) onEdge++
    assert.ok(mesh.rest[i]! <= bottom + 1e-3)
  }
  assert.ok(onEdge >= 2)
})

test('the second ring lies inside the drawn line', () => {
  const mesh = buildGarmentMesh(cShape(), RECT, { cell: 40 })!
  // A 3 px line two px in from the outline ring: the ring is about 2 + 3 + 1 px in.
  assert.ok(mesh.stroke >= 5 && mesh.stroke <= 8, `stroke ${mesh.stroke}`)
  const without = buildGarmentMesh(cShape(), RECT, { cell: 40, strokeRing: false })!
  assert.equal(without.stroke, 0)
  assert.ok(without.rest.length < mesh.rest.length)
})

test('a garment mesh is the same every time it is made', () => {
  const a = buildGarmentMesh(cShape(), RECT, { cell: 40 })!
  const b = buildGarmentMesh(cShape(), RECT, { cell: 40 })!
  assert.deepEqual(a.rest, b.rest)
  assert.deepEqual(a.indices, b.indices)
})

test('an empty layer has no garment mesh', () => {
  assert.equal(buildGarmentMesh(art(10, 10, () => null), RECT, { cell: 40 }), null)
})

test('delaunay triangulates a square lattice into twice as many triangles as cells, none overlapping', () => {
  const xs: number[] = []
  const ys: number[] = []
  for (let y = 0; y <= 4; y++) {
    for (let x = 0; x <= 4; x++) {
      xs.push(x * 10)
      ys.push(y * 10)
    }
  }
  const triangles = delaunay(xs, ys)
  assert.equal(triangles.length / 3, 32)
  let area = 0
  for (let t = 0; t < triangles.length; t += 3) {
    const [a, b, c] = [triangles[t]!, triangles[t + 1]!, triangles[t + 2]!]
    area += Math.abs((xs[b]! - xs[a]!) * (ys[c]! - ys[a]!) - (xs[c]! - xs[a]!) * (ys[b]! - ys[a]!)) / 2
  }
  assert.ok(Math.abs(area - 1600) < 1e-6)
})

/** Two tails of a bow 12 px apart at the top, the gap leaning and opening as it goes down; and the gap's middle. */
const middleAt = (y: number) => 20 + (y - 50) / 14
function tails(): CroppedLayerPixels {
  return art(40, 100, (x, y) => {
    const half = 6 + y / 40
    const left = x >= 4 && x < middleAt(y) - half
    const right = x >= middleAt(y) + half && x < 36
    return y >= 4 && y < 96 && (left || right) ? CLOTH : null
  })
}

test('drawn pixels still left out beside a gap are covered, and nothing is laid across the gap', () => {
  const image = tails()
  const mesh = buildGarmentMesh(image, { x: 0, y: 0, w: 40, h: 100 }, { cell: 42 })!
  assert.equal(mesh.uncovered, 0)
  // Each of them is a square of its own, a drawn pixel exactly.
  let squares = 0
  for (let t = 0; t < mesh.indices.length; t += 3) {
    const at = [0, 1, 2].map(k => mesh.indices[t + k]!).map(i => [mesh.rest[i * 2]!, mesh.rest[i * 2 + 1]!] as const)
    const sides = new Set(at.map(([x, y]) => x < middleAt(y)))
    assert.equal(sides.size, 1, `triangle across the gap: ${JSON.stringify(at)}`)
    const [xs, ys] = [at.map(p => p[0]), at.map(p => p[1])]
    const [x, y] = [Math.min(...xs), Math.min(...ys)]
    const whole = [...xs, ...ys].every(Number.isInteger) && Math.max(...xs) === x + 1 && Math.max(...ys) === y + 1
    if (whole && image.pixels[(y * 40 + x) * 4 + 3]) squares++
  }
  assert.equal(squares, 20)
})

test('parts a pixel thin, parts that touch at a corner and parts at the layer\'s edge are covered whole', () => {
  // Drawings made by a seed, those on which the three rounds of points leave pixels out.
  let seed = 0
  const random = () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 2 ** 32
  const int = (lo: number, hi: number) => lo + Math.floor(random() * (hi - lo + 1))
  const line = (ax: number, ay: number, bx: number, by: number, r: number) => (x: number, y: number) => {
    const [dx, dy] = [bx - ax, by - ay]
    const t = Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1)))
    return Math.hypot(x - ax - t * dx, y - ay - t * dy) <= r
  }
  const kinds: Array<[string, number[], (w: number, h: number) => (x: number, y: number) => boolean]> = [
    ['thin', [83, 206, 338, 387, 486], (w, h) => {
      const lines = Array.from({ length: int(1, 5) }, () => line(int(0, w - 1), int(0, h - 1), int(0, w - 1), int(0, h - 1), 0.5))
      return (x, y) => lines.some(on => on(x, y))
    }],
    ['corner', [24, 28, 40, 43, 63], () => {
      const [side, pick] = [int(1, 12), int(0, 99)]
      return (x, y) => {
        const [i, j] = [Math.floor(x / side), Math.floor(y / side)]
        return (i + j) % 2 === 0 && (i * 7 + j * 13 + pick) % 5 < 3
      }
    }],
    ['edge', [26, 37, 48, 49, 69], (w, h) => {
      const lines = Array.from({ length: int(1, 4) }, () => {
        const [top, r, at] = [random() < 0.5, int(1, 14) / 2, random()]
        const [x, y] = top ? [Math.floor(at * w), 0] : [w - 1, Math.floor(at * h)]
        return line(x, y, x + int(-30, 30), y + int(-30, 30), r)
      })
      return (x, y) => lines.some(on => on(x, y))
    }],
  ]
  for (const [kind, seeds, make] of kinds) {
    for (const from of seeds) {
      seed = from
      const [w, h] = [int(24, 90), int(24, 90)]
      const drawn = make(w, h)
      const scale = 0.5 + random() * 3
      const image = art(w, h, (x, y) => drawn(x, y) ? CLOTH : null)
      const mesh = buildGarmentMesh(image, { x: 0, y: 0, w: w * scale, h: h * scale }, { cell: 25 + random() * 40 })
      assert.equal(mesh?.uncovered, 0, `${kind} ${from}`)
    }
  }
})

test('a drawing with more left out than a mesh has vertices for is given up without laying a square for each pixel', (t) => {
  // Slanted bars over an even-cell mesh far coarser than they are: 80 000 of their pixels are still left out when the
  // points for them have passed the limit. On an 8192 px layer they are millions, more corners than one map holds.
  const image = art(512, 512, (x, y) => (x + y) % 20 < 10 ? CLOTH : null)
  const set = t.mock.method(Map.prototype, 'set')
  const mesh = buildGarmentMesh(image, { x: 0, y: 0, w: 160, h: 160 }, { cell: 40 })
  const kept = set.mock.callCount()
  set.mock.restore()
  assert.equal(mesh, null)
  assert.ok(kept < 20_000, `${kept} entries laid`)
})
