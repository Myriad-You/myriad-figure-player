// What the TypeScript player's own driving (`Anime25DBasicDriving`, as `FigurePlayer` steps it) writes, substep by
// substep, for rust/src/tests_driving.rs and swift/Tests/MyriadFigurePlayerTests/DrivingTests.swift: the test figure
// (src/fixtures/test-figure/) bound four ways (a bust; standing on the canvas's bottom; a bust with turn keys of her head
// and body, a collar, sleeves and an outfit that holds her in; and that one standing), each driven through the same
// `SCRIPT` at its own frame rate (`RATES`: steady, slow, quick, and frames long enough to be split and caught up on). Each substep: its `dt` and `time` as the stage's clock gives them (stage.ts `tick`),
// and after the driving's step every driver number of `current` (by docs/driver.json name), its switches, the
// closed-eye drawings' share (left, right) and the irises' rebound. The driving's chances come from a seeded generator;
// `draws` lists every one it took, in order, for a port to take the same. Nothing here needs a GPU: the driving never
// reads the stage (the stage's own carry and weight are let go before each step, stage.ts `smoothDriver`). Run from the
// repository root:
//
//   pnpm exec tsx rust/scripts/driving-oracle.ts > rust/fixtures/driving-oracle.json

import type { Anime25DDriver } from '../../src/anime25drig/driver'
import type { Anime25DPlaybackDocument } from '../../src/anime25drig/types'
import { readFileSync } from 'node:fs'
import process from 'node:process'
import { Anime25DBasicDriving } from '../../src/anime25drig/basicDriving'
import { animationCatchupSeconds, animationElapsedSeconds, animationSubstepCount } from '../../src/anime25drig/frameClock'
import { deriveAnime25DMotionEnvelopeProfile } from '../../src/anime25drig/motionEnvelope'
import { readAnime25DPlayback } from '../../src/anime25drig/packageFormat'
import { resolveAnime25DLayerSemantics } from '../../src/rig/anime25dLayerSemantics'
import { driverManifest } from '../../src/anime25drig/driverManifest'

/** What a host does at a moment (seconds of the stage's clock, before the frame that passes it is ticked). */
type Step =
  | { set: Partial<Anime25DDriver> }
  | { pointer: [number, number, boolean] }
  | { blinkNow: true }

/**
 * Idle first (sway, her own blinks), then a look carried far (a blink as it sets off), drowsy lids and a blink asked
 * for, one lid held shut (her second closed-eye drawing takes over) and the other between the thresholds, crying,
 * the silly face over a talking mouth and the maniac face (a look under each, and no blink for it, but one asked
 * for), the pointer followed in and out, a pose the envelope holds back, wide eyes, idling switched off mid-blink (a
 * blink asked for as her eyes leave off staring, its wait as asked, not as shown; a look taken with her blinks off)
 * and on again, the special eyes. Some values out of range, clamped.
 */
const SCRIPT: Array<[number, Step]> = [
  [1.0, { set: { headYaw: 0.6, gazeX: -0.8, gazeY: 0.3 } }],
  [1.6, { set: { headYaw: -0.7, gazeX: 0.9 } }],
  [2.0, { set: { lidL: 0.45, lidR: 0.5 } }],
  [2.5, { blinkNow: true }],
  [2.6, { set: { lidL: 0.1, lidR: 0.32 } }],
  [2.9, { set: { lidL: 1, lidR: 1, headYaw: 0, gazeX: 0, gazeY: 0 } }],
  [3.0, { set: { eyeCry: 1 } }],
  [4.0, { set: { eyeCry: 0, silly: 1, jaw: 0.6, mouthWide: 0.5, mouthSeal: 0.3 } }],
  [4.4, { set: { headYaw: 0.7, gazeX: 0.8 } }],
  [4.7, { blinkNow: true }],
  [5.0, { set: { silly: 0, maniac: 0.8, jaw: 0, headYaw: 0, gazeX: 0 } }],
  [5.5, { set: { maniac: 0, mouthWide: 0, mouthSeal: 0, followPointer: true } }],
  [5.6, { pointer: [0.5, -0.3, true] }],
  [6.5, { pointer: [-0.7, 0.4, true] }],
  [7.0, { pointer: [-0.9, 0.9, true] }],
  [7.5, { pointer: [0.2, 0.1, false] }],
  [8.0, { set: { torsoTurn: 0.7, bodyLean: 0.9, headPitch: -0.95, headYaw: 1.7, armY: 0.8, armPos: -0.9, armRaiseL: 0.9 } }],
  [9.0, { set: { eyeWide: 1, lipCurve: 0.6, lovestruck: 0.5 } }],
  [9.4, { set: { idleSway: false, autoBlink: false, lovestruck: 0, eyeWide: 0 } }],
  [9.45, { blinkNow: true }],
  [9.7, { set: { headYaw: -0.3, gazeX: -0.9 } }],
  [10.2, { set: { idleSway: true, autoBlink: true, followPointer: false, headYaw: -0.5, torsoTurn: 0, bodyLean: 0, headPitch: 0.4, eyeDizzy: 0.8, anger: 1 } }],
  [11.0, { set: { eyeDizzy: 0, anger: 0, eyeSqueeze: 1 } }],
  [11.5, { set: { eyeSqueeze: 0, speechless: 1, mouthRound: 0.7 } }],
]
const SECONDS = 13.2

