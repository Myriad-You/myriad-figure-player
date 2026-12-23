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

test('depth beside a stray end of rear hair runs out over a longer way than the strand is', () => {
  const faceHeight = 400
  const lock = (x: number, rootY: number, length: number) => ({ x, rootY, tipY: rootY + length * faceHeight })
  const long = [lock(300, 620, 0.9), lock(400, 610, 0.95), lock(500, 620, 0.9)]
  /** Depth down the column of the mesh nearest `x`, row by row. */
  const depths = (role: string, strands: Anime25DPlaybackLayer['strands'], x: number): { y: number, along: number }[] => {
    const input = inputOf(layerOf(role, { phys: 'hair', strands }))
    const { rest, alongStrand } = buildAnime25DLayerBinding({ ...input, face: { ...input.face, y0: 0, y1: faceHeight } })
    const vertices = Array.from(alongStrand!, (along, i) => ({ x: rest[i * 2]!, y: rest[i * 2 + 1]!, along }))
    const column = vertices.reduce((near, v) => Math.abs(v.x - x) < Math.abs(near - x) ? v.x : near, Infinity)
    return vertices.filter(v => v.x === column).toSorted((a, b) => a.y - b.y)
  }
  const steepest = (rows: { along: number }[]): number => Math.max(...rows.slice(1).map((v, i) => v.along - rows[i]!.along))
  const at = (rows: { y: number, along: number }[], y: number): number => rows.find(v => v.y >= y)!.along
  const [flat, own] = ['back-hair', 'front-hair'].map(role => depths(role, [lock(210, 780, 0.02), ...long], 210)) as [{ y: number, along: number }[], { y: number, along: number }[]]
  // A few pixels long at the edge: from root to end within a row by its own length, no steeper than short hair now.
  assert.ok(steepest(own) > 0.5)
  assert.ok(steepest(flat) < 0.2, `${steepest(flat)}`)
  // Down to near its root the hair still stays with the head, and it still swings below.
  assert.equal(at(flat, 650), 0)
  assert.ok(at(flat, 860) > 0.2)
  // Between two long locks as well.
  const between = [lock(250, 620, 0.9), lock(330, 780, 0.02), lock(410, 610, 0.95), lock(490, 620, 0.9)]
  assert.ok(steepest(depths('back-hair', between, 330)) < 0.5 * steepest(depths('front-hair', between, 330)))
  // Short of 0.45 face heights only, and the more the shorter it is: no step where that begins.
  const beside = (length: number): number[] => depths('back-hair', [lock(210, 700, length), ...long], 210).map(v => v.along)
  const drawn = (length: number): number[] => depths('front-hair', [lock(210, 700, length), ...long], 210).map(v => v.along)
  const apart = (a: number[], b: number[]): number => Math.max(...a.map((v, i) => Math.abs(v - b[i]!)))
  assert.deepEqual(beside(0.46), drawn(0.46))
  assert.ok(apart(beside(0.44), drawn(0.44)) > 0.005)
  assert.ok(apart(beside(0.44), beside(0.46)) < 0.06)
  // Rear hair that is short all over keeps each strand's own depth.
  const short = [lock(210, 700, 0.02), lock(400, 700, 0.44)]
  assert.deepEqual(depths('back-hair', short, 210), depths('front-hair', short, 210))
})

test('short rear hair between low twin tails still swings, wherever the tails are tied', () => {
  const faceHeight = 400
  const input = inputOf(layerOf('back-hair', { phys: 'hair' }))
  /** Depth at every vertex, with tails tied at `tie` either side of short hair that hangs from 640 to 760. */
  const depth = (tie: number): Float32Array => {
    const strands = [{ x: 220, rootY: tie, tipY: tie + 380 }, { x: 350, rootY: 640, tipY: 760 }, { x: 450, rootY: 640, tipY: 760 }, { x: 580, rootY: tie, tipY: tie + 380 }]
    return buildAnime25DLayerBinding({ ...input, source: { ...input.source, strands }, face: { ...input.face, y0: 0, y1: faceHeight } }).alongStrand!
  }
  const { rest } = buildAnime25DLayerBinding(input)
  const end = Array.from({ length: rest.length / 2 }, (_, i) => i).reduce((near, i) => Math.hypot(rest[i * 2]! - 400, rest[i * 2 + 1]! - 760) < Math.hypot(rest[near * 2]! - 400, rest[near * 2 + 1]! - 760) ? i : near, 0)
  // From tied well above the short hair to tied below all of it: it swings throughout, and no vertex's depth jumps on the way.
  let before = depth(500)
  for (let tie = 502; tie <= 820; tie += 2) {
    const now = depth(tie)
    assert.ok(now[end]! > 0.3, `${tie}: ${now[end]}`)
    now.forEach((along, i) => assert.ok(Math.abs(along - before[i]!) < 0.02, `${tie}: vertex ${i}`))
    before = now
  }
})
