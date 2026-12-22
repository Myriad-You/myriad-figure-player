import type { Anime25DPart, Anime25DPlayback, Anime25DPlaybackLayer } from '../package/types'
import type { PieceKind } from './piecePhysics'
import assert from 'node:assert/strict'
import test from 'node:test'
import { bindHangingPhysics, EarwearPhysics } from './earwearPhysics'
import { PENDULUM_DEFAULT } from './partPhysics'
import { splitHangingParts } from './partSplit'
import { pieceMaterialOf, PiecePhysics, pieceSettles } from './piecePhysics'

const SATIN: Anime25DPart = { name: 'bow', layer: 'topwear:bow', separate: true, box: [0, 0, 400, 300], anchor: [200, 100], bone: 'chest', motion: 'flutter', material: 'satin', stiffness: 0.3, weight: 0.2 }

/** A piece's hem's corner (a bow's tail tip), how far from where it is carried, each sixtieth, its garment at `x(t)`. */
function swingOf(kind: PieceKind, x: (t: number) => number, seconds: number, settles: boolean): number[] {
  const points: number[] = []
  for (let y = 0; y <= 300; y += 20) {
    for (let px = 0; px <= 400; px += 20) points.push(px, y)
  }
  const rest = new Float32Array(points)
  const physics = new PiecePhysics(kind, pieceMaterialOf(SATIN, kind), rest, Array.from({ length: points.length / 2 }, (_, i) => i), [200, 100], 480, settles)
  const tip = 15 * 21
  return Array.from({ length: Math.round(seconds * 60) }, (_, f) => {
    const deformed = rest.slice()
    physics.apply(f / 60, true, false, rest, deformed, new Float32Array([1, 0, 0, 0, 1, 0, x(f / 60), 0, 1]))
    return deformed[tip * 2]! - rest[tip * 2]!
  })
}

const bowSwing = (x: (t: number) => number, seconds: number, settles: boolean): number[] => swingOf('bow', x, seconds, settles)

/** An earring's foot, the same. */
function earringSwing(x: (t: number) => number, seconds: number, settles: boolean): number[] {
  const physics = new EarwearPhysics(100, 480, 1, PENDULUM_DEFAULT, null, settles)
  return Array.from({ length: Math.round(seconds * 60) }, (_, f) => {
    const m = new Float32Array([1, 0, 0, 0, 1, 0, x(f / 60), 0, 1])
    physics.apply({ x: 0, y: 0 }, m, f / 60, 0, 0, true)
    return m[3]! * 100
  })
}

const furthest = (swing: number[]): number => Math.max(...swing.map(Math.abs))
const stop = (t: number): number => 40 * Math.min(1, Math.max(0, t - 0.5) / 0.2)
/** Seconds after the stop until it stays within 2 px. */
const stillAfter = (swing: number[]): number => (swing.findLastIndex(s => Math.abs(s) > 2) + 1) / 60 - 0.7

for (const [name, swing] of [['a bow', bowSwing], ['an earring', earringSwing]] as const) {
  test(`${name} carried to and fro swings as its own spring does, at any rate and size`, () => {
    for (const period of [0.4, 0.7, 1, 1.5, 3]) {
      for (const size of [2, 12]) {
        const x = (t: number): number => size * Math.sin(2 * Math.PI * t / period)
        const [braked, free] = [true, false].map(settles => furthest(swing(x, 9, settles).slice(-Math.round(2 * period * 60))))
        assert.ok(Math.abs(braked! / free! - 1) < 0.03, `±${size} every ${period} s: ${braked} vs ${free}`)
      }
    }
  })

  test(`${name} slowed to two fifths of its speed is not braked, and is braked again at a second stop`, () => {
    // Taken up to 200 px/s over 4 s, and at 6 s down to 80 in a tenth of one.
    const on = (t: number): number => 25 * Math.min(t, 4) ** 2 + 200 * Math.max(0, t - 4) - 600 * Math.min(0.1, Math.max(0, t - 6)) ** 2 - 120 * Math.max(0, t - 6.1)
    const [slowed, loose] = [swing(on, 9, true).slice(360), swing(on, 9, false).slice(360)]
    assert.ok(slowed.every((s, f) => Math.abs(s - loose[f]!) < 0.5), `${Math.max(...slowed.map((s, f) => Math.abs(s - loose[f]!)))} apart`)
    const twice = swing(t => stop(t) + stop(t - 3), 8, true)
    assert.ok(Math.abs(stillAfter(twice) - 3 - stillAfter(swing(stop, 6, true))) < 0.1, `${stillAfter(twice) - 3}`)
  })

  test(`${name} is thrown as far when its support stops, and is still far sooner`, () => {
    const [braked, free] = [swing(stop, 6, true), swing(stop, 6, false)]
    assert.ok(Math.abs(furthest(braked) / furthest(free) - 1) < 0.03, `${furthest(braked)} vs ${furthest(free)}`)
    assert.ok(stillAfter(braked) < 0.9, `still ${stillAfter(braked)} s after`)
    assert.ok(stillAfter(braked) < 0.65 * stillAfter(free), `${stillAfter(braked)} vs ${stillAfter(free)}`)
  })
}

