// Reference values from the TypeScript player for rust/src/garment_outline.rs and rust/src/garment_mesh.rs: a
// garment meshed along what is drawn (src/anime25drig/garmentOutline.ts, garmentMesh.ts; docs/format.md §5.12).
//
// - `atan2`: `Math.atan2` as this runtime computes it (the outline's turns are measured with it).
// - `chamfer`, `loops`, `resampled`, `delaunay`: each step of the outline on small drawings.
// - `meshes`: `buildGarmentMesh` on painted drawings (each kept as a PNG, base64), every vertex and triangle.
// - `figures`: the player itself (`FigurePlayer`, in Chromium) on the packages in the repository, each garment's
//   mesh as bound (vertices at rest to the bit, triangles), and frames of it driven as rust/scripts/frame-oracle.ts
//   drives it (`frames` at `dt`, `switches` set; the opacity and vertices of every layer of her body at each sampled
//   frame). Some are a package changed (`edit`, laid over its playback: `layers` by name) or repainted (`atlas`, the
//   PNG it was given, base64), and bound only (no `frames`).
//
// Run from the repository root, with Chromium from `pnpm exec playwright install chromium`:
//
//   pnpm exec tsx rust/scripts/garment-oracle.ts > rust/fixtures/garment-oracle.json

import { readFileSync } from 'node:fs'
import process from 'node:process'
import { deflateSync, inflateSync } from 'node:zlib'
import { build } from 'esbuild'
import { chromium } from 'playwright'
import { buildGarmentMesh, delaunay } from '../../src/anime25drig/garmentMesh'
import { chamfer, resampleClosed, simplifyClosed, traceLoops } from '../../src/anime25drig/garmentOutline'

let seed = 20261214
const random = () => {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
  return seed / 2 ** 32
}

interface Art { pixels: Uint8ClampedArray, width: number, height: number }
type Paint = (x: number, y: number) => readonly number[] | null

/** A w×h layer painted by `paint`: [r, g, b, a] or null for clear. */
function art(w: number, h: number, paint: Paint): Art {
  const pixels = new Uint8ClampedArray(w * h * 4)
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const c = paint(x, y)
      if (c) pixels.set(c, (y * w + x) * 4)
    }
  }
  return { pixels, width: w, height: h }
}

const crcTable = Array.from({ length: 256 }, (_, n) => {
  let c = n
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xEDB88320 ^ (c >>> 1) : c >>> 1
  return c >>> 0
})
function crc(bytes: Uint8Array): number {
  let c = 0xFFFFFFFF
  for (const b of bytes) c = crcTable[(c ^ b) & 255]! ^ (c >>> 8)
  return (c ^ 0xFFFFFFFF) >>> 0
}
function chunk(type: string, data: Uint8Array): Buffer {
  const out = Buffer.alloc(12 + data.length)
  out.writeUInt32BE(data.length, 0)
  out.write(type, 4, 'latin1')
  Buffer.from(data).copy(out, 8)
  out.writeUInt32BE(crc(out.subarray(4, 8 + data.length)), 8 + data.length)
  return out
}
/** The drawing as a PNG (RGBA, straight), base64. */
function png({ pixels, width, height }: Art): string {
  const header = Buffer.alloc(13)
  header.writeUInt32BE(width, 0)
  header.writeUInt32BE(height, 4)
  header[8] = 8
  header[9] = 6
  const rows = Buffer.alloc(height * (width * 4 + 1))
  for (let y = 0; y < height; y++) Buffer.from(pixels.subarray(y * width * 4, (y + 1) * width * 4)).copy(rows, y * (width * 4 + 1) + 1)
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', header), chunk('IDAT', deflateSync(rows, { level: 9 })), chunk('IEND', new Uint8Array())]).toString('base64')
}

