import type { GivenChains } from '../clothes/givenChains'
import type { Anime25DPlaybackLayer } from '../package/types'
import type { Anime25DRenderableLayer } from '../render/renderer'

/**
 * For authoring tools (see the ./workbench entry; no stability promise): what an editor shows of an edit record before
 * it is saved (docs/edit-record.md), drawn over the live figure without changing its package. Layers are named as in
 * the package, whatever the player makes of them when it draws (a pair split in two, a hanging piece cut out).
 */
export interface Anime25DEditPreview {
  /** Not drawn, and not picked: a `remove` step. Meant for what is worn or held (docs/edit-record.md §2). */
  hidden?: readonly string[]
  /** Drawn with their colours changed as a `recolor` step changes the atlas (hue in degrees, the others in percent). */
  recolor?: readonly Anime25DEditRecolor[]
  /** Drawn marked: the piece the editor has selected. */
  selected?: readonly string[]
  /**
   * Drawn as an `add` step would add them (docs/edit-record.md §4.5), each following what it is mounted on, before the
   * images are saved anywhere. An addition passed again as the same object is kept; another is made anew. They are
   * named, hidden, recoloured and selected as package layers are, by their `name`.
   */
  added?: readonly Anime25DEditAddition[]
  /**
   * The chains of joints the parts of these layers swing by, as `chain` steps would save them (docs/edit-record.md
   * §7), an addition's by its `name`; null, the player's own again. A layer not named swings as its package has it.
   */
  chains?: Readonly<Record<string, GivenChains | null>>
}

/** A piece an editor previews adding: the fields of an `add` step, with the image itself. */
export interface Anime25DEditAddition {
  /** The new piece's id, `<class>:<slug>` (`@l`/`@r` for one of a pair): the layer's name; its class is its role. */
  name: string
  /** Its picture, straight (not premultiplied) 8-bit RGBA, rows top to bottom, one pixel to one canvas pixel. */
  image: { width: number; height: number; pixels: Uint8ClampedArray }
  /** Its top-left corner on the canvas. */
  x: number
  y: number
  /** What it is worn on (docs/format.md §5.3.7). */
  mount: string
  /** Exactly one: drawn straight over the layers `above` names, or under those `below` names; nothing if none is. */
  above?: string
  below?: string
  /**
   * How opaque it is drawn, 0 to 1 (1 without it): a piece being dragged drawn faint over what it covers. Name it in
   * `selected` to have it drawn marked. Only the preview's: an `add` step has no opacity.
   */
  opacity?: number
}

export interface Anime25DEditRecolor {
  layers: readonly string[]
  hue: number
  saturation: number
  lightness: number
  /** The step's `tint`: what the shifted colours are then multiplied by. */
  tint?: Readonly<Anime25DEditTint>
  /** The piece the layers are of, as the step's `target` names it: its regions in the arms' layers turn with them. */
  piece?: string
  /** More of the arms' pictures that turns with them, as `region` steps not saved yet would mark it for the piece. */
  marks?: readonly Readonly<Anime25DEditMark>[]
}

/** The fields of a `region` step (docs/edit-record.md §4.11), with the mask itself. */
export interface Anime25DEditMark {
  /** The arm's layer, by the package's name for it. */
  layer: string
  /** In where its alpha is at least 128; one pixel to one canvas pixel. The same `pixels` again are taken as unchanged. */
  mask: { width: number; height: number; pixels: Uint8ClampedArray }
  /** Its top-left corner on the canvas. */
  x: number
  y: number
}

/** A colour (`#rrggbb`, lowercase) and how much of it, in percent: 0 leaves the pixels, 100 is the whole of it. */
export interface Anime25DEditTint {
  color: string
  strength: number
}

/** What a renderable layer draws differently for a preview; absent, nothing. */
export interface Anime25DEditLook {
  hidden: boolean
  /** Hue (turns), saturation and lightness (shares, -1…1), and 1: as the shader takes it. Absent: unshifted. */
  shift: Float32Array | null
  /** What red, green and blue are multiplied by once shifted, as the shader takes it. Absent: nothing. */
  tint: Float32Array | null
  selected: boolean
  /** What its opacity is multiplied by: a drawn addition's `opacity`, else 1. */
  opacity: number
}

const packageLayers = new WeakMap<Anime25DPlaybackLayer, Anime25DPlaybackLayer>()

/** Notes that the player draws `drawn` for the package's `packageLayer` (a half of a pair, a piece cut out of it). */
export function drawnFor(drawn: Anime25DPlaybackLayer, packageLayer: Anime25DPlaybackLayer): void {
  if (drawn !== packageLayer) packageLayers.set(drawn, packageLayer)
}

/** The package's layer a drawn layer was made from: itself, unless the player made it from another. */
export function packageLayerOf(drawn: Anime25DPlaybackLayer): Anime25DPlaybackLayer {
  return packageLayers.get(drawn) ?? drawn
}

function clampedShare(value: number, most: number): number {
  return Number.isFinite(value) ? Math.max(-most, Math.min(most, value)) / most : 0
}

