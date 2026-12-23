import type { Anime25DArmGpu, Anime25DArmSide, Anime25DArmVariants } from '../arms/armVariantPresenter'
import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Steps } from '../bind/steps'
import type { Anime25DPieceRegion, Anime25DPlaybackLayer } from '../package/types'
import type { AtlasPixelPatch, CroppedLayerPixels } from '../render/webglRuntime'
import type { Anime25DEditMark, Anime25DEditRecolor } from './editPreview'
import { isAbort, runSteps, runStepsSliced } from '../bind/steps'
import { readbackSettings } from '../render/readback'
import { layerCropRect, patchAtlasTexture, readLayerPixels } from '../render/webglRuntime'
import { packageLayerOf } from './editPreview'

/** How a pixel's colour changes, as edit/src/recolor.rs `Shift` has it: degrees, percent, percent; then the tint. */
export interface PixelShift {
  hue: number
  saturation: number
  lightness: number
  /** What red, green and blue are multiplied by once shifted. */
  tint: readonly [number, number, number]
}

function toward(value: number, percent: number): number {
  const amount = percent / 100
  return amount >= 0 ? value + (1 - value) * amount : value * (1 + amount)
}

function channel(p: number, q: number, at: number): number {
  const t = at < 0 ? at + 1 : at > 1 ? at - 1 : at
  if (t < 1 / 6) return p + (q - p) * 6 * t
  if (t < 0.5) return q
  return t < 2 / 3 ? p + (q - p) * (2 / 3 - t) * 6 : p
}

/** One pixel's straight colour (0–255) as a `recolor` step leaves it, to the byte (edit/src/recolor.rs `shift`). */
export function shiftPixel(red: number, green: number, blue: number, by: PixelShift): [number, number, number] {
  const r = red / 255
  const g = green / 255
  const b = blue / 255
  const max = Math.max(r, g, b)
  const min = Math.min(r, g, b)
  const spread = max - min
  let lightness = (max + min) / 2
  // (Halves round up, as Rust's do of what is not below 0.)
  const made = (value: number, tint: number) => Math.min(255, Math.max(0, Math.floor(value * tint * 255 + 0.5)))
  const all = (value: number): [number, number, number] => [made(value, by.tint[0]), made(value, by.tint[1]), made(value, by.tint[2])]
  if (spread === 0) return all(toward(lightness, by.lightness))
  let saturation = lightness > 0.5 ? spread / (2 - max - min) : spread / (max + min)
  let hue = (max === r ? (g - b) / spread + (g < b ? 6 : 0) : max === g ? (b - r) / spread + 2 : (r - g) / spread + 4) / 6
  hue += by.hue / 360
  hue -= Math.floor(hue)
  saturation = toward(saturation, by.saturation)
  lightness = toward(lightness, by.lightness)
  if (saturation === 0) return all(lightness)
  const q = lightness < 0.5 ? lightness * (1 + saturation) : lightness + saturation - lightness * saturation
  const p = 2 * lightness - q
  return [made(channel(p, q, hue + 1 / 3), by.tint[0]), made(channel(p, q, hue), by.tint[1]), made(channel(p, q, hue - 1 / 3), by.tint[2])]
}

/** Whether a mask's pixel is in: its alpha is at least this (edit/src/added.rs `MASKED`). */
const MASKED = 128

/** The arms' pictures, which hold what the arm wears with it. */
const ARM_ROLES: ReadonlySet<string> = new Set(['handwear', 'arm-variant', 'arm-variant-hand'])

/** What is read of a package's layer to put colours on it: a copy, the package itself not read again. */
export type PaintSource = Pick<Anime25DPlaybackLayer, 'name' | 'role' | 'side' | 'x' | 'y' | 'w' | 'h' | 'atlas' | 'pieceRegions'>

/** The package's layers as a preview's colours are put on them, read once as the outfit is prepared. */
export function paintSources(layers: readonly Pick<Anime25DGpuLayer, 'source'>[]): PaintSource[] {
  return [...new Set(layers.map(layer => packageLayerOf(layer.source)))].map(({ name, role, side, x, y, w, h, atlas, pieceRegions }) => ({ name, role, side, x, y, w, h, atlas: { ...atlas }, pieceRegions }))
}

const sameRect = (patch: Readonly<AtlasPixelPatch>, [x, y, width, height]: readonly number[]) => patch.x === x && patch.y === y && patch.width === width && patch.height === height

