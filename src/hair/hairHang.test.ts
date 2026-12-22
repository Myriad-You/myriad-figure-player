import assert from 'node:assert/strict'
import test from 'node:test'
import { createAnime25DSecondaryDeformationBinding, deformAnime25DHairPoint } from '../stage/secondaryDeformation'
import { bindHairHang, hairHangOffset, headRollShare, writeHairHang } from './hairHang'
import { hairHangShare } from './hairPhysics'

const face = { cy: 200, y1: 300 }
/** A head on its neck, with nothing below it to rest on and no cut. */
const loose = { headRollAngle: 0.4, neckPivotY: 350, neckBottom: 10_000 }
/** A bust: her hair rests on her body below the neck, and the canvas cuts it at 900. */
const bust = { headRollAngle: 0.4, neckPivotY: 350, neckBottom: 360, hairDrapeLength: 400, bodyPivotY: 900, bodyBendHeight: 540 }

/** Where hair at rest height `y` on the neck's own line is, as the head's roll carries it and it hangs back. */
function placed(hang: NonNullable<ReturnType<typeof bindHairHang>>, frame: typeof loose, y: number) {
  const angle = frame.headRollAngle * headRollShare(y, frame, true)
  const offset = hairHangOffset(hang, y, { x: 0, y: 0 })
  return { x: -(y - frame.neckPivotY) * Math.sin(angle) + offset.x, y: (y - frame.neckPivotY) * Math.cos(angle) + offset.y }
}

test('hair longer than the face hangs back from a tilt below the chin, and goes round with the head at the eyes', () => {
  const hang = bindHairHang([0.6, 2], false, face, 900)!
  writeHairHang(hang, loose, 0)
  assert.deepEqual(hairHangOffset(hang, 120, { x: 1, y: 1 }), { x: 0, y: 0 })
  assert.deepEqual(hairHangOffset(hang, 200, { x: 1, y: 1 }), { x: 0, y: 0 })
  // Hanging free, it leans by what its share of the tilt leaves it.
  const upper = placed(hang, loose, 500)
  const lower = placed(hang, loose, 800)
  assert.ok(Math.abs(Math.atan2(-(lower.x - upper.x), lower.y - upper.y) - 0.4 * (1 - hairHangShare(2, false))) < 1e-9)
  // And is as long as drawn.
  assert.ok(Math.abs(Math.hypot(lower.x - upper.x, lower.y - upper.y) - 300) < 1e-9)
  // The other way, the same.
  const back = hairHangOffset(hang, 800, { x: 0, y: 0 })
  writeHairHang(hang, { ...loose, headRollAngle: -0.4 }, 0)
  const other = hairHangOffset(hang, 800, { x: 0, y: 0 })
  assert.ok(Math.abs(other.x + back.x) < 1e-9 && Math.abs(other.y - back.y) < 1e-9)
})

test('bangs go round with the head, and an upright head leaves hair as drawn', () => {
  assert.equal(bindHairHang([0.5, 0.4], true, face, 260), null)
  assert.equal(bindHairHang([2], false, face, 180), null, 'none of it below the eyes')
  const hang = bindHairHang([2], true, face, 900)!
  writeHairHang(hang, loose, 0)
  assert.ok(Math.abs(hang.x[32]) > 10)
  writeHairHang(hang, { ...loose, headRollAngle: 0 }, 0)
  assert.ok(hang.x.every((x) => x === 0) && hang.y.every((y) => y === 0))
})

test('hair resting on her body hangs back only from the tilt it is left with, and what the canvas cuts ends on the cut', () => {
  const hang = bindHairHang([2.5], false, face, 900)!
  writeHairHang(hang, bust, 0)
  assert.ok(Math.abs(hang.y[32]) < 1e-9, `${hang.y[32]}`)
  // Nowhere far from straight down.
  for (let y = 220; y < 700; y += 20) {
    const a = placed(hang, bust, y)
    const b = placed(hang, bust, y + 20)
    assert.ok(Math.abs(Math.atan2(-(b.x - a.x), b.y - a.y)) < 0.4, `at ${y}`)
  }
  // The body's lean turns it too, and comes in evenly against the head's own roll: no jump where the two cancel.
  let before = -1
  for (let roll = -0.06; roll <= -0.04; roll += 0.0005) {
    writeHairHang(hang, { ...bust, headRollAngle: roll }, 0.05)
    const { x } = hairHangOffset(hang, 700, { x: 0, y: 0 })
    if (before !== -1) assert.ok(Math.abs(x - before) < 0.5, `${roll}: ${before} to ${x}`)
    before = x
  }
})

