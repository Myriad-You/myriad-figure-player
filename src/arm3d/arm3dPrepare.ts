import type { Steps } from '../bind/steps'
import type { Anime25DArmModel } from '../package/types'
import type { AtlasSource } from '../render/webglRuntime'
import type { Arm3DMesh } from './arm3dMesh'
import type { Arm3DShape } from './arm3dMotion'
import { runSteps } from '../bind/steps'
import { len, smoothstep, sub } from './arm3dMath'

/** A picture cut out of the playback canvas: its pixels (straight RGBA) and where it lies. */
export interface Arm3DPicture {
  pixels: Uint8ClampedArray
  width: number
  height: number
  /** Its rectangle on the playback canvas. */
  x: number
  y: number
  w: number
  h: number
}

/** A layer as it lies at rest and where its pixels are in the atlas. */
export interface Arm3DSourceLayer {
  x: number
  y: number
  w: number
  h: number
  atlas: { x: number; y: number; w: number; h: number }
}

function canvasOf(width: number, height: number): CanvasRenderingContext2D {
  const canvas = document.createElement('canvas')
  canvas.width = width
  canvas.height = height
  const context = canvas.getContext('2d', { willReadFrequently: true })
  if (!context) throw new Error('canvas 2d unavailable')
  return context
}

/**
 * Layers drawn in order, at rest, into `rect` of the playback canvas: one canvas pixel each, or
 * `size` pixels in all; softened by `blur` of those pixels.
 */
export function composeArm3DPicture(
  atlas: AtlasSource,
  layers: readonly Arm3DSourceLayer[],
  rect: { x: number; y: number; w: number; h: number },
  size?: { width: number; height: number },
  blur = 0,
): Arm3DPicture {
  return runSteps(composeArm3DPictureSteps(atlas, layers, rect, size, blur))
}

/** `composeArm3DPicture` a layer at a time: it yields after each is drawn (one that does not reach `rect` is not). */
export function* composeArm3DPictureSteps(
  atlas: AtlasSource,
  layers: readonly Arm3DSourceLayer[],
  rect: { x: number; y: number; w: number; h: number },
  size?: { width: number; height: number },
  blur = 0,
): Steps<Arm3DPicture> {
  const width = Math.max(1, Math.round(size?.width ?? rect.w))
  const height = Math.max(1, Math.round(size?.height ?? rect.h))
  const context = canvasOf(width, height)
  context.setTransform(width / rect.w, 0, 0, height / rect.h, 0, 0)
  if (blur > 0) context.filter = `blur(${blur}px)`
  // What lies wholly off the picture leaves it as it is (a blur reaches three of its radius out). Most of a figure's
  // layers do: an arm's picture is a corner of it.
  const offX = (3 * Math.max(0, blur) + 2) * rect.w / width
  const offY = (3 * Math.max(0, blur) + 2) * rect.h / height
  // Stopped between two layers, the canvas is let go as it is when done: a quick run of swaps would hold one each.
  try {
    let drawn = false
    for (const layer of layers) {
      if (layer.x > rect.x + rect.w + offX || layer.x + layer.w < rect.x - offX || layer.y > rect.y + rect.h + offY || layer.y + layer.h < rect.y - offY) continue
      context.drawImage(
        atlas,
        layer.atlas.x * atlas.width,
        layer.atlas.y * atlas.height,
        layer.atlas.w * atlas.width,
        layer.atlas.h * atlas.height,
        layer.x - rect.x,
        layer.y - rect.y,
        layer.w,
        layer.h,
      )
      drawn = true
      yield
    }
    // (Nothing reached it: the picture is read back on a step of its own still.)
    if (!drawn) yield
    const pixels = context.getImageData(0, 0, width, height).data
    return { pixels, width, height, x: rect.x, y: rect.y, w: rect.w, h: rect.h }
  } finally {
    context.canvas.width = 0
  }
}

/** Rings filled even-odd on a w × h grid, `scale` grid pixels to a ring unit, softened by `blur` pixels. */
function coverage(rings: Anime25DArmModel['armOutline'], w: number, h: number, scale: number, blur = 0): Float32Array {
  const context = canvasOf(w, h)
  if (blur > 0) context.filter = `blur(${blur}px)`
  context.fillStyle = '#fff'
  context.beginPath()
  for (const ring of rings) {
    ring.forEach(([x, y], i) => (i === 0 ? context.moveTo(x * scale, y * scale) : context.lineTo(x * scale, y * scale)))
    context.closePath()
  }
  context.fill('evenodd')
  // Read back where the rings reach, softened: there is nothing past that.
  const out = new Float32Array(w * h)
  const reach = 3 * Math.max(0, blur) + 2
  let x0 = w
  let y0 = h
  let x1 = 0
  let y1 = 0
  for (const ring of rings) {
    for (const [x, y] of ring) {
      x0 = Math.min(x0, x * scale - reach)
      y0 = Math.min(y0, y * scale - reach)
      x1 = Math.max(x1, x * scale + reach)
      y1 = Math.max(y1, y * scale + reach)
    }
  }
  x0 = Math.max(0, Math.floor(x0))
  y0 = Math.max(0, Math.floor(y0))
  const across = Math.min(w, Math.ceil(x1)) - x0
  const down = Math.min(h, Math.ceil(y1)) - y0
  if (across > 0 && down > 0) {
    const data = context.getImageData(x0, y0, across, down).data
    for (let y = 0; y < down; y += 1) {
      const row = (y0 + y) * w + x0
      for (let x = 0; x < across; x += 1) out[row + x] = data[(y * across + x) * 4 + 3] / 255
    }
  }
  context.canvas.width = 0
  return out
}

/** How far in from its box the ground is read, where the box cuts it. */
const BORDER = 8

/**
 * Where a held arm is cut away (on `rect` of the canvas, a pixel each; red, and its edge green): the drawing's own ground (`ground`
 * rings, canvas units) well inside it, about the upper arm and elbow as raised (`s` to `e`, out to `reach`), not
 * along the forearm (which a wave swings off the drawing). Null when there is nothing to cut.
 */
export function arm3DGroundClip(
  ground: Anime25DArmModel['armOutline'],
  s: readonly number[],
  e: readonly number[],
  w: readonly number[],
  reach: number,
  foreReach: number,
  /** The portrait's own picture on a rect of the canvas (RGBA, a pixel each), softened: where it has anything, the cut would show its stale arm, not the ground. */
  portraitOn: (rect: { x: number; y: number; w: number; h: number }) => Uint8ClampedArray,
): { pixels: Uint8ClampedArray; rect: { x: number; y: number; w: number; h: number } } | null {
  return runSteps(arm3DGroundClipSteps(ground, s, e, w, reach, foreReach, function* (rect) {
    return portraitOn(rect)
  }))
}

