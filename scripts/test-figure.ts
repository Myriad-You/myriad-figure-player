// Writes src/fixtures/test-figure/ (manifest.json, atlas.png): a small figure drawn from shapes by this script, so the
// recorder, the native core and the engine plugins have a package to load in CI without anyone's artwork. A bust on
// a 300 × 360 canvas: back hair, top, neck, face, eyes (white, iris, lashes, closed), brows, nose, five mouths and
// front hair, each a layer of its own as an import would cut them, with the anchors and profiles the format asks.
//
//   pnpm exec tsx scripts/test-figure.ts
//
// The same script writes the same bytes (src/anime25drig/frameRecorder.test.ts holds the files to it); the package is
// checked with the player's own validator before it is written.

import { Buffer } from 'node:buffer'
import { mkdirSync, writeFileSync } from 'node:fs'
import process from 'node:process'
import { fileURLToPath } from 'node:url'
import { deflateSync } from 'node:zlib'
import { isPlaybackAnchors, isPlaybackCanvas, isPlaybackLayers, playbackMeshesFit } from '../src/anime25drig/playbackValidation'
import { isAnime25DPlayback, isAnime25DShellProfile } from '../src/anime25drig/types'

type Rgb = readonly [number, number, number]
/** How much of a canvas point a shape covers, 0…1, given the point. */
type Shape = (x: number, y: number) => number

interface LayerSpec {
  name: string
  role: string
  depth: number
  group: 'head' | 'body'
  fade: string | null
  side: 'L' | 'R' | null
  /** Painted in order over each other, each a shape and its colour. */
  paint: Array<[Shape, Rgb]>
  /** The canvas rectangle drawn: x, y, w, h. */
  box: [number, number, number, number]
}

const CANVAS = { width: 300, height: 360 }
const ATLAS = 512
const GUTTER = 8
const SKIN: Rgb = [250, 224, 208]
const SKIN_SHADE: Rgb = [232, 196, 180]
const HAIR: Rgb = [92, 62, 52]
const HAIR_LIGHT: Rgb = [128, 88, 70]
const LINE: Rgb = [58, 38, 40]
const MOUTH: Rgb = [132, 44, 56]
const TONGUE: Rgb = [214, 110, 120]