/** Frame lengths, repeated: steady 60, steady 30, quick 144, and frames long enough to take several substeps. */
const RATES: Record<string, number[]> = {
  '60': [1 / 60],
  '30': [1 / 30],
  'mixed': [1 / 144, 1 / 144, 0.11, 1 / 60, 0.3, 0.017, 0.06],
}

/** Each figure's seed (`FIGURES`). */
const SEEDS = (process.env.DRIVING_ORACLE_SEEDS ?? '3,31,67,59').split(',').map(Number)

/** Keyed turns of her head and body, a collar and two sleeves, and an outfit that holds her in. */
function keyed(playback: Record<string, any>, manifest: Record<string, any>): void {
  const pulled = (by: number) => ({ box: [74, 35, 226, 237], grid: 2, back: [-12, -4, 12, 4, -6, 6, 6, -6].map(v => v * by) })
  playback.turnKeyforms = { 'face': { plus: pulled(1), minus: pulled(-1) } }
  playback.bodyTurnKeyforms = { topwear: { plus: { box: [20, 250, 280, 400], grid: 2, back: [-6, 0, 6, 0, -3, 2, 3, -2] }, minus: { box: [20, 250, 280, 400], grid: 2, back: [6, 0, -6, 0, 3, -2, -3, 2] } } }
  const layers = playback.layers as Array<Record<string, unknown>>
  const top = layers.find(layer => layer.name === 'topwear')!
  layers.push({ ...top, name: 'collar-front', role: 'collar-front', x: 110, y: 230, w: 80, h: 30, z: layers.length })
  layers.push({ ...top, name: 'handwear-L', role: 'handwear', side: 'L', x: 4, y: 330, w: 40, h: 60, z: layers.length })
  layers.push({ ...top, name: 'handwear-R', role: 'handwear', side: 'R', x: 256, y: 330, w: 40, h: 60, z: layers.length })
  manifest.outfitProfile = { torsoTwistScale: 0.6, secondaryMotionScale: 0.5 }
}

function standing(playback: Record<string, any>): void {
  playback.anchors.groundY = playback.pixelCanvas.height
}

/**
 * The ways the test figure is bound: each a change of her package, the frame rate it is driven at, and the seed of her
 * chances (each its own, so that her own blinks fall differently, and each takes a double blink).
 */
const FIGURES: Array<{ name: string, rate: string, seed: number, edit: (playback: Record<string, any>, manifest: Record<string, any>) => void }> = [
  { name: 'bust', rate: '60', seed: SEEDS[0], edit: () => {} },
  { name: 'standing', rate: '30', seed: SEEDS[1], edit: standing },
  { name: 'keyed', rate: 'mixed', seed: SEEDS[2], edit: keyed },
  { name: 'standing-keyed', rate: '60', seed: SEEDS[3], edit: (playback, manifest) => { keyed(playback, manifest); standing(playback) } },
]

/** Her second closed-eye drawings (`eye-close2`), so that which of the two shows is followed too. */
function addSecondClosedEyes(playback: Record<string, any>): void {
  const layers = playback.layers as Array<Record<string, unknown>>
  for (const side of ['L', 'R']) {
    const closed = layers.find(layer => layer.name === `eye-close-${side}`)!
    layers.push({ ...closed, name: `eye-close2-${side}`, role: 'eye-close2', fade: 'eyeClose', side, z: layers.length })
  }
}