/** `arm3DGroundClip`, its portrait taken in steps. */
export function* arm3DGroundClipSteps(
  ground: Anime25DArmModel['armOutline'],
  s: readonly number[],
  e: readonly number[],
  w: readonly number[],
  reach: number,
  foreReach: number,
  portraitOn: (rect: { x: number; y: number; w: number; h: number }) => Steps<Uint8ClampedArray>,
  /** However far past the elbow's end, too: a bust's sleeve hangs on there, off the drawing (a standing figure's forearm is as far off it). */
  past = false,
  /** How far off its bone the forearm's sleeve is, by how far down it (`arm3DForeAside`). */
  aside?: (t: number) => number,
): Steps<{ pixels: Uint8ClampedArray; rect: { x: number; y: number; w: number; h: number } } | null> {
  const points = ground.flat()
  if (!points.length) return null
  const x0 = Math.floor(Math.min(...points.map((q) => q[0])))
  const y0 = Math.floor(Math.min(...points.map((q) => q[1])))
  const rect = { x: x0, y: y0, w: Math.max(1, Math.ceil(Math.max(...points.map((q) => q[0]))) - x0), h: Math.max(1, Math.ceil(Math.max(...points.map((q) => q[1]))) - y0) }
  // Softened and taken well inside: the held arm still sways a few pixels off where it was drawn. Where the box's foot
  // cuts it (its outline runs along there) it goes on below, so that it is not softened there.
  // (Straight down from where it is cut, so that what comes to the foot aslant keeps its slant. A nick there is
  // left out: its outline would leave nothing of it but a dark speck.)
  const foot = Math.max(...points.map((q) => q[1])) - 1
  const below = rect.h + BORDER * 3
  const nick = (ring: ReadonlyArray<readonly number[]>) => ring.some((q) => q[1] >= foot) && [0, 1].every((k) => Math.max(...ring.map((q) => q[k])) - Math.min(...ring.map((q) => q[k])) < BORDER * 2)
  const field = coverage(ground.filter((ring) => !nick(ring)).map((ring) => ring.flatMap(([x, y], i): Array<[number, number]> => {
    const at: [number, number] = [x - rect.x, y - rect.y]
    const last = ring[(i + ring.length - 1) % ring.length][1] >= foot
    const next = ring[(i + 1) % ring.length][1] >= foot
    if (y < foot || !(last || next)) return [at]
    const under: [number, number] = [at[0], below]
    return last && next ? [under] : next ? [at, under] : [under, at]
  })), rect.w, rect.h, 1, 3)
  const portrait = yield* portraitOn(rect)
  // Red: how far it is cut away; green: its edge. Opaque, so neither is lost to premultiplying.
  const pixels = new Uint8ClampedArray(rect.w * rect.h * 4)
  for (let p = 3; p < pixels.length; p += 4) pixels[p] = 255
  const ax = e[0] - s[0]
  const ay = e[1] - s[1]
  const aa = Math.max(1e-6, ax * ax + ay * ay)
  let any = false
  for (let p = 0; p < rect.w * rect.h; p += 1) {
    const x = rect.x + (p % rect.w) + 0.5
    const y = rect.y + Math.floor(p / rect.w) + 0.5
    // Cut well inside the ground; just short of the cut, its edge (outlined there as the drawing outlines it).
    // Near its own border the ground runs on past it (to the drawing's edge, or the box it was found in): taken from
    // a little inside, else the softening there would read as the ground's edge, outlined along the picture's foot.
    const row = Math.max(BORDER, Math.floor(p / rect.w))
    const column = Math.min(rect.w - 1 - BORDER, Math.max(BORDER, p % rect.w))
    const inside = field[Math.min(rect.h - 1 - BORDER, row) * rect.w + column] ?? field[p]
    // At its foot also as it is there: under an elbow drawn a few pixels off the foot there is none further in.
    const f = Math.max(inside, field[row * rect.w + column] ?? 0)
    const cut = smoothstep(0.85, 1, f)
    const edge = smoothstep(0.35, 0.6, f) * (1 - cut)
    if (edge + cut <= 0) continue
    const up = along(x, y, s, e)
    const fore = along(x, y, e, w, aside)
    const notFore = 1 - smoothstep(0.12, 0.25, fore.t) * (1 - smoothstep(foreReach * 0.9, foreReach * 1.1, fore.d))
    // Only where the portrait has nothing either: cut there, what lies under the arm held is the ground too. Elsewhere
    // the figure there still shows the portrait's arm beside the drawn one (cut there, a wave's cuff would stand out in its band).
    const about = Math.max(1 - smoothstep(reach * 0.9, reach * 1.1, up.d), past ? smoothstep(1, 1.05, ((x - s[0]) * ax + (y - s[1]) * ay) / aa) : 0)
    const zone = about * notFore * (1 - smoothstep(0.02, 0.2, portrait[p * 4 + 3] / 255))
    pixels[p * 4] = Math.round(cut * zone * 255)
    pixels[p * 4 + 1] = Math.round(edge * zone * 255)
    if (cut * zone > 0.004) any = true
  }
  return any ? { pixels, rect } : null
}

/** The body's picture (`body`, `size` over `box` of the canvas) in the coverage of `on`, a picture of `rect` a pixel each. */
export function arm3DBodyOver(on: Uint8ClampedArray, rect: { x: number; y: number; w: number; h: number }, body: Uint8ClampedArray, size: { width: number; height: number }, box: { x: number; y: number; w: number; h: number }): void {
  for (let row = 0; row < rect.h; row += 1) {
    const y = Math.floor((rect.y + row + 0.5 - box.y) / box.h * size.height)
    if (y < 0 || y >= size.height) continue
    for (let column = 0; column < rect.w; column += 1) {
      const x = Math.floor((rect.x + column + 0.5 - box.x) / box.w * size.width)
      if (x < 0 || x >= size.width) continue
      const o = (row * rect.w + column) * 4 + 3
      on[o] = Math.max(on[o], body[(y * size.width + x) * 4 + 3])
    }
  }
}

/** How far past the gesture's box a held arm is still cut: the modelled sleeve is a little wider than any drawn. */
const PAST = 80

/**
 * Where a bust's held arm is cut away, on its gesture's box and `PAST` about it (a pixel of the canvas each): `ground`'s
 * red and green (`arm3DGroundClip`), its edge carried on past its box (the line of it below only where it runs down:
 * one running along the picture's foot would go on as a thick stump), and in blue the forearm where the gesture draws none. Its sleeve is modelled round, wider than some are drawn, and what is past the drawing wears the picture beside
 * it: a piece of the chest, standing still over the one that moves. Only where the figure without the arm (`under`, the
 * body's picture over it) already shows what the gesture does there (`portrait`). `forearm` null: one that swings off its drawing.
 */
export function* arm3DHeldClipSteps(
  ground: { pixels: Uint8ClampedArray; rect: { x: number; y: number; w: number; h: number } } | null,
  gesture: { pixels: Uint8ClampedArray; width: number; height: number },
  box: { x: number; y: number; w: number; h: number },
  body: Uint8ClampedArray,
  under: Uint8ClampedArray,
  portrait: Uint8ClampedArray,
  forearm: { e: readonly number[]; w: readonly number[] } | null,
): Steps<{ pixels: Uint8ClampedArray; rect: { x: number; y: number; w: number; h: number } } | null> {
  const { width, height } = gesture
  const x0 = Math.floor(box.x) - PAST
  const y0 = Math.floor(box.y) - PAST
  const rect = { x: x0, y: y0, w: Math.ceil(box.x + box.w) + PAST - x0, h: Math.ceil(box.y + box.h) + PAST - y0 }
  const pixels = new Uint8ClampedArray(rect.w * rect.h * 4)
  const vx = forearm ? forearm.w[0] - forearm.e[0] : 0
  const vy = forearm ? forearm.w[1] - forearm.e[1] : 0
  const vv = Math.max(1e-6, vx * vx + vy * vy)
  let any = false
  for (let row = 0; row < rect.h; row += 1) {
    if (row > 0 && row % 64 === 0) yield
    const y = rect.y + row + 0.5
    for (let column = 0; column < rect.w; column += 1) {
      const x = rect.x + column + 0.5
      const o = (row * rect.w + column) * 4
      pixels[o + 3] = 255
      if (ground) {
        const { rect: g } = ground
        const gx = Math.floor(x - g.x)
        const gy = Math.floor(y - g.y)
        if (gx >= -PAST && gx < g.w + PAST && gy >= -PAST && gy < g.h + PAST) {
          const i = (Math.min(g.h - 1, Math.max(0, gy)) * g.w + Math.min(g.w - 1, Math.max(0, gx))) * 4
          const above = (Math.max(0, g.h - 1 - BORDER * 2) * g.w + Math.min(g.w - 1, Math.max(0, gx))) * 4
          const line = gy < g.h ? ground.pixels[i + 1] : Math.min(ground.pixels[i + 1], ground.pixels[above + 1])
          pixels[o] = Math.min(255, ground.pixels[i] + ground.pixels[i + 1] - line)
          pixels[o + 1] = line
        }
      }
      if (forearm) {
        // (Past the box as at its edge: the sleeve cut within it alone would leave a strip standing beside.)
        const lx = Math.min(width - 1, Math.max(0, Math.floor((x - box.x) / box.w * width)))
        const ly = Math.min(height - 1, Math.max(0, Math.floor((y - box.y) / box.h * height)))
        const i = (ly * width + lx) * 4
        const undrawn = 1 - smoothstep(0, 0.6, gesture.pixels[i + 3] / 255)
        if (undrawn > 0) {
          const b = body[i + 3] / 255
          const u = under[i + 3] / 255 * (1 - b)
          const p = portrait[i + 3] / 255
          let off = 255 * Math.abs(b + u - p)
          for (let c = 0; c < 3; c += 1) off += Math.abs(body[i + c] * b + under[i + c] * u - portrait[i + c] * p)
          const along = ((x - forearm.e[0]) * vx + (y - forearm.e[1]) * vy) / vv
          pixels[o + 2] = Math.round(255 * undrawn * (1 - smoothstep(24, 72, off)) * smoothstep(-0.05, 0.1, along))
        }
      }
      if (pixels[o] > 1 || pixels[o + 2] > 1) any = true
    }
  }
  return any ? { pixels, rect } : null
}

