import type { Anime25DPlaybackLayer } from '../package/types'
import type { CroppedLayerPixels } from '../render/webglRuntime'

/**
 * Where an accessory catches the light: the few highlights painted on an
 * earring, a hair ornament or a necklace (a gem's facet, a bead's shine),
 * found in the layer's own pixels when the package is loaded. The package
 * says nothing of them; the player glints there now and then
 * (accessoryGlint). Picking matters more than the glint: a pale ribbon or a
 * light edge of cloth that sparkled would cheapen the drawing, so only small,
 * round, near-white dabs well inside the piece count, and a piece with none
 * that passes never glints.
 */

/** The roles that glint: what is worn as jewellery. */
export const GLINT_ROLES: ReadonlySet<string> = new Set(['earwear', 'headwear', 'neckwear'])

/** A highlight is near white: L* (as 0–255) above this, HSV saturation (0–255) below. */
const LIGHTNESS = 215
const SATURATION = 80
/** ...and stands out from what is round it by this much L*, over a blur of this many pixels. */
const CONTRAST = 25
const SURROUND_SIGMA = 3
/** A pixel of the piece, not its soft edge. */
const SOLID_ALPHA = 200
/** Its share of the piece's solid pixels, and at least this many pixels: a speck is noise, a patch is cloth. */
const MAX_SHARE = 0.03
const MIN_PIXELS = 3
/** How fully it fills its convex hull: a dab, not a streak along an edge. */
const MIN_SOLIDITY = 0.75
/** It lies this many pixels inside the piece: a light rim is the edge, not a shine on it. */
const INSET = 2
/**
 * At most this many a piece, this far apart as a share of the piece's
 * diagonal; a second only as strong as this share of the first: a weaker one
 * is mostly a ribbon's sheen or a petal's light edge.
 */
const MAX_SPOTS = 2
const MIN_SPACING = 0.15
const NEXT_SHARE = 0.7
/**
 * This many dabs alike on one piece are a printed pattern (dots on a ribbon, lace), not a shine: none glints. A string
 * of pearls lit as evenly goes without glints too, the safer way to be wrong.
 */
const PATTERN = 5

export interface AccessoryGlintSpot {
  /** Its centre on the canvas, at rest. */
  x: number
  y: number
  /** Its radius on the canvas. */
  radius: number
  /** Its own colour, straight, 0–1: a glint takes a little of it. */
  color: readonly [number, number, number]
  /** How strongly it stands out: the stronger glint more often. */
  score: number
}

/**
 * The layer's highlights worth a glint, strongest first, from its pixels as
 * cropped from the atlas. None for a layer of another role or one that has
 * none that passes.
 */