function run(manifest: Record<string, any>, rate: number[], seed: number) {
  const document = manifest.anime25dPlayback as Anime25DPlaybackDocument
  const read = readAnime25DPlayback(document)
  const playback = { ...read, layers: read.layers.map(resolveAnime25DLayerSemantics) }
  // No hands passed (`linked`, `touchingHead`, which the stage reads from her pixels): the test figure's sleeves neither
  // join nor reach her head, and the native test holds her envelope to this one.
  const envelope = deriveAnime25DMotionEnvelopeProfile(playback, manifest)
  const draws: number[] = []
  const random = () => {
    seed = (seed * 16807) % 2147483647
    const draw = seed / 2147483647
    draws.push(draw)
    return draw
  }
  const driving = new Anime25DBasicDriving(random)
  const measured = driving.measure(playback)
  driving.shared.closedEyes.bind(playback.layers)
  driving.bind(measured, envelope)
  const numbers = driverManifest().numbers.map(field => field.name as keyof Anime25DDriver)
  const switches = driverManifest().switches.map(field => field.name as keyof Anime25DDriver)
  const frames: unknown[] = []
  let time = 0
  let next = 0
  for (let frame = 0; time < SECONDS; frame++) {
    // What the host does before this frame: everything due by now.
    const steps: Step[] = []
    while (next < SCRIPT.length && SCRIPT[next]![0] <= time) steps.push(SCRIPT[next++]![1])
    for (const step of steps) {
      if ('set' in step) driving.set(step.set)
      else if ('pointer' in step) driving.setPointer(...step.pointer)
      else driving.blinkNow(time)
    }
    // The stage's clock (stage.ts `tick`).
    const delta = rate[frame % rate.length]!
    const elapsed = animationElapsedSeconds(delta)
    const catchup = animationCatchupSeconds(elapsed)
    const count = animationSubstepCount(catchup)
    const dt = catchup / count
    time += elapsed - catchup
    const substeps: unknown[] = []
    for (let i = 0; i < count; i++) {
      time += dt
      const drawn = draws.length
      driving.step(dt, time)
      const current = driving.shared.current
      const eyes = driving.shared.closedEyes
      const iris = driving.shared.irisRebound
      substeps.push({
        dt,
        time,
        draws: draws.length - drawn,
        current: numbers.map(name => current[name]),
        switches: switches.map(name => current[name]),
        closed: (['L', 'R'] as const).map(side => eyes.opacity({ fade: 'eyeClose', role: 'eye-close2', side })),
        iris: [iris.x, iris.y, iris.swell, iris.highlightX, iris.highlightY, iris.highlightScale],
      })
    }
    frames.push({ delta, steps, substeps })
  }
  return { measured, envelope, numbers, switches, draws, frames }
}

function main(): void {
  const dir = new URL('../../src/fixtures/test-figure/', import.meta.url)
  const figures = FIGURES.map(({ name, rate, seed, edit }) => {
    const manifest = JSON.parse(readFileSync(new URL('manifest.json', dir), 'utf8'))
    edit(manifest.anime25dPlayback, manifest)
    addSecondClosedEyes(manifest.anime25dPlayback)
    return { name, rate, seed, manifest, ...run(manifest, RATES[rate]!, seed) }
  })
  process.stdout.write(`${JSON.stringify({
    about: 'rust/scripts/driving-oracle.ts: the TypeScript player\'s basic driving (Anime25DBasicDriving) on the test figure bound as each of `figures` says (its manifest as given, its envelope and what the driving measured), driven by `script` (seconds, then what the host does: set, pointer, blinkNow) frame by frame at its rate; each frame its `delta`, what the host did before it, and each substep\'s dt, time, how many chances the driving drew in it, `current` (its numbers in `numbers` order, its switches in `switches` order), the share of the second closed-eye drawing of each eye, and the iris rebound [x, y, swell, highlightX, highlightY, highlightScale]. `draws` is every chance drawn, in order.',
    script: SCRIPT,
    figures,
  })}\n`)
}

main()
