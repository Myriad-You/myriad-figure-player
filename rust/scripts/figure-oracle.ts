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
import { Anime25DAccessoryGlints, glintEnvelope, glintStarPixels } from './anime25drig/accessoryGlint'
import { findAccessoryGlintSpots, placeInMesh } from './anime25drig/accessoryGlintSpots'
import { clearHiddenTemples } from './anime25drig/hiddenSkin'
import { isPieceId, layerMount } from './anime25drig/layerMount'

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
{
  // accessoryGlintSpots.ts and accessoryGlint.ts: the highlights found on a piece's pixels (straight, as read off the
  // atlas), the glint's course and star, where a point is held in a mesh, and the glints a figure of four pieces makes
  // over 40 seconds at 30 frames a second, still and then turning. Bytes as base64.
  const DARK = [70, 40, 110]
  const piece = (w: number, h: number, dabs: Array<[number, number]>, size = 3, paint?: (x: number, y: number) => number[] | null, alpha?: (x: number, y: number) => number) => {
    const pixels = new Uint8ClampedArray(w * h * 4)
    for (let y = 0; y < h; y += 1) {
      for (let x = 0; x < w; x += 1) {
        const inDab = dabs.some(([dx, dy]) => x >= dx && x < dx + size && y >= dy && y < dy + size)
        const rgb = inDab ? [250, 250, 252] : (paint?.(x, y) ?? DARK)
        pixels.set([...rgb, alpha ? alpha(x, y) : 255], (y * w + x) * 4)
      }
    }
    return { pixels, width: w, height: h }
  }
  const dots: Array<[number, number]> = []
  for (let y = 6; y < 34; y += 9) for (let x = 6; x < 34; x += 9) dots.push([x, y])
  // A gem drawn as a painter would: a soft round edge, shaded, a bright dab with a falloff and a fainter second one.
  const gem = piece(52, 46, [], 3, (x, y) => {
    const shine = Math.max(0, 1 - Math.hypot(x - 18.3, y - 15.6) / 3.2) + 0.8 * Math.max(0, 1 - Math.hypot(x - 36.2, y - 30.4) / 2.4)
    const base = [90 + ((x * 37 + y * 11) % 23), 60 + ((x * 5 + y * 17) % 19), 140 + ((x + y * 3) % 29)]
    return base.map((c) => Math.round(c + (255 - c) * Math.min(1, shine * 1.4)))
  }, (x, y) => Math.round(255 * Math.max(0, Math.min(1, (22 - Math.hypot((x - 26) / 1.05, (y - 23) * 1.08)) / 3))))
  const pieces: Array<[{ role: string, x: number, y: number, w: number, h: number }, ReturnType<typeof piece>]> = [
    [{ role: 'earwear', x: 100, y: 200, w: 80, h: 80 }, piece(40, 40, [[19, 19]])],
    [{ role: 'earwear', x: 100, y: 200, w: 80, h: 80 }, piece(40, 40, [[8, 8], [28, 28], [8, 28]])],
    [{ role: 'headwear', x: 100, y: 200, w: 80, h: 80 }, piece(40, 40, dots)],
    [{ role: 'headwear', x: 100, y: 200, w: 80, h: 80 }, piece(40, 40, dots.slice(0, 3))],
    [{ role: 'earwear', x: 100, y: 200, w: 80, h: 80 }, piece(40, 40, [[8, 8]], 4, (x, y) => (x >= 28 && x < 30 && y >= 28 && y < 30 ? [235, 235, 238] : null))],
    [{ role: 'earwear', x: 100, y: 200, w: 80, h: 80 }, piece(40, 40, [], 3, (x, y) => (x >= 16 && x < 24 && y >= 16 && y < 24 && (x < 18 || y < 18) ? [250, 250, 252] : null))],
    [{ role: 'earwear', x: 100, y: 200, w: 80, h: 80 }, piece(40, 40, [[17, 17]], 5)],
    [{ role: 'earwear', x: 100, y: 200, w: 80, h: 80 }, piece(40, 40, [[10, 10]], 12)],
    [{ role: 'neckwear', x: 311.5, y: 702.25, w: 77.3, h: 61.9 }, gem],
    [{ role: 'hair', x: 100, y: 200, w: 80, h: 80 }, piece(40, 40, [[19, 19]])],
  ]
  const spots = pieces.map(([source, image]) => ({ source, width: image.width, height: image.height, pixels: Buffer.from(image.pixels).toString('base64'), spots: findAccessoryGlintSpots(source, image) }))
  const envelope = Array.from({ length: 52 }, (_, i) => { const t = (i - 1) / 100; const e = glintEnvelope(t); return [t, e.strength, e.size] })
  const star = glintStarPixels()
  const alpha = Uint8Array.from({ length: 64 * 64 }, (_, i) => star[i * 4 + 3]!)
  // A square of two triangles and a fan, and points inside, on an edge and outside them.
  const square = { rest: [0, 0, 10, 0, 0, 10, 10, 10], indices: [0, 1, 2, 2, 1, 3] }
  const fan = { rest: [50, 50, 60, 48, 63, 57, 55, 64, 46, 58, 50, 50], indices: [0, 1, 2, 0, 2, 3, 0, 3, 4, 5, 5, 5] }
  const points = [[7, 6], [10.5, 5], [5, 5], [0, 0], [-3, 12], [56, 55], [70, 70], [48.5, 49.25]]
  const places = [square, fan].map((mesh) => ({ ...mesh, places: points.map(([x, y]) => placeInMesh(Float32Array.from(mesh.rest), Uint16Array.from(mesh.indices), x!, y!)) }))
  // Four pieces on a square, each turned and moved by its own transform, the first two's vertices bent in their own
  // frame too (`bend`: where a step across and a step down go, as her head's keys bend one) while the star stays square
  // there, its multiply and opacity as the frame has them; still for 12 seconds, then swinging a face's width back and
  // forth each second; the clock then set back.
  const REST = Float32Array.of(0, 0, 10, 0, 0, 10, 10, 10)
  const INDICES = Uint16Array.of(0, 1, 2, 2, 1, 3)
  const fake = () => new Proxy({}, { get: (_, key) => (typeof key === 'string' && /^[A-Z_0-9]+$/.test(key) ? 0 : () => ({})) }) as any
  const four = [
    { name: 'recovered-earwear', role: 'earwear', angle: 0.2, at: [300, 200], bend: [0.75, 0.125, -0.25, 1.25], opacity: 1, multiply: [1, 0.9, 0.8], spots: [{ x: 5, y: 5, radius: 1.2, color: [0.98, 0.97, 1], score: 10 }] },
    { name: 'recovered-earwear-2', role: 'earwear', angle: -0.1, at: [420, 205], bend: [1, 0, 0.5, 0.5], opacity: 0.85, multiply: [1, 1, 1], spots: [{ x: 3, y: 4, radius: 0.8, color: [1, 1, 1], score: 6 }, { x: 8, y: 7.5, radius: 2.5, color: [0.9, 0.92, 0.95], score: 4.5 }] },
    { name: 'headwear', role: 'headwear', angle: 0, at: [250, 80], opacity: 1, multiply: null, spots: [{ x: 6, y: 2, radius: 3, color: [1, 0.95, 0.9], score: 14 }] },
    { name: 'neckwear', role: 'neckwear', angle: 0.05, at: [360, 330], opacity: 0.02, multiply: [0.7, 0.7, 0.75], spots: [{ x: 5, y: 9.5, radius: 0.4, color: [0.95, 0.95, 0.95], score: 8 }] },
  ]
  const layers = four.map((p) => ({
    source: { name: p.name, role: p.role, atlas: { x: 0.1, y: 0.2, w: 0.05, h: 0.04 } },
    rest: REST.slice(), deformed: REST.slice(), indices: INDICES, vao: {}, frameOpacity: p.opacity,
    frameMultiply: p.multiply ? Float32Array.from(p.multiply) : undefined,
    layerTransform: Float32Array.of(Math.cos(p.angle) * 1.5, Math.sin(p.angle) * 1.5, 0, -Math.sin(p.angle) * 1.5, Math.cos(p.angle) * 1.5, 0, p.at[0]!, p.at[1]!, 1),
    behindFace: 0, glintSpots: p.spots,
  })) as any[]
  const glints = new Anime25DAccessoryGlints(fake(), {} as WebGLProgram, layers, 100)
  const shown: unknown[] = []
  const times: number[] = []
  // A frame without a time while a glint shows: it stays as it was.
  for (let frame = 0; frame <= 40 * 30; frame += 1) times.push(...(frame === 168 ? [Number.NaN] : []), frame / 30)
  times.push(Number.NaN, 3, 3 + 1 / 30)
  for (let frame = 1; frame <= 12 * 30; frame += 1) times.push(3 + 1 / 30 + frame / 30)
  for (const [step, time] of times.entries()) {
    const shift = time > 12 && time <= 40 ? 50 * Math.sin((time - 12) * Math.PI) : 0
    for (const [index, layer] of layers.entries()) {
      const [a, b, c, d] = four[index]!.bend ?? [1, 0, 0, 1]
      for (let i = 0; i < REST.length; i += 2) {
        layer.deformed[i] = a! * REST[i]! + c! * REST[i + 1]! + shift
        layer.deformed[i + 1] = b! * REST[i]! + d! * REST[i + 1]!
      }
    }
    glints.update(time)
    for (const [index, layer] of layers.entries()) {
      const f = layer.followers?.[0]
      if (!f) continue
      const m = layer.layerTransform
      const p = f.vao === undefined ? [] : Array.from((glints as any).pieces.find((x: any) => x.layer === layer).positions as Float32Array)
      const corners: number[] = []
      for (let i = 0; i < 8; i += 2) corners.push(m[0] * p[i]! + m[3] * p[i + 1]! + m[6], m[1] * p[i]! + m[4] * p[i + 1]! + m[7])
      shown.push({ step, index, opacity: f.frameOpacity, multiply: Array.from(f.frameMultiply as Float32Array), corners })
    }
  }
  out.glint = { spots, envelope, star: Buffer.from(alpha).toString('base64'), places, run: { four, faceWidth: 100, times: times.map((t) => (Number.isNaN(t) ? null : t)), shown } }
}
{
  // clearHiddenTemples: a face drawn out under side locks to the skull's outline, at two scales and three eye heights.
  let seed = 7
  const random = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648)
  const picture = (width: number, height: number, alpha: (u: number, v: number) => number, tone: number[]) => {
    const pixels = new Uint8ClampedArray(width * height * 4)
    for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
      const p = (y * width + x) * 4, a = alpha((x + 0.5) / width, (y + 0.5) / height)
      for (let c = 0; c < 3; c++) pixels[p + c] = tone[c]! + Math.floor(random() * 24) - Math.floor((y / height) * 30)
      pixels[p + 3] = a <= 0 ? 0 : a >= 1 ? 255 : Math.round(a * 255)
    }
    return { width, height, pixels }
  }
  const head = (u: number, v: number) => ((u - 0.5) / 0.48) ** 2 + ((v - 0.55) / 0.52) ** 2 < 1 ? 1 : ((u - 0.5) / 0.5) ** 2 + ((v - 0.55) / 0.54) ** 2 < 1 ? 0.6 : 0
  const lock = (edge: number) => (u: number, v: number) => { const d = Math.abs(u - edge) - 0.55 * (1 - 0.7 * v); return d < 0 ? 1 : d < 0.05 ? 0.92 : d < 0.12 ? 0.4 : 0 }
  const cases: unknown[] = []
  for (const [faceW, faceH, width, height] of [[120, 160, 60, 80], [97, 131, 97, 131], [150, 190, 64, 77]] as const) {
    const face = { x: 100, y: 50, w: faceW, h: faceH }
    const image = picture(width, height, head, [236, 204, 188])
    const covers = [
      { layer: { x: 90, y: 40, w: faceW * 0.45, h: faceH * 0.8 }, image: picture(31, 47, lock(0.15), [60, 40, 50]) },
      { layer: { x: 100 + faceW * 0.6, y: 44, w: faceW * 0.45, h: faceH * 0.75 }, image: picture(29, 45, lock(0.85), [60, 40, 50]) },
      { layer: { x: 100 + faceW * 0.3, y: 46, w: faceW * 0.4, h: faceH * 0.2 }, image: picture(17, 9, () => 1, [70, 50, 60]) },
    ]
    for (const eyeShare of [0.25, 0.42, 0.6]) {
      const eyeL = { x0: 100 + faceW * 0.3, y0: 50 + faceH * eyeShare }
      const eyeR = { x1: 100 + faceW * 0.7, y0: 50 + faceH * (eyeShare + 0.01) }
      const got = clearHiddenTemples(face, image, covers, eyeL, eyeR)
      cases.push({
        face, eyeL, eyeR,
        image: { width, height, pixels: Buffer.from(image.pixels).toString('base64') },
        covers: covers.map(({ layer, image }) => ({ layer, width: image.width, height: image.height, pixels: Buffer.from(image.pixels).toString('base64') })),
        out: got ? Buffer.from(got.pixels).toString('base64') : null,
      })
    }
  }
  out.temples = cases
}

