// What a host asks of the TypeScript player's figure (`Anime25DStage.armVariantGestures`, `raisedArmVariants`,
// `aimArm`, `armGestureAim`, `hitTestTouch`), for rust/src/tests/tests_host.rs and
// swift/Tests/MyriadFigurePlayerTests/HostTests.swift: which gestures each arm has and the aim that holds each, where an
// aimed arm goes, and one held in a loop (`setLoop`), and what of her is under a pointer everywhere on her canvas. Run from the repository root, with
// Chromium from `pnpm exec playwright install chromium`:
//
//   pnpm exec tsx rust/scripts/host-oracle.ts > rust/fixtures/host-oracle.json

import type { Answer, Request, Stretch } from './host-oracle.page'
import { readFileSync } from 'node:fs'
import process from 'node:process'
import { build } from 'esbuild'
import { chromium } from 'playwright'
import { ANIME25D_PLAYBACK_VERSIONS_READ } from '../../src/package/packageFormat'

/** What is put at `path` in a manifest's playback. */
type Put = [path: Array<string | number>, value: unknown]
interface Case { name: string, figure: string, changes: Put[], stretches: Stretch[], every: number, near?: [number, number, number, number, number] }

/** How long a case may take. */
const CASE_MINUTES = 10

const TEST = 'src/fixtures/test-figure'
const BAKE = 'rust/fixtures/bake-figure'
/** An aim that is not numbers, which is none. */
const UNSOUND = { out: null as unknown as number, up: 0, forward: 0 }
/** An elbow swung by no number at all, which is no aim either (written as the text JSON can hold). */
const SPUN = { out: 0.4, up: 0.1, forward: 0.3, swivel: 'NaN' as unknown as number }

/** A hand as a standing figure's is drawn hanging. */
const HANGING = Array.from({ length: 21 }, (_, i) => [380 + (i % 5) * 8, 1130 + Math.floor(i / 5) * 20])

/** A part of the atlas painted solid to its edges. */
const SOLID = { x: 88 / 512, y: 320 / 640, w: 80 / 512, h: 50 / 640 }

const added = (from: string, as: Record<string, unknown>): Put => [['layers', -1], { copy: from, ...as }]

