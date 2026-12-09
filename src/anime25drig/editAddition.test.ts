import type { Anime25DEditAddition } from './editPreview'
import type { Anime25DGpuLayer } from './layerGpuBinding'
import type { Anime25DStage } from './stage'
import type { GlLedger } from './stage.test-support'
import assert from 'node:assert/strict'
import test from 'node:test'
import { FigurePlayer } from '../player'
import { fakePage } from './atlasReads.test-support'
import { addedLayer } from './editAddition'
import { conformancePackage, fakeCanvas, installStagePage } from './stage.test-support'

/** A clip `size` a side, opaque. */
function clip(name: string, extra: Partial<Anime25DEditAddition> = {}, size = 4): Anime25DEditAddition {
  return { name, image: { width: size, height: size, pixels: new Uint8ClampedArray(size * size * 4).fill(255) }, x: 40, y: 30, mount: 'face', ...extra }
}

async function stage() {
  const restore = installStagePage(fakePage({ width: 200, height: 240 }))
  const ledger: GlLedger = { live: {}, draws: 0 }
  const player = new FigurePlayer(fakeCanvas(ledger), conformancePackage(), undefined, () => 0.5)
  await player.loadAtlas('atlas.png')
  player.resize(300, 400, 1)
  player.tick(1 / 60)
  const live = (player as unknown as { stage: Anime25DStage<never> }).stage
  const layers = () => (live as unknown as { layers: Anime25DGpuLayer[] }).layers
  return { restore, ledger, player, live, layers }
}

test('an addition is the layer an add step would make', () => {
  const layer = addedLayer(clip('headwear:star@l', { x: 12.5 }))
  assert.equal(layer.role, 'headwear')
  assert.equal(layer.group, 'head')
  assert.equal(layer.side, 'L')
  assert.equal(layer.depth, 1.2)
  assert.equal(layer.mount, 'face')
  assert.deepEqual([layer.x, layer.y, layer.w, layer.h], [12.5, 30, 4, 4])
  assert.equal(addedLayer(clip('objects:brooch', { mount: 'torso' })).group, 'body')
  assert.equal(addedLayer(clip('objects:pin', { mount: 'front-hair' })).group, 'head')
})

test('a previewed addition rides its mount on the live stage, and goes again with all it made', async () => {
  const { restore, ledger, player, live, layers } = await stage()
  try {
    const before = { ...ledger.live }
    const [face] = layers()
    const star = clip('headwear:star@l')
    live.previewEdits({ added: [star] })
    assert.equal(layers().length, 2)
    const added = layers()[1]
    assert.equal(added.source.name, 'headwear:star@l')
    assert.equal(added.attachment?.hostName, 'face')
    assert.equal(added.attachmentTurn, undefined)
    assert.ok(face.attachmentDependents?.includes(added))
    assert.equal(ledger.live.Texture, (before.Texture ?? 0) + 1, 'its picture as a texture of its own')
    const draws = ledger.draws
    player.tick(1 / 60)
    assert.ok(ledger.draws > draws)
    // The same addition again keeps its layer; hidden by name like any layer.
    live.previewEdits({ added: [star], hidden: ['headwear:star@l'] })
    assert.equal(layers()[1], added)
    assert.equal(added.editLook?.hidden, true)
    // Under the face, then gone: what it made is released, and the face forgets it.
    live.previewEdits({ added: [clip('headwear:star@l', { below: 'face' })] })
    assert.equal(layers()[0].source.name, 'headwear:star@l')
    assert.ok(!face.attachmentDependents?.includes(added))
    live.previewEdits(null)
    assert.deepEqual(layers(), [face])
    assert.deepEqual(ledger.live, before)
    assert.throws(() => live.previewEdits({ added: [clip('topwear:patch')] }), /Invalid edit addition/)
    assert.throws(() => live.previewEdits({ added: [{ ...clip('headwear:a'), image: { width: 2, height: 2, pixels: new Uint8ClampedArray(3) } }] }))
    // A preview refused leaves the last one shown.
    assert.deepEqual(layers(), [face])
  }
  finally {
    player.dispose()
    restore()
  }
})
