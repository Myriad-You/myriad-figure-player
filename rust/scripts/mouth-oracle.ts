// Which of her mouths the TypeScript player (`FigurePlayer`) shows, frame by frame, as the maniac's comes up over her
// speaking one, stays half way and goes down, her lips parting and shutting and the shape she says changing all the
// while, and as her silly mouth and her crying one come over it: with her speaking mouths drawn each for itself, and
// painted as they move. And the choice alone (`steps`), asked step after step about where one mouth takes over from
// another, two are called for alike and a handoff is half done. And where her mouth is and how large (`lips`), however
// little her jaw opens and whatever shape she says. rust/src/tests/tests_mouth.rs and swift/Tests/MyriadFigurePlayerTests/MouthOracleTests.swift hold the
// native players to it. Run from the repository root, with Chromium from `pnpm exec playwright install chromium`:
//
//   pnpm exec tsx rust/scripts/mouth-oracle.ts > rust/fixtures/mouth-oracle.json

import { readFileSync } from 'node:fs'
import process from 'node:process'
import { build } from 'esbuild'
import { chromium } from 'playwright'
import { IDENTITY_DRIVER } from '../../src/motion/driver'
import { ANIME25D_MOUTH_MATERIALS } from '../../src/face/mouthProfile'
import type { MouthMorphState } from '../../src/face/mouthRuntime'
import { applyMouthTransitionBridge, compileAnime25DMouthMorphSources, createAnime25DOpacityFrame, fadeOpacityFromFrame, resolveMouthMorph, writeAnime25DOpacityFrame } from '../../src/face/mouthRuntime'
import { MouthTransitionController } from '../../src/face/mouthTransition'

type Json = any
const DIR = new URL('../../src/fixtures/test-figure/', import.meta.url)
const SECONDS = 11
const DT = 1 / 60
/** A frame that came late, four times as long as the rest: the mouth she turns to has all but taken over. */
const LATE = [200, 320]

/** The maniac's, how far it is called for at each time (linear between): up, held where her own shows under it, all the way, held again, down, and for the mouths over it. */
const MANIAC: Array<[number, number]> = [[0, 0], [1.2, 0], [2, 0.72], [4.4, 0.72], [4.9, 1], [5.4, 1], [5.9, 0.78], [7.2, 0.78], [8, 0], [8.6, 0], [8.9, 0.35], [9.6, 0.35], [9.8, 0.75], [10.4, 0.75], [10.7, 0]]
/** Her silly mouth, then her crying one, come over the maniac's from and to these times. */
const SILLY = [9, 9.5]
const CRYING = [9.7, 10.2]
/** The shape she says, from each time on. */
const SHAPES: Array<[number, Record<string, number>]> = [
  [0, {}],
  [0.6, { mouthWide: 0.9 }],
  [1.5, { mouthRound: 0.8 }],
  [2.2, {}],
  [2.7, { mouthWide: 0.9 }],
  [3.1, { mouthRound: 0.5, mouthWide: 0.5 }],
  [3.5, { mouthNarrow: 0.95 }],
  [3.9, {}],
  [5.2, { mouthRound: 0.9 }],
  [6.2, { mouthNarrow: 0.8 }],
  [6.6, { mouthWide: 0.7 }],
  [7.5, { mouthRound: 0.9 }],
  [8.1, { mouthNarrow: 0.9 }],
]

function driverAt(t: number): Record<string, number> {
  const next = MANIAC.findIndex(([at]) => at > t)
  const [[t0, a], [t1, b]] = next < 0 ? [MANIAC.at(-1)!, [Infinity, MANIAC.at(-1)![1]] as [number, number]] : [MANIAC[next - 1]!, MANIAC[next]!]
  // Her lips part and shut about where the shut mouth gives way to an open one; wide open now and then.
  const jaw = 0.1 + 0.07 * Math.sin(t * 11) + Math.max(0, 0.5 * Math.sin(t * 2.3) - 0.2)
  const driver = { maniac: a + (b - a) * (t - t0) / (t1 - t0), jaw, mouthSeal: t > 6.8 && t < 7 ? 0.6 : 0, mouthEase: t > 4 && t < 6 ? 0.5 : 0, silly: t > SILLY[0]! && t < SILLY[1]! ? 1 : 0, eyeCry: t > CRYING[0]! && t < CRYING[1]! ? 1 : 0, ...SHAPES.findLast(([from]) => from <= t)![1] }
  return Object.fromEntries(Object.entries(driver).map(([name, v]) => [name, Math.round(v * 1e6) / 1e6] as const).filter(([, v]) => v !== 0))
}