/** Of what an outfit's atlas was patched with as it was bound, the arms' layers: a piece cut out of a sleeve to swing. */
export function armPatches(atlas: Readonly<{ width: number; height: number }>, sources: readonly PaintSource[], patches: readonly AtlasPixelPatch[]): AtlasPixelPatch[] {
  const arms = sources.filter(source => ARM_ROLES.has(source.role)).map(source => layerCropRect(atlas, source))
  return patches.filter(patch => arms.some(rect => sameRect(patch, rect)))
}

type Placed = Pick<Anime25DPlaybackLayer, 'x' | 'y' | 'w' | 'h'>
type Size = Pick<CroppedLayerPixels, 'width' | 'height'>
/** Whether a pixel of a layer's cut is one of those meant. */
type Within = (u: number, v: number) => boolean

/** The pixels of a cut whose middle, on the canvas, lies on a pixel of the mark's mask that is in (docs/edit-record.md §4.6). */
export function underMark({ width, height }: Size, layer: Placed, { mask, x, y }: Readonly<Anime25DEditMark>): Within {
  return (u, v) => {
    const px = layer.x + (u + 0.5) / width * layer.w - x
    const py = layer.y + (v + 0.5) / height * layer.h - y
    if (px < 0 || py < 0 || px >= mask.width || py >= mask.height) return false
    return mask.pixels[(Math.floor(py) * mask.width + Math.floor(px)) * 4 + 3] >= MASKED
  }
}

/** The pixels of a cut a region's mask marks, the mask stretched over it (docs/format.md §5.14.4). */
export function inRegion({ width, height }: Size, mask: CroppedLayerPixels): Within {
  return (u, v) => {
    const mx = Math.min(mask.width - 1, Math.floor((u + 0.5) / width * mask.width))
    const my = Math.min(mask.height - 1, Math.floor((v + 0.5) / height * mask.height))
    return mask.pixels[(my * mask.width + mx) * 4 + 3] >= MASKED
  }
}

/** Throws when a mark is not one a `region` step would take: its mask empty or of another length, its place no number. */
export function checkMarks(recolor: readonly Readonly<Anime25DEditRecolor>[]): void {
  for (const { mask, x, y } of recolor.flatMap(step => step.marks ?? [])) {
    const sized = [mask.width, mask.height].every(side => Number.isInteger(side) && side >= 1 && side <= 8192)
    if (!sized || mask.pixels.length !== mask.width * mask.height * 4 || ![x, y].every(at => Math.abs(at) <= 16384)) throw new Error('Invalid edit mark')
  }
}

function shiftOf({ hue, saturation, lightness, tint }: Readonly<Anime25DEditRecolor>): PixelShift {
  const within = (value: number, most: number) => Number.isFinite(value) ? Math.max(-most, Math.min(most, value)) : 0
  const share = tint ? Math.max(0, within(tint.strength, 100)) / 100 : 0
  const factor = (at: number) => tint ? 1 - share * (1 - Number.parseInt(tint.color.slice(at, at + 2), 16) / 255) : 1
  return { hue: within(hue, 180), saturation: within(saturation, 100), lightness: within(lightness, 100), tint: [factor(1), factor(3), factor(5)] }
}

/** What of a package's layer is recoloured, and how: all of it, a region the package has, or a mark not saved yet. */
interface Paint {
  source: PaintSource
  what: 'all' | Anime25DPieceRegion | Readonly<Anime25DEditMark>
  by: PixelShift
  /** The piece a region or a mark is of. */
  piece?: string
}

/** What tells one list of paints from another. */
function told(paints: readonly Paint[]): readonly unknown[] {
  return paints.flatMap(({ source, what, by }) => [
    source,
    ...(what !== 'all' && 'layer' in what ? [what.mask.pixels, what.x, what.y] : [what]),
    by.hue, by.saturation, by.lightness, ...by.tint,
  ])
}

const alike = (a: readonly unknown[], b: readonly unknown[]) => a.length === b.length && a.every((value, at) => value === b[at])

const over = (a: Placed, b: Placed) => a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y

/** What a preview recolours, layer by layer. A layer named in two entries takes the last, as it is drawn (applyEditPreview). */
export function paintsOf(sources: readonly PaintSource[], recolor: readonly Readonly<Anime25DEditRecolor>[]): Paint[] {
  const all = new Map<string, PixelShift>()
  const parts: Paint[] = []
  for (const step of recolor) {
    const by = shiftOf(step)
    for (const name of step.layers) all.set(name, by)
    for (const source of sources) {
      if (!ARM_ROLES.has(source.role) || step.layers.includes(source.name)) continue
      // (The first layer so named, as a step's `layer` is found; a new region takes the place of the one there.)
      const marks = (step.marks ?? []).filter(mark => mark.layer === source.name && sources.find(layer => layer.name === mark.layer) === source)
      const own = marks.length ? marks.slice(-1) : (source.pieceRegions ?? []).filter(region => region.piece === step.piece)
      for (const what of own) parts.push({ source, what, by, piece: step.piece })
    }
  }
  const whole = sources.flatMap((source): Paint[] => {
    const by = all.get(source.name)
    return by ? [{ source, what: 'all', by }] : []
  })
  return [...whole, ...parts]
}

