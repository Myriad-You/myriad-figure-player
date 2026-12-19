import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Anime25DArmModel, Anime25DPlaybackLayer } from '../package/types'

// A figure with modelled arms, in Node: a 2D canvas that really draws (pictures scaled and laid over one another,
// outlines filled even-odd), an atlas painted with an arm-shaped blob for each layer, and the layers themselves as
// the stage hands them to the arms. Small, but every picture the arm's own code asks for is the one it would get.

type Rgba = readonly [number, number, number, number]

/** An image whose pixels can be drawn from: the atlas. */
export interface PaintedImage {
  width: number
  height: number
  naturalWidth: number
  naturalHeight: number
  pixels: Uint8ClampedArray
}

export interface PaintLedger {
  /** Canvases holding pixels: drawn on or read, and not let go since (their width set, as the code lets them go). */
  held: number
  /** Canvases handed out. */
  made: number
}

/** A 2D canvas: drawImage (scaled by its transform, source over), getImageData, and paths filled even-odd in white. */
function paintCanvas(ledger: PaintLedger) {
  ledger.made++
  let width = 300
  let height = 150
  let data: Uint8ClampedArray | null = null
  let transform = [1, 0, 0, 1, 0, 0]
  let path: Array<Array<[number, number]>> = []
  const pixels = () => {
    if (!data) {
      data = new Uint8ClampedArray(width * height * 4)
      ledger.held++
    }
    return data
  }
  const letGo = () => {
    if (data) ledger.held--
    data = null
    transform = [1, 0, 0, 1, 0, 0]
    path = []
  }
  const context = {
    filter: 'none',
    fillStyle: '#000',
    setTransform(a: number, b: number, c: number, d: number, e: number, f: number) {
      if (b !== 0 || c !== 0) throw new Error('paint: a turned transform')
      transform = [a, b, c, d, e, f]
    },
    drawImage(source: PaintedImage, sx: number, sy: number, sw: number, sh: number, dx: number, dy: number, dw: number, dh: number) {
      if (!(source?.pixels instanceof Uint8ClampedArray) || arguments.length !== 9) throw new Error('paint: not a picture it can draw')
      const to = pixels()
      const [a, , , d, e, f] = transform
      const x0 = a * dx + e
      const x1 = a * (dx + dw) + e
      const y0 = d * dy + f
      const y1 = d * (dy + dh) + f
      if (!(x1 > x0) || !(y1 > y0)) return
      for (let y = Math.max(0, Math.ceil(y0 - 0.5)); y < height && y + 0.5 < y1; y++) {
        const v = Math.floor(sy + (y + 0.5 - y0) / (y1 - y0) * sh)
        if (v < 0 || v >= source.height) continue
        for (let x = Math.max(0, Math.ceil(x0 - 0.5)); x < width && x + 0.5 < x1; x++) {
          const u = Math.floor(sx + (x + 0.5 - x0) / (x1 - x0) * sw)
          if (u < 0 || u >= source.width) continue
          const s = (v * source.width + u) * 4
          const sa = source.pixels[s + 3] / 255
          if (sa <= 0) continue
          const t = (y * width + x) * 4
          const ta = to[t + 3] / 255 * (1 - sa)
          const out = sa + ta
          for (let c = 0; c < 3; c++) to[t + c] = (source.pixels[s + c] * sa + to[t + c] * ta) / out
          to[t + 3] = out * 255
        }
      }
    },
    getImageData(x: number, y: number, w: number, h: number) {
      const from = pixels()
      const out = new Uint8ClampedArray(w * h * 4)
      for (let row = 0; row < h && y + row < height; row++) {
        out.set(from.subarray(((y + row) * width + x) * 4, ((y + row) * width + Math.min(width, x + w)) * 4), row * w * 4)
      }
      return { data: out, width: w, height: h }
    },
    beginPath() {
      path = []
    },
    moveTo(x: number, y: number) {
      path.push([[x, y]])
    },
    lineTo(x: number, y: number) {
      path.at(-1)?.push([x, y])
    },
    closePath() {},
    fill(rule?: string) {
      if (rule !== 'evenodd') throw new Error('paint: fills even-odd only')
      const to = pixels()
      for (let y = 0; y < height; y++) {
        // Where the row's middle crosses the rings' sides: inside between each pair.
        const at: number[] = []
        for (const ring of path) {
          for (let i = 0; i < ring.length; i++) {
            const [ax, ay] = ring[i]
            const [bx, by] = ring[(i + 1) % ring.length]
            if ((ay <= y + 0.5) !== (by <= y + 0.5)) at.push(ax + (y + 0.5 - ay) / (by - ay) * (bx - ax))
          }
        }
        at.sort((p, q) => p - q)
        for (let k = 0; k + 1 < at.length; k += 2) {
          for (let x = Math.max(0, Math.ceil(at[k] - 0.5)); x < width && x + 0.5 < at[k + 1]; x++) to.fill(255, (y * width + x) * 4, (y * width + x) * 4 + 4)
        }
      }
    },
  }
  const canvas = {
    get width() { return width },
    set width(value: number) {
      width = value
      letGo()
    },
    get height() { return height },
    set height(value: number) {
      height = value
      letGo()
    },
    getContext: (kind: string) => (kind === '2d' ? context : null),
  }
  return Object.assign(context, { canvas }).canvas
}

