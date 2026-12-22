import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { HairHang } from '../hair/hairHang'
import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DStage } from './stage'
import assert from 'node:assert/strict'
import test from 'node:test'
import { fakePage } from '../bind/atlasReads.test-support'
import { bindHairHang, hairHangOffset, writeHairHang } from '../hair/hairHang'
import { BODY_ROLL_RADIANS, headRollRadians } from '../head/poseScale'
import { FigurePlayer } from '../player/player'
import { conformancePackage, fakeCanvas, installStagePage, newGlLedger } from './stage.test-support'

// Hair hanging back from a tilt (hairHang.ts), as a whole player draws it: what of her tilted reaches the vertices of
// two locks of unlike lengths, a bust's and a standing figure's.

interface Drawn { rest: Float32Array; points: Float32Array; layer: Anime25DGpuLayer; chest: number }

/** Her back hair after three seconds at a pose, drawn with its hang or, `hung` false, without. */
async function drawn(standing: boolean, driver: Partial<Anime25DDriver>, hung = true): Promise<Drawn> {
  const playback = conformancePackage()
  const [face] = playback.layers
  const hair = { ...face, name: 'back-hair', role: 'back-hair', x: 10, y: 5, w: 80, h: standing ? 200 : 115, phys: 'hair', strands: [{ x: 30, rootY: 8, tipY: 110 }, { x: 70, rootY: 50, tipY: 110 }] }
  playback.layers.unshift(hair as never)
  if (standing) Object.assign(playback, { pixelCanvas: { width: 100, height: 400 }, anchors: { ...playback.anchors, bodyPivot: { x: 50, y: 200 }, groundY: 390 } })
  const player = new FigurePlayer(fakeCanvas(newGlLedger()), playback, undefined, () => 0.5)
  try {
    await player.loadAtlas('atlas.png')
    player.resize(300, 400, 1)
    player.set({ breathing: false, idleSway: false, autoBlink: false, followPointer: false, hairWind: false, ...driver })
    const stage = (player as unknown as { stage: Anime25DStage }).stage as unknown as { layers: Anime25DGpuLayer[]; body: { figure: { pose: { chestAngle: number } } | null } }
    const layer = stage.layers.find(one => one.source.name === 'back-hair')!
    if (!hung) layer.secondaryDeformation.hairHang = null
    for (let i = 0; i < 180; i++) player.tick(1 / 60)
    return { rest: layer.rest.slice(), points: layer.deformed.slice(), layer, chest: stage.body.figure?.pose.chestAngle ?? 0 }
  } finally {
    player.dispose()
  }
}

async function onPage(run: () => Promise<void>) {
  const restore = installStagePage(fakePage({ width: 100, height: 120 }), true)
  try {
    await run()
  } finally {
    restore()
  }
}

/** What the hang moved each vertex by, and what it should have. */
function compare(on: Drawn, off: Drawn, hang: HairHang) {
  let most = 0
  for (let vertex = 0; vertex < on.rest.length / 2; vertex++) {
    const y = on.rest[vertex * 2 + 1]
    const by = hairHangOffset(hang, y, { x: 0, y: 0 })
    const moved = [on.points[vertex * 2] - off.points[vertex * 2], on.points[vertex * 2 + 1] - off.points[vertex * 2 + 1]]
    assert.ok(Math.abs(moved[0] - by.x) < 1e-3 && Math.abs(moved[1] - by.y) < 1e-3, `at ${on.rest[vertex * 2]}, ${y}: ${moved} for ${by.x}, ${by.y}`)
    most = Math.max(most, Math.abs(moved[0]))
  }
  return most
}

for (const [name, driver] of [['her head tilted', { headRoll: 1 }], ['her body leaning', { bodyLean: 1 }], ['both', { headRoll: -1, bodyLean: 1 }]] as [string, Partial<Anime25DDriver>][]) {
  test(`a bust's hair hangs back at each height alike, on the canvas cut and off it (${name})`, () => onPage(async () => {
    const [on, off] = [await drawn(false, driver), await drawn(false, driver, false)]
    const { anchors } = conformancePackage()
    const hang = bindHairHang([102 / 66, 60 / 66], false, anchors.face, 120)!
    writeHairHang(hang, {
      headRollAngle: headRollRadians(driver.headRoll ?? 0), hairDrapeLength: 66 * 1.5, neckPivotY: 80, neckBottom: 90, bodyPivotY: 110, bodyBendHeight: 20,
    }, (driver.bodyLean ?? 0) * BODY_ROLL_RADIANS)
    assert.ok(compare(on, off, hang) > 1)
  }))
}

test('a standing figure\'s hair hangs back from all of her chest\'s lean, however low it reaches', () => onPage(async () => {
  const [on, off] = [await drawn(true, { bodyLean: 1 }), await drawn(true, { bodyLean: 1 }, false)]
  assert.ok(Math.abs(on.chest) > 0.015, `${on.chest}`)
  // Down one column of the mesh, below her chin: how far from straight down it is drawn, with the hang and without.
  const column = [...on.rest.keys()].filter(i => i % 2 === 0 && on.rest[i] === on.rest[0] && on.rest[i + 1] > 80)
  assert.ok(column.length > 3)
  for (let i = 1; i < column.length; i++) {
    const [a, b] = [column[i - 1], column[i]]
    const tilt = (p: Float32Array) => Math.atan2(-(p[b] - p[a]), p[b + 1] - p[a + 1])
    const by = tilt(on.points) - tilt(off.points)
    assert.ok(Math.abs(by + on.chest * on.layer.secondaryDeformation.hairHang!.share) < 0.0005, `at ${on.rest[b + 1]}: ${by} for a chest at ${on.chest}`)
  }
}))
