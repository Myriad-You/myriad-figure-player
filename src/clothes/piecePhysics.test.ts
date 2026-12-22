import type { Anime25DPart, Anime25DPartProfile, Anime25DPlaybackLayer } from '../package/types'
import assert from 'node:assert/strict'
import test from 'node:test'
import { pieceKindOf, pieceMaterialOf, PiecePhysics, piecePhysicsFor, softLimit } from './piecePhysics'

function part(motion: Anime25DPart['motion'], material = 'satin'): Anime25DPart {
  return {
  name: 'x', layer: 'topwear:x', separate: true, box: [0, 0, 100, 100], anchor: [50, 0], bone: 'chest', motion, material, stiffness: 0.3, weight: 0.3,
}
}

test('a piece is told by what it is called first, then by how it moves and its shape', () => {
  assert.equal(pieceKindOf(part('flutter'), ['sailor-bow'], { w: 100, h: 100 }), 'bow')
  assert.equal(pieceKindOf(part('sway'), ['cardigan-front'], { w: 100, h: 400 }), 'panel')
  assert.equal(pieceKindOf(part('dangle'), ['bow-pendant'], { w: 30, h: 60 }), 'pendant')
  assert.equal(pieceKindOf(part('dangle'), ['obi-tassel'], { w: 30, h: 160 }), 'rope')
  assert.equal(pieceKindOf(part('dangle'), ['x'], { w: 30, h: 160 }), 'rope')
  assert.equal(pieceKindOf(part('dangle'), ['x'], { w: 40, h: 60 }), 'pendant')
  assert.equal(pieceKindOf(part('flutter'), ['x'], { w: 100, h: 80 }), 'bow')
  assert.equal(pieceKindOf(part('sway'), ['x'], { w: 100, h: 80 }), 'panel')
  assert.equal(pieceKindOf(part('sway'), ['sailor-collar'], { w: 300, h: 100 }), 'collar')
  assert.equal(pieceKindOf(part('sway'), ['pleated-skirt'], { w: 300, h: 200 }), 'skirt')
  assert.equal(pieceKindOf(part('flutter'), ['领结'], { w: 100, h: 100 }), 'bow')
})

test('a material: knit hangs heavier and swings less far than satin; metal is a rigid pendulum', () => {
  const knit = pieceMaterialOf(part('sway', 'knit'), 'panel')
  const satin = pieceMaterialOf(part('flutter', 'satin'), 'bow')
  const metal = pieceMaterialOf(part('dangle', 'metal'), 'pendant')
  assert.ok(knit.maxAngle < satin.maxAngle)
  assert.ok(knit.damping > satin.damping)
  assert.equal(metal.frequency, 0)
  assert.equal(metal.bend, 1)
  // A silk tassel still hangs as a pendulum.
  assert.equal(pieceMaterialOf(part('dangle', 'silk'), 'rope').frequency, 0)
})

/** A strip hanging from (50, 0) to (50, 200), vertices every 10 px down two columns. */
function strip(): { rest: Float32Array, drawn: number[] } {
  const points: number[] = []
  for (let y = 0; y <= 200; y += 10) points.push(45, y, 55, y)
  return { rest: new Float32Array(points), drawn: points.map((_, i) => i).filter(i => i < points.length / 2) }
}

for (const kind of ['panel', 'rope', 'pendant', 'collar', 'skirt', 'bow'] as const) {
  test(`a ${kind} at rest stays as drawn, on any screen map`, () => {
    const { rest, drawn } = strip()
    const material = pieceMaterialOf(part(kind === 'rope' || kind === 'pendant' ? 'dangle' : 'sway', kind === 'rope' || kind === 'pendant' ? 'metal' : 'knit'), kind)
    const physics = new PiecePhysics(kind, material, rest, drawn, [50, 0], 300)
    // Scaled and flipped upside down, as a clip-space map might be.
    const transform = new Float32Array([0.5, 0, 0, 0, -0.5, 0, 10, 300, 1])
    for (let f = 0; f < 90; f++) {
      const deformed = rest.slice()
      physics.apply(f / 30, true, false, rest, deformed, transform)
      for (let i = 0; i < rest.length; i++) assert.ok(Math.abs(deformed[i]! - rest[i]!) < 1e-3, `${kind} frame ${f} value ${i}: ${deformed[i]} vs ${rest[i]}`)
    }
  })
}

