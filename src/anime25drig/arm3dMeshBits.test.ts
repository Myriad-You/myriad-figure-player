import type { Arm3DPose, Arm3DShape } from './arm3dMotion'
import type { Anime25DArmModel } from './types'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import test from 'node:test'
import { arm3DHandMesh, arm3DPalmAsModelled, arm3DSleeveMesh, arm3DWristMesh } from './arm3dMesh'
import { Arm3DMotion, arm3DShape, liftForearm } from './arm3dMotion'

// The arm's meshes are held to their bits: what they give is what is drawn, and a change of the order of one
// floating-point step moves a pixel somewhere. This hash is of every number the three meshes return over a fixed
// set of arms and poses; it was the same before and after the loops were rewritten to do less per frame. A change
// here that is meant to move the drawing changes the hash with it, and says so.
const MESH_BITS = '7abe9eadca6332c5a534070b171f1c0ccf34e4efcde0bad07e1cdd0b72585bad'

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
    { ...base, shortSleeve: 0.4 },
    { ...base, cuff: 0.1 },
    { ...base, restBand: [0.3, 0.4] },
    { ...base, drawnRadius: base.radius.map(r => r * 1.3) },
    { ...base, restFore: base.fore, worn: true, shortSleeve: 0.35 },
  ]
  let seed = 12345
  const random = () => {
    seed = (seed * 1664525 + 1013904223) >>> 0
    return seed / 4294967296
  }
  const hash = createHash('sha256')
  let meshes = 0
  const take = (mesh: object) => {
    meshes += 1
    for (const [name, value] of Object.entries(mesh).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))) {
      hash.update(`${name}:`)
      if (Array.isArray(value) || ArrayBuffer.isView(value)) {
        const numbers = Float64Array.from(value as ArrayLike<number>)
        hash.update(`${numbers.length};`)
        hash.update(new Uint8Array(numbers.buffer))
      }
      else if (typeof value === 'number') {
        hash.update(new Uint8Array(Float64Array.of(value).buffer))
      }
      else {
        hash.update(String(value))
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
      take(arm3DSleeveMesh(d, p, rest, px, near))
      take(arm3DWristMesh(d, p, rest))
      take(arm3DHandMesh(d, p, null))
      take(arm3DHandMesh(d, p, arm3DPalmAsModelled(p.hand, null)))
    }
  }
  assert.equal(meshes, 1920)
  assert.equal(hash.digest('hex'), MESH_BITS)
})
