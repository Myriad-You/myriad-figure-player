import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { CroppedLayerPixels } from '../render/webglRuntime'
import assert from 'node:assert/strict'
import test from 'node:test'
import { Anime25DAccessoryGlints, glintEnvelope, glintStarPixels } from './accessoryGlint'
import { findAccessoryGlintSpots, placeInMesh, pointAt } from './accessoryGlintSpots'

const DARK: [number, number, number] = [70, 40, 110]

/** A purple piece filling a w × h crop, with white dabs of `size` pixels at each of `dabs`. */
function piece(w: number, h: number, dabs: Array<[number, number]>, size = 3, paint?: (x: number, y: number) => [number, number, number] | null): CroppedLayerPixels {
  const pixels = new Uint8ClampedArray(w * h * 4)
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      const inDab = dabs.some(([dx, dy]) => x >= dx && x < dx + size && y >= dy && y < dy + size)
      const rgb = inDab ? [250, 250, 252] : (paint?.(x, y) ?? DARK)
      pixels.set([...rgb, 255], (y * w + x) * 4)
    }
  }
  return { pixels, width: w, height: h }
}

const EARWEAR = { role: 'earwear', x: 100, y: 200, w: 80, h: 80 }

test('a small white dab well inside a piece of jewellery is a highlight, placed on the canvas', () => {
  const spots = findAccessoryGlintSpots(EARWEAR, piece(40, 40, [[19, 19]]))
  assert.equal(spots.length, 1)
  const [spot] = spots
  // The crop is drawn at twice its size: the dab's centre (20.5, 20.5) is at 100 + 41, 200 + 41.
  assert.ok(Math.abs(spot!.x - 141) < 1.5, `x ${spot!.x}`)
  assert.ok(Math.abs(spot!.y - 241) < 1.5, `y ${spot!.y}`)
  assert.ok(spot!.radius > 1 && spot!.radius < 6, `radius ${spot!.radius}`)
  assert.ok(spot!.color.every((channel) => channel > 0.9))
  assert.ok(spot!.score > 0)
})

test('only jewellery is looked at', () => {
  const crop = piece(40, 40, [[19, 19]])
  assert.deepEqual(findAccessoryGlintSpots({ ...EARWEAR, role: 'hair' }, crop), [])
  assert.deepEqual(findAccessoryGlintSpots({ ...EARWEAR, role: 'topwear' }, crop), [])
  assert.equal(findAccessoryGlintSpots({ ...EARWEAR, role: 'headwear' }, crop).length, 1)
  assert.equal(findAccessoryGlintSpots({ ...EARWEAR, role: 'neckwear' }, crop).length, 1)
  assert.deepEqual(findAccessoryGlintSpots(EARWEAR, null), [])
})

test('a light rim, a pale streak and a pale patch are not highlights', () => {
  // A white line along the piece's edge.
  assert.deepEqual(findAccessoryGlintSpots(EARWEAR, piece(40, 40, [], 3, (x) => (x < 2 ? [250, 250, 252] : null))), [])
  // A light corner, two pixels wide: small enough, but it fills little of its hull, a bend and not a dab.
  const corner = (x: number, y: number) => (x >= 16 && x < 24 && y >= 16 && y < 24 && (x < 18 || y < 18) ? [250, 250, 252] as [number, number, number] : null)
  assert.deepEqual(findAccessoryGlintSpots(EARWEAR, piece(40, 40, [], 3, corner)), [])
  // The same light as a dab of about as many pixels is one.
  assert.equal(findAccessoryGlintSpots(EARWEAR, piece(40, 40, [[17, 17]], 5)).length, 1)
  // A pale patch far larger than a shine: cloth, not a gem.
  assert.deepEqual(findAccessoryGlintSpots(EARWEAR, piece(40, 40, [[10, 10]], 12)), [])
  // A pale but coloured dab: not white enough.
  assert.deepEqual(findAccessoryGlintSpots(EARWEAR, piece(40, 40, [], 3, (x, y) => (x >= 19 && x < 22 && y >= 19 && y < 22 ? [255, 150, 200] : null))), [])
})