/**
 * The gesture layer split by its model's outlines: the hand alone (its skin and lines, fading across the
 * wrist below the drawn wrist point), the arm as the sleeve's source (its edge softened and steepened), and
 * the body the portrait's arm leaves bare. That body is the gesture's own picture beside its arm, and the
 * portrait's under it (neither picture has anything else there), only about where the portrait's arm lies.
 */
export function splitArm3DLayer(
  layer: { pixels: Uint8ClampedArray; width: number; height: number },
  model: Anime25DArmModel,
  /** Layer pixels to a model unit (the atlas may hold the layer smaller than drawn). */
  scale: number,
  /** On the layer's pixels: the portrait as it rests, its arm alone, and that arm spread a little. */
  portrait: { whole: Uint8ClampedArray; arm: Uint8ClampedArray; near: Uint8ClampedArray },
  /**
   * The body without the gesture's picture beside its arm: a standing figure's layers have what its hanging arm
   * hides (its coat's side, the hair behind), and each gesture draws that place anew its own way (a cape still
   * hanging there under the one the arm has lifted, its white ground between strands of hair), another at every
   * change of gesture.
   */
  portraitOnly = false,
): { hand: Uint8ClampedArray; arm: Uint8ClampedArray; body: Uint8ClampedArray; portraitArm: Float32Array } {
  return runSteps(splitArm3DLayerSteps(layer, model, scale, portrait, portraitOnly))
}

/**
 * A gesture's whole drawn hand (`layer`, `scale` of its pixels to a unit, whose corner lies at `at` on the gesture's
 * layer) with what was painted away of it made good in its skin, some way in from its outline (as `splitArm3DLayer`
 * does the hand's own picture): the modelled hand is cut where this one has nothing, for that is the ground beside it.
 */
export function arm3DWholeHand(layer: { pixels: Uint8ClampedArray; width: number; height: number }, model: Anime25DArmModel, scale: number, at: [number, number]): Uint8ClampedArray {
  const { pixels, width: w, height: h } = layer
  const rings = model.handOutline.map((ring) => ring.map(([x, y]): [number, number] => [x - at[0], y - at[1]]))
  const soft = coverage(rings, w, h, scale, 4 * scale)
  let out = pixels
  for (let p = 0; p < soft.length; p += 1) {
    const i = p * 4
    const a = pixels[i + 3] / 255
    const fill = (1 - a) * Math.max(0, Math.min(1, (soft[p] - 0.9) / 0.07))
    if (fill <= 0) continue
    if (out === pixels) out = pixels.slice()
    for (let c = 0; c < 3; c += 1) out[i + c] = (pixels[i + c] * a + model.skin[c] * fill) / (a + fill)
    out[i + 3] = (a + fill) * 255
  }
  return out
}

/**
 * A gesture's cut-out hand (`hand`, the gesture layer's pixels, changed in place) with what its outline bit off it given
 * back, from the whole drawn hand (`full`, whose uv is `map` of the layer's: offset, scale): a small patch of skin shut in
 * by its drawn lines, two fifths of whose edge or more are the hand's, the line about it, and where the drawing ends close
 * beside it, all of it up to there. A knuckle the outline cut across, or a palm in shadow it left out as a hole, is the
 * hand's; the neck and the hair beside a hand run on (past the picture's edge, too), or touch it along less. White is no skin, and what lies down from the wrist is left as it is.
 * (A small patch of the neck or of skin-coloured cloth, seen shut in between the fingers, cannot be told from the hand.)
 * `wrist` and `knuckle` (the middle one): the hand's, in the layer's pixels. A band of rows at a time: it yields after each.
 */
export function* arm3DMendHandSteps(hand: { pixels: Uint8ClampedArray; width: number; height: number }, full: { pixels: Uint8ClampedArray; width: number; height: number }, map: [number, number, number, number], model: Pick<Anime25DArmModel, 'skin' | 'shade'>, wrist: [number, number], knuckle: [number, number]): Steps<void> {
  const { pixels, width: w, height: h } = hand
  const { skin, shade } = model
  const toShade = skin.map((c, i) => c - shade[i])
  const span = Math.max(1e-6, toShade[0] ** 2 + toShade[1] ** 2 + toShade[2] ** 2)
  const light = (r: number, g: number, b: number) => 0.3 * r + 0.59 * g + 0.11 * b
  const dark = light(shade[0], shade[1], shade[2]) - 12
  const lightest = light(skin[0], skin[1], skin[2])
  const warm = 0.15 * (skin[0] - skin[2])
  const ux = knuckle[0] - wrist[0]
  const uy = knuckle[1] - wrist[1]
  const square = ux * ux + uy * uy
  // Where each pixel lies in the whole hand's picture (-1 off it), and what it is: 1 skin the cut-out
  // lacks, 2 a warm dark line, 3 what may lie at the drawing's edge with them (what is no darker than the skin, and any
  // of the three half see-through).
  const from = new Int32Array(w * h).fill(-1)
  const kind = new Uint8Array(w * h)
  for (let y = 0; y < h; y += 1) {
    if (y > 0 && y % 64 === 0) yield
    const fy = Math.floor(((y + 0.5) / h * map[3] + map[1]) * full.height)
    // (Said so, a place that is no number is off the picture.)
    if (!(fy >= 0 && fy < full.height)) continue
    for (let x = 0; x < w; x += 1) {
      const fx = Math.floor(((x + 0.5) / w * map[2] + map[0]) * full.width)
      if (!(fx >= 0 && fx < full.width)) continue
      const f = (fy * full.width + fx) * 4
      const p = y * w + x
      from[p] = f
      if (pixels[p * 4 + 3] >= 128) continue
      const r = skin[0] - full.pixels[f]
      const g = skin[1] - full.pixels[f + 1]
      const b = skin[2] - full.pixels[f + 2]
      // How far off the skin's own way into shadow it is.
      const t = Math.max(0, (r * toShade[0] + g * toShade[1] + b * toShade[2]) / span)
      const off = Math.sqrt((r - toShade[0] * t) ** 2 + (g - toShade[1] * t) ** 2 + (b - toShade[2] * t) ** 2) / 255
      const lit = light(full.pixels[f], full.pixels[f + 1], full.pixels[f + 2])
      const warmth = full.pixels[f] - full.pixels[f + 2]
      if (warmth >= warm) kind[p] = lit >= dark ? (off < 0.12 ? 1 : 0) : off < 0.35 ? 2 : 0
      if (kind[p] === 0 ? lit >= lightest : full.pixels[f + 3] < 250) kind[p] = 3
    }
  }
  yield
  const most = 0.1 * square
  // The patch each pixel is of, and the last one it was found beside.
  const seen = new Int32Array(w * h)
  const met = new Int32Array(w * h)
  const given: number[] = []
  let cells = 0
  for (let start = 0; start < kind.length; start += 1) {
    if (kind[start] !== 1 || seen[start] !== 0) continue
    cells += 1
    const cell = [start]
    let whole = true
    let along = 0
    seen[start] = cells
    for (let i = 0; i < cell.length; i += 1) {
      const p = cell[i]
      const x = p % w
      if (x === 0 || x === w - 1 || p < w || p >= kind.length - w) whole = false
      along += (x + 0.5 - wrist[0]) * ux + ((p - x) / w + 0.5 - wrist[1]) * uy
      const next = [x > 0 ? p - 1 : -1, x < w - 1 ? p + 1 : -1, p - w, p + w]
      for (const q of next) {
        if (q < 0 || q >= kind.length || kind[q] !== 1 || seen[q] !== 0) continue
        seen[q] = cells
        cell.push(q)
      }
    }
    if (!whole || cell.length > most || cell.length < 0.001 * square || along < 0.1 * square * cell.length) continue
    // What is about it, each pixel once: the hand's, of all.
    let about = 0
    let hands = 0
    for (const p of cell) {
      around(p, 1, w, h, (q) => {
        if (seen[q] === cells || met[q] === cells) return
        met[q] = cells
        about += 1
        if (pixels[q * 4 + 3] >= 128) hands += 1
      })
    }
    if (hands * 5 >= about * 2) { for (const p of cell) given.push(p) }
  }
  // How solid the drawing is there.
  const drawn = (p: number) => (from[p] < 0 ? 0 : full.pixels[from[p] + 3])
  // Where the drawing ends within five pixels of the patch, what is drawn up to there: its line, the pale light along it,
  // which is no skin, and its soft edge. (Hair or cloth of another colour in the way is not the hand's;
  // of a pixel all but clear, the colour says nothing.)
  const rim: number[] = []
  for (const p of given) {
    const x = p % w
    const y = (p - x) / w
    for (const [u, v] of AROUND) {
      for (let k = 1; k <= (u !== 0 && v !== 0 ? 3 : 5); k += 1) {
        const [a, b] = [x + u * k, y + v * k]
        const q = b * w + a
        if (a < 0 || a >= w || b < 0 || b >= h || from[q] < 0 || pixels[q * 4 + 3] >= 128) break
        if (drawn(q) >= 16 && kind[q] === 0) break
        if (drawn(q) >= 128) continue
        for (let i = 1; i <= k; i += 1) rim.push(p + (v * w + u) * i)
        break
      }
    }
  }
  const give = (p: number) => {
    for (let c = 0; c < 3; c += 1) pixels[p * 4 + c] = full.pixels[from[p] + c]
    pixels[p * 4 + 3] = drawn(p) >= 250 ? 255 : drawn(p)
  }
  for (const p of given) {
    // (With the soft edge the cut-out had there.)
    around(p, 2, w, h, (q) => drawn(q) >= 250 && (kind[q] === 2 || pixels[q * 4 + 3] >= 128) && give(q))
  }
  for (const p of given) give(p)
  for (const p of rim) { if (drawn(p) > pixels[p * 4 + 3]) give(p) }
}

