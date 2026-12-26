// Reference poses from the TypeScript player (`getPose`, `poseToJSON`, `poseFromJSON`, `blendPoses`, `renderPose`), for
// rust/src/tests/tests_pose.rs and swift/Tests/MyriadFigurePlayerTests/PoseTests.swift: poses taken of the test figures
// (src/fixtures/test-figure, rust/fixtures/bake-figure, each changed as `changes` says) in motion, each the text of one
// with its keys in order; what the player makes of one changed at each place of it (`refusals`); what `read` makes of
// texts written otherwise; and poses between two. Run from the repository root, with Chromium from
// `pnpm exec playwright install chromium`:
//
//   pnpm exec tsx rust/scripts/pose-oracle.ts > rust/fixtures/pose-oracle.json

import type { Put, Refusal, Request } from './pose-oracle.page'
import { readFileSync } from 'node:fs'
import process from 'node:process'
import { build } from 'esbuild'
import { chromium } from 'playwright'
import { put } from './pose-oracle.page'

interface Case { name: string, figure: string, changes: Put[], stretches: Request['stretches'], refusals?: boolean, /** Only whose poses they are is kept. */ keyed?: boolean }

const TEST = 'src/fixtures/test-figure'
const BAKE = 'rust/fixtures/bake-figure'

