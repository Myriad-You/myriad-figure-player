import type { Anime25DPlaybackDocument } from '../package/types'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { variant } from '../../scripts/variants'
import { Arm3DMotion, arm3DShape } from '../arm3d/arm3dMotion'
import { fakePage } from '../bind/atlasReads.test-support'
import { withChains } from '../clothes/givenChains'
import { FigurePlayer } from '../player/player'
import { fakeCanvas, installStagePage, newGlLedger } from '../stage/stage.test-support'
import { IDENTITY_DRIVER } from './driver'
import { breezeAt, loopLength, loopRate } from './loopRate'

const fixture = (name: string) => JSON.parse(readFileSync(new URL(`../../rust/fixtures/${name}.json`, import.meta.url), 'utf8'))

test('a rate in a loop is the nearest that goes a whole number of times into it, once at least, and without one its own', () => {
  assert.equal(loopRate(1.15, 0, 1), 1.15)
  assert.equal(loopRate(0.13, 3.4, 1), 1 / 3.4)
  assert.equal(loopRate(1.15, 3.4, 1), 4 / 3.4)
  assert.equal(loopRate(1.15, 57.8, 1), 66 / 57.8)
  for (const none of [null, 0, -3.4, Number.NaN, Number.POSITIVE_INFINITY]) assert.equal(loopLength(none), 0)
  assert.equal(loopLength(3.4), 3.4)
  // Lengths of time no number holds a rate for, and none at all.
  for (const loop of [1e-308, 1e308, Number.POSITIVE_INFINITY, Number.NaN]) assert.equal(loopRate(1.9, loop, 2 * Math.PI), 1.9)
  for (const loop of [3.4, 6.8, 57.8]) {
    for (const t of [0, 1.7, 40]) assert.ok(Math.abs(breezeAt(t, 0.7, loop) - breezeAt(t + loop, 0.7, loop)) < 1e-9)
  }
  assert.equal(breezeAt(2, 0.7, 0), 1.8 * Math.sin(2 * 0.8 + 0.7) + Math.sin(2 * 1.9 + 0.7 * 2.3))
})

test('a held hand and a wave come round whole in a loop, and not without one', () => {
  const { models } = fixture('arm3d-oracle')
  for (const [model, wave] of [['bust', false], ['bust', true], ['figure', false], ['figure', true]] as const) {
    const shape = arm3DShape(models[model], 100, 50)
    const apart = (loop: number) => {
      const motion = new Arm3DMotion(shape, wave, model === 'figure' ? 1 : 0)
      motion.wanted = true
      motion.loop = loop
      const at: number[][][] = []
      for (let i = 0; i <= 60 * 12.8; i++) {
        motion.step(i / 60)
        if (i === 60 * 6 || i === 60 * 12.8) at.push([...motion.pose(shape.rest.s).hand])
      }
      return Math.max(...at[0]!.map((p, i) => Math.hypot(...p.map((v, k) => v - at[1]![i]![k]!))))
    }
    assert.ok(apart(6.8) < 1e-3, `${model} ${wave}: ${apart(6.8)} px off after a loop`)
    assert.ok(apart(0) > 1, `${model} ${wave}: ${apart(0)} px off without one`)
  }
})

test('setLoop has the breeze in the hair come round whole, and null lets it go again', async (t) => {
  t.after(installStagePage(fakePage({ width: 64, height: 64 })))
  const playback = fixture('hair-loop-oracle').runs[0].playback as Anime25DPlaybackDocument
  const apart = async (...asked: Array<number | null>) => {
    const player = new FigurePlayer(fakeCanvas(newGlLedger()), playback, undefined, () => 0.5)
    t.after(() => player.dispose())
    player.resize(300, 400, 1)
    await player.loadAtlas('https://figure.test/atlas.png')
    for (const seconds of asked) player.setLoop(seconds)
    player.set({ ...IDENTITY_DRIVER, hairWind: true, breathing: false, torsoBreath: false, idleSway: false, autoBlink: false, followPointer: false })
    const seen: Float32Array[] = []
    for (let i = 1; i <= 60 * 13.4; i++) {
      player.tick(1 / 60)
      if (i === 60 * 10 || i === Math.round(60 * 13.4)) seen.push(Float32Array.from(player.inspect().layers.filter(layer => layer.role.endsWith('hair')).flatMap(layer => Array.from(layer.placed))))
    }
    return seen[0]!.reduce((most, v, i) => Math.max(most, Math.abs(v - seen[1]![i]!)), 0)
  }
  const looped = await apart(3.4)
  assert.ok(looped < 0.01, `${looped} px off after a loop`)
  const own = await apart(3.4, null)
  assert.ok(own > 0.5, `${own} px off without one`)
})

test('setLoop reaches what swings on her clothes, what hangs on another layer, and her arms', async (t) => {
  t.after(installStagePage(fakePage({ width: 300, height: 680 }), true))
  const drawn = variant('pieces')
  // Her skirt swings as it is deformed; what she wears by chains of its own, after what it hangs on (layerFrameDeformation.ts).
  const chains: Record<string, Array<Array<[number, number]>>> = {
    'bottomwear': [[[80, 335], [75, 400], [70, 465]], [[220, 335], [225, 400], [230, 465]]],
    'neckwear': [[[150, 262], [145, 274], [140, 286]]],
    'earwear-R': [[[222, 152], [222, 170], [222, 188]]],
  }
  const partProfile = Object.entries(chains).reduce((profile, [name, own]) => withChains(profile, drawn.layers.find(layer => layer.name === name)!, own), drawn.partProfile)
  const apart = async (...asked: Array<number | null>) => {
    const player = new FigurePlayer(fakeCanvas(newGlLedger()), { ...drawn, partProfile }, undefined, () => 0.5)
    t.after(() => player.dispose())
    const { armVariants } = (player as unknown as { stage: { armVariants: { applyOpacity: (time: number, loop?: number) => void } } }).stage
    const arms: unknown[] = []
    const step = armVariants.applyOpacity.bind(armVariants)
    armVariants.applyOpacity = (time, loop) => {
      arms.push(loop)
      step(time, loop)
    }
    player.resize(300, 680, 1)
    await player.loadAtlas('atlas.png')
    for (const seconds of asked) player.setLoop(seconds)
    player.set({ ...IDENTITY_DRIVER, hairWind: true, breathing: false, torsoBreath: false, idleSway: false, autoBlink: false, followPointer: false })
    const seen: Array<Record<string, number[]>> = []
    for (let i = 1; i <= 60 * 11.4; i++) {
      player.tick(1 / 60)
      if (i !== 60 * 8 && i !== Math.round(60 * 11.4)) continue
      const { layers } = player.inspect()
      seen.push(Object.fromEntries(Object.keys(chains).map(name => [name, Array.from(layers.find(layer => layer.name === name)!.placed)])))
    }
    return { arms: arms.at(-1), off: Object.fromEntries(Object.keys(chains).map(name => [name, Math.max(...seen[0]![name]!.map((v, i) => Math.abs(v - seen[1]![name]![i]!)))])) }
  }
  const looped = await apart(3.4)
  const own = await apart(3.4, null)
  assert.deepEqual([looped.arms, own.arms], [3.4, 0])
  for (const name of Object.keys(chains)) {
    assert.ok(own.off[name]! > 0.02, `${name}: ${own.off[name]} px off without a loop`)
    assert.ok(looped.off[name]! < own.off[name]! / 20, `${name}: ${looped.off[name]} px off after a loop, ${own.off[name]} without one`)
  }
})