/** A PNG's pixels (8 bits a channel, RGBA, not interlaced: the packages' atlases), straight. */
function unpng(bytes: Uint8Array): Art {
  const data = Buffer.from(bytes)
  const [width, height] = [data.readUInt32BE(16), data.readUInt32BE(20)]
  if (data[24] !== 8 || data[25] !== 6 || data[28] !== 0) throw new Error('not an 8-bit RGBA PNG')
  const parts: Buffer[] = []
  for (let at = 8; at < data.length; at += 12 + data.readUInt32BE(at)) {
    if (data.toString('latin1', at + 4, at + 8) === 'IDAT') parts.push(data.subarray(at + 8, at + 8 + data.readUInt32BE(at)))
  }
  const rows = inflateSync(Buffer.concat(parts))
  const stride = width * 4
  const pixels = new Uint8ClampedArray(stride * height)
  for (let y = 0; y < height; y++) {
    const filter = rows[y * (stride + 1)]!
    for (let i = 0; i < stride; i++) {
      const left = i >= 4 ? pixels[y * stride + i - 4]! : 0
      const up = y > 0 ? pixels[(y - 1) * stride + i]! : 0
      const corner = y > 0 && i >= 4 ? pixels[(y - 1) * stride + i - 4]! : 0
      const paeth = () => {
        const [a, b, c] = [Math.abs(up - corner), Math.abs(left - corner), Math.abs(left + up - 2 * corner)]
        return a <= b && a <= c ? left : b <= c ? up : corner
      }
      const predicted = [0, left, up, (left + up) >> 1, paeth()][filter]!
      pixels[y * stride + i] = (rows[y * (stride + 1) + 1 + i]! + (filter === 4 ? paeth() : predicted)) & 255
    }
  }
  return { pixels, width, height }
}

const LINE = [40, 30, 40, 255]
const CLOTH = [220, 200, 230, 255]

/** A C-shaped garment with a 3 px dark outline, cut at the layer's bottom edge (garmentMesh.test.ts's). */
function cShape(): Art {
  const inC = (x: number, y: number) => {
    const d = Math.hypot(x - 100, y - 100)
    return d < 90 && d > 40 && !(x > 100 && Math.abs(y - 100) < 25)
  }
  return art(200, 200, (x, y) => {
    if (!inC(x, y) && !(y >= 150 && x >= 60 && x < 140)) return null
    const nearEdge = [[-3, 0], [3, 0], [0, -3], [0, 3]].some(([dx, dy]) => {
      const xx = x + dx!
      const yy = y + dy!
      if (yy >= 200) return false
      return !(inC(xx, yy) || (yy >= 150 && xx >= 60 && xx < 140))
    })
    return nearEdge ? LINE : CLOTH
  })
}

/** A top with thin straps and a ribbon hanging off it: parts a triangle is dropped across. */
function straps(): Art {
  return art(180, 150, (x, y) => {
    const body = y >= 60 && y < 140 && x >= 30 + (y - 60) / 8 && x < 150 - (y - 60) / 8
    const strapL = y >= 4 && y < 62 && Math.abs(x - (44 + (y - 4) / 6)) < 2.2
    const strapR = y >= 4 && y < 62 && Math.abs(x - (136 - (y - 4) / 6)) < 2.2
    const ribbon = y >= 90 && y < 148 && Math.abs(x - (166 + Math.sin(y / 7) * 6)) < 1.6
    const tie = y >= 88 && y < 92 && x >= 148 && x < 168
    if (!(body || strapL || strapR || ribbon || tie)) return null
    const edge = body && (y < 63 || y >= 137 || x < 33 + (y - 60) / 8 || x >= 147 - (y - 60) / 8)
    return edge ? [30, 40, 70, 255] : [200, 210, 240, 255]
  })
}

/** An oval with a soft edge (its alpha falling off over a few px) and a line just inside it, lighter at its top. */
function soft(): Art {
  return art(160, 120, (x, y) => {
    const d = Math.hypot((x - 80) / 70, (y - 62) / 50)
    if (d >= 1.06) return null
    const alpha = d < 0.98 ? 255 : Math.round(255 * (1.06 - d) / 0.08)
    const dark = d > 0.9 && y > 40
    const shade = 150 + Math.round(60 * (y / 120))
    return dark ? [60, 20, 30, alpha] : [shade, 120, 110 + (x % 7), alpha]
  })
}

/** Two blobs and a ring between them, with no drawn line; a notch cut into one. */
function islands(): Art {
  return art(220, 90, (x, y) => {
    const a = Math.hypot(x - 40, y - 45) < 30 && !(x > 40 && Math.abs(y - 45) < (x - 40) / 3)
    const ring = Math.abs(Math.hypot(x - 112, y - 44) - 26) < 7
    const b = x >= 160 && x < 212 && y >= 12 && y < 80 && (x + y) % 37 !== 0
    return a || ring || b ? [180, 90, 70, 255] : null
  })
}

/** One pixel drawn: a ring round it and a few points for it, 13 vertices in all. */
const speck = () => art(12, 12, (x, y) => x === 5 && y === 6 ? CLOTH : null)
const nothing = () => art(12, 12, () => null)

