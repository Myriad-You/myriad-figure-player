import type { Anime25DPlaybackLayer, Anime25DTail } from '../package/types'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { isAnime25DPlayback } from '../package/types'
import { hairSwingCells } from './hairSurface'
import { areTails, bendHairTails, bindHairTails, hairTailSwing, stepHairTails } from './hairTails'

/** Two tails 100 long and 60 wide, hanging from beside a face 100 … 200 across and down. */
const pair: Anime25DTail[] = [{ tie: [50, 140], tip: [50, 240], width: 60 }, { tie: [250, 140], tip: [250, 240], width: 60 }]
const COLUMNS = 15

/** Rear hair about the head and the tails, 20 a cell, down to `bottom`. */
function mesh(bottom = 260) {
  const rows = (bottom - 60) / 20 + 1
  const rest: number[] = []
  const indices: number[] = []
  for (let y = 0; y < rows; y++) {
    for (let x = 0; x < COLUMNS; x++) {
      rest.push(10 + x * 20, 60 + y * 20)
      const a = y * COLUMNS + x
      if (x < COLUMNS - 1 && y < rows - 1) indices.push(a, a + 1, a + COLUMNS + 1, a, a + COLUMNS + 1, a + COLUMNS)
    }
  }
  return { rest: new Float32Array(rest), indices, rows }
}

const { rest, indices, rows: ROWS } = mesh()
const bound = (tails = pair) => bindHairTails(rest, tails)!
const vertex = (x: number, y: number) => ((y - 60) / 20 * COLUMNS + (x - 10) / 20) * 2

function bent(tails: ReturnType<typeof bound>, base = rest, amplitude = 1, at = rest) {
  const candidate = base.slice()
  bendHairTails(tails, at, base, candidate, amplitude)
  return candidate
}

/** Swung as far as they ever are, toward `way`. */
function most(tails: ReturnType<typeof bound>, way: number, at = rest) {
  stepHairTails(tails, 0, 1 / 60, true)
  stepHairTails(tails, -way, 0.1, true)
  assert.equal(hairTailSwing(tails, 10), way)
  return bent(tails, at, 10, at)
}

function area(p: Float32Array, of: number[], i: number) {
  const [a, b, c] = [0, 1, 2].map(k => of[i + k] * 2)
  return (p[b] - p[a]) * (p[c + 1] - p[a + 1]) - (p[b + 1] - p[a + 1]) * (p[c] - p[a])
}
function flattest(drawn: Float32Array, at: Float32Array, of: number[]) {
  let least = Infinity
  for (let i = 0; i < of.length; i += 3) least = Math.min(least, area(drawn, of, i) / area(at, of, i))
  return least
}

/** Turns her head from 0 to `to` evenly over `seconds` from `from` on, a frame at a time, and reads the swing after each. */
function turned(step: number, until: number, to = 1, from = 0.1, seconds = 0.2) {
  const tails = bound()
  const at = (t: number) => to * Math.max(0, Math.min(1, (t - from) / seconds))
  const swings: number[] = []
  stepHairTails(tails, 0, step, true)
  for (let i = 1; i * step <= until + 1e-9; i++) {
    stepHairTails(tails, at(i * step), step, true)
    swings.push(hairTailSwing(tails, 1))
  }
  return { tails, swings }
}