/** The ways from a pixel to the eight about it, a row at a time. */
const AROUND = [[-1, -1], [0, -1], [1, -1], [-1, 0], [1, 0], [-1, 1], [0, 1], [1, 1]]

/** Each pixel within `r` of p, a square of them, p's own too. */
function around(p: number, r: number, w: number, h: number, take: (q: number) => void): void {
  const x = p % w
  const y = (p - x) / w
  for (let v = Math.max(0, y - r); v <= Math.min(h - 1, y + r); v += 1) {
    for (let u = Math.max(0, x - r); u <= Math.min(w - 1, x + r); u += 1) take(v * w + u)
  }
}

/** How far down the bone `a`–`b` (0 to 1) `x`, `y` is, and how far off it, or off what lies `off` it there. */
function along(x: number, y: number, a: readonly number[], b: readonly number[], off?: (t: number) => number): { t: number; d: number } {
  const dx = b[0] - a[0]
  const dy = b[1] - a[1]
  const t = Math.max(0, Math.min(1, ((x - a[0]) * dx + (y - a[1]) * dy) / Math.max(1e-6, dx * dx + dy * dy)))
  if (!off) return { t, d: Math.hypot(x - a[0] - dx * t, y - a[1] - dy * t) }
  const k = off(t) / Math.max(1e-6, Math.hypot(dx, dy))
  return { t, d: Math.hypot(x - a[0] - dx * t + dy * k, y - a[1] - dy * t - dx * k) }
}

/** How far off its bone a raised forearm's sleeve is drawn, by how far down it (elbow 0, wrist 1); undefined where it is on it. */
export function arm3DForeAside(model: Anime25DArmModel): ((t: number) => number) | undefined {
  return model.foreShift && ((t) => asideAt(model, (0.5 + 0.5 * Math.min(1, t / Math.max(1e-6, model.cuff))) * (model.radius.length - 1)))
}

/** How far off its bone the raised forearm's sleeve is drawn, `k` the place among all of `radius`: as `sleeveAside` has it there. */
function asideAt(model: Anime25DArmModel, k: number): number {
  const S = model.foreShift
  if (!S) return 0
  const x = Math.max(0, k - (model.radius.length - S.length))
  const i = Math.min(S.length - 2, Math.floor(x))
  const fore = sub(model.raised.wrist, model.raised.elbow)
  return (S[i] + (S[i + 1] - S[i]) * (x - i)) * (Math.hypot(fore[0], fore[1]) / Math.max(1e-6, len(fore)))
}

