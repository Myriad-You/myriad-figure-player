// Reference values from the TypeScript player for rust/src/clothes/piece_swing.rs: a garment's pieces swinging each as what it is
// (src/clothes/piecePhysics.ts; docs/format.md §5.10.1).
//
// - `kinds`, `materials`, `softLimit`: how a part is told a kind and given a material, and how a turn is limited.
// - `runs`: `piecePhysicsFor` on small meshes, and each piece stepped frame by frame (`PiecePhysics.apply`) as its
//   garment is carried (`steps`: each frame's time, switches, the loop its air comes round in if any, the garment's move and the screen's map); its vertices
//   after each sampled step. A garment's vertices at a step are, from its rest, x + dx + shear·y and y + dy, each kept
//   as a single.
// - `hangs`: earrings and charms (`EarwearPhysics`) carried to and fro, stopped and tilted; their matrices after each step.
// - `figures`: the player itself (`FigurePlayer`, in Chromium) on src/fixtures/test-figure as a package of version 9
//   whose top is a piece with a moving part of its own, driven as rust/scripts/frame-oracle.ts drives it; at each
//   sampled frame the opacity and vertices of every layer of her body (rust/scripts/garment-oracle.page.ts).
//
// Run from the repository root, with Chromium from `pnpm exec playwright install chromium`:
//
//   pnpm exec tsx rust/scripts/piece-oracle.ts > rust/fixtures/piece-oracle.json

import type { Anime25DPart, Anime25DPartProfile, Anime25DPlaybackLayer } from '../../src/package/types'
import { readFileSync } from 'node:fs'
import process from 'node:process'
import { build } from 'esbuild'
import { chromium } from 'playwright'
import { EarwearPhysics } from '../../src/clothes/earwearPhysics'
import { pendulumTuning } from '../../src/clothes/partPhysics'
import { pieceKindOf, pieceMaterialOf, piecePhysicsFor, softLimit } from '../../src/clothes/piecePhysics'

type Json = Record<string, unknown>

function part(over: Partial<Anime25DPart>): Anime25DPart {
  return { name: 'x', layer: 'topwear', separate: true, box: [0, 0, 100, 100], anchor: [50, 0], bone: 'chest', motion: 'sway', material: '', stiffness: 0.3, weight: 0.3, ...over }
}

/** Names that tell a kind, or do not, and parts that move and are shaped each way. */
function kinds(): unknown[] {
  const names = [
    'sailor-bow', 'cardigan-front', 'bow-pendant', 'obi-tassel', 'x', 'sailor-collar', 'pleated-skirt', '领结', '领子', '衣领', '蝴蝶结', 'リボン',
    'スカート', '裙摆', '流苏', '项链', '吊坠', '铃', 'SAILOR BOW', 'Hakama', 'Gold Chain', 'cape', 'coat-tail', 'lapel', 'apron', 'string', 'lanyard',
    'charm', 'earring', 'jewel', 'bead', 'bell', 'knot', 'ribbon', 'fringe', 'cord', 'strap', 'panel', 'hem', 'flap', 'sleeve', '斗篷', '袖', '宝石', '绳',
    'necklace', 'belt', '',
  ]
  const shapes: Array<[Anime25DPart['motion'], number, number]> = [['dangle', 30, 160], ['dangle', 40, 60], ['dangle', 40, 100], ['flutter', 100, 80], ['flutter', 59, 100], ['flutter', 61, 100], ['sway', 100, 80], ['rigid', 10, 10]]
  const out: unknown[] = []
  for (const name of names) out.push({ motion: 'sway', names: [name], box: { w: 100, h: 100 }, kind: pieceKindOf(part({ motion: 'sway' }), [name], { w: 100, h: 100 }) })
  for (const [motion, w, h] of shapes) out.push({ motion, names: ['x', '', 'y'], box: { w, h }, kind: pieceKindOf(part({ motion }), ['x', '', 'y'], { w, h }) })
  // The first name that tells one, in order; later ones are not read.
  out.push({ motion: 'dangle', names: ['plain', 'Sailor collar', 'bow'], box: { w: 30, h: 160 }, kind: pieceKindOf(part({ motion: 'dangle' }), ['plain', 'Sailor collar', 'bow'], { w: 30, h: 160 }) })
  return out
}

function materials(): unknown[] {
  const out: unknown[] = []
  const words = ['', 'chiffon', 'Lace', 'satin', 'silk ribbon', 'knit', 'wool', 'cotton', 'leather', 'denim', 'chain', 'bead', 'metal', 'gold', 'crystal', '纱', '毛', '皮', '链', '玉', 'plastic']
  const kinds = ['bow', 'panel', 'rope', 'pendant', 'collar', 'skirt'] as const
  for (const material of words) {
    for (const kind of kinds) {
      for (const [stiffness, weight] of [[0.3, 0.3], [0, 1], [1, 0], [1.4, -0.2]]) {
        out.push({ material, kind, stiffness, weight, out: pieceMaterialOf(part({ material, stiffness: stiffness!, weight: weight! }), kind) })
      }
    }
  }
  return out
}

function softLimits(): unknown[] {
  const out: unknown[] = []
  for (const limit of [0.2, 0.45, 1]) for (const turn of [0, 0.05, -0.1, 0.12, 0.2, -0.3, 0.7, 5, -5]) out.push([turn, limit, softLimit(turn, limit)])
  return out
}