/** A lattice over her head whose corners are pulled apart, and the colour it turns her to. */
const pulled = (by: number, multiply?: number[]) => ({ box: [74, 35, 226, 237], grid: 2, back: [-12, -4, 12, 4, -6, 6, 6, -6].map(v => v * by), ...(multiply ? { multiply } : {}) })
const KEYS = { 'face': { plus: pulled(1, [0.9, 0.95, 1]), minus: pulled(-1) }, 'front-hair': { plus: pulled(-0.5), minus: pulled(0.5) } }
/** Her speaking mouths made up from the shut one: her mouth is painted as it moves. */
const PAINTED: Put[] = [16, 17, 18, 19].map(i => [['layers', i, 'synthetic'], true])
const added = (from: string, as: Record<string, unknown>): Put => [['layers', -1], { copy: from, ...as }]
/** The bake figure's gesture arms, and every one's model given a field. */
const ARMS = [24, 25, 26]
const models = (field: string, value: unknown) => ARMS.map((i): Put => [['layers', i, 'armVariant', 'model', field], value])
/** A package of version 9. */
const NINE: Put[] = [[['kind'], 'myriad-figure'], [['version'], 9], [['credits'], [{ name: 'Anime2.5DRig' }]], [['engine'], undefined], [['engineUrl'], undefined], [['license'], undefined], [['copyright'], undefined]]
/** A package of version 10 with a ribbon that goes under her fringe as her head turns, and a patch kept to her face and off her hair. */
const TEN: Put[] = [
  ...NINE,
  [['version'], 10],
  added('nose', { name: 'ribbon', role: 'headwear', group: 'head', x: 150, y: 60, w: 70, h: 40 }),
  added('nose', { name: 'patch', role: 'unknown', group: 'head', x: 160, y: 90, w: 90, h: 90 }),
  [['drawing'], { version: 1, switches: [{ layers: ['ribbon'], axis: 'headYaw', past: 0.4, back: 0.3, under: 'front-hair', seconds: 1 }], clips: [{ layers: ['patch'], inside: ['face'], outside: ['front-hair'] }] }],
]
/** A line across the canvas: `f` of −1 … 1 between its ends, rounded to a hundredth of a pixel. */
const lineOf = (x0: number, x1: number, f: (u: number) => number) => ({ x0, x1, y: Array.from({ length: 17 }, (_, i) => Math.round(f(i / 8 - 1) * 100) / 100) })
/** An own eye about `cx`, its lash drawn `rise` lower at the picture's right; with a drawing of its own shut at rest, or its smile laid there. */
const ownEye = (side: 'L' | 'R', cx: number, rise: number, shut: boolean) => ({
  lash: [`eyelash-${side}`], white: [`eyewhite-${side}`], ...(shut ? { shut: [`eye-close-${side}`] } : {}), smile: [shut ? `eye-smile-${side}` : `eye-close-${side}`],
  open: lineOf(cx - 20, cx + 20, u => 129 + 11 * u * u + rise * u), shutLine: lineOf(cx - 20, cx + 20, u => 149 - 3 * u * u + rise * u), smileLine: lineOf(cx - 18, cx + 18, u => 138 + 8 * u * u + rise * u),
  lower: lineOf(cx - 20, cx + 20, u => 153 - 13 * u * u + rise * u), lashWidth: 3.5, lineWidth: 2.5,
})
/** A mouth drawn open on a vowel, tilted as her face is. */
const vowel = (half: number, top: (u: number) => number, bottom: (u: number) => number, teeth: number, tongue: number) => {
  const { x0, x1, y: upper } = lineOf(150 - half, 150 + half, u => top(u) - 0.8 * u)
  return { x0, x1, upper, lower: lineOf(x0, x1, u => bottom(u) - 0.8 * u).y, teeth, tongue }
}
/** An eye's or her mouth's lattice: carried by `x`, `y`, `width` as wide about `cx`, leaning by `lean`. */
const carried = (cx: number, x: number, y: number, width: number, lean: number) => {
  const box = [0, 0, 300, 360]
  const at = (i: number) => [box[2]! * (i % 7) / 6, box[3]! * Math.floor(i / 7) / 6] as const
  return { box, grid: 7, back: Array.from({ length: 98 }, (_, i) => {
    const [px, py] = at(i >> 1)
    return Math.round((i % 2 ? -y - 0.02 * (px - cx) : cx + (px - cx - x - lean * (py - 150)) / width - px) * 1000) / 1000
  }) }
}
const turned = (cx: number, by: number, narrow: number) => ({ plus: carried(cx, by, 1, cx > 150 ? narrow : 0.97, 0.05), minus: carried(cx, -by, 1, cx < 150 ? narrow : 0.97, -0.05), up: carried(cx, 0, -6, 1, 0), down: carried(cx, 0, 7, 0.98, 0) })
/** Eyes and a mouth of her own, her face drawn a little tilted, her head keyed: one eye with a shut line of its own and a lifted highlight. */
const OWN: Put[] = [
  ...NINE,
  [['version'], 10],
  [['anchors', 'eyeL', 'icy'], 142.5], [['anchors', 'eyeR', 'icy'], 139.5],
  ...[[5, 108], [10, 172]].flatMap(([i, x]): Put[] => [[['layers', i!, 'x'], x], [['layers', i!, 'y'], 128], [['layers', i!, 'w'], 20], [['layers', i!, 'h'], 26]]),
  ...['fill', 'tongue', 'teeth', 'line'].flatMap((part, i): Put[] => [[['layers', 16 + i, 'name'], `mouth-own-${part}`], [['layers', 16 + i, 'role'], 'mouth-open'], [['layers', 16 + i, 'fade'], 'mouthOpen']]),
  added('eye-close-R', { name: 'eye-smile-R' }),
  added('irides-R', { name: 'irides-highlight', x: 176, y: 131, w: 6, h: 7 }),
  [['turnKeyforms'], { ...KEYS, 'eye:L': turned(118, 11, 0.7), 'eye:R': turned(182, 11, 0.72), 'iris:L': turned(118, 12, 0.8), 'mouth': turned(150, 14, 0.85) }],
  [['drawing'], {
    version: 1,
    clips: [{ layers: ['mouth-own-tongue', 'mouth-own-teeth'], inside: ['mouth-own-fill'] }],
    ownFace: {
      version: 1,
      eyes: { L: ownEye('L', 118, 0.6, false), R: ownEye('R', 182, -0.6, true) },
      mouth: {
        closed: ['mouth-close'], rest: lineOf(137, 163, u => 194 - 1.5 * u * u - 0.8 * u + 0.3 * Math.sin(5 * u)),
        fill: 'mouth-own-fill', line: 'mouth-own-line', tongue: 'mouth-own-tongue', teeth: 'mouth-own-teeth', lineWidth: 1.1,
        ah: vowel(16, u => 184 + 1.5 * u * u, u => 204 - 18 * u * u, 0.25, 0.4),
        ee: vowel(18, u => 187 + u * u, u => 199 - 9 * u * u, 0.45, 0.3),
        talk: { open: [16, 12], wide: [26, 8], round: [12, 14], narrow: [17, 6] },
      },
    },
  }],
]
/** A drawn hanging hand. */
const HANGING = Array.from({ length: 21 }, (_, i) => [380 + (i % 5) * 8, 1130 + Math.floor(i / 5) * 20])
/** The sleeve off its bone, at each of a bake figure's `radius` from the elbow to the cuff. */
const OFF_BONE = Array.from({ length: 12 }, (_, i) => i * (11 - i) - 2 * i)