/** `splitArm3DLayer` a band of rows at a time: it yields after each. */
export function* splitArm3DLayerSteps(
  layer: { pixels: Uint8ClampedArray; width: number; height: number },
  model: Anime25DArmModel,
  scale: number,
  portrait: { whole: Uint8ClampedArray; arm: Uint8ClampedArray; near: Uint8ClampedArray },
  portraitOnly = false,
): Steps<{ hand: Uint8ClampedArray; arm: Uint8ClampedArray; body: Uint8ClampedArray; portraitArm: Float32Array }> {
  const { width: w, height: h, pixels } = layer
  const handCover = coverage(model.handOutline, w, h, scale)
  // The hand's softened: near 1 only some way in from its outline.
  const handSoft = coverage(model.handOutline, w, h, scale, 4 * scale)
  const armCover = coverage(model.armOutline, w, h, scale, 2 * scale)
  const armHard = coverage(model.armOutline, w, h, scale)
  const [hx, hy] = model.hand[0]
  const size = Math.hypot(model.hand[9][0] - hx, model.hand[9][1] - hy)
  const fx = model.raised.wrist[0] - model.raised.elbow[0]
  const fy = model.raised.wrist[1] - model.raised.elbow[1]
  const fl = Math.hypot(fx, fy) || 1
  const hand = new Uint8ClampedArray(pixels.length)
  const arm = new Uint8ClampedArray(pixels.length)
  const body = new Uint8ClampedArray(pixels.length)
  const portraitArm = new Float32Array(w * h)
  // The forearm's sleeve within its tube's core (0–255): a dark sleeve drawn over a dark coat differs from
  // the portrait too little to be in the measured outline, which then keeps only scraps of it.
  const [ex, ey] = model.raised.elbow
  const cuffX = ex + fx * model.cuff
  const cuffY = ey + fy * model.cuff
  const R = model.radius
  const vx = cuffX - ex
  const vy = cuffY - ey
  const vv = Math.max(1e-6, vx * vx + vy * vy)
  const core = (x: number, y: number) => {
    const t = Math.max(0, Math.min(1, ((x - ex) * vx + (y - ey) * vy) / vv))
    const k = (0.5 + 0.5 * t) * (R.length - 1)
    const j = Math.min(R.length - 2, Math.floor(k))
    const r = 0.8 * (R[j] + (R[j + 1] - R[j]) * (k - j))
    const aside = asideAt(model, k)
    const d = Math.hypot(x - ex - vx * t + fy / fl * aside, y - ey - vy * t - fx / fl * aside)
    return Math.max(0, Math.min(1, (r - d) * scale + 0.5)) * 255
  }
  // Past this far from the core's bone (its widest, and the half pixel its edge is softened by) there is none of it.
  const coreOut = 0.8 * Math.max(...R.map(Math.abs)) + 1 / scale + Math.max(0, ...(model.foreShift ?? []).map(Math.abs))
  const coreX0 = Math.min(ex, cuffX) - coreOut
  const coreX1 = Math.max(ex, cuffX) + coreOut
  const coreY0 = Math.min(ey, cuffY) - coreOut
  const coreY1 = Math.max(ey, cuffY) + coreOut
  // How far down the raised forearm (0 elbow, 1 wrist); a forearm modelled bare past its cuff.
  const bare = model.bare !== undefined
  const alongFore = (x: number, y: number) => ((x - ex) * fx + (y - ey) * fy) / (fl * fl)
  // Within the bare forearm as measured (its middle off the bone by its shift), up to its wrist: its skin drawn over
  // the portrait's own skin hardly changes the picture, so is not in the measured outline, and the forearm would take
  // next to none of it. Past the wrist the band would run on up a finger held out along the forearm, hollowing it.
  const bareAt = (x: number, y: number) => {
    const across = ((x - ex) * -fy + (y - ey) * fx) / fl - model.bareShift
    return Math.max(0, Math.min(1, ((model.bare ?? 0) - Math.abs(across)) * scale + 0.5))
  }
  const { whole, arm: portraitArms, near: nearby } = portrait
  for (let row = 0; row < h; row += 1) {
    if (row > 0 && row % 64 === 0) yield
    const y = row / scale
    const coreRow = y >= coreY0 && y <= coreY1
    for (let column = 0; column < w; column += 1) {
      const p = row * w + column
      const i = p * 4
      const a = pixels[i + 3]
      const hard = armHard[p]
      const x = column / scale
      if (hard > 0 || a > 0) {
        // The body: the gesture's beside its arm, over the portrait's under it.
        const near = Math.min(1, nearby[i + 3] / 255 * 3)
        const fa = portraitOnly ? 0 : a / 255 * (1 - hard) * near
        const pa = hard * portraitArms[i + 3] / 255
        portraitArm[p] = pa
        // (A standing figure's arm is the modelled one wherever it is: the portrait's arm under a gesture's would stand
        // on where it hangs, a ring and a sleeve's top under the armpit of an arm raised away from them.)
        const ba = portraitOnly ? 0 : fa + pa * (1 - fa)
        if (ba > 0) {
          body[i] = (pixels[i] * fa + whole[i] * pa * (1 - fa)) / ba
          body[i + 1] = (pixels[i + 1] * fa + whole[i + 1] * pa * (1 - fa)) / ba
          body[i + 2] = (pixels[i + 2] * fa + whole[i + 2] * pa * (1 - fa)) / ba
          body[i + 3] = ba * 255
        }
      }
      // The gesture's picture itself: the layer keeps only what differs from the portrait, so where it is
      // see-through the gesture drew what the portrait has (a dark sleeve over a dark coat). Left out, the
      // sleeve's texture would have holes there that its rings would fill as streaks.
      const armA = Math.max(
        coreRow && x >= coreX0 && x <= coreX1 ? core(x, y) : 0,
        Math.max(0, Math.min(255, (armCover[p] * 255 - 128) * 2.5 + 128)),
      )
      // The hand, and the bare forearm the wrist is modelled as: from just past the cuff on, the drawn skin.
      const covered = handCover[p]
      const handA = covered > 0 ? covered * Math.min(1, Math.max(0, ((x - hx) * fx + (y - hy) * fy) / fl + 0.12 * size) / (0.08 * size)) : 0
      let foreA = 0
      if (bare) {
        const down = alongFore(x, y)
        foreA = bareAt(x, y) * Math.min(1, Math.max(0, (down - model.cuff - 0.02) / 0.05), Math.max(0, (1.04 - down) / 0.04))
      }
      if (handA <= 0 && foreA <= 0 && armA <= 0) continue
      const k = a / 255
      // Only where either picture has anything: within the model's outline but past both (off the figure's edge, the
      // portrait cut there) it is solid black, which the sleeve's texture would take for cloth and a bare forearm wear.
      const have = k + (1 - k) * whole[i + 3] / 255
      // The hand is where its outline has it: painted away in the arm's picture, it is whole all the same, what is left
      // over its skin. Not along the outline itself, which can take in what is no hand (a pale fringe left by its cutting out).
      const fill = handA > 0 ? (1 - have) * Math.max(0, Math.min(1, (handSoft[p] - 0.9) / 0.07)) : 0
      for (let c = 0; c < 3; c += 1) {
        const seen = have > 0 ? (pixels[i + c] * k + whole[i + c] * (1 - k) * whole[i + 3] / 255) / have : 0
        hand[i + c] = fill > 0 ? (seen * have + model.skin[c] * fill) / (have + fill) : have > 0 || handA <= 0 ? seen : model.skin[c]
        arm[i + c] = seen
      }
      hand[i + 3] = Math.max(handA * (have + fill), foreA * have) * 255
      arm[i + 3] = armA * have
    }
  }
  return { hand, arm, body, portraitArm }
}

/** The drawn skin just up the hand from its wrist point: the brighter half of what is opaque there, 0–1 rgb. */
export function arm3DWristTone(hand: Uint8ClampedArray, w: number, h: number, shape: Arm3DShape, toLayer: (x: number, y: number) => [number, number]): [number, number, number] {
  const [wx, wy] = toLayer(...shape.hand[0])
  const [kx, ky] = toLayer(...shape.hand[9])
  const cx = wx + (kx - wx) * 0.15
  const cy = wy + (ky - wy) * 0.15
  const r = Math.max(4, Math.hypot(kx - wx, ky - wy) * 0.25)
  const got: number[][] = []
  for (let y = Math.max(0, Math.floor(cy - r)); y < Math.min(h, Math.ceil(cy + r)); y += 1) {
    for (let x = Math.max(0, Math.floor(cx - r)); x < Math.min(w, Math.ceil(cx + r)); x += 1) {
      const i = (y * w + x) * 4
      if (hand[i + 3] > 240 && Math.hypot(x - cx, y - cy) < r) got.push([hand[i], hand[i + 1], hand[i + 2]])
    }
  }
  if (got.length < 20) return shape.skin.map((c) => c / 255) as [number, number, number]
  got.sort((a, b) => b[0] + b[1] + b[2] - (a[0] + a[1] + a[2]))
  const top = got.slice(Math.floor(got.length * 0.1), Math.floor(got.length * 0.5))
  const tone = [0, 1, 2].map((c) => top.reduce((s, q) => s + q[c], 0) / top.length / 255) as [number, number, number]
  // A standing figure's wrist may wear a band there: what is far off its skin is not its skin.
  if (shape.restFore !== undefined && tone.some((v, c) => Math.abs(v - shape.skin[c] / 255) > 0.1)) return shape.skin.map((c) => c / 255) as [number, number, number]
  return tone
}

/**
 * A baked sleeve's rows from a short sleeve's end `from` to a little past the bare elbow's row `to` (shares of its
 * height) as the nearest skin from the row `to` on, where there is any: what hangs off the sleeve over the arm as it is drawn hanging (a
 * strap's end, the hem's lower side) would stay on the skin of the arm raised, a dark block by the elbow.
 */
export function bareBelowSleeve(px: Uint8Array, w: number, h: number, from: number, to: number, skin: readonly number[], shade: readonly number[]): void {
  const y0 = Math.max(0, Math.floor(from * h))
  const y1 = Math.min(h - 1, Math.floor((to + 0.12) * h))
  const ref = Math.min(h - 1, Math.floor(to * h))
  const off = (i: number, c: readonly number[]) => Math.hypot(px[i] - c[0], px[i + 1] - c[1], px[i + 2] - c[2])
  const bare = (i: number) => px[i + 3] > 0 && Math.min(off(i, skin), off(i, shade)) < 48
  for (let x = 0; x < w; x += 1) {
    // The nearest skin at or past the elbow's row in this place round the arm; none (the arm's own outline), left.
    let src = -1
    for (let y = ref; y <= y1 && src < 0; y += 1) { if (bare((y * w + x) * 4)) src = (y * w + x) * 4
}
    if (src < 0) continue
    for (let y = y1; y >= y0; y -= 1) {
      const i = (y * w + x) * 4
      if (bare(i)) src = i
      else px.copyWithin(i, src, src + 4)
    }
  }
}

/**
 * A cuff's last rows as its cloth all round: the portrait draws a hanging cuff open at its mouth, the shadowed
 * inside and the wrist in it, and worn round the modelled cuff that would stand on its face as a grey patch and a
 * wrist seen through the cloth. Down each column, what is no more coloured than skin (its trim and jewels stay)
 * takes the cuff's plain cloth from just above.
 */