test('a pendant lags as its root moves, keeps its length, and settles where it is carried', () => {
  const { rest, drawn } = strip()
  const physics = new PiecePhysics('pendant', pieceMaterialOf(part('dangle', 'metal'), 'pendant'), rest, drawn, [50, 0], 300)
  const identity = new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1])
  physics.apply(0, true, false, rest, rest.slice(), identity)
  const tip = (rest.length / 2 - 1) * 2
  let swung = 0
  let last = new Float32Array(0)
  for (let f = 1; f <= 300; f++) {
    // The whole garment moves 40 px right over a third of a second, then stays.
    const shift = 40 * Math.min(1, f / 10)
    const deformed = rest.map((v, i) => (i % 2 === 0 ? v + shift : v))
    physics.apply(f / 30, true, false, rest, deformed, identity)
    const length = Math.hypot(deformed[tip]! - deformed[0]!, deformed[tip + 1]! - deformed[1]!)
    assert.ok(Math.abs(length - Math.hypot(rest[tip]! - rest[0]!, rest[tip + 1]! - rest[1]!)) < 1.5, `length ${length}`)
    swung = Math.max(swung, Math.abs(deformed[tip]! - deformed[0]! - (rest[tip]! - rest[0]!)))
    last = deformed
  }
  assert.ok(swung > 5, `it swung ${swung} px`)
  const settled = Math.abs(last[tip]! - last[0]! - (rest[tip]! - rest[0]!))
  assert.ok(settled < 1, `still ${settled} px off after 10 s`)
})

test('a wide panel and a skirt swing sideways with their hem level: no corner lifts, no fold opens', () => {
  for (const kind of ['panel', 'skirt'] as const) {
    // A sheet 240 px wide hanging 300 px from its top edge, vertices every 20 px.
    const points: number[] = []
    for (let y = 0; y <= 300; y += 20) { for (let x = 0; x <= 240; x += 20) points.push(x, y)
}
    const rest = new Float32Array(points)
    const drawn = Array.from({ length: points.length / 2 }, (_, i) => i)
    const physics = new PiecePhysics(kind, pieceMaterialOf(part('sway', 'cotton'), kind), rest, drawn, [120, 0], 300)
    const identity = new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1])
    physics.apply(0, true, false, rest, rest.slice(), identity)
    const hem = drawn.filter(v => rest[v * 2 + 1] === 300)
    let swung = 0
    let tilt = 0
    let fold = 0
    for (let f = 1; f <= 90; f++) {
      const shift = 30 * Math.sin((2 * Math.PI * f) / 72)
      const carried = rest.map((v, i) => (i % 2 === 0 ? v + shift : v))
      const deformed = carried.slice()
      physics.apply(f / 30, true, false, rest, deformed, identity)
      const dy = hem.map(v => deformed[v * 2 + 1]! - 300)
      swung = Math.max(swung, ...hem.map(v => Math.abs(deformed[v * 2]! - carried[v * 2]!)))
      tilt = Math.max(tilt, Math.max(...dy) - Math.min(...dy))
      // Neighbours down a column stay in order and about as far apart: no fold.
      for (const v of drawn) {
        const below = drawn.find(u => rest[u * 2] === rest[v * 2] && rest[u * 2 + 1] === rest[v * 2 + 1]! + 20)
        if (below === undefined) continue
        fold = Math.max(fold, Math.abs(Math.hypot(deformed[below * 2]! - deformed[v * 2]!, deformed[below * 2 + 1]! - deformed[v * 2 + 1]!) - 20))
      }
    }
    assert.ok(swung > 3, `${kind} swung ${swung} px`)
    assert.ok(tilt < 0.25 * swung, `${kind} hem tilted ${tilt} px for a ${swung} px swing`)
    assert.ok(fold < 4, `${kind} a column stretched or folded by ${fold} px`)
  }
})

