// Reference frames from the TypeScript player (`FigurePlayer`) for rust/src/player/frame.rs (`FigureCore`): the test figure
// (src/fixtures/test-figure/) driven 2 s at 60 fps through turns, nods, lids, mouths, the torso's turn and the body's
// lean, rise and pitch, every 10th frame's layers as drawn (opacity, and each vertex where the GPU puts it). Run from the repository
// root, with Chromium from `pnpm exec playwright install chromium`:
//
//   pnpm exec tsx rust/scripts/frame-oracle.ts > rust/fixtures/frame-oracle.json
//
// With FRAME_ORACLE_NECK_DEPTH set, the test figure's torso is given that `neckDepth` (a bust's package may give one):
//
//   FRAME_ORACLE_NECK_DEPTH=0.4 pnpm exec tsx rust/scripts/frame-oracle.ts > rust/fixtures/frame-oracle-neck-depth.json
//
// With FRAME_ORACLE_LONE set, the test figure is given the accessories of `LONE` (drawn with her nose's pixels), each
// held where its host has no triangle, carried by its host's deformation there (`deformAnime25DSecondaryPoint`), and
// only they are reported:
//
//   FRAME_ORACLE_LONE=1 pnpm exec tsx rust/scripts/frame-oracle.ts > rust/fixtures/frame-oracle-lone.json
//
// FRAME_ORACLE_LONE=stand stands her on the canvas's bottom besides (`anchors.groundY`), so that her bones carry them:
//
//   FRAME_ORACLE_LONE=stand pnpm exec tsx rust/scripts/frame-oracle.ts > rust/fixtures/frame-oracle-lone-standing.json
//
// FRAME_ORACLE_LONE=keyed gives her face and front hair turn keys that pull each vertex its own way besides (`KEYED`),
// a sleeve with one more accessory worn on it off its triangles, and a larger one beside her neck (`ADDED`), so that
// what a host's vertices 0 and 1 are keyed by, how her sleeve swings and how far a turn reaches across a piece of some
// size carry them:
//
//   FRAME_ORACLE_LONE=keyed pnpm exec tsx rust/scripts/frame-oracle.ts > rust/fixtures/frame-oracle-lone-keyed.json

import { readFileSync } from 'node:fs'
import process from 'node:process'
import { build } from 'esbuild'
import { chromium } from 'playwright'

const FPS = 60
const FRAMES = 120
const DT = 1 / FPS

/** Each number moves from 0 at `from` to `to` by `until`, smoothly, and holds. */
const MOVES: Array<[string, number, number, number]> = [
  ['headYaw', 0.4, 0.9, 0.7],
  ['headPitch', 0.4, 0.9, 0.3],
  ['jaw', 0.5, 0.8, 0.6],
  ['lidL', 0.8, 1.1, -0.8],
  ['lidR', 0.8, 1.1, -0.8],
  ['lipCurve', 0.9, 1.2, 0.5],
  ['eyeSmile', 0.9, 1.2, 0.6],
  ['headRoll', 1.0, 1.4, 0.4],
  ['bodyLean', 1.0, 1.4, 0.4],
  ['gazeX', 1.3, 1.6, -0.6],
  ['mouthRound', 1.3, 1.6, 0.7],
  ['browLift', 1.4, 1.7, 0.6],
  ['bodyLift', 1.4, 1.8, 0.5],
  ['bodyPitch', 1.5, 1.9, 0.4],
  ['torsoTurn', 0.2, 0.7, 0.5],
  ['eyeWide', 1.6, 1.8, 0.6],
]
const REST: Record<string, number> = { lidL: 1, lidR: 1 }

/**
 * Accessories off their hosts' triangles, by name: role, group and top left corner. Glasses beside her face, a clip
 * above her front hair, a choker beside her neck and a brooch beside her top (all held by the nearest of their kind).
 */
const LONE: Array<[string, string, string, number, number]> = [
  ['lone-face', 'eyewear', 'head', 4, 100],
  ['lone-hair', 'headwear', 'head', 4, 2],
  ['lone-neck', 'neckwear', 'body', 270, 230],
  ['lone-top', 'neckwear', 'body', 2, 300],
]

/** A lattice over her head whose corners are pulled apart (`back` of `KEYED`'s `plus`; `minus` the other way). */
function pulled(by: number): Record<string, unknown> {
  return { box: [74, 35, 226, 237], grid: 2, back: [-12, -4, 12, 4, -6, 6, 6, -6].map(v => v * by) }
}
/** Turn keys of her face and front hair (`turnKeyforms`), each vertex moved its own way. */
const KEYED = { 'face': { plus: pulled(1), minus: pulled(-1) }, 'front-hair': { plus: pulled(-0.5), minus: pulled(0.5) } }
/**
 * A sleeve on her right (her top's picture) and a charm worn on it (`mount`) beside it, off its triangles, and a pendant
 * the size of her neck (its picture) well left of it: layers added as given, `from` the layer whose picture each takes.
 */
