// Packages that read otherwise than an import writes them: the test figure (src/fixtures/test-figure/) dressed and stood
// up (`dressed`), then changed one way at a time (`VARIANTS`): a chest turned off, as a man's is, a layer missing, a
// profile off, a field left to its default, a field of another kind. The players were compared on imported packages
// alone, which all have the same fields filled in, and each read what those leave out its own way.
//
//   pnpm variants write <out dir> [name …]
//   pnpm variants run <out dir> [--slot <wrapper>] [--ports <two or all of ts,rs,sw>] [name …]
//
// `write` writes each as a package directory. `run` writes them, has scripts/parity.ts draw each in the three players
// (`CASES`; build the Rust render first, as there), and lists every frame two of them draw differently: more than
// `OVER` pixels apart, or a pixel by more than `FAR`/255; it exits non-zero when there is one. Frames and reports are
// left in <out dir>/<name>/out/. rust/scripts/variant-oracle.ts has the TypeScript player's vertices of the same packages for
// the two native players' tests.
//
// A few change nothing she is drawn by (`body-keys`: a standing figure turns by her bones, not by her body's keys): those
// hold the native players to leaving her alone.

import type { Picture } from './parity'
import { spawnSync } from 'node:child_process'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import process from 'node:process'
import { fileURLToPath } from 'node:url'
import { finerHead, finerPendant } from './finerHead'
import { readPng, writePng } from './parity'

type Json = any
/** A layer by name. */
function at(p: Json, name: string): Json {
  const found = p.layers.find((layer: Json) => layer.name === name)
  if (!found) throw new Error(`no layer ${name}`)
  return found
}
function without(p: Json, keep: (layer: Json) => boolean): void { p.layers = p.layers.filter(keep) }
const numbered = (p: Json): void => p.layers.forEach((layer: Json, z: number) => { layer.z = z })

const REPO = fileURLToPath(new URL('..', import.meta.url))
const FIGURE = join(REPO, 'src/fixtures/test-figure')

/**
 * The test figure on a taller canvas, standing, with what it has not: a skirt, legs, shoes, sleeves, a pair of clips in
 * one layer, a bow, earrings, a choker, a comic pair of eyes, hair that swings, a skeleton and parts that sway. Each is
 * drawn with pixels it has.
 */
