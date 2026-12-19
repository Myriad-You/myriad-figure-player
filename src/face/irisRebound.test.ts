import assert from 'node:assert/strict'
import test from 'node:test'
import { resolveLayerGrid } from '../mesh/layerGrid'
import { IDENTITY_DRIVER } from '../motion/driver'
import {
  ANIME25D_DEFORMATION_EYE,
  captureAnime25DDeformationChanges,
  createAnime25DDeformationChangeState,
} from '../stage/deformationDependencies'
import { Anime25DIrisRebound } from './irisRebound'
import { bindAnime25DEyeFeature, deformAnime25DEyeFeaturePoint, isAnime25DIrisHighlight, resolveAnime25DEyeFeature } from './layerDeformation'

/** A blink: closed in 0.08 s, held, open again by 0.58 s. */
function blink(t: number) {
  return t < 0.08 ? 1 - t / 0.08 : t < 0.42 ? 0 : t < 0.58 ? (t - 0.42) / 0.16 : 1
}

test('a still eye is a still iris', () => {
  const iris = new Anime25DIrisRebound()
  for (let i = 0; i < 120; i++) {
    iris.step(1 / 60, 1, 0, 0.2, -0.1, false)
    assert.deepEqual([iris.x, iris.y], [1, 1])
  }
})

test('a reopening lid swells the iris and bounces it a few times, softly, before it settles still', () => {
  for (const fps of [30, 60, 144]) {
    const iris = new Anime25DIrisRebound()
    let swelled = 0
    let turns = 0
    let last = 0
    for (let i = 0; i <= fps * 2; i++) {
      const t = i / fps
      iris.step(1 / fps, blink(t), 0, 0, 0, false)
      assert.ok(Math.abs(iris.x - 1) < 0.12 && Math.abs(iris.y - 1) < 0.12, `${fps} fps ${iris.x} ${iris.y}`)
      assert.ok(iris.swell > -0.3 && iris.swell < 0.4)
      if (t > 0.58 && t < 1.4) {
        swelled = Math.max(swelled, iris.y - 1)
        // Swelling and shrinking together, not one way at the other's cost.
        assert.ok((iris.x - 1) * (iris.y - 1) >= -1e-9)
        if (iris.swell * last < 0) turns += 1
        if (iris.swell !== 0) last = iris.swell
      }
    }
    assert.ok(swelled > 0.02, `${fps} fps swell ${swelled}`)
    assert.ok(turns >= 2, `${fps} fps bounces ${turns}`)
    assert.deepEqual([iris.x, iris.y, iris.swell], [1, 1, 0])
  }
})

test('eyes going wide swell the iris further than a blink does, its middle most', () => {
  const most = (wide: (t: number) => number, lid: (t: number) => number) => {
    const iris = new Anime25DIrisRebound()
    let y = 0
    let swell = 0
    for (let i = 0; i <= 120; i++) {
      iris.step(1 / 60, lid(i / 60), wide(i / 60), 0, 0, false)
      if (i / 60 > 0.58) {
        y = Math.max(y, iris.y - 1)
        swell = Math.max(swell, iris.swell)
      }
    }
    return { y, swell }
  }
  const surprised = most(t => Math.min(1, Math.max(0, (t - 0.6) / 0.15)), () => 1)
  const blinked = most(() => 0, blink)
  assert.ok(surprised.y > blinked.y, `${surprised.y} vs ${blinked.y}`)
  // Letting go of wide eyes is no jolt: under half a blink's swell.
  const relaxed = most(t => Math.min(1, Math.max(0, 1 - (t - 0.6) / 0.15)), () => 1)
  assert.ok(relaxed.y < blinked.y / 2, `${relaxed.y} vs ${blinked.y}`)
})

test('a darting gaze wobbles the iris too, and effects that redraw the eye hold it still', () => {
  const iris = new Anime25DIrisRebound()
  let most = 0
  for (let i = 0; i < 60; i++) {
    const s = Math.min(1, i / 6)
    iris.step(1 / 60, 1, 0, 0.6 * s * s * (3 - 2 * s), 0, false)
    most = Math.max(most, Math.abs(iris.x - 1))
  }
  assert.ok(most > 0.005, `gaze wobble ${most}`)
  const held = new Anime25DIrisRebound()
  for (let i = 0; i < 60; i++) {
    held.step(1 / 60, blink(i / 60), Math.sin(i * 0.3), Math.sin(i), 0, true)
    assert.deepEqual([held.x, held.y, held.swell], [1, 1, 0])
  }
})

