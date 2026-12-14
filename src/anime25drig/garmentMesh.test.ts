import type { CroppedLayerPixels } from './webglRuntime'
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