const ADDED: Array<Record<string, unknown>> = [
  { from: 'topwear', name: 'handwear-R', role: 'handwear', group: 'body', side: 'R', x: 236, y: 272, w: 44, h: 84 },
  { from: 'nose', name: 'lone-sleeve', role: 'neckwear', group: 'body', mount: 'handwear@r', x: 284, y: 300 },
  { from: 'neck', name: 'lone-big', role: 'neckwear', group: 'body', x: 2, y: 150 },
]

function driverAt(t: number): Record<string, number> {
  const out: Record<string, number> = {}
  for (const [name, from, until, by] of MOVES) {
    const u = Math.min(1, Math.max(0, (t - from) / (until - from)))
    const v = (REST[name] ?? 0) + by * u * u * (3 - 2 * u)
    if (v !== (REST[name] ?? 0)) out[name] = Math.round(v * 1e6) / 1e6
  }
  return out
}

async function main(): Promise<void> {
  const dir = new URL('../../src/fixtures/test-figure/', import.meta.url)
  const manifest = JSON.parse(readFileSync(new URL('manifest.json', dir), 'utf8'))
  const given = process.env.FRAME_ORACLE_NECK_DEPTH
  let neckDepth: number | undefined
  if (given !== undefined) {
    neckDepth = Number(given)
    if (given.trim() === '' || !(neckDepth >= 0 && neckDepth <= 1)) throw new Error(`FRAME_ORACLE_NECK_DEPTH ${given}: not a number in 0…1`)
    manifest.anime25dPlayback.shellProfile.torso.neckDepth = neckDepth
  }
  const lone = process.env.FRAME_ORACLE_LONE !== undefined
  if (lone) {
    const layers = manifest.anime25dPlayback.layers as Array<Record<string, unknown>>
    const nose = layers.find(layer => layer.name === 'nose')!
    for (const [name, role, group, x, y] of LONE) layers.push({ ...nose, name, role, group, x, y, z: layers.length })
    if (process.env.FRAME_ORACLE_LONE === 'stand') manifest.anime25dPlayback.anchors.groundY = manifest.anime25dPlayback.pixelCanvas.height
    if (process.env.FRAME_ORACLE_LONE === 'keyed') {
      manifest.anime25dPlayback.turnKeyforms = KEYED
      for (const { from, ...given } of ADDED) layers.push({ ...layers.find(layer => layer.name === from)!, ...given, z: layers.length })
    }
  }
  const keyed = process.env.FRAME_ORACLE_LONE === 'keyed'
  const only = [...LONE.map(([name]) => name), ...(keyed ? ADDED.map(({ name }) => name as string).filter(name => name.startsWith('lone-')) : [])]
  const groundY: number | undefined = manifest.anime25dPlayback.anchors.groundY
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
    const sampled = Array.from({ length: FRAMES / 10 }, (_, i) => i * 10 + 9)
    // Breathing, its lift and the breeze on; nothing the player would play by itself (blinks, sway, talking).
    const switches = { breathing: true, torsoBreath: true, hairWind: true, physics: true, talking: false, singing: false, thinking: false, idleSway: false, autoBlink: false, followPointer: false }
    const request = JSON.stringify({ manifest, frames, sampled, dt: DT, switches, ...(lone ? { only } : {}) })
    const samples = await page.evaluate(`FrameOracle.run(${request})`)
    process.stdout.write(`${JSON.stringify({
      about: 'rust/scripts/frame-oracle.ts: the TypeScript player (FigurePlayer) on src/fixtures/test-figure' + (neckDepth === undefined ? '' : ' (its torso given the `neckDepth` here)') + (lone ? ' (given the accessories of `LONE` off their hosts\' triangles' + (keyed ? ', the turn keys `turnKeyforms` and the layers `added` (each a copy of its layer `from` as given)' : '') + ', and only they reported)' : '') + (groundY === undefined ? '' : ' (standing on `groundY`)') + ', asked each frame for `frames` (each frame\'s driver numbers off rest, by docs/driver.json name) at `dt`, `switches` set; at each sampled frame every layer\'s opacity and its vertices where the GPU puts them.',
      ...(neckDepth === undefined ? {} : { neckDepth }),
      ...(lone ? { lone: LONE } : {}),
      ...(keyed ? { turnKeyforms: KEYED, added: ADDED } : {}),
      ...(groundY === undefined ? {} : { groundY }),
      dt: DT,
      switches,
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
