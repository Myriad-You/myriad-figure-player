// Reference motion of locks of hair from the TypeScript player (`FigurePlayer`) for the native ports: the layers of
// rust/fixtures/hair-oracle.json (a side lock, locks of one or more strands, back hair, locks whose far hair lies past
// every strand, locks held at her hairline along their roots or at a rectangle, and one of each held nowhere), each
// shell's on a playback of its own, driven 2.5 s at 60 fps: her head turned, nodding up and down, rolled, her body
// leaning forward and back, then asked to hold still (her driver easing there until about 1.85 s) while her hair
// settles, not yet wholly at rest by the end. Her hairline's hold comes in over the first eighth
// of a second as her head's shell does (`shellActivation`), while her head is already turning. Each frame, the driver
// her stage drew from (`carried`) and the one her posture followed (`followed`); at each sampled frame (every one of the
// first nine, then every sixth), each lock's vertices as placed (inspect(): before the body stage). Run from the
// repository root, with Chromium from `pnpm exec playwright install chromium`:
//
//   pnpm exec tsx rust/scripts/hair-motion-oracle.ts > rust/fixtures/hair-motion-oracle.json
//
// With `wind`, the same with the breeze in her hair on (`hairWind`) and her breath not (`torsoBreath`, `breathing` off):
// the two are switches of their own.
//
//   pnpm exec tsx rust/scripts/hair-motion-oracle.ts wind > rust/fixtures/hair-wind-oracle.json
//
// With `loop`, the same again on the first shell alone, the breeze to come round whole in 3.4 s (`setLoop`, the file's
// `loop`).
//
//   pnpm exec tsx rust/scripts/hair-motion-oracle.ts loop > rust/fixtures/hair-loop-oracle.json
//
// With `standing`, the back hair of a standing figure alone (`anchors.groundY`): turned and nodded by keys, which is
// drawn in finer cells than it swings by, and by the computed head, which is not.
//
//   pnpm exec tsx rust/scripts/hair-motion-oracle.ts standing > rust/fixtures/hair-standing-oracle.json
//
// With `tails`, layers of back hair the package says are tied in tails (`tails`, docs/format.md §5.3.8), beside one that
// is as long and says nothing: as above; at 20 fps, swinging further than by default (`rearHairSway`); standing and keyed,
// in the finer cells (those over longer hair alone); and with her physics off. Each run has its own `dt`, `switches` and `frames`.
//
//   pnpm exec tsx rust/scripts/hair-motion-oracle.ts tails > rust/fixtures/hair-tails-oracle.json

import { readFileSync } from 'node:fs'
import process from 'node:process'
import { build } from 'esbuild'
import { chromium } from 'playwright'

const FPS = 60
const SECONDS = 2.5

/** Each number eases from where the last move left it at `from` to `to` by `until`, smoothly, and holds. */
const MOVES: Array<[string, number, number, number]> = [
  ['headYaw', 0, 0.3, 0.8],
  ['headPitch', 0.25, 0.5, -0.6],
  ['bodyPitch', 0.4, 0.7, 0.5],
  ['headYaw', 0.6, 0.85, -0.5],
  ['headPitch', 0.7, 0.95, 0.5],
  ['headRoll', 0.8, 1.05, 0.4],
  ['bodyLean', 0.8, 1.1, -0.4],
  ['bodyPitch', 0.95, 1.2, -0.4],
  ['headYaw', 1.1, 1.3, 0],
  ['headPitch', 1.1, 1.3, 0],
  ['headRoll', 1.15, 1.35, 0],
  ['bodyLean', 1.15, 1.4, 0],
  ['bodyPitch', 1.2, 1.4, 0],
]

function driverAt(t: number): Record<string, number> {
  const out: Record<string, number> = {}
  for (const [name, from, until, to] of MOVES) {
    const start = out[name] ?? 0
    const u = Math.min(1, Math.max(0, (t - from) / (until - from)))
    out[name] = start + (to - start) * u * u * (3 - 2 * u)
  }
  for (const name of Object.keys(out)) {
    out[name] = Math.round(out[name]! * 1e6) / 1e6
    if (out[name] === 0) delete out[name]
  }
  return out
}

