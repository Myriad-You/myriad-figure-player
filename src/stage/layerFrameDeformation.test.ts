import assert from 'node:assert/strict'
import test from 'node:test'
import { onGpu } from '../pose/poseFrame'
import { settleDependentLayers } from './layerFrameDeformation'

type Settle = Parameters<typeof settleDependentLayers>

/** A piece cut out of its host, its host still, swung `by` px across or down (`axis`), and what the GPU has of it: sent as the stage sends it. */
function hanging(axis: 0 | 1 = 0) {
  const rest = Float32Array.of(50, 40, 50, 160)
  let by = 0
  const binding = { rest: null, input: {} }
  const layer = {
    source: { name: 'x', role: 'objects' }, frameOpacity: 1, rest, deformed: rest.slice(), uploaded: undefined as Float32Array | undefined,
    hangBend: Float32Array.of(0, 1), geometryDirty: false, layerTransform: new Float32Array(9),
    // Its host's two points under its anchor, where they lie at rest.
    attachment: { x: 50, y: 40, origin: { x: 0, y: 0 }, tangent: { x: 0, y: 0 }, binding, meshSamples: [point(50, 40), point(51, 40)] },
    earwearPhysics: { apply: (_: unknown, m: Float32Array) => { m[6 + axis]! += by } },
  }
  const buffer = rest.slice()
  let sent = 0
  return {
    layer, buffer,
    get sent() { return sent },
    frame(to: number) {
      by = to
      settleDependentLayers([layer] as unknown as Settle[0], {} as Settle[1], 0, { physics: true } as Settle[3])
      if (!layer.geometryDirty) return
      buffer.set(layer.deformed)
      layer.uploaded = layer.deformed.slice()
      layer.geometryDirty = false
      sent++
    },
  }
}

/** A host that keeps still, sampled at (x, y). */
function point(x: number, y: number) {
  const rest = Float32Array.of(x, y, x + 10, y, x, y + 10)
  return { mesh: { rest, deformed: rest }, indices: [0, 1, 2], weights: [1, 0, 0], x, y }
}

for (const axis of [0, 1] as const) {
  test(`a piece that swings slowly ${axis ? 'down' : 'across'} is drawn where it has got to`, () => {
    const piece = hanging(axis)
    // 0.0004 px a frame.
    for (let i = 1; i <= 300; i++) {
      piece.frame(i * 0.0004)
      assert.deepEqual(piece.buffer, piece.layer.deformed, `frame ${i}`)
      assert.deepEqual(onGpu(piece.layer as never), piece.buffer)
    }
    assert.ok(Math.abs(piece.buffer[2 + axis]! - piece.layer.rest[2 + axis]! - 0.12) <= 1e-4, 'where it went')
  })
}

test('one that hangs still is not sent', () => {
  const piece = hanging()
  for (let i = 0; i < 60; i++) piece.frame(0)
  assert.equal(piece.sent, 0)
  for (let i = 0; i < 60; i++) piece.frame(3.1)
  assert.equal(piece.sent, 1)
  for (let i = 0; i < 60; i++) piece.frame(0)
  assert.equal(piece.sent, 2, 'back where it lay, which is not where it was last sent')
})

test('what is worn on a swinging piece drawn over it goes with it that same frame', () => {
  const { layer: host } = hanging()
  const swung = { ...host, hangBend: null, earwearPhysics: { apply: (_: unknown, m: Float32Array) => { m[6]! += 7 } } }
  const rest = Float32Array.of(50, 40, 60, 40, 50, 50)
  const mesh = { rest, deformed: rest, transform: swung.layerTransform }
  const on = (x: number, weights: number[]) => ({ mesh, indices: [0, 1, 2], weights, x, y: 40 })
  const pin = {
    ...host, hangBend: null, earwearPhysics: null, layerTransform: new Float32Array(9), attachmentHosts: [swung],
    attachment: { ...host.attachment, origin: { x: 0, y: 0 }, tangent: { x: 0, y: 0 }, meshSamples: [on(50, [1, 0, 0]), on(51, [0.9, 0.1, 0])] },
  }
  settleDependentLayers([pin, swung] as unknown as Settle[0], {} as Settle[1], 0, { physics: true } as Settle[3])
  assert.equal(pin.layerTransform[6], 7)
})