/**
 * Two blobs joined by a bridge one pixel thick, in colours, a line's width and (some) a soft edge all drawn by `seed`:
 * small drawings on which the steps few drawings come to are taken. Which each is here for is said where it is listed.
 */
function bridged(seed: number, w: number, h: number): Art {
  const random = () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
    return seed / 2 ** 32
  }
  const int = (lo: number, hi: number) => lo + Math.floor(random() * (hi - lo + 1))
  const fill = [int(120, 250), int(120, 250), int(120, 250)]
  const line = [int(0, 70), int(0, 70), int(0, 70)]
  const lineWidth = int(0, 4)
  const y0 = int(1, h - 2)
  const r = Math.max(1.5, Math.min(w / 5, h / 2.5))
  const inside = (x: number, y: number) => Math.max(1 - Math.hypot(x - w * 0.22, y - h / 2) / r, 1 - Math.hypot(x - w * 0.78, y - h / 2) / r, y === y0 && x > w * 0.2 && x < w * 0.8 ? 1 : -1)
  const soft = random() < 0.4
  const softness = 0.02 + random() * 0.3
  return art(w, h, (x, y) => {
    const d = inside(x, y)
    if (d <= 0 && !soft) return null
    const alpha = soft ? Math.max(0, Math.min(255, Math.round(255 * (d + softness) / softness / 2))) : 255
    if (alpha === 0) return null
    const near = lineWidth > 0 && [[-lineWidth, 0], [lineWidth, 0], [0, -lineWidth], [0, lineWidth]].some(([dx, dy]) => {
      const xx = x + dx!
      const yy = y + dy!
      return xx < 0 || yy < 0 || xx >= w || yy >= h ? random() < 0.5 : inside(xx, yy) <= 0
    })
    const c = near ? line : fill
    return [c[0]! + (x % 3), c[1]!, c[2]! + (y % 5), alpha]
  })
}

/** A bar with thin teeth hanging from it to the layer's bottom edge. */
const comb = () => art(160, 160, (x, y) => y < 48 || x % 9 < 1 ? [200, 180, 190, 255] : null)

/** The two tails of a bow hanging apart: a gap 12 px wide at the top that leans as it goes down and opens. */
const tails = () => art(40, 100, (x, y) => {
  const middle = 20 + (y - 50) / 14
  const half = 6 + y / 40
  const left = x >= 4 && x < middle - half
  const right = x >= middle + half && x < 36
  return y >= 4 && y < 96 && (left || right) ? CLOTH : null
})

/** Slanting tails 7 px wide and 10 px apart, cut by the layer's edges on every side. */
const slanted = () => art(36, 45, (x, y) => (x + y / 4) % 17 < 7 ? CLOTH : null)

/**
 * A veil for the test figure's skirt, barely there (12 of 255 opaque) with a 3 px line round it a little darker than
 * its cloth. Drawn on a canvas and read back, as the player reads a layer, so faint a colour comes back coarser: the
 * line no longer reads as much darker than the cloth, and no second ring is laid.
 */
function veil(w: number, h: number): Paint {
  const inside = (x: number, y: number) => Math.hypot((x - w / 2) / (w * 0.45), (y - h / 2) / (h * 0.42)) < 1
  return (x, y) => {
    if (!inside(x, y)) return null
    const edge = [[-3, 0], [3, 0], [0, -3], [0, 3]].some(([dx, dy]) => !inside(x + dx!, y + dy!))
    return edge ? [128, 128, 128, 12] : [200, 200, 200, 12]
  }
}

