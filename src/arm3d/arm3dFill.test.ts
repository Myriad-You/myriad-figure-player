import assert from 'node:assert/strict'
import test from 'node:test'
import { ARM3D_INK, arm3DInk, clothFill, ringFill, ringFillSteps, spreadFill } from './arm3dPrepare'
import { arm3DInkReference, ringFillReference, spreadFillReference } from './arm3dPrepare.test-support'

/** A small seeded generator, so a failing case can be run again. */
function random(seed: number): () => number {
  let state = seed >>> 0
  return () => {
    state = (Math.imul(state ^ (state >>> 15), 0x2C1B3C6D) + 0x9E3779B9) >>> 0
    return state / 2 ** 32
  }
}

/** Texels of a sleeve's texture as a bake leaves them: runs written along some rows, other rows bare, a few lone texels. */
function baked(w: number, h: number, seed: number): Uint8Array {
  const next = random(seed)
  const px = new Uint8Array(w * h * 4)
  for (let y = 0; y < h; y += 1) {
    if (next() < 0.2) continue
    const runs = 1 + Math.floor(next() * 3)
    for (let r = 0; r < runs; r += 1) {
      const from = Math.floor(next() * w)
      const length = Math.floor(next() * w * 0.6)
      for (let k = 0; k < length; k += 1) {
        const x = (from + k) % w
        const i = (y * w + x) * 4
        px[i] = Math.floor(next() * 256)
        px[i + 1] = Math.floor(next() * 256)
        px[i + 2] = Math.floor(next() * 256)
        px[i + 3] = 1 + Math.floor(next() * 255)
      }
    }
    if (next() < 0.3) px[(y * w + Math.floor(next() * w)) * 4 + 3] = 255
  }
  return px
}

test('ringFill gives the bytes it gave before, for any width, inset and band', () => {
  let cases = 0
  for (const [w, h] of [[1, 1], [1, 7], [2, 3], [3, 5], [5, 4], [16, 16], [33, 9], [64, 40], [256, 64]] as const) {
    for (const inset of [0, 1, 2, 6, w >> 5]) {
      for (let seed = 1; seed <= 6; seed += 1) {
        const px = baked(w, h, seed * 7919 + w * 31 + inset)
        const want = px.slice()
        ringFillReference(want, w, h, inset)
        const got = px.slice()
        ringFill(got, w, h, inset)
        assert.deepEqual(got, want, `${w}×${h} inset ${inset} seed ${seed}`)
        // Lying off a whole texel in its buffer, it comes to the same.
        const off = new Uint8Array(px.length + 1).subarray(1)
        off.set(px)
        ringFill(off, w, h, inset)
        assert.deepEqual(off, want, `${w}×${h} inset ${inset} seed ${seed}, unaligned`)
        // A band at a time, as the stage fills it, comes to the same.
        const banded = px.slice()
        let yields = 0
        for (const _ of ringFillSteps(banded, w, h, inset, 3)) yields += 1
        assert.deepEqual(banded, want)
        assert.equal(yields, Math.max(0, Math.ceil(h / 3) - 1))
        cases += 1
      }
    }
  }
  assert.ok(cases > 200)
})

test('spreadFill gives the bytes it gave before', () => {
  for (const [w, h] of [[1, 1], [2, 2], [4, 16], [32, 32], [64, 16]] as const) {
    for (let seed = 1; seed <= 5; seed += 1) {
      const px = baked(w, h, seed * 104729 + w)
      const want = px.slice()
      spreadFillReference(want, w, h)
      const got = px.slice()
      spreadFill(got, w, h)
      assert.deepEqual(got, want, `${w}×${h} seed ${seed}`)
    }
  }
})

test('what a drawing leaves of the elbow turns into the cloth, no line between them', () => {
  const [w, h, reach] = [64, 64, 8]
  const px = new Uint8Array(w * h * 4)
  const cloth = new Uint8Array(w * h * 4)
  // Drawn across the seam, its rows 20 to 43; its cloth striped.
  for (let y = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1) {
      if (y >= 20 && y < 44 && (x < 16 || x >= 48)) px.set([200, 100, 50, 255], (y * w + x) * 4)
      cloth.set(x % 8 < 4 ? [40, 180, 220, 255] : [60, 200, 240, 255], (y * w + x) * 4)
    }
  }
  const drawn = px.slice()
  clothFill(px, cloth.slice(), w, h, reach)
  const at = (x: number, y: number) => [...px.subarray((y * w + x) * 4, (y * w + x) * 4 + 4)]
  for (let i = 0; i < w * h; i += 1) {
    if (drawn[i * 4 + 3] > 0) assert.deepEqual([...px.subarray(i * 4, i * 4 + 4)], [200, 100, 50, 255])
  }
  // Out of its reach the cloth itself; beside it still the drawing's own, and never a step of more than a few levels.
  for (const x of [24, 30, 34, 39]) assert.deepEqual(at(x, 32), [...cloth.subarray(x * 4, x * 4 + 4)])
  assert.deepEqual(at(5, 5), [...cloth.subarray(20, 24)])
  assert.ok(Math.abs(at(16, 32)[0] - 200) <= 20 && Math.abs(at(47, 32)[0] - 200) <= 20, `${at(16, 32)} ${at(47, 32)}`)
  for (let x = 16; x < 24; x += 1) assert.ok(Math.abs(at(x, 32)[0] - at(x - 1, 32)[0]) <= 40, `${x}: ${at(x - 1, 32)} ${at(x, 32)}`)
})

test('arm3DInk measures what it measured before', () => {
  let measured = 0
  for (const [w, h] of [[160, 120], [300, 200], [900, 700]] as const) {
    for (let seed = 1; seed <= 4; seed += 1) {
      const next = random(seed * 15485863 + w)
      const arm = new Uint8ClampedArray(w * h * 4)
      // A solid arm with a darker line round it, and some of it see-through.
      const cx = w / 2
      const cy = h / 2
      const rx = w * (0.25 + 0.2 * next())
      const ry = h * (0.25 + 0.2 * next())
      for (let y = 0; y < h; y += 1) {
        for (let x = 0; x < w; x += 1) {
          const d = Math.hypot((x - cx) / rx, (y - cy) / ry)
          if (d > 1) continue
          const i = (y * w + x) * 4
          const line = d > 0.92 ? 0.4 : 1
          arm[i] = 200 * line * (0.9 + 0.1 * next())
          arm[i + 1] = 150 * line
          arm[i + 2] = 220 * line
          arm[i + 3] = next() < 0.05 ? 120 : 255
        }
      }
      const ink = arm3DInk(arm, w, h)
      assert.equal(ink, arm3DInkReference(arm, w, h), `${w}×${h} seed ${seed}`)
      if (ink !== ARM3D_INK) measured += 1
    }
  }
  // Most of them find enough of a line to measure: the two are not agreeing on the answer for too little alone.
  assert.ok(measured >= 8, `${measured} of 12 measured`)
})