/** Recolours a cut's drawn pixels as `paint` says, a band of rows at a time. `read` reads a mask's cut of the atlas. */
function* paintSteps(crop: CroppedLayerPixels, { source, what, by, piece }: Paint, read: (rect: Pick<Anime25DPlaybackLayer, 'atlas'>) => CroppedLayerPixels | null): Steps<void> {
  const { pixels, width, height } = crop
  const region = (mask: Anime25DPieceRegion['mask']): Within => {
    const cut = read({ atlas: mask })
    return cut ? inRegion(crop, cut) : () => false
  }
  let within: Within = () => true
  if (what !== 'all') {
    if ('layer' in what) {
      // Pixels another piece's region marks stay that piece's.
      const others = (source.pieceRegions ?? []).filter(other => other.piece !== piece).map(other => region(other.mask))
      const marked = underMark(crop, source, what)
      within = (u, v) => marked(u, v) && !others.some(other => other(u, v))
    } else {
      within = region(what.mask)
    }
  }
  for (let v = 0; v < height; v += 1) {
    if (v % 32 === 31) yield
    for (let u = 0; u < width; u += 1) {
      const at = (v * width + u) * 4
      if (pixels[at + 3] === 0 || !within(u, v)) continue
      const made = shiftPixel(pixels[at], pixels[at + 1], pixels[at + 2], by)
      pixels[at] = made[0]
      pixels[at + 1] = made[1]
      pixels[at + 2] = made[2]
    }
  }
}

/** The outfit a preview's colours are put on: its layers, and its atlas as it came and as it is on the GPU. */
export interface PreviewedOutfit {
  gl: WebGL2RenderingContext
  /** The package's own (no addition's). */
  layers: readonly Anime25DGpuLayer[]
  sources: readonly PaintSource[]
  /** What the atlas on the GPU has in place of the arms' layers as they came (`armPatches`). */
  patches: readonly AtlasPixelPatch[]
  atlas: HTMLImageElement
  texture: WebGLTexture
  arm: Anime25DArmGpu
  canvasHeight: number
}

/** How long colours must have been left alone before the modelled arms are made again in them (a slider being dragged). */
const SETTLED_MS = 120

/**
 * A preview's colours on the arms' pictures, where the shader does not reach: a garment's sleeve is part of a layer
 * that is not its own. An arm drawn from the atlas has them laid on the atlas on the GPU, at once. A modelled arm,
 * whose sleeve and hand are baked from those pictures and from the portrait about them, is made again in the
 * background: it goes on being drawn as it was, posed as it is, until the new one is ready.
 */
export class EditMarks {
  /** What is laid on the atlas now, by the package's layer. */
  private laid = new Map<PaintSource, readonly unknown[]>()
  /** What each modelled arm shown is made in, and what it is to be. */
  private worn: Record<Anime25DArmSide, readonly unknown[]> = { L: [], R: [] }
  private asked: Record<Anime25DArmSide, readonly unknown[]> = { L: [], R: [] }
  private making: { abort: AbortController; done: Promise<void> } | null = null

  constructor(
    private readonly arms: Anime25DArmVariants,
    /** Called when an arm has been made again, its pictures of before gone: the figure as shown is drawn anew. */
    private readonly remade: () => void,
  ) {}

  /** Whether anything of a preview is on the arms, or being put on them. */
  get any(): boolean {
    return this.laid.size > 0 || this.asked.L.length > 0 || this.asked.R.length > 0
  }

  /** Puts `recolor` on the outfit's arms, and takes off what it no longer has. */
  show(outfit: PreviewedOutfit, recolor: readonly Readonly<Anime25DEditRecolor>[]): void {
    const { sources } = outfit
    const paints = paintsOf(sources, recolor)
    const modelled = new Map(this.arms.modelledArms().map(({ side, arm }) => [side, arm]))
    // (A gesture's whole hand is only a modelled arm's: it is never drawn itself. A modelled arm may hand back to the
    // drawn one where it hangs, or leave a gesture it has no model of to its drawing: those are on the atlas then.)
    this.lay(outfit, sources.filter((source) => {
      const { role, side } = source
      const arm = side && modelled.get(side)
      if (!arm) return role === 'handwear' || role === 'arm-variant'
      const flat = this.arms.flatLayers(side)
      return role === 'handwear' ? arm.handsBack || flat.length > 0 : flat.some(layer => packageLayerOf(layer.source).name === source.name)
    }), paints)
    let changed = false
    for (const side of modelled.keys()) {
      const pictures = sources.filter(source => ARM_ROLES.has(source.role) && source.side === side)
      const asked = told(paints.filter(({ source }) => pictures.some(picture => over(source, picture))))
      if (alike(asked, this.asked[side])) continue
      this.asked[side] = asked
      changed = true
    }
    if (changed) this.remake(outfit, paints)
  }

