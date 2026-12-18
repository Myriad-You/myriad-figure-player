import type { Anime25DGpuLayer } from '../src/anime25drig/layerGpuBinding'
import assert from 'node:assert/strict'
import test from 'node:test'
import { fakePage } from '../src/anime25drig/atlasReads.test-support'
import { IDENTITY_DRIVER } from '../src/anime25drig/driver'
import { fakeCanvas, installStagePage } from '../src/anime25drig/stage.test-support'
import { isAnime25DPlayback } from '../src/anime25drig/types'
import { FigurePlayer } from '../src/player'
import { variant, VARIANTS } from './variants'

test('every variant is a package by the format, and none is the one before it', () => {
  const seen = new Set<string>()
  for (const name of Object.keys(VARIANTS)) {
    const playback = variant(name)
    assert.ok(isAnime25DPlayback(playback), name)
    seen.add(JSON.stringify(playback))
  }
  assert.equal(seen.size, Object.keys(VARIANTS).length)
})

/**
 * A layer the shader carries whole and that moves in its own place besides (a head's features with her head's shell
 * off) is worked out there only when what moves it there has changed (deformationDependencies.ts): what it is worked
 * out with is all of what moves it there, so she is drawn as she would be were every layer worked out every frame.
 */
test('a layer carried whole is drawn as it would be were it worked out every frame', async () => {
  const names = ['shell-off', 'shell-off-bust', 'shell-unblended-bust', 'shell-off-face-sways', 'head-keys-shell-off', 'head-keys-shell-unblended']
  const frames = Array.from({ length: 50 }, (_, i) => ({
    ...IDENTITY_DRIVER,
    physics: true,
    breathing: true,
    // She looks aside, then only turns and nods her head, leans and turns her body: her eyes are not moved again.
    gazeX: 0.7,
    gazeY: -0.5,
    jaw: 0.3,
    headYaw: i < 20 ? 0 : 0.8 * Math.min(1, (i - 20) / 10),
    headPitch: i < 25 ? 0 : 0.5,
    torsoTurn: i < 30 ? 0 : 0.9,
    bodyLean: i < 35 ? 0 : -0.6,
  }))
  for (const name of names) {
    const drawn = async (everyFrame: boolean) => {
      const page = fakePage({ width: 300, height: 680 })
      const restore = installStagePage(page, true)
      const player = new FigurePlayer(fakeCanvas({ live: {}, draws: 0 }), variant(name), undefined, () => 0.5)
      try {
        await player.loadAtlas('atlas.png')
        player.resize(300, 680, 1)
        const layers = (player as unknown as { stage: { layers: Anime25DGpuLayer[] } }).stage.layers
        const carried = layers.filter(layer => layer.deformationPlan.cacheable).length
        if (everyFrame) {
          for (const layer of layers) layer.deformationPlan.cacheable = false
        }
        const seen: number[][][] = []
        for (const frame of frames) {
          player.set(frame)
          player.tick(1 / 15)
          seen.push(layers.map(layer => [...layer.deformed, ...layer.layerTransform]))
        }
        return { carried, seen }
      }
      finally {
        player.dispose()
        restore()
      }
    }
    const kept = await drawn(false)
    assert.ok(kept.carried > 0, `${name}: has layers carried whole that move in their own place`)
    const fresh = await drawn(true)
    kept.seen.forEach((layers, frame) => layers.forEach((layer, index) => assert.deepEqual(layer, fresh.seen[frame]![index], `${name}, frame ${frame}, layer ${index}`)))
  }
})

/**
 * A layer carried whole gives with her head's jelly as its middle does, in its layer transform (`writeRigidLayerTransform`),
 * and not again where it stands: so where it stands is the same whether her head gives or not.
 */
test('a layer carried whole gives with her head once', async () => {
  const frames = Array.from({ length: 30 }, (_, i) => ({
    ...IDENTITY_DRIVER,
    breathing: true,
    headYaw: i < 5 ? 0 : 0.8,
    headPitch: i < 10 ? 0 : 0.5,
    torsoTurn: i < 15 ? 0 : 0.9,
  }))
  for (const name of ['shell-off', 'head-keys-shell-off']) {
    const drawn = async (physics: boolean) => {
      const page = fakePage({ width: 300, height: 680 })
      const restore = installStagePage(page, true)
      const player = new FigurePlayer(fakeCanvas({ live: {}, draws: 0 }), variant(name), undefined, () => 0.5)
      try {
        await player.loadAtlas('atlas.png')
        player.resize(300, 680, 1)
        const layers = (player as unknown as { stage: { layers: Anime25DGpuLayer[] } }).stage.layers
        const carried = layers.filter(layer => layer.deformationPlan.cacheable)
        for (const layer of carried) layer.deformationPlan.cacheable = false
        const seen: number[][][] = []
        const moved: number[][] = []
        for (const frame of frames) {
          player.set({ ...frame, physics })
          player.tick(1 / 15)
          seen.push(carried.map(layer => [...layer.deformed]))
          moved.push(carried.flatMap(layer => [...layer.layerTransform]))
        }
        return { carried: carried.length, seen, moved }
      }
      finally {
        player.dispose()
        restore()
      }
    }
    const still = await drawn(false)
    const giving = await drawn(true)
    assert.ok(still.carried > 0, name)
    assert.notDeepEqual(giving.moved, still.moved, `${name}: her head gives`)
    giving.seen.forEach((layers, frame) => layers.forEach((layer, index) => assert.deepEqual(layer, still.seen[frame]![index], `${name}, frame ${frame}, layer ${index}`)))
  }
})