interface MeshCase { name: string, image: Art, rect: [number, number, number, number], options: { cell: number, edge?: number, alpha?: number, margin?: number, strokeRing?: boolean } }
const MESHES: MeshCase[] = [
  { name: 'c', image: cShape(), rect: [300, 400, 400, 400], options: { cell: 40 } },
  { name: 'c-no-second-ring', image: cShape(), rect: [300, 400, 400, 400], options: { cell: 40, strokeRing: false } },
  { name: 'c-stretched-fine', image: cShape(), rect: [12.625, -7.3, 317.9, 512.25], options: { cell: 21.7, edge: 9.3, alpha: 40, margin: 2 } },
  { name: 'straps', image: straps(), rect: [401.5, 96.25, 180, 150], options: { cell: 30 * 0.6 } },
  { name: 'straps-coarse', image: straps(), rect: [401.5, 96.25, 540, 450], options: { cell: 42 * 1.3 } },
  { name: 'soft', image: soft(), rect: [10.5, 20.25, 233.3, 301.7], options: { cell: 31.5 } },
  { name: 'islands', image: islands(), rect: [0, 0, 660, 270], options: { cell: 42 } },
  { name: 'speck', image: speck(), rect: [0, 0, 12, 12], options: { cell: 4 } },
  { name: 'nothing', image: nothing(), rect: [0, 0, 12, 12], options: { cell: 4 } },
  // Two corners as sharp as each other within one stretch of the outline: the earlier one is kept.
  { name: 'bridged-corners-tied', image: bridged(2613, 13, 11), rect: [10.5, 20.25, 26, 22], options: { cell: 30 } },
  // Walking in from the outline, a seventh step still not dark: no drawn line is told there.
  { name: 'bridged-line-late', image: bridged(893, 27, 36), rect: [10.5, 20.25, 54, 72], options: { cell: 30 } },
  { name: 'bridged-line-late-wide', image: bridged(5983, 28, 13), rect: [10.5, 20.25, 56, 26], options: { cell: 30 } },
  // An outline point with as much of the drawing on one side as on the other: its normal is left as it was turned.
  { name: 'bridged-normal-tied', image: bridged(3933, 28, 40), rect: [10.5, 20.25, 56, 80], options: { cell: 30 } },
  // Drawn pixels still left out after two rounds of points for them: a third round is taken.
  { name: 'bridged-third-round', image: bridged(5823, 15, 42), rect: [10.5, 20.25, 30, 84], options: { cell: 30 } },
  { name: 'bridged-third-round-wide', image: bridged(1043, 11, 25), rect: [10.5, 20.25, 22, 50], options: { cell: 30 } },
  // 5 993 points, and 20 more for the pixels they leave out: over the most a garment may have, so no mesh.
  { name: 'comb-over-with-its-left-out-pixels', image: comb(), rect: [0, 0, 160, 160], options: { cell: 2.25 } },
  // Drawn pixels still left out after the three rounds, beside a gap a triangle over them would lie across (and does,
  // before it is dropped): each is laid as a square of its own.
  { name: 'tails-left-out', image: tails(), rect: [0, 0, 40, 100], options: { cell: 42 } },
  { name: 'tails-left-out-slanted', image: slanted(), rect: [10.5, 20.25, 72, 90], options: { cell: 40 } },
]

function pure(): Record<string, unknown> {
  // Angles all round, near the axes, and far from one in size.
  const atan2: number[][] = []
  for (let i = 0; i < 240; i++) {
    const scale = 10 ** (Math.floor(random() * 9) - 4)
    const y = (random() * 2 - 1) * scale * (i % 11 === 0 ? 1e-9 : 1)
    const x = (random() * 2 - 1) * (i % 7 === 0 ? 1 / scale : scale)
    atan2.push([y, x, Math.atan2(y, x)])
  }
  for (const [y, x] of [[0, 1], [0, -1], [1, 0], [-1, 0], [1, 1], [-1, 1], [1, -1], [-1, -1], [3, 1], [-0.25, 1], [1e300, 1e-300], [1e-300, -1e300], [-1e-300, -1e300], [5, 12], [0.4375, 1], [0.6875, 1], [1.1875, 1], [2.4375, 1]]) {
    atan2.push([y!, x!, Math.atan2(y!, x!)])
  }

  // A small mask of blobs, some touching only at a corner, with holes.
  const [W, H] = [23, 17]
  const mask = new Uint8Array(W * H)
  for (let i = 0; i < W * H; i++) {
    const [x, y] = [i % W, Math.floor(i / W)]
    const blob = Math.hypot(x - 7, y - 8) < 5.6 && Math.hypot(x - 6, y - 8) >= 1.5
    const checks = x >= 15 && y >= 2 && y < 9 && (x + y) % 2 === 0
    const bar = y >= 12 && y < 15 && x >= 13
    mask[i] = blob || checks || bar || (x === 0 && y === 0) ? 1 : 0
  }
  const loops = traceLoops(mask, W, H)
  const polygons: Array<Array<[number, number]>> = [
    ...loops.filter(loop => loop.length > 4).map(loop => simplifyClosed(loop, 0.4)),
    // A star, off the pixel grid, its points sharp.
    Array.from({ length: 14 }, (_, i) => {
      const r = i % 2 ? 11.3 : 31.7
      return [50.25 + r * Math.cos(i * Math.PI / 7 + 0.3), 40.5 + r * Math.sin(i * Math.PI / 7 + 0.3)] as [number, number]
    }),
    // A round outline as a pixel staircase leaves it.
    simplifyClosed(traceLoops(Uint8Array.from({ length: 64 * 64 }, (_, i) => Math.hypot(i % 64 - 31.5, Math.floor(i / 64) - 31.5) < 27 ? 1 : 0), 64, 64)[0]!, 1.2),
  ]
  const xs: number[] = []
  const ys: number[] = []
  for (let i = 0; i < 90; i++) {
    xs.push(random() * 120)
    ys.push(random() * 80)
  }
  // Lattice points, which lie on one circle four at a time.
  for (let y = 0; y <= 4; y++) {
    for (let x = 0; x <= 4; x++) {
      xs.push(130 + x * 10)
      ys.push(y * 10)
    }
  }
  return {
    atan2,
    chamfer: { width: W, height: H, mask: Array.from(mask), inside: Array.from(chamfer(mask, W, H, false)), edged: Array.from(chamfer(mask, W, H, true)) },
    loops: { traced: loops, simplified: [1.2, 0.4].map(tolerance => ({ tolerance, loops: loops.map(loop => simplifyClosed(loop, tolerance)) })) },
    // `tolerance` null: none (every piece as long as `spacing` allows).
    resampled: polygons.flatMap(polygon => [[5, 1.8], [7.3, null], [2.6, 0.5], [40, 0.5]].map(([spacing, tolerance]) => ({ polygon, spacing, tolerance, points: resampleClosed(polygon, spacing!, tolerance ?? Infinity) }))),
    delaunay: { xs, ys, triangles: delaunay(xs, ys) },
    meshes: MESHES.map(({ name, image, rect: [x, y, w, h], options }) => {
      const mesh = buildGarmentMesh(image, { x, y, w, h }, options)
      return {
        name,
        png: png(image),
        rect: [x, y, w, h],
        options,
        mesh: mesh && { rest: Array.from(mesh.rest), local: Array.from(mesh.local), indices: Array.from(mesh.indices), stroke: mesh.stroke, uncovered: mesh.uncovered, drawn: mesh.drawn },
      }
    }),
  }
}