export function findAccessoryGlintSpots(
  source: Pick<Anime25DPlaybackLayer, 'role' | 'x' | 'y' | 'w' | 'h'>,
  image: Readonly<CroppedLayerPixels> | null,
): AccessoryGlintSpot[] {
  if (!image || !GLINT_ROLES.has(source.role) || !(source.w > 0) || !(source.h > 0)) return []
  const { width, height, pixels } = image
  const count = width * height
  if (count === 0 || pixels.length < count * 4) return []
  const solid = new Uint8Array(count)
  const lightness = new Float32Array(count)
  const weighted = new Float32Array(count)
  const cover = new Float32Array(count)
  let solidCount = 0
  for (let index = 0; index < count; index += 1) {
    const offset = index * 4
    lightness[index] = lStar(pixels[offset]!, pixels[offset + 1]!, pixels[offset + 2]!)
    if (pixels[offset + 3]! > SOLID_ALPHA) {
      solid[index] = 1
      cover[index] = 1
      weighted[index] = lightness[index]!
      solidCount += 1
    }
  }
  if (solidCount === 0) return []
  const surround = blur(weighted, width, height, SURROUND_SIGMA)
  const surroundCover = blur(cover, width, height, SURROUND_SIGMA)
  const candidate = new Uint8Array(count)
  const contrast = new Float32Array(count)
  for (let index = 0; index < count; index += 1) {
    if (!solid[index] || lightness[index]! <= LIGHTNESS) continue
    const offset = index * 4
    if (saturation(pixels[offset]!, pixels[offset + 1]!, pixels[offset + 2]!) >= SATURATION) continue
    const around = surroundCover[index]! > 0 ? surround[index]! / surroundCover[index]! : 0
    contrast[index] = lightness[index]! - around
    if (contrast[index]! > CONTRAST) candidate[index] = 1
  }
  // Inside the piece by INSET: the solid pixels shrunk that far.
  const inside = shrink(solid, width, height, INSET)
  const scaleX = source.w / width
  const scaleY = source.h / height
  const found: AccessoryGlintSpot[] = []
  for (const piece of pieces(candidate, width, height)) {
    if (piece.length < MIN_PIXELS || piece.length > Math.max(MIN_PIXELS, solidCount * MAX_SHARE)) continue
    if (!piece.every((index) => inside[index])) continue
    if (solidity(piece, width) < MIN_SOLIDITY) continue
    let x = 0
    let y = 0
    let standOut = 0
    const color = [0, 0, 0]
    for (const index of piece) {
      x += index % width + 0.5
      y += Math.floor(index / width) + 0.5
      standOut += contrast[index]!
      for (let channel = 0; channel < 3; channel += 1) color[channel]! += pixels[index * 4 + channel]! / 255
    }
    const n = piece.length
    found.push({
      x: source.x + (x / n) * scaleX,
      y: source.y + (y / n) * scaleY,
      radius: Math.sqrt(n / Math.PI) * Math.sqrt(scaleX * scaleY),
      color: [color[0]! / n, color[1]! / n, color[2]! / n],
      score: (standOut / n) * Math.sqrt(n),
    })
  }
  found.sort((a, b) => b.score - a.score)
  if (found.filter((spot) => spot.score >= found[0]!.score * NEXT_SHARE).length >= PATTERN) return []
  const spacing = MIN_SPACING * Math.hypot(source.w, source.h)
  const kept: AccessoryGlintSpot[] = []
  for (const spot of found) {
    if (kept.length >= MAX_SPOTS || (kept.length > 0 && spot.score < kept[0]!.score * NEXT_SHARE)) break
    if (kept.every((other) => Math.hypot(other.x - spot.x, other.y - spot.y) >= spacing)) kept.push(spot)
  }
  return kept
}

/** Where a point lies in a mesh at rest: a triangle and its weights there, to find it again once deformed. */
export interface MeshPlace {
  triangle: number
  weights: readonly [number, number, number]
}

/** The triangle of `indices` over `rest` (x, y pairs) that holds the point, or the nearest one; null without any. */
export function placeInMesh(rest: Float32Array, indices: Uint16Array, x: number, y: number): MeshPlace | null {
  let best: MeshPlace | null = null
  let bestOutside = Infinity
  for (let triangle = 0; triangle + 2 < indices.length; triangle += 3) {
    const a = indices[triangle]! * 2
    const b = indices[triangle + 1]! * 2
    const c = indices[triangle + 2]! * 2
    const ax = rest[a]!
    const ay = rest[a + 1]!
    const v0x = rest[b]! - ax
    const v0y = rest[b + 1]! - ay
    const v1x = rest[c]! - ax
    const v1y = rest[c + 1]! - ay
    const denominator = v0x * v1y - v1x * v0y
    if (Math.abs(denominator) < 1e-9) continue
    const px = x - ax
    const py = y - ay
    const u = (px * v1y - v1x * py) / denominator
    const v = (v0x * py - px * v0y) / denominator
    const w = 1 - u - v
    // How far outside the triangle the point is, in its own weights.
    const outside = Math.max(0, -u) + Math.max(0, -v) + Math.max(0, -w)
    if (outside < bestOutside) {
      bestOutside = outside
      best = { triangle, weights: [w, u, v] }
      if (outside === 0) break
    }
  }
  return best
}

/** The place's point in `positions` (deformed as `rest` was laid out), written to `out`. */
export function pointAt(
  positions: Float32Array,
  indices: Uint16Array,
  place: Readonly<MeshPlace>,
  out: { x: number; y: number },
): { x: number; y: number } {
  const a = indices[place.triangle]! * 2
  const b = indices[place.triangle + 1]! * 2
  const c = indices[place.triangle + 2]! * 2
  const [wa, wb, wc] = place.weights
  out.x = positions[a]! * wa + positions[b]! * wb + positions[c]! * wc
  out.y = positions[a + 1]! * wa + positions[b + 1]! * wb + positions[c + 1]! * wc
  return out
}

