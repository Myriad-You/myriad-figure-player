import type { Anime25DPlaybackLayer } from '../package/types'
import assert from 'node:assert/strict'
import test from 'node:test'
import { earBehindFace } from '../stage/layerFrameDeformation'
import { bindEarwearPhysics, bindHangBend, bindHangingPhysics, earSideOf, EarwearPhysics, liesOnFace, longEar, ornamentHangStart } from './earwearPhysics'

const anchor = { x: 30, y: 40 }
test('silhouette gate uses occupied pixels, rejects studs and unresolved pairs, and preserves explicit physics', () => {
  const source = {
    role: 'earwear',
    group: 'head',
    side: 'L',
    x: 0,
    y: 0,
    w: 200,
    h: 200,
    phys: null,
    fade: null,
  } as Anime25DPlaybackLayer
  const art = (w: number, h: number) => {
    const pixels = new Uint8ClampedArray(200 * 200 * 4)
    for (let y = 10; y < 10 + h; y++) {
      for (let x = 10; x < 10 + w; x++) pixels[(y * 200 + x) * 4 + 3] = 255
}
    return { width: 200, height: 200, pixels }
  }
  assert.ok(bindEarwearPhysics(source, { y: 12 }, art(20, 100), 450))
  assert.equal(bindEarwearPhysics(source, { y: 12 }, art(20, 20), 450), null)
  assert.equal(bindEarwearPhysics(source, { y: 12 }, art(180, 100), 450), null)
  assert.equal(
    bindEarwearPhysics(
      { ...source, role: 'neckwear' },
      { y: 12 },
      art(20, 100),
      450,
    ),
    null,
  )
  assert.equal(
    bindEarwearPhysics(
      { ...source, phys: 'hair' },
      { y: 12 },
      art(20, 100),
      450,
    ),
    null,
  )
  assert.equal(bindEarwearPhysics(source, null, art(20, 100), 450), null)
  assert.equal(bindEarwearPhysics(source, { y: 12 }, null, 450), null)
})
function matrix(x = 0, roll = 0) {
  const c = Math.cos(roll)
  const s = Math.sin(roll)
  return new Float32Array([c, s, 0, -s, c, 0, x, 0, 1])
}

test('pendant has no invented idle motion, and disabling physics preserves the exact host matrix', () => {
  const p = new EarwearPhysics(100, 450, 1)
  for (let i = 0; i < 300; i++) {
    const m = matrix()
    p.apply(anchor, m, i / 60, 0, 0, true)
    assert.deepEqual(m, matrix())
  }
  const m = matrix(70, 0.4)
  const before = m.slice()
  p.apply(anchor, m, 5, 1, 1, false)
  assert.deepEqual(m, before)
})

test('moving support excites visible swing, fixed root, bounded projection and damped settling', () => {
  const p = new EarwearPhysics(100, 450, 1)
  let peak = 0
  let tail = 0
  for (let i = 0; i <= 720; i++) {
    const t = i / 60
    const x = t < 2 ? 40 * Math.sin(Math.PI * t) : 0
    const m = matrix(x)
    p.apply(anchor, m, t, t < 2 ? Math.sin(Math.PI * t) : 0, 0, true)
    assert.ok(
      Math.abs(m[0] * anchor.x + m[3] * anchor.y + m[6] - anchor.x - x) < 1e-4,
    )
    assert.ok(
      Math.abs(m[1] * anchor.x + m[4] * anchor.y + m[7] - anchor.y) < 1e-4,
    )
    assert.ok(m[0] * m[4] - m[1] * m[3] > 0.75)
    assert.ok(Math.hypot(m[3], m[4]) <= 1.000001)
    if (t > 2 && t < 3) peak = Math.max(peak, Math.abs(m[3]) * 100)
    tail = Math.abs(m[3]) * 100
  }
  assert.ok(peak > 5, `stop must leave visible residual swing: ${peak}`)
  assert.ok(tail < 0.01)
})

test('30/60/120 Hz sample the same physical response closely', () => {
  const results = [30, 60, 120].map((fps) => {
    const p = new EarwearPhysics(100, 450, -1)
    const samples: number[] = []
    for (let i = 0; i <= fps * 6; i++) {
      const t = i / fps
      const m = matrix(30 * (1 - Math.cos(t * 3)))
      p.apply(anchor, m, t, 0.5 * Math.sin(t * 2), 0.2 * Math.sin(t), true)
      if (i % (fps / 2) === 0) samples.push(m[3])
    }
    return samples
  })
  for (const samples of results) {
    for (let i = 0; i < samples.length; i++) {
      assert.ok(Math.abs(samples[i] - results[2][i]) < 0.035)
    }
  }
})