test('only ordinary iris geometry rebounds and cache sees both activation and reset', () => {
  const expression = { ...IDENTITY_DRIVER }
  const base = {
    side: 'L' as const,
    eye: { x0: 0, x1: 20, y0: 0, y1: 20, icx: 10, icy: 10, closeY: 10 },
    centerX: 10,
    centerY: 10,
    faceScale: 1,
    expression,
  }
  for (const kind of [
    'eye-open-iris',
    'eye-open-lid',
    'eye-close',
    'eyebrow',
  ] as const) {
    const normal = { x: 15, y: 15 }
    const rebound = { ...normal }
    deformAnime25DEyeFeaturePoint(normal, { ...base, kind })
    deformAnime25DEyeFeaturePoint(
      rebound,
      { ...base, kind },
      { x: 1.04, y: 0.98 },
    )
    if (kind === 'eye-open-iris') assert.notDeepEqual(rebound, normal)
    else assert.deepEqual(rebound, normal)
  }
  const state = createAnime25DDeformationChangeState()
  const capture = (x: number) =>
    captureAnime25DDeformationChanges(
      state,
      expression,
      {} as never,
      0,
      0,
      null,
      { x, y: 1 },
    )
  capture(1)
  assert.ok(capture(1.04) & ANIME25D_DEFORMATION_EYE)
  assert.ok(capture(1) & ANIME25D_DEFORMATION_EYE)
  assert.equal(capture(1) & ANIME25D_DEFORMATION_EYE, 0)
  const swelling = (swell: number) =>
    captureAnime25DDeformationChanges(state, expression, {} as never, 0, 0, null, { x: 1, y: 1, swell })
  assert.ok(swelling(0.1) & ANIME25D_DEFORMATION_EYE)
  assert.ok(swelling(0) & ANIME25D_DEFORMATION_EYE)
  assert.equal(swelling(0) & ANIME25D_DEFORMATION_EYE, 0)
})

test('the pupil swells more than the rim, the rim stays, and the iris never folds', () => {
  const eye = { x0: 0, x1: 60, y0: 0, y1: 40, icx: 30, icy: 20, closeY: 20 }
  const input = bindAnime25DEyeFeature(
    { fade: 'eyeOpen', role: 'irides', side: 'L', x: 10, y: 0, w: 40, h: 40 },
    eye,
    1,
    { ...IDENTITY_DRIVER },
  )!
  assert.deepEqual([input.irisRadiusX, input.irisRadiusY], [20, 20])
  const moved = (x: number, swell: number) => {
    const point = { x, y: 20 }
    deformAnime25DEyeFeaturePoint(point, input, { x: 1, y: 1, swell })
    return point.x - 30
  }
  for (const swell of [-0.3, -0.1, 0.15, 0.4, 2]) {
    let previous = -Infinity
    for (let d = 0; d <= 22; d += 0.5) {
      const now = moved(30 + d, swell)
      assert.ok(now > previous, `swell ${swell} folds at ${d}`)
      previous = now
    }
    assert.equal(moved(50, swell), 20)
  }
  assert.ok(moved(33, 0.3) / 3 > moved(45, 0.3) / 15)
  assert.ok(moved(33, 0.3) > 3 && moved(33, -0.2) < 3)
  // Only the iris has a radius to swell over.
  const lid = bindAnime25DEyeFeature({ fade: 'eyeOpen', role: 'eyewhite', side: 'L', x: 0, y: 0, w: 60, h: 40 }, eye, 1, { ...IDENTITY_DRIVER })!
  assert.equal(lid.irisRadiusX, undefined)
})

test('an iris is meshed finely enough to swell as a curve, and a mis-cut one is still bounded', () => {
  const face = { x0: 300, y0: 200, x1: 700, y1: 640, cx: 500, cy: 420 }
  const layer = (role: string, w: number, h: number) => ({
    name: role, role, z: 0, depth: 1, group: 'head' as const, x: 450, y: 400, w, h,
    atlas: { x: 0, y: 0, w: 1, h: 1 }, strands: [], phys: null, fade: 'eyeOpen' as const, side: 'L' as const,
  })
  const iris = resolveLayerGrid({ source: layer('irides', 70, 70), canvasWidth: 1088, face, layerZ: 0 }, false)
  assert.ok(iris.extensions.includes('iris-mesh-density'))
  // A 70 px iris on a 400 px face: cells of about 4 px, not 14.
  assert.ok(iris.baseCols >= 15 && iris.baseRows >= 15, `${iris.baseCols}×${iris.baseRows}`)
  const huge = resolveLayerGrid({ source: layer('irides', 4000, 4000), canvasWidth: 1088, face, layerZ: 0 }, false)
  assert.deepEqual([huge.baseCols, huge.baseRows], [32, 32])
  const white = resolveLayerGrid({ source: layer('eyewhite', 70, 70), canvasWidth: 1088, face, layerZ: 0 }, false)
  assert.ok(!white.extensions.includes('iris-mesh-density'))
})

