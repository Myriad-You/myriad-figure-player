import type { Anime25DPlaybackLayer } from '../package/types'
import type { Anime25DRenderFrame } from '../render/renderer'
import assert from 'node:assert/strict'
import test from 'node:test'
import { drawnFor } from '../edit/editPreview'
import { bendHanging, EarwearPhysics } from './earwearPhysics'
import { partChainsOf } from './partChains'
import { splitHangingParts } from './partSplit'
import { pieceMaterialOf, PiecePhysics } from './piecePhysics'

type ChainLayer = Parameters<typeof partChainsOf>[0][number]

const frame: Anime25DRenderFrame = { viewWidth: 200, viewHeight: 300, bodyPivotX: 0, bodyPivotY: 0, bodyRotationCosine: 1, bodyRotationSine: 0, bodyBendHeight: 0, time: 0, eyeCry: 0 }
const identity = () => Float32Array.of(1, 0, 0, 0, 1, 0, 0, 0, 1)

/** A strip hanging from (50, 0) to (50, 200): two columns, a vertex every 10 px down. */
function strip(name: string, fields: Partial<ChainLayer> = {}): ChainLayer {
  const points: number[] = []
  const indices: number[] = []
  for (let y = 0; y <= 200; y += 10) points.push(45, y, 55, y)
  for (let k = 0; k < 20; k++) indices.push(2 * k, 2 * k + 1, 2 * k + 2, 2 * k + 1, 2 * k + 3, 2 * k + 2)
  const rest = new Float32Array(points)
  return { source: { name } as Anime25DPlaybackLayer, rest, deformed: rest.slice(), indices: new Uint16Array(indices), layerTransform: identity(), attachment: null, ...fields } as ChainLayer
}

function rope(layer: ChainLayer): PiecePhysics {
  const part = { name: 'x', layer: 'x', separate: true, box: [45, 0, 55, 200] as [number, number, number, number], anchor: [50, 0] as [number, number], bone: 'chest', motion: 'dangle' as const, material: 'silk', stiffness: 0.3, weight: 0.3 }
  return new PiecePhysics('rope', pieceMaterialOf(part, 'rope'), layer.rest, Array.from({ length: layer.rest.length / 2 }, (_, i) => i), [50, 0], 300)
}

function near(a: readonly number[], b: readonly number[], within: number, what: string): void {
  assert.ok(Math.hypot(a[0]! - b[0]!, a[1]! - b[1]!) < within, `${what}: ${a} vs ${b}`)
}

test('a garment piece gives its own chain, at rest and where it swung to, the body\'s lean with it', () => {
  const layer = strip('topwear:cord')
  layer.piecePhysics = rope(layer)
  const before = partChainsOf([layer], 'topwear:cord', frame)!
  assert.equal(before.source, 'automatic')
  assert.equal(before.rest.length, 1)
  assert.equal(before.rest[0]!.length, 6)
  near(before.rest[0]![0]!, [50, 0], 1e-3, 'root')
  assert.deepEqual(before.now, before.rest, 'never stepped: as at rest')
  // The garment gathers speed to the right.
  for (let f = 0; f <= 6; f++) {
    layer.deformed.set(layer.rest.map((v, i) => (i % 2 ? v : v + f * f)))
    layer.piecePhysics.apply(f / 30, true, false, layer.rest, layer.deformed, layer.layerTransform)
  }
  const { rest, now } = partChainsOf([layer], 'topwear:cord', frame)!
  assert.deepEqual(rest, before.rest, 'the rest pose does not move')
  near(now[0]![0]!, [86, 0], 0.01, 'the root rides the garment')
  assert.ok(now[0]![5]![0] < 82, `the tip lags: ${now[0]![5]}`)
  // The chain is where the cloth is drawn.
  near(rest[0]![5]!, [45, 200], 1e-3, 'its tip is the drawing\'s farthest corner')
  near(now[0]![5]!, [layer.deformed[80]!, layer.deformed[81]!], 0.01, 'and goes with it')
  // Leaned a quarter turn about the canvas's corner.
  const leaned = partChainsOf([layer], 'topwear:cord', { ...frame, bodyRotationCosine: 0, bodyRotationSine: 1 })!
  now[0]!.forEach(([x, y], i) => near(leaned.now[0]![i]!, [-y, x], 1e-3, `joint ${i} leans with the body`))
  assert.deepEqual(partChainsOf([layer], 'topwear:cord', null)!.now, rest, 'no frame drawn yet')
})

