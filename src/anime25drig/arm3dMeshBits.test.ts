import type { Arm3DPose, Arm3DShape } from './arm3dMotion'
import type { Anime25DArmModel } from './types'
import assert from 'node:assert/strict'
import test from 'node:test'
import { arm3DHandMesh, arm3DPalmAsModelled, arm3DSleeveMesh, arm3DWristMesh } from './arm3dMesh'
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