test('a layer\'s tails are read within their limits only, wherever they lie', () => {
  const [one] = pair
  const good: unknown[] = [pair, [one], Array.from({ length: 8 }, () => one), [{ ...one, tie: [-16_384, 16_384] }], [{ ...one, tip: [51, 140], width: 1 }], [{ ...one, name: 'left' }]]
  const bad: unknown[] = [
    null, {}, one, [], Array.from({ length: 9 }, () => one), [null], [[]], [{}], Array.from({ length: 1 }),
    ...[NaN, Infinity, 16_385, 1e200, '50', null].flatMap(v => [[{ ...one, tie: [v, 140] }], [{ ...one, tip: [50, v] }], [{ ...one, width: v }]]),
    [{ ...one, tie: [50] }], [{ ...one, tie: [50, 140, 0] }], [{ ...one, tip: { x: 50, y: 240 } }],
    [{ ...one, tip: one.tie }], [{ ...one, tip: [50.9, 140] }], [{ ...one, tie: [0, 0], tip: [0, 1e-200] }], [[50, 140], [50, 240], 60], [[[50, 140], [50, 240], 60]],
    [{ ...one, width: 0 }], [{ ...one, width: 0.999 }], [{ ...one, width: 5e-324 }], [{ ...one, width: -60 }], [one, { ...one, width: 0 }],
  ]
  for (const tails of good) assert.ok(areTails(tails), JSON.stringify(tails))
  for (const tails of bad) assert.ok(!areTails(tails), JSON.stringify(tails))
  // In a package: left out, or what they are; on a layer they do nothing for, checked all the same.
  const { anime25dPlayback: figure } = JSON.parse(readFileSync(new URL('../fixtures/test-figure/manifest.json', import.meta.url), 'utf8'))
  const holding = (tails: unknown, at = 0) => ({ ...figure, layers: figure.layers.map((l: Anime25DPlaybackLayer, i: number) => (i === at ? { ...l, tails } : l)) })
  assert.ok(isAnime25DPlayback(figure))
  for (const at of figure.layers.keys()) {
    assert.ok(isAnime25DPlayback(holding(pair, at)))
    assert.ok(!isAnime25DPlayback(holding(null, at)) && !isAnime25DPlayback(holding([], at)))
  }
})

test('hair the package says nothing of is not bent, nor is a tail where the layer has no hair', () => {
  assert.equal(bindHairTails(rest, undefined), null)
  const off: Anime25DTail = { tie: [2000, 140], tip: [2000, 240], width: 60 }
  assert.equal(bindHairTails(rest, [off]), null)
  // Beside one that has some, it changes nothing.
  assert.equal(bindHairTails(rest, [off, pair[0]])!.tails.length, 1)
  assert.deepEqual(most(bound([off, pair[0]]), 1), most(bound([pair[0]]), 1))
})

test('one tail trails a turn by itself, as it does beside another', () => {
  const both = most(bound(), 1)
  const [left, right] = pair.map(tail => most(bound([tail]), 1))
  for (let v = 0; v < rest.length; v += 2) {
    if (rest[v] < 120) assert.deepEqual([both[v], both[v + 1]], [left[v], left[v + 1]])
    if (rest[v] > 180) assert.deepEqual([both[v], both[v + 1]], [right[v], right[v + 1]])
    if (rest[v] > 180) assert.deepEqual([left[v], left[v + 1]], [rest[v], rest[v + 1]])
  }
  assert.ok(left[vertex(50, 240)] - 50 > 10)
  // Named twice, it is one tail: no hair goes further than all the way.
  const twice = most(bound([pair[0], pair[0]]), 1)
  twice.forEach((value, i) => assert.ok(Math.abs(value - left[i]) < 1e-3, `${i}`))
})

test('a head that keeps still leaves the hair as it was, and is soon as good as never having turned', () => {
  const tails = bound()
  for (let i = 0; i < 30; i++) stepHairTails(tails, 0.4, 1 / 60, true)
  assert.deepEqual(bent(tails), rest)
  const { tails: after } = turned(1 / 60, 3)
  assert.equal(hairTailSwing(after, 1), 0)
  assert.deepEqual(bent(after), rest)
  // With physics off nothing swings, and her pose then is where it starts again.
  const { tails: off } = turned(1 / 60, 0.25)
  assert.notEqual(hairTailSwing(off, 1), 0)
  stepHairTails(off, 1, 1 / 60, false)
  assert.equal(hairTailSwing(off, 1), 0)
  stepHairTails(off, -1, 1 / 60, true)
  assert.equal(hairTailSwing(off, 1), 0)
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
  stepHairTails(tails, 0, 1 / 60, true)
  for (let i = 1; i <= 60; i++) {
    if (i > 9 && i < 24) continue
    stepHairTails(tails, at(i / 60), i === 24 ? 0.25 : 1 / 60, true)
    assert.ok(Math.abs(hairTailSwing(tails, 1)) <= 1)
    if (i >= 40) assert.ok(Math.abs(hairTailSwing(tails, 1) - fine[i * 4 - 1]) < 0.05, `frame ${i}`)
  }
})

test('both ends go the way the head came from, the ties and the hair behind her head stay, and no cell nears folding', () => {
  for (const way of [-1, 1]) {
    const drawn = most(bound(), way)
    for (const x of [50, 250]) assert.ok((drawn[vertex(x, 240)] - rest[vertex(x, 240)]) * way > 15, `${x}`)
    for (const [x, y] of [[50, 140], [250, 140], [150, 100], [150, 140], [50, 80]]) assert.equal(drawn[vertex(x, y)], rest[vertex(x, y)], `${x}, ${y}`)
    assert.ok(flattest(drawn, rest, indices) > 0.4, `${flattest(drawn, rest, indices)}`)
  }
})