test('a front tilted about its hem, which only its top is carried by, is thrown as far as its own spring throws it', () => {
  const points: number[] = []
  for (let y = 0; y <= 300; y += 20) {
    for (let px = 0; px <= 100; px += 20) points.push(px, y)
  }
  const rest = new Float32Array(points)
  const tip = (rest.length / 2 - 3) * 2
  const front: Anime25DPart = { ...SATIN, name: 'front', motion: 'sway', box: [0, 0, 100, 300], anchor: [50, 0] }
  const [braked, free] = [true, false].map((settles) => {
    const physics = new PiecePhysics('panel', pieceMaterialOf(front, 'panel'), rest, Array.from({ length: points.length / 2 }, (_, i) => i), [50, 0], 480, settles)
    const at = Array.from({ length: 720 }, (_, f) => {
      const deformed = rest.slice()
      const [c, s] = [Math.cos(stop(f / 60) / 200), Math.sin(stop(f / 60) / 200)]
      physics.apply(f / 60, true, false, rest, deformed, new Float32Array([c, s, 0, -s, c, 0, 50 - 50 * c + 300 * s, 300 - 50 * s - 300 * c, 1]))
      return deformed[tip]!
    })
    // Tilted, it hangs aside of where it is drawn: its throw, the way it was carried, is told from where it comes to rest.
    return Math.max(...at.slice(45)) - at.at(-1)!
  })
  assert.ok(free! > 5, `${free}`)
  assert.ok(Math.abs(braked! / free! - 1) < 0.05, `${braked} vs ${free}`)
})

test('no piece runs away under the brake: of any stuff, short or long, at any frame rate', () => {
  const runaway: string[] = []
  for (const kind of ['rope', 'pendant', 'bow', 'panel', 'collar', 'skirt'] as const) {
    for (const material of ['chiffon', 'satin', 'cotton', 'leather', 'chain', 'metal']) {
      for (const length of [0.06, 0.1, 0.19, 0.4, 0.8]) {
        for (const rate of [30, 60, 120]) {
          const h = length * 480
          // A hair under a frame, or rounding cuts some frames one step finer than the rate does.
          const frame = 1 / rate - 1e-7
          const points: number[] = []
          for (let y = 0; y <= 12; y++) {
            for (let x = 0; x <= 4; x++) points.push(x * h / 12, y * h / 12)
          }
          const rest = new Float32Array(points)
          const part: Anime25DPart = { ...SATIN, material, stiffness: 1, weight: 1, box: [0, 0, h / 3, h], anchor: [h / 6, 0] }
          const furthestOff = [true, false].map((settles) => {
            const physics = new PiecePhysics(kind, pieceMaterialOf(part, kind), rest, Array.from({ length: points.length / 2 }, (_, i) => i), [h / 6, 0], 480, settles)
            const { chains } = physics as unknown as { chains: Array<{ offset: Float32Array }> }
            let far = 0
            for (let f = 0; f < 3 * rate; f++) {
              physics.apply(f * frame, true, false, rest, rest.slice(), new Float32Array([1, 0, 0, 0, 1, 0, stop(f * frame), 0, 1]))
              for (const chain of chains) { for (const o of chain.offset) far = Math.max(far, Number.isFinite(o) ? Math.abs(o) : Infinity)
}
            }
            return far
          })
          if (!(furthestOff[0]! <= 1.1 * furthestOff[1]! + 1)) runaway.push(`${kind} ${material} ${length} at ${rate}: ${furthestOff[0]!.toPrecision(3)} vs ${furthestOff[1]!.toPrecision(3)}`)
        }
      }
    }
  }
  assert.deepEqual(runaway, [])
})

/** What they swing, in pixels, tuned by eye: a change to a drive, a spring or a limit shows here. */
const TUNED = { bowFast: 16.24, bowSlow: 17.1, bowStop: 36.67, earringFast: 6.68, earringStop: 13.94, skirtSway: 16.79, skirtStop: 12.92, panelSway: 14.1, panelStop: 11.19 }