// Shapes, with a pixel of soft edge for antialiasing (the coverage of a 4 × 4 grid per pixel does the rest).
const ellipse = (cx: number, cy: number, rx: number, ry: number): Shape => (x, y) => (((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1 ? 1 : 0)
const rect = (x0: number, y0: number, x1: number, y1: number): Shape => (x, y) => (x >= x0 && x <= x1 && y >= y0 && y <= y1 ? 1 : 0)
/** The upper (`up`) or lower half of an ellipse's outline, `thick` pixels wide, thinning to its ends. */
function arc(cx: number, cy: number, rx: number, ry: number, thick: number, up: boolean): Shape {
  return (x, y) => {
    if (up ? y > cy : y < cy) return 0
    const d = Math.hypot((x - cx) / rx, (y - cy) / ry)
    const across = Math.min(1, Math.abs(x - cx) / rx)
    const width = thick * (1 - 0.6 * across ** 4) / Math.min(rx, ry)
    return Math.abs(d - 1) <= width / 2 ? 1 : 0
  }
}
const and = (...shapes: Shape[]): Shape => (x, y) => shapes.reduce((c, s) => c * s(x, y), 1)
const not = (shape: Shape): Shape => (x, y) => 1 - shape(x, y)

function eye(side: 'L' | 'R'): LayerSpec[] {
  const cx = side === 'L' ? 118 : 182
  const cy = 140
  const box: [number, number, number, number] = [cx - 24, cy - 20, 48, 40]
  const iris = ellipse(cx, cy + 1, 11, 12)
  return [
    { name: `eyewhite-${side}`, role: 'eyewhite', depth: 1.06, group: 'head', fade: 'eyeOpen', side, paint: [[ellipse(cx, cy, 18, 13), [255, 255, 255]]], box },
    {
      name: `irides-${side}`,
      role: 'irides',
      depth: 1.08,
      group: 'head',
      fade: 'eyeOpen',
      side,
      paint: [[iris, [72, 92, 168]], [ellipse(cx, cy + 3, 8, 8), [48, 60, 128]], [ellipse(cx, cy + 2, 4.5, 5), [24, 24, 48]], [ellipse(cx - 4, cy - 3, 3, 3), [255, 255, 255]]],
      box,
    },
    { name: `eyelash-${side}`, role: 'eyelash', depth: 1.12, group: 'head', fade: 'eyeOpen', side, paint: [[arc(cx, cy + 1, 20, 15, 4, true), LINE]], box },
    { name: `eye-close-${side}`, role: 'eye-close', depth: 1.12, group: 'head', fade: 'eyeClose', side, paint: [[arc(cx, cy + 2, 18, 6, 3.5, false), LINE]], box },
    { name: `eyebrow-${side}`, role: 'eyebrow', depth: 1.14, group: 'head', fade: null, side, paint: [[arc(cx, cy - 22, 20, 7, 3.5, true), HAIR]], box: [cx - 24, cy - 34, 48, 16] },
  ]
}

function mouth(role: string, fade: string, rx: number, ry: number): LayerSpec {
  const box: [number, number, number, number] = [128, 180, 44, 26]
  return {
    name: role,
    role,
    depth: 1.08,
    group: 'head',
    fade,
    side: null,
    paint: [[ellipse(150, 193, rx, ry), MOUTH], [and(ellipse(150, 193 + ry * 0.55, rx * 0.6, ry * 0.45), ellipse(150, 193, rx, ry)), TONGUE]],
    box,
  }
}

const bangs: Shape = (x, y) => (ellipse(150, 92, 86, 62)(x, y) && y <= 98 + 14 * Math.abs(Math.sin(((x - 64) / 172) * 3 * Math.PI)) ? 1 : 0)

const LAYERS: LayerSpec[] = [
  { name: 'back-hair', role: 'back-hair', depth: 0.55, group: 'head', fade: null, side: null, paint: [[ellipse(150, 165, 94, 135), HAIR]], box: [54, 28, 192, 274] },
  {
    name: 'topwear',
    role: 'topwear',
    depth: 0.9,
    group: 'body',
    fade: null,
    side: null,
    paint: [[ellipse(150, 360, 120, 100), [70, 96, 170]], [and(ellipse(150, 270, 34, 26), rect(0, 262, 300, 300)), [238, 238, 246]]],
    box: [28, 258, 244, 102],
  },
  { name: 'neck', role: 'neck', depth: 0.95, group: 'body', fade: null, side: null, paint: [[rect(128, 214, 172, 282), SKIN_SHADE]], box: [124, 210, 52, 76] },
  { name: 'face', role: 'face', depth: 1, group: 'head', fade: null, side: null, paint: [[ellipse(150, 135, 72, 96), SKIN]], box: [74, 35, 152, 202] },
  ...eye('L'),
  ...eye('R'),
  { name: 'nose', role: 'nose', depth: 1.15, group: 'head', fade: null, side: null, paint: [[ellipse(150, 170, 3, 2), SKIN_SHADE]], box: [144, 165, 12, 10] },
  {
    name: 'mouth-close',
    role: 'mouth-close',
    depth: 1.08,
    group: 'head',
    fade: 'mouthClose',
    side: null,
    paint: [[arc(150, 190, 14, 5, 2.5, false), LINE]],
    box: [128, 180, 44, 26],
  },
  mouth('mouth-open', 'mouthOpen', 12, 9),
  mouth('mouth-wide', 'mouthWide', 18, 7),
  mouth('mouth-round', 'mouthRound', 8, 9),
  mouth('mouth-narrow', 'mouthNarrow', 9, 4),
  {
    name: 'front-hair',
    role: 'front-hair',
    depth: 1.28,
    group: 'head',
    fade: null,
    side: null,
    paint: [[bangs, HAIR], [and(bangs, ellipse(120, 60, 30, 10), not(ellipse(120, 62, 26, 7))), HAIR_LIGHT]],
    box: [60, 26, 180, 90],
  },
]

/** A layer's pixels, straight-alpha RGBA, `w` × `h`: its shapes painted over each other at 4 × 4 samples a pixel. */
function paintLayer(spec: LayerSpec): Uint8Array {
  const [bx, by, w, h] = spec.box
  const out = new Uint8Array(w * h * 4)
  for (let py = 0; py < h; py++) {
    for (let px = 0; px < w; px++) {
      // Premultiplied while painting, straight when stored.
      let [r, g, b, a] = [0, 0, 0, 0]
      for (const [shape, colour] of spec.paint) {
        let cover = 0
        for (let sy = 0; sy < 4; sy++) {
          for (let sx = 0; sx < 4; sx++) cover += shape(bx + px + (sx + 0.5) / 4, by + py + (sy + 0.5) / 4)
        }
        cover /= 16
        r = colour[0] * cover + r * (1 - cover)
        g = colour[1] * cover + g * (1 - cover)
        b = colour[2] * cover + b * (1 - cover)
        a = cover + a * (1 - cover)
      }
      const at = (py * w + px) * 4
      if (a > 0) {
        out[at] = Math.round(r / a)
        out[at + 1] = Math.round(g / a)
        out[at + 2] = Math.round(b / a)
        out[at + 3] = Math.round(a * 255)
      }
    }
  }
  return out
}

function crc32(bytes: Uint8Array): number {
  let crc = ~0
  for (const byte of bytes) {
    crc ^= byte
    for (let k = 0; k < 8; k++) crc = crc & 1 ? 0xEDB88320 ^ (crc >>> 1) : crc >>> 1
  }
  return ~crc >>> 0
}

/** An 8-bit RGBA PNG, not interlaced, every row unfiltered: what docs/format.md §7 asks of an atlas. */
function png(width: number, height: number, rgba: Uint8Array): Buffer {
  const chunk = (kind: string, data: Uint8Array) => {
    const body = Buffer.concat([Buffer.from(kind, 'ascii'), data])
    const out = Buffer.alloc(body.length + 8)
    out.writeUInt32BE(data.length, 0)
    body.copy(out, 4)
    out.writeUInt32BE(crc32(body), body.length + 4)
    return out
  }
  const header = Buffer.alloc(13)
  header.writeUInt32BE(width, 0)
  header.writeUInt32BE(height, 4)
  header.set([8, 6, 0, 0, 0], 8)
  const rows = Buffer.alloc((width * 4 + 1) * height)
  for (let y = 0; y < height; y++) rows.set(rgba.subarray(y * width * 4, (y + 1) * width * 4), y * (width * 4 + 1) + 1)
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]), chunk('IHDR', header), chunk('IDAT', deflateSync(rows, { level: 9 })), chunk('IEND', new Uint8Array())])
}