/** The test figure with a maniac's mouth, a silly one and a crying one; `painted`, her speaking mouths made up from the shut one (continuousMouthTexture.ts). */
function figure(painted: boolean): Json {
  const playback = JSON.parse(readFileSync(new URL('manifest.json', DIR), 'utf8')).anime25dPlayback
  const at = playback.layers.findIndex((layer: Json) => layer.fade === 'mouthWide')
  const added = [['maniac', 'mouthManiac'], ['silly', 'mouthSilly'], ['cry', 'mouthCry']].map(([name, fade]) => ({ ...playback.layers[at], name: `mouth-${name}`, role: `mouth-${name}`, fade, x: 120, w: 60, h: 34 }))
  playback.layers.splice(at, 0, ...added)
  playback.layers.forEach((layer: Json, z: number) => {
    layer.z = z
    if (painted && ['mouthOpen', 'mouthWide', 'mouthRound', 'mouthNarrow'].includes(layer.fade)) layer.synthetic = true
  })
  return playback
}

/** What the steps ask for, in order. */
const ASKED = ['maniac', 'jaw', 'mouthWide', 'mouthRound', 'mouthNarrow', 'mouthSeal', 'mouthEase', 'silly', 'eyeCry'] as const
const STEPS = 1000

/** Leads one mouth is asked for over another (`switchMargin`). */
const LEADS = [0.04, 0.055, 0.07, 0.08, 0.3]

/** What eases to `share` (`smootherstep`). */
function unsmoothed(share: number): number {
  let [from, to] = [0, 1]
  for (let i = 0; i < 50; i++) {
    const v = (from + to) / 2
    if (v * v * v * (v * (v * 6 - 15) + 10) < share) from = v
    else to = v
  }
  return from
}

/**
 * The choice of her mouth alone (`MouthTransitionController`, `writeAnime25DOpacityFrame`): where one leads another by
 * about what it must, then over drivers drawn by a seeded chance.
 */