/** A sheet `cols` × `rows` cells of `step` px from (x0, y0), and its triangles, the last cell's first. */
function sheet(x0: number, y0: number, cols: number, rows: number, step: number): { rest: number[], indices: number[] } {
  const rest: number[] = []
  for (let r = 0; r <= rows; r++) for (let c = 0; c <= cols; c++) rest.push(x0 + c * step, y0 + r * step)
  const indices: number[] = []
  for (let r = rows - 1; r >= 0; r--) {
    for (let c = cols - 1; c >= 0; c--) {
      const a = r * (cols + 1) + c
      const b = a + cols + 1
      indices.push(a, a + 1, b, a + 1, b + 1, b)
    }
  }
  return { rest, indices }
}

/** A bow: a knot at (200, 100), a loop out each side, a tail down each side; its points joined in threes, backwards. */
function bowMesh(): { rest: number[], indices: number[] } {
  const rest: number[] = []
  for (let i = 0; i <= 12; i++) for (const w of [-10, 10]) rest.push(200 - 7.5 * i, 100 + w - 1.5 * i, 200 + 7.5 * i, 100 + w - 1.5 * i)
  for (let i = 0; i <= 16; i++) for (const w of [-9, 9]) rest.push(200 - (50 * i) / 16 + w, 100 + (220 * i) / 16, 200 + (50 * i) / 16 + w, 100 + (220 * i) / 16)
  const n = rest.length / 2
  const indices: number[] = []
  for (let k = n - 3; k >= 0; k--) indices.push(k + 2, k, k + 1)
  return { rest, indices }
}

/** Eased from 0 to 1 with no jerk at either end. */
function eased(u: number): number {
  const t = Math.max(0, Math.min(1, u))
  return t * t * t * (10 - 15 * t + 6 * t * t)
}

interface Step { time: number, physics: boolean, wind: boolean, loop?: number, dx: number, dy: number, shear: number, transform: number[] }
const IDENTITY = [1, 0, 0, 0, 1, 0, 0, 0, 1]
function steps(count: number, fps: number, at: (f: number, t: number) => Partial<Step>, start = 0): Step[] {
  return Array.from({ length: count }, (_, f) => {
    const time = start + f / fps
    return { time, physics: true, wind: false, dx: 0, dy: 0, shear: 0, transform: IDENTITY, ...at(f, time) }
  })
}
/** A screen map turned by `angle`, scaled by `scale`, moved to (tx, ty), as a layer's transform is kept. */
function turned(angle: number, scale: number, tx: number, ty: number): number[] {
  return Array.from(new Float32Array([scale * Math.cos(angle), scale * Math.sin(angle), 0, -scale * Math.sin(angle), scale * Math.cos(angle), 0, tx, ty, 1]))
}

/** Turned by `angle` about (100, 240), the hem of a front. */
function aboutHem(angle: number): number[] {
  return turned(angle, 1, 100 - 100 * Math.cos(angle) + 240 * Math.sin(angle), 240 - 100 * Math.sin(angle) - 240 * Math.cos(angle))
}