const CASES: Case[] = [
  {
    name: 'a head turned, a body leant and lifted',
    figure: TEST,
    changes: [],
    stretches: [{ driver: {}, frames: 1 }, { driver: { headYaw: 0.6, headPitch: 0.3, headRoll: -0.4, bodyLean: 0.7, bodyLift: 0.5, bodyPitch: 0.6 }, frames: 40 }],
    every: 11,
  },
  {
    name: 'a head turned, a body only leant',
    figure: TEST,
    changes: [],
    stretches: [{ driver: { headYaw: -0.5, headRoll: 0.5, bodyLean: -0.8, lidL: 0, lidR: 0.3, eyeCry: 1 }, frames: 40 }],
    every: 11,
  },
  {
    // Her neck within her collar's opening, her open mouth made up as it moves, and the leg her lean frees drawn over the
    // other it lies under.
    name: 'standing, a collar, a painted mouth',
    figure: TEST,
    changes: [
      [['anchors', 'groundY'], 400],
      ...[16, 17, 18, 19].map((i): Put => [['layers', i, 'synthetic'], true]),
      added('topwear', { name: 'legwear-L', role: 'legwear', group: 'body', side: 'L', x: 140, y: 300, w: 60, h: 60 }),
      added('topwear', { name: 'legwear-R', role: 'legwear', group: 'body', side: 'R', x: 110, y: 300, w: 60, h: 60 }),
      added('topwear', { name: 'collar-front', role: 'collar-front', x: 110, y: 236, w: 80, h: 30, atlas: { x: 0.234375, y: 0.796875, w: 0.09375, h: 0.025390625 } }),
    ],
    stretches: [{ driver: { headYaw: 0.3, bodyLean: 0.8, jaw: 0.9, mouthRound: 0.4 }, frames: 40 }],
    every: 11,
    near: [110, 170, 215, 280, 3],
  },
  {
    // Cut out of the neckwear it is drawn in, which is laid on rows below the atlas here.
    name: 'a gem cut out of her necklace',
    figure: BAKE,
    changes: [24, 25, 26].map((i): Put => [['layers', i, 'armVariant', 'model'], null]),
    stretches: [{ driver: {}, frames: 1 }, { driver: { bodyLean: -0.4, headYaw: 0.3 }, frames: 30 }],
    every: 97,
    near: [395, 660, 450, 740, 3],
  },
  {
    name: 'modelled arms put where they are wanted',
    figure: BAKE,
    changes: [],
    stretches: [
      // From hanging, led a little, led far at once, the elbow swung, another gesture's hand, and let go.
      { driver: {}, aims: { L: { out: 0.4, up: 0.1, forward: 0.3 } }, frames: 45 },
      { driver: {}, aims: { L: { out: 0.42, up: 0.12, forward: 0.31 } }, frames: 1 },
      { driver: { bodyLean: 0.5 }, aims: { L: { out: -0.1, up: 0.5, forward: 0.4, swivel: 0.3 } }, frames: 9 },
      { driver: {}, aims: { L: { out: -0.1, up: 0.5, forward: 0.4, swivel: 0.6, hand: 'chest' }, R: { out: 0.6, up: 0.7, forward: 0, hand: 'none' } }, frames: 30 },
      { driver: { handChestL: 1 }, aims: { L: null }, frames: 12 },
      // Past its reach, and no aim at all.
      { driver: { handChestL: 0 }, aims: { L: UNSOUND, R: { out: 3, up: 1, forward: 0.2 } }, frames: 60 },
      { driver: {}, aims: { L: SPUN, R: SPUN }, frames: 10 },
    ],
    every: 47,
  },
  {
    // A face where her waving hand is drawn, turned: the hand put beside it goes with it, put away from it does not,
    // however its elbow swings, and leaves it with the arm for another gesture's.
    name: 'a hand drawn on her face, put near it and away',
    figure: BAKE,
    changes: [added('face', { name: 'cheek', x: 120, y: 240, w: 100, h: 100 }), [['layers', 26, 'armVariant', 'held'], { out: 0.08, up: 0.08 }], added('face', { name: 'cheek-r', x: 420, y: 240, w: 100, h: 100 })],
    stretches: [
      { driver: { handWaveL: 1, handWaveR: 1, headYaw: 0.7, headRoll: -0.5 }, frames: 90 },
      { driver: {}, aims: { L: { out: 0.4, up: 0.5, forward: 0.04, hand: 'wave' } }, frames: 60 },
      { driver: {}, aims: { L: { out: 0.4, up: 0.5, forward: 0.04, swivel: 0.8, hand: 'wave' } }, frames: 60 },
      { driver: { handWaveL: 0, handChestL: 1 }, aims: { L: null }, frames: 6 },
      { driver: {}, aims: { L: { out: 0.1, up: -0.2, forward: 0.3, hand: 'wave' } }, frames: 60 },
    ],
    every: 97,
    near: [60, 180, 640, 620, 37],
  },
  {
    // The next package's arms are its own: nothing of where the last one's were put goes with her.
    name: 'an arm put somewhere, and her package taken again',
    figure: BAKE,
    changes: [],
    stretches: [
      { driver: { bodyLean: 0.3 }, aims: { L: { out: 0.4, up: 0.5, forward: 0.3 } }, frames: 30 },
      { driver: {}, swap: true, frames: 1 },
      { driver: { handWaveR: 1 }, frames: 20 },
      { driver: {}, aims: { L: { out: 0.4, up: 0.5, forward: 0.3 } }, frames: 20 },
    ],
    every: 97,
  },
  {
    // Waving and held up to come round whole in 3.4 s, on through another package, then each at its own rate again.
    name: 'arms held up in a loop',
    figure: BAKE,
    changes: [],
    stretches: [
      { driver: { handWaveL: 1, handWaveR: 1, hairWind: true }, loop: 3.4, frames: 100 },
      { driver: { handWaveL: 0, handChestL: 1 }, frames: 110 },
      { driver: {}, swap: true, frames: 90 },
      { driver: {}, loop: null, frames: 1 },
    ],
    every: 97,
  },
  {
    // Held where her package says, off its drawing: what is drawn under it is not there to be touched, and is again as it hangs.
    name: 'a modelled arm held off where it was drawn',
    figure: BAKE,
    changes: [24, 25, 26].map((i): Put => [['layers', i, 'armVariant', 'held'], { out: 0.1, up: 0.25 }]),
    stretches: [{ driver: { handWaveL: 1 }, frames: 90 }, { driver: { handWaveL: 0, handChestL: 1 }, frames: 6 }, { driver: { handChestL: 0 }, frames: 90 }],
    every: 97,
  },
  {
    // Something of her hanging arm solid down the picture's left edge, farther out than all else of her: her modelled arm
    // is cut where that is drawn, hanging, up and led out past it as she leans.
    name: 'a modelled arm the picture\'s edge cuts',
    figure: BAKE,
    changes: [added('neckwear', { name: 'handwear-cut', role: 'handwear', group: 'body', side: 'L', x: 40, y: 700, w: 320, h: 500, atlas: SOLID })],
    stretches: [
      { driver: { bodyLean: -0.6 }, frames: 40 },
      { driver: { handWaveL: 1, bodyLean: 0.5 }, frames: 60 },
      { driver: { handWaveL: 0 }, aims: { L: { out: 0.9, up: 0.2, forward: 0 } }, frames: 60 },
    ],
    every: 47,
    near: [10, 300, 330, 1290, 23],
  },
  {
    // Her drawn sleeves come down to the picture's foot either side of her top, and so does a front split off it, which
    // swings off it as she turns and leans fast: her modelled arms are cut along where her top and the sleeves' far edges
    // go, not where that hem is.
    name: 'a hem swinging off the picture\'s foot',
    figure: BAKE,
    changes: [
      [['version'], 9], [['kind'], 'myriad-figure'], [['credits'], [{ name: 'Anime2.5DRig' }]],
      ...[[1, 100], [2, 640]].flatMap(([i, x]): Put[] => [[['layers', i!, 'x'], x], [['layers', i!, 'h'], 740]]),
      added('topwear', { name: 'topwear:front', piece: 'topwear:front', x: 220, y: 760, w: 200, h: 540 }),
      [['pieces'], { version: 1, pieces: [{ id: 'topwear:front', label: 'Cardigan front', kind: 'garment', source: 'ai-vision' }] }],
      [['partProfile', 'parts'], [{ name: 'front', layer: 'topwear:front', separate: true, box: [220, 760, 420, 1300], anchor: [320, 765], bone: 'chest', motion: 'sway', material: 'cotton', stiffness: 0.2, weight: 0.3 }]],
    ],
    stretches: [
      { driver: { handWaveL: 1, handWaveR: 1 }, frames: 90 },
      { driver: { torsoTurn: 1, bodyLean: 0.8 }, frames: 6 },
      { driver: {}, frames: 6 },
      { driver: { torsoTurn: -1, bodyLean: -0.8 }, frames: 6 },
      { driver: {}, frames: 6 },
      { driver: { handWaveL: 0, handWaveR: 0 }, frames: 90 },
    ],
    // (No pointer on her: where on a swinging piece one is drifts further between the ports than a touch is held to.)
    every: 4000,
  },
  {
    // What hangs down to it of what is worn: a ribbon, a cord by chains it is given, and a charm cut out of its layer. None
    // is what her modelled arms are cut along, up or hanging.
    name: 'what is worn hanging to the picture\'s foot',
    figure: BAKE,
    changes: [
      [['version'], 9], [['kind'], 'myriad-figure'], [['credits'], [{ name: 'Anime2.5DRig' }]],
      ...[[1, 100], [2, 640]].flatMap(([i, x]): Put[] => [[['layers', i!, 'x'], x], [['layers', i!, 'h'], 740]]),
      added('neckwear', { name: 'objects:ribbon', role: 'objects', x: 300, y: 1000, w: 60, h: 300 }),
      added('neckwear', { name: 'objects:cord', role: 'objects', x: 540, y: 1000, w: 60, h: 300 }),
      added('neckwear', { name: 'neckwear-low', x: 400, y: 1225, w: 100, h: 75, atlas: { x: 0.234375, y: 0.8, w: 0.15625, h: 0.046875 } }),
      [['partProfile', 'parts'], [
        { name: 'ribbon', layer: 'objects:ribbon', separate: true, box: [300, 1000, 360, 1300], anchor: [330, 1005], bone: 'chest', motion: 'dangle', material: 'ribbon', stiffness: 0.2, weight: 0.3 },
        { name: 'cord', layer: 'objects:cord', separate: true, box: [540, 1000, 600, 1300], anchor: [570, 1005], bone: 'chest', motion: 'flutter', material: 'ribbon', stiffness: 0.2, weight: 0.3, chains: [{ joints: [[570, 1005], [572, 1150], [568, 1298]] }] },
        { name: 'charm', layer: 'neckwear-low', separate: false, box: [442.5, 1255, 458.75, 1300], anchor: [450, 1240], bone: 'chest', motion: 'dangle', material: 'metal', stiffness: 0.6, weight: 0.5 },
      ]],
    ],
    stretches: [
      { driver: { handWaveL: 1, handWaveR: 1, torsoTurn: 1, bodyLean: 0.8 }, frames: 40 },
      { driver: { torsoTurn: -1, bodyLean: -0.8 }, frames: 8 },
      { driver: { handWaveL: 0, handWaveR: 0 }, frames: 60 },
    ],
    every: 4000,
  },
  {
    // A band wider than her forearm, and one on her upper arm, touched where they are drawn on it: hanging, up, let down.
    name: 'bands worn on a modelled arm',
    figure: BAKE,
    changes: [950, 650].map((y, i) => added('neckwear', { name: `objects:band-${i}`, role: 'objects', group: 'body', mount: 'handwear@l', x: 310, y, w: 200, h: 60 })),
    stretches: [{ driver: {}, frames: 1 }, { driver: { handWaveL: 1 }, frames: 90 }, { driver: { handWaveL: 0, handChestL: 1 }, frames: 40 }, { driver: { handChestL: 0 }, frames: 90 }],
    every: 97,
    near: [150, 150, 700, 1290, 19],
  },
  {
    // The same under a coat, as they are stacked: on the arm they are drawn over it all the same.
    name: 'bands worn on a modelled arm, under a coat',
    figure: BAKE,
    changes: [
      ...[950, 650].map((y, i) => added('neckwear', { name: `objects:band-${i}`, role: 'objects', group: 'body', mount: 'handwear@l', x: 310, y, w: 200, h: 60 })),
      added('topwear', { name: 'topwear:coat' }),
    ],
    stretches: [{ driver: { handWaveL: 1 }, frames: 90 }, { driver: { handWaveL: 0, handChestL: 1 }, frames: 40 }],
    every: 97,
    near: [150, 150, 700, 1290, 19],
  },
  {
    // Her arms clear of her top, standing, leant and turned: hanging they are touched where they hang now, not where they
    // were drawn at rest.
    name: 'a standing figure\'s modelled arms hanging',
    figure: BAKE,
    changes: [
      [['anchors', 'groundY'], 1290],
      [['layers', 3, 'h'], 100],
      ...[24, 25, 26].flatMap((i): Put[] => [[['layers', i, 'armVariant', 'model', 'restFore'], 40], [['layers', i, 'armVariant', 'model', 'restHand'], HANGING]]),
    ],
    stretches: [{ driver: { bodyLean: 0.8, torsoTurn: 0.6 }, frames: 60 }, { driver: { handWaveL: 1 }, frames: 60 }, { driver: { handWaveL: 0 }, frames: 90 }],
    every: 97,
    near: [250, 500, 650, 1290, 19],
  },
  {
    // Her fringe gone (it shows as her mouth opens), her scalp drawn over her forehead is what is touched there.
    name: 'her scalp over her forehead',
    figure: TEST,
    changes: [[['layers', 20, 'fade'], 'mouthOpen']],
    stretches: [{ driver: {}, frames: 1 }, { driver: { headPitch: 0.6, headYaw: 0.3 }, frames: 30 }],
    every: 11,
    near: [100, 30, 200, 110, 5],
  },
  {
    // Her irises swollen out of their whites, under a comic pair's whites that are not shown: those say nothing of
    // whether her irises are.
    name: 'a comic pair of eyes hidden over her own',
    figure: TEST,
    changes: ['L', 'R'].map((side, i) => added('face', { name: `eye-silly-white-${side}`, role: 'eye-silly-white', side, fade: 'eyeSilly', x: 86 + 64 * i, y: 106, w: 64, h: 70 })),
    stretches: [{ driver: { irisScale: 2, gazeX: 0.8 }, frames: 20 }],
    every: 47,
    near: [86, 106, 214, 176, 3],
  },
  {
    // Hearts in her half shut eyes, whose own whites are faded out already: the hearts are seen through them all the same.
    name: 'hearts in eyes half shut',
    figure: TEST,
    changes: ['L', 'R'].map(side => added(`irides-${side}`, { name: `lovestruck-heart-${side}`, role: 'lovestruck-heart', fade: 'lovestruckHeart' })),
    stretches: [{ driver: { lovestruck: 1, eyeEase: 0.6, lidL: 0.3, lidR: 0.25, headYaw: 0.3 }, frames: 40 }],
    every: 47,
    near: [90, 116, 210, 166, 3],
  },
  {
    name: 'drawn arms, which cannot be aimed',
    figure: BAKE,
    changes: [24, 25, 26].map((i): Put => [['layers', i, 'armVariant', 'model'], null]),
    stretches: [{ driver: { handWaveL: 1 }, aims: { L: { out: 0.4, up: 0.1, forward: 0.3 } }, frames: 30 }, { driver: { handWaveL: 0, handWaveR: 0.6 }, frames: 5 }],
    every: 47,
  },
  {
    // A ribbon that goes under her fringe as her head turns, and a patch kept to her face and off her hair.
    name: 'layers that change places and are cut to others',
    figure: TEST,
    changes: [
      [['kind'], 'myriad-figure'], [['version'], 10], [['credits'], [{ name: 'Anime2.5DRig' }]],
      added('nose', { name: 'ribbon', role: 'headwear', group: 'head', x: 150, y: 60, w: 70, h: 40 }),
      added('nose', { name: 'patch', role: 'unknown', group: 'head', x: 160, y: 90, w: 90, h: 90 }),
      [['drawing'], { version: 1, switches: [{ layers: ['ribbon'], axis: 'headYaw', past: 0.4, back: 0.3, under: 'front-hair' }], clips: [{ layers: ['patch'], inside: ['face'], outside: ['front-hair'] }] }],
    ],
    stretches: [{ driver: {}, frames: 1 }, { driver: { headYaw: 0.9 }, frames: 60 }],
    every: 11,
    near: [140, 50, 260, 190, 3],
  },
]

