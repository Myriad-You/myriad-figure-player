// Reference frames of drawn (flat) gesture arms from the TypeScript player (`FigurePlayer`) for rust/src/tests/tests_frame.rs:
// the test figure (src/fixtures/test-figure/) with two gesture arms cut from her top's pixels, a wave on her right
// moved whole and a hand on her chest on her left lifted from the shoulder, raised and put down while her body leans
// and turns, so that the top they ride turns under them. Every other frame from just before the first rises until
// both are down: each arm's and her top's opacity and vertices where the GPU puts them. Run from the repository root,
// with Chromium from `pnpm exec playwright install chromium`:
//
//   pnpm exec tsx rust/scripts/gesture-oracle.ts > rust/fixtures/gesture-oracle.json

import { readFileSync } from 'node:fs'
import process from 'node:process'
import { build } from 'esbuild'
import { chromium } from 'playwright'

const FPS = 60
const FRAMES = 120
const DT = 1 / FPS

/** Each number moves from 0 at `from` to `to` by `until`, smoothly, and holds. */
const MOVES: Array<[string, number, number, number]> = [
  ['bodyLean', 0.1, 0.6, 0.5],
  ['torsoTurn', 0.2, 0.7, 0.5],
]
/** Each gesture's driver: 1 from `on` until `off`. */
const HELD: Array<[string, number, number]> = [
  ['handWaveR', 0.5, 1.2],
  ['handChestL', 0.6, 1.4],
]

/** The gesture arms, each a stretch of her top's picture over her top (`armVariant` as the import writes it). */
export const ARMS = [
  { name: 'arm-wave-R', side: 'R', armVariant: { gesture: 'wave' }, x: 200, y: 262, w: 60, h: 90 },
  { name: 'arm-chest-L', side: 'L', armVariant: { gesture: 'chest', lift: 'shoulder' }, x: 40, y: 262, w: 70, h: 90 },
]

function driverAt(t: number): Record<string, number> {
  const out: Record<string, number> = {}
  for (const [name, from, until, by] of MOVES) {
    const u = Math.min(1, Math.max(0, (t - from) / (until - from)))
    const v = by * u * u * (3 - 2 * u)
    if (v !== 0) out[name] = Math.round(v * 1e6) / 1e6
  }
  for (const [name, on, off] of HELD) if (t >= on && t < off) out[name] = 1
  return out
}

async function main(): Promise<void> {
  const dir = new URL('../../src/fixtures/test-figure/', import.meta.url)
  const manifest = JSON.parse(readFileSync(new URL('manifest.json', dir), 'utf8'))
  const layers = manifest.anime25dPlayback.layers as Array<Record<string, unknown>>
  const top = layers.find((layer) => layer.name === 'topwear')!
  for (const [i, { name, side, armVariant, x, y, w, h }] of ARMS.entries()) {
    layers.push({ ...top, name, role: 'arm-variant', side, fade: 'armVariant', armVariant, z: 30 + i, x, y, w, h })
  }
  const atlas = readFileSync(new URL('atlas.png', dir))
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
    const sampled = Array.from({ length: FRAMES / 2 }, (_, i) => i * 2 + 1).filter((i) => i >= 25)
    // Breathing, its lift and the breeze on; nothing the player would play by itself (blinks, sway, talking).
    const switches = { breathing: true, torsoBreath: true, hairWind: true, physics: true, talking: false, singing: false, thinking: false, idleSway: false, autoBlink: false, followPointer: false }
    const only = ['topwear', ...ARMS.map((arm) => arm.name)]
    const request = JSON.stringify({ manifest, frames, sampled, dt: DT, switches, only })
    const samples = await page.evaluate(`FrameOracle.run(${request})`)
    process.stdout.write(`${JSON.stringify({
      about: 'rust/scripts/gesture-oracle.ts: the TypeScript player (FigurePlayer) on src/fixtures/test-figure with `arms` added (each a copy of her top\'s layer), asked each frame for `frames` at `dt`, `switches` set; at each sampled frame the opacity and the vertices where the GPU puts them of her top and each arm.',
      dt: DT,
      switches,
      arms: ARMS,
      frames,
      samples,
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
