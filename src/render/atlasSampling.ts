// How the layer shader samples the atlas, chosen on the CPU by how large an atlas pixel is drawn (m: drawing-buffer
// pixels per atlas pixel along x). Drawn larger (m > MAGNIFY_THRESHOLD) it reads level 0 through a Catmull-Rom
// filter, sharper than bilinear; drawn smaller than 2^-0.4 it leans towards the finer mip level by a negative LOD
// bias; in between, the shader is the one it always was. The choice is a shader variant, never a branch per pixel.

/** Which shader the layers are drawn with. */
export type AtlasShaderVariant = 'default' | 'catmullRom' | 'catmullRomLevels' | 'lodBias'

export interface AtlasSampling {
  variant: AtlasShaderVariant
  /** For 'lodBias': the bias, below 0. Otherwise 0. */
  lodBias: number
}

/** Above this the atlas is drawn larger than it is (a little over 1, so a canvas drawn 1:1 keeps bilinear). */
export const MAGNIFY_THRESHOLD = 1.05

/** Anisotropic filtering asked of the atlas, where the browser has it (EXT_texture_filter_anisotropic). */
export const ATLAS_MAX_ANISOTROPY = 4

/**
 * The LOD bias for an atlas drawn m buffer pixels per atlas pixel: −clamp(log2(1/m) − 0.4, 0, 0.5). None until it is
 * drawn smaller than 2^−0.4 (m ≈ 0.76), and at most half a level, so the finer level is leaned on without shimmering.
 */
export function atlasLodBias(magnification: number): number {
  if (!(magnification > 0) || !Number.isFinite(magnification)) return 0
  const lean = Math.min(Math.max(Math.log2(1 / magnification) - 0.4, 0), 0.5)
  // Rounding at 2^−0.4 itself is no lean (and no other shader).
  return lean > 1e-9 ? -lean : 0
}

/** `finer`: whether the atlas has layers packed finer than the rest (atlasLayerFiner), each then read at its own level. */
export function planAtlasSampling(magnification: number, finer = false): AtlasSampling {
  if (magnification > MAGNIFY_THRESHOLD) return { variant: finer ? 'catmullRomLevels' : 'catmullRom', lodBias: 0 }
  const lodBias = atlasLodBias(magnification)
  return lodBias < 0 ? { variant: 'lodBias', lodBias } : { variant: 'default', lodBias: 0 }
}

/**
 * Catmull-Rom in 9 bilinear taps (the 16 texels of the 4×4 kernel, the middle pairs merged by where their weights
 * put them). Level 0 only: textureLod keeps the derivatives' mip choice from jumping where floor() does. The taps
 * reach 2 texels beyond a drawing's edge, inside the atlas's 8 px gutter. The kernel overshoots, so the result is
 * clamped back to premultiplied colour: a in [0, 1], rgb no more than a.
 */
const CATMULL_ROM_GLSL = `
vec4 atlasSample(highp vec2 uv) {
  highp vec2 size = vec2(textureSize(u_texture, 0));
  highp vec2 samplePos = uv * size;
  highp vec2 texPos1 = floor(samplePos - 0.5) + 0.5;
  highp vec2 f = samplePos - texPos1;
  highp vec2 w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
  highp vec2 w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
  highp vec2 w2 = f * (0.5 + f * (2.0 - 1.5 * f));
  highp vec2 w3 = f * f * (-0.5 + 0.5 * f);
  highp vec2 w12 = w1 + w2;
  highp vec2 offset12 = w2 / w12;
  highp vec2 texPos0 = (texPos1 - 1.0) / size;
  highp vec2 texPos3 = (texPos1 + 2.0) / size;
  highp vec2 texPos12 = (texPos1 + offset12) / size;
  vec4 result = vec4(0.0);
  result += textureLod(u_texture, vec2(texPos0.x, texPos0.y), 0.0) * w0.x * w0.y;
  result += textureLod(u_texture, vec2(texPos12.x, texPos0.y), 0.0) * w12.x * w0.y;
  result += textureLod(u_texture, vec2(texPos3.x, texPos0.y), 0.0) * w3.x * w0.y;
  result += textureLod(u_texture, vec2(texPos0.x, texPos12.y), 0.0) * w0.x * w12.y;
  result += textureLod(u_texture, vec2(texPos12.x, texPos12.y), 0.0) * w12.x * w12.y;
  result += textureLod(u_texture, vec2(texPos3.x, texPos12.y), 0.0) * w3.x * w12.y;
  result += textureLod(u_texture, vec2(texPos0.x, texPos3.y), 0.0) * w0.x * w3.y;
  result += textureLod(u_texture, vec2(texPos12.x, texPos3.y), 0.0) * w12.x * w3.y;
  result += textureLod(u_texture, vec2(texPos3.x, texPos3.y), 0.0) * w3.x * w3.y;
  result.a = clamp(result.a, 0.0, 1.0);
  result.rgb = clamp(result.rgb, vec3(0.0), vec3(result.a));
  return result;
}
`

/**
 * The same at the level a layer is read at (atlasFinerLevel): 0, 1, or a mix of the two between them. One level down the
 * taps reach 4 px beyond a drawing's edge and a pixel of that level 2 px more, still inside the gutter.
 */
const CATMULL_ROM_LEVELS_GLSL = `
uniform float u_atlas_level;
${CATMULL_ROM_GLSL
  .replace('vec4 atlasSample(highp vec2 uv)', 'vec4 catmullRom(highp vec2 uv, float level)')
  .replace('textureSize(u_texture, 0)', 'textureSize(u_texture, int(level))')
  .replaceAll(', 0.0) * w', ', level) * w')}
vec4 atlasSample(highp vec2 uv) {
  if (u_atlas_level <= 0.0) return catmullRom(uv, 0.0);
  if (u_atlas_level >= 1.0) return catmullRom(uv, 1.0);
  return mix(catmullRom(uv, 0.0), catmullRom(uv, 1.0), u_atlas_level);
}
`

