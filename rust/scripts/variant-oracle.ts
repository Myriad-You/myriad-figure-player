// Reference frames from the TypeScript player (`FigurePlayer`) of packages that read otherwise than an import writes
// them (scripts/variants.ts): each driven 1.5 s at 15 fps through turns, nods, lids, brows, a comic face, the torso's
// turn and the body's lean, rise and pitch, breathing, and at three of its frames every layer's opacity and
// at most `MOST` of its vertices where the GPU puts them. rust/src/tests/tests_variants.rs and
// swift/Tests/MyriadFigurePlayerTests/VariantTests.swift hold the native players to them. Run from the repository root,
// with Chromium from `pnpm exec playwright install chromium`:
//
//   pnpm exec tsx rust/scripts/variant-oracle.ts > rust/fixtures/variant-oracle.json

import { readFileSync } from 'node:fs'
import process from 'node:process'
import { build } from 'esbuild'
import { chromium } from 'playwright'
import { variant, VARIANTS } from '../../scripts/variants'

const DT = 1 / 15
const FRAMES = 23
/** Breathing and turning one way, nodding the other, and the comic face. */
const SAMPLED = [6, 14, 22]
const MOST = 32
/** These are asked for one look, and once it is settled only to turn their heads (5 s in all): her irises look on
 * within her turned whites though her eyes are not moved again. */
const HELD = ['head-keys', 'head-keys-shell-off']
const HELD_FRAMES = 75
const HELD_SAMPLED = [40, 62, 74]

/** Each number moves by `by` from `from` to `until`, smoothly, and holds (a number moved twice adds both). */
const MOVES: Array<[string, number, number, number]> = [
  ['headYaw', 0, 0.4, 0.8],
  ['headPitch', 0.05, 0.4, 0.5],
  ['torsoTurn', 0, 0.45, 0.7],
  ['bodyLean', 0.1, 0.45, 0.4],
  ['browLift', 0.1, 0.4, 0.8],
  ['gazeX', 0.1, 0.4, 0.7],
  ['lidL', 0.2, 0.45, -0.7],
  ['lidR', 0.2, 0.45, -0.4],
  ['jaw', 0.15, 0.4, 0.6],
  ['bust', 0.2, 0.5, 1.5],
  ['headYaw', 0.5, 0.95, -1.5],
  ['headPitch', 0.5, 0.95, -1],
  ['torsoTurn', 0.5, 0.95, -1.2],
  ['headRoll', 0.5, 0.9, 0.5],
  ['bodyPitch', 0.55, 0.9, 0.6],
  ['bodyLift', 0.55, 0.9, 0.5],
  ['armY', 0.6, 0.95, 0.6],
  ['eyeSmile', 0.6, 0.9, 0.6],
  ['lidL', 0.6, 0.9, 0.7],
  ['silly', 1.1, 1.3, 1],
]
const REST: Record<string, number> = { lidL: 1, lidR: 1, bust: 2.5 }

function driverAt(t: number): Record<string, number> {
  const moved: Record<string, number> = {}
  for (const [name, from, until, by] of MOVES) {
    const u = Math.min(1, Math.max(0, (t - from) / (until - from)))
    moved[name] = (moved[name] ?? REST[name] ?? 0) + by * u * u * (3 - 2 * u)
  }
  return Object.fromEntries(Object.entries(moved).map(([name, v]) => [name, Math.round(v * 1e6) / 1e6] as const).filter(([name, v]) => v !== (REST[name] ?? 0)))
}

async function main(): Promise<void> {
  const atlas = readFileSync(new URL('../../src/fixtures/test-figure/atlas.png', import.meta.url))
  const script = (await build({ entryPoints: [new URL('frame-oracle.page.ts', import.meta.url).pathname], bundle: true, format: 'iife', globalName: 'FrameOracle', platform: 'browser', target: 'es2022', write: false, logLevel: 'warning' })).outputFiles[0]!.text
  const browser = await chromium.launch({ headless: true, args: ['--enable-unsafe-swiftshader'] })
  try {
    const page = await browser.newPage()
    page.on('pageerror', error => console.error(`page: ${error.message}`))
    await page.route('http://figure.test/**', (route) => {
      const path = new URL(route.request().url()).pathname
      if (path === '/') return route.fulfill({ contentType: 'text/html', body: '<!doctype html><meta charset="utf-8"><body></body>' })
      if (path === '/atlas.png') return route.fulfill({ contentType: 'image/png', body: atlas })
      return route.fulfill({ status: 404 })
    })
    await page.goto('http://figure.test/')
    await page.addScriptTag({ content: script })
    const frames = Array.from({ length: FRAMES }, (_, i) => driverAt((i + 1) * DT))
    const switches = { breathing: true, torsoBreath: true, hairWind: true, physics: true, talking: false, singing: false, thinking: false, idleSway: false, autoBlink: false, followPointer: false }
    const variants: unknown[] = []
    const run = async (name: string, frames: Array<Record<string, number>>, sampled: number[]): Promise<{ playback: unknown, samples: unknown }> => {
      const playback = variant(name)
      const request = JSON.stringify({ manifest: { anime25dPlayback: playback }, frames, sampled, dt: DT, switches, most: MOST })
      return { playback, samples: await page.evaluate(`FrameOracle.run(${request})`) }
    }
    for (const name of Object.keys(VARIANTS)) variants.push({ name, ...await run(name, frames, SAMPLED) })
    const held = Array.from({ length: HELD_FRAMES }, (_, i) => ({ gazeX: 0.7, gazeY: -0.5, ...(i < 60 ? {} : { headYaw: 0.8, headPitch: 0.5 }) }))
    for (const name of HELD) variants.push({ name: `${name}, held`, frames: held, ...await run(name, held, HELD_SAMPLED) })
    process.stdout.write(`${JSON.stringify({
      about: 'rust/scripts/variant-oracle.ts: the TypeScript player (FigurePlayer) on each `playback` (scripts/variants.ts) with the atlas of src/fixtures/test-figure, asked each frame for `frames` (its own, if it has them; each frame\'s driver numbers off rest, by docs/driver.json name) at `dt`, `switches` set; at each sampled frame every layer\'s opacity, how many vertices it has and every `every`th of them (the layer\'s own) where the GPU puts it.',
      dt: DT,
      switches,
      frames,
      variants,
    })}\n`)
  }
  finally {
    await browser.close()
  }
}

main().catch((error: unknown) => {
  console.error(error)
  process.exit(1)
})