const FPS = 60
const FRAMES = 40
const DT = 1 / FPS
/** Each number moves from 0 at `from` to `to` by `until`, smoothly, and holds. */
const MOVES: Array<[string, number, number, number]> = [
  ['torsoTurn', 0.05, 0.4, 0.5],
  ['bodyLean', 0.1, 0.5, 0.4],
  ['headYaw', 0.1, 0.5, -0.5],
  ['bodyLift', 0.2, 0.6, 0.5],
  ['bodyPitch', 0.3, 0.6, 0.4],
]
function driverAt(t: number): Record<string, number> {
  const out: Record<string, number> = {}
  for (const [name, from, until, by] of MOVES) {
    const u = Math.min(1, Math.max(0, (t - from) / (until - from)))
    const v = by * u * u * (3 - 2 * u)
    if (v !== 0) out[name] = Math.round(v * 1e6) / 1e6
  }
  return out
}

type Json = Record<string, unknown>
/** What a figure's package is changed by: laid over its playback, `layers` by each layer's name. */
interface Edit { anchors?: Json, pixelCanvas?: Json, layers?: Record<string, Json> }
interface Figure {
  name: string
  about: string
  from: 'test-figure' | 'bake-figure'
  edit?: Edit
  /** Painted over a layer's own pixels in the atlas, by layer px. */
  repaint?: { layer: string, paint: (w: number, h: number) => Paint }
  /** Bound only, not driven. */
  still?: boolean
}
const DIRS = { 'test-figure': new URL('../../src/fixtures/test-figure/', import.meta.url), 'bake-figure': new URL('../fixtures/bake-figure/', import.meta.url) }
const FIGURES: Figure[] = [
  { name: 'test-figure', about: 'src/fixtures/test-figure', from: 'test-figure' },
  { name: 'test-figure-skirt', about: 'src/fixtures/test-figure, its `topwear` layer given the role `bottomwear`', from: 'test-figure', edit: { layers: { topwear: { role: 'bottomwear' } } } },
  { name: 'bake-figure', about: 'rust/fixtures/bake-figure', from: 'bake-figure' },
  {
    name: 'bake-figure-standing',
    about: 'rust/fixtures/bake-figure as a standing figure (a ground line), her face\'s edges not whole numbers, her top swaying (`phys`): its cells are as fine as her face is wide, and finer for swaying',
    from: 'bake-figure',
    edit: { anchors: { groundY: 1250, face: { x0: 40.3, x1: 290.7 } }, layers: { topwear: { phys: 'hair' } } },
    still: true,
  },
  {
    name: 'bake-figure-wide',
    about: 'rust/fixtures/bake-figure on a canvas whose width is not a whole number: a bust\'s cells are as fine as her canvas is wide',
    from: 'bake-figure',
    edit: { pixelCanvas: { width: 900.3 } },
    still: true,
  },
  {
    name: 'test-figure-veil',
    about: 'src/fixtures/test-figure, its `topwear` layer a skirt on a rectangle of no whole numbers, repainted as a faint veil with a line round it',
    from: 'test-figure',
    edit: { layers: { topwear: { role: 'bottomwear', x: 28.3, y: 258.6, w: 244.7, h: 102.1 } } },
    repaint: { layer: 'topwear', paint: veil },
    still: true,
  },
  {
    name: 'bake-figure-stranded',
    about: 'rust/fixtures/bake-figure, its top swaying by a strand: it keeps its even cells alone',
    from: 'bake-figure',
    edit: { layers: { topwear: { strands: [{ x: 450, rootY: 520, tipY: 1200 }] } } },
    still: true,
  },
]