const LOD_BIAS_GLSL = `
uniform float u_lod_bias;
vec4 atlasSample(highp vec2 uv) {
  return texture(u_texture, uv, u_lod_bias);
}
`

const ATLAS_READ = 'texture(u_texture, '
const SAMPLERS_BEFORE = 'vec2 atlas_uv(vec2 local_uv) {'
/**
 * Where an atlas coordinate is made, in highp in a variant: the interpolated one, and the tears' and a live-painted
 * layer's, made from the layer's own coordinate and its rectangle. A 4096 px atlas needs more than mediump's
 * 11 bits to place a texel, and Catmull-Rom weighs the taps by where in the texel it falls.
 */
const TO_HIGHP: readonly (readonly [string, string])[] = [
  ['in vec2 v_uv;', 'in highp vec2 v_uv;'],
  ['uniform vec4 u_atlas_rect;', 'uniform highp vec4 u_atlas_rect;'],
  ['uniform vec4 u_own_uv;', 'uniform highp vec4 u_own_uv;'],
  ['  vec2 local_uv = (v_uv - u_atlas_rect.xy) / u_atlas_rect.zw;', '  highp vec2 local_uv = (v_uv - u_atlas_rect.xy) / u_atlas_rect.zw;'],
]

/**
 * The layer fragment shader for a variant: 'default' is the source as it is; another reads every atlas sample
 * through atlasSample(), its coordinates made in highp (TO_HIGHP).
 */
export function fragmentShaderVariant(source: string, variant: AtlasShaderVariant): string {
  if (variant === 'default') return source
  const once = (text: string) => source.split(text).length === 2
  if (!once(SAMPLERS_BEFORE) || !source.includes(ATLAS_READ) || !TO_HIGHP.every(([from]) => once(from)))
    throw new Error('layer shader without the atlas reads a sampling variant replaces')
  const sampler = variant === 'catmullRom' ? CATMULL_ROM_GLSL : variant === 'catmullRomLevels' ? CATMULL_ROM_LEVELS_GLSL : LOD_BIAS_GLSL
  let result = source
  for (const [from, to] of TO_HIGHP) result = result.replace(from, to)
  return result
    // Before the sampler goes in, whose own reads stay as they are.
    .replaceAll(ATLAS_READ, 'atlasSample(')
    .replace(SAMPLERS_BEFORE, `${sampler}\nhighp vec2 atlas_uv(highp vec2 local_uv) {`)
}

/**
 * Atlas pixels per canvas unit, from the widest drawing (the least rounded by packing): 1 for an atlas packed at the
 * canvas's own resolution, more for one packed finer.
 */
export function atlasTexelsPerUnit(
  layers: readonly { w: number; atlas: { w: number } }[],
  atlasWidth: number,
): number {
  let widest: { w: number; atlas: { w: number } } | null = null
  for (const layer of layers) {
    if (layer.w > 0 && layer.atlas.w > 0 && (!widest || layer.w > widest.w)) widest = layer
  }
  const texels = widest && atlasWidth > 0 ? (atlasWidth * widest.atlas.w) / widest.w : 1
  return Number.isFinite(texels) && texels > 0 ? texels : 1
}

/** From how many times as fine as the rest a layer counts as finer: a level down it is then still as fine as they are. */
const FINER_FROM = 1.9

/** An atlas's size in pixels, and how many of them lie across a canvas unit (atlasTexelsPerUnit). */
export interface AtlasDensity {
  width: number
  height: number
  texelsPerUnit: number
}

/** Whether a layer is packed at about twice the atlas's own density (atlasTexelsPerUnit) or more, both ways. */
export function atlasLayerFiner(
  layer: Readonly<{ w: number; h: number; atlas: Readonly<{ w: number; h: number }> }>,
  atlas: Readonly<AtlasDensity>,
): boolean {
  return texelsFiner(layer, [atlas.width * layer.atlas.w, atlas.height * layer.atlas.h], atlas.texelsPerUnit)
}

/** The same of a layer whose drawing is so many texels across and down, wherever they are kept. */
export function texelsFiner(
  layer: Readonly<{ w: number; h: number }>,
  [across, down]: readonly [across: number, down: number],
  texelsPerUnit: number,
): boolean {
  const from = FINER_FROM * texelsPerUnit
  return layer.w > 0 && layer.h > 0 && across >= from * layer.w && down >= from * layer.h
}

/**
 * Drawn up to this many buffer pixels per atlas pixel of the rest, a finer layer is read at level 1, what the rest have for
 * level 0: whole any sooner, its fine lines shimmer as they move.
 */
export const FINER_MIX_FROM = 1.4

/**
 * From this many it is read at its own level 0 alone; between the two, a mix of both, so that nothing changes at once as she
 * grows. A little short of 2, where its pixels are the buffer's: an atlas's density is a hair off a round number, and there
 * the mix would be one read more for nothing to see.
 */
export const FINER_FULL_FROM = 1.95

/**
 * The finest atlas level a finer layer is read at, drawn `magnification` buffer pixels per atlas pixel of the rest: 1, 0 or
 * a mix of the two between them. Never past 1, whose reads the gutter still covers.
 */
export function atlasFinerLevel(magnification: number): number {
  if (!(magnification > FINER_MIX_FROM)) return 1
  return Math.max(Math.log2(FINER_FULL_FROM / magnification) / Math.log2(FINER_FULL_FROM / FINER_MIX_FROM), 0)
}