function chains(...all: Array<Array<[number, number]>>): Anime25DPart['chains'] { return all.map(joints => ({ joints })) }
interface Run { name: string, layer: { name: string, role: string, piece?: string }, parts?: Array<Partial<Anime25DPart>>, label?: string, mesh: { rest: number[], indices: number[] }, faceHeight: number, faceY1?: number, steps: Step[], every: number }
const RUNS: Run[] = [
  { name: 'bow-sway', layer: { name: 'topwear', role: 'topwear', piece: 'topwear:sailor-bow' }, parts: [{ motion: 'flutter', material: 'satin', box: [140, 70, 260, 330], anchor: [200, 100] }], mesh: bowMesh(), faceHeight: 300, every: 5, steps: steps(150, 30, (_, t) => ({ dx: 27 * eased((t - 0.2) / 0.8) })) },
  { name: 'bow-jump', layer: { name: 'topwear', role: 'topwear', piece: 'topwear:sailor-bow' }, parts: [{ motion: 'flutter', material: 'satin', box: [140, 70, 260, 330], anchor: [200, 100], stiffness: 0.8, weight: 0.1 }], mesh: bowMesh(), faceHeight: 300, every: 3, steps: steps(90, 30, (_, t) => ({ dx: 27 * eased((t - 0.2) / 0.2), dy: -8 * eased((t - 0.3) / 0.2) })) },
  // A lurch far past what a body does (380 px in a tenth of a second): its push is held to a body's.
  { name: 'bow-lurch', layer: { name: 'topwear', role: 'topwear', piece: 'topwear:sailor-bow' }, parts: [{ motion: 'flutter', material: 'satin', box: [140, 70, 260, 330], anchor: [200, 100] }], mesh: bowMesh(), faceHeight: 300, every: 4, steps: steps(120, 60, (_, t) => ({ dx: 380 * eased((t - 0.5) / 0.1) })) },
  { name: 'bow-wind', layer: { name: 'bow', role: 'topwear', piece: 'topwear:sailor-bow' }, parts: [{ layer: 'bow', motion: 'flutter', material: 'chiffon', box: [140, 70, 260, 330], anchor: [200, 100] }], mesh: bowMesh(), faceHeight: 300, every: 20, steps: steps(400, 30, () => ({ wind: true }), 5.3) },
  { name: 'bow-wind-loop', layer: { name: 'bow', role: 'topwear', piece: 'topwear:sailor-bow' }, parts: [{ layer: 'bow', motion: 'flutter', material: 'chiffon', box: [140, 70, 260, 330], anchor: [200, 100] }], mesh: bowMesh(), faceHeight: 300, every: 20, steps: steps(200, 30, () => ({ wind: true, loop: 3.4 }), 5.3) },
  { name: 'collar-turned', layer: { name: 'topwear', role: 'topwear', piece: 'topwear:trim' }, label: 'Sailor collar', parts: [{ motion: 'sway', material: 'cotton', box: [0, 0, 240, 160], anchor: [120, 10] }], mesh: sheet(0, 0, 12, 8, 20), faceHeight: 260, every: 4, steps: steps(120, 60, (_, t) => ({ transform: turned(0.3 * eased((t - 0.1) / 0.6), 0.8 + 0.2 * eased(t - 0.5), 40 * eased((t - 0.2) / 0.5), 12), dx: 6 * Math.sin(3 * t) })) },
  { name: 'skirt-shear', layer: { name: 'skirt', role: 'bottomwear', piece: 'bottomwear:pleated-skirt' }, parts: [{ layer: 'skirt', motion: 'sway', material: 'cotton', box: [0, 0, 240, 300], anchor: [120, 0], stiffness: 0.5, weight: 0.6 }], mesh: sheet(0, 0, 12, 15, 20), faceHeight: 300, every: 10, steps: steps(240, 30, (_, t) => ({ shear: 0.15 * eased((t - 0.5) / 0.8), dx: 10 * Math.sin(2 * t) })) },
  // A skirt turned on screen about a point well aside of it: each of its chains is carried at its own speed, and a
  // vertex between two rides both.
  { name: 'skirt-turned', layer: { name: 'skirt', role: 'bottomwear', piece: 'bottomwear:skirt' }, parts: [{ layer: 'skirt', motion: 'sway', material: 'chiffon', box: [0, 0, 240, 300], anchor: [120, 0] }], mesh: sheet(0, 0, 12, 15, 20), faceHeight: 300, every: 6, steps: steps(120, 60, (_, t) => ({ transform: turned(0.5 * eased((t - 0.1) / 0.4) - 0.3 * eased((t - 0.9) / 0.3), 1, 300, 20) })) },
  { name: 'panel-flipped', layer: { name: 'front', role: 'topwear', piece: 'topwear:cardigan-front' }, parts: [{ layer: 'front', motion: 'sway', material: 'knit', box: [40, 0, 160, 400], anchor: [100, 0] }], mesh: sheet(40, 0, 6, 16, 25), faceHeight: 300, every: 6, steps: steps(120, 30, (_, t) => ({ transform: Array.from(new Float32Array([0.5, 0, 0, 0, -0.5, 0, 10, 300, 1])), dx: 40 * eased((t - 0.3) / 0.25) })) },
  { name: 'rope-silk', layer: { name: 'tassel', role: 'topwear', piece: 'topwear:obi-tassel' }, parts: [{ layer: 'tassel', motion: 'dangle', material: 'silk', box: [40, 0, 60, 200], anchor: [50, 0] }], mesh: sheet(40, 0, 2, 20, 10), faceHeight: 300, every: 6, steps: steps(150, 60, (_, t) => ({ dx: 30 * Math.sin(4 * t), dy: 5 * Math.sin(7 * t), wind: t > 1.2 })) },
  // A charm: physics off a while (held where carried, and settled again), a frame repeated, a long gap.
  { name: 'pendant-gaps', layer: { name: 'charm', role: 'topwear', piece: 'topwear:charm' }, parts: [{ layer: 'charm', motion: 'dangle', material: 'metal', box: [40, 0, 60, 200], anchor: [50, 0] }], mesh: sheet(40, 0, 2, 20, 10), faceHeight: 300, every: 4, steps: steps(160, 30, (f, t) => ({ dx: 40 * Math.min(1, f / 10) - 20 * eased((t - 3) / 0.3), physics: f < 40 || f > 50, time: f === 90 ? (89 / 30) : f >= 120 ? t + 0.5 : t })) },
  // Brought to rest once their bodies are still (restBrake.ts): a bow tied on the chest (the chin 200 px above it), stopped
  // and carried on slowly, then stopped again; the same bow on the waist, which rings out; a front tilted about its hem.
  { name: 'chest-bow-stops', layer: { name: 'topwear', role: 'topwear', piece: 'topwear:sailor-bow' }, parts: [{ motion: 'flutter', material: 'satin', box: [140, 70, 260, 330], anchor: [200, 100] }], mesh: bowMesh(), faceHeight: 300, faceY1: -100, every: 5, steps: steps(300, 60, (_, t) => ({ dx: 27 * eased((t - 0.2) / 0.2) + 3 * eased((t - 1.1) / 1.5) - 27 * eased((t - 3) / 0.2) })) },
  { name: 'waist-bow-stops', layer: { name: 'topwear', role: 'topwear', piece: 'topwear:obi-bow' }, parts: [{ motion: 'flutter', material: 'satin', box: [140, 70, 260, 330], anchor: [200, 100], bone: 'hips' }], mesh: bowMesh(), faceHeight: 300, faceY1: -100, every: 6, steps: steps(120, 60, (_, t) => ({ dx: 27 * eased((t - 0.2) / 0.2) })) },
  { name: 'front-tilted', layer: { name: 'front', role: 'topwear', piece: 'topwear:cardigan-front' }, parts: [{ layer: 'front', motion: 'sway', material: 'satin', box: [40, 0, 160, 300], anchor: [100, 0] }], mesh: sheet(40, 0, 6, 12, 20), faceHeight: 300, every: 5, steps: steps(150, 60, (_, t) => ({ transform: aboutHem(0.25 * eased((t - 0.2) / 0.2)) })) },
  // Short and stiff, braked: its spring is stepped finer than a frame's 1/120 s, at each frame rate.
  ...[30, 60, 120].map((fps): Run => ({ name: `short-chain-${fps}`, layer: { name: 'cord', role: 'topwear', piece: 'topwear:obi-cord' }, parts: [{ layer: 'cord', motion: 'dangle', material: 'metal', box: [40, 0, 50, 20], anchor: [45, 0], stiffness: 1, weight: 1 }], mesh: sheet(40, 0, 2, 5, 4), faceHeight: 300, every: fps / 15, steps: steps(2 * fps, fps - 0.001, (_, t) => ({ dx: 27 * eased((t - 0.2) / 0.2) })) })),
  // Told by its shape: a wide flutter is a bow, its vertices partly outside its part's box.
  { name: 'shaped-bow', layer: { name: 'trim', role: 'topwear', piece: 'topwear:trim' }, parts: [{ layer: 'trim', motion: 'flutter', material: '', box: [20, 20, 200, 160], anchor: [110, 40] }], mesh: sheet(0, 0, 11, 9, 20), faceHeight: 220, every: 6, steps: steps(90, 30, (_, t) => ({ dx: 20 * eased((t - 0.1) / 0.5), shear: -0.05 * eased(t - 1) })) },
  { name: 'shaped-rope', layer: { name: 'trim', role: 'bottomwear', piece: 'bottomwear:trim' }, parts: [{ layer: 'trim', motion: 'dangle', material: 'linen', box: [40, 0, 60, 200], anchor: [50, 0], stiffness: 0.9, weight: 0.9 }], mesh: sheet(40, 0, 2, 20, 10), faceHeight: 300, every: 6, steps: steps(90, 30, (_, t) => ({ dx: -25 * eased((t - 0.1) / 0.5) })) },
  // By chains the package gives (docs/format.md §5.10 `chains`): a bow's two tails and a loop, a bend; a cord drawn round a
  // corner, some of its joints on one another, the screen turned; a charm on one straight link, and on a bent one; a skirt's
  // three; a hairpin's tassel, worn, told by its layer's name; a rigid part, and one whose box is elsewhere.
  { name: 'given-bow', layer: { name: 'topwear', role: 'topwear', piece: 'topwear:sailor-bow' }, parts: [{ motion: 'flutter', material: 'satin', box: [140, 70, 260, 330], anchor: [200, 100], chains: chains([[198, 104], [185, 170], [168, 230], [152, 318]], [[202, 104], [215.5, 170.25], [232, 230], [248, 318]], [[200, 100], [290, 82]]) }], mesh: bowMesh(), faceHeight: 300, every: 5, steps: steps(150, 30, (_, t) => ({ dx: 27 * eased((t - 0.2) / 0.8), wind: t > 2.5 })) },
  { name: 'given-corner', layer: { name: 'cord', role: 'topwear', piece: 'topwear:obi-cord' }, parts: [{ layer: 'cord', motion: 'dangle', material: 'silk', box: [500, 500, 510, 510], anchor: [0, 0], chains: chains([[5, 5], [100, 5], [100, 5], [195, 5], [195, 100], [195, 195]]) }], mesh: sheet(0, 0, 20, 20, 10), faceHeight: 300, every: 8, steps: steps(160, 60, (_, t) => ({ transform: turned(0.4 * eased((t - 0.2) / 0.5), 1.3, 60 * eased((t - 1) / 0.2), -15), dy: 6 * Math.sin(5 * t) })) },
  { name: 'given-link', layer: { name: 'charm', role: 'topwear', piece: 'topwear:charm' }, parts: [{ layer: 'charm', motion: 'dangle', material: 'metal', box: [40, 0, 60, 200], anchor: [50, 0], chains: chains([[52, 20], [47, 190]]) }], mesh: sheet(40, 0, 2, 20, 10), faceHeight: 300, every: 6, steps: steps(120, 30, (f, t) => ({ dx: 40 * eased((t - 0.2) / 0.3), physics: f < 60 || f > 66 })) },
  { name: 'given-charm-bends', layer: { name: 'charm', role: 'topwear', piece: 'topwear:charm' }, parts: [{ layer: 'charm', motion: 'dangle', material: 'metal', box: [40, 0, 60, 200], anchor: [50, 0], chains: chains([[50, 0], [55, 90], [50, 195]]) }], mesh: sheet(40, 0, 2, 20, 10), faceHeight: 300, every: 6, steps: steps(90, 30, (_, t) => ({ dx: 40 * eased((t - 0.2) / 0.3) })) },
  { name: 'given-skirt', layer: { name: 'skirt', role: 'bottomwear', piece: 'bottomwear:pleated-skirt' }, parts: [{ layer: 'skirt', motion: 'sway', material: 'cotton', box: [0, 0, 240, 300], anchor: [120, 0], bone: 'hips', chains: chains([[40, 0], [30, 150], [10, 300]], [[120, 0], [120, 300]], [[200, 0], [210, 150], [230, 300]]) }], mesh: sheet(0, 0, 12, 15, 20), faceHeight: 300, every: 10, steps: steps(150, 30, (_, t) => ({ shear: 0.15 * eased((t - 0.5) / 0.8), dx: 10 * Math.sin(2 * t) })) },
  { name: 'given-worn', layer: { name: 'headwear:tassel', role: 'headwear' }, parts: [{ layer: 'headwear:tassel', motion: 'rigid', material: 'silk', box: [40, 0, 60, 200], anchor: [50, 0], bone: 'head', chains: chains([[50, 0], [50, 60], [48, 120], [52, 200]]) }], mesh: sheet(40, 0, 2, 20, 10), faceHeight: 300, every: 6, steps: steps(90, 30, (_, t) => ({ dx: 30 * Math.sin(4 * t) })) },
  { name: 'given-hair', layer: { name: 'front-hair', role: 'front-hair' }, parts: [{ layer: 'front-hair', chains: chains([[50, 0], [50, 100]]) }], mesh: sheet(0, 0, 5, 5, 20), faceHeight: 300, every: 1, steps: [] },
  // Not swinging: a whole garment, a layer of no piece, no part, a rigid part, a part not separate, an earring, a part
  // under another layer, too few drawn vertices in its box.
  { name: 'whole-garment', layer: { name: 'topwear', role: 'topwear', piece: 'topwear' }, parts: [{}], mesh: sheet(0, 0, 5, 5, 20), faceHeight: 300, every: 1, steps: [] },
  { name: 'no-piece', layer: { name: 'topwear', role: 'topwear' }, parts: [{}], mesh: sheet(0, 0, 5, 5, 20), faceHeight: 300, every: 1, steps: [] },
  { name: 'no-part', layer: { name: 'topwear', role: 'topwear', piece: 'topwear:bow' }, mesh: sheet(0, 0, 5, 5, 20), faceHeight: 300, every: 1, steps: [] },
  { name: 'rigid', layer: { name: 'topwear', role: 'topwear', piece: 'topwear:bow' }, parts: [{ motion: 'rigid' }], mesh: sheet(0, 0, 5, 5, 20), faceHeight: 300, every: 1, steps: [] },
  { name: 'not-separate', layer: { name: 'topwear', role: 'topwear', piece: 'topwear:bow' }, parts: [{ separate: false }], mesh: sheet(0, 0, 5, 5, 20), faceHeight: 300, every: 1, steps: [] },
  { name: 'earring', layer: { name: 'earwear:star-drop@l', role: 'earwear', piece: 'earwear:star-drop@l' }, parts: [{ layer: 'earwear:star-drop@l', motion: 'dangle' }], mesh: sheet(0, 0, 5, 5, 20), faceHeight: 300, every: 1, steps: [] },
  { name: 'other-layer', layer: { name: 'topwear', role: 'topwear', piece: 'topwear:bow' }, parts: [{ layer: 'topwear:cardigan' }], mesh: sheet(0, 0, 5, 5, 20), faceHeight: 300, every: 1, steps: [] },
  { name: 'out-of-box', layer: { name: 'topwear', role: 'topwear', piece: 'topwear:bow' }, parts: [{ box: [500, 500, 600, 600] }], mesh: sheet(0, 0, 5, 5, 20), faceHeight: 300, every: 1, steps: [] },
]