// What a piece is worn on (layerMount.ts): which values it reads on which layers, and which layers each holds.
{
  const values: unknown[] = [
    'front-hair', 'back-hair', 'face', 'ears@l', 'ears@r', 'neck', 'torso', 'waist', 'handwear@l', 'handwear@r', 'legwear@l',
    'legwear@r', 'footwear@l', 'footwear@r', 'ears', 'hair', 'toString', '__proto__', 'constructor',
    'headwear', 'earwear', 'neckwear', 'topwear', 'bottomwear', 'legwear', 'footwear', 'objects', 'handwear', 'eyewear',
    'headwear:ribbon', 'headwear:big-ribbon', 'headwear:ribbon-2', 'headwear:ribbon-l', 'headwear:ribbon@l', 'earwear:pearl@r',
    'handwear:glove@l', 'handwear:glove', 'objects:a', 'objects:copy', 'objects:my-copy', 'objects:a-left', 'objects:top-hat',
    'objects:Ribbon', 'objects:-a', 'objects:a--b', 'objects:a-', 'objects:', 'objects:a@x', 'objects:a@l@r', 'eyewear:glasses',
    'wings:a', 'skin', 'skin:neckline', 'skin:neck-2',
    'objects:' + 'a'.repeat(32), 'objects:' + 'a'.repeat(33), 'objects:' + 'a'.repeat(32) + '@l', 'objects:a:b', '',
    7, null, ['face'], { face: 1 },
  ]
  const kinds = [
    { role: 'headwear', fade: null, phys: null }, { role: 'earwear' }, { role: 'objects', fade: 'armVariant' },
    { role: 'arm-variant', fade: 'armVariant' }, { role: 'unknown' }, { role: 'headwear', fade: 'blush' },
    { role: 'headwear', phys: 'hair' }, { role: 'topwear' }, { role: 'front-hair' }, { role: 'wings', fade: '' },
  ]
  const hosts = [
    { name: 'front-hair-2', role: 'front-hair', side: null }, { name: 'ears-L', role: 'ears', side: 'L' },
    { name: 'ears-R', role: 'ears', side: 'R' }, { name: 'ears', role: 'ears', side: null }, { name: 'top', role: 'topwear', side: null },
    { name: 'skirt', role: 'bottomwear', side: null }, { name: 'glove-L', role: 'handwear', side: 'L' },
    { name: 'headwear:ribbon', role: 'headwear', side: null }, { name: 'headwear:ribbon.knot', role: 'headwear', side: null },
    { name: 'headwear:ribbons', role: 'headwear', side: null }, { name: 'earwear:pearl@r', role: 'earwear', side: 'R' },
    { name: 'pearl', role: 'earwear', side: null }, { name: 'hat', role: 'headwear', side: null }, { name: 'objects:a', role: 'objects', side: null },
    { name: 'neck-patch', role: 'skin', side: null }, { name: 'skin:neckline.edge', role: 'skin', side: null },
    { name: 'eyewear:glasses.lens', role: 'eyewear', side: null },
  ]
  out.mount = {
    pieces: values.filter((v): v is string => typeof v === 'string').map(v => [v, isPieceId(v)]),
    reads: kinds.flatMap(kind => values.map(mount => {
      const got = layerMount({ ...kind, mount })
      return { layer: { ...kind, mount }, mount: got && { name: got.name, roles: got.roles, holds: hosts.map(h => got.holds(h)) } }
    })),
    hosts,
  }
}
console.log(JSON.stringify(out))