test('depth changes foreshorten without flipping; pause resets energy and repeated renders do not step', () => {
  const p = new EarwearPhysics(100, 450, 1)
  let minimum = 1
  for (let i = 0; i < 120; i++) {
    const m = matrix()
    p.apply(anchor, m, i / 60, Math.sin(i / 20), Math.sin(i / 10), true)
    minimum = Math.min(minimum, m[0] * m[4] - m[1] * m[3])
    const repeat = matrix()
    p.apply(anchor, repeat, i / 60, Math.sin(i / 20), Math.sin(i / 10), true)
    assert.deepEqual(repeat, m)
  }
  assert.ok(minimum < 0.98)
  const m = matrix()
  p.apply(anchor, m, 20, 0, 0, true)
  assert.deepEqual(m, matrix())
})

test('a head carried toward the viewer swings its earring in depth behind it; carried nowhere, nothing changes', () => {
  const still = new EarwearPhysics(100, 450, 1)
  const held = new EarwearPhysics(100, 450, 1)
  const carried = new EarwearPhysics(100, 450, 1)
  let minimum = 1
  for (let i = 0; i < 120; i++) {
    const [a, b, c] = [matrix(), matrix(), matrix()]
    still.apply(anchor, a, i / 60, 0, 0, true)
    held.apply(anchor, b, i / 60, 0, 0, true, null, 0)
    // The head goes 120 px toward the viewer over a third of a second, and stays.
    carried.apply(anchor, c, i / 60, 0, 0, true, null, 120 * Math.min(1, Math.max(0, (i - 20) / 20)))
    assert.deepEqual(b, a)
    minimum = Math.min(minimum, c[0] * c[4] - c[1] * c[3])
    if (i === 119) assert.ok(Math.abs(c[0] * c[4] - c[1] * c[3] - 1) < 0.01, 'and it comes to hang straight again')
  }
  assert.ok(minimum < 0.99, `it swung back in depth as the head went: ${minimum}`)
})

test('a keyed earring held still hangs in its keyed pose: the key rotation it took off comes back, unsqueezed', () => {
  // The host carries only its key, turned 0.3 rad at the anchor; the head is held turned.
  const p = new EarwearPhysics(100, 450, -1)
  let m = matrix()
  for (let i = 0; i < 300; i++) {
    m = matrix(0, 0.3)
    p.apply(anchor, m, i / 60, -1, 0, true, 0.3)
  }
  const host = matrix(0, 0.3)
  for (let k = 0; k < 9; k++) assert.ok(Math.abs(m[k] - host[k]) < 1e-4, `matrix[${k}] ${m[k]} vs ${host[k]}`)
})

test('an earring goes behind the face as the head turns its side away, not toward it', () => {
  const face = { cx: 500, x0: 300, x1: 700 }
  assert.equal(earSideOf(720, face), 1)
  assert.equal(earSideOf(280, face), -1)
  assert.equal(earSideOf(520, face), 0, 'one hung in front of the face is on no side')
  const at = (degrees: number) => Math.sin((degrees * Math.PI) / 180)
  // A head turned toward the right of the picture takes its right side away.
  assert.equal(earBehindFace(1, at(30)), 1, 'the face hides the far one')
  assert.equal(earBehindFace(-1, at(30)), 0, 'the near one stays in front')
  assert.equal(earBehindFace(1, 0), 0, 'at rest it is as drawn')
  assert.equal(earBehindFace(1, 0, 1), 0, 'and once back there')
  // Swaying about where it changes, it changes once.
  const seen: number[] = []
  let was = 0
  for (const degrees of [0, 1.5, 2.1, 1.9, 2.1, 1.5, 2.5, 8, 13, 8, 2, 0.5, -0.1, 0.5, 1.9, -3]) seen.push(was = earBehindFace(1, at(degrees), was))
  assert.deepEqual(seen, [0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0])
})

test('an earring drawn over the face at rest lies on it, one that only touches its edge does not', () => {
  const solid = (width: number, height: number) => ({ width, height, pixels: new Uint8ClampedArray(width * height * 4).fill(255) })
  const face = { x: 300, y: 200, w: 400, h: 400 }
  const drop = (x: number) => ({ x, y: 400, w: 50, h: 100 })
  const over = (x: number) => liesOnFace([[drop(x), solid(25, 50)]], face, solid(200, 200))
  assert.ok(!over(250) && !over(700))
  assert.ok(over(260) && over(280) && over(400))
  assert.ok(!liesOnFace([[drop(280), null]], face, solid(200, 200)))
  // All its layers together: a thin one over the face takes a big one beside it along only by its share of both.
  assert.ok(liesOnFace([[drop(250), solid(25, 50)], [drop(400), solid(25, 50)]], face, solid(200, 200)))
})

