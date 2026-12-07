// A package's light atlas (docs/light.md §7): for each texel of its atlas, which way the figure's surface faces there
// and how far forward it is, for the light to shade by and to cast shadows across. Made from the atlas alone: each
// layer rounded from its own outline, set at its own depth. Nothing here touches the DOM or the GPU, so a server makes
// the same atlas a browser does.

/** What the light atlas needs of a layer: where it lies in the atlas (shares of its size), what it is, how deep. */
export interface FigureLightAtlasLayer {
  atlas?: { x: number, y: number, w: number, h: number } | null
  role: string
  depth?: number
}

/**
 * Layers the light passes through: features drawn on the face and effects over it. They take the surface of what is
 * behind them, so a mouth or an eyelash neither bumps the face nor shades it.
 */
const FLAT_ROLE = /^(?:mouth|nose|eye|iri|maniac|lovestruck|anger|speechless|accent)/

/**
 * A layer's surface is where it is at least this opaque (of 255). What it paints more thinly than that (a shadow it
 * lays on the skin under it, a soft glow) has no surface of its own: the light sees what lies behind.
 */
const SOLID = 128

/** How far out a layer is read past its own rectangle, so its outline rounds the same at the rectangle's edge. */
const MARGIN = 48
/** The blurs a layer's outline is rounded over (radius in atlas texels, weight); a face only broadly. */
const SCALES: ReadonlyArray<readonly [number, number]> = [[3, 0.25], [9, 0.35], [22, 0.4]]
const FACE_SCALES: ReadonlyArray<readonly [number, number]> = [[24, 0.4], [44, 0.6]]
/** How steeply the rounding turns the surface; the most it may lean (the normal's xy length). */
const LEAN = 0.9
/** A face leans far less: its painted shading is not physical, and a rounded cheek puts a patch of shade on it. */
const FACE_LEAN = 0.25
const MOST_LEAN = 0.92
/**
 * A layer's height: its depth from 0.5…1.3 onto 0…0.85, plus this much of its own rounding. The rounding is kept
 * under what casts a shadow (docs/light.md §4), so a layer never shades itself: only what is a layer in front does.
 */
const DEPTH_SHARE = 0.85
const ROUND_SHARE = 0.03

function boxBlur(source: Float32Array, width: number, height: number, radius: number): Float32Array {
  const across = new Float32Array(width * height)
  const out = new Float32Array(width * height)
  const count = 2 * radius + 1
  for (let y = 0; y < height; y += 1) {
    const row = y * width
    let sum = 0
    for (let x = -radius; x <= radius; x += 1) sum += source[row + Math.min(width - 1, Math.max(0, x))]!
    for (let x = 0; x < width; x += 1) {
      across[row + x] = sum / count
      sum += source[row + Math.min(width - 1, x + radius + 1)]! - source[row + Math.max(0, x - radius)]!
    }
  }
  for (let x = 0; x < width; x += 1) {
    let sum = 0
    for (let y = -radius; y <= radius; y += 1) sum += across[Math.min(height - 1, Math.max(0, y)) * width + x]!
    for (let y = 0; y < height; y += 1) {
      out[y * width + x] = sum / count
      sum += across[Math.min(height - 1, y + radius + 1) * width + x]! - across[Math.max(0, y - radius) * width + x]!
    }
  }
  return out
}

/** The same small offset for the same texel and channel everywhere: 8 bits a channel then band less. */
function dither(index: number, channel: number): number {
  let h = Math.imul(index * 4 + channel + 1, 0x9E3779B1)
  h ^= h >>> 15
  h = Math.imul(h, 0x85EBCA6B)
  h ^= h >>> 13
  return (h >>> 0) / 4294967296
}

/**
 * The light atlas for an atlas of `width` × `height` RGBA texels (alpha not premultiplied) and its layers: RGBA, not
 * premultiplied, laid out as the atlas is. Red and green hold the surface normal's x and y (128 is none; x right, y
 * down, as the layer is drawn at rest), blue its height (0 the back, 255 the front), alpha the layer's own alpha.
 * Texels of layers the light passes through, and texels outside every layer, are clear.
 */
export function makeFigureLightAtlas(
  pixels: Uint8ClampedArray | Uint8Array,
  width: number,
  height: number,
  layers: readonly FigureLightAtlasLayer[],
): Uint8ClampedArray {
  const out = new Uint8ClampedArray(width * height * 4)
  if (pixels.length < out.length) return out
  for (const layer of layers) {
    const rect = layer.atlas
    if (!rect || FLAT_ROLE.test(layer.role)) continue
    const left = Math.max(0, Math.round(rect.x * width))
    const top = Math.max(0, Math.round(rect.y * height))
    const w = Math.min(width - left, Math.round(rect.w * width))
    const h = Math.min(height - top, Math.round(rect.h * height))
    if (!(w >= 2 && h >= 2)) continue
    const pw = w + 2 * MARGIN
    const ph = h + 2 * MARGIN
    const alpha = new Float32Array(pw * ph)
    for (let y = 0; y < h; y += 1) {
      for (let x = 0; x < w; x += 1) {
        const a = pixels[((top + y) * width + left + x) * 4 + 3]!
        alpha[(y + MARGIN) * pw + x + MARGIN] = a >= SOLID ? a / 255 : 0
      }
    }
    const rounding = new Float32Array(pw * ph)
    const slopeX = new Float32Array(pw * ph)
    const slopeY = new Float32Array(pw * ph)
    for (const [radius, weight] of layer.role === 'face' ? FACE_SCALES : SCALES) {
      const blurred = boxBlur(boxBlur(alpha, pw, ph, radius), pw, ph, radius)
      for (let y = 1; y < ph - 1; y += 1) {
        for (let x = 1; x < pw - 1; x += 1) {
          const i = y * pw + x
          rounding[i] += weight * blurred[i]!
          slopeX[i] += weight * radius * (blurred[i + 1]! - blurred[i - 1]!)
          slopeY[i] += weight * radius * (blurred[i + pw]! - blurred[i - pw]!)
        }
      }
    }
    const lean_ = layer.role === 'face' ? FACE_LEAN : LEAN
    const depth = typeof layer.depth === 'number' && Number.isFinite(layer.depth) ? layer.depth : 1
    const base = Math.min(1, Math.max(0, (depth - 0.5) / 0.8)) * DEPTH_SHARE
    for (let y = 0; y < h; y += 1) {
      for (let x = 0; x < w; x += 1) {
        const texel = (top + y) * width + left + x
        const a = pixels[texel * 4 + 3]!
        if (a < SOLID) continue
        const i = (y + MARGIN) * pw + x + MARGIN
        let nx = -slopeX[i]! * lean_
        let ny = -slopeY[i]! * lean_
        // Not Math.hypot: its last bit differs between engines, and this decides a branch.
        const lean = Math.sqrt(nx * nx + ny * ny)
        if (lean > MOST_LEAN) {
          nx *= MOST_LEAN / lean
          ny *= MOST_LEAN / lean
        }
        out[texel * 4] = Math.floor((nx * 0.5 + 0.5) * 255 + dither(texel, 0))
        out[texel * 4 + 1] = Math.floor((ny * 0.5 + 0.5) * 255 + dither(texel, 1))
        out[texel * 4 + 2] = Math.floor(Math.min(1, base + ROUND_SHARE * rounding[i]!) * 255 + dither(texel, 2))
        out[texel * 4 + 3] = a
      }
    }
  }
  return out
}
