import type { Anime25DArmModel } from '../package/types'
import type { V3 } from './arm3dMath'
import type { Arm3DPose, Arm3DShape } from './arm3dMotion'
import assert from 'node:assert/strict'
import test from 'node:test'
import { palmRing } from './arm3dHandMesh'
import { add, cross, dot, len, mul, norm, sub } from './arm3dMath'
import { arm3DHandMesh, arm3DPalmAsModelled, arm3DSameFace, arm3DSleeveMesh, arm3DWristMesh } from './arm3dMesh'
import * as was from './arm3dMeshAsWas.fixture'
import { Arm3DMotion, arm3DShape, liftForearm } from './arm3dMotion'

// The arm's meshes are held to their bits: what they give is what is drawn, and a change of the order of one
// floating-point step moves a pixel somewhere. Each mesh is made here as it is made now and as it was before its
// loops were rewritten (the fixture), from the same arm and pose, and every number of the two is the same number.
// The two are compared on the machine the test runs on: the bits of a sine differ from one machine to another, so
// a hash written down here would hold on one of them only.

const hand: Array<[number, number]> = [[200, 420]]
for (const [dx, spread] of [[-40, -0.9], [-15, -0.3], [0, 0], [15, 0.3], [30, 0.6]] as const) {
  for (let j = 1; j <= 4; j += 1) hand.push([200 + dx + spread * 10 * j, 420 - (dx === -40 ? 15 : 40) - 22 * j])
}
const model: Anime25DArmModel = {
  upper: 230,
  fore: 280,
  radius: Array.from({ length: 24 }, (_, i) => 50 - i),
  cuff: 0.6,
  bare: 22,
  bareShift: 0,
  restEnd: 0.4,
  restReach: Array.from({ length: 24 }, () => [48, 48] as [number, number]),
  rest: { shoulder: [420, 620, 0], elbow: [400, 850, 0], wrist: [390, 1130, 0] },
  raised: { shoulder: [420, 620, 0], elbow: [200, 690, 40], wrist: [200, 420, 60] },
  hand,
  fingers: [9, 8, 8, 8, 7],
  fingerProfile: [],
  keyProfile: [],
  palmOutline: null,
  hiddenFingers: [],
  skin: [240, 210, 196],
  shade: [210, 170, 160],
  line: [90, 60, 60],
  handOutline: [],
  armOutline: [],
}