export function dressed(): Json {
  const p = JSON.parse(readFileSync(join(FIGURE, 'manifest.json'), 'utf8')).anime25dPlayback
  const of = (name: string): Json => at(p, name).atlas
  const layer = (name: string, role: string, group: string, [x, y, w, h]: number[], atlas: Json, depth: number, side: string | null = null, fade: string | null = null): Json =>
    ({ name, role, depth, group, phys: null, fade, side, x, y, w, h, atlas, strands: [], z: 0 })
  const [left, right] = [of('eyelash-L'), of('eyelash-R')]
  const clips = { x: left.x, y: left.y, w: right.x + right.w - left.x, h: left.h }
  const strands = (from: number, by: number, count: number, rootY: number, tipY: number): Json =>
    Array.from({ length: count }, (_, i) => ({ x: from + by * (i + 1), rootY, tipY }))
  Object.assign(at(p, 'front-hair'), { phys: 'hair', strands: strands(60, 30, 5, 30, 110) })
  Object.assign(at(p, 'back-hair'), { phys: 'hair', strands: strands(54, 38, 4, 60, 300) })
  at(p, 'topwear').h = 130
  const under = [
    layer('legwear-L', 'legwear', 'body', [90, 360, 46, 250], of('neck'), 0.9, 'L'),
    layer('legwear-R', 'legwear', 'body', [160, 360, 46, 250], of('neck'), 0.9, 'R'),
    layer('footwear-L', 'footwear', 'body', [86, 600, 54, 60], of('neck'), 0.9, 'L'),
    layer('footwear-R', 'footwear', 'body', [156, 600, 54, 60], of('neck'), 0.9, 'R'),
    layer('bottomwear', 'bottomwear', 'body', [60, 330, 180, 140], of('topwear'), 0.9),
  ]
  const over = [
    layer('headwear', 'headwear', 'head', [100, 40, 100, 40], clips, 1.3),
    layer('headwear-bow', 'headwear', 'head', [180, 30, 40, 30], of('mouth-open'), 1.3),
    layer('earwear-L', 'earwear', 'head', [72, 150, 12, 40], of('mouth-round'), 1, 'L'),
    layer('earwear-R', 'earwear', 'head', [216, 150, 12, 40], of('mouth-round'), 1, 'R'),
    layer('neckwear', 'neckwear', 'body', [130, 262, 40, 24], of('mouth-wide'), 1),
    layer('handwear-L', 'handwear', 'body', [20, 290, 40, 180], of('neck'), 1, 'L'),
    layer('handwear-R', 'handwear', 'body', [240, 290, 40, 180], of('neck'), 1, 'R'),
    ...['L', 'R'].flatMap((side, i) => [
      layer(`eye-silly-white-${side}`, 'eye-silly-white', 'head', [94 + 64 * i, 120, 48, 40], of('neck'), 1.1, side, 'eyeSilly'),
      layer(`iris-silly-${side}`, 'iris-silly', 'head', [94 + 64 * i, 120, 48, 40], of(`irides-${side}`), 1.1, side, 'eyeSilly'),
    ]),
  ]
  p.layers.splice(p.layers.indexOf(at(p, 'topwear')), 0, ...under)
  p.layers.splice(p.layers.indexOf(at(p, 'front-hair')) + 1, 0, ...over)
  numbered(p)
  p.pixelCanvas = { width: 300, height: 680 }
  Object.assign(p.anchors, { groundY: 660, bodyPivot: { x: 150, y: 380 } })
  const joints: Record<string, [number, number]> = {
    nose: [150, 160], eyeL: [118, 141], eyeR: [182, 141], earL: [78, 150], earR: [222, 150],
    shoulderL: [80, 290], shoulderR: [220, 290], elbowL: [50, 370], elbowR: [250, 370], wristL: [40, 450], wristR: [260, 450],
    hipL: [113, 375], hipR: [183, 375], kneeL: [113, 490], kneeR: [183, 490], ankleL: [113, 600], ankleR: [183, 600],
  }
  p.anchors.skeleton = { model: 'm', joints: Object.fromEntries(Object.entries(joints).map(([name, [x, y]]) => [name, { x, y, score: 0.9 }])) }
  p.partProfile = {
    version: 1,
    source: 'ai-vision',
    parts: [
      { name: 'bow', layer: 'topwear', separate: false, box: [110, 260, 190, 300], anchor: [150, 262], bone: 'chest', motion: 'flutter', material: 'satin', stiffness: 0.3, weight: 0.3 },
      { name: 'charm', layer: 'neckwear', separate: true, box: [130, 262, 170, 286], anchor: [150, 262], bone: 'neck', motion: 'dangle', material: 'metal', stiffness: 0.3, weight: 0.6 },
      { name: 'skirt', layer: 'bottomwear', separate: true, box: [60, 330, 240, 470], anchor: [150, 335], bone: 'hips', motion: 'sway', material: 'cotton', stiffness: 0.5, weight: 0.4 },
    ],
  }
  return p
}

/** She does not stand: a bust cut at the canvas. */
function bust(p: Json): void {
  delete p.anchors.groundY
  delete p.anchors.skeleton
}

/** A site's chest for a man, whose is not to move: off, at the place a woman's would have been looked for (Myriad's `apply_male_policy`). */
function man(p: Json): void {
  Object.assign(p.chestProfile, { enabled: false, source: 'gender-policy', visibleScale: 0, motionScale: 0, frequencyScale: 1, supportScale: 1, garmentMotionScale: 0, confidence: 1 })
}

/** A lattice over `box` that moves its middle by (`dx`, `dy`), less to its sides and toward its top. */
function lattice([x0, y0, x1, y1]: number[], dx: number, dy: number, multiply?: number[]): Json {
  const back: number[] = []
  for (let row = 0; row < 3; row++) { for (let column = 0; column < 3; column++) back.push(dx * (1 - Math.abs(column - 1) * 0.4), dy * row / 2)
}
  return { box: [x0, y0, x1, y1], grid: 3, back, ...(multiply ? { multiply } : {}) }
}
function keyed(boxes: Record<string, number[]>, dx: number, nod: boolean, multiply?: number[]): Json {
  return Object.fromEntries(Object.entries(boxes).map(([family, box]) => [family, {
  plus: lattice(box, -dx, 2, multiply),
  minus: lattice(box, dx, 2),
  ...(nod ? { up: lattice(box, 0, 6), down: lattice(box, 0, -6) } : {}),
}]))
}
const HEAD = { 'face': [74, 35, 226, 237], 'front-hair': [60, 26, 240, 116], 'back-hair': [54, 28, 246, 302], 'eye:L': [90, 110, 146, 165], 'eye:R': [154, 110, 210, 165], 'nose': [144, 165, 156, 175], 'mouth': [128, 180, 172, 206] }
/** Keys of her sleeves, a leg and her shoes, for one that has no others. */
const LIMBS = { 'arm:L': [20, 290, 60, 470], 'arm:R': [240, 290, 280, 470], 'legwear:L': [90, 360, 136, 610], 'footwear': [86, 600, 210, 660] }
const BODY = { topwear: [28, 258, 272, 388], neck: [124, 210, 176, 286], bottomwear: [60, 330, 240, 470] }
/** Turn keys of her head; `nod`, with the nods' too. */
function headKeys(p: Json, nod = true): void { p.turnKeyforms = keyed(HEAD, 12, nod) }
function bodyKeys(p: Json, boxes: Record<string, number[]> = BODY): void { p.bodyTurnKeyforms = keyed(boxes, 8, false) }

