// Reference values from the TypeScript player's own runtime for the Rust port's standing figure
// (`rust/src/pitch.rs`, `columns.rs`, `torso.rs`). Run from the repository root:
// `cp rust/scripts/figure-oracle.ts src/ && pnpm exec tsx src/figure-oracle.ts > rust/fixtures/figure-oracle.json; rm src/figure-oracle.ts`.
import { FigurePitch, figurePitchAngle, figurePitchRest } from './anime25drig/figurePitch'
import { FigureTurn, laggedTurn } from './anime25drig/figureTurn'
import { bindFigureColumn, bindLimbColumn, figureColumnOffsetX } from './anime25drig/figureColumns'
import { figureSleeveOffsetX, anime25DTorsoShellOffsetX } from './anime25drig/torsoDeformation'

const out: Record<string, unknown> = {}
const torso = { enabled: true, blend: 1, centerX: 150, radiusX: 60, radiusZ: 45, neckDepth: 0.25 } as any
const rest = {
  hips: { x: 150, y: 200 }, waist: { x: 150, y: 155 }, neckBase: { x: 150, y: 100 }, groundY: 400,
  legs: { L: { ankle: { x: 130, y: 370 } }, R: { ankle: { x: 170, y: 372 } } },
} as any
const pitchRest = figurePitchRest(rest, torso, { y0: 20, y1: 80, cy: 50 }, 140, [{ icy: 48 }, { icy: 50 }], [{ y: 108 }, { y: 112 }], true)
out.rest = pitchRest
const chest = { a: Math.cos(0.03), b: Math.sin(0.03), c: -Math.sin(0.03), d: Math.cos(0.03), tx: 2, ty: -1 }
const pitch = new FigurePitch(pitchRest)
const turn = new FigureTurn(140, 200, 200)
const frames: unknown[] = []
const yaw = 0.3
for (let i = 0; i < 40; i += 1) {
  turn.follow(1 / 60, true)
  pitch.follow(1 / 60, true, turn.hipsSpeed * 0.8)
  turn.step(i < 20 ? 0.45 : -0.2)
  const directed = i < 25 ? 1 : -0.6
  const lean = figurePitchAngle(directed, -0.3)
  pitch.step(lean, yaw * 0.8, Math.sqrt(1 - (yaw * 0.8) ** 2), chest, lean - figurePitchAngle(directed, 0))
  const at = (kind: string, x: number, y: number) => { const c = pitch.carryAt({ kind } as any, x, y, { scale: 1, x: 0, y: 0 }); return [c.scale, c.x, c.y] }
  const p = { x: 140, y: 30 }
  pitch.headTravel(p)
  frames.push({
    angle: pitch.angle, active: pitch.active, thrown: pitch.thrown, across: pitch.hipsAcross, down: pitch.hipsDown, ahead: pitch.headAhead,
    head: at('head', 0, 0), neck: at('neck', 145, 90), trunk: at('trunk', 170, 160), hem: at('trunk', 160, 300), foot: at('trunk', 130, 390),
    arm: at('arm', 100, 150), hand: at('arm', 100, 195), travel: [p.x, p.y],
    trunkLag: [turn.trunkLag(120), turn.trunkLag(170), turn.trunkLag(230)], legLag: turn.legLag, armLag: turn.armLag(180, 100), hipsSpeed: turn.hipsSpeed,
  })
}
out.frames = frames
// A turned rotation, lagged.
out.lagged = laggedTurn({ yawSine: Math.sin(0.3), yawCosine: Math.cos(0.3) }, 0.12, { active: true, yawSine: 0, yawCosine: 1 })