function runs(): unknown[] {
  return RUNS.map(({ name, layer, parts, label, mesh, faceHeight, faceY1 = 0, steps, every }) => {
    const profile: Anime25DPartProfile | undefined = parts && { version: 1, source: 'ai-vision', parts: parts.map(p => part(p)) }
    const rest = Float32Array.from(mesh.rest)
    const indices = Uint16Array.from(mesh.indices)
    const physics = piecePhysicsFor(layer as unknown as Anime25DPlaybackLayer, profile, label, rest, indices, { y0: faceY1 - faceHeight, y1: faceY1 })
    const samples: unknown[] = []
    if (physics) {
      steps.forEach((step, index) => {
        const deformed = new Float32Array(rest.length)
        for (let i = 0; i < rest.length; i += 2) {
          deformed[i] = rest[i]! + step.dx + step.shear * rest[i + 1]!
          deformed[i + 1] = rest[i + 1]! + step.dy
        }
        const moved = physics.apply(step.time, step.physics, step.wind, rest, deformed, Float32Array.from(step.transform), step.loop)
        if (index % every === every - 1 || index === steps.length - 1) samples.push({ step: index, moved, deformed: Array.from(deformed) })
      })
    }
    return { name, layer, ...(profile && { parts: profile.parts }), ...(label !== undefined && { label }), rest: Array.from(rest), indices: mesh.indices, faceHeight, faceY1, kind: physics?.kind ?? null, material: physics?.material ?? null, steps, samples }
  })
}