/** A collar, its back behind her neck and its front over her top. */
function collar(p: Json): void {
  const half = (side: string, depth: number) => ({ ...at(p, 'neckwear'), name: `collar-${side}`, role: `collar-${side}`, x: 110, y: side === 'front' ? 255 : 245, w: 80, h: 40, depth })
  const top = p.layers.indexOf(at(p, 'topwear'))
  p.layers.splice(top + 2, 0, half('front', 1))
  p.layers.splice(top, 0, half('back', 0.9))
  numbered(p)
}

/** Two parts of her body of no role the player knows, carried whole: a pin over her neck above its foot, a sash below it. */
function wholeOnBody(p: Json): void {
  const part = (name: string, [x, y, w, h]: number[]) => ({ ...at(p, 'neckwear'), name, role: 'skin', mount: undefined, x, y, w, h, depth: 1 })
  p.layers.splice(p.layers.indexOf(at(p, 'topwear')) + 1, 0, part('skin:sash', [84, 300, 132, 44]))
  p.layers.splice(p.layers.indexOf(at(p, 'neck')) + 1, 0, part('skin:collar-pin', [128, 226, 44, 26]))
  numbered(p)
}

/** Version 9's pieces given chains: two strands, a bend, one straight link, one joint on another; a pair's, and what stands with her leg. */
function chained(p: Json): void {
  VARIANTS.pieces!(p)
  const part = (layer: string, name: string, chains: number[][][], rest: Json = {}) => {
    const { x, y, w, h } = at(p, layer)
    p.partProfile.parts = p.partProfile.parts.filter((own: Json) => own.layer !== layer || !own.separate)
    p.partProfile.parts.push({ name, layer, separate: true, box: [x, y, x + w, y + h], anchor: chains[0]![0], bone: 'chest', motion: 'flutter', material: 'ribbon', stiffness: 0.3, weight: 0.3, chains: chains.map(joints => ({ joints })), ...rest })
  }
  p.layers.splice(p.layers.indexOf(at(p, 'footwear-R')) + 1, 0, { ...at(p, 'neckwear'), name: 'objects:lace', role: 'objects', piece: 'objects:lace', x: 100, y: 560, w: 30, h: 50 })
  p.pieces.pieces.push({ id: 'objects:lace', label: 'lace', kind: 'accessory', source: 'ai-vision' })
  // (What is worn on what swings goes as it has swung: a pin on the bow's tail and one behind it, a charm on her skirt.)
  const bow = at(p, 'headwear-bow')
  bow.name = 'headwear:bow'
  const pin = (name: string, x: number) => ({ ...bow, name, piece: undefined, mount: 'headwear:bow', x, y: 48, w: 10, h: 10 })
  p.layers.splice(p.layers.indexOf(bow), 1, pin('pin-behind-bow', 182), bow, pin('pin-on-bow', 210))
  p.layers.splice(p.layers.indexOf(at(p, 'bottomwear')) + 1, 0, { ...at(p, 'neckwear'), name: 'charm-on-skirt', role: 'objects', piece: undefined, mount: 'bottomwear', x: 76, y: 430, w: 16, h: 20 })
  numbered(p)
  part('headwear', 'clips', [[[110, 45], [108, 60], [112, 78]], [[190, 45], [196, 62], [190, 78]]], { bone: 'head' })
  part('headwear:bow', 'bow', [[[200, 34], [190, 44], [184, 58]], [[200, 34], [211, 42], [216, 58]], [[200, 36], [214, 36]]], { bone: 'head' })
  part('earwear-L', 'drop', [[[78, 152], [78, 188]]], { bone: 'head', motion: 'dangle', material: 'metal' })
  part('earwear-R', 'drop', [[[222, 152], [222, 165], [222, 165], [219, 188]]], { bone: 'head', motion: 'rigid', material: 'metal' })
  part('neckwear', 'tassel', [[[150, 263], [152, 270], [146, 284]]], { bone: 'neck', motion: 'dangle', material: 'silk' })
  part('topwear-2', 'ribbon', [[[90, 262], [80, 300], [70, 340], [76, 386]], [[210.5, 262.25], [220, 300], [232, 380]]], { material: 'satin' })
  part('bottomwear', 'skirt', [[[90, 335], [78, 400], [66, 466]], [[150, 335], [150, 466]], [[210, 335], [222, 400], [234, 466]]], { bone: 'hips', motion: 'sway', material: 'cotton' })
  part('objects:lace', 'lace', [[[115, 562], [108, 585], [104, 608]]], { bone: 'ankleL' })
}