function put(playback: Record<string, any>, changes: Put[]): Record<string, any> {
  for (const [path, value] of changes) {
    let at = playback as any
    for (const key of path.slice(0, -1)) at = at[key]
    const key = path.at(-1)!
    // (A layer added: a copy of the one named, with the rest of it.)
    if (key === -1) {
      const { copy, ...given } = value as Record<string, unknown>
      at.push({ ...structuredClone(at.find((layer: { name: string }) => layer.name === copy)), z: at.length, ...given })
    }
    else {
      at[key] = value
    }
  }
  return playback
}

async function main(): Promise<void> {
  const root = new URL('../../', import.meta.url)
  const script = (await build({ entryPoints: [new URL('host-oracle.page.ts', import.meta.url).pathname], bundle: true, format: 'iife', globalName: 'HostOracle', platform: 'browser', target: 'es2022', write: false, logLevel: 'warning' })).outputFiles[0]!.text
  const browser = await chromium.launch({ headless: true, args: process.platform === 'darwin' ? ['--use-angle=metal'] : ['--enable-unsafe-swiftshader'] })
  try {
    const page = await browser.newPage()
    page.on('pageerror', error => console.error(`page: ${error.message}`))
    await page.route('http://figure.test/**', (route) => {
      const path = new URL(route.request().url()).pathname
      if (path === '/') return route.fulfill({ contentType: 'text/html', body: '<!doctype html><meta charset="utf-8"><body></body>' })
      const figure = [TEST, BAKE].find(dir => path === `/${dir}/atlas.png`)
      if (figure) return route.fulfill({ contentType: 'image/png', body: readFileSync(new URL(`${figure}/atlas.png`, root)) })
      return route.fulfill({ status: 404 })
    })
    await page.goto('http://figure.test/')
    await page.addScriptTag({ content: script })
    const cases: unknown[] = []
    for (const { name, figure, changes, stretches, every, near } of CASES) {
      const playback = put(JSON.parse(readFileSync(new URL(`${figure}/manifest.json`, root), 'utf8')).anime25dPlayback, changes)
      const asked = { playback, atlas: `/${figure}/atlas.png`, stretches, every, near } as unknown as Request
      // (A second or two a case, but minutes by a software GPU on a busy machine: said as it goes, and given up at `CASE_MINUTES`.)
      const from = Date.now()
      const late = new Promise<never>((_, no) => setTimeout(() => no(new Error(`${name}: not done in ${CASE_MINUTES} min`)), CASE_MINUTES * 60_000).unref())
      const { gestures, aims, after } = await Promise.race([page.evaluate(`HostOracle.run(${JSON.stringify(asked)})`), late]) as Answer
      console.error(`${name}: ${((Date.now() - from) / 1000).toFixed(1)} s`)
      cases.push({
        name,
        figure,
        changes,
        stretches,
        gestures,
        aims,
        // (Of the pose, only where her arms are: the rest of it is rust/fixtures/pose-oracle.json's.)
        after: after.map(({ raised, pose, hits }) => ({ raised, arms: (JSON.parse(pose) as { arms: unknown }).arms, hits: hits.map(([x, y, hit]) => hit ? [x, y, hit.region, hit.layerIndex, hit.triangle, hit.u, hit.v] : [x, y]) })),
      })
    }
    process.stdout.write(`${JSON.stringify({
      about: 'rust/scripts/host-oracle.ts: the TypeScript player asked as a host asks it. `cases`: FigurePlayer on `figure`, its playback with each of `changes` ([path, value]) made to it, held still but as `stretches` ask (its driver, then each side\'s arm aimed, null letting it go; with `swap` its package taken anew first), each for its `frames` at 60 a second. `gestures`: what each arm was drawn with; `aims`: the aim that holds each, then of one it was not drawn with. `after` each stretch: the gesture each arm has `raised`, its `arms` as its pose says them, and under pointers over the canvas (`hits`) [x, y, region, layer, triangle, u, v], or [x, y] of nothing. `versionsRead`: the versions of a playback it reads.',
      versionsRead: ANIME25D_PLAYBACK_VERSIONS_READ,
      cases,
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