test('how far a bow, an earring, a skirt and a front swing is held to what it was tuned to', () => {
  const sway = (period: number) => (t: number): number => 6 * Math.sin(2 * Math.PI * t / period)
  // Worn cloth is near its limit sooner, and there swings as far however hard it is driven.
  const small = (x: (t: number) => number) => (t: number): number => x(t) / 6
  const seen = {
    bowFast: furthest(bowSwing(sway(0.7), 9, true).slice(-120)),
    bowSlow: furthest(bowSwing(sway(1.5), 9, true).slice(-180)),
    bowStop: furthest(bowSwing(stop, 4, true)),
    earringFast: furthest(earringSwing(sway(0.7), 9, true).slice(-120)),
    earringStop: furthest(earringSwing(stop, 4, true)),
    skirtSway: furthest(swingOf('skirt', small(sway(1)), 9, true).slice(-120)),
    skirtStop: furthest(swingOf('skirt', small(stop), 4, true).slice(42)),
    panelSway: furthest(swingOf('panel', small(sway(1)), 9, true).slice(-120)),
    panelStop: furthest(swingOf('panel', small(stop), 4, true).slice(42)),
  }
  for (const [name, was] of Object.entries(TUNED)) {
    const is = seen[name as keyof typeof seen]
    assert.ok(Math.abs(is / was - 1) < 0.1, `${name}: ${is.toFixed(2)}, tuned to ${was}`)
  }
})
test('a bow is brought to rest by where it is tied, not by its name; one at the throat or on the waist rings out', () => {
  const face = { y0: 200, y1: 700 }
  const settles = (y: number, bone = 'chest', kind: 'bow' | 'collar' = 'bow'): boolean => pieceSettles(kind, { anchor: [0, y], bone }, face)
  assert.equal(settles(1030), true)
  for (const bone of ['spine', 'neck', 'torso']) assert.equal(settles(1030, bone), true, bone)
  for (const bone of ['hips', 'pelvis', 'waist', 'thighR']) assert.equal(settles(1300, bone), false, bone)
  assert.equal(settles(840), false)
  assert.equal(settles(840, 'chest', 'collar'), true)
})

test('what hangs from the hair or a head ornament rings out; what hangs elsewhere is brought to rest', () => {
  const after = (host: string): number => {
    const w = 400
    const h = 480
    // A charm in the middle of its host, cut out of it as an inventory's hanging part is (partSplit.ts).
    const part = { ...SATIN, name: 'charm', layer: 'host', bone: host === 'neckwear' ? 'neck' : 'head', motion: 'dangle' as const, material: 'metal', separate: false, box: [180, 100, 220, 220] as [number, number, number, number], anchor: [200, 100] as [number, number] }
    const layer = { name: 'host', role: host, x: 0, y: 0, w, h, strands: [], atlas: { x: 0, y: 0, w: 1, h: 1 } } as unknown as Anime25DPlaybackLayer
    const profile = { version: 1 as const, source: 'ai-vision' as const, parts: [part] }
    const pixels = new Uint8Array(w * h * 4)
    for (let y = 0; y < h; y++) {
      for (let x = 0; x < w; x++) pixels.set(x >= 185 && x < 215 && y >= 100 && y < 220 ? [230, 180, 40, 255] : y < 100 ? [60, 50, 90, 255] : [0, 0, 0, 0], (y * w + x) * 4)
    }
    const [cut] = splitHangingParts([layer], profile, { width: w, height: h }, () => ({ pixels, width: w, height: h }))
    assert.ok(cut, `cut out of ${host}`)
    const playback = { partProfile: profile, anchors: { face: { x0: 0, x1: 400, y0: 0, y1: 480, cx: 200, cy: 240 } }, layers: [layer] } as unknown as Anime25DPlayback
    const physics = bindHangingPhysics(cut.source, { x: 200, y: 100 }, playback, () => null)
    assert.ok(physics, `swings on ${host}`)
    return stillAfter(Array.from({ length: 360 }, (_, f) => {
      const m = new Float32Array([1, 0, 0, 0, 1, 0, stop(f / 60), 0, 1])
      physics.apply({ x: 0, y: 0 }, m, f / 60, 0, 0, true)
      return m[3]! * 120
    }))
  }
  const neck = after('neckwear')
  for (const host of ['front-hair', 'back-hair', 'headwear']) assert.ok(after(host) > 1.3 * neck, `${host}: ${after(host)} vs ${neck}`)
})
