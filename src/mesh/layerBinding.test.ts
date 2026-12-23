import type { Anime25DPlaybackLayer } from '../package/types'
import type { CroppedLayerPixels } from '../render/webglRuntime'
import type { Anime25DLayerBindingInput } from './layerGrid'
import assert from 'node:assert/strict'
import test from 'node:test'
import { anime25DLayerGroup } from '../package/anime25dLayerSemantics'
import { buildAnime25DLayerBinding } from './layerBinding'

const face = { x0: 300, y0: 200, x1: 700, y1: 640, cx: 500, cy: 420 }
function layerOf(role: string, overrides: Partial<Anime25DPlaybackLayer> = {}): Anime25DPlaybackLayer {
  return {
    name: role,
    role,
    z: 0,
    depth: 1,
    group: anime25DLayerGroup(role, 'body'),
    x: 200,
    y: 600,
    w: 400,
    h: 400,
    atlas: { x: 0.25, y: 0.5, w: 0.25, h: 0.25 },
    strands: [],
    phys: null,
    fade: null,
    side: null,
    ...overrides,
  }
}
function inputOf(source: Anime25DPlaybackLayer, garmentPixels?: CroppedLayerPixels | null): Anime25DLayerBindingInput {
  return { source, canvasWidth: 1200, face, layerZ: 0, garmentPixels }
}

/** A disc of cloth in the middle of a 200 px square layer, clear round it. */
function disc(): CroppedLayerPixels {
  const pixels = new Uint8ClampedArray(200 * 200 * 4)
  for (let y = 0; y < 200; y++) {
    for (let x = 0; x < 200; x++) {
      if (Math.hypot(x - 100, y - 100) < 70) pixels.set([220, 200, 230, 255], (y * 200 + x) * 4)
    }
  }
  return { pixels, width: 200, height: 200 }
}

test('a garment with its pixels is meshed along what is drawn, its even cells kept for what rides it', () => {
  const source = layerOf('topwear')
  const even = buildAnime25DLayerBinding(inputOf(source))
  const garment = buildAnime25DLayerBinding(inputOf(source, disc()))
  assert.equal(even.hostIndices, undefined)
  assert.ok(garment.hostIndices)
  // The drawn vertices come first, the even cells' after them, as they are without the pixels.
  const drawn = garment.rest.length / 2 - even.rest.length / 2
  assert.ok(drawn > 0)
  assert.deepEqual([...garment.rest.subarray(drawn * 2)], [...even.rest])
  assert.deepEqual([...garment.atlasUvs.subarray(drawn * 2)], [...even.atlasUvs])
  assert.deepEqual([...garment.hostIndices], [...even.indices].map(index => index + drawn))
  // Only the drawn vertices are drawn, and each lies by the disc (canvas: centre 400, 800, radius 140), not in the
  // layer's clear corners; its picture is read where it lies in the layer's cut of the atlas.
  for (const index of garment.indices) {
    assert.ok(index < drawn)
    const x = garment.rest[index * 2]!
    const y = garment.rest[index * 2 + 1]!
    assert.ok(Math.hypot(x - 400, y - 800) < 140 + 12, `${x}, ${y}`)
    assert.ok(Math.abs(garment.atlasUvs[index * 2]! - (0.25 + (x - 200) / 400 * 0.25)) < 1e-6)
    assert.ok(Math.abs(garment.atlasUvs[index * 2 + 1]! - (0.5 + (y - 600) / 400 * 0.25)) < 1e-6)
  }
})

test('what is not a garment, or has lines of its own laid through it, keeps its even cells', () => {
  const even = (input: Anime25DLayerBindingInput) => buildAnime25DLayerBinding(input).hostIndices === undefined
  assert.ok(even(inputOf(layerOf('handwear'), disc())))
  assert.ok(even(inputOf(layerOf('topwear'), null)))
  assert.ok(even({ ...inputOf(layerOf('topwear'), disc()), extraGridX: [300] }))
  assert.ok(even({ ...inputOf(layerOf('topwear'), disc()), extraGridY: [700] }))
  // Nothing drawn: no mesh to make.
  assert.ok(even(inputOf(layerOf('bottomwear'), { pixels: new Uint8ClampedArray(200 * 200 * 4), width: 200, height: 200 })))
  assert.ok(!even(inputOf(layerOf('bottomwear'), disc())))
})

test('a stray end in rear hair does not cut the depth of the long lock beside it short', () => {
  const lock = (x: number, rootY: number, length: number) => ({ x, rootY, tipY: rootY + length })
  const long = [lock(300, 620, 360), lock(400, 610, 380), lock(500, 620, 360)]
  const stray = lock(210, 780, 8)
  /** The most the depth grows from one row of the mesh to the next, in the column nearest `x`. */
  const steepest = (role: string, strands: Anime25DPlaybackLayer['strands'], x: number): number => {
    const { rest, alongStrand } = buildAnime25DLayerBinding(inputOf(layerOf(role, { phys: 'hair', strands })))
    const vertices = Array.from(alongStrand!, (along, i) => ({ x: rest[i * 2]!, y: rest[i * 2 + 1]!, along }))
    const column = vertices.reduce((near, v) => Math.abs(v.x - x) < Math.abs(near - x) ? v.x : near, Infinity)
    const rows = vertices.filter(v => v.x === column).toSorted((a, b) => a.y - b.y)
    return Math.max(...rows.slice(1).map((v, i) => v.along - rows[i]!.along))
  }
  assert.ok(Math.abs(steepest('back-hair', [stray, ...long], 210) - steepest('back-hair', long, 300)) < 0.02)
  // Front hair keeps each strand's own depth, and so does rear hair that is short all over.
  assert.ok(steepest('front-hair', [stray, ...long], 210) > 0.5)
  assert.ok(steepest('back-hair', [stray, lock(400, 780, 12)], 210) > 0.5)
})