const CASES: Case[] = [
  {
    name: 'turned and speaking',
    figure: TEST,
    changes: [...PAINTED, [['turnKeyforms'], KEYS]],
    stretches: [
      { driver: { headYaw: 0.5, headPitch: 0.3, headRoll: -0.4, bodyLean: 0.6, bodyLift: 0.4, bodyPitch: 0.5, jaw: 0.7, mouthRound: 0.5, gazeX: 0.5, lidL: 0.4, eyeSmile: 0.5 }, frames: 30, spinner: 1 },
      { driver: { headYaw: -0.3, jaw: 0.2, mouthRound: 0, mouthWide: 0.6, lidL: 0, lidR: 0, bodyLean: -0.3 }, frames: 12, spinner: 1 },
    ],
    refusals: true,
  },
  {
    name: 'standing, with a sleeve and what she wears',
    figure: TEST,
    changes: [
      [['anchors', 'groundY'], 400],
      added('topwear', { name: 'handwear-R', role: 'handwear', group: 'body', side: 'R', x: 236, y: 272, w: 44, h: 84 }),
      // (Her lean frees the leg drawn below, which comes over the other.)
      added('front-hair', { name: 'legwear-L', role: 'legwear', group: 'body', side: 'L', x: 140, y: 300, w: 60, h: 60 }),
      added('topwear', { name: 'legwear-R', role: 'legwear', group: 'body', side: 'R', x: 110, y: 300, w: 60, h: 60 }),
      added('nose', { name: 'lone-neck', role: 'neckwear', group: 'body', x: 270, y: 230 }),
      added('nose', { name: 'earring', role: 'earwear', group: 'head', side: 'L', x: 222, y: 150 }),
      added('nose', { name: 'Hairpin 2', role: 'unknown', group: 'head', x: 110, y: 60, odd: { b: [1.5, null, 'x'], a: -0.25 } }),
    ],
    stretches: [{ driver: { headYaw: 0.6, headPitch: -0.4, bodyLean: 0.8, torsoTurn: 0.5, armRaiseR: 0.6, hairWind: true }, frames: 40 }],
  },
  {
    // Nothing of her head on its ball: what no expression moves is carried whole, by a transform.
    name: 'without her shell',
    figure: TEST,
    changes: [
      [['shellProfile', 'enabled'], false],
      added('nose', { name: 'ears-l', role: 'ears', group: 'head', side: 'L', x: 222, y: 130 }),
      added('nose', { name: 'freckles', role: 'facedetail', group: 'head', x: 130, y: 170 }),
      added('nose', { name: 'clip', role: 'headwear', group: 'head', x: 110, y: 60 }),
      // (At the end of her hair, off its triangles, below her neck: placed as a point of it, not carried whole with it.)
      added('nose', { name: 'bead', role: 'headwear', group: 'head', x: 243, y: 298 }),
    ],
    stretches: [{ driver: { headYaw: 0.5, headPitch: 0.4, headRoll: 0.6, bodyLean: 0.7 }, frames: 20 }],
  },
  {
    // (Her top's blue for water, over her eyes, which give way to it with her mouth.)
    name: 'crying',
    figure: TEST,
    changes: ['L', 'R'].map(side => added('topwear', { name: `eye-cry-${side}`, role: 'eye-cry', group: 'head', side, fade: 'eyeCry', x: side === 'L' ? 94 : 158, y: 120, w: 48, h: 70 })),
    stretches: [{ driver: { headYaw: 0.4, headRoll: -0.3, eyeCry: 0.8 }, frames: 45 }],
  },
  {
    name: 'through a front collar',
    figure: TEST,
    // (An eye's lash below its arch for its picture: two sides with the neck between them, as a collar's are.)
    changes: [added('topwear', { name: 'collar-front', role: 'collar-front', x: 110, y: 236, w: 80, h: 30, atlas: { x: 0.234375, y: 0.796875, w: 0.09375, h: 0.025390625 } })],
    stretches: [{ driver: { headYaw: 0.6, headRoll: 0.5, headPitch: -0.3, bodyLean: 0.4 }, frames: 25 }],
    refusals: true,
  },
  {
    name: 'her modelled arms',
    figure: BAKE,
    changes: [],
    stretches: [
      { driver: { handWaveL: 1, headYaw: 0.2 }, frames: 7 },
      { driver: { handWaveR: 1 }, frames: 40 },
      { driver: { handWaveL: 0, handChestL: 1, handWaveR: 0, bodyLean: 0.4 }, frames: 16 },
    ],
    refusals: true,
  },
  {
    // (Neither a standing figure's nor a bust's one look: the picture of one gesture gives way to the next's.)
    name: 'one gesture giving way to another',
    figure: BAKE,
    changes: models('restFore', 40),
    stretches: [{ driver: { handWaveL: 1 }, frames: 40 }, { driver: { handWaveL: 0, handChestL: 1 }, frames: 7 }],
    refusals: true,
  },
  {
    name: 'a cloth of her top off the arm under it',
    figure: BAKE,
    changes: [...models('restFore', 40), ...models('restHand', HANGING)],
    stretches: [{ driver: { handWaveL: 1, headYaw: -0.3 }, frames: 25 }],
    refusals: true,
  },
  {
    // What a modelled arm carries swings on by the chains it is given, as the arm goes up, across and down; the band has none.
    name: 'a ribbon swinging on a modelled arm',
    figure: BAKE,
    changes: [
      added('neckwear', { name: 'objects:band', role: 'objects', group: 'body', mount: 'handwear@l', x: 310, y: 650, w: 200, h: 60 }),
      added('neckwear', { name: 'objects:ribbon', role: 'objects', group: 'body', mount: 'handwear@l', x: 340, y: 930, w: 120, h: 160 }),
      [['partProfile'], { version: 1, source: 'ai-vision', parts: [{ name: 'ribbon', layer: 'objects:ribbon', separate: true, box: [340, 930, 460, 1090], anchor: [400, 936], bone: 'chest', motion: 'flutter', material: 'ribbon', stiffness: 0.3, weight: 0.3, chains: [{ joints: [[400, 936], [372, 1010], [356, 1088]] }, { joints: [[400, 936], [430, 1010], [444, 1088]] }] }] }],
    ],
    stretches: [
      { driver: { bodyLean: 0.5 }, frames: 12 },
      { driver: { handWaveL: 1, bodyLean: -0.3 }, frames: 24 },
      { driver: { handWaveL: 0, handChestL: 1 }, frames: 12 },
    ],
  },
  {
    // Her sleeves drawn off the bone their forearms go by, to one side and back.
    name: 'sleeves worn off their bones',
    figure: BAKE,
    changes: models('foreShift', OFF_BONE),
    stretches: [
      { driver: { handWaveL: 1, bodyLean: 0.3 }, frames: 24 },
      { driver: { handWaveL: 0, handChestL: 1, handWaveR: 1 }, frames: 14 },
      { driver: { handChestL: 0 }, frames: 14 },
    ],
  },
  {
    name: 'her arms raised flat',
    figure: BAKE,
    changes: ARMS.map(i => [['layers', i, 'armVariant', 'model'], null]),
    stretches: [{ driver: { handWaveL: 1, handWaveR: 1 }, frames: 8 }],
  },
  {
    // Frames so far apart that each is several substeps: her springs go every one, her arms and what hangs once a frame,
    // the arms by a thirtieth at most.
    name: 'her modelled arms on slow frames',
    figure: BAKE,
    changes: [],
    stretches: [
      { driver: { handWaveL: 1, bodyLean: 0.4, headYaw: 0.3 }, frames: 3, delta: 0.1 },
      { driver: { handWaveR: 1, handWaveL: 0, handChestL: 1, bodyLean: -0.4 }, frames: 2, delta: 0.25 },
      { driver: { handChestL: 0, handWaveR: 0 }, frames: 4, delta: 0.1 },
    ],
  },
  {
    name: 'a gesture giving way to another on slow frames',
    figure: BAKE,
    changes: models('restFore', 40),
    stretches: [{ driver: { handWaveL: 1 }, frames: 9, delta: 0.1 }, { driver: { handWaveL: 0, handChestL: 1 }, frames: 2, delta: 0.25 }],
  },
  {
    name: 'her arms raised flat on slow frames',
    figure: BAKE,
    changes: ARMS.map(i => [['layers', i, 'armVariant', 'model'], null]),
    stretches: [{ driver: { handWaveL: 1 }, frames: 2, delta: 0.1 }, { driver: { handWaveL: 0, handWaveR: 1 }, frames: 1, delta: 0.25 }],
  },
  {
    // Her mouths give way to one another, her hair (two locks of her fringe, three behind) and breath go on, and an
    // earring swings or, the gap too long, hangs. A raised brow shows through her hair, and fades back.
    name: 'speaking and turning on slow frames',
    figure: TEST,
    changes: [
      [['layers', 0, 'phys'], 'hair'], [['layers', 0, 'strands'], [80, 150, 220].map(x => ({ x, rootY: 60, tipY: 296 }))],
      [['layers', 20, 'phys'], 'hair'], [['layers', 20, 'strands'], [100, 200].map(x => ({ x, rootY: 40, tipY: 112 }))],
      added('nose', { name: 'earring', role: 'earwear', group: 'head', side: 'L', x: 222, y: 150 }),
      added('nose', { name: 'Hairpin 2', role: 'unknown', group: 'head', x: 110, y: 60 }),
    ],
    stretches: [
      { driver: { headYaw: 0.6, jaw: 0.8, mouthWide: 0.8, hairWind: true, breathing: true, torsoBreath: true }, frames: 4, delta: 0.1, spinner: 1 },
      { driver: { headYaw: -0.4, headRoll: 0.4, mouthWide: 0, mouthRound: 0.9, browLift: 0.8 }, frames: 1, delta: 0.25, spinner: 1 },
      { driver: { headYaw: 0.5, jaw: 0.1, lidL: 0, lidR: 0, browLift: 0 }, frames: 2, delta: 0.25 },
    ],
  },
  {
    // Standing, her top a bow that swings as a piece: her weight and knees go every substep, the bow and which leg is
    // over the other once a frame (swung across and back within one, the other leg was freer on its way only).
    name: 'standing on slow frames, in a bow',
    figure: TEST,
    changes: [
      ...NINE,
      [['anchors', 'groundY'], 360],
      added('front-hair', { name: 'legwear-L', role: 'legwear', group: 'body', side: 'L', x: 140, y: 300, w: 60, h: 60 }),
      added('topwear', { name: 'legwear-R', role: 'legwear', group: 'body', side: 'R', x: 110, y: 300, w: 60, h: 60 }),
      [['layers', 1, 'piece'], 'topwear:sailor-bow'],
      [['pieces'], { version: 1, pieces: [{ id: 'topwear:sailor-bow', label: 'Sailor bow', kind: 'garment', source: 'ai-vision' }] }],
      [['partProfile'], { version: 1, source: 'ai-vision', parts: [{ name: 'bow', layer: 'topwear', separate: true, box: [28, 258, 272, 360], anchor: [150, 262], bone: 'chest', motion: 'flutter', material: 'satin', stiffness: 0.3, weight: 0.3 }] }],
    ],
    stretches: [
      { driver: { bodyLean: 0.9, headYaw: 0.3, hairWind: true }, frames: 4, delta: 0.25 },
      { driver: { bodyLean: -0.8 }, frames: 1, delta: 0.25 },
      { driver: { bodyLean: 0.2 }, frames: 1, delta: 0.25 },
    ],
  },
  {
    // Turned either way: the earring on her long ear, two pieces of it one below the other, stays before her face, and the
    // one on the other side does too, a cat's ear drawn in one layer with the plain ear it hangs from: the chain it touches
    // runs over her face.
    name: 'an earring on a long ear',
    figure: TEST,
    changes: [
      [['turnKeyforms'], KEYS],
      added('nose', { name: 'ears', role: 'ears', group: 'head', x: 24, y: 120, w: 70, h: 40 }),
      added('nose', { name: 'ears-2', role: 'ears', group: 'head', x: 190, y: 10, w: 90, h: 150 }),
      added('nose', { name: 'drop', role: 'earwear', group: 'head', x: 76, y: 150, w: 12, h: 40 }),
      added('nose', { name: 'drop-end', role: 'earwear', group: 'head', x: 78, y: 186, w: 8, h: 30 }),
      added('nose', { name: 'drop-2', role: 'earwear', group: 'head', x: 212, y: 150, w: 12, h: 90 }),
      added('nose', { name: 'chain', role: 'earwear', group: 'head', x: 100, y: 226, w: 114, h: 8 }),
    ],
    stretches: [{ driver: { headYaw: -1 }, frames: 40 }, { driver: { headYaw: 1 }, frames: 60 }],
  },
  {
    // An earring beside her face and the chain it touches, clear of it: behind it with her head turned that side away, still
    // as she comes nearly back, before it once she is, and still as she turns as little again.
    name: 'an earring beside her face',
    figure: TEST,
    changes: [
      [['turnKeyforms'], KEYS],
      added('nose', { name: 'drop', role: 'earwear', group: 'head', x: 212, y: 150, w: 12, h: 90 }),
      added('nose', { name: 'chain', role: 'earwear', group: 'head', x: 214, y: 226, w: 40, h: 8 }),
    ],
    stretches: [{ driver: { headYaw: 1 }, frames: 40 }, { driver: { headYaw: 0.05 }, frames: 90 }, { driver: { headYaw: 0 }, frames: 90 }, { driver: { headYaw: 0.05 }, frames: 90 }],
  },
  {
    // (Her irides' place in the atlas, two drawings apart, for a pin either side of her face: a layer each.)
    name: 'a pair of pins',
    figure: TEST,
    changes: [added('nose', { name: 'pins', role: 'headwear', group: 'head', x: 98, y: 70, w: 104, h: 40, atlas: { x: 0.671875, y: 0.78125, w: 0.203125, h: 0.078125 } })],
    stretches: [{ driver: { headYaw: 0.4 }, frames: 10 }],
  },
  {
    // Written in version 8, which carries the fields version 9 gives a meaning to.
    name: 'of version 8',
    figure: TEST,
    changes: [
      [['kind'], 'myriad-figure'], [['version'], 8], [['credits'], [{ name: 'Anime2.5DRig' }]], [['engine'], undefined], [['engineUrl'], undefined], [['license'], undefined], [['copyright'], undefined],
      [['layers', 1, 'piece'], 'topwear:coat'], [['layers', 1, 'pieces'], ['topwear:coat']], [['layers', 2, 'pieceRegions'], []],
    ],
    stretches: [{ driver: {}, frames: 1 }],
    keyed: true,
  },
  {
    // A piece that follows what it is worn on is played as mounted there.
    name: 'of version 9, with pieces',
    figure: TEST,
    changes: [
      ...NINE,
      added('nose', { name: 'choker', role: 'neckwear', group: 'body', x: 140, y: 240, piece: 'neckwear:choker' }),
      [['pieces'], { pieces: [{ id: 'neckwear:choker', class: 'neckwear', label: 'choker', host: 'neck', follow: 'host' }] }],
    ],
    stretches: [{ driver: { headYaw: 0.4 }, frames: 10 }],
    keyed: true,
  },
  {
    // The ribbon on its way under the fringe, there, and on its way back.
    name: 'of version 10, its layers changing places and cut to others',
    figure: TEST,
    changes: TEN,
    stretches: [{ driver: {}, frames: 1 }, { driver: { headYaw: 0.9 }, frames: 40 }, { driver: {}, frames: 60 }, { driver: { headYaw: 0 }, frames: 40 }],
    refusals: true,
  },
  {
    // A slow blink through the change for the shut line, then the same turned; shut in a smile, winking; her
    // mouth speaking every shape, front on, part turned and turned; a laugh, a maniac's face, crying; a small round and a
    // small wide mouth, and a maniac's face coming over shut lips that still have a shape.
    name: 'of version 10, with eyes and a mouth of her own',
    figure: TEST,
    changes: OWN,
    stretches: [
      { driver: {}, frames: 1 },
      { driver: { lidL: 0.24, lidR: 0.3 }, frames: 40 },
      { driver: { lidL: 0.17, lidR: 0.12 }, frames: 40 },
      { driver: { lidL: 0, lidR: 0, eyeSmile: 1 }, frames: 40 },
      { driver: { headYaw: 1, eyeSmile: 0 }, frames: 60 },
      { driver: { lidL: 0.3, lidR: 0.3, jaw: 0.7 }, frames: 40 },
      { driver: { headYaw: -1, lidL: 1, lidR: 1, mouthWide: 1, gazeX: -0.6 }, frames: 9 },
      { driver: { gazeX: 0 }, frames: 60 },
      { driver: { lidL: 0, headPitch: 0.6, eyeSmile: 0.7, mouthWide: 0, mouthRound: 1 }, frames: 60 },
      { driver: { headYaw: 0, headPitch: 0, headRoll: 0.4, lidL: 1, lipCurve: 0.8, jaw: 1, eyeSmile: 1, mouthRound: 0 }, frames: 60 },
      { driver: { headYaw: 0.5, eyeSmile: 0, lipCurve: 0, jaw: 0.35, mouthNarrow: 1 }, frames: 40 },
      { driver: { jaw: 0, maniac: 1 }, frames: 30 },
      { driver: { maniac: 0, eyeCry: 0.9, jaw: 0.3 }, frames: 40 },
      { driver: { eyeCry: 0, mouthNarrow: 0, mouthRound: 1, jaw: 0.15 }, frames: 40 },
      { driver: { mouthRound: 0, mouthWide: 1, jaw: 0.13 }, frames: 40 },
      { driver: { mouthWide: 0, mouthRound: 1, jaw: 0, maniac: 0.35 }, frames: 40 },
    ],
  },
]

