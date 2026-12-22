import type { Arm3DPose } from '../arm3d/arm3dMotion'
import assert from 'node:assert/strict'
import test from 'node:test'
import { arm3DBoneAt, arm3DCarried, arm3DFolded, arm3DOnUpperArm } from '../arm3d/arm3dCarry'
import { resolveAnime25DLayerSemantics } from '../package/anime25dLayerSemantics'
import { carriedPieces } from './armCarried'

function piece(name: string, role: string, x: number, more: object = {}) {
  return { source: resolveAnime25DLayerSemantics({ name, role, x, y: 100, w: 10, h: 20, ...more } as never) }
}

test('what an arm wears goes with it: mounted on it, on what it wears, or on either arm, the nearer', () => {
  const layers = [
    piece('handwear-L', 'handwear', 200, { side: 'L' }),
    piece('handwear-R', 'handwear', 0, { side: 'R' }),
    piece('objects:charm', 'objects', 230, { mount: 'objects:band' }),
    piece('objects:band', 'objects', 205, { mount: 'handwear@l' }),
    piece('objects:ring', 'objects', 20, { mount: 'handwear' }),
    piece('objects:brooch', 'objects', 100, { mount: 'torso' }),
    piece('objects:loose', 'objects', 210),
    // (Worn on some object, not all of them the arm's.)
    piece('objects:tag', 'objects', 210, { mount: 'objects' }),
  ]
  const { L, R } = carriedPieces(layers)
  // (The charm goes by where the band it hangs from is.)
  assert.deepEqual(L.map(({ layer, x, y }) => [layer.source.name, x, y]), [['objects:charm', 210, 110], ['objects:band', 210, 110]])
  assert.deepEqual(R.map(({ layer }) => layer.source.name), ['objects:ring'])
  assert.deepEqual(carriedPieces(layers.slice(2)), { L: [], R: [] })
})

test('a piece turns with the bone it lies on, as long along it as the bone is seen and as wide as it was', () => {
  const hand = (x: number, y: number, ux: number, uy: number) => Array.from({ length: 21 }, (_, i) => [x + ux * i, y + uy * i, 0] as [number, number, number])
  const hanging: Arm3DPose = { s: [0, 0, 0], e: [0, 100, 0], w: [0, 200, 0], hand: hand(0, 200, 0, 2) }
  const raised: Arm3DPose = { s: [0, 0, 0], e: [0, 100, 0], w: [50, 100, 80], hand: hand(50, 100, 2, 0) }
  assert.deepEqual(arm3DBoneAt(5, 40, hanging), [0, 1])
  assert.deepEqual(arm3DBoneAt(5, 190, hanging), [1, 2])
  assert.equal(arm3DOnUpperArm([0, 1]), true)
  assert.equal(arm3DOnUpperArm([1, 2]), false)
  const at = (m: readonly number[], x: number, y: number) => [m[0] * x + m[1] * y + m[2], m[3] * x + m[4] * y + m[5]].map(v => Math.round(v * 1e6) / 1e6 + 0)
  const fore = arm3DCarried([1, 2], hanging, raised)
  // Half as long to the eye as it hung; what lay 10 beside it lies 10 beside it.
  assert.deepEqual([at(fore, 0, 100), at(fore, 0, 200), at(fore, 10, 100)], [[0, 100], [50, 100], [0, 90]])
  assert.deepEqual(at(arm3DCarried([0, 1], hanging, raised), 7, 33), [7, 33])
  // Pointing at the eye it is still drawn, 0.35 as long.
  const end: Arm3DPose = { ...raised, w: [0, 100, 100] }
  assert.deepEqual(at(arm3DCarried([1, 2], hanging, end), 0, 200), [0, 135])
  assert.deepEqual([arm3DFolded(hanging), arm3DFolded(raised)], [false, true])
})
