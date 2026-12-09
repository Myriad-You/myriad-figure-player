import type { Anime25DRenderableLayer } from './renderer'
import type { Anime25DPlaybackLayer } from './types'

/**
 * For authoring tools (see the ./workbench entry; no stability promise): what an editor shows of an edit record before
 * it is saved (docs/edit-record.md), drawn over the live figure without changing its package. Layers are named as in
 * the package, whatever the player makes of them when it draws (a pair split in two, a hanging piece cut out).
 */
export interface Anime25DEditPreview {
  /** Not drawn, and not picked: a `remove` step. */
  hidden?: readonly string[]
  /** Drawn with their colours shifted as a `recolor` step shifts the atlas (hue in degrees, the others in percent). */
  recolor?: readonly Anime25DEditRecolor[]
  /** Drawn marked: the piece the editor has selected. */
  selected?: readonly string[]
}

export interface Anime25DEditRecolor {
  layers: readonly string[]
  hue: number
  saturation: number
  lightness: number
}

/** What a renderable layer draws differently for a preview; absent, nothing. */
export interface Anime25DEditLook {
  hidden: boolean
  /** Hue (turns), saturation and lightness (shares, -1…1), and 1: as the shader takes it. Absent: unshifted. */
  shift: Float32Array | null
  selected: boolean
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

/** Sets each layer's (and its followers') look for `preview`; null takes every look away. */
export function applyEditPreview(layers: readonly Anime25DRenderableLayer[], preview: Readonly<Anime25DEditPreview> | null): void {
  const hidden = new Set(preview?.hidden ?? [])
  const selected = new Set(preview?.selected ?? [])
  const shifts = new Map<string, Float32Array>()
  for (const step of preview?.recolor ?? []) {
    const shift = new Float32Array([clampedShare(step.hue, 180) / 2, clampedShare(step.saturation, 100), clampedShare(step.lightness, 100), 1])
    for (const name of step.layers) shifts.set(name, shift)
  }
  const look = (layer: Anime25DRenderableLayer): void => {
    const name = packageLayerOf(layer.source).name
    const own: Anime25DEditLook = { hidden: hidden.has(name), shift: shifts.get(name) ?? null, selected: selected.has(name) }
    layer.editLook = own.hidden || own.shift || own.selected ? own : undefined
  }
  for (const layer of layers) {
    look(layer)
    for (const follower of layer.followers ?? []) look(follower)
  }
}

/** The shader's half: a pixel's straight colour shifted as edit/src/recolor.rs shifts it, a grey only in lightness. */
export const EDIT_SHIFT_GLSL = `
float edit_toward(float value, float amount) {
  return amount >= 0.0 ? value + (1.0 - value) * amount : value * (1.0 + amount);
}

float edit_channel(float p, float q, float t) {
  t = t < 0.0 ? t + 1.0 : (t > 1.0 ? t - 1.0 : t);
  if (t < 1.0 / 6.0) return p + (q - p) * 6.0 * t;
  if (t < 0.5) return q;
  if (t < 2.0 / 3.0) return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
  return p;
}

vec3 edit_shift(vec3 rgb, vec3 by) {
  float high = max(rgb.r, max(rgb.g, rgb.b));
  float low = min(rgb.r, min(rgb.g, rgb.b));
  float lightness = (high + low) * 0.5;
  float spread = high - low;
  if (spread <= 0.0) return vec3(edit_toward(lightness, by.z));
  float saturation = lightness > 0.5 ? spread / (2.0 - high - low) : spread / (high + low);
  float hue = high == rgb.r ? (rgb.g - rgb.b) / spread + (rgb.g < rgb.b ? 6.0 : 0.0)
    : (high == rgb.g ? (rgb.b - rgb.r) / spread + 2.0 : (rgb.r - rgb.g) / spread + 4.0);
  hue = fract(hue / 6.0 + by.x);
  saturation = edit_toward(saturation, by.y);
  lightness = edit_toward(lightness, by.z);
  if (saturation <= 0.0) return vec3(lightness);
  float q = lightness < 0.5 ? lightness * (1.0 + saturation) : lightness + saturation - lightness * saturation;
  float p = 2.0 * lightness - q;
  return vec3(edit_channel(p, q, hue + 1.0 / 3.0), edit_channel(p, q, hue), edit_channel(p, q, hue - 1.0 / 3.0));
}
`