/** Shelves, tallest first, with a gutter round every cut (docs/format.md §7). */
function pack(specs: LayerSpec[]): Map<string, [number, number]> {
  const places = new Map<string, [number, number]>()
  const order = [...specs].sort((a, b) => b.box[3] - a.box[3] || a.name.localeCompare(b.name))
  let [x, y, shelf] = [GUTTER, GUTTER, 0]
  for (const spec of order) {
    const [, , w, h] = spec.box
    if (x + w + GUTTER > ATLAS) {
      x = GUTTER
      y += shelf + GUTTER
      shelf = 0
    }
    if (y + h + GUTTER > ATLAS) throw new Error('the test figure does not fit its atlas')
    places.set(spec.name, [x, y])
    x += w + GUTTER
    shelf = Math.max(shelf, h)
  }
  return places
}

/** The test figure's files: its manifest.json and atlas.png, as they are written. */
export function makeTestFigure(): { manifest: string, atlas: Buffer } {
  const places = pack(LAYERS)
  const atlas = new Uint8Array(ATLAS * ATLAS * 4)
  const layers = LAYERS.map((spec, z) => {
    const [x, y] = places.get(spec.name)!
    const [bx, by, w, h] = spec.box
    const pixels = paintLayer(spec)
    for (let row = 0; row < h; row++) atlas.set(pixels.subarray(row * w * 4, (row + 1) * w * 4), ((y + row) * ATLAS + x) * 4)
    return {
      name: spec.name,
      role: spec.role,
      z,
      depth: spec.depth,
      group: spec.group,
      phys: null,
      fade: spec.fade,
      side: spec.side,
      x: bx,
      y: by,
      w,
      h,
      atlas: { x: x / ATLAS, y: y / ATLAS, w: w / ATLAS, h: h / ATLAS },
      strands: [],
    }
  })

  // Every mouth material has a silhouette (the maniac's too, though this figure draws none), and every pair a bridge.
  const MOUTHS: Array<[string, number, number]> = [['mouthClose', 28, 10], ['mouthOpen', 24, 18], ['mouthWide', 36, 14], ['mouthRound', 16, 18], ['mouthNarrow', 18, 8], ['mouthManiac', 36, 20]]
  const silhouettes = MOUTHS.map(([material, width, height]) => ({ material, centerX: 150, centerY: 193, width, height, leftCornerY: 193, rightCornerY: 193, fillRatio: 0.7, aperture: material === 'mouthClose' ? 0 : 0.6 }))
  const bridges = MOUTHS.flatMap(([first], i) => MOUTHS.slice(i + 1).map(([second]) => ({ first, second, widthScale: 1, heightScale: 1, neutralization: 0, centerOffsetX: 0, centerOffsetY: 0 })))

  const playback = {
    kind: 'anime-2.5d-rig',
    version: 7,
    engine: 'Anime2.5DRig',
    engineUrl: 'https://github.com/852wa/Anime2.5DRig',
    license: 'MIT',
    copyright: 'Copyright (c) 2026 hakoniwa',
    pixelCanvas: CANVAS,
    layers,
    anchors: {
      face: { x0: 78, y0: 39, x1: 222, y1: 231, cx: 150, cy: 135 },
      mouth: { x0: 130, y0: 184, x1: 170, y1: 202, cx: 150, cy: 193 },
      eyeL: { x0: 98, y0: 126, x1: 138, y1: 154, icx: 118, icy: 141, closeY: 146 },
      eyeR: { x0: 162, y0: 126, x1: 202, y1: 154, icx: 182, icy: 141, closeY: 146 },
      neckPivot: { x: 150, y: 240 },
      neckTop: 226,
      neckBottom: 272,
      bodyPivot: { x: 150, y: 345 },
      faceScale: 0.45,
    },
    mouthProfile: { version: 1, source: 'alpha-contour', silhouettes, bridges },
    chestProfile: { version: 2, enabled: true, source: 'geometry-fallback', centerX: 150, centerY: 320, radiusX: 60, radiusY: 45, visibleScale: 0.5, motionScale: 1, frequencyScale: 1, supportScale: 0.45, garmentMotionScale: 0.65, confidence: 0 },
    shellProfile: {
      version: 1,
      source: 'anchor-derived',
      enabled: true,
      blend: 0.5,
      head: { centerX: 150, centerY: 125, radiusX: 75, radiusY: 92, radiusZ: 56 },
      faceProfile: { enabled: true, startY: 36, endY: 234, points: [{ v: 0.06, z: 0.1 }, { v: 0.42, z: 0.1 }, { v: 0.62, z: 0.1 }, { v: 0.78, z: 0.1 }, { v: 0.97, z: 0.1 }] },
      hair: { centerX: 150, centerY: 118, radiusX: 86, radiusY: 100, radiusZ: 58, frontGap: 0.18, frontBulge: 1, backDepth: 0.35, crownRound: 0, hairlinePin: { enabled: true, mode: 'strand-roots', centerX: 0, centerY: -0.45, halfWidth: 1.1, halfHeight: 0.32, feather: 0.06 } },
      torso: { enabled: true, blend: 0.5, centerX: 150, radiusX: 120, radiusZ: 75 },
    },
  }

  if (!isAnime25DPlayback(playback)) {
    // Which block fails, where the validator says only no.
    const checks: Record<string, boolean> = {
      canvas: isPlaybackCanvas(playback.pixelCanvas),
      layers: isPlaybackLayers(playback.layers),
      anchors: isPlaybackAnchors(playback.anchors),
      shell: isAnime25DShellProfile(playback.shellProfile, CANVAS.width, CANVAS.height),
      meshes: playbackMeshesFit(playback as never, playback.shellProfile as never),
    }
    throw new Error(`the test figure is not a package the player reads: ${JSON.stringify(checks)}`)
  }

  const manifest = {
    schemaVersion: 1,
    sourceMasterAssetId: 'test-figure',
    textures: [{ id: 'atlas', url: 'atlas.png', width: ATLAS, height: ATLAS }],
    anime25dPlayback: playback,
  }
  return { manifest: `${JSON.stringify(manifest, null, 2)}\n`, atlas: png(ATLAS, ATLAS, atlas) }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const { manifest, atlas } = makeTestFigure()
  const dir = new URL('../src/fixtures/test-figure/', import.meta.url)
  mkdirSync(dir, { recursive: true })
  writeFileSync(new URL('manifest.json', dir), manifest)
  writeFileSync(new URL('atlas.png', dir), atlas)
}