const f32 = (...values: number[]) => ({ f32: btoa(String.fromCharCode(...new Uint8Array(new Float32Array(values).buffer))) })
const u16 = (...values: number[]) => ({ u16: btoa(String.fromCharCode(...new Uint8Array(new Uint16Array(values).buffer))) })
/** Texts a pose's JSON may be, written by hand or by someone else. */
const TEXTS: string[] = [
  '{"version":2}',
  '{"version":1}',
  '{"version":2.0,"time":1e21,"x":[1e-7,123456789012345680000,0.1,-5e-324,1.7976931348623157e308,100,-0.000001]}',
  '{"version":3}', '{"version":"2"}', '{"version":null}', '{"version":[1,[2]]}', '{"version":{"a":1}}', '{"version":true}', '{"version":0.5}', '{"figure":"x"}', '[]', '7', '"x"',
  'null', '', '{', '{"version":2,}',
  '{"version":{"number":"2"}}',
  '{"version":2,"n":[{"number":"-0"},{"number":"Infinity"},{"number":"-Infinity"},{"number":"NaN"},{"number":""},{"number":" 12 "},{"number":"0x1F"},{"number":"0b101"},{"number":"0o17"},{"number":"1e3"},{"number":"inf"},{"number":"nan"},{"number":"1_0"},{"number":".5"},{"number":"5."},{"number":"+3"},{"number":"0x"},{"number":"infinity"},{"number":5},{"number":"1","more":2}]}',
  '{"version":2,"a":{"f32":"AACAPw=="},"b":{"f32":"AACAPw"},"c":{"f32":" AACA\\nPw== "},"d":{"f32":""},"e":{"u16":"AQACAA=="},"f":{"f32":3},"g":{"f32":"AACAPw==","u16":"AQA="},"h":{"u16":""}}',
  '{"version":2,"a":{"f32":"AACA"}}', '{"version":2,"a":{"f32":"A"}}', '{"version":2,"a":{"f32":"####"}}', '{"version":2,"a":{"u16":"AA=="}}', '{"version":2,"a":{"f32":"AACAPw="}}', '{"version":2,"a":{"f32":"AACAPx=="}}',
  '{"version":2,"text":"a\\"b\\\\c\\u0001\\n\\u2028é😀","é":1,"b":2,"a":3}',
  '{"version":2,"frame":{"bodyRotationSine":-0.0}}',
  '{"version":1,"driver":{"angleX":0.5,"idle":true,"rand":false,"blink":true,"mouse":false,"talk":true,"brow":1,"soft":2}}',
  '{"version":1,"driver":{"idle":false,"breathing":false}}', '{"version":1,"driver":{"angleX":1,"headYaw":2,"idle":3}}', '{"version":1,"driver":{"hairWind":false,"idle":true}}',
  // (One field under both its names: the later in the text; said twice, it stays where it first was.)
  '{"version":1,"driver":{"headYaw":2,"angleX":1,"talk":true,"talking":false,"mouse":true}}', '{"version":1,"driver":{"headYaw":1,"angleX":2,"headYaw":3}}',
  '{"driver":{"angleX":1,"headYaw":2},"version":{"number":"1"},"driver":{"headYaw":2,"z":{"b":1,"a":[2]},"\\u0061ngleX":1}}', '{"version":1,"driver":{"torsoBreath":false,"idle":true}}',
  '{"version":1,"driver":null}',
  '{"version":2,"driver":{"angleX":0.5}}',
]

