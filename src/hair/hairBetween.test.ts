import type { TestContext } from 'node:test'
import type { Anime25DPlaybackLayer } from '../package/types'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { fakePage } from '../bind/atlasReads.test-support'
import { buildAnime25DLayerBinding } from '../mesh/layerBinding'
import { resolveLayerGrid } from '../mesh/layerGrid'
import { IDENTITY_DRIVER } from '../motion/driver'
import { FigurePlayer } from '../player/player'
import { fakeCanvas, installStagePage, newGlLedger } from '../stage/stage.test-support'
import { bindHairSurface, carryHairBetween, hairSwingCells } from './hairSurface'

// A standing figure's back hair, drawn in finer cells than it swings by.

const face = { x0: 1562, y0: 222, x1: 1962, y1: 703, cx: 1760, cy: 440 }
function mesh(over: Partial<Anime25DPlaybackLayer> = {}, figure = true, hairKeyed = true) {
  const source = {
    name: 'back-hair', role: 'back-hair', group: 'head', side: null, fade: null, phys: 'hair', x: 1373, y: 113, w: 736, h: 636, z: 0, depth: 1,
    atlas: { x: 0, y: 0, w: 1, h: 1 }, strands: [{ x: 1500, rootY: 200, tipY: 700 }, { x: 1900, rootY: 210, tipY: 720 }], ...over,
  } as Anime25DPlaybackLayer
  return buildAnime25DLayerBinding({ source, canvasWidth: 3440, face, layerZ: 0, figure, hairKeyed })
}

test('only a standing figure\'s keyed back hair is drawn finer, each cell it swings by cut evenly', () => {
  const fine = mesh()
  const bust = mesh({}, false)
  assert.deepEqual([bust.cols, bust.rows, bust.swingCells], [5, 5, 1])
  assert.deepEqual([fine.cols, fine.rows, fine.swingCells], [35, 35, 7])
  // Turned by the computed head, which breaks off at the ball's edge, it keeps the cells it swings by.
  const computed = mesh({}, true, false)
  assert.deepEqual([computed.cols, computed.rows, computed.swingCells], [5, 5, 1])
  for (const role of ['front-hair', 'handwear']) assert.equal(mesh({ role }).swingCells, 1, role)
  // The vertices it swings by are the bust's, bound as they are, and joined as they are.
  const { indices } = hairSwingCells(fine.cols, fine.rows, fine.swingCells)
  assert.equal(indices.length, bust.indices.length)
  indices.forEach((vertex, n) => {
    const was = bust.indices[n]
    assert.deepEqual([...fine.rest.slice(vertex * 2, vertex * 2 + 2)], [...bust.rest.slice(was * 2, was * 2 + 2)])
    assert.equal(fine.alongStrand![vertex], bust.alongStrand![was])
    assert.deepEqual([...fine.strandWeights!.slice(vertex * 2, vertex * 2 + 2)], [...bust.strandWeights!.slice(was * 2, was * 2 + 2)])
  })
})

test('hair down to the floor is drawn no finer than its vertices allow', () => {
  const long = mesh({ w: 1400, h: 3800 })
  assert.deepEqual([long.cols, long.rows, long.swingCells], [30, 84, 3])
  assert.equal(mesh({ w: 60000, h: 60000 }).swingCells, 1)
})

test('a sliver of back hair is not cut finer than a pixel, nor a piece cut out of it at all', () => {
  const sliver = mesh({ w: 7, h: 636 })
  assert.deepEqual([sliver.cols, sliver.rows, sliver.swingCells], [6, 15, 3])
  const least = mesh({ w: 0.5, h: 0.5 })
  assert.deepEqual([least.cols, least.rows, least.swingCells], [2, 2, 1])
  const source = { role: 'back-hair', group: 'head', phys: 'hair', w: 736, h: 636, fade: null } as Anime25DPlaybackLayer
  const input = { source, canvasWidth: 3440, face, layerZ: 0, figure: true, hairKeyed: true }
  assert.equal(resolveLayerGrid(input, false).swingCells, 7)
  assert.equal(resolveLayerGrid(input, true).swingCells, 1)
})