test('a pendulum is one chain of two joints, where its drawing swings them, whole or bent from its cut', () => {
  const attachment = { x: 50, y: 0 } as ChainLayer['attachment']
  for (const bent of [false, true]) {
    const layer = strip('earwear:drop', { attachment, earwearPhysics: new EarwearPhysics(200, 300, 1) })
    const host = identity()
    for (let f = 0; f <= 6; f++) {
      host[6] = f * f
      layer.layerTransform.set(host)
      layer.earwearPhysics!.apply(attachment!, layer.layerTransform, f / 30, 0, 0, true)
    }
    const swung = layer.layerTransform.slice()
    if (bent) {
      const weights = Float32Array.from({ length: layer.rest.length / 2 }, (_, i) => Math.min(1, layer.rest[i * 2 + 1]! / 100))
      bendHanging(weights, host, swung, layer.rest, layer.deformed, layer.rest)
      layer.layerTransform.set(host)
    }
    const { rest, now } = partChainsOf([layer], 'earwear:drop', frame)!
    assert.deepEqual(rest, [[[50, 0], [50, 200]]])
    near(now[0]![0]!, [86, 0], 0.01, 'it hangs from its host')
    near(now[0]![1]!, [swung[0]! * 50 + swung[3]! * 200 + swung[6]!, swung[1]! * 50 + swung[4]! * 200 + swung[7]!], 0.01, 'its foot swung')
    assert.ok(now[0]![1]![0] < 82, `and lags: ${now[0]![1]}`)
  }
})

test('a piece never stepped goes as its layer does; a head ornament\'s chain hangs from where it starts to hang', () => {
  const cord = strip('bottomwear:skirt')
  cord.piecePhysics = rope(cord)
  cord.layerTransform[6] = 7
  const still = partChainsOf([cord], 'bottomwear:skirt', { ...frame, bodyRotationCosine: 0, bodyRotationSine: 1 })!
  still.rest[0]!.forEach(([x, y], i) => near(still.now[0]![i]!, [-y, x + 7], 1e-3, `joint ${i}`))
  const pin = strip('headwear:pin', { attachment: { x: 50, y: 0 } as ChainLayer['attachment'], earwearPhysics: new EarwearPhysics(140, 300, 1, undefined, { x: 52, y: 60 }) })
  assert.deepEqual(partChainsOf([pin], 'headwear:pin', frame)!.rest, [[[52, 60], [52, 200]]])
})

test('a pair in one layer gives both halves; a charm cut out of a layer, a still layer and an unknown name give none', () => {
  const whole = { name: 'earwear' } as Anime25DPlaybackLayer
  const half = (name: string, x: number) => {
    const layer = strip(name, { attachment: { x, y: 0 } as ChainLayer['attachment'], earwearPhysics: new EarwearPhysics(200, 300, 1) })
    drawnFor(layer.source, whole)
    return layer
  }
  assert.deepEqual(partChainsOf([half('earwear@l', 46), half('earwear@r', 54)], 'earwear', frame)!.rest.map(([root]) => root), [[46, 0], [54, 0]])
  assert.equal(partChainsOf([strip('topwear')], 'topwear', frame), null)
  assert.equal(partChainsOf([strip('topwear')], 'nothing', frame), null)
  // A gold drop on a clear layer with a band across its top: the player cuts it out of the choker.
  const pixels = new Uint8ClampedArray(60 * 40 * 4)
  for (let y = 0; y < 40; y++) {
    for (let x = 0; x < 60; x++) {
      const gold = x >= 16 && x < 24 && y >= 14 && y < 30
      if (gold || y < 16) pixels.set(gold ? [210, 160, 40, 255] : [240, 170, 190, 255], (y * 60 + x) * 4)
    }
  }
  const choker = { name: 'neckwear', role: 'neckwear', x: 100, y: 100, w: 60, h: 40, atlas: { x: 0, y: 0, w: 0.1, h: 0.1 } } as Anime25DPlaybackLayer
  const [cut] = splitHangingParts([choker], { version: 1, source: 'ai-vision', parts: [{
    name: 'pendant', layer: 'neckwear', separate: false, box: [114, 112, 126, 132], anchor: [120, 112], bone: 'neck', motion: 'dangle', material: 'metal', stiffness: 0.6, weight: 0.5,
  }] }, { width: 1000, height: 1000 }, () => ({ pixels, width: 60, height: 40 }))
  drawnFor(cut!.source, choker)
  const charm = { ...half('', 120), source: cut!.source }
  assert.ok(charm.earwearPhysics, 'it swings')
  assert.equal(partChainsOf([charm], 'neckwear', frame), null)
})