/** Puts a document whose canvases really draw in place; returns their ledger and what puts the old document back. */
export function installPaintPage(): { paint: PaintLedger, restore: () => void } {
  const paint: PaintLedger = { held: 0, made: 0 }
  const previous = Object.getOwnPropertyDescriptor(globalThis, 'document')
  Object.defineProperty(globalThis, 'document', {
    value: { createElement: () => paintCanvas(paint) },
    configurable: true,
    writable: true,
  })
  return {
    paint,
    restore: () => {
      if (previous) Object.defineProperty(globalThis, 'document', previous)
      else delete (globalThis as { document?: unknown }).document
    },
  }
}

type Point = readonly [number, number]

/** How far `p` is from the stretch `a` to `b`. */
function off(p: Point, a: Point, b: Point): number {
  const dx = b[0] - a[0]
  const dy = b[1] - a[1]
  const t = Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / Math.max(1e-6, dx * dx + dy * dy)))
  return Math.hypot(p[0] - a[0] - dx * t, p[1] - a[1] - dy * t)
}

/** A ring round the bent line s → e → w, `r` to either side. */
function ringAbout(s: Point, e: Point, w: Point, r: number): Array<[number, number]> {
  const side = (a: Point, b: Point, sign: number): [number, number][] => {
    const l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1
    const n = [-(b[1] - a[1]) / l * r * sign, (b[0] - a[0]) / l * r * sign]
    return [[a[0] + n[0], a[1] + n[1]], [b[0] + n[0], b[1] + n[1]]]
  }
  return [...side(s, e, 1), ...side(e, w, 1), ...side(e, w, -1).reverse(), ...side(s, e, -1).reverse()]
}

/** A hand's 21 points from its wrist, its fingers `along` (1 down the picture, -1 up it). */
function handFrom([x, y]: Point, along: number): Array<[number, number]> {
  const hand: Array<[number, number]> = [[x, y]]
  for (const [dx, spread] of [[-10, -0.9], [-3.5, -0.3], [0, 0], [3.5, 0.3], [7.5, 0.6]] as const) {
    for (let j = 1; j <= 4; j++) hand.push([x + dx + spread * 2.5 * j, y + along * ((dx === -10 ? 4 : 10) + 5.5 * j)])
  }
  return hand
}

export const FIGURE_CANVAS = { width: 250, height: 350 }
/** Each gesture's layer on the canvas (its model's numbers are from this corner), and what the atlas holds it at. */
const GESTURE = { y: 75, w: 100, h: 230, L: 20, R: 130, atlasScale: 0.5 }
const SKIN: Rgba = [240, 210, 196, 255]
const CLOTH: Rgba = [70, 80, 140, 255]
const SLEEVE: Rgba = [190, 70, 80, 255]

interface Raised { elbow: [number, number, number], wrist: [number, number, number] }

/** Where each gesture is drawn, from its layer's corner; the left arm's as drawn, the right's mirrored across the layer. */
const RAISED: Record<string, Raised> = {
  wave: { elbow: [25, 107, 10], wrist: [25, 40, 15] },
  point: { elbow: [35, 130, 10], wrist: [15, 85, 20] },
  chin: { elbow: [40, 140, 15], wrist: [75, 100, 25] },
}

