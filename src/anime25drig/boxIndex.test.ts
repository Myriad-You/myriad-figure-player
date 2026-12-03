import assert from 'node:assert/strict'
import test from 'node:test'
import { indexBoxes } from './boxIndex'

const slackOf = (x0: number, y0: number, x1: number, y1: number) => 1e-6 * (1 + x1 - x0 + y1 - y0)

function holds(bounds: Float64Array, k: number, x: number, y: number): boolean {
  const b = k * 4
  const slack = slackOf(bounds[b], bounds[b + 1], bounds[b + 2], bounds[b + 3])
  return !(x < bounds[b] - slack || y < bounds[b + 1] - slack || x > bounds[b + 2] + slack || y > bounds[b + 3] + slack)
}

test('the boxes filed under a point are, in order, every box that holds it, and some more', () => {
  let seed = 11
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647
  const count = 300
  const bounds = new Float64Array(count * 4)
  for (let k = 0; k < count; k++) {
    const x = random() * 100 - 10
    const y = random() * 100 - 10
    const far = k % 37 === 0 ? 1e5 : 0
    bounds.set([x - far, y, x + random() * 15 + far, y + random() * 15], k * 4)
  }
  // A box with no place, and one on the extent's very edge.
  bounds.set([Number.NaN, 0, 1, 1], 5 * 4)
  bounds.set([80, 80, 80, 80], 6 * 4)
  const index = indexBoxes(bounds, [0, 0, 80, 80], 12, slackOf)
  for (let n = 0; n < 4000; n++) {
    const x = random() * 120 - 20
    const y = random() * 120 - 20
    const listed = index.candidates(x, y)
    const all = Array.from({ length: count }, (_, k) => k)
    const holding = all.filter(k => holds(bounds, k, x, y))
    if (!listed) {
      assert.ok(x < 0 || y < 0 || x >= 80 || y >= 80)
      continue
    }
    const list = [...listed]
    assert.deepEqual(list, [...list].sort((a, b) => a - b))
    assert.deepEqual(list.filter(k => holds(bounds, k, x, y)), holding)
    assert.ok(list.includes(5))
  }
  for (const [x, y] of [[80 - 1e-9, 80 - 1e-9], [79.9999995, 79.9999995]]) assert.ok(index.candidates(x, y)!.includes(6))
})

test('an extent with no size files nothing and has every box tested', () => {
  const index = indexBoxes(new Float64Array([0, 0, 1, 1]), [Infinity, Infinity, -Infinity, -Infinity], 4, slackOf)
  assert.equal(index.candidates(0.5, 0.5), null)
})
