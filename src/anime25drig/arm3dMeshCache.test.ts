import type { Arm3DMesh } from './arm3dMesh'
import type { Arm3DPose, Arm3DShape } from './arm3dMotion'
import assert from 'node:assert/strict'
import test from 'node:test'
import * as was from './arm3dMeshAsWas.fixture'
import { Arm3DBuiltMeshes } from './arm3dMeshCache'
import { Arm3DMotion, arm3DShape, liftForearm } from './arm3dMotion'
import { armModel } from './armFigure.test-support'

// The meshes kept from one draw to the next are held to two things: one is handed back only for the very numbers it
// was built from (their bits: a last place, a zero's sign), and whatever is handed back is, number for number, what
// building it then and there gives. Built for comparison by the meshes' code as it was first written (the fixture).

/** Every number of `now` is the same number in `then`, and they carry the same things. */
function same(now: Arm3DMesh, then: Arm3DMesh, what: string): void {
  const a = now as unknown as Record<string, unknown>
  const b = then as unknown as Record<string, unknown>
  assert.deepEqual(Object.keys(a).sort(), Object.keys(b).sort(), `${what}: what the mesh carries`)
  for (const name of Object.keys(a)) {
    const x = a[name]
    const y = b[name]
    if (Array.isArray(x)) {
      const ys = y as unknown[]
      assert.equal(x.length, ys.length, `${what}: ${name} length`)
      for (let i = 0; i < x.length; i += 1) {
        if (!Object.is(x[i], ys[i])) assert.fail(`${what}: ${name}[${i}] is ${String(x[i])}, built anew ${String(ys[i])}`)
      }
    }
    else if (!Object.is(x, y)) {
      assert.fail(`${what}: ${name} is ${String(x)}, built anew ${String(y)}`)
    }
  }
}

/** The next number up from `x`: apart in its last place only. */
function nextUp(x: number): number {
  const bits = new BigUint64Array(new Float64Array([x]).buffer)
  bits[0] += 1n
  return new Float64Array(bits.buffer)[0]!
}

const shape = arm3DShape(armModel('L', 'wave'), 20, 75)
const copy = <T>(value: T): T => structuredClone(value)

/** The arm rising, a pose a frame (its forearm lifted clear as the view lifts it). */
function poses(count: number): Arm3DPose[] {
  const motion = new Arm3DMotion(shape, false)
  motion.wanted = true
  return Array.from({ length: count }, (_, i) => {
    motion.step((i + 1) / 60)
    return liftForearm(shape, motion.pose(shape.rest.s))
  })
}

test('a mesh kept is handed back for the very numbers it was built from, in whatever objects, and is what building anew gives', () => {
  const built = new Arm3DBuiltMeshes()
  const frames = poses(30)
  let kept = 0
  let last: { sleeve: Arm3DMesh, wrist: Arm3DMesh, hand: Arm3DMesh } | null = null
  let twist: number | undefined
  for (let n = 0; n < 120; n += 1) {
    // Each pose four times over: as it is, the same objects again, a copy of them, and again once its twist has settled.
    const pose = frames[n >> 2]!
    const again = n % 4 !== 0
    const [d, p] = n % 4 === 2 ? [copy(shape), copy(pose)] : [shape, pose]
    const rest = (n >> 2) % 5 === 0 ? 1 : 0.25
    const near = rest >= 1 ? undefined : twist
    const now = { sleeve: built.sleeve(d, p, rest, 0.5, near), wrist: built.wrist(d, p, rest), hand: built.hand(d, p, null) }
    same(now.sleeve, was.arm3DSleeveMesh(d, p, rest, 0.5, near), `sleeve ${n}`)
    same(now.wrist, was.arm3DWristMesh(d, p, rest), `wrist ${n}`)
    same(now.hand, was.arm3DHandMesh(d, p, null), `hand ${n}`)
    if (again) {
      assert.equal(now.wrist, last!.wrist, `wrist ${n} built again`)
      assert.equal(now.hand, last!.hand, `hand ${n} built again`)
      // The sleeve is asked for with the elbow's turn the last one came to (none where it hangs): the same turn from
      // the second asking on, and the sleeve kept from then.
      if (n % 4 >= 2 || rest >= 1) {
        assert.equal(now.sleeve, last!.sleeve, `sleeve ${n} built again`)
        kept += 1
      }
    }
    else if (last) {
      assert.notEqual(now.wrist, last.wrist)
      assert.notEqual(now.hand, last.hand)
      assert.notEqual(now.sleeve, last.sleeve)
    }
    twist = now.sleeve.twist
    last = now
  }
  assert.equal(kept, 66)
})