/** A gesture's arm as an import would measure it: the left side's a bust's, the right's a standing figure's. */
export function armModel(side: 'L' | 'R', gesture: string): Anime25DArmModel {
  const x = (value: number) => (side === 'L' ? value : GESTURE.w - value)
  const raised = RAISED[gesture]
  const shoulder: [number, number, number] = [x(70), 90, 0]
  const elbow: [number, number, number] = [x(raised.elbow[0]), raised.elbow[1], raised.elbow[2]]
  const wrist: [number, number, number] = [x(raised.wrist[0]), raised.wrist[1], raised.wrist[2]]
  const rest = { shoulder, elbow: [x(67), 147, 0], wrist: [x(65), 217, 0] } satisfies Anime25DArmModel['rest']
  const hand = handFrom([wrist[0], wrist[1]], -1)
  const flat = (p: readonly number[]): Point => [p[0], p[1]]
  return {
    upper: 57,
    fore: 70,
    radius: Array.from({ length: 24 }, (_, i) => 12.5 - i * 0.25),
    cuff: 0.6,
    bare: 5.5,
    bareShift: 0,
    restEnd: 0.4,
    restReach: Array.from({ length: 24 }, () => [12, 12] as [number, number]),
    rest,
    raised: { shoulder, elbow, wrist },
    hand,
    fingers: [2.2, 2, 2, 2, 1.8],
    fingerProfile: [],
    keyProfile: [],
    palmOutline: null,
    hiddenFingers: [],
    skin: [SKIN[0], SKIN[1], SKIN[2]],
    shade: [210, 170, 160],
    line: [90, 60, 60],
    handOutline: [[[wrist[0] - 16, wrist[1] + 6], [wrist[0] + 16, wrist[1] + 6], [wrist[0] + 16, wrist[1] - 35], [wrist[0] - 16, wrist[1] - 35]]],
    armOutline: [ringAbout(flat(shoulder), flat(elbow), flat(wrist), 11)],
    // The left arm's drawing leaves its ground bare beside the raised upper arm; the right's portrait draws its
    // hand hanging.
    ...(side === 'L'
      ? { ground: [[[10, 75], [50, 75], [50, 130], [10, 130]]] }
      : { trialPixel: FIGURE_CANVAS.width / 540, restFore: 70, restHand: handFrom(flat(rest.wrist), 1) }),
  }
}

interface Drawn {
  source: Partial<Anime25DPlaybackLayer> & Pick<Anime25DPlaybackLayer, 'name' | 'role' | 'x' | 'y' | 'w' | 'h'>
  /** What the layer draws at a place on the canvas; null where it draws nothing. */
  colour: (p: Point) => Rgba | null
  atlasScale?: number
}

function arm(side: 'L' | 'R', gesture: string, modelled: boolean): Drawn {
  const model = armModel(side, gesture)
  const at = (p: readonly number[]): Point => [p[0] + GESTURE[side], p[1] + GESTURE.y]
  const [s, e, w] = [at(model.raised.shoulder), at(model.raised.elbow), at(model.raised.wrist)]
  const palm: Point = [w[0], w[1] - 14]
  return {
    source: { name: `arm-variant-${gesture}-${side}`, role: 'arm-variant', side, fade: 'armVariant', x: GESTURE[side], y: GESTURE.y, w: GESTURE.w, h: GESTURE.h, armVariant: { gesture, lift: 'whole', ...(modelled ? { model } : {}) } },
    colour: (p) => (off(p, palm, w) < 12 ? SKIN : off(p, s, e) < 11 || off(p, e, w) < 9 ? SLEEVE : null),
    atlasScale: GESTURE.atlasScale,
  }
}

function hanging(side: 'L' | 'R'): Drawn {
  const model = armModel(side, 'wave')
  const at = (p: readonly number[]): Point => [p[0] + GESTURE[side], p[1] + GESTURE.y]
  const [s, e, w] = [at(model.rest.shoulder), at(model.rest.elbow), at(model.rest.wrist)]
  const x = Math.min(s[0], w[0]) - 15
  return {
    source: { name: `handwear-${side}`, role: 'handwear', side, x, y: s[1] - 12, w: Math.abs(w[0] - s[0]) + 30, h: w[1] - s[1] + 37 },
    colour: (p) => (off(p, w, [w[0], w[1] + 15]) < 8 ? SKIN : off(p, s, e) < 10 || off(p, e, w) < 9 ? SLEEVE : null),
  }
}

export interface ModelledFigure {
  atlas: HTMLImageElement
  layers: Anime25DGpuLayer[]
}

