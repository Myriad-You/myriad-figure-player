import type { Arm3DPose } from '../arm3d/arm3dMotion'
import assert from 'node:assert/strict'
import test from 'node:test'
import { arm3DBoneAt, arm3DCarried, arm3DFolded, arm3DOnUpperArm, arm3DWornHanging, arm3DWornNow } from '../arm3d/arm3dCarry'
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

test('a piece put on the raised arm hangs where it is drawn there again, on the bone it will go with', () => {
  const hand = (x: number, y: number, ux: number, uy: number) => Array.from({ length: 21 }, (_, i) => [x + ux * i, y + uy * i, 0] as [number, number, number])
  const hanging: Arm3DPose = { s: [0, 0, 0], e: [0, 100, 0], w: [0, 200, 0], hand: hand(0, 200, 0, 2) }
  // The upper arm hangs, the forearm goes up and out from the elbow, half as long to the eye.
  const pose: Arm3DPose = { s: [0, 0, 0], e: [0, 100, 0], w: [30, 60, 86], hand: hand(30, 60, 0.6, -0.8) }
  // The body leans about a point below, more further up.
  const lean = (x: number, y: number): [number, number] => {
    const angle = 0.12 * Math.min(1, Math.max(0, (300 - y) / 300))
    return [x * Math.cos(angle) - (y - 300) * Math.sin(angle), 300 + x * Math.sin(angle) + (y - 300) * Math.cos(angle) - 3]
  }
  for (const wearing of [{ hanging, pose, lean: (x: number, y: number) => [x, y] as const }, { hanging, pose, lean }]) {
    // On the forearm, on the upper arm.
    for (const [x, y, bone] of [[4, 150, 1], [-3, 40, 0], [0, 190, 1]]) {
      const now = arm3DWornNow(x, y, wearing)
      assert.equal(now.bone, bone)
      const back = arm3DWornHanging(now.x, now.y, wearing, bone)
      assert.ok(Math.hypot(back.x - x, back.y - y) < 1e-4, `${back.x} ${back.y}`)
      assert.deepEqual([back.bone, Math.abs(back.turn - now.turn) < 1e-6, Math.abs(back.stretch - now.stretch) < 1e-6], [bone, true, true])
    }
    // Wherever it is put, it is drawn there, but past the outside of the bend.
    for (let x = -40; x <= 60; x += 7) {
      for (let y = -20; y <= 120; y += 7) {
        const back = arm3DWornHanging(x, y, wearing)
        const now = arm3DWornNow(back.x, back.y, wearing)
        assert.equal(now.bone, back.bone)
        if (y < 80) assert.ok(Math.hypot(now.x - x, now.y - y) < 1e-4, `${x},${y}: ${now.x},${now.y}`)
      }
    }
  }
  const flat = { hanging, pose, lean: (x: number, y: number) => [x, y] as const }
  // From straight down to up and to the right: turned by most of a half turn against x to y; half as long.
  const fore = arm3DWornNow(0, 150, flat)
  assert.ok(Math.abs(fore.turn - (Math.atan2(-40, 30) - Math.PI / 2)) < 1e-9 && Math.abs(fore.stretch - 0.5) < 1e-9, JSON.stringify(fore))
  // Between the two either may bring it there: the one it was on, else the nearer; one that cannot is not kept.
  const [x, y] = [12, 62]
  assert.deepEqual([arm3DWornHanging(x, y, flat, 0).bone, arm3DWornHanging(x, y, flat, 1).bone, arm3DWornHanging(x, y, flat).bone], [0, 1, 0])
  assert.equal(arm3DWornHanging(25, 67, flat, 5).bone, 1)
  // Past the outside of the bend, as near as any place that hangs is drawn there: no further for being dragged further out.
  for (const [ox, oy] of [[-8, 108], [-20, 120], [-40, 140], [-60, 125]]) {
    const near = (hx: number, hy: number) => { const it = arm3DWornNow(hx, hy, flat); return Math.hypot(it.x - ox, it.y - oy) }
    let least = Infinity
    for (let hx = -120; hx <= 120; hx++) {
      for (let hy = -40; hy <= 260; hy++) least = Math.min(least, near(hx, hy))
    }
    const put = arm3DWornHanging(ox, oy, flat)
    assert.ok(near(put.x, put.y) < least + 0.5, `${ox},${oy}: ${near(put.x, put.y)} of ${least}`)
  }
  assert.ok(arm3DWornHanging(1.7e308, -1.7e308, flat), 'however far off, it comes to an end')
  // A corner of a piece goes with its piece's bone, not the one it is itself nearest.
  assert.deepEqual([arm3DWornNow(5, 95, flat).bone, arm3DWornNow(5, 95, flat, 1).bone], [0, 1])
})