test('a number apart in its last place, a zero\'s sign, one input more or a shape changed where it is: the mesh is built again', () => {
  const pose = poses(12)[11]!
  const palm: Array<[number, number]> = [[1, 2], [3, 4], [5, 2]]
  /** Asked twice as it is (kept), then with `changed`: built again, and what building anew with that gives. */
  const check = (what: string, changed: (d: Arm3DShape, p: Arm3DPose, rest: number, px: number, near: number | undefined, palm: Array<[number, number]> | null) => { d?: Arm3DShape, p?: Arm3DPose, rest?: number, px?: number, near?: number | undefined, palm?: Array<[number, number]> | null }, parts: ReadonlyArray<'sleeve' | 'wrist' | 'hand'>, startNear: number | undefined = 0.5) => {
    const built = new Arm3DBuiltMeshes()
    const first = { d: copy(shape), p: copy(pose), rest: 0.25, px: 0.5, near: startNear, palm: copy(palm) as Array<[number, number]> | null }
    const ask = (of: typeof first) => ({ sleeve: built.sleeve(of.d, of.p, of.rest, of.px, of.near), wrist: built.wrist(of.d, of.p, of.rest), hand: built.hand(of.d, of.p, of.palm) })
    const one = ask(first)
    const two = ask(first)
    assert.deepEqual([two.sleeve === one.sleeve, two.wrist === one.wrist, two.hand === one.hand], [true, true, true], `${what}: kept as it is`)
    const next = { ...first, ...changed(first.d, first.p, first.rest, first.px, first.near, first.palm) }
    const three = ask(next)
    for (const part of ['sleeve', 'wrist', 'hand'] as const) {
      assert.equal(three[part] !== one[part], parts.includes(part), `${what}: the ${part} was ${parts.includes(part) ? 'kept' : 'built again'}`)
    }
    same(three.sleeve, was.arm3DSleeveMesh(next.d, next.p, next.rest, next.px, next.near), `${what}: sleeve`)
    same(three.wrist, was.arm3DWristMesh(next.d, next.p, next.rest), `${what}: wrist`)
    same(three.hand, was.arm3DHandMesh(next.d, next.p, next.palm), `${what}: hand`)
  }
  const all = ['sleeve', 'wrist', 'hand'] as const
  check('nothing', () => ({}), [])
  check('copies of the same numbers', (d, p, _r, _x, _n, pm) => ({ d: copy(d), p: copy(p), palm: copy(pm) }), [])
  check('the wrist a last place along', (_d, p) => ({ p: { ...p, w: [nextUp(p.w[0]), p.w[1], p.w[2]] } }), all)
  check('a fingertip a last place along', (_d, p) => ({ p: { ...p, hand: p.hand.map((q, i) => (i === 8 ? [q[0], nextUp(q[1]), q[2]] : q)) } }), all)
  // The shoulder's depth is a zero: its sign is another number.
  assert.ok(Object.is(pose.s[2], 0))
  check('a zero\'s sign', (_d, p) => ({ p: { ...p, s: [p.s[0], p.s[1], -0] } }), all)
  check('how far it hangs, a last place', (_d, _p, rest) => ({ rest: nextUp(rest) }), ['sleeve', 'wrist'])
  check('the pixel\'s size', () => ({ px: nextUp(0.5) }), ['sleeve'])
  check('the elbow\'s turn, a last place', (_d, _p, _r, _x, near) => ({ near: nextUp(near!) }), ['sleeve'])
  check('the elbow\'s turn none for zero', () => ({ near: undefined }), ['sleeve'], 0)
  check('the elbow\'s turn a zero\'s sign', () => ({ near: -0 }), ['sleeve'], 0)
  check('the palm\'s outline a last place', (_d, _p, _r, _x, _n, pm) => ({ palm: pm!.map(([x, y], i) => (i === 1 ? [nextUp(x), y] : [x, y]) as [number, number]) }), ['hand'])
  check('no palm outline', () => ({ palm: null }), ['hand'])
  check('a palm outline a point shorter', (_d, _p, _r, _x, _n, pm) => ({ palm: pm!.slice(0, 2) }), ['hand'])
  // The shape the arm is bound with is changed where it is from frame to frame (a bust's cuff and widths): the same object, other numbers.
  check('the shape\'s cuff changed in place', (d) => {
    d.cuff = nextUp(d.cuff)
    return {}
  }, all)
  check('a width of the sleeve changed in place', (d) => {
    d.radius[5] = nextUp(d.radius[5]!)
    return {}
  }, all)
  check('a point of the shape\'s rest changed in place', (d) => {
    d.rest.e[1] = nextUp(d.rest.e[1])
    return {}
  }, all)
  check('a pose changed in place', (_d, p) => {
    p.hand[20]![2] = nextUp(p.hand[20]![2])
    return {}
  }, all)
  check('the shape one thing more, though it is nothing', (d) => ({ d: { ...d, shortSleeve: undefined } }), all)
  check('a list for a typed array of the same numbers', (d) => ({ d: { ...d, radius: Float64Array.from(d.radius) as unknown as number[] } }), all)
})