/** Earrings and charms, each on a host moved, turned and nodded as `at` says; `m` after each step, its last column left out. */
function hangs(): unknown[] {
  const stopped = (t: number) => ({ x: 60 * eased((t - 0.2) / 0.2) - 60 * eased((t - 1.8) / 0.25), y: 0, roll: 0, yaw: 0, nod: 0 })
  const moves = {
    stopped,
    swayed: (t: number) => ({ ...stopped(0), x: 20 * Math.sin(6 * t), y: 5 * Math.sin(4 * t) }),
    tilted: (t: number) => ({ x: 80 * eased((t - 0.2) / 0.2), y: 20 * eased((t - 0.2) / 0.2), roll: 0.4 * eased((t - 0.2) / 0.2), yaw: 0.6 * eased((t - 1.2) / 0.2), nod: 0.5 * eased((t - 2) / 0.2) }),
  }
  const parts: Array<[string, Partial<Anime25DPart> | null]> = [['earring', null], ['metal', { motion: 'dangle', material: 'metal', stiffness: 1, weight: 1 }], ['ribbon', { motion: 'flutter', material: 'satin', stiffness: 0, weight: 0 }]]
  const out: unknown[] = []
  for (const [name, given] of parts) {
    for (const [move, at] of Object.entries(moves)) {
      for (const [length, settles, fps] of [[60, true, 60], [200, true, 30], [60, false, 60]] as const) {
        const tuned = given && part(given)
        const physics = new EarwearPhysics(length, 300, 1, tuned ? pendulumTuning(tuned) : undefined, null, settles)
        const steps = Array.from({ length: 3 * fps }, (_, f) => {
          const time = f / fps
          const { x, y, roll, yaw, nod } = at(time)
          const host = turned(roll, 1, x, y)
          const m = Float32Array.from(host)
          physics.apply({ x: 40, y: 10 }, m, time, yaw, nod, true)
          return { time, host: [0, 1, 3, 4, 6, 7].map(k => host[k]), yaw, nod, m: [0, 1, 3, 4, 6, 7].map(k => m[k]) }
        })
        out.push({ name: `${name} ${move} ${length} px${settles ? '' : ', ringing'} at ${fps}`, part: tuned, length, faceHeight: 300, side: 1, settles, anchor: [40, 10], steps })
      }
    }
  }
  return out
}

