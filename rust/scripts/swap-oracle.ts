// Reference frames from the TypeScript player (`FigurePlayer`) for its package replaced live (`replaceLivePackage`), for
// rust/src/tests/tests_swap.rs and swift/Tests/MyriadFigurePlayerTests/SwapTests.swift: the test figure
// (src/fixtures/test-figure/) given a sleeve on her right (`SLEEVE`, so that her arm swings), driven 2 s at 60 fps
// through turns, lids, mouths and her body's lean, rise and pitch (`MOVES`), and one second into it, mid-motion,
// replaced by the same figure given a torso standing off her neck (`neckDepth`) and turn keys of her face and front
// hair (`KEYED`): what goes on moving as it was (her driver, her clock, her head's and body's swing, her springs) and
// what starts anew with the next package. At each sampled frame, before the swap and around it, every layer's opacity
// and each vertex where the GPU puts it.
// Its driving asks for the thinking sticker as `SPINNER` says (the basic driving never does), across the swap, and
// every frame's sticker as drawn (how far it shows, its centre and half side on the canvas) is reported. Run from the
// repository root, with Chromium from `pnpm exec playwright install chromium`:
//
//   pnpm exec tsx rust/scripts/swap-oracle.ts > rust/fixtures/swap-oracle.json
//
// With SWAP_ORACLE_STANDING set, both packages stand on the canvas's bottom (`anchors.groundY`), so that her arms hang
// from her bones and swing on across the swap:
//
//   SWAP_ORACLE_STANDING=1 pnpm exec tsx rust/scripts/swap-oracle.ts > rust/fixtures/swap-oracle-standing.json
//
// With SWAP_ORACLE_FROM set, the first package has no arm moving as the next one's does, and only the sleeve is
// reported, from the swap on: `bare`, it has no sleeve at all; `standing`, it stands and her arm hangs, the next a bust.
// What the side's pendulum and the lead and follow of her lift came to all the same is what the sleeve goes on from:
//
//   SWAP_ORACLE_FROM=bare pnpm exec tsx rust/scripts/swap-oracle.ts > rust/fixtures/swap-oracle-from-bare.json
//   SWAP_ORACLE_FROM=standing pnpm exec tsx rust/scripts/swap-oracle.ts > rust/fixtures/swap-oracle-from-standing.json
//
// `smaller` and `larger`, the first package is the same figure drawn 0.4 or 2.5 times as large (`SIZES`), its shoulder,
// chest and chin elsewhere, its chest seen otherwise (`SEEN`): her sleeve, a brow (her head) and her top (her chest) are reported,
// and both packages are written out in full (`packages`):
//
//   SWAP_ORACLE_FROM=smaller pnpm exec tsx rust/scripts/swap-oracle.ts > rust/fixtures/swap-oracle-from-smaller.json
//   SWAP_ORACLE_FROM=larger pnpm exec tsx rust/scripts/swap-oracle.ts > rust/fixtures/swap-oracle-from-larger.json
//
// `man`, the first package is as large but has a chest turned off, as a man's is, and `to-man`, the next has instead:
// the same layers are reported and both packages written out in full:
//
//   SWAP_ORACLE_FROM=man pnpm exec tsx rust/scripts/swap-oracle.ts > rust/fixtures/swap-oracle-from-man.json
//   SWAP_ORACLE_FROM=to-man pnpm exec tsx rust/scripts/swap-oracle.ts > rust/fixtures/swap-oracle-to-man.json

import { readFileSync } from 'node:fs'
import process from 'node:process'
import { build } from 'esbuild'
import { chromium } from 'playwright'

const FPS = 60
const FRAMES = 120
/** The frame before which the next package is taken: mid-motion. */
const SWAP_AT = 60
const DT = 1 / FPS

/**
 * Each number moves by `by` from `from` to `until`, smoothly, and holds (a number moved twice adds both): what carries
 * her body's springs (her torso's turn, her lean and roll swinging her arm and her head's volume, her arms' lift and
 * sway, her jaw, her brows' show through her hair, her irises' rebound as her eyes open again and look wide) is still
 * moving as the next package is taken, a second in; the rest comes before and after.
 */