/** Which of the figure's gestures carry a 3D model, a side at a time: the rest are its drawn arms only. */
export interface Modelled { L?: readonly string[], R?: readonly string[] }

const ATLAS_SIZE = 512

/** The figure's drawings (the same whichever carry a model) painted into an atlas, packed in rows with a gutter between; once. */
let painted: { atlas: PaintedImage, cuts: Anime25DPlaybackLayer['atlas'][] } | null = null

function paintAtlas(drawn: readonly Drawn[]): NonNullable<typeof painted> {
  if (painted) return painted
  const size = ATLAS_SIZE
  const pixels = new Uint8ClampedArray(size * size * 4)
  let x = 8
  let y = 8
  let row = 0
  const cuts = drawn.map(({ source, colour, atlasScale = 1 }) => {
    const w = Math.round(source.w * atlasScale)
    const h = Math.round(source.h * atlasScale)
    if (x + w + 8 > size) {
      x = 8
      y += row + 8
      row = 0
    }
    if (y + h + 8 > size) throw new Error('the atlas is full')
    for (let py = 0; py < h; py++) {
      for (let px = 0; px < w; px++) {
        const c = colour([source.x + (px + 0.5) / atlasScale, source.y + (py + 0.5) / atlasScale])
        if (c) pixels.set(c, ((y + py) * size + x + px) * 4)
      }
    }
    const cut = { x: x / size, y: y / size, w: w / size, h: h / size }
    x += w + 8
    row = Math.max(row, h)
    return cut
  })
  return painted = { atlas: { width: size, height: size, naturalWidth: size, naturalHeight: size, pixels }, cuts }
}

/**
 * A figure whose gesture arms carry 3D models: on its left a bust's arm of two gestures (`wave`, with its whole
 * drawn hand kept, and `point`), each with a sleeve of its own; on its right a standing figure's of two (`wave`,
 * `chin`), of one look and one sleeve. `modelled` names the gestures that carry a model (all of them unless given).
 * Its layers are made anew each time, as an outfit's are; the atlas is the same one.
 */
export function modelledFigure({ L = ['wave', 'point'], R = ['wave', 'chin'] }: Modelled = {}): ModelledFigure {
  const drawn: Drawn[] = [
    { source: { name: 'body', role: 'body', x: 75, y: 125, w: 100, h: 225 }, colour: () => CLOTH },
    { source: { name: 'face', role: 'face', x: 100, y: 75, w: 50, h: 50 }, colour: (p) => (Math.hypot(p[0] - 125, p[1] - 100) < 25 ? SKIN : null) },
    hanging('L'),
    hanging('R'),
    { source: { name: 'front-hair', role: 'front-hair', x: 95, y: 70, w: 60, h: 80 }, colour: (p) => (Math.hypot(p[0] - 125, p[1] - 90) < 22 ? [40, 30, 30, 255] : null) },
    arm('L', 'wave', L.includes('wave')),
    arm('L', 'point', L.includes('point')),
    { source: { name: 'arm-variant-hand-wave-L', role: 'arm-variant-hand', side: 'L', fade: 'armVariant', x: 25, y: 77, w: 45, h: 55 }, colour: (p) => (Math.hypot(p[0] - 45, p[1] - 102) < 14 ? SKIN : null) },
    arm('R', 'wave', R.includes('wave')),
    arm('R', 'chin', R.includes('chin')),
  ]
  const { atlas, cuts } = paintAtlas(drawn)
  const layers = drawn.map(({ source }, i) => {
    const rest = Float32Array.from([source.x, source.y, source.x + source.w, source.y, source.x + source.w, source.y + source.h, source.x, source.y + source.h])
    return {
      source: { depth: 0, group: '', phys: 0, fade: null, side: null, strands: [], ...source, atlas: cuts[i] },
      baseRole: source.role,
      rest,
      deformed: rest.slice(),
      // (As every layer is made: `layerGpuAssembly` starts it at the identity.)
      layerTransform: Float32Array.from([1, 0, 0, 0, 1, 0, 0, 0, 1]),
      indices: Uint16Array.from([0, 1, 2, 0, 2, 3]),
      renderKind: 'ordinary',
      frameOpacity: 1,
      geometryDirty: false,
      ownTexture: null,
      follows: false,
      vao: null,
      secondaryDeformation: {},
    } as unknown as Anime25DGpuLayer
  })
  return { atlas: atlas as unknown as HTMLImageElement, layers }
}