// ---- The player on a package --------------------------------------------------------------------------------------

const FPS = 60
const FRAMES = 120
const DT = 1 / FPS
/** Each number moves from 0 at `from` to `to` by `until`, smoothly, and holds (rust/scripts/frame-oracle.ts's, and a turn back). */
const MOVES: Array<[string, number, number, number]> = [
  ['torsoTurn', 0.2, 0.5, 0.6],
  ['bodyLean', 0.4, 0.7, 0.5],
  ['headYaw', 0.4, 0.9, 0.7],
  ['bodyLift', 0.9, 1.2, 0.5],
  ['torsoTurn', 1.2, 1.5, -1.1],
]
function driverAt(t: number): Record<string, number> {
  const out: Record<string, number> = {}
  for (const [name, from, until, by] of MOVES) {
    const u = Math.min(1, Math.max(0, (t - from) / (until - from)))
    out[name] = (out[name] ?? 0) + by * u * u * (3 - 2 * u)
  }
  for (const name of Object.keys(out)) {
    if (out[name] === 0) delete out[name]
    else out[name] = Math.round(out[name]! * 1e6) / 1e6
  }
  return out
}

/** The test figure as a package of version 8 (rust/src/tests/tests.rs `as_eight`), its identity and axes renamed. */
function asEight(manifest: Json): Json {
  const p = manifest.anime25dPlayback as Json
  for (const gone of ['engine', 'engineUrl', 'license', 'copyright']) delete p[gone]
  p.kind = 'myriad-figure'
  p.version = 8
  p.credits = [{ name: 'Anime2.5DRig', url: 'https://github.com/852wa/Anime2.5DRig', license: 'MIT', copyright: 'Copyright (c) 2026 hakoniwa' }]
  const corrections = ((p.shellProfile as Json | undefined)?.poseCorrections ?? []) as Array<{ at: Json }>
  const renamed: Record<string, string> = { angleX: 'headYaw', angleY: 'headPitch', eyeCloseL: 'lidCloseL', eyeCloseR: 'lidCloseR', mouthOpen: 'jaw' }
  for (const c of corrections) c.at = Object.fromEntries(Object.entries(c.at).map(([k, v]) => [renamed[k] ?? k, v]))
  return manifest
}

