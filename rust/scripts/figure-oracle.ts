// Reference values from the TypeScript player's own runtime for the native ports (rust/, swift/): the standing figure
// (`rust/src/pitch.rs`, `columns.rs`, `torso.rs`) and each piece carried over since (blink, …). Run from the repository root:
// `cp rust/scripts/figure-oracle.ts src/ && pnpm exec tsx src/figure-oracle.ts > rust/fixtures/figure-oracle.json; rm src/figure-oracle.ts`.
import { FigurePitch, figurePitchAngle, figurePitchRest } from './anime25drig/figurePitch'
import { FigureTurn, laggedTurn } from './anime25drig/figureTurn'
import { bindFigureColumn, bindLimbColumn, figureColumnOffsetX } from './anime25drig/figureColumns'
import { figureSleeveOffsetX, anime25DTorsoShellOffsetX } from './anime25drig/torsoDeformation'
import { blinkInterval, stepAnime25DBlink } from './anime25drig/driverComposition'
import { IDENTITY_DRIVER } from './anime25drig/driver'
import { Anime25DIrisRebound } from './anime25drig/irisRebound'
import { bindAnime25DEyeFeature, deformAnime25DEyeFeaturePoint } from './anime25drig/layerDeformation'
import { createAnime25DOpacityFrame, fadeOpacityFromFrame, writeAnime25DOpacityFrame } from './anime25drig/mouthRuntime'
import { resolveLayerGrid } from './anime25drig/layerGrid'
import { Anime25DFaceFrames, browOverHair } from './anime25drig/faceFrames'
import { makeFigureLightAtlas } from './anime25drig/lightAtlas'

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
// The blink clock (driverComposition): its draws taken in turn from `draws`; the lids' target goes drowsy, then wide;
// a sticker face holds the eyes a while, the automation is off a while, and frames come uneven now and then.
{
  const draws = [0.03, 0.97, 0.5, 0.1, 0.17, 0.9, 0.62, 0.01, 0.4, 0.75, 0.2, 0.05]
  let k = 0
  const random = () => draws[k++ % draws.length]
  const state: any = { activeSeconds: -1, nextAtSeconds: 1.8 }
  const frames: unknown[] = []
  let t = 0
  for (let i = 0; i < 1800; i += 1) {
    const dt = i % 97 === 0 ? 0.05 : i % 13 === 0 ? 1 / 30 : 1 / 60
    t += dt
    const lid = i < 700 ? 1 : i < 1200 ? 0.35 : 0.9
    const target = { ...IDENTITY_DRIVER, lidL: lid, lidR: lid * 0.95, eyeWide: i < 1300 ? 0 : 1 }
    stepAnime25DBlink(target, state, t, dt, !(i >= 450 && i < 520), i >= 300 && i < 380, random)
    frames.push([t, dt, lid, target.eyeWide, i >= 450 && i < 520 ? 0 : 1, i >= 300 && i < 380 ? 1 : 0, target.lidL, target.lidR, state.activeSeconds, state.nextAtSeconds])
  }
  out.blink = { draws, frames }
  out.blinkInterval = [-1, 0, 0.001, 0.25, 0.5, 0.75, 0.999, 1, 2, Number.NaN].flatMap(draw =>
    [[1, 1, 0], [0.4, 0.5, 0], [1, 1, 1], [0.2, 0.2, 0.6]].map(([l, r, w]) =>
      [Number.isNaN(draw) ? null : draw, l, r, w, blinkInterval(draw, { ...IDENTITY_DRIVER, lidL: l, lidR: r, eyeWide: w })]))
}
// The eyes (#19, #21, #23): the iris's rebound over a run of blinks, widenings and darting looks; the eye layers'
// points under a range of expressions and rebounds; the eye layers' opacity as drawn eyes take hers; an iris's grid.
{
  const rebound = new Anime25DIrisRebound()
  const frames: unknown[] = []
  for (let i = 0; i < 400; i += 1) {
    const dt = i % 37 === 0 ? 1 / 30 : 1 / 60
    const t = i / 60
    const open = i % 90 < 6 ? Math.abs(i % 90 - 3) / 3 : 1
    const wide = i >= 150 && i < 230 ? 1 : i >= 230 && i < 260 ? 0.4 : 0
    const gazeX = i >= 280 && i < 300 ? 0.8 : i >= 300 && i < 330 ? -0.6 : 0.1 * Math.sin(t)
    const gazeY = i >= 320 && i < 350 ? 0.5 : 0
    const suppressed = i >= 360 && i < 375
    rebound.step(dt, open, wide, gazeX, gazeY, suppressed)
    frames.push([dt, open, wide, gazeX, gazeY, suppressed ? 1 : 0, rebound.x, rebound.y, rebound.swell, rebound.highlightX, rebound.highlightY, rebound.highlightScale])
  }
  out.irisRebound = frames
  const eye = { x0: 100, x1: 140, y0: 100, y1: 120, icx: 120, icy: 110, closeY: 114 }
  const layers = [
    { name: 'eyewhite-L', role: 'eyewhite', side: 'L', fade: 'eyeOpen', x: 100, y: 100, w: 40, h: 20 },
    { name: 'eyelash-R', role: 'eyelash', side: 'R', fade: 'eyeOpen', x: 98, y: 96, w: 44, h: 28 },
    { name: 'irides-L', role: 'irides', side: 'L', fade: 'eyeOpen', x: 110, y: 100, w: 20, h: 20 },
    { name: 'irides-highlight-L', role: 'irides', side: 'L', fade: 'eyeOpen', x: 112, y: 102, w: 8, h: 8 },
    { name: 'eye-close-L', role: 'eye-close', side: 'L', fade: 'eyeClose', x: 100, y: 104, w: 40, h: 14 },
    { name: 'eyebrow-R', role: 'eyebrow', side: 'R', fade: null, x: 100, y: 86, w: 40, h: 8 },
  ]
  const expressions = [
    {},
    { lidL: 0.6, lidR: 0.3, eyeSmile: 0.5 },
    { eyeSmile: 1, irisScale: 1.1, gazeX: 0.4, gazeY: -0.3 },
    { eyeWide: 1, gazeX: -0.7 },
    { lidL: 0.15, lidR: 0.9, eyeSmile: 0.8, eyeScaleL: 1.2, eyeCY: 0.3, eyeCAng: -0.4 },
    { eyeDizzy: 0.25, browLift: 0.6, browTiltL: 0.3, browTiltR: -0.2, browTilt: 0.5 },
    { eyeCry: 0.5, lidL: 0.9 },
    { silly: 0.9, maniac: 0.5, eyeWide: 0.4, eyeSmile: 0.3 },
  ]
  const rebounds = [
    { x: 1, y: 1 },
    { x: 1.04, y: 1.08, swell: 0.2, highlightX: 0.03, highlightY: -0.1, highlightScale: 1.15 },
    { x: 0.98, y: 0.97, swell: -0.5, highlightX: -0.01, highlightY: 0.02, highlightScale: 0.9 },
  ]
  const points: number[][] = []
  for (let y = 84; y <= 128; y += 4) for (let x = 96; x <= 144; x += 4) points.push([x, y])
  const cases: unknown[] = []
  for (const layer of layers) for (const expression of expressions) for (const iris of rebounds) {
    const driver = { ...IDENTITY_DRIVER, ...expression }
    const input = bindAnime25DEyeFeature(layer as any, eye, 1.2, driver)!
    cases.push({ layer: layer.name, expression, iris, points: points.map(([x, y]) => { const p = { x, y }; deformAnime25DEyeFeaturePoint(p, input, iris); return [p.x, p.y] }) })
  }
  out.eyePoints = { eye, faceScale: 1.2, layers, points, cases }
  const fades = [['eyeOpen', 'L'], ['eyeOpen', 'R'], ['eyeClose', 'L'], ['eyeClose', 'R'], ['eyeDizzy', 'L'], ['eyeCry', 'L'], ['eyeSqueeze', 'R'], ['eyeSilly', 'L'], ['lovestruckHeart', 'L'], ['lovestruckFace', null], ['maniacEyeShadow', null], ['angerMark', null], ['speechlessSweat', null], ['accentSparkle', null], [null, null]]
  const drivers = [{}, { eyeDizzy: 0.3 }, { eyeDizzy: 0.45 }, { eyeDizzy: 0.7 }, { eyeCry: 0.42, lidL: 0.8 }, { eyeSqueeze: 0.6, eyeEase: 0.5 }, { silly: 0.5, maniac: 0.2 }, { silly: 1 }, { lovestruck: 0.7, lidL: 0.3 }, { maniac: 0.6, anger: 1 }, { speechless: 0.8, anger: 0.2, accentSparkle: 0.5 }, { lidL: 0.1, lidR: 0.4, eyeEase: 0.2 }]
  const frame = createAnime25DOpacityFrame()
  out.eyeOpacity = { fades, cases: drivers.map(d => {
    writeAnime25DOpacityFrame(frame, { ...IDENTITY_DRIVER, ...d }, 'mouthClose')
    return { driver: d, opacity: fades.map(([fade, side]) => fadeOpacityFromFrame({ fade, side } as any, frame)) }
  }) }
  const face = { x0: 90, x1: 210, y0: 60, y1: 200, cx: 150, cy: 130 }
  out.irisGrid = [[20, 20], [8, 8], [60, 50], [200, 160], [3, 3]].flatMap(([w, h]) => [true, false].map(iris => {
    const source = { name: 'irides-L', role: 'irides', group: 'head', side: iris ? 'L' : null, fade: 'eyeOpen', x: 110, y: 100, w, h } as any
    const grid = resolveLayerGrid({ source, canvasWidth: 300, face, layerZ: 0 }, false)
    return [w, h, iris ? 1 : 0, grid.baseCols, grid.baseRows]
  }))
  // Brows through the bangs (#21): how far for each look, and eased in time over a run of frames.
  const eased = { browShown: 0, browShownAt: null }
  const shown = (Anime25DFaceFrames.prototype as any).browOverHairShown
  const brows: unknown[] = []
  let time = 0
  for (let i = 0; i < 160; i += 1) {
    time += i % 23 === 0 ? 0.3 : 1 / 60
    const look = { browLift: i < 40 ? 0.1 : i < 70 ? 0.7 : i < 100 ? -0.3 : 0, browTilt: i >= 120 && i < 130 ? 0.4 : 0, browTiltL: i >= 100 && i < 110 ? 0.25 : 0, browTiltR: i >= 140 ? -0.6 : 0 }
    const target = browOverHair(look)
    brows.push([time, look.browLift, look.browTilt, look.browTiltL, look.browTiltR, target, shown.call(eased, target, time)])
  }
  out.browOverHair = brows
}
{
  // The light atlas (docs/light.md §7) of a small atlas: overlapping layers, a face, a feature the light passes
  // through, one under 2 texels, one partly off the atlas, thin alpha and a missing depth. Bytes as base64.
  const width = 120
  const height = 90
  const pixels = new Uint8ClampedArray(width * height * 4)
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const i = (y * width + x) * 4
      const blob = Math.hypot((x - 40) / 30, (y - 40) / 28) < 1 || Math.hypot((x - 88) / 22, (y - 52) / 30) < 1
      pixels[i] = (x * 7) & 255
      pixels[i + 1] = (y * 5) & 255
      pixels[i + 2] = (x + y) & 255
      pixels[i + 3] = blob ? (x * 13 + y * 7) % 3 === 0 ? 100 : 180 + ((x * 3 + y) % 76) : 0
    }
  }
  const layers = [
    { atlas: { x: 0.05, y: 0.08, w: 0.55, h: 0.8 }, role: 'face', depth: 1 },
    { atlas: { x: 0.3, y: 0.1, w: 0.5, h: 0.6 }, role: 'front-hair', depth: 1.28 },
    { atlas: { x: 0.2, y: 0.3, w: 0.2, h: 0.2 }, role: 'eyewhite', depth: 1.1 },
    { atlas: { x: 0.6, y: 0.2, w: 0.5, h: 0.9 }, role: 'body' },
    { atlas: { x: 0.9, y: 0.9, w: 0.01, h: 0.3 }, role: 'hair', depth: 0.7 },
    { atlas: null, role: 'neck' },
  ]
  out.lightAtlas = { width, height, pixels: Buffer.from(pixels).toString('base64'), layers, out: Buffer.from(makeFigureLightAtlas(pixels, width, height, layers)).toString('base64') }
}
console.log(JSON.stringify(out))