const layer = (opacity: unknown, ...vertices: number[]) => ({ opacity, vertices: f32(...vertices) })
/** Two poses with something of every kind a blend tells apart, and how far between. */
const BETWEEN: Array<[unknown, unknown]> = [
  [
    { version: 2, figure: 'a', time: 1, yes: true, text: 'x', none: null, some: 1, list: [0, 10], lists: [1, 2], only: 1, f: f32(0, 1, 2), g: f32(1, 2), u: u16(1, 2), e: { number: 'Infinity' }, same: { number: '-0' }, tiny: 0.1, layers: [layer(1, 0, 0), layer(0, 5, 5), layer(0.004, 1, 1), layer(0.5, 2, 2), layer(null, 3, 3)], arms: [{ side: 'L', now: { gesture: 'wave', twist: 1, held: null }, leaving: null }, { side: 'R', now: { gesture: 'chin', twist: null, held: { near: 0 } }, leaving: { gesture: 'wave', twist: 2 } }] },
    { version: 2, figure: 'a', time: 2, yes: false, text: 'y', none: 4, some: null, list: [10, 20], lists: [1, 2, 3], other: 2, f: f32(1, -1, 2.5), g: f32(1, 2, 3), u: u16(3, 4), e: 5, same: 0, tiny: 0.7, layers: [layer(0.5, 1, 3), layer(1, 7, 7), layer(0.0039, 3, 3), layer(0.9, Number.NaN, 4), layer(1, 9, 9)], arms: [{ side: 'L', now: { gesture: 'wave', twist: 3, held: { near: 1 } }, leaving: null }, { side: 'R', now: { gesture: 'wave', twist: 2, held: null }, leaving: { gesture: 'wave', twist: 4 } }] },
  ],
  [{ version: 2, figure: 'a', time: 1 }, { version: 2, figure: 'b', time: 2 }],
  [{ version: 2, time: 1 }, { version: 2, time: 2 }],
]
const SHARES = [-1, 0, 0.25, 0.49, 0.5, 0.75, 1, 2, Number.NaN]