function steps(mouths: string[]): Json {
  let seed = 1
  const pick = <T>(of: T[]): T => of[(seed = seed * 48271 % 2147483647) % of.length]!
  const between = (from: number, to: number) => from + (to - from) * pick(Array.from({ length: 101 }, (_, i) => i / 100))
  // (Wide and round alike tie; a maniac's about a half, or less when two shapes share, is level with what is left of the rest.)
  const shapes = [() => [0, 0, 0], () => [1, 0, 0], () => [0, 1, 0], () => [0, 0, 1], () => [0.5, 0.5, 0], () => [0, 0.5, 0.5], () => [0, 0.3, 0.7], () => [between(0.3, 0.7), between(0.3, 0.7), 0], () => [0, between(0.3, 0.7), between(0.3, 0.7)], () => [between(0.4, 0.6), 0, between(0.4, 0.6)]]
  const now = ASKED.map(() => 0)
  const asked: number[][] = []
  const times: number[] = []
  let time = 0
  const ask = (values: number[], by: number) => {
    asked.push(values.map(v => Math.round(v * 1e6) / 1e6))
    times.push(time += by)
  }
  // Each mouth led by each other by a little less and a little more than any lead asked for, the handoff to the one led
  // long done; then, where the maniac's is one of them, that gone and another speaking one a little ahead of hers: which
  // of them was taken shows in which is kept.
  const open = (share: number) => ({ jaw: 0.035 + 0.14 * unsmoothed(share) })
  const only = (mouth: number): Record<string, number> => mouth === 0 ? {} : mouth === 5 ? { maniac: 1 } : { jaw: 1, ...shaped(mouth, 1) }
  const shaped = (mouth: number, by: number): Record<string, number> => mouth < 2 ? {} : { [ASKED[mouth]!]: by }
  const values = (of: Record<string, number>) => ASKED.map(name => of[name] ?? 0)
  for (let led = 0; led < 6; led++) {
    for (let leads = 0; leads < 6; leads++) {
      if (leads === led) continue
      for (const lead of LEADS.flatMap(by => [by - 0.003, by + 0.003])) {
        const [more, less] = [(1 + lead) / 2, (1 - lead) / 2]
        const speaking = led === 5 ? leads : led
        ask(values(only(led)), 0.5)
        if (leads === 5 || led === 5) {
          ask(values({ ...only(speaking), maniac: unsmoothed(leads === 5 ? more : less) }), 0.5)
          const other = speaking === 0 || speaking === 2 ? 1 : 2
          ask(values(speaking === 0 ? open(0.51) : { jaw: 1, ...shaped(speaking, 0.49), ...shaped(other, 0.51) }), 0.5)
        }
        else if (leads === 0 || led === 0) {
          ask(values({ ...only(Math.max(leads, led)), ...open(led === 0 ? more : less) }), 0.5)
        }
        else {
          ask(values({ jaw: 1, ...shaped(leads, more), ...shaped(led, less) }), 0.5)
        }
      }
    }
  }
  for (let i = 0; i < STEPS; i++) {
    if (pick([0, 1])) now[0] = pick([() => 0, () => 1, () => between(0.3, 0.8), () => between(0.42, 0.58), () => between(0.33, 0.45)])()
    if (pick([0, 0, 1])) now[1] = pick([() => 0, () => 1, () => between(0.05, 0.18), () => between(0.05, 0.18), () => 0.6])()
    if (pick([0, 0, 1])) [now[2], now[3], now[4]] = pick(shapes)() as [number, number, number]
    now[5] = pick([0, 0, 0, 0, 0, 0.5])
    now[6] = pick([0, 0, 1])
    now[7] = pick([0, 0, 0, 0, 0, 0, 0.9, 1])
    now[8] = pick([0, 0, 0, 0, 0, 0, 0.9, 1])
    // (0.04 is half of a handoff.)
    ask(now.map(v => Math.round(v * 1000) / 1000), pick([1 / 60, 1 / 60, 1 / 60, 1 / 30, 0.04, 0.02]))
  }
  const shown = [false, true].map((painted) => {
    const choice = new MouthTransitionController({ bridges: [] } as any)
    const frame = createAnime25DOpacityFrame()
    return asked.map((values, i) => {
      const driver = { ...IDENTITY_DRIVER, ...Object.fromEntries(ASKED.map((name, k) => [name, values[k]])) }
      const sample = choice.sample(driver, times[i])
      writeAnime25DOpacityFrame(frame, driver, sample.material, 1, sample, painted)
      return mouths.map(fade => Math.round(fadeOpacityFromFrame({ fade } as any, frame) * 1e6) / 1e6)
    })
  })
  return { numbers: ASKED, asked, times, drawn: shown[0], painted: shown[1] }
}

/** Where her mouths are drawn (x, y, w, h), each of its own size: a round one narrow and high, a wide one low. */
const BOXES: Record<string, [number, number, number, number]> = { mouthClose: [115, 181, 70, 24], mouthOpen: [128, 180, 42, 31], mouthWide: [112, 183, 76, 19], mouthRound: [136, 176, 29, 39], mouthNarrow: [127, 184, 46, 16], mouthManiac: [102, 170, 96, 65] }

