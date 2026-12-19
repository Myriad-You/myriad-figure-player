import type { V3 } from './arm3dMath'
import assert from 'node:assert/strict'
import test from 'node:test'
import { ARM3D_BUILDER, Arm3DMeshBuilder, tube } from './arm3dTube'

function line(rings: number): { points: V3[]; radii: number[]; vs: number[] } {
  return {
    points: Array.from({ length: rings }, (_, i): V3 => [10 + i * 3, 20 + i * 5, i * 0.5]),
    radii: Array.from({ length: rings }, (_, i) => 4 + (i % 3)),
    vs: Array.from({ length: rings }, (_, i) => i / (rings - 1)),
  }
}

test('a mesh comes out of its builder in arrays of its own, of just its length', () => {
  const builder = new Arm3DMeshBuilder()
  const { points, radii, vs } = line(6)
  tube(builder.begin(), points, radii, vs, 8)
  const mesh = builder.mesh()
  // Six rings of nine (the first of each round given again at its end), five strips of eight quads between them.
  assert.equal(mesh.pos.length, 6 * 9 * 3)
  assert.equal(mesh.nrm.length, 6 * 9 * 3)
  assert.equal(mesh.uv.length, 6 * 9 * 2)
  assert.equal(mesh.idx.length, 5 * 8 * 6)
  assert.ok(mesh.pos instanceof Float64Array && mesh.nrm instanceof Float64Array && mesh.uv instanceof Float64Array && mesh.idx instanceof Uint32Array)
  assert.deepEqual(Object.keys(mesh), ['pos', 'nrm', 'uv', 'idx'])
  assert.deepEqual([...mesh.idx.subarray(0, 6)], [0, 9, 1, 1, 9, 10])
  assert.ok(Math.max(...mesh.idx) < 6 * 9)
  for (let i = 0; i < mesh.nrm.length; i += 3) assert.ok(Math.abs(Math.hypot(mesh.nrm[i], mesh.nrm[i + 1], mesh.nrm[i + 2]) - 1) < 1e-12)

  // The next mesh is put together over the last in the builder; the last one's arrays are its own and stay.
  const kept = { pos: [...mesh.pos], nrm: [...mesh.nrm], uv: [...mesh.uv], idx: [...mesh.idx] }
  const other = line(4)
  tube(builder.begin(), other.points.map((p): V3 => [p[0] + 100, p[1] - 7, p[2]]), other.radii, other.vs, 8, true)
  const next = builder.mesh()
  // (Closed at its end: four more rings round the tip.)
  assert.equal(next.pos.length, (4 + 4) * 9 * 3)
  assert.deepEqual([...mesh.pos], kept.pos)
  assert.deepEqual([...mesh.nrm], kept.nrm)
  assert.deepEqual([...mesh.uv], kept.uv)
  assert.deepEqual([...mesh.idx], kept.idx)
  assert.notEqual(mesh.pos.buffer, next.pos.buffer)
  assert.notEqual(mesh.pos.buffer, builder.pos.buffer)
})

test('a builder takes a mesh larger than the room it starts with, every number kept', () => {
  const small = new Arm3DMeshBuilder()
  const room = small.pos.length / 3
  const rings = Math.ceil((room * 2.5) / 37)
  const { points, radii, vs } = line(rings)
  tube(small.begin(), points, radii, vs, 36)
  const mesh = small.mesh()
  assert.equal(mesh.pos.length, rings * 37 * 3)
  assert.ok(mesh.pos.length / 3 > room * 2)
  assert.equal(mesh.idx.length, (rings - 1) * 36 * 6)
  // Number for number it is what another builder gives.
  tube(ARM3D_BUILDER.begin(), points, radii, vs, 36)
  const again = ARM3D_BUILDER.mesh()
  assert.deepEqual(mesh, again)
  // And the last vertex and triangle are there, not lost past the end of a full array.
  const last = rings * 37 - 1
  assert.equal(mesh.idx[mesh.idx.length - 1], last)
  assert.ok(Number.isFinite(mesh.pos[last * 3]) && mesh.pos[last * 3] !== 0)
  assert.equal(mesh.uv[last * 2 + 1], 1)
})

test('a builder that grows at every step gives number for number what one that never grows gives', () => {
  // A builder against itself would agree with itself past a wrong edge; these begin with room for 1, 2, 3… vertices,
  // so each kind of array is outgrown at a different step, and are held to one whose room is never outgrown.
  const { points, radii, vs } = line(9)
  const made = (builder: Arm3DMeshBuilder) => {
    const m = builder.begin()
    // One triangle first: the indices then stand at 3 past a multiple of 6 when a quad meets the end of the array.
    m.triangle(0, 1, 2)
    // Twenty vertices are given their own numbers before they are written: room for 19 is one short there.
    m.mark(20, 0.75, 0.25, 1, 0.5)
    tube(m, points, radii, vs, 14)
    m.mark(7, 0.25, 0.5, 3, 0.75)
    tube(m, points, radii, vs, 14, true)
    m.mark(m.n - m.markedCount, 0.5, 1, 5, 0.125)
    return m.mesh(true)
  }
  const roomy = new Arm3DMeshBuilder()
  const whole = made(roomy)
  assert.ok(whole.pos.length / 3 < roomy.pos.length / 3 && whole.idx.length < roomy.idx.length)
  assert.equal(whole.idx.length % 6, 3)
  for (const room of [1, 2, 3, 5, 7, 11, 19, 64, 100]) {
    const grew = new Arm3DMeshBuilder(room)
    assert.deepEqual(made(grew), whole, `beginning with room for ${room}`)
    assert.ok(grew.pos.length > room * 3)
  }
})

test('the hand\'s own numbers are given a vertex each, and grow with the mesh', () => {
  const builder = new Arm3DMeshBuilder()
  const { points, radii, vs } = line(5)
  const m = builder.begin()
  tube(m, points, radii, vs, 14)
  m.mark(m.n, 0.25, 0.5, 3, 0.75)
  tube(m, points, radii, vs, 14)
  // What is left unmarked is marked in one go.
  assert.equal(m.markedCount, 5 * 15)
  m.mark(m.n - m.markedCount, 0, 0, 5, 0)
  const hand = m.mesh(true)
  assert.deepEqual(Object.keys(hand), ['pos', 'nrm', 'uv', 'idx', 'along', 'tip', 'part', 'face'])
  for (const own of [hand.along!, hand.tip!, hand.part!, hand.face!]) assert.equal(own.length, 10 * 15)
  assert.deepEqual([hand.along![0], hand.tip![0], hand.part![0], hand.face![0]], [0.25, 0.5, 3, 0.75])
  assert.deepEqual([hand.along![74], hand.part![74], hand.along![75], hand.part![75], hand.part![149]], [0.25, 3, 0, 5, 5])
  // A mesh that is no hand carries none of them.
  assert.equal(builder.mesh().along, undefined)
  // More vertices marked than the builder had room for: the arrays grow, what was marked before kept.
  const many = builder.begin()
  many.mark(3, 1, 1, 1, 1)
  many.mark(20000, 2, 2, 2, 2)
  for (let i = 0; i < 20003; i += 1) many.vertex(i, 0, 0, 0, 0, 1, 0, 0)
  const large = many.mesh(true)
  assert.equal(large.part!.length, 20003)
  assert.deepEqual([large.part![0], large.part![2], large.part![3], large.part![20002], large.pos[20002 * 3]], [1, 1, 2, 2, 20002])
})
