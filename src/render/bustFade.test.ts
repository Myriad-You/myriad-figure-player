import assert from 'node:assert/strict'
import { test } from 'node:test'
import { BUST_FADE, bustFadeAt } from './bustFade'

test('a bust shows nothing at its lower edge and all of itself from BUST_FADE of its height up', () => {
  assert.equal(bustFadeAt(0, 1000), 0)
  assert.equal(bustFadeAt(-5, 1000), 0)
  assert.equal(bustFadeAt(1000 * BUST_FADE, 1000), 1)
  assert.equal(bustFadeAt(900, 1000), 1)
  assert.equal(bustFadeAt(60, 1000), 0.5)
  // Smoothstep: flat at both ends.
  assert.ok(bustFadeAt(1, 1000) < 0.001 && bustFadeAt(119, 1000) > 0.999)
})