test('a lifted highlight is known by its name, and an iris or an unnamed layer is not', () => {
  const kind = (role: string, name?: string) => resolveAnime25DEyeFeature({ fade: 'eyeOpen', role, name }, true)
  assert.equal(kind('irides', 'irides-highlight-L'), 'eye-open-highlight')
  assert.equal(kind('irides', 'Irides Highlight-R'), 'eye-open-highlight')
  assert.equal(kind('irides', 'irides-L'), 'eye-open-iris')
  assert.equal(kind('irides'), 'eye-open-iris')
  assert.equal(kind('eyewhite', 'irides-highlight-L'), 'eye-open-lid')
  assert.ok(!isAnime25DIrisHighlight({ role: 'iris-silly', name: 'irides-highlight-L' }))
})

test('the highlight rides up and glints as the iris swells, unstretched by its middle, and settles with it', () => {
  const iris = new Anime25DIrisRebound()
  let rise = 0
  let glint = 1
  for (let i = 0; i <= 120; i++) {
    iris.step(1 / 60, 1, Math.min(1, Math.max(0, (i / 60 - 0.2) / 0.15)), 0, 0, false)
    rise = Math.min(rise, iris.highlightY)
    glint = Math.max(glint, iris.highlightScale)
    assert.ok(iris.highlightScale > 0.8 && iris.highlightScale < 1.25, `${iris.highlightScale}`)
  }
  assert.ok(rise < -0.02 && rise > -0.15, `rise ${rise}`)
  assert.ok(glint > 1.05, `glint ${glint}`)
  for (let i = 0; i < 120; i++) iris.step(1 / 60, 1, 1, 0, 0, false)
  assert.deepEqual([iris.highlightX, iris.highlightY, iris.highlightScale], [0, 0, 1])

  const eye = { x0: 0, x1: 60, y0: 0, y1: 40, icx: 30, icy: 20, closeY: 20 }
  const bind = (name: string, x: number, y: number, w: number, h: number) =>
    bindAnime25DEyeFeature({ fade: 'eyeOpen', role: 'irides', side: 'L', name, x, y, w, h }, eye, 1, { ...IDENTITY_DRIVER })!
  const highlight = bind('irides-highlight-L', 24, 6, 8, 8)
  const frame = { x: 1, y: 1, swell: 0.3, highlightX: 0, highlightY: -0.1, highlightScale: 1.2 }
  const moved = (x: number, y: number) => {
    const point = { x, y }
    deformAnime25DEyeFeaturePoint(point, highlight, frame)
    return point
  }
  // Scaled about its own centre and lifted a tenth of the eye's half width; the pupil's swell leaves it whole.
  assert.deepEqual(moved(28, 10), { x: 28, y: 7 })
  const corner = moved(24, 6)
  assert.ok(Math.abs(corner.x - 23.2) < 1e-9 && Math.abs(corner.y - 2.2) < 1e-9, JSON.stringify(corner))
  // A shut eye shows none of it.
  const shut = bindAnime25DEyeFeature({ fade: 'eyeOpen', role: 'irides', side: 'L', name: 'irides-highlight-L', x: 24, y: 6, w: 8, h: 8 }, eye, 1, { ...IDENTITY_DRIVER, lidL: 0.3 })!
  const point = { x: 28, y: 10 }
  const still = { x: 28, y: 10 }
  deformAnime25DEyeFeaturePoint(point, shut, frame)
  deformAnime25DEyeFeaturePoint(still, shut, { x: 1, y: 1 })
  assert.deepEqual(point, still)
})

test('the highlight\'s own move invalidates the eye\'s cached geometry, and its reset does too', () => {
  const state = createAnime25DDeformationChangeState()
  const capture = (highlightY: number) =>
    captureAnime25DDeformationChanges(state, { ...IDENTITY_DRIVER }, {} as never, 0, 0, null, { x: 1, y: 1, swell: 0, highlightX: 0, highlightY, highlightScale: 1 })
  capture(0)
  assert.ok(capture(-0.05) & ANIME25D_DEFORMATION_EYE)
  assert.ok(capture(0) & ANIME25D_DEFORMATION_EYE)
  assert.equal(capture(0) & ANIME25D_DEFORMATION_EYE, 0)
})