/** The 4-connected pieces of `mask`. */
function pieces(mask: Uint8Array, width: number, height: number): number[][] {
  const seen = new Uint8Array(mask.length)
  const stack: number[] = []
  const result: number[][] = []
  for (let start = 0; start < mask.length; start += 1) {
    if (!mask[start] || seen[start]) continue
    const piece: number[] = []
    seen[start] = 1
    stack.push(start)
    while (stack.length > 0) {
      const index = stack.pop()!
      piece.push(index)
      const x = index % width
      const near = [x > 0 ? index - 1 : -1, x < width - 1 ? index + 1 : -1, index - width, index + width]
      for (const next of near) {
        if (next < 0 || next >= width * height || seen[next] || !mask[next]) continue
        seen[next] = 1
        stack.push(next)
      }
    }
    result.push(piece)
  }
  return result
}

/** The mask shrunk by `by` pixels each way, diagonals included; the image's border counts as outside. */
function shrink(mask: Uint8Array, width: number, height: number, by: number): Uint8Array {
  let current = mask
  for (let step = 0; step < by; step += 1) {
    const next = new Uint8Array(current.length)
    for (let y = 0; y < height; y += 1) {
      for (let x = 0; x < width; x += 1) {
        const index = y * width + x
        if (!current[index] || x === 0 || y === 0 || x === width - 1 || y === height - 1) continue
        next[index] = current[index - 1]! & current[index + 1]! & current[index - width]! & current[index + width]!
          & current[index - width - 1]! & current[index - width + 1]! & current[index + width - 1]! & current[index + width + 1]!
      }
    }
    current = next
  }
  return current
}

/** A separable Gaussian, edges clamped. */
function blur(image: Float32Array, width: number, height: number, sigma: number): Float32Array {
  const radius = Math.ceil(sigma * 3)
  const kernel = new Float32Array(radius * 2 + 1)
  let sum = 0
  for (let i = -radius; i <= radius; i += 1) sum += kernel[i + radius] = Math.exp(-(i * i) / (2 * sigma * sigma))
  for (let i = 0; i < kernel.length; i += 1) kernel[i]! /= sum
  const across = new Float32Array(image.length)
  const out = new Float32Array(image.length)
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      let value = 0
      for (let i = -radius; i <= radius; i += 1) value += image[y * width + Math.min(width - 1, Math.max(0, x + i))]! * kernel[i + radius]!
      across[y * width + x] = value
    }
  }
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      let value = 0
      for (let i = -radius; i <= radius; i += 1) value += across[Math.min(height - 1, Math.max(0, y + i)) * width + x]! * kernel[i + radius]!
      out[y * width + x] = value
    }
  }
  return out
}

/** The piece's area over the area of the convex hull of its pixels' squares. */
function solidity(piece: readonly number[], width: number): number {
  const corners: Array<[number, number]> = []
  for (const index of piece) {
    const x = index % width
    const y = (index - x) / width
    corners.push([x, y], [x + 1, y], [x, y + 1], [x + 1, y + 1])
  }
  corners.sort((a, b) => a[0] - b[0] || a[1] - b[1])
  const cross = (o: [number, number], a: [number, number], b: [number, number]) =>
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
  const hull = (points: Array<[number, number]>) => {
    const chain: Array<[number, number]> = []
    for (const point of points) {
      while (chain.length >= 2 && cross(chain.at(-2)!, chain.at(-1)!, point) <= 0) chain.pop()
      chain.push(point)
    }
    return chain.slice(0, -1)
  }
  const outline = [...hull(corners), ...hull([...corners].reverse())]
  let area = 0
  for (let index = 0; index < outline.length; index += 1) {
    const [ax, ay] = outline[index]!
    const [bx, by] = outline[(index + 1) % outline.length]!
    area += ax * by - bx * ay
  }
  return area !== 0 ? piece.length / (Math.abs(area) / 2) : 0
}

/** CIE L* of an sRGB colour, as 0–255. */
function lStar(r: number, g: number, b: number): number {
  const y = 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
  const f = y > 216 / 24389 ? Math.cbrt(y) : (24389 / 27 * y + 16) / 116
  return (116 * f - 16) * 2.55
}

function linear(channel: number): number {
  const c = channel / 255
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
}

/** HSV saturation, as 0–255. */
function saturation(r: number, g: number, b: number): number {
  const max = Math.max(r, g, b)
  return max === 0 ? 0 : (max - Math.min(r, g, b)) / max * 255
}