/** Throws when a `recolor` entry's tint is not one the step takes: its colour is not `#rrggbb` in lowercase. */
export function checkTints(recolor: readonly Readonly<Anime25DEditRecolor>[]): void {
  if (!recolor.every(({ tint }) => tint === undefined || /^#[0-9a-f]{6}$/.test(tint.color))) throw new Error('Invalid edit tint')
}

/** What a tint multiplies red, green and blue by, as edit/src/recolor.rs `factors` has it. */
function tintFactors({ color, strength }: Readonly<Anime25DEditTint>): Float32Array {
  const share = Math.max(0, clampedShare(strength, 100))
  return Float32Array.from([1, 3, 5], at => 1 - share * (1 - Number.parseInt(color.slice(at, at + 2), 16) / 255))
}

/**
 * Sets each layer's look for `preview`; null takes every look away. A layer named in two `recolor` entries takes the
 * last: an editor gives each target one colour change (docs/edit-record.md §4.2).
 */
export function applyEditPreview(
  layers: readonly Anime25DRenderableLayer[],
  preview: Readonly<Anime25DEditPreview> | null,
  /** The layers drawn for additions, each with the addition it is: its opacity is that layer's alone. */
  added: ReadonlyMap<Anime25DRenderableLayer, Readonly<Anime25DEditAddition>> = new Map(),
  /** The layers drawn from a picture made with their modelled arm, which is made in the preview's colours (editMarks.ts). */
  made: ReadonlySet<Anime25DRenderableLayer> = new Set(),
): void {
  const hidden = new Set(preview?.hidden ?? [])
  const selected = new Set(preview?.selected ?? [])
  const colours = new Map<string, Pick<Anime25DEditLook, 'shift' | 'tint'>>()
  for (const step of preview?.recolor ?? []) {
    const shift = new Float32Array([clampedShare(step.hue, 180) / 2, clampedShare(step.saturation, 100), clampedShare(step.lightness, 100), 1])
    const tint = step.tint ? tintFactors(step.tint) : null
    for (const name of step.layers) colours.set(name, { shift, tint })
  }
  // A layer's followers (a glint, which comes and goes) are not marked: they go where it goes (renderer.ts).
  for (const layer of layers) {
    const name = layer.packageName ?? packageLayerOf(layer.source).name
    const colour = made.has(layer) ? undefined : colours.get(name)
    const own: Anime25DEditLook = { hidden: hidden.has(name), shift: colour?.shift ?? null, tint: colour?.tint ?? null, selected: selected.has(name), opacity: Math.min(1, added.get(layer)?.opacity ?? 1) }
    layer.editLook = own.hidden || own.shift || own.selected || own.opacity < 1 ? own : undefined
  }
}

/**
 * The shader's half: a pixel's straight colour shifted as edit/src/recolor.rs shifts it, a grey only in lightness. The
 * tint multiplies what it gives (webglRuntime.ts).
 */
export const EDIT_SHIFT_GLSL = `
highp float edit_toward(highp float value, highp float amount) {
  return amount >= 0.0 ? value + (1.0 - value) * amount : value * (1.0 + amount);
}

highp float edit_channel(highp float p, highp float q, highp float t) {
  t = t < 0.0 ? t + 1.0 : (t > 1.0 ? t - 1.0 : t);
  if (t < 1.0 / 6.0) return p + (q - p) * 6.0 * t;
  if (t < 0.5) return q;
  if (t < 2.0 / 3.0) return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
  return p;
}

vec3 edit_shift(highp vec3 straight, highp vec3 by) {
  // At full precision, held to 0…1 (unpremultiplying may pass it), and never dividing by nothing.
  highp vec3 rgb = clamp(straight, 0.0, 1.0);
  highp float high = max(rgb.r, max(rgb.g, rgb.b));
  highp float low = min(rgb.r, min(rgb.g, rgb.b));
  highp float lightness = (high + low) * 0.5;
  highp float spread = high - low;
  if (spread <= 1e-5) return vec3(edit_toward(lightness, by.z));
  highp float saturation = clamp(lightness > 0.5 ? spread / max(2.0 - high - low, 1e-5) : spread / max(high + low, 1e-5), 0.0, 1.0);
  highp float hue = high == rgb.r ? (rgb.g - rgb.b) / spread + (rgb.g < rgb.b ? 6.0 : 0.0)
    : (high == rgb.g ? (rgb.b - rgb.r) / spread + 2.0 : (rgb.r - rgb.g) / spread + 4.0);
  hue = fract(hue / 6.0 + by.x);
  saturation = edit_toward(saturation, by.y);
  lightness = edit_toward(lightness, by.z);
  if (saturation <= 0.0) return vec3(lightness);
  highp float q = lightness < 0.5 ? lightness * (1.0 + saturation) : lightness + saturation - lightness * saturation;
  highp float p = 2.0 * lightness - q;
  return vec3(edit_channel(p, q, hue + 1.0 / 3.0), edit_channel(p, q, hue), edit_channel(p, q, hue - 1.0 / 3.0));
}
`
