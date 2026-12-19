import type { Anime25DPlaybackLayer } from '../package/types'
import type { Anime25DRenderableLayer } from '../render/renderer'
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { applyEditPreview, drawnFor, packageLayerOf } from './editPreview'

function source(name: string): Anime25DPlaybackLayer {
  return { name, role: 'earwear', depth: 1, group: 'head', phys: null, fade: null, side: null, x: 0, y: 0, w: 10, h: 10, atlas: { x: 0, y: 0, w: 0.1, h: 0.1 }, strands: [] }
}

function drawn(layer: Anime25DPlaybackLayer, followers: Anime25DRenderableLayer[] = []): Anime25DRenderableLayer {
  return { source: layer, vao: null, indexCount: 0, layerTransform: new Float32Array(9), frameOpacity: 1, renderKind: 'ordinary', retainWhenHidden: false, cryDirection: 0, followers }
}

test('a drawn layer the player made from a package layer answers for it', () => {
  const earring = source('recovered-earwear')
  const half = { ...earring, name: 'recovered-earwear-L', side: 'L' as const }
  drawnFor(half, earring)
  assert.equal(packageLayerOf(half), earring)
  assert.equal(packageLayerOf(earring), earring)
})

test('a preview marks the layers it names and their halves, and nothing else', () => {
  const bow = source('topwear:bow')
  const earring = source('recovered-earwear')
  const half = { ...earring, name: 'recovered-earwear-R', side: 'R' as const }
  drawnFor(half, earring)
  const glint = drawn(earring)
  const layers = [drawn(bow), drawn(half, [glint]), drawn(source('front-hair-1'))]
  applyEditPreview(layers, {
    hidden: ['recovered-earwear'],
    recolor: [{ layers: ['topwear:bow'], hue: 90, saturation: -50, lightness: 250 }],
    selected: ['topwear:bow'],
  })
  assert.equal(layers[1].editLook?.hidden, true, 'the half of a removed pair')
  assert.equal(glint.editLook, undefined, 'its glint goes where it goes, unmarked: a glint comes and goes')
  assert.equal(layers[2].editLook, undefined, 'the hair is drawn as ever')
  const look = layers[0].editLook
  assert.equal(look?.selected, true)
  assert.deepEqual([...look!.shift!], [0.25, -0.5, 1, 1], 'hue in turns, the rest as shares, held to their bounds')
  applyEditPreview(layers, null)
  assert.ok(layers.every(layer => layer.editLook === undefined))
})