export function clothCuffMouth(px: Uint8Array, w: number, h: number): void {
  const from = Math.floor(h * 0.88)
  const above = Math.floor(h * 0.76)
  const light = (i: number) => (px[i] * 0.3 + px[i + 1] * 0.59 + px[i + 2] * 0.11) / 255
  const tint = (i: number) => {
    const hi = Math.max(px[i], px[i + 1], px[i + 2])
    return hi > 0 ? (hi - Math.min(px[i], px[i + 1], px[i + 2])) / hi : 1
  }
  const plain = (i: number) => tint(i) < 0.24
  // A dark band worn round the cuff's end (a wristband over the sleeve) is its trim, not its mouth: dark right round
  // the ring, row after row, where a mouth is dark only within the cloth's rim.
  const lights: number[] = []
  for (let y = above; y < from; y += 1) {
    for (let x = 0; x < w; x += 1) {
      const i = (y * w + x) * 4
      if (px[i + 3] > 0 && plain(i)) lights.push(light(i))
    }
  }
  if (lights.length) {
    lights.sort((a, b) => a - b)
    const dark = lights[lights.length >> 1] * 0.5
    let banded = 0
    for (let y = from; y < h; y += 1) {
      let drawn = 0
      let under = 0
      for (let x = 0; x < w; x += 1) {
        const i = (y * w + x) * 4
        if (px[i + 3] === 0) continue
        drawn += 1
        if (light(i) < dark) under += 1
      }
      if (drawn > 0 && under >= 0.85 * drawn) banded += 1
    }
    if (banded >= 0.3 * (h - from)) return
  }
  for (let x = 0; x < w; x += 1) {
    const cloth: number[] = []
    for (let y = above; y < from; y += 1) {
      const i = (y * w + x) * 4
      if (px[i + 3] > 0 && plain(i)) cloth.push(i)
    }
    if (cloth.length < 3) continue
    cloth.sort((a, b) => light(a) - light(b))
    const ref = cloth[Math.floor(cloth.length * 0.75)]
    for (let y = from; y < h; y += 1) {
      const i = (y * w + x) * 4
      if (px[i + 3] > 0 && (tint(i) < 0.4 || (tint(i) < 0.6 && light(i) < light(ref) * 0.5))) px.set([px[ref], px[ref + 1], px[ref + 2]], i)
    }
  }
}

/**
 * Each row's unwritten texels (alpha 0) take the nearest written one round the ring; a row with none, the nearest row.
 * With `inset`, taken that many texels further into the written run (never past its middle): a run's edge is where
 * the picture saw the sleeve's side, its outline, and carried round the unseen side it would stand as a dark wedge.
 */
export function ringFill(px: Uint8Array, w: number, h: number, inset = 0): void {
  for (const _ of ringFillSteps(px, w, h, inset));
}

/**
 * `ringFill` a band of rows at a time: it yields after each, so a caller may give the page a frame between them.
 * A row is taken as its runs of written texels: each unwritten one lies in the gap between two of them round the ring
 * and takes the nearer, the one before it where both are as near.
 */
export function* ringFillSteps(px: Uint8Array, w: number, h: number, inset = 0, band = 128): Generator<void, void, void> {
  // A texel at a time, not a byte: `px` itself where it lies on a whole texel, else a copy put back at the end.
  const aligned = px.byteOffset % 4 === 0
  const bytes = aligned ? px : px.slice()
  const texels = new Uint32Array(bytes.buffer, bytes.byteOffset, w * h)
  const alpha = new Uint32Array(new Uint8Array([0, 0, 0, 255]).buffer)[0]
  const rowHas = new Uint8Array(h)
  // A row's runs of written texels, in order: where each starts, and the first texel past it.
  const starts = new Int32Array((w >> 1) + 1)
  const ends = new Int32Array((w >> 1) + 1)
  const fill = (row: number, from: number, count: number, value: number) => {
    const x = from % w
    const seam = Math.min(count, w - x)
    texels.fill(value, row + x, row + x + seam)
    if (count > seam) texels.fill(value, row, row + count - seam)
  }
  for (let y = 0; y < h; y += 1) {
    if (y > 0 && y % band === 0) yield
    const row = y * w
    let n = 0
    let on = false
    for (let x = 0; x < w; x += 1) {
      const has = (texels[row + x] & alpha) !== 0
      if (has === on) continue
      if (has) starts[n] = x
      else ends[n++] = x
      on = has
    }
    if (on) ends[n++] = w
    if (n === 0) continue
    rowHas[y] = 1
    if (n === 1 && ends[0] - starts[0] === w) continue
    // A run ending at the seam goes on into one starting there: one run, its start kept a turn back.
    if (n > 1 && starts[0] === 0 && ends[n - 1] === w) {
      starts[0] = starts[n - 1] - w
      n -= 1
    }
    for (let g = 0; g < n; g += 1) {
      // The gap past this run, round to the next one (itself, where it is the only one).
      const next = g + 1 < n ? g + 1 : 0
      const from = ends[g]
      const gap = starts[next] + (next === 0 ? w : 0) - from
      if (gap <= 0) continue
      // Its first half takes this run's end, the rest the next one's start, each `inset` in (never past its middle).
      const first = (gap + 1) >> 1
      const back = from - 1 - Math.min(inset, (from - starts[g] - 1) >> 1)
      const fore = starts[next] + Math.min(inset, (ends[next] - starts[next] - 1) >> 1)
      const before = (texels[row + (back + w) % w] | alpha) >>> 0
      const after = (texels[row + (fore + w) % w] | alpha) >>> 0
      fill(row, from, first, before)
      if (gap > first) fill(row, from + first, gap - first, after)
    }
  }
  for (let y = 0; y < h; y += 1) {
    if (rowHas[y]) continue
    let best = -1
    for (let k = 1; k < h && best < 0; k += 1) {
      if (y - k >= 0 && rowHas[y - k]) best = y - k
      else if (y + k < h && rowHas[y + k]) best = y + k
    }
    if (best >= 0) texels.copyWithin(y * w, best * w, (best + 1) * w)
  }
  if (!aligned) px.set(bytes)
}

/**
 * A texture's unwritten texels (alpha 0) made the written ones' colours spread smoothly into them (round the ring
 * across the seam; `w` and `h` powers of two): each takes the average of what is written near it, from as far as it
 * takes to find any. For the elbow's own pieces, most of which no drawing shows: the nearest written texel carried
 * along each row (`ringFill`) would stand on them as bars, a row's one dark texel at the drawing's edge drawn out all round.
 */