/** Turn and nod keys for the back hair of `layer`: its top goes across (or up and down) with the head, its ends less. */
function keysFor({ x, y, w, h }: { x: number, y: number, w: number, h: number }): Record<string, unknown> {
  const grid = 9
  const lattice = (across: number, down: number) => ({
    box: [x - 20, y - 20, x + w + 20, y + h + 20],
    grid,
    back: Array.from({ length: grid * grid }, (_, i) => {
      const u = (i % grid) / (grid - 1)
      const share = Math.cos((Math.floor(i / grid) / (grid - 1)) * Math.PI / 2) * Math.sin(u * Math.PI)
      return [across, down].map(size => Math.round(-size * share * 1000) / 1000)
    }).flat(),
  })
  return { 'back-hair': { plus: lattice(24, 2), minus: lattice(-20, 3), up: lattice(0, -14), down: lattice(1, 16) } }
}

/** Back hair in a pair of tails, in one that is wider than it is long, in a pair over hair down to her waist, and the same hair, long at both sides, in none. */
function tailLayers(): Array<{ x: number, y: number, w: number, h: number }> {
  const layer = (name: string, [x, y, w, h]: number[], strands: number[][], tails?: number[][]) => ({
    name, role: 'back-hair', group: 'head', side: null, fade: null, phys: 'hair', x, y, w, h, z: 0, depth: 1,
    atlas: { x: 0, y: 0, w: 0.5, h: 0.5 }, strands: strands.map(([sx, rootY, tipY]) => ({ x: sx, rootY, tipY })),
    ...(tails ? { tails: tails.map(([tieX, tieY, tipX, tipY, width]) => ({ tie: [tieX, tieY], tip: [tipX, tipY], width })) } : {}),
  })
  const sides = [[45, 130, 290], [255, 135, 300]]
  const waist = [[41.5, 130, 330], [98.2, 40, 330], [151, 15, 360], [203.7, 22, 340], [260.4, 135, 300]]
  const pair = [[62, 140, 32, 290, 70], [238, 144, 270, 296, 66]]
  return [
    layer('back-hair', [10, 60, 280, 260], sides, pair),
    layer('back-hair-one', [10, 20, 230, 330], [[60, 120, 300], [150, 30, 220]], [[62, 140, 46, 200, 130]]),
    layer('back-hair-waist', [10, 20, 280, 360], waist, pair),
    layer('back-hair-loose', [10, 20, 280, 360], waist),
  ]
}