export const VARIANTS: Record<string, (p: Json) => void> = {
  'as-dressed': () => {},
  'bust': bust,
  // Her chest.
  'chest-off': p => { p.chestProfile.enabled = false },
  'chest-off-bust': (p) => { p.chestProfile.enabled = false; bust(p) },
  'man': man,
  'man-bust': (p) => { man(p); bust(p) },
  'man-no-parts': (p) => { man(p); delete p.partProfile },
  'man-no-torso': (p) => { man(p); p.shellProfile.torso.enabled = false },
  'chest-seen': p => Object.assign(p.chestProfile, { source: 'ai-vision', confidence: 0.9, visibleScale: 1 }),
  // Her bones and parts.
  'no-skeleton': (p) => { delete p.anchors.skeleton },
  'part-of-a-skeleton': (p) => { for (const joint of ['shoulderL', 'kneeR', 'ankleL', 'hipR']) delete p.anchors.skeleton.joints[joint] },
  'floating': (p) => { p.figureStance = 'float' },
  'no-parts': (p) => { delete p.partProfile },
  // Profiles off, and their options.
  'shell-off': (p) => { p.shellProfile.enabled = false },
  'shell-off-bust': (p) => { p.shellProfile.enabled = false; bust(p) },
  'shell-unblended': (p) => { p.shellProfile.blend = 0 },
  'shell-unblended-bust': (p) => { p.shellProfile.blend = 0; bust(p) },
  'shell-nearly-blended': (p) => { p.shellProfile.blend = 0.8 },
  'face-profile-off': (p) => { p.shellProfile.faceProfile.enabled = false },
  'hairline-loose': (p) => { p.shellProfile.hair.hairlinePin.enabled = false },
  'hairline-rectangle': (p) => { p.shellProfile.hair.hairlinePin.mode = 'rectangle' },
  'crown-round': (p) => { p.shellProfile.hair.crownRound = 0.7 },
  'torso-off': (p) => { p.shellProfile.torso.enabled = false },
  'torso-unblended': (p) => { p.shellProfile.torso.blend = 0 },
  'torso-options': p => Object.assign(p.shellProfile.torso, { yawFollowScale: 0.4, neckDepth: 0.3 }),
  'mouth-by-bounds': (p) => { p.mouthProfile.source = 'bounds-fallback' },
  'corrections': (p) => {
    p.shellProfile.poseCorrections = [
      { surface: 'head', at: { angleX: 0.8, angleY: -0.6 }, patches: [{ x: 0, y: 0, radiusX: 0.6, radiusY: 0.4, dx: 0.05, dy: -0.04 }] },
      { surface: 'front-hair', at: { angleX: 0.9, angleY: 0.5 }, patches: [{ x: 0, y: -0.5, radiusX: 0.6, radiusY: 0.4, dx: 0.08, dy: 0 }] },
    ]
  },
  // Turn keys.
  'head-keys': p => headKeys(p),
  'head-keys-no-nod': p => headKeys(p, false),
  // (What sways on a layer carried whole does not.)
  'shell-off-face-sways': (p) => {
    p.shellProfile.enabled = false
    p.partProfile.parts.push({ ...p.partProfile.parts.find((part: Json) => part.name === 'bow'), name: 'mark', layer: 'face', box: [74, 120, 226, 237], anchor: [150, 130] })
  },
  'head-keys-shell-off': (p) => { headKeys(p); p.shellProfile.enabled = false },
  'head-keys-shell-unblended': (p) => { headKeys(p); p.shellProfile.blend = 0 },
  'head-keys-no-eyes': (p) => { headKeys(p); delete p.anchors.eyeL; delete p.anchors.eyeR },
  'both-keys': (p) => { headKeys(p); bodyKeys(p) },
  'body-keys': p => bodyKeys(p, { ...BODY, legwear: [90, 360, 206, 610] }),
  'body-keys-shell-off': (p) => { bodyKeys(p); p.shellProfile.enabled = false },
  'body-keys-bust': (p) => { bodyKeys(p, { ...BODY, ...LIMBS }); bust(p) },
  'body-keys-bust-torso-off': (p) => { bodyKeys(p); bust(p); p.shellProfile.torso.enabled = false },
  'body-keys-bust-shell-off': (p) => { bodyKeys(p, { ...BODY, legwear: [90, 360, 206, 610] }); bust(p); p.shellProfile.enabled = false },
  'both-keys-bust': (p) => { headKeys(p); bodyKeys(p, { ...BODY, ...LIMBS }); bust(p) },
  'body-keys-bust-collar': (p) => { bodyKeys(p); collar(p); bust(p) },
  // (An ornament of her top's, beside it.)
  'body-keys-bust-ornament-beside': (p) => { bodyKeys(p, { ...BODY, ...LIMBS }); bust(p); Object.assign(at(p, 'neckwear'), { mount: 'torso', x: 276, y: 320, w: 20, h: 20 }) },
  'body-keys-torso-off': (p) => { bodyKeys(p); p.shellProfile.torso.enabled = false },
  // Layers.
  'no-back-hair': p => without(p, l => l.name !== 'back-hair'),
  'no-neck': p => without(p, l => l.name !== 'neck'),
  'no-top': p => without(p, l => l.name !== 'topwear'),
  'no-mouth': p => without(p, l => !l.role.startsWith('mouth')),
  'no-sleeves': p => without(p, l => l.role !== 'handwear'),
  'one-leg': p => without(p, l => !['legwear-R', 'footwear-R'].includes(l.name)),
  'collar': collar,
  'no-closed-mouth': p => without(p, l => l.name !== 'mouth-close'),
  'no-wide-mouth': p => without(p, l => !['mouth-wide', 'mouth-open'].includes(l.name)),
  // (Shaped, as any other, by where her mouth is: her package alone says.)
  'comic-mouth-alone': (p) => {
    const comic = { ...at(p, 'mouth-wide'), name: 'mouth-silly', role: 'mouth-silly', fade: 'mouthSilly' }
    p.layers.splice(p.layers.indexOf(at(p, 'mouth-wide')), 0, comic)
    without(p, l => l.name === 'mouth-silly' || !l.role.startsWith('mouth'))
    numbered(p)
  },
  'no-mouth-place': p => Object.assign(p.anchors.mouth, { x0: 150, x1: 150, y0: 193, y1: 193 }),
  'no-face': p => without(p, l => l.name !== 'face'),
  'no-face-bust': (p) => { without(p, l => l.name !== 'face'); bust(p) },
  // Her eyes' places, and what is on neither side of her.
  'no-left-eye': (p) => { delete p.anchors.eyeL },
  'no-right-eye': (p) => { delete p.anchors.eyeR },
  'no-eyes': (p) => { delete p.anchors.eyeL; delete p.anchors.eyeR },
  'brows-of-no-side': (p) => { at(p, 'eyebrow-L').side = null; at(p, 'eyebrow-R').side = null },
  'legs-of-no-side': (p) => { for (const name of ['legwear-L', 'legwear-R', 'footwear-L', 'footwear-R']) at(p, name).side = null },
  // Places no import measures.
  'neck-above-her': (p) => { p.anchors.neckTop = -60; p.anchors.neckBottom = -20 },
  'cut-above-her': (p) => { bust(p); p.anchors.bodyPivot.y = -30 },
  'cut-beside-her': (p) => { bust(p); p.anchors.bodyPivot.x = -40 },
  // Fields left to their defaults, or of another kind.
  'no-z': (p) => { for (const layer of p.layers) delete layer.z },
  'neckwear-fades': (p) => { at(p, 'neckwear').fade = 'eyeSilly' },
  'neckwear-fades-bust': (p) => { at(p, 'neckwear').fade = 'eyeSilly'; bust(p) },
  'neckwear-sways': (p) => { Object.assign(at(p, 'neckwear'), { phys: 'hair', strands: [] }) },
  'neckwear-sways-bust': (p) => { Object.assign(at(p, 'neckwear'), { phys: 'hair', strands: [] }); bust(p) },
  'capital-roles': (p) => { at(p, 'neck').role = 'Neck'; at(p, 'front-hair').role = 'Front_Hair' },
  'sides-left-out': (p) => { for (const layer of p.layers) { if (['irides', 'eyewhite', 'earwear', 'handwear'].includes(layer.role)) layer.side = null
} },
  'no-strands': (p) => { at(p, 'front-hair').strands = []; at(p, 'back-hair').strands = [] },
  'one-strand': (p) => { at(p, 'front-hair').strands.length = 1; at(p, 'back-hair').strands.length = 1 },
  'synthetic': (p) => { for (const name of ['neck', 'topwear', 'handwear-L', 'back-hair']) at(p, name).synthetic = true },
  'other-depths': p => p.layers.forEach((layer: Json, k: number) => { layer.depth = (k * 7 % 13) / 4 }),
  'other-groups': (p) => { at(p, 'handwear-L').group = 'head'; at(p, 'headwear-bow').group = 'body'; at(p, 'neckwear').group = 'head' },
  'unknown-roles': (p) => { for (const name of ['nose', 'headwear-bow', 'front-hair']) at(p, name).role = 'whatever' },
  'names-twice': (p) => { at(p, 'legwear-R').name = 'legwear-L'; at(p, 'handwear-R').name = 'handwear-L' },
  'off-the-canvas': (p) => { at(p, 'handwear-L').x = -60; at(p, 'back-hair').y = -40 },
  'between-pixels': p => p.layers.forEach((layer: Json) => Object.assign(layer, { x: layer.x + 0.37, y: layer.y + 0.61, w: layer.w * 1.013, h: layer.h * 0.987 })),
  // Carried whole on her body: a part of no role the player knows, one above her neck's foot (all of the head's roll
  // there) and one below it (a share of it), and what is held on such a layer alone (a charm on a sash, glasses on a
  // face with no shell).
  'whole-up-high': p => wholeOnBody(p),
  'whole-up-high-bust': (p) => { wholeOnBody(p); bust(p) },
  'held-on-whole': (p) => {
    wholeOnBody(p)
    const charm = { ...at(p, 'neckwear'), name: 'charm-on-sash', mount: 'skin:sash', x: 132, y: 318, w: 18, h: 18 }
    p.layers.splice(p.layers.indexOf(at(p, 'neckwear')) + 1, 0, charm)
    numbered(p)
  },
  'held-on-whole-bust': (p) => { VARIANTS['held-on-whole']!(p); bust(p) },
  'shell-off-glasses': (p) => {
    p.shellProfile.enabled = false
    const glasses = { ...at(p, 'headwear'), name: 'eyewear', role: 'eyewear', x: 92, y: 116, w: 116, h: 48, depth: 1.16 }
    p.layers.splice(p.layers.indexOf(at(p, 'headwear')), 0, glasses)
    numbered(p)
  },
  // (What is worn on what swings by itself: a pin behind her earring and one on it go as it has swung.)
  'worn-on-earring': (p) => {
    const drop = at(p, 'earwear-L')
    drop.name = 'earwear:drop'
    const pin = (name: string, x: number, y: number) => ({ ...drop, name, role: 'objects', side: undefined, mount: 'earwear:drop', x, y, w: 8, h: 8 })
    p.layers.splice(p.layers.indexOf(drop), 1, pin('pin-behind-drop', 70, 178), drop, pin('pin-on-drop', 80, 170))
    numbered(p)
  },
  'mounts': (p) => { at(p, 'headwear-bow').mount = 'back-hair'; at(p, 'neckwear').mount = 'face'; at(p, 'earwear-L').mount = 'nosuch'; at(p, 'nose').mount = 'torso' },
  // (Two ornaments: one that says it is worn on her back hair, and so takes no key; and a pin that is on it by where it
  // lies, turning by a key of its own once her back hair's, which turns the hair under it, is taken off.)
  'head-keys-back-hair-ornaments': (p) => {
    headKeys(p)
    p.turnKeyforms.headwear = keyed({ headwear: HEAD['back-hair'] }, 9, true).headwear
    for (const [way, by] of [['plus', 10], ['minus', -10]] as const) {
      const back = p.turnKeyforms['back-hair'][way].back
      for (let point = 0; point < 9; point++) back[point * 2 + 1] += by * (point % 3 - 1)
    }
    p.layers.splice(p.layers.indexOf(at(p, 'headwear-bow')) + 1, 0, { ...at(p, 'headwear-bow'), name: 'headwear-pin', x: 204, y: 190, w: 36, h: 44 })
    at(p, 'headwear-bow').mount = 'back-hair'
    numbered(p)
  },
  // (Bumps along her jaw from one point of the face's key to the next, evened where the key is bound; the mouth, with no
  // key, takes the face's, and the nose, keyed across alone, its nod.)
  'head-keys-bumped-jaw': (p) => {
    headKeys(p)
    const grid = 17
    for (const lattice of Object.values<Json>(p.turnKeyforms.face)) {
      const coarse: number[] = lattice.back
      lattice.back = Array.from({ length: grid * grid }, (_, n) => {
        const [i, j] = [n % grid, Math.floor(n / grid)]
        const near = (Math.round((j / (grid - 1)) * 2) * 3 + Math.round((i / (grid - 1)) * 2)) * 2
        const bump = j > grid / 2 ? (((i * 5 + j * 3) % 7) - 3) * 0.8 : 0
        return [coarse[near]! * 0.2 + bump * 0.5, coarse[near + 1]! * 0.2 + bump]
      }).flat()
      lattice.grid = grid
    }
    delete p.turnKeyforms.mouth
    delete p.turnKeyforms.nose.up
    delete p.turnKeyforms.nose.down
  },
  // Version 9 and its pieces.
  'pieces': (p) => {
    for (const key of ['engine', 'engineUrl', 'license', 'copyright']) delete p[key]
    const piece = (id: string, rest: Json = {}) => ({ id, label: id, kind: 'accessory', source: 'ai-vision', ...rest })
    Object.assign(p, {
      kind: 'myriad-figure',
      version: 9,
      credits: [{ name: 'x' }],
      pieces: { version: 1, pieces: [
        piece('headwear:bow', { host: 'front-hair', follow: 'host' }),
        piece('neckwear:charm', { host: 'torso', follow: 'host' }),
        piece('earwear:drop@l', { side: 'L', host: 'ears@l', follow: 'own' }),
        piece('topwear:coat', { kind: 'garment' }),
        piece('topwear:shirt', { kind: 'garment' }),
        piece('bottomwear:skirt', { kind: 'garment', follow: 'family' }),
      ] },
    })
    for (const [name, id] of [['headwear-bow', 'headwear:bow'], ['neckwear', 'neckwear:charm'], ['earwear-L', 'earwear:drop@l'], ['bottomwear', 'bottomwear:skirt'], ['topwear', 'topwear:coat']] as const) at(p, name).piece = id
    const top = at(p, 'topwear')
    p.layers.splice(p.layers.indexOf(top) + 1, 0, { ...top, name: 'topwear-2', piece: 'topwear:shirt' })
    numbered(p)
  },
  // Chains of joints of the package's own (`partProfile.parts[].chains`): on what is worn and on garments' pieces.
  'chains': chained,
  'chains-bust': (p) => { chained(p); bust(p) },
  // (Her skirt carried whole.)
  'chains-bust-shell-off': (p) => { chained(p); bust(p); p.shellProfile.enabled = false; p.shellProfile.torso.enabled = false },
  // (Both earrings in one layer, drawn as two.)
  'chains-pair': (p) => {
    chained(p)
    const { atlas } = at(p, 'headwear')
    without(p, l => l.name !== 'earwear-R')
    Object.assign(at(p, 'earwear-L'), { name: 'earwear', side: null, piece: undefined, x: 70, y: 150, w: 160, h: 40, atlas })
    p.partProfile.parts = p.partProfile.parts.filter((part: Json) => part.name !== 'drop')
    p.partProfile.parts.push({ name: 'drops', layer: 'earwear', separate: true, box: [70, 150, 230, 190], anchor: [84, 152], bone: 'head', motion: 'dangle', material: 'silk', stiffness: 0.3, weight: 0.3, chains: [{ joints: [[84, 152], [80, 170], [86, 188]] }, { joints: [[216, 152], [220, 170], [214, 188]] }] })
    numbered(p)
  },
  'chains-head-keys': (p) => {
    chained(p)
    headKeys(p)
    p.turnKeyforms.headwear = keyed({ headwear: HEAD['back-hair'] }, 9, true).headwear
    p.turnKeyforms.earwear = keyed({ earwear: HEAD['back-hair'] }, 7, true).earwear
  },
}