  /** The arms' layers drawn from the atlas: their parts that turn laid on it, from the atlas as it was bound. */
  private lay({ gl, atlas, texture, patches: bound }: PreviewedOutfit, flat: readonly PaintSource[], paints: readonly Paint[]): void {
    const patches: AtlasPixelPatch[] = []
    const laid: Array<[PaintSource, ReturnType<typeof told>]> = []
    for (const source of flat) {
      // (One recoloured whole is shifted in the shader.)
      const mine = paints.filter(paint => paint.source === source && paint.what !== 'all')
      const now = told(mine)
      if (alike(now, this.laid.get(source) ?? [])) continue
      const rect = layerCropRect(atlas, source)
      const patch = bound.findLast(it => sameRect(it, rect))
      const crop = patch ? { pixels: patch.pixels.slice(), width: patch.width, height: patch.height } : readLayerPixels(atlas, source)
      if (!crop) continue
      for (const paint of mine) runSteps(paintSteps(crop, paint, rect => readLayerPixels(atlas, rect)))
      patches.push({ ...crop, x: rect[0], y: rect[1] })
      laid.push([source, now])
    }
    if (patches.length) patchAtlasTexture(gl, texture, patches)
    // (Only now: one that threw on the way has laid none of them.)
    for (const [source, now] of laid) this.laid.set(source, now)
  }

  /** Another outfit is taken, as its package has it. */
  reset(): void {
    this.making?.abort.abort()
    this.laid.clear()
    this.worn = { L: [], R: [] }
    this.asked = { L: [], R: [] }
  }

  /** Stops making arms, and resolves once nothing of it is under way: before the arms shown go. */
  async stop(): Promise<void> {
    this.making?.abort.abort()
    await this.making?.done
  }

  /** Makes the arms asked for in other colours again; asked anew meanwhile, it starts over. */
  private remake(outfit: PreviewedOutfit, paints: readonly Paint[]): void {
    const before = this.making
    before?.abort.abort()
    const abort = new AbortController()
    const run = async () => {
      await before?.done
      try {
        await runStepsSliced(this.remakeSteps(outfit, paints), { signal: abort.signal })
      } catch (error) {
        if (!isAbort(error)) console.warn('[figure] a previewed colour is not on the modelled arm: it could not be made again', error)
      }
    }
    const making = { abort, done: run() }
    this.making = making
    void making.done.then(() => {
      if (this.making === making) this.making = null
    })
  }

  private* remakeSteps({ layers, atlas, arm, canvasHeight }: PreviewedOutfit, paints: readonly Paint[]): Steps<void> {
    yield new Promise<void>((resolve) => { setTimeout(resolve, SETTLED_MS) })
    const sides = (['L', 'R'] as const).filter(side => !alike(this.asked[side], this.worn[side]))
    if (sides.length === 0) return
    // The atlas as saving would leave it: the arms' pictures are read and drawn from it.
    const from = document.createElement('canvas')
    from.width = atlas.width
    from.height = atlas.height
    try {
      const context = from.getContext('2d', readbackSettings())
      if (!context) throw new Error('no canvas for the atlas')
      context.drawImage(atlas, 0, 0)
      yield
      const read = (source: Pick<Anime25DPlaybackLayer, 'atlas'>): CroppedLayerPixels => {
        const [x, y, width, height] = layerCropRect(atlas, source)
        return { pixels: context.getImageData(x, y, width, height).data, width, height }
      }
      for (const paint of paints) {
        const crop = read(paint.source)
        yield* paintSteps(crop, paint, rect => readLayerPixels(atlas, rect))
        const [x, y] = layerCropRect(atlas, paint.source)
        context.putImageData(new ImageData(new Uint8ClampedArray(crop.pixels), crop.width, crop.height), x, y)
        yield
      }
      for (const side of sides) {
        yield* this.arms.repaintSteps(side, layers, canvasHeight, arm, { read, from })
        this.worn[side] = this.asked[side]
        this.remade()
      }
    } finally {
      from.width = 0
    }
  }
}