/** Numbers as JSON.stringify writes them, the powers of two among them: where their neighbours lie twice as near on one side. */
function numbers(): string[] {
  const powers = Array.from({ length: 2098 }, (_, i) => 2 ** (i - 1074)).filter((_, i) => i % 13 === 0 || Math.abs(i - 1074) < 80)
  const floats = Array.from({ length: 64 }, (_, i) => Math.fround(Math.sin(i + 1) * 10 ** (i % 12 - 8)))
  return [...powers, ...floats].map(n => JSON.stringify(n))
}

/** FNV-1a over a text's code points: what is too long to keep is told by it. */
function digest(text: string): string {
  let hash = 0x811C9DC5
  for (const char of text) hash = Math.imul(hash ^ char.codePointAt(0)!, 0x01000193) >>> 0
  return `${text.length}-${hash.toString(16)}`
}

async function main(): Promise<void> {
  const root = new URL('../../', import.meta.url)
  const script = (await build({ entryPoints: [new URL('pose-oracle.page.ts', import.meta.url).pathname], bundle: true, format: 'iife', globalName: 'PoseOracle', platform: 'browser', target: 'es2022', write: false, logLevel: 'warning' })).outputFiles[0]!.text
  const browser = await chromium.launch({ headless: true, args: ['--enable-unsafe-swiftshader'] })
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
    const cases: Array<Omit<Case, 'refusals' | 'keyed'> & { key: string, poses: string[], refusals: Refusal[] }> = []
    for (const { name, figure, changes, stretches, refusals = false, keyed = false } of CASES) {
      const playback = put(JSON.parse(readFileSync(new URL(`${figure}/manifest.json`, root), 'utf8')).anime25dPlayback, changes)
      const played = await page.evaluate(`PoseOracle.run(${JSON.stringify({ playback, atlas: `/${figure}/atlas.png`, stretches, refusals })})`) as { poses: string[], refusals: Refusal[] }
      cases.push({ name, figure, changes: changes.map(([path, value]) => value === undefined ? [path] as unknown as Put : [path, value]), stretches, key: JSON.parse(played.poses[0]!).figure as string, refusals: played.refusals, poses: keyed ? [] : played.poses })
    }
    const read = await page.evaluate(`PoseOracle.read(${JSON.stringify(TEXTS)})`) as unknown[]
    const blended = async (asked: Array<{ a: string, b: string, share: number }>): Promise<string[]> =>
      await page.evaluate(`PoseOracle.blend([${asked.map(({ a, b, share }) => `{ a: ${JSON.stringify(a)}, b: ${JSON.stringify(b)}, share: ${share} }`).join()}])`) as string[]
    const small = BETWEEN.flatMap(([a, b]) => SHARES.map(share => ({ a: JSON.stringify(a), b: JSON.stringify(b), share })))
    const smallOut = await blended(small)
    const whole = cases.flatMap(({ poses }, of) => poses.slice(1).flatMap((_, i) => [0.3, 0.5, 0.8].map(share => ({ case: of, from: i, share }))))
    const wholeOut = await blended(whole.map(({ case: of, from, share }) => ({ a: cases[of]!.poses[from]!, b: cases[of]!.poses[from + 1]!, share })))
    process.stdout.write(`${JSON.stringify({
      about: 'rust/scripts/pose-oracle.ts: the TypeScript player\'s poses. `cases`: FigurePlayer on `figure`, its playback with each of `changes` ([path, value]; no value takes it out; a path ending in -1 adds a layer, a copy of `copy` with the rest) made to it, held still but as `stretches` ask, each for its `frames` of `delta` seconds (a sixtieth), and the pose at the end of each (`poses`, its JSON with every object\'s keys in order), and whose they are (`key`); `refusals`: whether renderPose takes the last one, `change`d at `path`. `read`: what poseFromJSON makes of each text, written again, or the version it refuses. `blends`: blendPoses of `a` and `b`, `share` of the way. `wholeBlends`: of a case\'s pose `from` and the next, told by its length and FNV-1a. `numbers`: numbers as JSON.stringify writes them.',
      cases,
      read: TEXTS.map((text, i) => ({ given: text, ...read[i] as object })),
      blends: small.map((asked, i) => ({ ...asked, share: Number.isNaN(asked.share) ? 'NaN' : asked.share, out: smallOut[i] })),
      wholeBlends: whole.map((asked, i) => ({ ...asked, out: digest(wholeOut[i]!) })),
      numbers: numbers(),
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