test('an ear drawn well past the face\'s edge, and not up over the face, is a long one', () => {
  const face = { x0: 300, x1: 700, y0: 200 }
  const ear = (x: number, y = 400, role = 'ears') => ({ role, x, y, w: 180 })
  for (const role of ['ears', 'ears-l', 'ears-r']) assert.ok(longEar(1, face, [ear(660, 400, role)]) && longEar(-1, face, [ear(160, 400, role)]))
  assert.ok(!longEar(1, face, [ear(660, 400, 'front-hair')]))
  assert.ok(!longEar(-1, face, [ear(660)]), 'only the ear of its own side')
  // Past the edge by half the face's half-width and no more; a plain one goes to about a third.
  assert.ok(longEar(1, face, [ear(621)]) && !longEar(1, face, [ear(620)]))
  assert.ok(longEar(-1, face, [ear(199)]) && !longEar(-1, face, [ear(200)]))
  assert.ok(longEar(1, face, [ear(660, 200)]) && !longEar(1, face, [ear(660, 199)]), 'a cat\'s, over the face')
  // Both ears in one layer.
  assert.ok(longEar(1, face, [{ role: 'ears', x: 170, y: 400, w: 660 }]))
})

/** A hair ornament: a full piece pinned in the hair (rows 0-59) with three chains hanging below it (rows 60-119). */
function ornament(chains = true) {
  const width = 40
  const height = 120
  const pixels = new Uint8ClampedArray(width * height * 4)
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const piece = y < 60 && x >= 4 && x < 36
      const chain = chains && y >= 60 && (x === 8 || x === 20 || x === 32)
      if (piece || chain) pixels[(y * width + x) * 4 + 3] = 255
    }
  }
  return { width, height, pixels }
}

test('a head ornament hangs from the bottom of the piece pinned in the hair, not from its top', () => {
  const source = { x: 100, y: 200, w: 40, h: 120 }
  const from = ornamentHangStart(source, ornament())!
  assert.equal(from.y, 260)
  assert.ok(Math.abs(from.x - 120.5) < 1, `under the middle of the chains: ${from.x}`)
  // Nothing hangs: the ornament never swings.
  assert.equal(ornamentHangStart(source, ornament(false)), null)
})

test('the inventory\'s hanging hair ornament swings its chains only; the pinned piece stays on its host', () => {
  const source = { name: 'headwear', role: 'headwear', group: 'head', x: 100, y: 200, w: 40, h: 120 } as Anime25DPlaybackLayer
  const art = ornament()
  const playback = {
    anchors: { face: { x0: 0, x1: 200, y0: 100, y1: 400, cx: 100, cy: 250 } },
    partProfile: { parts: [{ layer: 'headwear', motion: 'dangle', separate: true, stiffness: 0.35, weight: 0.4, box: [100, 200, 140, 320], anchor: [120, 205] }] },
  } as never
  const physics = bindHangingPhysics(source, { x: 120, y: 230 }, playback, () => art)!
  assert.deepEqual(physics.from && Math.round(physics.from.y), 260)
  const rest = Float32Array.from([120, 210, 120, 255, 120, 300, 120, 320])
  const layer = { source, rest, attachment: { y: 230 }, earwearPhysics: physics } as Parameters<typeof bindHangBend>[0]
  bindHangBend(layer, playback.partProfile)
  const weights = Array.from(layer.hangBend!)
  assert.deepEqual(weights.slice(0, 2), [0, 0], 'the pinned piece')
  assert.deepEqual(weights.slice(2), [1, 1], 'the chains')
})

test('an earring made to hang still hangs as it rests from where its first two frames find its host, not swung by the jump', () => {
  const settled = new EarwearPhysics(100, 450, 1)
  let rest = matrix(20, 0.4)
  for (let i = 0; i < 600; i++) {
    rest = matrix(20, 0.4)
    settled.apply(anchor, rest, i / 60, 0, 0, true)
  }
  const p = new EarwearPhysics(100, 450, 1)
  p.hangStill()
  // Its first frame finds the host where bones not yet posed have it; a repeat of a frame does not count.
  p.apply(anchor, matrix(), 0, 0, 0, true)
  p.apply(anchor, matrix(), 0, 0, 0, true)
  for (let i = 1; i < 60; i++) {
    const m = matrix(20, 0.4)
    p.apply(anchor, m, i / 60, 0, 0, true)
    for (let k = 0; k < 9; k++) assert.ok(Math.abs(m[k] - rest[k]) < 1e-5, `frame ${i} m${k} ${m[k]} ${rest[k]}`)
  }
  // Left to itself, it starts carried as drawn and swings.
  const q = new EarwearPhysics(100, 450, 1)
  q.apply(anchor, matrix(), 0, 0, 0, true)
  const m = matrix(20, 0.4)
  q.apply(anchor, m, 1 / 60, 0, 0, true)
  assert.ok(Math.abs(m[3] - rest[3]) > 0.05)
})