export function spreadFill(px: Uint8Array, w: number, h: number): void {
  if ((w & (w - 1)) !== 0 || (h & (h - 1)) !== 0) throw new Error('spreadFill: a power of two each way')
  type Level = FillLevel
  const levels: Level[] = [{ w, h, c: new Float32Array(w * h * 3), a: new Float32Array(w * h) }]
  for (let i = 0; i < w * h; i += 1) {
    if (px[i * 4 + 3] === 0) continue
    levels[0].a[i] = 1
    for (let k = 0; k < 3; k += 1) levels[0].c[i * 3 + k] = px[i * 4 + k]
  }
  // Each level half the last: what is written under each texel, summed, and how much of it is.
  while (levels[levels.length - 1].w > 1 && levels[levels.length - 1].h > 1) {
    const from = levels[levels.length - 1]
    const to: Level = { w: from.w >> 1, h: from.h >> 1, c: new Float32Array((from.w >> 1) * (from.h >> 1) * 3), a: new Float32Array((from.w >> 1) * (from.h >> 1)) }
    for (let y = 0; y < to.h; y += 1) {
      for (let x = 0; x < to.w; x += 1) {
        const o = y * to.w + x
        const top = 2 * y * from.w + 2 * x
        const under = (2 * y + 1) * from.w + 2 * x
        // (Nothing written under it: nothing to sum.)
        if (from.a[top] === 0 && from.a[top + 1] === 0 && from.a[under] === 0 && from.a[under + 1] === 0) continue
        sumQuarter(to, o, from, top)
        sumQuarter(to, o, from, top + 1)
        sumQuarter(to, o, from, under)
        sumQuarter(to, o, from, under + 1)
      }
    }
    levels.push(to)
  }
  // The last level as plain colour where it has any.
  const top = levels[levels.length - 1]
  for (let i = 0; i < top.a.length; i += 1) {
    if (top.a[i] <= 0) continue
    for (let k = 0; k < 3; k += 1) top.c[i * 3 + k] /= top.a[i]
    top.a[i] = 1
  }
  const between = new Float64Array(4)
  // Back down: what a level lacks, from the one above it (between its texels, so no blocks show).
  for (let l = levels.length - 2; l >= 0; l -= 1) {
    const to = levels[l]
    const from = levels[l + 1]
    for (let y = 0; y < to.h; y += 1) {
      const fy = Math.min(from.h - 1, Math.max(0, (y - 0.5) / 2))
      const y0 = Math.floor(fy)
      const y1 = Math.min(from.h - 1, y0 + 1)
      const ty = fy - y0
      for (let x = 0; x < to.w; x += 1) {
        const o = y * to.w + x
        if (to.a[o] >= 1) continue
        // (Half a texel off the level above's: a quarter past one of its texels, or three.)
        const x0 = x === 0 ? from.w - 1 : (x - 1) >> 1
        const x1 = x0 + 1 === from.w ? 0 : x0 + 1
        const tx = (x & 1) === 0 ? 0.75 : 0.25
        between[0] = between[1] = between[2] = between[3] = 0
        weigh(between, from, y0 * from.w + x0, (1 - tx) * (1 - ty))
        weigh(between, from, y0 * from.w + x1, tx * (1 - ty))
        weigh(between, from, y1 * from.w + x0, (1 - tx) * ty)
        weigh(between, from, y1 * from.w + x1, tx * ty)
        const a = between[3]
        if (a <= 0) continue
        // (The level above is whole by now: all of what is lacking here comes from it.)
        const lack = 1 - to.a[o]
        for (let k = 0; k < 3; k += 1) to.c[o * 3 + k] += between[k] / a * lack
        to.a[o] = 1
      }
    }
  }
  const { c, a } = levels[0]
  for (let i = 0; i < w * h; i += 1) {
    if (px[i * 4 + 3] > 0 || a[i] <= 0) continue
    for (let k = 0; k < 3; k += 1) px[i * 4 + k] = Math.round(c[i * 3 + k])
    px[i * 4 + 3] = 255
  }
}

/**
 * What a texture's drawn texels (alpha over 0) leave undrawn, worn from `cloth` (as large): the drawing's own colours
 * spread out from its edge (`spreadFill`), turning into the cloth's within `reach` texels of it, so neither ends in a
 * line across the other.
 */
export function clothFill(px: Uint8Array, cloth: Uint8Array, w: number, h: number, reach: number): void {
  for (const _ of clothFillSteps(px, cloth, w, h, reach)) { /* all at once */ }
}

/** `clothFill` in steps: it yields between its fills, so a caller may give the page a frame there. */
export function* clothFillSteps(px: Uint8Array, cloth: Uint8Array, w: number, h: number, reach: number): Generator<void, void, void> {
  // How many drawn texels are within `reach` of each, both ways (round the ring across the seam): summed along the
  // rows, then down them.
  const along = new Int32Array(w * h)
  for (let y = 0; y < h; y += 1) {
    const row = y * w
    let sum = 0
    for (let x = -reach; x <= reach; x += 1) sum += px[(row + (x + w) % w) * 4 + 3] > 0 ? 1 : 0
    for (let x = 0; x < w; x += 1) {
      along[row + x] = sum
      sum += px[(row + (x + reach + 1) % w) * 4 + 3] > 0 ? 1 : 0
      sum -= px[(row + (x - reach + w) % w) * 4 + 3] > 0 ? 1 : 0
    }
  }
  const drawn = new Uint8Array(w * h)
  for (let i = 0; i < w * h; i += 1) drawn[i] = px[i * 4 + 3] > 0 ? 1 : 0
  spreadFill(px, w, h)
  yield
  spreadFill(cloth, w, h)
  yield
  const down = new Int32Array(w)
  const add = (y: number, by: number) => {
    for (let x = 0; x < w; x += 1) down[x] += along[y * w + x] * by
  }
  for (let y = 0; y < Math.min(h, reach); y += 1) add(y, 1)
  for (let y = 0; y < h; y += 1) {
    if (y + reach < h) add(y + reach, 1)
    if (y > reach) add(y - reach - 1, -1)
    const all = (2 * reach + 1) * (Math.min(h - 1, y + reach) - Math.max(0, y - reach) + 1)
    for (let x = 0; x < w; x += 1) {
      const o = y * w + x
      // (Beside a straight edge half of what is about it is drawn.)
      const t = 1 - 2 * down[x] / all
      // (No cloth was seen at all: the drawing's own colours are kept.)
      if (drawn[o] > 0 || t <= 0 || cloth[o * 4 + 3] === 0) continue
      for (let k = 0; k < 3; k += 1) px[o * 4 + k] = Math.round(px[o * 4 + k] + (cloth[o * 4 + k] - px[o * 4 + k]) * t)
    }
  }
}

interface FillLevel { w: number; h: number; c: Float32Array; a: Float32Array }

/** A quarter of texel `i` of `from` added to texel `o` of `to`. */
function sumQuarter(to: FillLevel, o: number, from: FillLevel, i: number): void {
  const { c } = to
  const at = o * 3
  const of = i * 3
  to.a[o] += from.a[i] / 4
  c[at] += from.c[of] / 4
  c[at + 1] += from.c[of + 1] / 4
  c[at + 2] += from.c[of + 2] / 4
}

/** Texel `i` of `level` at `weight` added to `into` (rgb, then how much of it is written). */
function weigh(into: Float64Array, level: FillLevel, i: number, weight: number): void {
  const { a, c } = level
  const at = i * 3
  into[3] += a[i] * weight
  into[0] += c[at] * weight
  into[1] += c[at + 1] * weight
  into[2] += c[at + 2] * weight
}

/** Where each vertex of the hand lies in its picture, and how squarely the picture saw it (less over the tips). */
export function arm3DProject(m: Arm3DMesh, toPicture: (x: number, y: number) => [number, number]): [Float32Array, Float32Array] {
  const n = m.pos.length / 3
  const uv = new Float32Array(n * 2)
  const wt = new Float32Array(n)
  for (let i = 0; i < n; i += 1) {
    const [u, v] = toPicture(m.pos[i * 3], m.pos[i * 3 + 1])
    uv[i * 2] = u
    uv[i * 2 + 1] = v
    const t = Math.min(1, Math.max(0, (m.nrm[i * 3 + 2] - 0.1) / 0.3))
    wt[i] = t * t * (3 - 2 * t) * (1 - (m.tip?.[i] ?? 0))
  }
  return [uv, wt]
}

/**
 * The gesture as drawn (its layer over the portrait it leaves showing; layer pixels, `scale` to a model unit)
 * about its upper arm and elbow alone: not its forearm, which a wave swings away from the drawing. All of it
 * there, not only what was measured as arm: a dark sleeve drawn over the portrait's dark sleeve is not in the
 * arm's outline, and left out, the portrait's hanging cuff would show under the elbow. `front`, what the portrait
 * draws in front of the arm. `over` is laid over the sleeve; `beside` where the body under the drawn arm keeps the
 * portrait's own (`portraitArm`, its share there), which the sleeve does not quite cover: its hanging cuff would
 * show in bits about the raised elbow. `fore`, for a gesture whose forearm is held still (`still`), that forearm as
 * drawn on into the heel of its hand, laid over the arm after its hand wherever the modelled hand is not: the
 * modelled forearm and its sleeve's end are a tube's, the drawing's a cloth's (a kimono's slanting sleeve mouth).
 * `foreFront`, the same where the portrait draws in front of its arm, laid on only as the arm is all but held.
 */