// A leg's column: a drawing 20 wide with a strap beside its top, a shoe.
const art = (w: number, h: number, drawn: (x: number, y: number) => boolean) => {
  const pixels = new Uint8ClampedArray(w * h * 4)
  for (let y = 0; y < h; y += 1) for (let x = 0; x < w; x += 1) if (drawn(x, y)) pixels.set([200, 150, 120, 255], (y * w + x) * 4)
  return { width: w, height: h, pixels }
}
const legArt = art(40, 100, (x, y) => (x >= 10 + Math.floor(y / 20) && x < 30 - Math.floor(y / 25)) || (y < 15 && x >= 34 && x < 37))
const legRest = new Float32Array([115, 200, 135, 210, 150, 260, 140, 330, 128, 395, 152, 395])
const leg = bindFigureColumn(legRest, { x: 110, y: 200, w: 40, h: 200 }, legArt, { hipY: 200, groundY: 400, hemY: 250 })!
const shoe = bindFigureColumn(new Float32Array([120, 380, 130, 395, 140, 399]), { x: 115, y: 375, w: 30, h: 25 }, art(30, 25, (x) => x > 3 && x < 27), { hipY: 200, groundY: 400 }, false, true)!
const arm = bindFigureColumn(new Float32Array([95, 110, 100, 150, 104, 190]), { x: 90, y: 100, w: 20, h: 100 }, art(20, 100, (x) => x > 2 && x < 17), undefined, true)!
const rotation = { active: true, yawSine: Math.sin(0.35), yawCosine: Math.cos(0.35) }
const offsets = (column: any, points: Float32Array) => Array.from({ length: points.length / 2 }, (_, v) => figureColumnOffsetX(points[v * 2], v, column, torso, rotation, 0.9))
out.leg = { axis: Array.from(leg.axis), depth: Array.from(leg.depth), round: Array.from(leg.round), trunk: Array.from(leg.trunk!), offsets: offsets(leg, legRest) }
out.shoe = { reach: Array.from(shoe.reach!), offsets: offsets(shoe, new Float32Array([120, 380, 130, 395, 140, 399])) }
out.arm = { offsets: offsets(arm, new Float32Array([95, 110, 100, 150, 104, 190])) }
out.sleeve = [100, 120, 160].map((x) => [figureSleeveOffsetX(x, 7, torso, rotation, 0.9, 0.8), figureSleeveOffsetX(x, 7, torso, rotation, 0.9, 0.8, 101), figureSleeveOffsetX(x, 7, torso, rotation, 0.9, 0.8, 199)])
out.cylinder = [100, 140, 205, 215].map((x) => anime25DTorsoShellOffsetX(x, torso, rotation, 0.9))
// Two legs under a skirt, then under trousers' seat: how each leg's top hands over (legHem, pairHem).
const rgb = (w: number, h: number, colour: number[], drawn: (x: number, y: number) => boolean) => {
  const pixels = new Uint8ClampedArray(w * h * 4)
  for (let y = 0; y < h; y += 1) for (let x = 0; x < w; x += 1) if (drawn(x, y)) pixels.set([...colour, 255], (y * w + x) * 4)
  return { width: w, height: h, pixels }
}
const skin = [230, 190, 170]
const legs = [
  { name: 'legwear-L', role: 'legwear', x: 110, y: 200, w: 40, h: 200, z: 1 },
  { name: 'legwear-R', role: 'legwear', x: 152, y: 200, w: 40, h: 200, z: 1 },
]
const legPoints = new Float32Array(Array.from({ length: 21 }, (_, i) => [130, 200 + i * 10]).flat())
for (const [name, colour] of [['skirt', [180, 40, 60]], ['seat', skin]] as const) {
  const cover = { name: 'bottomwear', role: 'bottomwear', x: 100, y: 180, w: 100, h: 100, z: 2 }
  const layers = [...legs, cover]
  const pixels = new Map<string, any>([
    ['legwear-L', rgb(40, 100, skin, (x) => x >= 4 && x < 36)],
    ['legwear-R', rgb(40, 100, skin, (x) => x >= 4 && x < 36)],
    ['bottomwear', rgb(100, 100, colour as number[], (_, y) => y < 70)],
  ])
  const art = (layer?: any) => pixels.get((layer ?? legs[0]).name)
  const column = bindLimbColumn(legPoints, legs[0] as any, layers as any, art, { hipY: 200, groundY: 400 })!
  out[name] = Array.from(column.trunk!)
}
console.log(JSON.stringify(out))