test('two highlights as strong and far apart both count, strongest first; a third does not', () => {
  const spots = findAccessoryGlintSpots(EARWEAR, piece(40, 40, [[8, 8], [28, 28], [8, 28]]))
  assert.equal(spots.length, 2)
  assert.ok(spots[0]!.score >= spots[1]!.score)
})

test('white dots all over a bow are its pattern, not a shine', () => {
  const dots: Array<[number, number]> = []
  for (let y = 6; y < 34; y += 9) { for (let x = 6; x < 34; x += 9) dots.push([x, y])
}
  assert.deepEqual(findAccessoryGlintSpots({ ...EARWEAR, role: 'headwear' }, piece(40, 40, dots)), [])
  assert.equal(findAccessoryGlintSpots({ ...EARWEAR, role: 'headwear' }, piece(40, 40, dots.slice(0, 3))).length, 2)
})

test('a much weaker second highlight is left out', () => {
  const crop = piece(40, 40, [[8, 8]], 4, (x, y) => (x >= 28 && x < 30 && y >= 28 && y < 30 ? [235, 235, 238] : null))
  const spots = findAccessoryGlintSpots(EARWEAR, crop)
  assert.equal(spots.length, 1)
  assert.ok(spots[0]!.x < 140)
})

// A square of two triangles, 0..10 on both axes.
const REST = Float32Array.of(0, 0, 10, 0, 0, 10, 10, 10)
const INDICES = Uint16Array.of(0, 1, 2, 2, 1, 3)

test('a point is held in the mesh by its triangle and carried with it', () => {
  const place = placeInMesh(REST, INDICES, 7, 6)
  assert.ok(place)
  assert.ok(Math.abs(place.weights.reduce((sum, weight) => sum + weight, 0) - 1) < 1e-9)
  const out = { x: 0, y: 0 }
  const at = pointAt(REST, INDICES, place, out)
  assert.ok(Math.abs(at.x - 7) < 1e-6 && Math.abs(at.y - 6) < 1e-6)
  // Moved and stretched: the point goes with the mesh.
  const moved = REST.map((value, index) => (index % 2 === 0 ? value * 2 + 5 : value - 3))
  const carried = pointAt(moved, INDICES, place, out)
  assert.ok(Math.abs(carried.x - 19) < 1e-6 && Math.abs(carried.y - 3) < 1e-6)
})

test('a point just outside the mesh is held by the nearest triangle', () => {
  const place = placeInMesh(REST, INDICES, 10.5, 5)
  assert.ok(place)
  const at = pointAt(REST, INDICES, place, { x: 0, y: 0 })
  assert.ok(Math.abs(at.x - 10.5) < 1e-6 && Math.abs(at.y - 5) < 1e-6)
  assert.equal(placeInMesh(new Float32Array(0), new Uint16Array(0), 1, 1), null)
})

test('a glint rises quickly, holds, and fades as it shrinks', () => {
  assert.deepEqual(glintEnvelope(-0.01), { strength: 0, size: 0 })
  assert.deepEqual(glintEnvelope(10), { strength: 0, size: 0 })
  const samples = Array.from({ length: 46 }, (_, index) => glintEnvelope(index / 100))
  const peak = Math.max(...samples.map((sample) => sample.strength))
  const at = samples.findIndex((sample) => sample.strength === peak)
  assert.ok(at >= 9 && at <= 14, `peak at ${at}`)
  for (let index = 1; index <= at; index += 1) assert.ok(samples[index]!.strength >= samples[index - 1]!.strength)
  for (let index = at + 1; index < samples.length; index += 1) {
    assert.ok(samples[index]!.strength <= samples[index - 1]!.strength)
    assert.ok(samples[index]!.size <= samples[index - 1]!.size)
  }
  assert.ok(samples[44]!.strength < 0.02)
})

test('a glint is of its piece\'s package layer, so what the package says of that layer is said of it', () => {
  const part = Object.assign(gpuLayer('part:0:charm', 'headwear'), { packageName: 'bow' })
  const glints = new Anime25DAccessoryGlints(fakeGl(), {} as WebGLProgram, [part], 100)
  for (let frame = 0; !part.followers && frame < 600; frame += 1) glints.update(frame / 30)
  assert.equal(part.followers?.[0]?.packageName, 'bow')
})