/** Variants with an atlas of their own: what makes it, of the test figure's, once the playback is changed. */
const ATLASES: Record<string, (p: Json, atlas: Picture) => Picture> = {
  // Her head packed twice as fine as the rest of her: each layer is read at its own density.
  'finer-head': (p, atlas) => finerHead(p.layers, atlas),
  // A pendant cut out of that head's headwear, with a picture of its own (`createCutTexture`).
  'finer-pendant': (p, atlas) => finerPendant(p, atlas),
}

/** Every variant's name. */
export const NAMES = [...Object.keys(VARIANTS), ...Object.keys(ATLASES)]

/** The variant `name`'s playback. */
export function variant(name: string): Json {
  return packageOf(name).playback
}

/** The variant `name`: its playback and its atlas. */
function packageOf(name: string): { playback: Json, atlas: Uint8Array } {
  const own = ATLASES[name]
  const atlas = readFileSync(join(FIGURE, 'atlas.png'))
  if (own) {
    const playback = dressed()
    const picture = own(playback, readPng(atlas))
    return { playback, atlas: writePng(picture) }
  }
  const change = VARIANTS[name]
  if (!change) throw new Error(`no variant ${name}: ${NAMES.join(', ')}`)
  const p = dressed()
  change(p)
  return { playback: p, atlas }
}