const MOVES: Array<[string, number, number, number]> = [
  // Turned to her left, her left arm leads a lift and her right, the sleeve she has, follows it (armChoreography.ts).
  ['headYaw', 0.2, 0.6, -0.7],
  ['headPitch', 0.3, 0.7, 0.3],
  ['lidL', 0.4, 0.7, -0.8],
  ['lidR', 0.4, 0.7, -0.8],
  ['lidL', 0.85, 0.97, 0.8],
  ['lidR', 0.85, 0.97, 0.8],
  ['armY', 0.8, 1.0, 0.6],
  ['armPos', 0.85, 1.1, 0.4],
  ['torsoTurn', 0.75, 1.15, 0.5],
  ['bodyLean', 0.8, 1.2, 0.4],
  ['headRoll', 0.8, 1.2, 0.4],
  ['jaw', 0.85, 1.1, 0.6],
  ['browLift', 0.85, 1.1, 0.6],
  ['eyeWide', 0.9, 1.05, 0.6],
  ['lipCurve', 0.9, 1.2, 0.5],
  ['eyeSmile', 0.9, 1.2, 0.6],
  ['gazeX', 1.3, 1.6, -0.6],
  ['mouthRound', 1.3, 1.6, 0.7],
  ['bodyLift', 1.4, 1.8, 0.5],
  ['bodyPitch', 1.5, 1.9, 0.4],
]
/** How large the first package is drawn, of the next. */
const SIZES: Record<string, number> = { 'smaller': 0.4, 'larger': 2.5, 'man': 1, 'to-man': 1 }
/** A chest turned off (a site's for a man), where the test figure's is. */
const OFF = { enabled: false, source: 'gender-policy', visibleScale: 0, motionScale: 0, supportScale: 1, garmentMotionScale: 0, confidence: 1 }
/** How each package's chest was seen, when they are drawn at different sizes: enough of it to move with her body. */
const SEEN = { first: { source: 'ai-vision', visibleScale: 0.65 }, next: { source: 'ai-vision', visibleScale: 0.8, supportScale: 0.3 } }
/** What of a package is in its canvas's pixels, and where the same names are not. */
const PIXELS = new Set(['width', 'height', 'x', 'y', 'w', 'h', 'x0', 'y0', 'x1', 'y1', 'cx', 'cy', 'icx', 'icy', 'closeY', 'neckTop', 'neckBottom', 'faceScale', 'centerX', 'centerY', 'radiusX', 'radiusY', 'radiusZ', 'leftCornerY', 'rightCornerY', 'startY', 'endY'])
const SHARES = new Set(['atlas', 'hairlinePin', 'points'])
/** A package drawn `by` times as large. */
function sized<T>(value: T, by: number): T {
  if (Array.isArray(value)) return value.map(item => sized(item, by)) as T
  if (typeof value !== 'object' || value === null) return value
  return Object.fromEntries(Object.entries(value).map(([key, item]) =>
    [key, SHARES.has(key) ? item : PIXELS.has(key) && typeof item === 'number' ? Math.round(item * by * 1e6) / 1e6 : sized(item, by)])) as T
}
const REST: Record<string, number> = { lidL: 1, lidR: 1 }
/** What the file says of the packages with a chest turned off. */
const OFF_IN: Record<string, string> = { 'man': ' The first package\'s chest is off', 'to-man': ' The next package\'s chest is off' }

/** A lattice over her head whose corners are pulled apart (`back` of `KEYED`'s `plus`; `minus` the other way). */
function pulled(by: number): Record<string, unknown> {
  return { box: [74, 35, 226, 237], grid: 2, back: [-12, -4, 12, 4, -6, 6, 6, -6].map(v => v * by) }
}
/** Turn keys of her face and front hair (`turnKeyforms`), each vertex moved its own way. */
const KEYED = { 'face': { plus: pulled(1), minus: pulled(-1) }, 'front-hair': { plus: pulled(-0.5), minus: pulled(0.5) } }
/** How far her neck stands off her torso's front in the next package (`neckDepth`). */
const NECK_DEPTH = 0.4
/** A sleeve on her right, her top's picture (`handwear`), in both packages: layered as given. */
const SLEEVE = { from: 'topwear', name: 'handwear-R', role: 'handwear', group: 'body', side: 'R', x: 236, y: 272, w: 44, h: 84 }
/** How strongly the driving asks for the thinking sticker from each time on, seconds: at once, gone, in, eased down, gone. */
const SPINNER: Array<[number, number]> = [[0, 0.6], [0.1, 0], [0.2, 1], [0.85, 0.35], [1.4, 0]]
/** Her breath let go of a while before the swap and taken up again after it (`breathing`), seconds. */
const HELD_BREATH: [number, number] = [0.7, 1.3]
/** A frame that comes late, by index, and how long it took, seconds: more than the player catches up on. */
const LATE: [number, number] = [90, 0.4]
/** An accessory the next package has and the first has not (a copy of her nose's picture), placed beside her neck. */
const ADDED = { from: 'nose', name: 'lone-neck', role: 'neckwear', group: 'body', x: 270, y: 230 }

function driverAt(t: number): Record<string, number | boolean> {
  const moved: Record<string, number> = {}
  for (const [name, from, until, by] of MOVES) {
    const u = Math.min(1, Math.max(0, (t - from) / (until - from)))
    moved[name] = (moved[name] ?? REST[name] ?? 0) + by * u * u * (3 - 2 * u)
  }
  const out: Record<string, number | boolean> = {}
  for (const [name, v] of Object.entries(moved)) {
    const rounded = Math.round(v * 1e6) / 1e6
    if (rounded !== (REST[name] ?? 0)) out[name] = rounded
  }
  if (t >= HELD_BREATH[0] && t < HELD_BREATH[1]) out.breathing = false
  return out
}