test('hair side by side hangs back together, whatever lock each is on or none', () => {
  // A side lock at x 100 whose layer reaches past it (weight 0), at one height; the last held at the hairline by half.
  const chain = {
    links: 5, linkLength: 100, restX: 0, restY: 1, x: new Float64Array(6), y: new Float64Array(6), vx: new Float64Array(6), vy: new Float64Array(6),
    offsetX: new Float32Array(6), offsetY: new Float32Array(6), settled: true, hanging: 0,
  }
  const hairHang = bindHairHang([2], true, face, 900)
  const binding = createAnime25DSecondaryDeformationBinding({
    source: { role: 'front-hair', group: 'head', x: 0, y: 0, w: 300, h: 900, depth: 1 } as never,
    baseRole: 'front-hair', shaderGlobalTransform: false, collarContact: false, frontHair: true, frontHairParallaxScale: null, chestWeights: null,
    bangWeights: null, strandWeights: new Float32Array([1, 0.3, 0, 0]), alongStrand: new Float32Array([0.8, 0.8, 0.8, 0.8]), hairHang,
    hairlinePinWeights: new Float32Array([0, 0, 0, 0.5]),
    springs: [{ chain, rootX: 100, rootY: 0, amplitudeScale: 1 } as never],
  })
  writeHairHang(hairHang!, loose, 0)
  const frame = { ...loose, shellActivation: 1, faceScale: 1, bodyRotationCosine: 1, bodyRotationSine: 0, expression: { physics: true, fhAmp: 1, bangL: 0, bangC: 0, bangR: 0 } }
  const moved = (vertex: number, x: number, over = {}) => {
    const point = { x, y: 700 }
    deformAnime25DHairPoint(point, vertex, binding, { ...frame, ...over } as never, x, 700)
    return { x: point.x - x, y: point.y - 700 }
  }
  const offset = hairHangOffset(hairHang!, 700, { x: 0, y: 0 })
  assert.ok(Math.abs(offset.x) > 20)
  for (const [vertex, x] of [[0, 100], [1, 180], [2, 290]]) {
    const by = moved(vertex, x)
    assert.ok(Math.abs(by.x - offset.x) < 1e-6 && Math.abs(by.y - offset.y) < 1e-6, `${vertex}: ${JSON.stringify(by)}`)
  }
  const held = moved(3, 290)
  assert.ok(Math.abs(held.x - offset.x / 2) < 1e-6 && Math.abs(held.y - offset.y / 2) < 1e-6, JSON.stringify(held))
  assert.deepEqual(moved(0, 100, { expression: { ...frame.expression, physics: false } }), { x: 0, y: 0 })
})

test('side hair on a leaning body hangs by the numbers the native ports are checked against, a bust\'s and a standing figure\'s', () => {
  // rust/src/tests/tests.rs `her_hair_hangs_back_from_a_tilt_as_the_web_has_it`, swift HairTests.
  const hang = bindHairHang([0.6, 1.1], true, face, 900)!
  const check = (numbers: [y: number, x: number, down: number][]) => {
    for (const [y, x, down] of numbers) {
      const by = hairHangOffset(hang, y, { x: 0, y: 0 })
      assert.ok(Math.abs(by.x - x) < 1e-9 && Math.abs(by.y - down) < 1e-9, `${y}: ${JSON.stringify(by)}`)
    }
  }
  writeHairHang(hang, bust, 0.05)
  check([[290, 7.1720302691833435, 2.5003733302413393], [455, 33.97034579758201, 9.245025598729288], [700, 27.862733947381724, 3.588529009045652], [900, 23.774889260691666, 0], [950, 23.774889260691666, 0]])
  writeHairHang(hang, { ...bust, figure: {} }, 0.05)
  check([[290, 7.0381005169954225, 2.85570062950111], [455, 33.481068331395306, 11.776476087419756], [700, 29.253500187733916, 12.880598650370676], [950, 28.914438062635405, 12.93703817045056]])
})