test('a turn swings freely up to the knee, then eases into its limit and never passes it', () => {
  assert.equal(softLimit(0.05, 0.2), 0.05)
  assert.equal(softLimit(-0.1, 0.2), -0.1)
  const near = softLimit(0.2, 0.2)
  assert.ok(near > 0.15 && near < 0.2)
  assert.ok(softLimit(5, 0.2) <= 0.2 && softLimit(5, 0.2) > 0.199)
  assert.equal(softLimit(-5, 0.2), -softLimit(5, 0.2))
})

test('with physics off a piece goes as the garment carries it', () => {
  const { rest, drawn } = strip()
  const physics = new PiecePhysics('rope', pieceMaterialOf(part('dangle', 'silk'), 'rope'), rest, drawn, [50, 0], 300)
  const identity = new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1])
  for (let f = 0; f < 10; f++) {
    const deformed = rest.map((v, i) => (i % 2 === 0 ? v + f * 10 : v))
    const expected = deformed.slice()
    physics.apply(f / 30, false, false, rest, deformed, identity)
    assert.deepEqual([...deformed], [...expected])
  }
})

/** A bow: a knot at (200, 100), a loop out each side, a tail down each side to (150, 320) and (250, 320). */
function bow(): { rest: Float32Array, drawn: number[], tip: number, middle: number } {
  const points: number[] = []
  for (let i = 0; i <= 12; i++) { for (const w of [-10, 10]) points.push(200 - 7.5 * i, 100 + w - 1.5 * i, 200 + 7.5 * i, 100 + w - 1.5 * i)
}
  let tip = 0
  let middle = 0
  for (let i = 0; i <= 16; i++) {
    for (const w of [-9, 9]) {
      points.push(200 - (50 * i) / 16 + w, 100 + (220 * i) / 16)
      if (w === -9 && i === 16) tip = points.length / 2 - 1
      if (w === -9 && i === 8) middle = points.length / 2 - 1
      points.push(200 + (50 * i) / 16 + w, 100 + (220 * i) / 16)
    }
  }
  return { rest: new Float32Array(points), drawn: Array.from({ length: points.length / 2 }, (_, i) => i), tip, middle }
}

/** Eased from 0 to 1 with no jerk at either end. */
function eased(u: number): number {
  const t = Math.max(0, Math.min(1, u))
  return t * t * t * (10 - 15 * t + 6 * t * t)
}

test('a bow\'s tail bends into its swing: its tip goes further and later than its middle, and it does not wriggle', () => {
  const { rest, drawn, tip, middle } = bow()
  const physics = new PiecePhysics('bow', pieceMaterialOf(part('flutter', 'satin'), 'bow'), rest, drawn, [200, 100], 300)
  const identity = new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1])
  let tipPeak = 0; let tipAt = 0; let middlePeak = 0; let middleAt = 0
  let against = 0
  for (let f = 0; f <= 150; f++) {
    // The body sways 27 px (2 cm at this scale) aside over 0.8 s and stays.
    const shift = 27 * eased((f / 30 - 0.2) / 0.8)
    const deformed = rest.map((v, i) => (i % 2 === 0 ? v + shift : v))
    physics.apply(f / 30, true, false, rest, deformed, identity)
    const t = deformed[tip * 2]! - rest[tip * 2]! - shift
    const m = deformed[middle * 2]! - rest[middle * 2]! - shift
    // The swing through after the body has stopped.
    if (f > 30 && t > tipPeak) { tipPeak = t; tipAt = f }
    if (f > 30 && m > middlePeak) { middlePeak = m; middleAt = f }
    // Its middle well one way while its tip is well the other: a wriggle.
    if (Math.abs(t) > 20 && Math.abs(m) > 8 && Math.sign(t) !== Math.sign(m)) against++
  }
  assert.ok(tipPeak > 2.2 * middlePeak, `tip ${tipPeak} px, middle ${middlePeak} px: it bends`)
  assert.ok(tipAt > middleAt, `tip at frame ${tipAt}, middle at ${middleAt}: the tip comes later`)
  assert.equal(against, 0)
})