test('what lies between is carried by the swing about it, and keeps its own place in the pose', () => {
  const { rest, cols, rows, swingCells, alongStrand } = mesh()
  const { indices, between } = hairSwingCells(cols, rows, swingCells)
  const surface = bindHairSurface(rest, indices, alongStrand!, null, between)
  assert.equal(between.vertices.length + new Set(indices).size, rest.length / 2)
  for (let v = 0; v < rest.length / 2; v++) {
    // A curved pose, and a swing that is one slope all over: it is met everywhere, on the curve.
    surface.base[v * 2] = rest[v * 2] + 20 * Math.sin(rest[v * 2 + 1] / 90)
    const swing = between.is[v] ? 0 : 0.125 * (rest[v * 2] - 1373) + 0.25 * (rest[v * 2 + 1] - 113)
    surface.candidate[v * 2] = surface.base[v * 2] + swing
    surface.candidate[v * 2 + 1] = surface.base[v * 2 + 1] - swing
  }
  carryHairBetween(surface)
  for (let v = 0; v < rest.length / 2; v++) {
    const swing = 0.125 * (rest[v * 2] - 1373) + 0.25 * (rest[v * 2 + 1] - 113)
    assert.ok(Math.abs(surface.candidate[v * 2] - surface.base[v * 2] - swing) < 1e-3, `${v}`)
    assert.ok(Math.abs(surface.candidate[v * 2 + 1] - surface.base[v * 2 + 1] + swing) < 1e-3, `${v}`)
  }
})

test('a standing figure\'s back hair moves as recorded for the native ports (hair-motion-oracle.ts standing)', async (t) => {
  const oracle = JSON.parse(readFileSync(new URL('../../rust/fixtures/hair-standing-oracle.json', import.meta.url), 'utf8'))
  const restore = installStagePage(fakePage({ width: 64, height: 64 }))
  t.after(restore)
  // Turned and nodded by keys, in finer cells; by the computed head, in those it swings by.
  assert.equal(oracle.runs.length, 2)
  for (const [run, cells] of [[oracle.runs[0], 3], [oracle.runs[1], 1]]) await movesAsRecorded(t, oracle, run, cells)
})

async function movesAsRecorded(t: TestContext, oracle: any, run: any, cells: number): Promise<void> {
  const player = new FigurePlayer(fakeCanvas(newGlLedger()), run.playback, undefined, () => 0.5)
  t.after(() => player.dispose())
  player.resize(300, 400, 1)
  await player.loadAtlas('https://figure.test/atlas.png')
  let next = 0
  let finer = 0
  oracle.frames.forEach((driver: object, index: number) => {
    player.set({ ...IDENTITY_DRIVER, ...oracle.switches, ...driver })
    player.tick(oracle.dt)
    if (run.samples[next]?.frame !== index) return
    const [hair] = player.inspect().layers.filter(layer => layer.role === 'back-hair')
    const { placed } = run.samples[next++].layers[0]
    assert.equal(hair.placed.length, placed.length)
    const off = hair.placed.reduce((most, value, n) => Math.max(most, Math.abs(value - placed[n])), 0)
    assert.ok(off < 1e-3, `frame ${index}: ${off}`)
    // Turned, it is a curve between the vertices it swings by, not the flat cell they would draw.
    const across = Math.round((run.playback.layers[0].w) / 18) * cells + 1
    assert.equal(hair.rest[across * 2], hair.rest[0])
    if (cells === 1) return
    for (let v = across * 6; v + 3 < across * 7; v += 3) {
      const [a, b, c] = [v, v + 1, v + 3].map(n => hair.placed[n * 2])
      finer = Math.max(finer, Math.abs(b - (a * 2 + c) / 3))
    }
  })
  assert.equal(next, run.samples.length)
  if (cells > 1) assert.ok(finer > 0.1, `${finer}`)
}
