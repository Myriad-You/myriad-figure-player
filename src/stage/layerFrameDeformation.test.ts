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

const apart = (a: ArrayLike<number>, b: ArrayLike<number>) => Math.max(...Array.from(a, (v, i) => Math.abs(v - b[i]!)))

for (const axis of [0, 1] as const) {
  test(`a piece that swings slowly ${axis ? 'down' : 'across'} is drawn where it has got to: sent by how far it is from what the GPU has, not from the frame before`, () => {
    const piece = hanging(axis)
    // 0.0004 px a frame, none of them one to send by itself.
    for (let i = 1; i <= 300; i++) {
      piece.frame(i * 0.0004)
      const off = apart(piece.buffer, piece.layer.deformed)
      assert.ok(off <= 1e-3, `frame ${i}: ${off} px from where it is`)
      assert.deepEqual(onGpu(piece.layer as never), piece.sent ? piece.buffer : piece.layer.rest)
    }
    assert.ok(Math.abs(piece.buffer[2 + axis]! - piece.layer.rest[2 + axis]! - 0.12) <= 1.1e-3, 'where it went')
    assert.ok(piece.sent > 60 && piece.sent < 150, `${piece.sent} sent of 300`)
  })
}

test('one that hangs still is not sent, nor one that only trembles', () => {
  const piece = hanging()
  for (let i = 0; i < 60; i++) piece.frame(0)
  assert.equal(piece.sent, 0)
  piece.frame(3)
  assert.equal(piece.sent, 1)
  for (let i = 0; i < 60; i++) piece.frame(3 + (i % 2 ? 0.0004 : -0.0004))
  assert.equal(piece.sent, 1)
})