interface Figure {
  name: string
  about: string
  role: string
  piece: string
  label: string
  part: Partial<Anime25DPart>
  standing?: boolean
  /** Her torso's shell off (`shellProfile.torso.enabled`). */
  torsoOff?: boolean
  /** Her top fading as this does, and from which frame (none before, all after) it is driven. */
  fade?: { by: string, from: number }
  /** The figure (the test figure unless said). */
  from?: 'test-figure' | 'bake-figure'
  /** A brooch pinned on her top (`neckwear` mounted on her torso, drawn with her nose's pixels), always shown. */
  brooch?: boolean
  /** Layers left out of it, by name. */
  drop?: string[]
  /** Her right arm waved from frame 2 on (`handWaveR`). */
  wave?: boolean
  /** The seconds she is asked to come round whole in (`setLoop`). */
  loop?: number
}
/** A brooch on her top: her nose's pixels below her collarbone, held rigid on her torso (`mount`). */
const BROOCH = { name: 'brooch', role: 'neckwear', z: 1, depth: 0.92, group: 'body', phys: null, fade: null, side: null, x: 144, y: 300, w: 12, h: 10, strands: [], mount: 'torso' }
const DIRS = { 'test-figure': new URL('../../src/fixtures/test-figure/', import.meta.url), 'bake-figure': new URL('../fixtures/bake-figure/', import.meta.url) }
const FIGURES: Figure[] = [
  { name: 'test-figure-collar', about: 'her top a piece `topwear:trim` its label calls a sailor collar (by its shape alone, a fluttering part this wide would be a bow), of satin, sewn on at its top', role: 'topwear', piece: 'topwear:trim', label: 'Sailor collar', part: { name: 'x', motion: 'flutter', material: 'satin', box: [28, 258, 272, 360], anchor: [150, 262], stiffness: 0.3, weight: 0.3 } },
  { name: 'test-figure-skirt', about: 'her top a skirt (`bottomwear`, meshed along its drawing), a piece `bottomwear:pleated-skirt` with a swaying cotton part hung from its waist', role: 'bottomwear', piece: 'bottomwear:pleated-skirt', label: 'Pleated skirt', part: { name: 'skirt', motion: 'sway', material: 'cotton', box: [28, 258, 272, 360], anchor: [150, 258], stiffness: 0.4, weight: 0.5 } },
  { name: 'test-figure-bow-standing', about: 'her top a piece `topwear:sailor-bow` with a fluttering satin part tied at its top, she standing on the canvas\'s bottom (`anchors.groundY`), so that her bones carry it', role: 'topwear', piece: 'topwear:sailor-bow', label: 'Sailor bow', part: { name: 'bow', motion: 'flutter', material: 'satin', box: [28, 258, 272, 360], anchor: [150, 262], stiffness: 0.3, weight: 0.3 }, standing: true },
  { name: 'test-figure-skirt-carried', about: 'the skirt, her torso\'s shell off: on her bust and of no fade, sway or turn key, it is not deformed vertex by vertex but carried whole by its transform (`localDynamic` false), and its piece does not swing', role: 'bottomwear', piece: 'bottomwear:pleated-skirt', label: 'Pleated skirt', part: { name: 'skirt', motion: 'sway', material: 'cotton', box: [28, 258, 272, 360], anchor: [150, 258], stiffness: 0.4, weight: 0.5 }, torsoOff: true },
  { name: 'test-figure-collar-fading', about: 'the collar, her top fading as her blush does, unblushed until frame 40 and blushed from it: hidden its piece is neither swung nor stepped (`deformLayers` works out only what shows), and swings from frame 40 as one that came in then', role: 'topwear', piece: 'topwear:trim', label: 'Sailor collar', part: { name: 'x', motion: 'flutter', material: 'satin', box: [28, 258, 272, 360], anchor: [150, 262], stiffness: 0.3, weight: 0.3 }, fade: { by: 'accentBlush', from: 40 } },
  { name: 'test-figure-collar-fading-brooch', about: 'the fading collar with a brooch pinned on her top, always shown: what rides a layer is worked out, so is the layer it rides (`deformLayers`: `attachmentDependents`), and the collar swings hidden as well', role: 'topwear', piece: 'topwear:trim', label: 'Sailor collar', part: { name: 'x', motion: 'flutter', material: 'satin', box: [28, 258, 272, 360], anchor: [150, 262], stiffness: 0.3, weight: 0.3 }, fade: { by: 'accentBlush', from: 40 }, brooch: true },
  { name: 'bake-figure-collar-fading', about: 'rust/fixtures/bake-figure, her top a fading collar piece as above: her necklace rides it, always shown, and her modelled arms follow it: it is worked out hidden, and swings', role: 'topwear', piece: 'topwear:trim', label: 'Sailor collar', part: { name: 'x', motion: 'flutter', material: 'satin', box: [200, 500, 700, 760], anchor: [450, 505], stiffness: 0.3, weight: 0.3 }, fade: { by: 'accentBlush', from: 40 }, from: 'bake-figure' },
  { name: 'bake-figure-collar-fading-arms-down', about: 'the bake figure\'s fading collar without her necklace or hands: what rides her top now are her gesture arms, hidden while down, so it is not worked out hidden, nor swings', role: 'topwear', piece: 'topwear:trim', label: 'Sailor collar', part: { name: 'x', motion: 'flutter', material: 'satin', box: [200, 500, 700, 760], anchor: [450, 505], stiffness: 0.3, weight: 0.3 }, fade: { by: 'accentBlush', from: 40 }, from: 'bake-figure', drop: ['neckwear', 'handwear-L', 'handwear-R'] },
  { name: 'bake-figure-collar-fading-bare-neck', about: 'the bake figure\'s fading collar without her necklace: what rides it now are her gesture arms, hidden while down, but her modelled arms follow it, so it is worked out hidden, and swings', role: 'topwear', piece: 'topwear:trim', label: 'Sailor collar', part: { name: 'x', motion: 'flutter', material: 'satin', box: [200, 500, 700, 760], anchor: [450, 505], stiffness: 0.3, weight: 0.3 }, fade: { by: 'accentBlush', from: 40 }, from: 'bake-figure', drop: ['neckwear'] },
  { name: 'bake-figure-collar-fading-waving', about: 'the same, her right arm waving from frame 2: its gesture arm rides her top shown (no modelled arm: her hands are left out), so her top is worked out hidden, and swings', role: 'topwear', piece: 'topwear:trim', label: 'Sailor collar', part: { name: 'x', motion: 'flutter', material: 'satin', box: [200, 500, 700, 760], anchor: [450, 505], stiffness: 0.3, weight: 0.3 }, fade: { by: 'accentBlush', from: 40 }, from: 'bake-figure', drop: ['neckwear', 'handwear-L', 'handwear-R'], wave: true },
  { name: 'test-figure-skirt-loop', about: 'the skirt, the breeze coming round whole in 3.4 s (`setLoop`)', role: 'bottomwear', piece: 'bottomwear:pleated-skirt', label: 'Pleated skirt', part: { name: 'skirt', motion: 'sway', material: 'cotton', box: [28, 258, 272, 360], anchor: [150, 258], stiffness: 0.4, weight: 0.5 }, loop: 3.4 },
]