test('loose hair down between two tails, on the same mesh, hardly goes with them, and no cell between them folds', () => {
  const long = mesh(400)
  const at = (x: number, y: number) => vertex(x, y)
  for (const width of [40, 50, 60]) {
    for (const way of [-1, 1]) {
      const tails = bindHairTails(long.rest, pair.map(tail => ({ ...tail, tip: [tail.tip[0], 300], width })))!
      const drawn = most(tails, way, long.rest)
      const off = (x: number, y: number) => Math.hypot(drawn[at(x, y)] - x, drawn[at(x, y) + 1] - y)
      const end = Math.max(off(50, 340), off(250, 340))
      for (let y = 60; y <= 400; y += 20) assert.ok(off(150, y) < 0.15 * end, `${width}, ${y}: ${off(150, y)} of ${end}`)
      // Nor does hair well below their ends.
      for (const x of [50, 250]) assert.ok(off(x, 400) < 0.5 * end, `${width}, under ${x}: ${off(x, 400)} of ${end}`)
      assert.ok(flattest(drawn, long.rest, long.indices) > 0.4, `${width}: ${flattest(drawn, long.rest, long.indices)}`)
    }
  }
})

test('a tail that stands up bends back too, one that lies flat does not, and a long thin one goes no further than its width allows', () => {
  const end = (tail: Anime25DTail) => {
    const drawn = most(bound([tail]), 1)
    return drawn[vertex(tail.tip[0], tail.tip[1])] - tail.tip[0]
  }
  const hanging = end({ tie: [150, 100], tip: [150, 220], width: 60 })
  assert.ok(hanging > 10)
  assert.ok(Math.abs(end({ tie: [150, 220], tip: [150, 100], width: 60 }) - hanging) < 2)
  const flat = most(bound([{ tie: [50, 140], tip: [150, 140], width: 60 }]), 1)
  for (let v = 1; v < flat.length; v += 2) assert.ok(Math.abs(flat[v] - rest[v]) < 0.1 * 60)
  const thin = end({ tie: [150, 100], tip: [150, 220], width: 10 })
  assert.ok(thin > 0 && thin < 10, `${thin}`)
})

test('a tail wider than it is long bends less, and no cell nears folding however wide it is', () => {
  const fine = mesh(400)
  let last = Infinity
  for (const width of [60, 100, 150, 200, 250, 400, 1000]) {
    const tails = bindHairTails(fine.rest, [{ tie: [150, 120], tip: [150, 220], width }])!
    const { bend } = tails.tails[0]
    assert.ok(width <= 100 ? bend === 0.46 : bend < last, `${width}: ${bend}`)
    last = bend
    for (const way of [-1, 1]) {
      const least = flattest(most(tails, way, fine.rest), fine.rest, fine.indices)
      assert.ok(least > 0.35, `${width}: ${least}`)
      stepHairTails(tails, 0, 1, false)
    }
  }
})

test('what no package may hold is not bent, and nothing is looked for without end', () => {
  const [one] = pair
  const none: Anime25DTail[] = [
    { ...one, tie: [0, 0], tip: [0, 1e-200] }, { ...one, tip: one.tie }, { ...one, width: 5e-324 }, { ...one, width: Number.NaN },
    { ...one, tip: [50, 1e200] }, { ...one, tie: [50, -1e200] }, { ...one, tie: [1e200, 140], tip: [1e200, 240] },
  ]
  for (const tail of none) assert.equal(bindHairTails(rest, [tail]), null, JSON.stringify(tail))
  assert.ok(most(bound([{ ...one, width: 1e200 }]), 1).every(Number.isFinite))
  // Of four vertices to read her turn by, two lie nowhere: it is left out.
  assert.equal(bindHairTails(new Float32Array([50, 200, 60, 220, Number.NaN, 0, Number.NaN, 0]), [one]), null)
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
  const tails = bindHairTails(rest, pair, between)!
  stepHairTails(tails, 0, 1 / 60, true)
  stepHairTails(tails, 0.1, 1 / 60, true)
  const all = bound()
  stepHairTails(all, 0, 1 / 60, true)
  stepHairTails(all, 0.1, 1 / 60, true)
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