test('the star is premultiplied white, brightest in its middle, with a longer upright ray', () => {
  const size = 64
  const star = glintStarPixels(size)
  const value = (x: number, y: number) => star[(y * size + x) * 4 + 3]!
  for (let index = 0; index < star.length; index += 4) {
    assert.equal(star[index], star[index + 3])
    assert.equal(star[index + 1], star[index + 3])
    assert.equal(star[index + 2], star[index + 3])
  }
  assert.equal(value(32, 32), 255)
  assert.equal(value(0, 0), 0)
  assert.equal(value(63, 0), 0)
  // Three quarters of the way out: the upright ray still shows, the level one has ended, and off the rays is dark.
  assert.ok(value(32, 4) > value(4, 32))
  assert.ok(value(20, 8) < 20)
})

/** A GL that does nothing: every call answers with a fresh object. */
function fakeGl(): WebGL2RenderingContext {
  return new Proxy({}, { get: (_, key) => (typeof key === 'string' && /^[A-Z_0-9]+$/.test(key) ? 0 : () => ({})) }) as unknown as WebGL2RenderingContext
}

function gpuLayer(name: string, role: string, spot = { x: 5, y: 5, radius: 1, color: [1, 1, 1] as const, score: 10 }): Anime25DGpuLayer {
  return {
    source: { name, role, atlas: { x: 0, y: 0, w: 0.1, h: 0.1 } },
    rest: REST.slice(),
    deformed: REST.slice(),
    indices: INDICES,
    vao: {},
    frameOpacity: 1,
    layerTransform: Float32Array.of(1, 0, 0, 0, 1, 0, 0, 0, 1),
    glintSpots: [spot],
  } as unknown as Anime25DGpuLayer
}

/** Runs `seconds` at 30 frames a second, moving the layers by `move(time)`; the glints' starts and the most at once. */
function run(layers: Anime25DGpuLayer[], seconds: number, move: (time: number) => number = () => 0, from = 0) {
  const glints = new Anime25DAccessoryGlints(fakeGl(), {} as WebGLProgram, layers, 100)
  const starts: number[] = []
  let most = 0
  let was = new Set<Anime25DGpuLayer>()
  for (let frame = 0; frame <= seconds * 30; frame += 1) {
    const time = from + frame / 30
    const shift = move(time)
    for (const layer of layers) {
      for (let index = 0; index < REST.length; index += 2) layer.deformed[index] = REST[index]! + shift
    }
    glints.update(time)
    const now = new Set(layers.filter((layer) => (layer.followers?.[0]?.frameOpacity ?? 0) > 0))
    for (const layer of now) {
      if (!was.has(layer)) starts.push(time)
    }
    most = Math.max(most, now.size)
    was = now
  }
  glints.dispose()
  return { starts, most, followersLeft: layers.filter((layer) => layer.followers).length }
}

const FOUR = () => [gpuLayer('earwear-L', 'earwear'), gpuLayer('earwear-R', 'earwear'), gpuLayer('headwear', 'headwear'), gpuLayer('neckwear', 'neckwear')]

test('while she is still, a glint now and then across the figure, not one per piece', () => {
  const { starts, most, followersLeft } = run(FOUR(), 120)
  // One every 6–14 seconds, the first within 3–8.
  assert.ok(starts.length >= 8 && starts.length <= 20, `${starts.length} glints`)
  assert.ok(starts[0]! >= 3 && starts[0]! <= 8.1, `first at ${starts[0]}`)
  for (let index = 1; index < starts.length; index += 1) assert.ok(starts[index]! - starts[index - 1]! >= 5.9)
  assert.equal(most, 1)
  assert.equal(followersLeft, 0)
})

test('an outfit taken in late waits for its first glint as one taken at the start', () => {
  const early = run(FOUR(), 20).starts
  const late = run(FOUR(), 20, undefined, 500).starts.map((time) => time - 500)
  assert.equal(late.length, early.length)
  late.forEach((time, index) => assert.ok(Math.abs(time - early[index]!) < 1e-6))
})