async function main(): Promise<void> {
  const mode = process.argv[2]
  if (mode !== undefined && mode !== 'wind' && mode !== 'loop' && mode !== 'standing' && mode !== 'tails') throw new Error(`unknown mode ${mode}: wind, loop, standing, tails or none`)
  const loop = mode === 'loop' ? 3.4 : undefined
  const wind = mode === 'wind' || loop !== undefined
  const standing = mode === 'standing'
  const tied = mode === 'tails'
  const root = new URL('../../', import.meta.url)
  const hair = JSON.parse(readFileSync(new URL('rust/fixtures/hair-oracle.json', root), 'utf8'))
  const figure = JSON.parse(readFileSync(new URL('src/fixtures/test-figure/manifest.json', root), 'utf8')).anime25dPlayback
  // The test playbacks of the native ports' tests (`manifest` in rust/src/tests/tests.rs, `playback` in PlayerTests.swift):
  // 300 × 400, her face 90…210 across and 60…200 down; the test figure's mouth and chest.
  const base = {
    kind: figure.kind, version: figure.version, engine: figure.engine,
    pixelCanvas: { width: 300, height: 400 },
    anchors: {
      bodyPivot: { x: 150, y: 400 }, neckPivot: { x: 150, y: 220 }, neckBottom: 240, neckTop: 200, faceScale: 1,
      face: hair.face,
      mouth: { x0: 140, x1: 160, y0: 170, y1: 180, cx: 150, cy: 175 },
      eyeL: { x0: 100, x1: 140, y0: 100, y1: 120, icx: 120, icy: 110, closeY: 114 },
      eyeR: { x0: 160, x1: 200, y0: 100, y1: 120, icx: 180, icy: 110, closeY: 114 },
    },
    mouthProfile: figure.mouthProfile,
    chestProfile: figure.chestProfile,
  }
  // Each shell of the oracle, its pin's mode named (the one an unnamed mode falls back to) and a torso (a playback
  // names both), with its locks.
  const shells = standing
    ? [{ ...hair.shells[0], layers: hair.shells[0].layers.filter((c: { layer: { name: string } }) => c.layer.name === 'back-hair') }]
    : tied
      ? [{ ...hair.shells[0], layers: tailLayers().map(layer => ({ layer })) }]
      : loop !== undefined ? hair.shells.slice(0, 1) : hair.shells
  const drawn = shells.map((shell: { shellProfile: any, layers: Array<{ layer: unknown }> }) => {
    const pin = shell.shellProfile.hair.hairlinePin
    const mode = pin.mode ?? (shell.shellProfile.source === 'anchor-derived' ? 'strand-roots' : 'rectangle')
    return {
      ...base,
      ...(standing ? { anchors: { ...base.anchors, groundY: 400 } } : {}),
      shellProfile: {
        ...shell.shellProfile,
        hair: { ...shell.shellProfile.hair, hairlinePin: { ...pin, mode } },
        torso: { enabled: true, blend: 0.5, centerX: 150, radiusX: 80, radiusZ: 50 },
      },
      layers: shell.layers.map(c => c.layer),
    }
  })
  const keyed = (playback: any) => ({ ...playback, anchors: { ...playback.anchors, groundY: 400 }, turnKeyforms: keysFor(playback.layers.at(-1)) })
  // Each playback, and how it is played: at how many frames a second, asked for what besides `MOVES`, her physics on or off.
  const plays: Array<{ playback: any, fps?: number, asked?: Record<string, number>, physics?: boolean }> = standing
    ? [{ playback: keyed(drawn[0]) }, { playback: drawn[0] }]
    : tied
      ? [{ playback: drawn[0] }, { playback: drawn[0], fps: 20, asked: { rearHairSway: 0.9 } }, { playback: keyed({ ...drawn[0], layers: drawn[0].layers.slice(2, 3) }) }, { playback: drawn[0], physics: false }]
      : drawn.map((playback: unknown) => ({ playback }))
  const atlas = readFileSync(new URL('src/fixtures/test-figure/atlas.png', root))
  const script = (await build({ entryPoints: [new URL('hair-motion-oracle.page.ts', import.meta.url).pathname], bundle: true, format: 'iife', globalName: 'HairMotionOracle', platform: 'browser', target: 'es2022', write: false, logLevel: 'warning' })).outputFiles[0]!.text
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
    // Her hair swinging and nothing else moving her by itself: no breath, blinks, sway or talking, and no breeze but
    // with `wind`.
    const play = ({ fps = FPS, asked = {}, physics = true }: { fps?: number, asked?: Record<string, number>, physics?: boolean }) => ({
      dt: 1 / fps,
      switches: { breathing: false, torsoBreath: false, hairWind: wind, physics, talking: false, singing: false, thinking: false, idleSway: false, autoBlink: false, followPointer: false },
      frames: Array.from({ length: SECONDS * fps }, (_, i) => ({ ...driverAt((i + 1) / fps), ...asked })),
    })
    const runs = []
    for (const { playback, ...how } of plays) {
      const { dt, switches, frames } = play(how)
      const [first, every] = tied ? [2, 0.25 / dt] : [9, 0.1 / dt]
      const sampled = frames.map((_, i) => i).filter(i => i < first || (i + 1) % Math.round(every) === 0)
      const request = JSON.stringify({ playback, frames, sampled, dt, switches, loop })
      runs.push({ ...(tied ? { dt, switches, frames } : {}), playback, ...(await page.evaluate(`HairMotionOracle.run(${request})`) as object) })
    }
    const { dt, switches, frames } = play({})
    process.stdout.write(`${JSON.stringify({
      about: 'rust/scripts/hair-motion-oracle.ts: the TypeScript player (FigurePlayer) on each playback of `runs` (the locks of rust/fixtures/hair-oracle.json, by shell), asked each frame for `frames` (each frame\'s driver numbers off rest, by docs/driver.json name) at `dt`, `switches` set; each frame the driver it drew from (`carried`) and its posture followed (`followed`); at each sampled frame each lock\'s vertices as placed, before the body stage.' + (wind ? ` The breeze in her hair on (\`hairWind\`)${loop === undefined ? '' : ', to come round whole in `loop` seconds (`setLoop`)'}, her breath off.` : standing ? ' The back hair of a standing figure alone, turned and nodded by keys and by the computed head.' : tied ? ' Back hair tied in tails, each run with its own `dt`, `switches` and `frames`.' : ''),
      ...(tied ? {} : { dt, switches, frames }),
      ...(loop === undefined ? {} : { loop }),
      runs,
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
