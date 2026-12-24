import assert from 'node:assert/strict'
import test from 'node:test'
import { hairSwingCells } from './hairSurface'
import { bendTwinTails, bindTwinTails, stepTwinTails, twinTailSwing } from './twinTails'

const face = { x0: 100, x1: 200, y0: 100, y1: 200 }
const pair = [{ x: 60, rootY: 150, tipY: 240 }, { x: 150, rootY: 60, tipY: 220 }, { x: 240, rootY: 155, tipY: 240 }]
const COLUMNS = 15
const ROWS = 11

/** Rear hair about the head and the tails, 20 a cell. */
function mesh() {
  const rest: number[] = []
  const indices: number[] = []
  for (let y = 0; y < ROWS; y++) {
    for (let x = 0; x < COLUMNS; x++) {
      rest.push(10 + x * 20, 60 + y * 20)
      const a = y * COLUMNS + x
      if (x < COLUMNS - 1 && y < ROWS - 1) indices.push(a, a + 1, a + COLUMNS + 1, a, a + COLUMNS + 1, a + COLUMNS)
    }
  }
  return { rest: new Float32Array(rest), indices }
}

const { rest, indices } = mesh()
const bound = () => bindTwinTails(rest, pair, face)!

function bent(tails: ReturnType<typeof bound>, base = rest, amplitude = 1) {
  const candidate = base.slice()
  bendTwinTails(tails, rest, base, candidate, amplitude)
  return candidate
}

/** Turns her head from 0 to `to` evenly over `seconds` from `from` on, a frame at a time, and reads the swing after each. */
function turned(step: number, until: number, to = 1, from = 0.1, seconds = 0.2) {
  const tails = bound()
  const at = (t: number) => to * Math.max(0, Math.min(1, (t - from) / seconds))
  const swings: number[] = []
  stepTwinTails(tails, 0, step, true)
  for (let i = 1; i * step <= until + 1e-9; i++) {
    stepTwinTails(tails, at(i * step), step, true)
    swings.push(twinTailSwing(tails, 1))
  }
  return { tails, swings }
}

test('only a pair of long tails tied beside the face trails a turn', () => {
  assert.equal(bound().tails.length, 2)
  const swap = (index: number, strand: object) => pair.map((s, i) => (i === index ? { ...s, ...strand } : s))
  // As long as 0.45 of her face, on both sides.
  assert.ok(bindTwinTails(rest, swap(0, { tipY: 195 }), face))
  assert.equal(bindTwinTails(rest, swap(0, { tipY: 194 }), face), null)
  assert.equal(bindTwinTails(rest, swap(2, { tipY: 190 }), face), null)
  // A tail on one side, hair rooted at the crown, hair spreading below the chin.
  assert.equal(bindTwinTails(rest, pair.slice(0, 2), face), null)
  assert.equal(bindTwinTails(rest, pair.map(s => ({ ...s, rootY: 90 })), face), null)
  assert.equal(bindTwinTails(rest, pair.map(s => ({ ...s, rootY: 210, tipY: 300 })), face), null)
  // Several strands a side are one tail.
  assert.equal(bindTwinTails(rest, [...pair, { x: 260, rootY: 150, tipY: 200 }], face)!.tails.length, 2)
})

test('a head that keeps still leaves the hair as it was, and is soon as good as never having turned', () => {
  const tails = bound()
  for (let i = 0; i < 30; i++) stepTwinTails(tails, 0.4, 1 / 60, true)
  assert.deepEqual(bent(tails), rest)
  const { tails: after } = turned(1 / 60, 3)
  assert.equal(twinTailSwing(after, 1), 0)
  assert.deepEqual(bent(after), rest)
  // With physics off nothing swings, and her pose then is where it starts again.
  const { tails: off } = turned(1 / 60, 0.25)
  assert.notEqual(twinTailSwing(off, 1), 0)
  stepTwinTails(off, 1, 1 / 60, false)
  assert.equal(twinTailSwing(off, 1), 0)
  stepTwinTails(off, -1, 1 / 60, true)
  assert.equal(twinTailSwing(off, 1), 0)
})

test('the tails trail the turn, swing past once, slightly, and are still half a second after it', () => {
  const { swings } = turned(1 / 60, 1.5)
  const stop = Math.round(0.3 * 60) - 1
  assert.ok(Math.min(...swings) < -0.9, `${Math.min(...swings)}`)
  assert.ok(Math.max(...swings) > 0.01 && Math.max(...swings) < 0.08, `${Math.max(...swings)}`)
  assert.ok(Math.max(...swings.slice(stop + 30).map(Math.abs)) < 0.02)
  const passes = swings.slice(stop).filter((s, i, all) => i > 0 && s * all[i - 1] < 0 && Math.max(...all.slice(i).map(Math.abs)) > 0.01).length
  assert.equal(passes, 1)
})