test('a clock set back starts over: the first glint as soon as on a fresh start', () => {
  const layers = FOUR()
  const glints = new Anime25DAccessoryGlints(fakeGl(), {} as WebGLProgram, layers, 100)
  for (let frame = 0; frame <= 30 * 1000; frame += 300) glints.update(frame / 30)
  let first = Number.NaN
  for (let frame = 0; frame <= 30 * 10 && Number.isNaN(first); frame += 1) {
    glints.update(frame / 30)
    if (layers.some((layer) => (layer.followers?.[0]?.frameOpacity ?? 0) > 0)) first = frame / 30
  }
  assert.ok(first >= 3 && first <= 8.1, `first at ${first}`)
})

test('a time that is not a number is passed over', () => {
  const layers = FOUR()
  const glints = new Anime25DAccessoryGlints(fakeGl(), {} as WebGLProgram, layers, 100)
  glints.update(0)
  glints.update(Number.NaN)
  let shown = 0
  for (let frame = 1; frame <= 30 * 20; frame += 1) {
    glints.update(frame / 30)
    if (layers.some((layer) => (layer.followers?.[0]?.frameOpacity ?? 0) > 0)) shown += 1
  }
  assert.ok(shown > 0)
})

test('the same figure glints the same way every time', () => {
  assert.deepEqual(run(FOUR(), 60).starts, run(FOUR(), 60).starts)
})

test('a turn of the head glints soon, but a long turn is no shower', () => {
  // Swinging a face's width back and forth each second from 2 seconds on.
  const swing = (time: number) => (time < 2 ? 0 : 50 * Math.sin((time - 2) * Math.PI))
  const { starts, most } = run(FOUR(), 32, swing)
  const turning = starts.filter((time) => time >= 2)
  assert.ok(turning.length > 0 && turning[0]! < 3, `first while turning at ${turning[0]}`)
  // The burst, then about one every 6 seconds: well under one a second.
  assert.ok(turning.length <= 3 + 30 / 6 + 1, `${turning.length} glints in 30 seconds of turning`)
  assert.ok(most <= 2)
  for (let index = 1; index < starts.length; index += 1) assert.ok(starts[index]! - starts[index - 1]! >= 0.39)
})

test('a hidden piece does not glint, and a piece with another follower is left alone', () => {
  const hidden = FOUR().map((layer) => Object.assign(layer, { frameOpacity: 0 }))
  assert.deepEqual(run(hidden, 30).starts, [])
  const taken = FOUR()
  const other = { frameOpacity: 1 } as never
  for (const layer of taken) layer.followers = [other]
  run(taken, 30)
  for (const layer of taken) assert.deepEqual(layer.followers, [other])
})

test('a piece given another mesh glints where its highlight is on it', () => {
  const layer = gpuLayer('neckwear', 'neckwear')
  const glints = new Anime25DAccessoryGlints(fakeGl(), {} as WebGLProgram, [layer], 100)
  const at = () => {
    const [piece] = (glints as unknown as { pieces: Array<{ spots: Array<{ place: Parameters<typeof pointAt>[2] }> }> }).pieces
    return pointAt(layer.deformed, layer.indices, piece!.spots[0]!.place, { x: 0, y: 0 })
  }
  glints.update(0)
  const { x, y } = at()
  // Nine points for four, and four again.
  const finer = Float32Array.from({ length: 18 }, (_, i) => (i % 2 ? Math.floor(i / 6) : (i >> 1) % 3) * 5)
  const cells = [0, 1, 3, 4].flatMap(v => [v, v + 1, v + 3, v + 3, v + 1, v + 4])
  for (const [rest, indices] of [[finer, Uint16Array.from(cells)], [REST, INDICES]] as const) {
    Object.assign(layer, { rest, indices, deformed: rest.slice() })
    glints.update(0)
    const now = at()
    assert.ok(Math.hypot(now.x - x, now.y - y) < 1e-5, `${now.x} ${now.y}`)
  }
  glints.dispose()
})
