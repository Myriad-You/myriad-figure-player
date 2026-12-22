import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Anime25DPlaybackDocument, Anime25DPlaybackLayer } from '../package/types'
import type { Anime25DStage } from '../stage/stage'
import type { GlLedger } from '../stage/stage.test-support'
import type { Anime25DEditAddition } from './editPreview'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { fakePage } from '../bind/atlasReads.test-support'
import { FigurePlayer } from '../player/player'
import { conformancePackage, fakeCanvas, installStagePage } from '../stage/stage.test-support'
import { addedLayer, checkAdditions } from './editAddition'

/** A clip `size` a side, opaque. */
function clip(name: string, extra: Partial<Anime25DEditAddition> = {}, size = 4): Anime25DEditAddition {
  return { name, image: { width: size, height: size, pixels: new Uint8ClampedArray(size * size * 4).fill(255) }, x: 40, y: 30, mount: 'face', above: 'face', ...extra }
}

async function stage(playback: Anime25DPlaybackDocument = conformancePackage()) {
  const restore = installStagePage(fakePage({ width: 200, height: 240 }))
  const ledger: GlLedger = { live: {}, draws: 0 }
  const player = new FigurePlayer(fakeCanvas(ledger), playback, undefined, () => 0.5)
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
    const dyed = (color: string) => ({ recolor: [{ layers: ['face'], hue: 0, saturation: 0, lightness: 0, tint: { color, strength: 100 } }] })
    live.previewEdits(dyed('#ff8000'))
    const looks = () => layers().map(layer => layer.editLook?.tint)
    const shown = looks()
    assert.ok(shown.some(tint => tint), 'the face is drawn tinted')
    assert.throws(() => live.previewEdits({ ...dyed('#FF8000'), hidden: ['face'] }), /Invalid edit tint/)
    assert.deepEqual(looks(), shown, 'the preview before still shown')
    assert.ok(layers().every(layer => !layer.editLook?.hidden))
    live.previewEdits(null)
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
    // On an arm, asked of the arms the right way round; null with none modelled.
    assert.equal(live.hangingPointOfWorn('L', 1, 2), null)
    const { armVariants } = live as unknown as { armVariants: object }
    Object.assign(armVariants, { wornPoint: (...asked: unknown[]) => asked })
    assert.deepEqual([live.hangingPointOfWorn('L', 1, 2, 3), live.drawnPointOfWorn('R', 4, 5)], [['L', 'hanging', 1, 2, 3], ['R', 'now', 4, 5, undefined]])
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

/**
 * A version 9 package: the conformance face, an earring left of its coarse class (no `piece`), and over it the piece
 * `earwear:drop@l` in a layer named otherwise, as an import may name it; the table lists `listed` more pieces besides.
 */
function piecesPackage(listed: string[] = []): Anime25DPlaybackDocument {
  const cases = JSON.parse(readFileSync(new URL('../../contracts/figure_package_conformance.json', import.meta.url), 'utf8'))
  const v8 = structuredClone(cases.packages.v8)
  const [face] = v8.layers
  const earring = (name: string, at: number, piece?: string) => ({
    ...face, name, role: 'earwear', side: 'L', x: 14 + at * 10, y: 40, w: 8, h: 12, atlas: { x: 0.5 + at * 0.1, y: 0, w: 0.04, h: 0.05 }, ...(piece ? { piece } : {}),
  })
  const piece = (id: string) => ({ id, label: id, kind: 'accessory', source: 'ai-vision' })
  return {
    ...v8,
    version: 9,
    layers: [face, earring('recovered-earwear-2', 0), earring('recovered-earwear-3', 1, 'earwear:drop@l')],
    pieces: { version: 1, pieces: [piece('earwear:drop@l'), ...listed.map(piece)] },
  }
}

test('on a version 9 package an addition finds a piece by its layers\' `piece`, and a coarse class by the layers naming none', async () => {
  const { restore, player, live, layers } = await stage(piecesPackage())
  try {
    const names = () => layers().map(layer => layer.source.name)
    assert.deepEqual(names(), ['face', 'recovered-earwear-2', 'recovered-earwear-3'])
    // Over the piece, its layer named otherwise: drawn straight over it, as the step stacks it.
    live.previewEdits({ added: [clip('headwear:star', { above: 'earwear:drop@l' })] })
    assert.deepEqual(names(), ['face', 'recovered-earwear-2', 'recovered-earwear-3', 'headwear:star'])
    live.previewEdits({ added: [clip('headwear:star', { above: undefined, below: 'earwear:drop@l' })] })
    assert.deepEqual(names(), ['face', 'recovered-earwear-2', 'headwear:star', 'recovered-earwear-3'])
    // Over the coarse class: over the layer naming no piece, not over the piece of that class.
    live.previewEdits({ added: [clip('headwear:star', { above: 'earwear' })] })
    assert.deepEqual(names(), ['face', 'recovered-earwear-2', 'headwear:star', 'recovered-earwear-3'])
    // Mounted on the piece: the step finds what it is worn on, and its group is that layer's.
    live.previewEdits({ added: [clip('objects:charm', { mount: 'earwear:drop@l', above: 'earwear:drop@l' })] })
    assert.deepEqual(names(), ['face', 'recovered-earwear-2', 'recovered-earwear-3', 'objects:charm'])
    assert.equal(layers()[3].source.group, 'head')
    // Named as the piece the package has: the step skips it (`exists`), so it is drawn as nothing.
    live.previewEdits({ added: [clip('earwear:drop@l', { above: 'face' })] })
    assert.deepEqual(names(), ['face', 'recovered-earwear-2', 'recovered-earwear-3'])
    // An addition names its piece, as the step writes it: the coarse class after it is still only the layer naming none.
    live.previewEdits({ added: [clip('earwear:new@l', { above: 'earwear:drop@l' }), clip('objects:pin', { above: 'earwear' })] })
    assert.deepEqual(names(), ['face', 'recovered-earwear-2', 'objects:pin', 'recovered-earwear-3', 'earwear:new@l'])
    assert.equal(layers()[4].source.piece, 'earwear:new@l')
    // ...and is no layer of its coarse class to stack over or be mounted on: no layer of `headwear` names none.
    live.previewEdits({ added: [clip('headwear:star'), clip('objects:pin', { above: 'headwear' }), clip('objects:charm', { mount: 'headwear' })] })
    assert.deepEqual(names(), ['face', 'headwear:star', 'recovered-earwear-2', 'recovered-earwear-3'])
  }
  finally {
    player.dispose()
    restore()
  }
})

test('on a version 9 package an addition the piece table has no room for, or already lists, is drawn as nothing', async () => {
  // The table lists 127 pieces with the drop: room for one more.
  const listed = Array.from({ length: 126 }, (_, index) => `objects:p${index}x`)
  const { restore, player, live, layers } = await stage(piecesPackage(listed))
  try {
    const names = () => layers().map(layer => layer.source.name)
    live.previewEdits({ added: [clip('headwear:star'), clip('headwear:moon')] })
    assert.deepEqual(names(), ['face', 'headwear:star', 'recovered-earwear-2', 'recovered-earwear-3'], 'the second would pass 128 (`too-many-pieces`)')
    // A piece the table lists with no layer is there already (`exists`).
    live.previewEdits({ added: [clip('objects:p3x', { mount: 'face' })] })
    assert.deepEqual(names(), ['face', 'recovered-earwear-2', 'recovered-earwear-3'])
  }
  finally {
    player.dispose()
    restore()
  }
})

test('on a figure whose top is split into pieces, an addition rides the surface they draw, as a package\'s layer does', async () => {
  const cases = JSON.parse(readFileSync(new URL('../../contracts/figure_package_conformance.json', import.meta.url), 'utf8'))
  const v8 = structuredClone(cases.packages.v8)
  const [face] = v8.layers
  // The shirt, and a bow split out of it on the same rectangle: one surface (docs/format.md §5.14.5).
  const top = (name: string, at: number, piece: string) => ({
    ...face, name, role: 'topwear', group: 'body', x: 10, y: 80, w: 80, h: 40, atlas: { x: 0, y: 0.5 + at * 0.2, w: 0.4, h: 0.15 }, piece,
  })
  const playback = { ...v8, version: 9, layers: [top('topwear:shirt', 0, 'topwear:shirt'), top('topwear:bow', 1, 'topwear:bow'), face] }
  const { restore, player, live, layers } = await stage(playback)
  try {
    const [shirt, bow] = layers()
    assert.deepEqual([shirt.source.name, bow.source.name], ['topwear:shirt', 'topwear:bow'])
    assert.equal(bow.attachment ?? null, null, 'the pieces of the surface ride nothing')
    for (const mount of ['topwear:bow', 'torso']) {
      live.previewEdits({ added: [clip('objects:pin', { mount, above: 'topwear:bow', x: 50, y: 90 })] })
      const pin = layers().find(layer => layer.source.name === 'objects:pin')!
      assert.equal(pin.attachment?.hostSource, shirt.source, mount)
      assert.ok(shirt.attachmentDependents?.includes(pin), mount)
    }
  }
  finally {
    player.dispose()
    restore()
  }
})

test('a layer naming a piece the table does not list is that piece; on a version 8 package a layer names none', async () => {
  // No table: the drop is found by its layer's `piece` alone.
  {
    const { restore, player, live, layers } = await stage({ ...piecesPackage(), pieces: undefined } as Anime25DPlaybackDocument)
    try {
      const names = () => layers().map(layer => layer.source.name)
      live.previewEdits({ added: [clip('earwear:drop@l', { above: 'face' })] })
      assert.deepEqual(names(), ['face', 'recovered-earwear-2', 'recovered-earwear-3'], 'exists')
      live.previewEdits({ added: [clip('headwear:star', { above: 'earwear:drop@l' })] })
      assert.deepEqual(names(), ['face', 'recovered-earwear-2', 'recovered-earwear-3', 'headwear:star'])
    }
    finally {
      player.dispose()
      restore()
    }
  }
  // Version 8: `piece` and the table mean nothing (carried under other names), as the step reads them.
  {
    const listed = Array.from({ length: 127 }, (_, index) => `objects:p${index}x`)
    const { restore, player, live, layers } = await stage({ ...piecesPackage(listed), version: 8 } as Anime25DPlaybackDocument)
    try {
      const names = () => layers().map(layer => layer.source.name)
      live.previewEdits({ added: [clip('headwear:star', { above: 'earwear:drop@l' })] })
      assert.deepEqual(names(), ['face', 'recovered-earwear-2', 'recovered-earwear-3'], 'no layer is the piece')
      live.previewEdits({ added: [clip('headwear:star', { above: 'earwear' })] })
      assert.deepEqual(names(), ['face', 'recovered-earwear-2', 'recovered-earwear-3', 'headwear:star'], 'over every earring')
      assert.equal(layers()[3].source.piece, undefined, 'it names no piece')
      // Neither the table's ids nor its size count.
      live.previewEdits({ added: [clip('earwear:drop@l'), clip('objects:p3x', { mount: 'face' })] })
      assert.deepEqual(names(), ['face', 'objects:p3x', 'earwear:drop@l', 'recovered-earwear-2', 'recovered-earwear-3'])
    }
    finally {
      player.dispose()
      restore()
    }
  }
})