test('the arm\'s meshes give the same bits', () => {
  const base = arm3DShape(model, 100, 50)
  const shapes: Arm3DShape[] = [
    base,
    { ...base, restFore: base.fore },
    { ...base, restFore: base.fore, restCuff: 0.7 },
    { ...base, restCuff: 0.7 },
    { ...base, shortSleeve: 0.4 },
    { ...base, cuff: 0.1 },
    { ...base, restBand: [0.3, 0.4] },
    { ...base, drawnRadius: base.radius.map(r => r * 1.3) },
    { ...base, restFore: base.fore, worn: true, shortSleeve: 0.35 },
    // Drawn reaching further on one side than the other, and differently row by row.
    { ...base, restReach: base.restReach.map((_, i) => [40 + i, 62 - 1.5 * i] as [number, number]) },
    { ...base, restFore: base.fore, restCuff: 0.7, restReach: base.restReach.map((_, i) => [52 - i, 44 + (i % 5) * 3] as [number, number]) },
  ]
  let seed = 12345
  const random = () => {
    seed = (seed * 1664525 + 1013904223) >>> 0
    return seed / 4294967296
  }
  let meshes = 0
  let numbers = 0
  const same = (now: object, then: object, what: string) => {
    meshes += 1
    const a = now as Record<string, unknown>
    const b = then as Record<string, unknown>
    assert.deepEqual(Object.keys(a).sort(), Object.keys(b).sort(), `${what}: what the mesh carries`)
    for (const name of Object.keys(a)) {
      const x = a[name]
      const y = b[name]
      if (Array.isArray(x) || ArrayBuffer.isView(x)) {
        const xs = x as ArrayLike<unknown>
        const ys = y as ArrayLike<unknown>
        assert.equal(xs.length, ys.length, `${what}: ${name} length`)
        for (let i = 0; i < xs.length; i += 1) {
          numbers += 1
          if (!Object.is(xs[i], ys[i])) assert.fail(`${what}: ${name}[${i}] is ${String(xs[i])}, was ${String(ys[i])}`)
        }
      }
      else if (!Object.is(x, y)) {
        assert.fail(`${what}: ${name} is ${String(x)}, was ${String(y)}`)
      }
    }
  }
  const motion = new Arm3DMotion(base, false)
  for (let n = 0; n < 240; n += 1) {
    const d = shapes[n % shapes.length]
    const key = motion.keyPose(n % 2, base.rest.s)
    const by = (size: number) => (random() - 0.5) * size
    const far = n % 7 === 0 ? 400 : 60
    let pose: Arm3DPose = {
      ...key,
      e: [key.e[0] + by(far), key.e[1] + by(far), key.e[2] + by(far)],
      w: [key.w[0] + by(far), key.w[1] + by(far), key.w[2] + by(far)],
      hand: key.hand.map(h => [h[0] + by(10), h[1] + by(10), h[2] + by(10)]),
    }
    if (n % 11 === 0) pose = key
    // A straight arm, and one folded back on its shoulder.
    if (n % 13 === 0) pose = { ...pose, w: [pose.e[0] + (pose.e[0] - pose.s[0]) * 1.2, pose.e[1] + (pose.e[1] - pose.s[1]) * 1.2, pose.e[2] + (pose.e[2] - pose.s[2]) * 1.2] }
    if (n % 17 === 0) pose = { ...pose, w: [pose.s[0] + by(5), pose.s[1] + by(5), pose.s[2] + 30] }
    const rest = [0, 1, random(), 0.0005, 0.999][n % 5]
    const px = [1, 2, 0.5][n % 3]
    const near = [undefined, 0, random() * 8 - 4, Math.PI, -Math.PI][n % 5]
    for (const p of [pose, liftForearm(d, pose)]) {
      const sleeve = arm3DSleeveMesh(d, p, rest, px, near)
      same(sleeve, was.arm3DSleeveMesh(d, p, rest, px, near), `sleeve ${n}`)
      // Made again in the same frame (as marking the upper arm may), with the twist it settled on.
      same(arm3DSleeveMesh(d, p, rest, px, rest >= 1 ? undefined : sleeve.twist), sleeve, `sleeve again ${n}`)
      same(arm3DWristMesh(d, p, rest), was.arm3DWristMesh(d, p, rest), `wrist ${n}`)
      same(arm3DHandMesh(d, p, null), was.arm3DHandMesh(d, p, null), `hand ${n}`)
      const palm = arm3DPalmAsModelled(p.hand, null)
      assert.deepEqual(palm, was.arm3DPalmAsModelled(p.hand, null), `palm ${n}`)
      same(arm3DHandMesh(d, p, palm), was.arm3DHandMesh(d, p, palm), `hand with its palm ${n}`)
    }
  }
  assert.equal(meshes, 2400)
  assert.ok(numbers > 10_000_000, `${numbers} numbers compared`)
})