function merge(into: Json, from: Json): void {
  for (const [key, value] of Object.entries(from)) {
    if (value && typeof value === 'object' && !Array.isArray(value) && into[key] && typeof into[key] === 'object') merge(into[key] as Json, value as Json)
    else into[key] = value
  }
}

async function figures(): Promise<unknown[]> {
  const script = (await build({ entryPoints: [new URL('garment-oracle.page.ts', import.meta.url).pathname], bundle: true, format: 'iife', globalName: 'GarmentOracle', platform: 'browser', target: 'es2022', write: false, logLevel: 'warning' })).outputFiles[0]!.text
  const browser = await chromium.launch({ headless: true, args: ['--enable-unsafe-swiftshader'] })
  const out: unknown[] = []
  try {
    for (const { name, about, from, edit, repaint, still } of FIGURES) {
      const dir = DIRS[from]
      const manifest = JSON.parse(readFileSync(new URL('manifest.json', dir), 'utf8'))
      const playback = manifest.anime25dPlayback as { layers: Array<Json & { name: string, atlas: { x: number, y: number, w: number, h: number } }> }
      const { layers, ...rest } = edit ?? {}
      merge(playback as unknown as Json, rest)
      for (const [layer, change] of Object.entries(layers ?? {})) merge(playback.layers.find(l => l.name === layer)!, change)
      let atlas = readFileSync(new URL('atlas.png', dir))
      if (repaint) {
        const image = unpng(atlas)
        const region = playback.layers.find(l => l.name === repaint.layer)!.atlas
        const [x0, y0, w, h] = [region.x * image.width, region.y * image.height, region.w * image.width, region.h * image.height].map(Math.round) as [number, number, number, number]
        const paint = repaint.paint(w, h)
        for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) image.pixels.set(paint(x, y) ?? [0, 0, 0, 0], ((y0 + y) * image.width + x0 + x) * 4)
        atlas = Buffer.from(png(image), 'base64')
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
      const frames = still ? [] : Array.from({ length: FRAMES }, (_, i) => driverAt((i + 1) * DT))
      const sampled = still ? [] : [0, 14, 39]
      // Breathing, its lift and the breeze on; nothing the player would play by itself (blinks, sway, talking).
      const switches = { breathing: true, torsoBreath: true, hairWind: true, physics: true, talking: false, singing: false, thinking: false, idleSway: false, autoBlink: false, followPointer: false }
      const request = JSON.stringify({ manifest, frames, sampled, dt: DT, switches })
      const { garments, samples } = await page.evaluate(`GarmentOracle.run(${request})`) as { garments: unknown[], samples: unknown[] }
      out.push({ name, about, from, ...(edit && { edit }), ...(repaint && { atlas: atlas.toString('base64') }), garments, dt: DT, switches, frames, samples })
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
    about: 'rust/scripts/garment-oracle.ts: a garment meshed along what is drawn (garmentOutline.ts, garmentMesh.ts), step by step and whole on painted drawings (`png`: RGBA, base64), and as the TypeScript player (FigurePlayer) binds and draws the garments of the packages in the repository.',
    ...pure(),
    figures: await figures(),
  })}\n`)
}

main().catch((error: unknown) => {
  console.error(error)
  process.exit(1)
})
