import type { Anime25DPart, Anime25DPartProfile } from '../package/types'
import assert from 'node:assert/strict'
import test from 'node:test'
import { createFigurePose } from '../body/figureSkeleton'
import { applyPartSways, bindPartSways, PartSways, swayShare } from './partSway'

function part(patch: Partial<Anime25DPart>): Anime25DPart {
  return {
    name: 'cardigan front',
    layer: 'topwear',
    separate: false,
    box: [100, 500, 300, 900],
    anchor: [200, 500],
    bone: 'chest',
    motion: 'sway',
    material: 'knit',
    stiffness: 0.4,
    weight: 0.5,
    ...patch,
  }
}

const profile: Anime25DPartProfile = {
  version: 1,
  source: 'ai-vision',
  parts: [
    part({}),
    part({ name: 'earring', layer: 'recovered-earwear', separate: true, motion: 'dangle' }),
    part({ name: 'button', motion: 'rigid' }),
  ],
}

test('only cloth hanging free in a shared layer sways there', () => {
  const sways = bindPartSways(profile, 'topwear')!
  assert.equal(sways.length, 1)
  assert.equal(sways[0].spring, 0)
  assert.equal(bindPartSways(profile, 'recovered-earwear'), null, 'a part alone in its layer swings as a whole')
  assert.equal(bindPartSways(undefined, 'topwear'), null)
})

test('the region takes none of the lag at its anchor and all of it at the far end', () => {
  const [sway] = bindPartSways(profile, 'topwear')!
  assert.equal(swayShare(sway, 200, 500), 0)
  assert.equal(swayShare(sway, 200, 900), 1)
  assert.ok(swayShare(sway, 200, 700) > 0 && swayShare(sway, 200, 700) < 0.5)
  assert.equal(swayShare(sway, 50, 900), 0, 'outside its sides')
  assert.equal(swayShare(sway, 200, 400), 0, 'above its anchor')
})

test('moved by its bone, the region trails it, then settles', () => {
  const sways = new PartSways(profile)
  const pose = createFigurePose()
  sways.step(1 / 60, pose, true)
  assert.equal(sways.lags[0], 0)
  pose.chest.tx = 30
  sways.step(1 / 60, pose, true)
  assert.ok(sways.lags[0] < -5, `it trails: ${sways.lags[0]}`)
  assert.ok(sways.lags[0] >= -0.02 * 400, `a lurch drags it only so far off: ${sways.lags[0]}`)
  for (let i = 0; i < 600; i++) sways.step(1 / 60, pose, true)
  assert.ok(Math.abs(sways.lags[0]) < 0.5, `it settles: ${sways.lags[0]}`)
  const point = { x: 200, y: 900 }
  pose.chest.tx = 0
  sways.step(1 / 60, pose, true)
  applyPartSways(point, 200, 900, bindPartSways(profile, 'topwear')!, sways.lags)
  assert.ok(point.x > 200, 'the hem is left behind as the chest moves back')
  sways.step(1 / 60, pose, false)
  assert.equal(sways.lags[0], 0, 'without physics it follows at once')
})

test('a figure\'s lean throws what hangs free as a sway does: its anchor is carried on by the lean', () => {
  const sways = new PartSways(profile)
  const pose = createFigurePose()
  const lean = { dy: 0 }
  const carry = (point: { x: number; y: number }, restX: number, restY: number) => {
    assert.deepEqual([restX, restY], [200, 500], 'asked for where the anchor was drawn')
    point.y += lean.dy
  }
  sways.step(1 / 60, pose, true, carry)
  assert.equal(sways.lags[1], 0)
  // The chest drops as the figure leans in: the cloth is left up behind it, then comes down after.
  lean.dy = 40
  sways.step(1 / 60, pose, true, carry)
  assert.ok(sways.lags[1] < -5 && sways.lags[1] >= -0.02 * 400, `${sways.lags[1]}`)
  for (let i = 0; i < 600; i++) sways.step(1 / 60, pose, true, carry)
  assert.ok(Math.abs(sways.lags[1]) < 0.5, `it settles: ${sways.lags[1]}`)
})

test('made for a package taken in place of another, a region hangs where the posed bones hold it, not trailing their first pose', () => {
  const sways = new PartSways(profile)
  sways.takeUnposed()
  const pose = createFigurePose()
  // Its first step finds the bones not yet posed; its second, where the lean puts them.
  sways.step(1 / 60, pose, true)
  pose.chest.tx = 30
  sways.step(1 / 60, pose, true)
  for (let i = 0; i < 10; i++) {
    sways.step(1 / 60, pose, true)
    assert.equal(sways.lags[0], 0)
  }
  // Left to itself, it trails the bones from their first pose.
  const own = new PartSways(profile)
  pose.chest.tx = 0
  own.step(1 / 60, pose, true)
  pose.chest.tx = 30
  own.step(1 / 60, pose, true)
  assert.ok(own.lags[0] < -5, `${own.lags[0]}`)
})