test('a pose jumped to leaves cloth where it was, then throws it on past the body: it is not kicked back', () => {
  const { rest, drawn, tip } = bow()
  const physics = new PiecePhysics('bow', pieceMaterialOf(part('flutter', 'satin'), 'bow'), rest, drawn, [200, 100], 300)
  const identity = new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1])
  let back = 0
  let on = 0
  for (let f = 0; f <= 90; f++) {
    // 27 px in a fifth of a second, as set() eases a pose.
    const shift = 27 * eased((f / 30 - 0.2) / 0.2)
    const deformed = rest.map((v, i) => (i % 2 === 0 ? v + shift : v))
    physics.apply(f / 30, true, false, rest, deformed, identity)
    const onScreen = deformed[tip * 2]! - rest[tip * 2]!
    // While the body moves and as it stops (afterwards the tail swings back and forth through where it was).
    if (f <= 14) back = Math.min(back, onScreen)
    on = Math.max(on, onScreen - shift)
  }
  assert.ok(back > -0.4 * 27, `its tip went ${-back} px back across the screen for a 27 px jump`)
  assert.ok(on > 27, `it swung ${on} px on past the body`)
})

test('idle air stirs a piece as it does the hair, and only when there is wind', () => {
  const { rest, drawn, tip } = bow()
  const identity = new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1])
  for (const wind of [true, false]) {
    const physics = new PiecePhysics('bow', pieceMaterialOf(part('flutter', 'satin'), 'bow'), rest, drawn, [200, 100], 300)
    let drift = 0
    for (let f = 0; f <= 600; f++) {
      const deformed = rest.slice()
      physics.apply(f / 30, true, wind, rest, deformed, identity)
      drift = Math.max(drift, Math.abs(deformed[tip * 2]! - rest[tip * 2]!))
    }
    // A face is 300 px (22 cm): a tail drifts about a centimetre, not a hand's width.
    if (wind) assert.ok(drift > 6 && drift < 30, `it drifts ${drift} px`)
    else assert.ok(drift < 1e-3, `it moved ${drift} px in still air`)
  }
})

/** A wide strip hanging 400 px from (100, 0), in three columns; the bottom of its middle column is its hem's middle. */
function hanging(): { rest: Float32Array, drawn: number[], hem: number } {
  const points: number[] = []
  for (let y = 0; y <= 400; y += 25) points.push(40, y, 100, y, 160, y)
  return { rest: new Float32Array(points), drawn: Array.from({ length: points.length / 2 }, (_, i) => i), hem: points.length / 2 - 2 }
}

test('worn cloth held in a sheared pose stays mostly as the pose carries it, and does not lie against its limit', () => {
  for (const kind of ['skirt', 'panel'] as const) {
    const { rest, drawn, hem } = hanging()
    const material = pieceMaterialOf(part('sway', 'cotton'), kind)
    const physics = new PiecePhysics(kind, material, rest, drawn, [100, 0], 300)
    const identity = new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1])
    // A turn shears the garment: its hem is carried 60 px aside of where it hung, over 0.8 s, and is held there.
    let off = 0
    for (let f = 0; f <= 240; f++) {
      const shear = 0.15 * eased((f / 30 - 0.5) / 0.8)
      const deformed = rest.slice()
      for (let v = 0; v < deformed.length; v += 2) deformed[v] += shear * rest[v + 1]!
      const carried = deformed[hem * 2]!
      physics.apply(f / 30, true, false, rest, deformed, identity)
      off = deformed[hem * 2]! - carried
    }
    // It hangs back toward how it was drawn by no more than its share (under a third of the 60 px), not by most of
    // it as it did when each joint passed its share on down the cloth.
    assert.ok(off < 0 && off > -0.34 * 60, `${kind} hangs ${off} px back of 60`)
    assert.ok(Math.abs(off) < 0.6 * material.maxAngle * 400, `${kind} is held at ${off} px, its limit ${material.maxAngle * 400}`)
  }
})