const SIZE = { width: 300, height: 680 }
/** The frames each is drawn at (scripts/parity.ts). */
const CASES = [
  { name: 'still', driver: {}, seconds: 0.2, ...SIZE },
  { name: 'turn', driver: { headYaw: 0.9, headPitch: 0.5, torsoTurn: 0.8, bodyLean: 0.6 }, seconds: 0.5, ...SIZE },
  { name: 'left', driver: { headYaw: -0.8, headPitch: -0.7, headRoll: 0.6, torsoTurn: -0.7, bodyPitch: 0.7, bodyLift: 0.6, armRaiseL: 0.8, armSwingR: 0.7 }, seconds: 0.5, ...SIZE },
  { name: 'face', driver: { silly: 1, jaw: 0.6, browLift: 0.8, gazeX: 0.7, headYaw: 0.3, bust: 4, bustY: 2 }, seconds: 0.4, ...SIZE },
  { name: 'blink', driver: { lidL: 0.2, lidR: 0.5, gazeX: 0.8, gazeY: -0.5, browLift: 0.6, eyeSmile: 0.4 }, seconds: 0.5, ...SIZE },
  { name: 'idle', driver: { idleSway: true, breathing: true, hairWind: true, torsoBreath: true, eyeSmile: 0.6, armY: 0.7 }, seconds: 1, ...SIZE },
]
/** At a size an atlas with finer layers is read otherwise: they a level down (1.3), both levels mixed (1.65), and whole (2). */
const CLOSER = [1.3, 1.65, 2].flatMap(dpr => CASES.map(c => ({ ...c, name: `${c.name}-${dpr}x`, dpr })))
/** What two players may be apart by on one of these frames and still draw the same: the sampling's last bits. */
const OVER = 60
const FAR = 4.5