test('the same turn swings them alike at any frame rate, and over a dropped frame', () => {
  const fine = turned(1 / 240, 1).swings
  for (const fps of [120, 60, 30, 20]) {
    const { swings } = turned(1 / fps, 1)
    swings.forEach((swing, i) => assert.ok(Math.abs(swing - fine[(i + 1) * 240 / fps - 1]) < 1e-6, `${fps} fps, frame ${i}`))
  }
  // A quarter of a second lost while she turns: a quarter of a second on, they swing as if none had been.
  const at = (t: number) => Math.max(0, Math.min(1, (t - 0.1) / 0.2))
  const tails = bound()
  stepTwinTails(tails, 0, 1 / 60, true)
  for (let i = 1; i <= 60; i++) {
    if (i > 9 && i < 24) continue
    stepTwinTails(tails, at(i / 60), i === 24 ? 0.25 : 1 / 60, true)
    assert.ok(Math.abs(twinTailSwing(tails, 1)) <= 1)
    if (i >= 40) assert.ok(Math.abs(twinTailSwing(tails, 1) - fine[i * 4 - 1]) < 0.05, `frame ${i}`)
  }
})

test('both ends go the way the head came from, the ties and the hair behind her head stay, and no cell nears folding', () => {
  const area = (p: Float32Array, i: number) => {
    const [a, b, c] = [0, 1, 2].map(k => indices[i + k] * 2)
    return (p[b] - p[a]) * (p[c + 1] - p[a + 1]) - (p[b + 1] - p[a + 1]) * (p[c] - p[a])
  }
  const vertex = (x: number, y: number) => ((y - 60) / 20 * COLUMNS + (x - 10) / 20) * 2
  for (const way of [-1, 1]) {
    // Faster than any swing it is held at.
    const { tails } = turned(1 / 60, 0.2, way, 0, 0.1)
    assert.equal(twinTailSwing(tails, 10), -way)
    const drawn = bent(tails, rest, 10)
    for (const x of [50, 250]) assert.ok((drawn[vertex(x, 240)] - rest[vertex(x, 240)]) * -way > 10, `${x}`)
    for (const [x, y] of [[90, 160], [210, 160], [150, 100], [150, 200]]) assert.equal(drawn[vertex(x, y)], rest[vertex(x, y)], `${x}, ${y}`)
    for (let i = 0; i < indices.length; i += 3) assert.ok(area(drawn, i) > 0.4 * area(rest, i), `${indices[i]}: ${area(drawn, i) / area(rest, i)}`)
  }
})

test('they swing across her head as it is held, and no further than the hair is asked to', () => {
  const { tails } = turned(1 / 60, 0.25)
  const upright = bent(tails)
  const [c, s] = [Math.cos(0.5), Math.sin(0.5)]
  const base = new Float32Array(rest.length)
  for (let i = 0; i < rest.length; i += 2) {
    base[i] = c * rest[i] - s * rest[i + 1] + 30
    base[i + 1] = s * rest[i] + c * rest[i + 1] - 20
  }
  const rolled = bent(tails, base)
  for (let i = 0; i < rest.length; i += 2) {
    assert.ok(Math.abs(rolled[i] - (c * upright[i] - s * upright[i + 1] + 30)) < 1e-3)
    assert.ok(Math.abs(rolled[i + 1] - (s * upright[i] + c * upright[i + 1] - 20)) < 1e-3)
  }
  assert.deepEqual(bent(tails, rest, 0), rest)
})

test('drawn in finer cells than it swings by, only the hair it swings by is bent, as it is without the finer', () => {
  const { between } = hairSwingCells(COLUMNS - 1, ROWS - 1, 2)
  const tails = bindTwinTails(rest, pair, face, between)!
  stepTwinTails(tails, 0, 1 / 60, true)
  stepTwinTails(tails, 0.1, 1 / 60, true)
  const all = bound()
  stepTwinTails(all, 0, 1 / 60, true)
  stepTwinTails(all, 0.1, 1 / 60, true)
  const drawn = bent(tails)
  const whole = bent(all)
  let moved = 0
  for (let v = 0; v < rest.length / 2; v++) {
    const at = [drawn[v * 2], drawn[v * 2 + 1]]
    if (between!.is[v]) assert.deepEqual(at, [rest[v * 2], rest[v * 2 + 1]])
    else at.forEach((value, k) => assert.ok(Math.abs(value - whole[v * 2 + k]) < 1e-4))
    if (at[0] !== rest[v * 2]) moved++
  }
  assert.ok(moved > 5, `${moved}`)
})