async function figures(): Promise<unknown[]> {
  const script = (await build({ entryPoints: [new URL('garment-oracle.page.ts', import.meta.url).pathname], bundle: true, format: 'iife', globalName: 'GarmentOracle', platform: 'browser', target: 'es2022', write: false, logLevel: 'warning' })).outputFiles[0]!.text
  const browser = await chromium.launch({ headless: true, args: ['--enable-unsafe-swiftshader'] })
  const out: unknown[] = []
  try {
    for (const { name, about, role, piece, label, part: given, standing, torsoOff, fade, from, brooch, drop, wave, loop } of FIGURES) {
      const dir = DIRS[from ?? 'test-figure']
      const atlas = readFileSync(new URL('atlas.png', dir))
      const manifest = asEight(JSON.parse(readFileSync(new URL('manifest.json', dir), 'utf8')))
      const playback = manifest.anime25dPlayback as Json & { layers: Json[] }
      playback.version = 9
      const top = playback.layers.find(l => l.role === 'topwear')!
      top.role = role
      top.piece = piece
      playback.pieces = { version: 1, pieces: [{ id: piece, label, kind: 'garment', source: 'ai-vision' }] }
      if (drop) playback.layers = playback.layers.filter(l => !drop.includes(l.name as string))
      playback.partProfile = { version: 1, source: 'ai-vision', parts: [part({ ...given, layer: top.name as string })] }
      const anchors = playback.anchors as Json
      if (standing) anchors.groundY = (playback.pixelCanvas as { height: number }).height
      if (torsoOff) ((playback.shellProfile as Json).torso as Json).enabled = false
      if (fade) top.fade = fade.by
      if (brooch) {
        const nose = playback.layers.find(l => l.name === 'nose')!
        playback.layers.splice(playback.layers.indexOf(top) + 1, 0, { ...BROOCH, atlas: nose.atlas })
      }
      const page = await browser.newPage()
      page.on('pageerror', error => console.error(`page: ${error.message}`))
      page.on('console', message => message.type() === 'error' && console.error(`page: ${message.text()}`))
      await page.route('http://figure.test/**', (route) => {
        const path = new URL(route.request().url()).pathname
        if (path === '/') return route.fulfill({ contentType: 'text/html', body: '<!doctype html><meta charset="utf-8"><body></body>' })
        if (path === '/atlas.png') return route.fulfill({ contentType: 'image/png', body: atlas })
        return route.fulfill({ status: 404 })
      })
      await page.goto('http://figure.test/')
      await page.addScriptTag({ content: script })
      const frames = Array.from({ length: FRAMES }, (_, i) => ({ ...driverAt((i + 1) * DT), ...(fade && { [fade.by]: i >= fade.from ? 1 : 0 }), ...(wave && { handWaveR: i >= 2 ? 1 : 0 }) }))
      const sampled = Array.from({ length: FRAMES / 10 }, (_, i) => i * 10 + 9)
      // Breathing, its lift and the breeze on; nothing the player would play by itself (blinks, sway, talking).
      const switches = { breathing: true, torsoBreath: true, hairWind: true, physics: true, talking: false, singing: false, thinking: false, idleSway: false, autoBlink: false, followPointer: false }
      const request = JSON.stringify({ manifest, frames, sampled, dt: DT, switches, loop })
      const { samples, riders } = await page.evaluate(`GarmentOracle.run(${request})`) as { samples: unknown[], riders: unknown[] }
      out.push({ name, about, playback: { role, piece, pieces: playback.pieces, partProfile: playback.partProfile, ...(standing && { groundY: anchors.groundY }), ...(torsoOff && { torsoShell: false }), ...(fade && { fade: fade.by }), ...(from && { from }), ...(brooch && { brooch: BROOCH }), ...(drop && { drop }) }, riders, dt: DT, switches, ...(loop && { loop }), frames, samples })
      await page.close()
    }
  }
  finally {
    await browser.close()
  }
  return out
}

async function main(): Promise<void> {
  process.stdout.write(`${JSON.stringify({
    about: 'rust/scripts/piece-oracle.ts: a garment\'s pieces swinging each as what it is (piecePhysics.ts): how a part is told a kind and a material, pieces stepped frame by frame on small meshes (`runs`), earrings and charms the same (`hangs`), and the TypeScript player (FigurePlayer) on the test figure (or rust/fixtures/bake-figure) as a package of version 9 whose top is such a piece (`figures`: `playback` says what of it was changed, the rest as rust/src/tests/tests.rs `as_eight` makes version 8, then `version` 9; `riders`, each layer something rides or a modelled arm follows, as bound).',
    kinds: kinds(),
    materials: materials(),
    softLimit: softLimits(),
    runs: runs(),
    hangs: hangs(),
    figures: await figures(),
  })}\n`)
}

main().catch((error: unknown) => {
  console.error(error)
  process.exit(1)
})