async function main(): Promise<void> {
  const dir = new URL('../../src/fixtures/test-figure/', import.meta.url)
  let first = JSON.parse(readFileSync(new URL('manifest.json', dir), 'utf8')).anime25dPlayback
  const standing = process.env.SWAP_ORACLE_STANDING !== undefined
  const before = process.env.SWAP_ORACLE_FROM
  const size = before === undefined ? undefined : SIZES[before]
  if (before !== undefined && before !== 'bare' && before !== 'standing' && !size) throw new Error(`SWAP_ORACLE_FROM is bare, standing, ${Object.keys(SIZES).join(', ')}, not ${before}`)
  if (standing) first.anchors.groundY = first.pixelCanvas.height
  const { from, ...sleeve } = SLEEVE
  first.layers.push({ ...first.layers.find((layer: { name: string }) => layer.name === from), ...sleeve, z: first.layers.length })
  const next = structuredClone(first)
  next.shellProfile.torso.neckDepth = NECK_DEPTH
  next.turnKeyforms = KEYED
  const { from: picture, ...added } = ADDED
  next.layers.push({ ...next.layers.find((layer: { name: string }) => layer.name === picture), ...added, z: next.layers.length })
  if (before === 'bare') first.layers.pop()
  if (before === 'standing') first.anchors.groundY = first.pixelCanvas.height
  if (size) {
    Object.assign(next.chestProfile, before === 'to-man' ? OFF : SEEN.next)
    Object.assign(first.chestProfile, before === 'man' ? OFF : SEEN.first)
    first = sized(first, size)
  }
  const lone = size ? [SLEEVE.name, 'eyebrow-L', 'topwear'] : before ? [SLEEVE.name] : undefined
  const atlas = readFileSync(new URL('atlas.png', dir))
  const script = (await build({ entryPoints: [new URL('swap-oracle.page.ts', import.meta.url).pathname], bundle: true, format: 'iife', globalName: 'SwapOracle', platform: 'browser', target: 'es2022', write: false, logLevel: 'warning' })).outputFiles[0]!.text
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
    // Before it, the frame it is taken before and the few after, then on to the end.
    const sampled = [29, SWAP_AT - 1, SWAP_AT, SWAP_AT + 1, SWAP_AT + 2, SWAP_AT + 4, SWAP_AT + 9, SWAP_AT + 19, SWAP_AT + 39, FRAMES - 1].filter(frame => !before || frame >= SWAP_AT)
    // Breathing, its lift and the breeze on; nothing the player would play by itself (blinks, sway, talking).
    const switches = { breathing: true, torsoBreath: true, hairWind: true, physics: true, talking: false, singing: false, thinking: false, idleSway: false, autoBlink: false, followPointer: false }
    const spinner = frames.map((_, i) => SPINNER.findLast(([from]) => from <= (i + 1) * DT)![1])
    const dts = frames.map((_, i) => i === LATE[0] ? LATE[1] : DT)
    const request = JSON.stringify({ first, next, swapAt: SWAP_AT, frames, sampled, dts, switches, spinner, lone })
    const { samples, stickers, brows } = await page.evaluate(`SwapOracle.run(${request})`) as { samples: unknown[]; stickers: unknown[]; brows: unknown[] }
    process.stdout.write(`${JSON.stringify({
      about: 'rust/scripts/swap-oracle.ts: the TypeScript player (FigurePlayer) on src/fixtures/test-figure given the layer `sleeve` (a copy of its layer `from` as given)' + (standing ? ', standing on `groundY`' : '') + ', asked each frame for `frames` (each frame\'s driver numbers off rest, by docs/driver.json name) at `dt`, `switches` set, its driving asking for the thinking sticker as `spinner` has it each frame, its package replaced before frame `swapAt` by the same figure given `neckDepth`, `turnKeyforms` and the layer `added`, each frame ticked by its `dts`; at each sampled frame every layer\'s opacity and its vertices where the GPU puts them, and each frame\'s sticker as drawn (`stickers`, null while none) and how far her brows show through her hair (`brows`, her first eyebrow layer\'s `overHair`).' + (size ? (OFF_IN[before!] ?? ' The first package is drawn smaller or larger') + ' and both are as `packages` has them; only the layers `lone` are reported.' : before ? ' The first package alone is as `first` has it (no sleeve, or standing on its `groundY`), and only the layers `lone` are reported.' : ''),
      sleeve: SLEEVE,
      added: ADDED,
      ...(size ? { lone, packages: { first, next } } : before ? { lone, first: before === 'bare' ? { sleeve: false } : { groundY: first.anchors.groundY } } : {}),
      ...(standing ? { groundY: first.anchors.groundY } : {}),
      swapAt: SWAP_AT,
      neckDepth: NECK_DEPTH,
      turnKeyforms: KEYED,
      dt: DT,
      dts,
      switches,
      frames,
      spinner,
      samples,
      stickers,
      brows,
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