test('inputs of the same numbers in order but laid out otherwise are other inputs', () => {
  const pose = poses(12)[11]!
  // Each differs from the one before it only in where its numbers and its other values lie, or what holds them.
  const extras: unknown[] = [
    [1, 2, 3],
    [[1, 2], 3],
    [[1], 2, 3],
    [1, [2, 3]],
    [[1, 2, 3]],
    [[1], [2], [3]],
    [[1], [2, 3]],
    [1, undefined, 2, 3],
    [undefined, 1, 2, 3],
    [1, 2, 3, undefined],
    [1, null, 2, 3],
    [1, '', 2, 3],
    [1, false, 2, 3],
    { a: 1, b: 2, c: 3 },
    { a: 1, c: 2, b: 3 },
    { a: 1, b: [2, 3] },
    { a: [1], b: [2, 3] },
    { a: [1, 2], b: [3] },
    { a: [1, 2], b: 3 },
    { a: 1, b: undefined, c: 2, d: 3 },
    { a: undefined, b: 1, c: 2, d: 3 },
    { a: { b: 1, c: 2 }, d: 3 },
    { a: { b: 1 }, c: 2, d: 3 },
    { a: { b: 1 }, c: [2, 3] },
    Float64Array.of(1, 2, 3),
    Float32Array.of(1, 2, 3),
    [Float64Array.of(1, 2), 3],
    ['1', 2, 3],
    [1n, 2, 3],
  ]
  const built = new Arm3DBuiltMeshes()
  const of = (extra: unknown) => ({ ...shape, extra }) as Arm3DShape
  for (const [at, extra] of extras.entries()) {
    for (const [other, was] of extras.entries()) {
      const before = built.wrist(of(was), pose, 0.25)
      assert.equal(built.wrist(of(structuredClone(was)), pose, 0.25), before, `${other}: kept`)
      const now = built.wrist(of(extra), pose, 0.25)
      assert.equal(now === before, at === other, `${other} then ${at}`)
    }
  }
})

test('not a number keeps a mesh as any number does; a shape holding what is not plain data is built every time', () => {
  const built = new Arm3DBuiltMeshes()
  const pose = poses(12)[11]!
  const off: Arm3DPose = { ...pose, hand: pose.hand.map((q, i) => (i === 20 ? [Number.NaN, q[1], q[2]] : q)) }
  const one = built.hand(shape, off, null)
  assert.equal(built.hand(copy(shape), copy(off), null), one)
  same(one, was.arm3DHandMesh(shape, off, null), 'hand with a point nowhere')
  for (const odd of [{ ...shape, extra: () => 1 }, { ...shape, extra: new Map() }, Object.assign(Object.create({ inherited: 1 }) as object, shape) as Arm3DShape]) {
    const first = built.wrist(odd as Arm3DShape, pose, 0.25)
    assert.notEqual(built.wrist(odd as Arm3DShape, pose, 0.25), first)
    same(first, was.arm3DWristMesh(odd as Arm3DShape, pose, 0.25), 'wrist of a shape not plain')
  }
  // And the plain one after it is kept again.
  const plain = built.wrist(shape, pose, 0.25)
  assert.equal(built.wrist(shape, pose, 0.25), plain)
})