/** The place, size and shape of her mouth (`resolveMouthMorph`, `applyMouthTransitionBridge`), drawn as in `BOXES`, all of them or `without` some. */
function lips(playback: Json): Json {
  // (Between two mouths, bridged each pair by its own.)
  const bridges = playback.mouthProfile.bridges.map((bridge: Json, i: number) => ({ ...bridge, widthScale: 0.9 + i / 200, heightScale: 0.84 + i / 125, neutralization: 0.3 + i / 50, centerOffsetX: i % 3 - 1, centerOffsetY: i % 4 / 2 - 0.75 }))
  const numbers = ['jaw', 'mouthWide', 'mouthRound', 'mouthNarrow', 'mouthSeal', 'mouthEase', 'maniac'] as const
  const shapes = [[0, 0, 0], [1, 0, 0], [0, 1, 0], [0, 0, 1], [0.5, 0.5, 0], [0, 0.4, 0], [0, 0.7, 0.6]]
  const asked = [[0, 0.25, 0], [0, 1, 0], [0.5, 0, 0], [0, 0, 0.5]].flatMap(rest => shapes.flatMap(shape => [0, 0.05, 0.09, 0.12, 0.15, 0.2, 0.3, 0.5, 1].map(jaw => [jaw, ...shape, ...rest])))
  const drawn = [[], ['mouthRound'], ['mouthClose']].map((without) => {
    const layers = playback.layers.filter((l: Json) => !(without as string[]).includes(l.fade)).map((l: Json) => {
      const [x, y, w, h] = BOXES[l.fade] ?? [l.x, l.y, l.w, l.h]
      return { ...l, x, y, w, h }
    })
    const sources = compileAnime25DMouthMorphSources(layers)
    const morph = {} as MouthMorphState
    return { without, lips: asked.map((values) => {
      const driver = { ...IDENTITY_DRIVER, ...Object.fromEntries(numbers.map((name, k) => [name, values[k]])) }
      resolveMouthMorph(sources, driver, playback.anchors.mouth, playback.anchors.face, morph)
      applyMouthTransitionBridge(morph, new MouthTransitionController({ ...playback.mouthProfile, bridges }).sample(driver))
      return [morph.centerX, morph.centerY, morph.width, morph.height, morph.openCenterY, morph.openHeight, morph.wide, morph.round, morph.narrow].map(v => Math.round(v * 1e6) / 1e6)
    }) }
  })
  return { boxes: BOXES, bridges, numbers, asked, drawn }
}

async function main(): Promise<void> {
  const atlas = readFileSync(new URL('atlas.png', DIR))
  const script = (await build({ entryPoints: [new URL('mouth-oracle.page.ts', import.meta.url).pathname], bundle: true, format: 'iife', globalName: 'MouthOracle', platform: 'browser', target: 'es2022', write: false, logLevel: 'warning' })).outputFiles[0]!.text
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
    const packages = [figure(false), figure(true)]
    const count = Math.round(SECONDS / DT)
    const dts = Array.from({ length: count }, (_, i) => LATE.includes(i) ? 4 * DT : DT)
    let time = 0
    const frames = dts.map(dt => driverAt(time += dt))
    const switches = { breathing: true, torsoBreath: true, hairWind: true, physics: true, talking: false, singing: false, thinking: false, idleSway: false, autoBlink: false, followPointer: false }
    const mouths = [...ANIME25D_MOUTH_MATERIALS, 'mouthSilly', 'mouthCry']
    // Replaced as one shape gives way to another under the maniac's, as it comes up, and as it goes down.
    const swapped = [100, 190, 238, 380, 452]
    const runs = {
      drawn: frames.map(() => 0),
      painted: frames.map(() => 1),
      replaced: frames.map((_, i) => swapped.filter(at => at <= i).length % 2),
    }
    const cases: unknown[] = []
    for (const [name, of] of Object.entries(runs)) {
      const shown = await page.evaluate(`MouthOracle.run(${JSON.stringify({ packages, of, frames, dts, switches, mouths })})`) as number[][]
      cases.push({ name, of, shown })
    }
    process.stdout.write(`${JSON.stringify({
      about: 'rust/scripts/mouth-oracle.ts: the TypeScript player (FigurePlayer) on `packages`, with the atlas of src/fixtures/test-figure, asked each frame for `frames` (its driver numbers off rest, by docs/driver.json name) over `dts` seconds, `switches` set. Each of `cases`: which package each frame is drawn `of` (another than the frame before\'s is taken before it), and how far each of `mouths` (by `fade`) is `shown` in it. `steps`: how far each shows by the choice alone (MouthTransitionController, writeAnime25DOpacityFrame), asked for `numbers` as `asked` at `times`, drawn each for itself and painted. `lips`: where her mouth is with the package\'s mouths drawn in `boxes` (x, y, w, h) and its profile\'s `bridges` these, `without` some of them, asked for `numbers` as `asked`: its middle (x, y), its size, the middle\'s y and the height of what is open of it, and how wide, round and narrow it is.',
      mouths,
      switches,
      dts,
      frames,
      packages,
      cases,
      steps: steps(mouths),
      lips: lips(packages[0]),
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
