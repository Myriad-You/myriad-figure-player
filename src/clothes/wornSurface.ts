import type { Anime25DPlaybackLayer } from '../package/types'
import type { CroppedLayerPixels } from '../render/webglRuntime'
import { isAnime25DLiningPiece } from '../package/anime25dLayerSemantics'

// What the body wears as one surface (docs/format.md §5.14.5): the layers of role `topwear` (or `bottomwear`) of a
// figure split into pieces, which the player turns, bends and pins as it does the one such layer of a figure not
// split. Split pieces of one surface share a canvas rectangle so they mesh and deform alike; what the player measures
// of the surface it measures on them drawn together.

type ReadPixels = (layer: Anime25DPlaybackLayer) => CroppedLayerPixels | null

/**
 * The layers of `role` but linings, in drawing order, as one surface: the one layer there is, or several when at
 * least one names its piece (so a split figure, even if an unsplit remnant omits `piece` per §5.14.2) and all lie on
 * one rectangle. Null for none, and for several of an unsplit figure where no layer names a piece.
 */
export function wornSurface(layers: readonly Anime25DPlaybackLayer[], role: 'topwear' | 'bottomwear'): readonly Anime25DPlaybackLayer[] | null {
  const worn = layers.filter(layer => layer.role === role && !isAnime25DLiningPiece(layer.name))
  if (worn.length === 1) return worn
  const [first] = worn
  if (!first || !worn.some(layer => layer.piece !== undefined) || !worn.every(layer => sameRectangle(layer, first))) return null
  return worn
}

export function sameRectangle(a: Anime25DPlaybackLayer, b: Anime25DPlaybackLayer): boolean {
  return a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h
}

/**
 * The surface's pixels: its layers' drawn one over another in order, at the size the first is read at (each of the
 * others read at the nearest of its own pixels). One layer's are its own.
 */
export function surfacePixels(surface: readonly Anime25DPlaybackLayer[], read: ReadPixels): CroppedLayerPixels | null {
  const [first, ...rest] = surface
  const base = first && read(first)
  if (!base || base.width <= 0 || base.height <= 0) return null
  if (rest.length === 0) return base
  const { width, height } = base
  const out = new Uint8ClampedArray(base.pixels)
  for (const layer of rest) {
    const own = read(layer)
    if (!own || own.width <= 0 || own.height <= 0) continue
    for (let y = 0; y < height; y++) {
      const sy = Math.min(own.height - 1, Math.floor((y + 0.5) * own.height / height))
      for (let x = 0; x < width; x++) {
        const sx = Math.min(own.width - 1, Math.floor((x + 0.5) * own.width / width))
        const s = (sy * own.width + sx) * 4
        const top = own.pixels[s + 3]! / 255
        if (top === 0) continue
        const d = (y * width + x) * 4
        const under = out[d + 3]! / 255 * (1 - top)
        const alpha = top + under
        for (let c = 0; c < 3; c++) out[d + c] = (own.pixels[s + c]! * top + out[d + c]! * under) / alpha
        out[d + 3] = alpha * 255
      }
    }
  }
  return { pixels: out, width, height }
}

/**
 * Pixels repainted on the surface, given back to its layers: each changed pixel to the topmost layer drawn there (the
 * first, where none is), each layer's pixels with its share of the change. Only the layers that take some are listed.
 */
export function shareSurfacePatch(
  surface: readonly Anime25DPlaybackLayer[],
  before: CroppedLayerPixels,
  after: CroppedLayerPixels,
  read: ReadPixels,
): Array<{ layer: Anime25DPlaybackLayer, pixels: CroppedLayerPixels }> {
  const owns = surface.map(layer => read(layer))
  const shares = new Map<number, Uint8ClampedArray>()
  const { width, height } = before
  if (width <= 0 || height <= 0) return []
  const sampleAt = (own: CroppedLayerPixels, x: number, y: number): [number, number] => [
    own.width === width ? x : Math.min(own.width - 1, Math.floor((x + 0.5) * own.width / width)),
    own.height === height ? y : Math.min(own.height - 1, Math.floor((y + 0.5) * own.height / height)),
  ]
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const d = (y * width + x) * 4
      const same = before.pixels[d] === after.pixels[d] && before.pixels[d + 1] === after.pixels[d + 1]
        && before.pixels[d + 2] === after.pixels[d + 2] && before.pixels[d + 3] === after.pixels[d + 3]
      if (same) continue
      let taker = 0
      for (let k = surface.length - 1; k > 0; k--) {
        const own = owns[k]
        if (!own || own.width <= 0 || own.height <= 0) continue
        const [sx, sy] = sampleAt(own, x, y)
        if (own.pixels[(sy * own.width + sx) * 4 + 3]! > 0) {
          taker = k
          break
        }
      }
      const own = owns[taker]
      if (!own || own.width <= 0 || own.height <= 0) continue
      const [sx, sy] = sampleAt(own, x, y)
      let pixels = shares.get(taker)
      if (!pixels) shares.set(taker, pixels = new Uint8ClampedArray(own.pixels))
      pixels.set(after.pixels.subarray(d, d + 4), (sy * own.width + sx) * 4)
    }
  }
  return [...shares].map(([k, pixels]) => ({ layer: surface[k]!, pixels: { pixels, width: owns[k]!.width, height: owns[k]!.height } }))
}