function write(out: string, names: string[]): void {
  for (const name of names) {
    const dir = join(out, name)
    mkdirSync(dir, { recursive: true })
    // Under its name, as the TypeScript and the Rust player take it, and as the document itself, as the Swift one takes a
    // playback with no whole manifest around it.
    const { playback, atlas } = packageOf(name)
    writeFileSync(join(dir, 'manifest.json'), `${JSON.stringify({ ...playback, anime25dPlayback: playback })}\n`)
    writeFileSync(join(dir, 'atlas.png'), atlas)
  }
}

function run(out: string, names: string[], parity: string[]): boolean {
  let alike = true
  for (const name of names) {
    const cases = join(out, 'cases.json')
    writeFileSync(cases, JSON.stringify(ATLASES[name] ? [...CASES, ...CLOSER] : CASES))
    const frames = join(out, name, 'out')
    const drawn = spawnSync(process.execPath, ['--import', 'tsx', join(REPO, 'scripts/parity.ts'), 'run', join(out, name), frames, cases, ...parity], { cwd: REPO, encoding: 'utf8', maxBuffer: 256 << 20 })
    if (drawn.status !== 0) {
      alike = false
      console.log(`${name}: not drawn\n${drawn.stdout.slice(-1000)}${drawn.stderr.slice(-2000)}`)
      continue
    }
    const report = JSON.parse(readFileSync(join(frames, 'report.json'), 'utf8')).cases as Record<string, Record<string, Json>>
    const apart = Object.entries(report).flatMap(([frame, pairs]) => Object.entries(pairs)
      .filter(([, d]) => typeof d === 'string' || d.error || d.over > OVER || Math.max(...d.max) > FAR)
      .map(([pair, d]) => `  ${frame} ${pair}: ${typeof d === 'string' ? d : d.error ?? `${d.over} pixels, ${d.inside} inside her, by ${Math.max(...d.max)} at most`}`))
    if (apart.length > 0) alike = false
    console.log(apart.length > 0 ? `${name}\n${apart.join('\n')}` : `${name}: alike`)
  }
  return alike
}

// Run, not imported (rust/scripts/variant-oracle.ts takes the packages).
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [command, out, ...rest] = process.argv.slice(2)
  const names: string[] = []
  const parity: string[] = []
  for (let i = 0; i < rest.length; i++) {
    if (rest[i] === '--slot' || rest[i] === '--ports') parity.push(rest[i]!, rest[++i] ?? '')
    else names.push(rest[i]!)
  }
  const ports = parity.indexOf('--ports')
  const compared = ports < 0 || new Set(parity[ports + 1]!.split(',').filter(Boolean)).size > 1
  if (!out || (command !== 'write' && command !== 'run') || !compared || names.some(name => name.startsWith('--'))) {
    console.error('usage: variants write <out dir> [name …]\n       variants run <out dir> [--slot <wrapper>] [--ports <two or all of ts,rs,sw>] [name …]')
    process.exit(1)
  }
  const chosen = names.length > 0 ? names : NAMES
  write(resolve(out), chosen)
  if (command === 'run' && !run(resolve(out), chosen, parity)) process.exit(1)
}
