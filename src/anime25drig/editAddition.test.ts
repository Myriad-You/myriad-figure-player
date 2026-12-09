import type { Anime25DEditAddition } from './editPreview'
import type { Anime25DGpuLayer } from './layerGpuBinding'
import type { Anime25DStage } from './stage'
import type { GlLedger } from './stage.test-support'
import type { Anime25DPlaybackLayer } from './types'
import assert from 'node:assert/strict'
import test from 'node:test'
import { FigurePlayer } from '../player'
import { fakePage } from './atlasReads.test-support'
import { addedLayer, checkAdditions } from './editAddition'
import { conformancePackage, fakeCanvas, installStagePage } from './stage.test-support'

/** A clip `size` a side, opaque. */
function clip(name: string, extra: Partial<Anime25DEditAddition> = {}, size = 4): Anime25DEditAddition {
  return { name, image: { width: size, height: size, pixels: new Uint8ClampedArray(size * size * 4).fill(255) }, x: 40, y: 30, mount: 'face', above: 'face', ...extra }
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
    assert.ok(!added.attachmentTurn, 'no key of its own')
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
    live.previewEdits({ added: [clip('headwear:star@l', { above: undefined, below: 'face' })] })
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

test('an objects piece on a piece takes that piece\'s group, and an addition is refused a mount its step would be', () => {
  const hat = { name: 'headwear:hat', role: 'headwear', group: 'head' } as Anime25DPlaybackLayer
  assert.equal(addedLayer(clip('objects:pin', { mount: 'headwear:hat' }), [hat]).group, 'head')
  assert.equal(addedLayer(clip('objects:pin', { mount: 'headwear' }), [hat]).group, 'head')
  assert.equal(addedLayer(clip('objects:pin', { mount: 'headwear:cap' }), [hat]).group, 'body')
  assert.throws(() => checkAdditions([clip('headwear:cap', { mount: 'torso' })]), /Invalid edit addition/)
  assert.throws(() => checkAdditions([clip('neckwear:scarf', { mount: 'front-hair' })]), /Invalid edit addition/)
  assert.throws(() => checkAdditions([clip('objects:pin', { mount: 'shoulder' })]), /Invalid edit addition/)
  checkAdditions([clip('objects:pin', { mount: 'torso' }), clip('neckwear:scarf', { mount: 'headwear:hat' })])
  // As the step's check refuses: a name not a piece id, neither or both of above and below.
  for (const name of ['headwear:', 'headwear:Hat', 'objects:pin-2', 'objects:a.b', `objects:${'a'.repeat(33)}`])
    assert.throws(() => checkAdditions([clip(name)]), /Invalid edit addition/, name)
  assert.throws(() => checkAdditions([clip('objects:pin', { above: undefined })]), /Invalid edit addition/)
  assert.throws(() => checkAdditions([clip('objects:pin', { below: 'face' })]), /Invalid edit addition/)
})

test('a previewed addition the step would skip is drawn as nothing, and a pose shown goes when they change', async () => {
  const { restore, ledger, player, live, layers } = await stage()
  try {
    const before = { ...ledger.live }
    const [face] = layers()
    const star = clip('headwear:star')
    // Named as one before it, or on what no layer is: nothing; the rest are drawn.
    live.previewEdits({ added: [star, clip('headwear:star', { x: 50 }), clip('objects:pin', { mount: 'torso' }), clip('earwear:drop')] })
    // Each straight over the face, as the step stacks it.
    assert.deepEqual(layers().map(layer => layer.source.name), ['face', 'earwear:drop', 'headwear:star'])
    assert.equal(ledger.live.Texture, (before.Texture ?? 0) + 2)
    // Over or under what is not there: nothing, as the step skips it.
    live.previewEdits({ added: [star, clip('objects:pin', { above: 'topwear' })] })
    assert.deepEqual(layers().map(layer => layer.source.name), ['face', 'headwear:star'])
    // On a piece added before it, read from its own picture: it rides that, over it, as the step stacks it.
    live.previewEdits({ added: [star, clip('objects:pin', { mount: 'headwear:star', above: 'headwear:star', x: 41, y: 31 }, 2), clip('earwear:drop')] })
    assert.deepEqual(layers().map(layer => layer.source.name), ['face', 'earwear:drop', 'headwear:star', 'objects:pin'])
    const [, , starLayer, pin] = layers()
    assert.equal(pin.source.name, 'objects:pin')
    assert.equal(pin.attachment?.hostName, 'headwear:star')
    assert.equal(pin.source.group, 'head', 'the group of the piece it is on')
    assert.ok(pin.source.z! > starLayer.source.z!)
    assert.ok(starLayer.attachmentDependents?.includes(pin))
    // Another list makes them all anew; the GPU holds only what is drawn.
    const drop = layers()[1]
    live.previewEdits({ added: [star, clip('earwear:drop', { above: 'headwear:star' })] })
    assert.deepEqual(layers().map(layer => layer.source.name), ['face', 'headwear:star', 'earwear:drop'])
    assert.notEqual(layers()[2], drop)
    assert.equal(ledger.live.Texture, (before.Texture ?? 0) + 2)
    // A pose of the figure before does not fit the figure after, and the one shown is taken away.
    const pose = live.getPose()!
    assert.ok(live.renderPose(pose))
    live.previewEdits({ added: [star] })
    assert.equal((live as unknown as { poses: { showing: boolean } }).poses.showing, false)
    assert.equal(live.renderPose(pose), false)
    assert.ok(live.getPose(), 'drawn again at once')
    live.previewEdits(null)
    assert.deepEqual(layers(), [face])
    assert.deepEqual(ledger.live, before)
  }
  finally {
    player.dispose()
    restore()
  }
})

test('previewed additions go onto the next outfit, as the preview is when it is taken', async () => {
  const { restore, ledger, player, live, layers } = await stage()
  try {
    const before = { ...ledger.live }
    live.previewEdits({ added: [clip('headwear:star')] })
    const swap = player.replaceLivePackage(conformancePackage(), undefined, 'atlas.png')
    // Changed while the outfit is being taken in, at whatever point it is.
    for (let i = 0; i < 40; i++) {
      live.previewEdits({ added: [clip(i % 2 ? 'headwear:star' : 'earwear:drop')] })
      player.tick(1 / 60)
      await new Promise(resolve => setImmediate(resolve))
    }
    const last = clip('earwear:last')
    live.previewEdits({ added: [last] })
    await swap
    assert.deepEqual(layers().map(layer => layer.source.name), ['face', 'earwear:last'])
    assert.equal(layers()[1].attachment?.hostName, 'face')
    assert.ok(layers()[0].attachmentDependents?.includes(layers()[1]))
    assert.equal(ledger.live.Texture, (before.Texture ?? 0) + 1)
    player.dispose()
    for (const [kind, count] of Object.entries(ledger.live)) assert.equal(count, 0, kind)
  }
  finally {
    player.dispose()
    restore()
  }
})

test('a point on the page is a point of the package canvas, and back; an addition may be drawn faint', async () => {
  const { restore, player, live, layers } = await stage()
  try {
    const { width, height } = conformancePackage().pixelCanvas
    const canvas = (live as unknown as { gl: { canvas: Record<string, unknown> } }).gl.canvas
    canvas.getBoundingClientRect = () => ({ left: 10, top: 20, width: width / 2, height: height / 2 })
    assert.deepEqual(live.canvasPointAtClient(10, 20), { x: 0, y: 0 })
    assert.deepEqual(live.canvasPointAtClient(10 + width / 4, 20 + height / 2), { x: width / 2, y: height })
    assert.deepEqual(live.clientPointOfCanvas(width, height / 2), { x: 10 + width / 2, y: 20 + height / 4 })
    assert.deepEqual(live.clientPointOfCanvas(-8, 0), { x: 6, y: 20 }, 'off the canvas too')
    assert.equal(live.canvasPointAtClient(Number.NaN, 0), null)
    canvas.getBoundingClientRect = () => ({ left: 0, top: 0, width: 0, height: 0 })
    assert.equal(live.clientPointOfCanvas(1, 1), null, 'not laid out')
    // Faint, and marked when selected; drawn as it was without an opacity.
    live.previewEdits({ added: [clip('headwear:star', { opacity: 0.4 })], selected: ['headwear:star'] })
    assert.deepEqual([layers()[1].editLook?.opacity, layers()[1].editLook?.selected], [0.4, true])
    assert.equal(layers()[0].editLook, undefined)
    live.previewEdits({ added: [clip('headwear:star')] })
    assert.equal(layers()[1].editLook, undefined)
    // One skipped (its name taken) fades nothing: its opacity is its own layer's.
    live.previewEdits({ added: [clip('headwear:star'), clip('headwear:star', { opacity: 0.3 })] })
    assert.equal(layers().length, 2)
    assert.equal(layers()[1].editLook, undefined)
    assert.throws(() => live.previewEdits({ added: [clip('headwear:star', { opacity: 1.5 })] }), /Invalid edit addition/)
  }
  finally {
    player.dispose()
    live.previewEdits(null)
    restore()
  }
})