export function arm3DUpperArmAlone(gesture: Uint8ClampedArray, portrait: Uint8ClampedArray, front: Uint8ClampedArray, w: number, h: number, model: Anime25DArmModel, scale: number, portraitArm: Float32Array, still = false): { over: Uint8ClampedArray; beside: Uint8ClampedArray; fore: Uint8ClampedArray | null; foreFront: Uint8ClampedArray | null } {
  const out = new Uint8ClampedArray(gesture.length)
  const beside = new Uint8ClampedArray(gesture.length)
  const fore = still ? new Uint8ClampedArray(gesture.length) : null
  const foreFront = still ? new Uint8ClampedArray(gesture.length) : null
  const { shoulder: s, elbow: e, wrist: wr } = model.raised
  const R = model.radius
  const half = R.length >> 1
  const upperR = 1.25 * Math.max(...R.slice(0, half + 1))
  const foreR = 1.1 * R.slice(half).reduce((a, b) => a + b, 0) / (R.length - half)
  // Out to its widest (a sleeve's mouth), not only its mean: the modelled one is as wide there.
  const foreWide = Math.max(foreR, 1.1 * Math.max(...R.slice(half)))
  const aside = arm3DForeAside(model)
  for (let p = 0; p < w * h; p += 1) {
    const x = (p % w) / scale
    const y = Math.floor(p / w) / scale
    const up = along(x, y, s, e)
    const forearm = along(x, y, e, wr, aside)
    const pastElbow = smoothstep(0.12, 0.25, forearm.t)
    const notFore = 1 - pastElbow * (1 - smoothstep(foreR * 0.9, foreR * 1.1, forearm.d))
    const keep = (1 - smoothstep(upperR * 0.9, upperR * 1.1, up.d)) * notFore
    const i = p * 4
    const k = gesture[i + 3] / 255
    const a = Math.max(k, portrait[i + 3] / 255)
    for (let c = 0; c < 3; c += 1) out[i + c] = beside[i + c] = gesture[i + c] * k + portrait[i + c] * (1 - k)
    // Not where the portrait draws in front of the arm (hair over the shoulder): that is drawn again over it as it
    // moves, else the drawing's still copy would show beside it, a grey smudge.
    out[i + 3] = a * keep * (1 - front[i + 3] / 255) * 255
    // Nothing beside the forearm either, however wide its drawn cuff: a wave swings it off the drawing.
    beside[i + 3] = portraitArm[p] * (1 - pastElbow) * (1 - front[i + 3] / 255) * 255
    if (fore) {
      for (let c = 0; c < 3; c += 1) fore[i + c] = out[i + c]
      const sleeve = 1 - smoothstep(foreWide * 1.15, foreWide * 1.35, forearm.d)
      const drawn = k * pastElbow * sleeve
      const before = drawn * (1 - front[i + 3] / 255)
      fore[i + 3] = before * 255
      // Where the portrait draws in front of its arm, apart: the modelled forearm is in front of that too (only the
      // upper arm has it drawn again over it), and left out, the tube would show across a chest drawn after the arm;
      // but laid on as soon as the arm comes near, the drawn forearm would show there faintly before the arm is in it.
      // Laid over `fore`, not added to it: as much of what `fore` left as makes the two the drawing's own (added, the
      // soft edges of what lies in front would fall short of it, a faint fringe).
      foreFront![i + 3] = before < 1 ? Math.min(1, (drawn - before) / (1 - before)) * 255 : 0
      for (let c = 0; c < 3; c += 1) foreFront![i + c] = out[i + c]
    }
  }
  return { over: out, beside, fore, foreFront }
}

/**
 * How far in from its outer edge a cut arm is still solid, in pixels of its picture, and how solid (0–255). A layer's box
 * is taken up to two clear pixels past its drawing: cut, it is solid from the third; drawn to its end, it fades out there first.
 */
const CUT_WITHIN = 3
const CUT_SOLID = 200

/**
 * The points (layer, vertex) of the hanging arm's outer edge, as they rest, where the picture's edge cuts it: `arm`,
 * its layers drawn alone, is solid along that edge a good way (a tenth of `height`), and nothing of `figure`, what of her
 * is always shown, lies farther out. Empty for one that ends inside the picture, as nearly all do. Only the drawing says:
 * a layer's own box is always straight, and so is a gesture's picture, whose arm may be cut where the hanging one is not.
 */
export function arm3DCutEdge(layers: ReadonlyArray<{ rest: ArrayLike<number> }>, arm: Pick<Arm3DPicture, 'pixels' | 'width' | 'height'>, figure: ReadonlyArray<{ rest: ArrayLike<number> }>, out: number, height: number): Array<[number, number]> {
  let solid = 0
  for (let y = 0; y < arm.height; y += 1) {
    for (let k = 0; k < Math.min(CUT_WITHIN, arm.width); k += 1) {
      if (arm.pixels[(y * arm.width + (out < 0 ? k : arm.width - 1 - k)) * 4 + 3] <= CUT_SOLID) continue
      solid += 1
      break
    }
  }
  if (!(solid > 0.1 * height)) return []
  const reach = (of: ReadonlyArray<{ rest: ArrayLike<number> }>) => {
    let edge = -Infinity
    for (const layer of of) {
      for (let i = 0; i < layer.rest.length; i += 2) edge = Math.max(edge, out * layer.rest[i])
    }
    return edge
  }
  const edge = reach(layers)
  if (reach(figure) > edge + CUT_WITHIN) return []
  const on: Array<[number, number]> = []
  layers.forEach((layer, l) => {
    for (let i = 0; i < layer.rest.length / 2; i += 1) {
      if (out * layer.rest[i * 2] >= edge - 0.5) on.push([l, i])
    }
  })
  return on
}

/** A sleeve's outline as dark as the drawings have theirs where nothing is measured (a standing figure's, always). */
export const ARM3D_INK = 0.4

/**
 * How dark the picture draws the line round its arm, of the cloth just inside it (1 as light as the cloth): the
 * modelled sleeve's outline is drawn that dark. At a fixed darkness a picture lined pale (lilac on lilac) would wear a
 * near-black line where its forearm lay over its own sleeve, harder than any line it draws. `arm`: the arm alone
 * (RGBA). The darker fifth along its edge against the middle of what lies a little further in; never darker than
 * `ARM3D_INK`, and that where too little is found.
 */
export function arm3DInk(arm: Uint8ClampedArray, width: number, height: number): number {
  const solid = (x: number, y: number) => x >= 0 && y >= 0 && x < width && y < height && arm[(y * width + x) * 4 + 3] > 250
  // Eight points round a pixel, in whole pixels off it.
  const ringOf = (r: number) => {
    const ring = new Int32Array(16)
    for (let k = 0; k < 8; k += 1) {
      const a = k * Math.PI / 4
      ring[k * 2] = Math.round(Math.cos(a) * r)
      ring[k * 2 + 1] = Math.round(Math.sin(a) * r)
    }
    return ring
  }
  const ringed = (x: number, y: number, ring: Int32Array) => {
    for (let k = 0; k < 16; k += 2) {
      if (!solid(x + ring[k], y + ring[k + 1])) return false
    }
    return true
  }
  const luma = (x: number, y: number) => {
    const i = (y * width + x) * 4
    return 0.299 * arm[i] + 0.587 * arm[i + 1] + 0.114 * arm[i + 2]
  }
  const r = Math.max(2, Math.round(Math.max(width, height) / 400))
  const [close, further, deep] = [ringOf(r * 2), ringOf(r * 5), ringOf(r * 9)]
  const edge: number[] = []
  const inside: number[] = []
  for (let y = 0; y < height; y += 2) {
    for (let x = 0; x < width; x += 2) {
      if (!solid(x, y)) continue
      if (!ringed(x, y, close)) edge.push(luma(x, y))
      else if (ringed(x, y, further) && !ringed(x, y, deep)) inside.push(luma(x, y))
    }
  }
  if (edge.length < 200 || inside.length < 200) return ARM3D_INK
  edge.sort((a, b) => a - b)
  inside.sort((a, b) => a - b)
  const cloth = inside[inside.length >> 1]
  if (cloth < 1) return ARM3D_INK
  return Math.max(ARM3D_INK, Math.min(0.8, edge[Math.floor(edge.length * 0.2)] / cloth))
}