test('a body moving a head\'s width in a moment throws a bow\'s tail to about its limit, not far past it', () => {
  const { rest, drawn, tip } = bow()
  const material = pieceMaterialOf(part('flutter'), 'bow')
  const physics = new PiecePhysics('bow', material, rest, drawn, [200, 100], 300)
  const identity = new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1])
  const chains = (physics as unknown as { chains: Array<{ offset: Float32Array, count: number, rest: Float32Array, reach: number }> }).chains
  let furthest = 0
  let limit = 0
  for (let f = 0; f <= 240; f++) {
    // 380 px (some 28 cm at this face height) in 0.7 s, as a whole figure leaning from its feet carries its chest.
    const dx = 380 * eased((f / 30 - 0.5) / 0.7)
    const deformed = rest.slice()
    for (let v = 0; v < deformed.length; v += 2) deformed[v] += dx
    physics.apply(f / 30, true, false, rest, deformed, identity)
    for (const chain of chains) {
      const n = chain.count - 1
      const length = Math.hypot(chain.rest[n * 2]! - chain.rest[0]!, chain.rest[n * 2 + 1]! - chain.rest[1]!)
      const share = Math.hypot(chain.offset[n * 2]!, chain.offset[n * 2 + 1]!) / (material.maxAngle * chain.reach * length)
      if (share > furthest) { furthest = share; limit = material.maxAngle * chain.reach * length }
    }
  }
  assert.ok(tip >= 0)
  // Unlimited, its offset ran to four times its limit, and it lay against the limit for a second.
  assert.ok(furthest > 0.5 && furthest < 1.6, `thrown ${furthest} of its limit (${limit} px)`)
})

test('only a garment\'s piece with a moving part of its own swings', () => {
  // A 100 × 200 strip of two columns of vertices, drawn as triangles.
  const rest: number[] = []
  for (let y = 0; y <= 200; y += 20) rest.push(0, y, 100, y)
  const indices: number[] = []
  for (let row = 0; row < 10; row++) indices.push(row * 2, row * 2 + 1, row * 2 + 2, row * 2 + 1, row * 2 + 3, row * 2 + 2)
  const layer = (name: string, piece?: string) => ({ name, role: 'topwear', piece }) as unknown as Anime25DPlaybackLayer
  const profile = (overrides: Partial<Anime25DPart>): Anime25DPartProfile => ({
    version: 1,
    source: 'ai-vision',
    parts: [{ ...part('flutter'), name: 'tail', layer: 'topwear:sailor-bow', box: [0, 0, 100, 200], ...overrides }],
  })
  const swings = (source: Anime25DPlaybackLayer, parts: Anime25DPartProfile | undefined): PiecePhysics | null =>
    piecePhysicsFor(source, parts, undefined, Float32Array.from(rest), Uint16Array.from(indices), { y0: -400, y1: 0 })
  const bow = layer('topwear:sailor-bow', 'topwear:sailor-bow')
  assert.equal(swings(bow, profile({}))?.kind, 'bow')
  // The label names its kind where the id does not.
  const named = layer('topwear:trim', 'topwear:trim')
  assert.equal(piecePhysicsFor(named, profile({ layer: 'topwear:trim' }), 'Sailor collar', Float32Array.from(rest), Uint16Array.from(indices), { y0: -400, y1: 0 })?.kind, 'collar')
  // Not a piece (a whole garment, or a layer of no piece); no part of its own; a part that does not move or shares its layer.
  assert.equal(swings(layer('topwear', 'topwear'), profile({ layer: 'topwear' })), null)
  assert.equal(swings(layer('topwear'), profile({ layer: 'topwear' })), null)
  assert.equal(swings(bow, undefined), null)
  assert.equal(swings(bow, profile({ layer: 'topwear:cardigan' })), null)
  assert.equal(swings(bow, profile({ motion: 'rigid' })), null)
  assert.equal(swings(bow, profile({ separate: false })), null)
  // A piece of what is not a garment: an earring's own layer has its own swing.
  const earring = { name: 'earwear:star-drop@l', role: 'earwear', piece: 'earwear:star-drop@l' } as unknown as Anime25DPlaybackLayer
  assert.equal(swings(earring, profile({ layer: 'earwear:star-drop@l', motion: 'dangle' })), null)
})