test('none of the way between gestures a hand is the held one, to the bit; a hand whose knuckles drew in narrows its palm', () => {
  const shape = arm3DShape(model, 100, 50)
  const pose = new Arm3DMotion(shape, false).keyPose(1, shape.rest.s)
  const outline: Array<[number, number]> = Array.from({ length: 12 }, (_, i) => {
    const a = (i / 12) * 2 * Math.PI
    return [0.45 + 0.45 * Math.cos(a), 0.3 * Math.sin(a)]
  })
  const palm = arm3DPalmAsModelled(pose.hand, outline)
  assert.ok(palm)
  assert.deepEqual(arm3DHandMesh(shape, pose, palm, pose.hand, 0), arm3DHandMesh(shape, pose, palm))
  // All the way between, its joins closed up: the same vertices (the pictures baked for them still fit), placed otherwise.
  const between = arm3DHandMesh(shape, pose, palm, pose.hand, 1)
  assert.equal(between.pos.length, arm3DHandMesh(shape, pose, palm).pos.length)
  assert.notDeepEqual(between.pos, arm3DHandMesh(shape, pose, palm).pos)
  // The knuckles drawn in toward the middle finger's, as a hand turning from palm to back draws them.
  const h = pose.hand.map((q) => [...q] as V3)
  for (const j of [5, 13, 17]) {
    for (let k = 0; k < 4; k += 1) h[j + k] = h[j + k].map((c, x) => c + (h[9 + k][x] - c) * 0.6) as V3
  }
  const squeezed = { ...pose, hand: h }
  // (Both between gestures, the fingers the same: on the hand it was drawn on, the palm is not narrowed.)
  const plain = arm3DHandMesh(shape, squeezed, palm, h)
  const narrowed = arm3DHandMesh(shape, squeezed, palm, pose.hand)
  // The palm's vertices, past the fingers' (which are the same in both).
  let from = 0
  while (from < plain.pos.length && Object.is(plain.pos[from], narrowed.pos[from])) from += 1
  assert.ok(from < plain.pos.length)
  from -= from % 3
  const across = (m: { pos: ArrayLike<number> }) => {
    let lo = Infinity
    let hi = -Infinity
    for (let i = from; i < m.pos.length; i += 3) {
      lo = Math.min(lo, m.pos[i])
      hi = Math.max(hi, m.pos[i])
    }
    return hi - lo
  }
  assert.ok(across(narrowed) < across(plain), `${across(narrowed)} against ${across(plain)}`)
})

test('two hands show the same face when their knuckle lines turn the same way about the wrist', () => {
  const shape = arm3DShape(model, 100, 50)
  const hand = new Arm3DMotion(shape, false).keyPose(1, shape.rest.s).hand
  const mirrored = hand.map((q) => [2 * hand[0][0] - q[0], q[1], q[2]] as V3)
  assert.equal(arm3DSameFace(hand, hand), true)
  assert.equal(arm3DSameFace(hand, mirrored), false)
})

test('between gestures the palm keeps on a little past the knuckles of fingers curled out of it, closing the web', () => {
  const shape = arm3DShape(model, 100, 50)
  const pose = new Arm3DMotion(shape, false).keyPose(1, shape.rest.s)
  const h = pose.hand.map((q) => [...q] as V3)
  const n = norm(cross(sub(h[5], h[0]), sub(h[17], h[0])))
  // Each finger's bones turned straight out of the palm's plane.
  for (const j of [5, 9, 13, 17]) {
    const bone = len(sub(h[j + 1], h[j]))
    for (let k = 1; k < 4; k += 1) h[j + k] = add(h[j], mul(n, bone * k))
  }
  const outline: Array<[number, number]> = Array.from({ length: 12 }, (_, i) => {
    const a = (i / 12) * 2 * Math.PI
    return [0.45 + 0.6 * Math.cos(a), 0.3 * Math.sin(a)]
  })
  const u = sub(h[9], h[0])
  const r = len(u) * 0.085
  const reach = (between: number) => Math.max(...palmRing(h, n, outline, r, between).ring.map((q) => dot(sub(q, h[0]), u) / len(u)))
  const knuckles = Math.max(...[5, 9, 13, 17].map((j) => dot(sub(h[j], h[0]), u) / len(u)))
  assert.ok(reach(0) < knuckles + 0.1 * r, `held, ${reach(0) - knuckles} past the knuckles`)
  assert.ok(reach(1) > reach(0) + 0.5 * r, `between, ${reach(1) - reach(0)} further`)
})
