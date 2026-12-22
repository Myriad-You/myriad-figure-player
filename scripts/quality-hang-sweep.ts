// How far what hangs swings at the rates a figure is moved at, and how soon it is still after a stop: the stage
// stepped in Node (as scripts/quality-sim.ts), once with physics and once without, the swing being how far the drawn
// vertices of a hanging layer are apart in the two.
//
//   node_modules/.bin/tsx scripts/quality-hang-sweep.ts <package dir> <out.json>
//
// Steady: the head turned and tilted and the body swayed to and fro (a sine) at five periods at an everyday size, and at
// one a larger size; the furthest a layer swings over two rounds once it is steady, in canvas pixels.
// Stops: a turn and a tilt jumped to in 0.2 s, held 6 s; the furthest it swings from the pose's end on, from where the pose alone
// puts it (`peak`) and from where it comes to rest (`fromRest`), and the frames (30 a second) from the
// pose's end after which it stays within 2 px, and within 1.5 px, of where it rests.
// Hair is not measured. Two of these files, before and after a change, are compared by scripts/quality-hang-compare.py.

import type { Pose } from './quality-stage.page'
import { readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import process from 'node:process'
import { isRigManifest } from '../src/package/manifest/manifestValidation'
import { Anime25DStage } from '../src/stage/stage'
import { fakeGl } from '../src/stage/stage.test-support'
import { readPng } from './parity'
import { installPage } from './quality-sim'
import { DirectDriving } from './quality-stage.page'

const PERIODS = [0.4, 0.7, 1, 1.5, 2.4]
/** Each axis's everyday size, taken at every period, and a larger one, taken at LARGE_AT. */
const SIZES: Readonly<Record<string, readonly [number, number]>> = { headYaw: [0.25, 0.7], headRoll: [0.25, 0.7], bodyLean: [0.1, 0.4] }
const LARGE_AT = 0.7
const MOVES: ReadonlyArray<{ name: string, to: Pose, ease: number }> = [
  { name: 'stop-yaw', to: { headYaw: -1 }, ease: 0.2 },
  { name: 'stop-roll', to: { headRoll: 1 }, ease: 0.2 },
]
const HANGS = /^(?:earwear|headwear|neckwear|topwear|bottomwear)/

interface Twin { stage: Anime25DStage<unknown>, driving: DirectDriving, still: boolean }

async function twin(manifest: { anime25dPlayback: never }, still: boolean): Promise<Twin> {
  const canvas = new (globalThis.HTMLCanvasElement as unknown as new () => Record<string, unknown>)()
  Object.assign(canvas, { width: 300, height: 150, style: {}, getContext: (kind: string) => (kind === 'webgl2' ? gl : null) })
  const gl = fakeGl({ live: {}, draws: 0 }, canvas)
  const driving = new DirectDriving(() => 0.5)
  const stage = new Anime25DStage(canvas as unknown as HTMLCanvasElement, manifest.anime25dPlayback, isRigManifest(manifest) ? manifest : undefined, driving as never, driving.shared) as Anime25DStage<unknown>
  const size = (manifest.anime25dPlayback as { pixelCanvas: { width: number, height: number } }).pixelCanvas
  stage.resize(size.width, size.height, 1)
  await stage.loadAtlas('/atlas.png')
  return { stage, driving, still }
}

/** The stage's layers as they stand after a tick: read in place, so that only what hangs is looked at. */
interface Placed { source: { name: string, role: string }, indices: Uint16Array, deformed: Float32Array, layerTransform: Float32Array }

async function main(): Promise<void> {
  const [pkg, out] = process.argv.slice(2)
  if (!pkg || !out) throw new Error('usage: quality-hang-sweep <package dir> <out.json>')
  const manifest = JSON.parse(readFileSync(join(resolve(pkg), 'manifest.json'), 'utf8')) as { anime25dPlayback: never }
  installPage(readPng(readFileSync(join(resolve(pkg), 'atlas.png'))))
  const twins = [await twin(manifest, false), await twin(manifest, true)] as const
  const placed = twins.map(t => (t.stage as unknown as { layers: Placed[] }).layers) as [Placed[], Placed[]]
  const tick = (pose: Pose): void => {
    for (const t of twins) {
      t.driving.pose = t.still ? { ...pose, physics: false } : pose
      t.stage.tick(1 / 60)
    }
  }
  /** Rest, and nothing left of the last move: physics off a moment, then on. */
  const settle = (): void => {
    for (let i = 0; i < 60; i++) tick(i < 45 ? { physics: false } : {})
  }
  settle()
  const layers = placed[0].map((l, index) => ({ index, name: l.source.name, role: l.source.role, drawn: [...new Set(l.indices)] })).filter(l => HANGS.test(l.role) || l.name.startsWith('part:'))
  const put = ({ deformed: d, layerTransform: m }: Placed, v: number): [number, number] => [m[0]! * d[v * 2]! + m[3]! * d[v * 2 + 1]! + m[6]!, m[1]! * d[v * 2]! + m[4]! * d[v * 2 + 1]! + m[7]!]
  /** How far each vertex of each layer is from where the pose alone puts it. */
  const offs = (): Array<Array<[number, number]>> => layers.map(({ index, drawn }) => drawn.map((v) => {
    const a = put(placed[0][index]!, v)
    const b = put(placed[1][index]!, v)
    return [a[0] - b[0], a[1] - b[1]]
  }))
  /** The furthest of each layer's. */
  const swing = (): number[] => offs().map(layer => layer.reduce((far, [x, y]) => Math.max(far, Math.hypot(x, y)), 0))
  const steady: Array<{ axis: string, size: number, period: number, peak: Record<string, number> }> = []
  for (const [axis, [usual, large]] of Object.entries(SIZES)) {
    for (const [size, period] of [...PERIODS.map(p => [usual, p] as const), [large, LARGE_AT] as const]) {
      settle()
      const from = Math.round(Math.max(4, 2 * period) * 60)
      const peak = layers.map(() => 0)
      for (let i = 1; i <= from + Math.round(2 * period * 60); i++) {
        tick({ [axis]: size * Math.sin(2 * Math.PI * i / 60 / period) })
        if (i > from) swing().forEach((s, k) => { peak[k] = Math.max(peak[k]!, s) })
      }
      steady.push({ axis, size, period, peak: Object.fromEntries(layers.map((l, k) => [l.name, peak[k]!])) })
    }
  }
  const moves: Array<{ name: string, peak: Record<string, number>, fromRest: Record<string, number>, still2: Record<string, number>, still15: Record<string, number> }> = []
  for (const { name, to, ease } of MOVES) {
    settle()
    const [key, value] = Object.entries(to)[0] as [string, number]
    const places: Array<Array<Array<[number, number]>>> = []
    const end = Math.round(ease * 60)
    const hung: Array<Array<Array<[number, number]>>> = []
    for (let i = 1; i <= end + 360; i++) {
      tick({ [key]: value * Math.min(1, i / end) })
      if ((i >= end && i <= end + 90) || i === end + 360) hung.push(offs())
      if (i >= end && (i - end) % 2 === 0) places.push(layers.map(l => l.drawn.map(v => put(placed[0][l.index]!, v))))
    }
    const last = places.at(-1)!
    const rested = hung.pop()!
    const furthest = (from: ((k: number, v: number) => [number, number])): Record<string, number> => Object.fromEntries(layers.map((l, k) => [
      l.name,
      Math.max(0, ...hung.map(frame => frame[k]!.reduce((far, [x, y], v) => Math.max(far, Math.hypot(x - from(k, v)[0], y - from(k, v)[1])), 0))),
    ]))
    const still = (px: number): Record<string, number> => Object.fromEntries(layers.map((l, k) => [
      l.name,
      places.findLastIndex(place => place[k]!.some((p, n) => Math.hypot(p[0] - last[k]![n]![0], p[1] - last[k]![n]![1]) > px)) + 1,
    ]))
    moves.push({ name, peak: furthest(() => [0, 0]), fromRest: furthest((k, v) => rested[k]![v]!), still2: still(2), still15: still(1.5) })
  }
  writeFileSync(out, `${JSON.stringify({ package: pkg, steady, moves })}\n`)
  for (const t of twins) t.stage.dispose()
}

main().catch((error: unknown) => {
  console.error(error instanceof Error ? error.stack : error)
  process.exit(1)
})
