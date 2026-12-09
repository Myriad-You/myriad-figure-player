// 试验：图集取样方式（放大时换取样核、缩小时负 LOD bias 与各向异性、时间方向抗锯齿）。
//
// 只在 setAtlasSampling 选了非默认值时生效；默认值下着色器源码、uniform 调用和画面与 main 完全相同。
// 变体按"一个图集像素占多少缓冲像素"在 CPU 侧选，不在片元着色器里分支（planAtlasSampling）。
//
// 移植来源（均为宽松许可，许可证文本见各函数注释）：
// - Catmull-Rom 9 次取样：MJP，MIT，https://gist.github.com/TheRealMJP/c83b8c0f46b63f3a88a5986f4fa982b1
// - EASU + RCAS：AMD FidelityFX FSR1（ffx_fsr1.h），MIT，Copyright (c) 2021 Advanced Micro Devices, Inc.
// - GSR：Snapdragon Game Super Resolution v1（sgsr1_shader_mobile.frag），BSD-3-Clause，
//   Copyright (c) 2025, Qualcomm Innovation Center, Inc.
// - NIS：NVIDIA Image Scaling v1.0.3（NIS_Scaler.h、NIS_Config.h），MIT，Copyright (c) 2022 NVIDIA CORPORATION & AFFILIATES.
// 四种都改成预乘 RGBA 四通道：方向由"预乘亮度与 alpha 各半"的引导量决定，结果保持 a∈[0,1]、rgb≤a。

/** 放大显示（一个图集像素占多于一个缓冲像素）时的取样核。 */
export type AtlasMagnifyKernel =
  | 'bilinear'
  | 'catmullRom'
  | 'catmullRomSharpen'
  | 'easu'
  | 'easuSharpen'
  | 'easuRcas'
  | 'gsr'
  | 'nis'

export interface AtlasSamplingOptions {
  /** 放大显示时的取样核；缩小显示时不起作用。 */
  magnify: AtlasMagnifyKernel
  /** 缩小显示时的 mip 偏移（≤ 0 更清晰）；放大显示时不起作用。 */
  lodBias: number
  /** 图集贴图的各向异性倍数，1 为关。 */
  anisotropy: number
  /** 缩小显示时开时间方向抗锯齿；放大显示时不起作用。 */
  taa: boolean
  /** TAA 每帧取当前帧的比例。 */
  taaBlend: number
  /** 调试：TAA 是否按运动向量取历史（false 时当作全都不动）。 */
  taaMotion: boolean
  /** TAA 亚像素抖动的幅度（1 为 ±0.5 像素，0 为不抖动、只做带重投影的时间平滑）。 */
  taaJitter: number
  /** TAA 历史的夹取：'minmax' 是 3×3 邻域的最小最大值，'variance' 是均值 ± 1 倍标准差（更紧）。 */
  taaClamp: 'minmax' | 'variance'
  /** 调试：把速度缓冲画到画布上（rg = 运动 / 8 + 0.5，b = 覆盖度）。 */
  taaShowVelocity?: boolean
  /** RCAS 锐度，单位"档"（0 最锐，每加 1 减半）。 */
  rcasStops: number
  /** 离屏反锐化强度（catmullRomSharpen）。 */
  sharpen: number
}

export const ATLAS_SAMPLING_DEFAULT: Readonly<AtlasSamplingOptions> = {
  magnify: 'bilinear',
  lodBias: 0,
  anisotropy: 1,
  taa: false,
  taaBlend: 0.1,
  taaMotion: true,
  taaJitter: 1,
  taaClamp: 'minmax',
  rcasStops: 0.2,
  sharpen: 0.6,
}

/** 图层着色器的变体：取样函数与 TAA 输出。 */
export interface AtlasShaderVariant {
  kernel: 'bilinear' | 'catmullRom' | 'easu'
  lodBias: number
  taa: boolean
}

export type AtlasPostPass = 'none' | 'sharpen' | 'easuRcas' | 'gsr' | 'nis' | 'taa'

export interface AtlasSamplingPlan {
  variant: AtlasShaderVariant
  pass: AtlasPostPass
  /** 离屏画人物的尺寸占缓冲尺寸的比例：放大类后处理在图集 1:1 的分辨率上画，再放大到缓冲。 */
  renderScale: number
  /** 一个图集像素占多少缓冲像素。 */
  magnification: number
}

/** 放大倍数超过它才算"放大显示"：变形网格的局部缩放有起伏，1 附近不换核。 */
export const MAGNIFY_THRESHOLD = 1.05

export function isDefaultVariant(v: Readonly<AtlasShaderVariant>): boolean {
  return v.kernel === 'bilinear' && v.lodBias === 0 && !v.taa
}

export function variantKey(v: Readonly<AtlasShaderVariant>): string {
  return `${v.kernel}|${v.lodBias}|${v.taa ? 1 : 0}`
}

/**
 * 选变体。`magnification` 是一个图集像素占多少缓冲像素（缓冲宽 ÷（画布宽 × 每画布单位的图集像素））。
 */
export function planAtlasSampling(options: Readonly<AtlasSamplingOptions>, magnification: number): AtlasSamplingPlan {
  const m = Number.isFinite(magnification) && magnification > 0 ? magnification : 1
  if (m > MAGNIFY_THRESHOLD) {
    const k = options.magnify
    if (k === 'catmullRom' || k === 'catmullRomSharpen') {
      return { variant: { kernel: 'catmullRom', lodBias: 0, taa: false }, pass: k === 'catmullRomSharpen' ? 'sharpen' : 'none', renderScale: 1, magnification: m }
    }
    if (k === 'easu' || k === 'easuSharpen') {
      return { variant: { kernel: 'easu', lodBias: 0, taa: false }, pass: k === 'easuSharpen' ? 'sharpen' : 'none', renderScale: 1, magnification: m }
    }
    if (k === 'easuRcas' || k === 'gsr' || k === 'nis') {
      return { variant: { kernel: 'bilinear', lodBias: 0, taa: false }, pass: k, renderScale: 1 / m, magnification: m }
    }
    return { variant: { kernel: 'bilinear', lodBias: 0, taa: false }, pass: 'none', renderScale: 1, magnification: m }
  }
  const lodBias = Math.min(0, Math.max(-2, options.lodBias || 0))
  return { variant: { kernel: 'bilinear', lodBias, taa: options.taa }, pass: options.taa ? 'taa' : 'none', renderScale: 1, magnification: m }
}

// ---------------------------------------------------------------------------------------------------------------
// 图层着色器的变体源码：由 webglRuntime 的默认源码改写而来，默认变体原样返回。

/** Catmull-Rom 9 次取样（MJP，MIT），只取第 0 级 mip，结果保持预乘合法。取样伸出 2 个图集像素，小于 8 px 间隔。 */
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
  vec4 result = textureLod(u_texture, vec2(texPos0.x, texPos0.y), 0.0) * w0.x * w0.y
    + textureLod(u_texture, vec2(texPos12.x, texPos0.y), 0.0) * w12.x * w0.y
    + textureLod(u_texture, vec2(texPos3.x, texPos0.y), 0.0) * w3.x * w0.y
    + textureLod(u_texture, vec2(texPos0.x, texPos12.y), 0.0) * w0.x * w12.y
    + textureLod(u_texture, vec2(texPos12.x, texPos12.y), 0.0) * w12.x * w12.y
    + textureLod(u_texture, vec2(texPos3.x, texPos12.y), 0.0) * w3.x * w12.y
    + textureLod(u_texture, vec2(texPos0.x, texPos3.y), 0.0) * w0.x * w3.y
    + textureLod(u_texture, vec2(texPos12.x, texPos3.y), 0.0) * w12.x * w3.y
    + textureLod(u_texture, vec2(texPos3.x, texPos3.y), 0.0) * w3.x * w3.y;
  result.a = clamp(result.a, 0.0, 1.0);
  result.rgb = clamp(result.rgb, vec3(0.0), vec3(result.a));
  return result;
}
`

/** 图层着色器里直接用 EASU 取图集（第 0 级、12 次 texelFetch），不经过低分辨率的中间画面。EASU_CORE 在下面定义。 */
function easuSampleGlsl(): string {
  return `${EASU_CORE}
vec4 atlasSample(highp vec2 uv) {
  return easuAt(u_texture, uv * vec2(textureSize(u_texture, 0)) - 0.5);
}
`
}

function biasedSampleGlsl(bias: number): string {
  return `
vec4 atlasSample(highp vec2 uv) {
  return texture(u_texture, uv, ${bias.toFixed(3)});
}
`
}

/** 默认片元源码改写成变体。默认变体原样返回。 */
export function fragmentShaderVariant(source: string, v: Readonly<AtlasShaderVariant>): string {
  if (isDefaultVariant(v)) return source
  let s = source.replace('in vec2 v_uv;', v.taa ? 'in highp vec2 v_uv;\nin vec2 v_motion;' : 'in highp vec2 v_uv;')
  s = s.replace('out vec4 out_color;', v.taa ? 'layout(location = 0) out vec4 out_color;\nlayout(location = 1) out vec4 out_velocity;' : 'out vec4 out_color;')
  // 先把所有图集取样换成 atlasSample，再插入它的定义（定义里自己要用 texture(u_texture, …)）。
  s = s.split('texture(u_texture, ').join('atlasSample(')
  const sampler = v.kernel === 'catmullRom' ? CATMULL_ROM_GLSL : v.kernel === 'easu' ? easuSampleGlsl() : biasedSampleGlsl(v.lodBias)
  s = s.replace('vec2 atlas_uv(vec2 local_uv) {', `${sampler}\nvec2 atlas_uv(vec2 local_uv) {`)
  if (v.taa) {
    s = s.replace('    out_color = vec4(color.a);\n    return;', '    out_color = vec4(color.a);\n    out_velocity = vec4(0.0);\n    return;')
    s = s.replace(/out_color\.rgb \*= u_multiply;\n\}$/, 'out_color.rgb *= u_multiply;\n  out_velocity = vec4(v_motion * out_color.a, 0.0, out_color.a);\n}')
  }
  return s
}

/** TAA 变体的顶点源码：多算一遍上一帧的位置，给出运动向量（缓冲像素）；当前帧加亚像素抖动。 */
export function vertexShaderVariant(source: string, v: Readonly<AtlasShaderVariant>): string {
  if (!v.taa) return source
  let s = source.replace('in vec2 a_uv;', 'in vec2 a_uv;\n// 上一帧的顶点位置；没有就是通用值 w = 0，当作不动。\nin vec4 a_prev;\nuniform mat3 u_prev_layer_transform;\nuniform vec4 u_prev_body_transform;\nuniform vec4 u_prev_body_lift;\nuniform vec3 u_prev_body_pitch;\n// 缓冲尺寸与本帧抖动（缓冲像素）。\nuniform vec4 u_jitter;')
  s = s.replace('out vec2 v_uv;', `out vec2 v_uv;
out vec2 v_motion;
vec2 placeFigure(vec2 p, mat3 lt, vec4 bt, vec4 lift, vec3 pitch) {
  vec2 layer_position = (lt * vec3(p, 1.0)).xy;
  vec2 offset = layer_position - bt.xy;
  float share = bt.w > 0.0 ? smoothstep(0.0, 1.0, -offset.y / bt.w) : 1.0;
  float angle = bt.z * share;
  float c = cos(angle);
  float s = sin(angle);
  vec2 transformed = bt.xy + vec2(offset.x * c - offset.y * s, offset.x * s + offset.y * c);
  return bodyLift(bodyPitch(transformed, lift, pitch), lift);
}`)
  s = s.replace('  v_uv = a_uv;\n}', `  v_uv = a_uv;
  vec2 prev_point = placeFigure(a_prev.w > 0.5 ? a_prev.xy : a_pos, u_prev_layer_transform, u_prev_body_transform, u_prev_body_lift, u_prev_body_pitch);
  vec2 scale = u_jitter.xy / u_view;
  v_motion = (transformed - prev_point) * vec2(scale.x, -scale.y);
  gl_Position.xy += u_jitter.zw * 2.0 / u_jitter.xy;
}`)
  return s
}

// ---------------------------------------------------------------------------------------------------------------
// 后处理通道

const FULLSCREEN_VS = `#version 300 es
void main() {
  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}`

const LEGAL = `
vec4 legal(vec4 c) {
  c.a = clamp(c.a, 0.0, 1.0);
  c.rgb = clamp(c.rgb, vec3(0.0), vec3(c.a));
  return c;
}
// 方向检测用的引导量：预乘亮度与 alpha 各半，透明底上的深色线也看得见。
float guideOf(vec4 c) { return 0.5 * dot(c.rgb, vec3(0.2126, 0.7152, 0.0722)) + 0.5 * c.a; }
vec4 fetchClamped(sampler2D t, ivec2 p) {
  ivec2 size = textureSize(t, 0);
  return texelFetch(t, clamp(p, ivec2(0), size - 1), 0);
}
`

/** 引导量改了 corr，按 alpha 分给颜色或覆盖度：边缘（半透明）改覆盖度、保持颜色；不透明处改颜色。 */
const APPLY_GUIDE_DELTA = `
vec4 applyGuideDelta(vec4 c, float corr) {
  float a = max(c.a, 1e-4);
  vec3 straight = c.rgb / a;
  float y = dot(straight, vec3(0.2126, 0.7152, 0.0722));
  float perAlpha = 0.5 * y + 0.5;
  float edge = 1.0 - smoothstep(0.92, 0.995, c.a);
  vec4 byAlpha = vec4(straight, 1.0) * clamp(c.a + corr / perAlpha, 0.0, 1.0);
  vec4 byColour = vec4(c.rgb + vec3(corr / (0.5 * a)) * a, c.a);
  return mix(byColour, byAlpha, edge);
}
`

/** 夹取反锐化：3×3 帐篷模糊，强度 u_amount，每个值夹在 3×3 邻域范围内（与服务端 finer.rs 的反锐化同式）。 */
const SHARPEN_FS = `#version 300 es
precision highp float;
uniform sampler2D u_src;
uniform float u_amount;
out vec4 out_color;
${LEGAL}
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec4 c = fetchClamped(u_src, p);
  vec4 blur = vec4(0.0);
  vec4 lo = c;
  vec4 hi = c;
  for (int y = -1; y <= 1; y++) {
    for (int x = -1; x <= 1; x++) {
      vec4 n = fetchClamped(u_src, p + ivec2(x, y));
      float w = (x == 0 ? 2.0 : 1.0) * (y == 0 ? 2.0 : 1.0);
      blur += n * w;
      lo = min(lo, n);
      hi = max(hi, n);
    }
  }
  blur /= 16.0;
  vec4 sharp = clamp(c + u_amount * (c - blur), lo, hi);
  out_color = legal(sharp);
}`

/**
 * FSR1 EASU（MIT，AMD）的核心，12 次取样，四个预乘通道共用一组权重，结果夹在最近 4 个源像素的范围内。
 * `P` 是源像素坐标（像素中心在整数上）。WebGL2 没有 textureGather，改用 texelFetch，只读第 0 级。
 */
const EASU_CORE = `
float easuLuma(vec4 c) { return 0.5 * (c.b * 0.5 + (c.r * 0.5 + c.g)) + c.a; }
vec4 easuFetch(sampler2D t, ivec2 p, ivec2 size) { return texelFetch(t, clamp(p, ivec2(0), size - 1), 0); }
void easuSet(inout highp vec2 dir, inout highp float len, highp float w, highp float lA, highp float lB, highp float lC, highp float lD, highp float lE) {
  highp float dc = lD - lC;
  highp float cb = lC - lB;
  highp float lenX = max(abs(dc), abs(cb));
  lenX = 1.0 / max(lenX, 1e-6);
  highp float dirX = lD - lB;
  dir.x += dirX * w;
  lenX = clamp(abs(dirX) * lenX, 0.0, 1.0);
  lenX *= lenX;
  len += lenX * w;
  highp float ec = lE - lC;
  highp float ca = lC - lA;
  highp float lenY = max(abs(ec), abs(ca));
  lenY = 1.0 / max(lenY, 1e-6);
  highp float dirY = lE - lA;
  dir.y += dirY * w;
  lenY = clamp(abs(dirY) * lenY, 0.0, 1.0);
  lenY *= lenY;
  len += lenY * w;
}
void easuTap(inout highp vec4 aC, inout highp float aW, highp vec2 off, highp vec2 dir, highp vec2 len, highp float lob, highp float clp, highp vec4 c) {
  highp vec2 v;
  v.x = off.x * dir.x + off.y * dir.y;
  v.y = off.x * -dir.y + off.y * dir.x;
  v *= len;
  highp float d2 = min(v.x * v.x + v.y * v.y, clp);
  highp float wB = 2.0 / 5.0 * d2 - 1.0;
  highp float wA = lob * d2 - 1.0;
  wB *= wB;
  wA *= wA;
  wB = 25.0 / 16.0 * wB - (25.0 / 16.0 - 1.0);
  highp float w = wB * wA;
  aC += c * w;
  aW += w;
}
vec4 easuAt(sampler2D src, highp vec2 P) {
  ivec2 size = textureSize(src, 0);
  highp vec2 fp = floor(P);
  highp vec2 pp = P - fp;
  ivec2 f0 = ivec2(fp);
  highp vec4 b = easuFetch(src, f0 + ivec2(0, -1), size);
  highp vec4 c = easuFetch(src, f0 + ivec2(1, -1), size);
  highp vec4 e = easuFetch(src, f0 + ivec2(-1, 0), size);
  highp vec4 f = easuFetch(src, f0, size);
  highp vec4 g = easuFetch(src, f0 + ivec2(1, 0), size);
  highp vec4 h = easuFetch(src, f0 + ivec2(2, 0), size);
  highp vec4 i = easuFetch(src, f0 + ivec2(-1, 1), size);
  highp vec4 j = easuFetch(src, f0 + ivec2(0, 1), size);
  highp vec4 k = easuFetch(src, f0 + ivec2(1, 1), size);
  highp vec4 l = easuFetch(src, f0 + ivec2(2, 1), size);
  highp vec4 n = easuFetch(src, f0 + ivec2(0, 2), size);
  highp vec4 o = easuFetch(src, f0 + ivec2(1, 2), size);
  highp float bL = easuLuma(b), cL = easuLuma(c), eL = easuLuma(e), fL = easuLuma(f), gL = easuLuma(g), hL = easuLuma(h);
  highp float iL = easuLuma(i), jL = easuLuma(j), kL = easuLuma(k), lL = easuLuma(l), nL = easuLuma(n), oL = easuLuma(o);
  highp vec2 dir = vec2(0.0);
  highp float len = 0.0;
  easuSet(dir, len, (1.0 - pp.x) * (1.0 - pp.y), bL, eL, fL, gL, jL);
  easuSet(dir, len, pp.x * (1.0 - pp.y), cL, fL, gL, hL, kL);
  easuSet(dir, len, (1.0 - pp.x) * pp.y, fL, iL, jL, kL, nL);
  easuSet(dir, len, pp.x * pp.y, gL, jL, kL, lL, oL);
  highp vec2 dir2 = dir * dir;
  highp float dirR = dir2.x + dir2.y;
  bool zro = dirR < 1.0 / 32768.0;
  dirR = zro ? 1.0 : inversesqrt(dirR);
  dir.x = zro ? 1.0 : dir.x;
  dir *= dirR;
  len = len * 0.5;
  len *= len;
  highp float stretch = (dir.x * dir.x + dir.y * dir.y) / max(abs(dir.x), abs(dir.y));
  highp vec2 len2 = vec2(1.0 + (stretch - 1.0) * len, 1.0 - 0.5 * len);
  highp float lob = 0.5 + ((1.0 / 4.0 - 0.04) - 0.5) * len;
  highp float clp = 1.0 / lob;
  highp vec4 min4 = min(min(f, g), min(j, k));
  highp vec4 max4 = max(max(f, g), max(j, k));
  highp vec4 aC = vec4(0.0);
  highp float aW = 0.0;
  easuTap(aC, aW, vec2(0.0, -1.0) - pp, dir, len2, lob, clp, b);
  easuTap(aC, aW, vec2(1.0, -1.0) - pp, dir, len2, lob, clp, c);
  easuTap(aC, aW, vec2(-1.0, 1.0) - pp, dir, len2, lob, clp, i);
  easuTap(aC, aW, vec2(0.0, 1.0) - pp, dir, len2, lob, clp, j);
  easuTap(aC, aW, vec2(0.0, 0.0) - pp, dir, len2, lob, clp, f);
  easuTap(aC, aW, vec2(-1.0, 0.0) - pp, dir, len2, lob, clp, e);
  easuTap(aC, aW, vec2(1.0, 1.0) - pp, dir, len2, lob, clp, k);
  easuTap(aC, aW, vec2(2.0, 1.0) - pp, dir, len2, lob, clp, l);
  easuTap(aC, aW, vec2(2.0, 0.0) - pp, dir, len2, lob, clp, h);
  easuTap(aC, aW, vec2(1.0, 0.0) - pp, dir, len2, lob, clp, g);
  easuTap(aC, aW, vec2(1.0, 2.0) - pp, dir, len2, lob, clp, o);
  easuTap(aC, aW, vec2(0.0, 2.0) - pp, dir, len2, lob, clp, n);
  vec4 r = min(max4, max(min4, aC / aW));
  r.a = clamp(r.a, 0.0, 1.0);
  r.rgb = clamp(r.rgb, vec3(0.0), vec3(r.a));
  return r;
}
`

/** 离屏放大：在图集 1:1 的分辨率上画人物，再用 EASU 放大到缓冲。 */
const EASU_FS = `#version 300 es
precision highp float;
uniform sampler2D u_src;
uniform vec2 u_scale;   // 源尺寸 / 目标尺寸
out vec4 out_color;
${EASU_CORE}
void main() {
  out_color = easuAt(u_src, gl_FragCoord.xy * u_scale - 0.5);
}`

/** FSR1 RCAS（MIT，AMD），十字 5 次取样；锐化的"瓣"由四个通道共同限制，同样作用在 alpha 上。 */
const RCAS_FS = `#version 300 es
precision highp float;
uniform sampler2D u_src;
uniform float u_sharpness; // exp2(-stops)
out vec4 out_color;
${LEGAL}
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec4 b = fetchClamped(u_src, p + ivec2(0, -1));
  vec4 d = fetchClamped(u_src, p + ivec2(-1, 0));
  vec4 e = fetchClamped(u_src, p);
  vec4 f = fetchClamped(u_src, p + ivec2(1, 0));
  vec4 h = fetchClamped(u_src, p + ivec2(0, 1));
  vec4 mn4 = min(min(b, d), min(f, h));
  vec4 mx4 = max(max(b, d), max(f, h));
  vec2 peakC = vec2(1.0, -4.0);
  vec4 hitMin = min(mn4, e) / max(4.0 * mx4, 1e-6);
  vec4 hitMax = (peakC.x - max(mx4, e)) / min(4.0 * mn4 + peakC.y, -1e-6);
  vec4 lobe4 = max(-hitMin, hitMax);
  float lobe = max(-(0.25 - 1.0 / 16.0), min(max(max(lobe4.r, lobe4.g), max(lobe4.b, lobe4.a)), 0.0)) * u_sharpness;
  vec4 pix = (lobe * (b + d + f + h) + e) / (4.0 * lobe + 1.0);
  out_color = legal(pix);
}`

/** Snapdragon GSR v1（BSD-3-Clause），单通道引导量上的 12 点类 Lanczos2，差值按 alpha 分到颜色或覆盖度。 */
const GSR_FS = `#version 300 es
precision highp float;
uniform sampler2D u_src;
uniform vec2 u_scale;   // 源尺寸 / 目标尺寸
out vec4 out_color;
${LEGAL}
${APPLY_GUIDE_DELTA}
#define EdgeThreshold (8.0 / 255.0)
#define EdgeSharpness 2.0
float fastLanczos2(float x) {
  float wA = x - 4.0;
  float wB = x * wA - wA;
  wA *= wA;
  return wB * wA;
}
vec2 weightY(float dx, float dy, float c, float std) {
  float x = ((dx * dx) + (dy * dy)) * 0.55 + clamp(abs(c) * std, 0.0, 1.0);
  float w = fastLanczos2(x);
  return vec2(w, w * c);
}
float gAt(ivec2 p) { return guideOf(fetchClamped(u_src, p)); }
void main() {
  vec2 srcSize = vec2(textureSize(u_src, 0));
  vec2 uv = gl_FragCoord.xy * u_scale / srcSize;
  vec4 color = legal(textureLod(u_src, uv, 0.0));
  vec2 imgCoord = gl_FragCoord.xy * u_scale - 0.5;
  vec2 imgCoordPixel = floor(imgCoord);
  vec2 pl = imgCoord - imgCoordPixel;
  ivec2 q = ivec2(imgCoordPixel);
  // 原版用 textureGather 取 2×2；WebGL2 没有它，改用 texelFetch，排列与原版的 left / right / upDown 相同：
  // X = q.x，Y = q.y（imgCoord 已减 0.5，与原版 +(-0.5, 0.5) 再取角点等价）。
  vec4 left = vec4(gAt(q + ivec2(-1, 1)), gAt(q + ivec2(0, 1)), gAt(q), gAt(q + ivec2(-1, 0)));
  float center = guideOf(color);
  float edgeVote = abs(left.z - left.y) + abs(center - left.y) + abs(center - left.z);
  if (edgeVote > EdgeThreshold) {
    vec4 right = vec4(gAt(q + ivec2(1, 1)), gAt(q + ivec2(2, 1)), gAt(q + ivec2(2, 0)), gAt(q + ivec2(1, 0)));
    vec4 upDown = vec4(gAt(q + ivec2(0, -1)), gAt(q + ivec2(1, -1)), gAt(q + ivec2(1, 2)), gAt(q + ivec2(0, 2)));
    float mean = (left.y + left.z + right.x + right.w) * 0.25;
    left -= vec4(mean);
    right -= vec4(mean);
    upDown -= vec4(mean);
    float cw = center - mean;
    float sum = abs(left.x) + abs(left.y) + abs(left.z) + abs(left.w)
      + abs(right.x) + abs(right.y) + abs(right.z) + abs(right.w)
      + abs(upDown.x) + abs(upDown.y) + abs(upDown.z) + abs(upDown.w);
    float std = 2.181818 / max(sum, 1e-6);
    vec2 aWY = weightY(pl.x, pl.y + 1.0, upDown.x, std);
    aWY += weightY(pl.x - 1.0, pl.y + 1.0, upDown.y, std);
    aWY += weightY(pl.x - 1.0, pl.y - 2.0, upDown.z, std);
    aWY += weightY(pl.x, pl.y - 2.0, upDown.w, std);
    aWY += weightY(pl.x + 1.0, pl.y - 1.0, left.x, std);
    aWY += weightY(pl.x, pl.y - 1.0, left.y, std);
    aWY += weightY(pl.x, pl.y, left.z, std);
    aWY += weightY(pl.x + 1.0, pl.y, left.w, std);
    aWY += weightY(pl.x - 1.0, pl.y - 1.0, right.x, std);
    aWY += weightY(pl.x - 2.0, pl.y - 1.0, right.y, std);
    aWY += weightY(pl.x - 2.0, pl.y, right.z, std);
    aWY += weightY(pl.x - 1.0, pl.y, right.w, std);
    float finalY = aWY.y / aWY.x;
    float maxY = max(max(left.y, left.z), max(right.x, right.w));
    float minY = min(min(left.y, left.z), min(right.x, right.w));
    finalY = clamp(EdgeSharpness * finalY, minY, maxY);
    float deltaY = clamp(finalY - cw, -23.0 / 255.0, 23.0 / 255.0);
    color = applyGuideDelta(color, deltaY);
  }
  out_color = legal(color);
}`

/** NIS 的 64 相位 × 6 抽头系数（NIS_Config.h 的 coef_scale / coef_usm 前 6 列），MIT，NVIDIA。 */
const NIS_COEF_SCALE = [
  [0.0, 0.0, 1.0000, 0.0, 0.0, 0.0], [0.0029, -0.0127, 1.0000, 0.0132, -0.0034, 0.0], [0.0063, -0.0249, 0.9985, 0.0269, -0.0068, 0.0], [0.0088, -0.0361, 0.9956, 0.0415, -0.0103, 0.0005],
  [0.0117, -0.0474, 0.9932, 0.0562, -0.0142, 0.0005], [0.0142, -0.0576, 0.9897, 0.0713, -0.0181, 0.0005], [0.0166, -0.0674, 0.9844, 0.0874, -0.0220, 0.0010], [0.0186, -0.0762, 0.9785, 0.1040, -0.0264, 0.0015],
  [0.0205, -0.0850, 0.9727, 0.1206, -0.0308, 0.0020], [0.0225, -0.0928, 0.9648, 0.1382, -0.0352, 0.0024], [0.0239, -0.1006, 0.9575, 0.1558, -0.0396, 0.0029], [0.0254, -0.1074, 0.9487, 0.1738, -0.0439, 0.0034],
  [0.0264, -0.1138, 0.9390, 0.1929, -0.0488, 0.0044], [0.0278, -0.1191, 0.9282, 0.2119, -0.0537, 0.0049], [0.0288, -0.1245, 0.9170, 0.2310, -0.0581, 0.0059], [0.0293, -0.1294, 0.9058, 0.2510, -0.0630, 0.0063],
  [0.0303, -0.1333, 0.8926, 0.2710, -0.0679, 0.0073], [0.0308, -0.1367, 0.8789, 0.2915, -0.0728, 0.0083], [0.0308, -0.1401, 0.8657, 0.3120, -0.0776, 0.0093], [0.0313, -0.1426, 0.8506, 0.3330, -0.0825, 0.0103],
  [0.0313, -0.1445, 0.8354, 0.3540, -0.0874, 0.0112], [0.0313, -0.1460, 0.8193, 0.3755, -0.0923, 0.0122], [0.0313, -0.1470, 0.8022, 0.3965, -0.0967, 0.0137], [0.0308, -0.1479, 0.7856, 0.4185, -0.1016, 0.0146],
  [0.0303, -0.1479, 0.7681, 0.4399, -0.1060, 0.0156], [0.0298, -0.1479, 0.7505, 0.4614, -0.1104, 0.0166], [0.0293, -0.1470, 0.7314, 0.4829, -0.1147, 0.0181], [0.0288, -0.1460, 0.7119, 0.5049, -0.1187, 0.0190],
  [0.0278, -0.1445, 0.6929, 0.5264, -0.1226, 0.0200], [0.0273, -0.1431, 0.6724, 0.5479, -0.1260, 0.0215], [0.0264, -0.1411, 0.6528, 0.5693, -0.1299, 0.0225], [0.0254, -0.1387, 0.6323, 0.5903, -0.1328, 0.0234],
  [0.0244, -0.1357, 0.6113, 0.6113, -0.1357, 0.0244], [0.0234, -0.1328, 0.5903, 0.6323, -0.1387, 0.0254], [0.0225, -0.1299, 0.5693, 0.6528, -0.1411, 0.0264], [0.0215, -0.1260, 0.5479, 0.6724, -0.1431, 0.0273],
  [0.0200, -0.1226, 0.5264, 0.6929, -0.1445, 0.0278], [0.0190, -0.1187, 0.5049, 0.7119, -0.1460, 0.0288], [0.0181, -0.1147, 0.4829, 0.7314, -0.1470, 0.0293], [0.0166, -0.1104, 0.4614, 0.7505, -0.1479, 0.0298],
  [0.0156, -0.1060, 0.4399, 0.7681, -0.1479, 0.0303], [0.0146, -0.1016, 0.4185, 0.7856, -0.1479, 0.0308], [0.0137, -0.0967, 0.3965, 0.8022, -0.1470, 0.0313], [0.0122, -0.0923, 0.3755, 0.8193, -0.1460, 0.0313],
  [0.0112, -0.0874, 0.3540, 0.8354, -0.1445, 0.0313], [0.0103, -0.0825, 0.3330, 0.8506, -0.1426, 0.0313], [0.0093, -0.0776, 0.3120, 0.8657, -0.1401, 0.0308], [0.0083, -0.0728, 0.2915, 0.8789, -0.1367, 0.0308],
  [0.0073, -0.0679, 0.2710, 0.8926, -0.1333, 0.0303], [0.0063, -0.0630, 0.2510, 0.9058, -0.1294, 0.0293], [0.0059, -0.0581, 0.2310, 0.9170, -0.1245, 0.0288], [0.0049, -0.0537, 0.2119, 0.9282, -0.1191, 0.0278],
  [0.0044, -0.0488, 0.1929, 0.9390, -0.1138, 0.0264], [0.0034, -0.0439, 0.1738, 0.9487, -0.1074, 0.0254], [0.0029, -0.0396, 0.1558, 0.9575, -0.1006, 0.0239], [0.0024, -0.0352, 0.1382, 0.9648, -0.0928, 0.0225],
  [0.0020, -0.0308, 0.1206, 0.9727, -0.0850, 0.0205], [0.0015, -0.0264, 0.1040, 0.9785, -0.0762, 0.0186], [0.0010, -0.0220, 0.0874, 0.9844, -0.0674, 0.0166], [0.0005, -0.0181, 0.0713, 0.9897, -0.0576, 0.0142],
  [0.0005, -0.0142, 0.0562, 0.9932, -0.0474, 0.0117], [0.0005, -0.0103, 0.0415, 0.9956, -0.0361, 0.0088], [0.0, -0.0068, 0.0269, 0.9985, -0.0249, 0.0063], [0.0, -0.0034, 0.0132, 1.0000, -0.0127, 0.0029],
]
const NIS_COEF_USM = [
  [0.0, -0.6001, 1.2002, -0.6001, 0.0, 0.0], [0.0029, -0.6084, 1.1987, -0.5903, -0.0029, 0.0], [0.0049, -0.6147, 1.1958, -0.5791, -0.0068, 0.0005], [0.0073, -0.6196, 1.1890, -0.5659, -0.0103, 0.0],
  [0.0093, -0.6235, 1.1802, -0.5513, -0.0151, 0.0], [0.0112, -0.6265, 1.1699, -0.5352, -0.0195, 0.0005], [0.0122, -0.6270, 1.1582, -0.5181, -0.0259, 0.0005], [0.0142, -0.6284, 1.1455, -0.5005, -0.0317, 0.0005],
  [0.0156, -0.6265, 1.1274, -0.4790, -0.0386, 0.0005], [0.0166, -0.6235, 1.1089, -0.4570, -0.0454, 0.0010], [0.0176, -0.6187, 1.0879, -0.4346, -0.0532, 0.0010], [0.0181, -0.6138, 1.0659, -0.4102, -0.0615, 0.0015],
  [0.0190, -0.6069, 1.0405, -0.3843, -0.0698, 0.0015], [0.0195, -0.6006, 1.0161, -0.3574, -0.0796, 0.0020], [0.0200, -0.5928, 0.9893, -0.3286, -0.0898, 0.0024], [0.0200, -0.5820, 0.9580, -0.2988, -0.1001, 0.0029],
  [0.0200, -0.5728, 0.9292, -0.2690, -0.1104, 0.0034], [0.0200, -0.5620, 0.8975, -0.2368, -0.1226, 0.0039], [0.0205, -0.5498, 0.8643, -0.2046, -0.1343, 0.0044], [0.0200, -0.5371, 0.8301, -0.1709, -0.1465, 0.0049],
  [0.0195, -0.5239, 0.7944, -0.1367, -0.1587, 0.0054], [0.0195, -0.5107, 0.7598, -0.1021, -0.1724, 0.0059], [0.0190, -0.4966, 0.7231, -0.0649, -0.1865, 0.0063], [0.0186, -0.4819, 0.6846, -0.0288, -0.1997, 0.0068],
  [0.0186, -0.4668, 0.6460, 0.0093, -0.2144, 0.0073], [0.0176, -0.4507, 0.6055, 0.0479, -0.2290, 0.0083], [0.0171, -0.4370, 0.5693, 0.0859, -0.2446, 0.0088], [0.0161, -0.4199, 0.5283, 0.1255, -0.2598, 0.0098],
  [0.0161, -0.4048, 0.4883, 0.1655, -0.2754, 0.0103], [0.0151, -0.3887, 0.4497, 0.2041, -0.2910, 0.0107], [0.0142, -0.3711, 0.4072, 0.2446, -0.3066, 0.0117], [0.0137, -0.3555, 0.3672, 0.2852, -0.3228, 0.0122],
  [0.0132, -0.3394, 0.3262, 0.3262, -0.3394, 0.0132], [0.0122, -0.3228, 0.2852, 0.3672, -0.3555, 0.0137], [0.0117, -0.3066, 0.2446, 0.4072, -0.3711, 0.0142], [0.0107, -0.2910, 0.2041, 0.4497, -0.3887, 0.0151],
  [0.0103, -0.2754, 0.1655, 0.4883, -0.4048, 0.0161], [0.0098, -0.2598, 0.1255, 0.5283, -0.4199, 0.0161], [0.0088, -0.2446, 0.0859, 0.5693, -0.4370, 0.0171], [0.0083, -0.2290, 0.0479, 0.6055, -0.4507, 0.0176],
  [0.0073, -0.2144, 0.0093, 0.6460, -0.4668, 0.0186], [0.0068, -0.1997, -0.0288, 0.6846, -0.4819, 0.0186], [0.0063, -0.1865, -0.0649, 0.7231, -0.4966, 0.0190], [0.0059, -0.1724, -0.1021, 0.7598, -0.5107, 0.0195],
  [0.0054, -0.1587, -0.1367, 0.7944, -0.5239, 0.0195], [0.0049, -0.1465, -0.1709, 0.8301, -0.5371, 0.0200], [0.0044, -0.1343, -0.2046, 0.8643, -0.5498, 0.0205], [0.0039, -0.1226, -0.2368, 0.8975, -0.5620, 0.0200],
  [0.0034, -0.1104, -0.2690, 0.9292, -0.5728, 0.0200], [0.0029, -0.1001, -0.2988, 0.9580, -0.5820, 0.0200], [0.0024, -0.0898, -0.3286, 0.9893, -0.5928, 0.0200], [0.0020, -0.0796, -0.3574, 1.0161, -0.6006, 0.0195],
  [0.0015, -0.0698, -0.3843, 1.0405, -0.6069, 0.0190], [0.0015, -0.0615, -0.4102, 1.0659, -0.6138, 0.0181], [0.0010, -0.0532, -0.4346, 1.0879, -0.6187, 0.0176], [0.0010, -0.0454, -0.4570, 1.1089, -0.6235, 0.0166],
  [0.0005, -0.0386, -0.4790, 1.1274, -0.6265, 0.0156], [0.0005, -0.0317, -0.5005, 1.1455, -0.6284, 0.0142], [0.0005, -0.0259, -0.5181, 1.1582, -0.6270, 0.0122], [0.0005, -0.0195, -0.5352, 1.1699, -0.6265, 0.0112],
  [0.0, -0.0151, -0.5513, 1.1802, -0.6235, 0.0093], [0.0, -0.0103, -0.5659, 1.1890, -0.6196, 0.0073], [0.0005, -0.0068, -0.5791, 1.1958, -0.6147, 0.0049], [0.0, -0.0029, -0.5903, 1.1987, -0.6084, 0.0029],
]

function glslFloatArray(name: string, rows: number[][]): string {
  const flat = rows.flat().map((v) => (Number.isInteger(v) ? v.toFixed(1) : String(v)))
  return `const float ${name}[${flat.length}] = float[](${flat.join(', ')});`
}

/**
 * NVIDIA Image Scaling 的放大（NIS_SCALER == 1，SDR，sharpness 0.5），MIT，NVIDIA。原版是计算着色器、共享内存里的 6×6
 * 亮度瓦片；这里每个片元自己取 6×6。方向与锐化都在引导量上算，差值按 alpha 分到颜色或覆盖度。
 */
const NIS_FS = `#version 300 es
precision highp float;
precision highp int;
uniform sampler2D u_src;
uniform vec2 u_scale;   // 源尺寸 / 目标尺寸
out vec4 out_color;
${LEGAL}
${APPLY_GUIDE_DELTA}
${glslFloatArray('coefScale', NIS_COEF_SCALE)}
${glslFloatArray('coefUsm', NIS_COEF_USM)}
const float kDetectRatio = 2.0 * 1127.0 / 1024.0;
const float kDetectThres = 64.0 / 1024.0;
const float kMinContrastRatio = 2.0;
const float kRatioNorm = 1.0 / 8.0;
const float kContrastBoost = 1.0;
const float kEps = 1.0 / 255.0;
const float kSharpStartY = 0.45;
const float kSharpScaleY = 1.0 / 0.45;
const float kSharpStrengthMin = 0.4;
const float kSharpStrengthScale = 1.2;
const float kSharpLimitMin = 0.14;
const float kSharpLimitScale = 0.36;
float P[36];
float at(int i, int j) { return P[i * 6 + j]; }
vec4 getEdgeMap(int i, int j) {
  float g_0 = abs(at(0 + i, 0 + j) + at(0 + i, 1 + j) + at(0 + i, 2 + j) - at(2 + i, 0 + j) - at(2 + i, 1 + j) - at(2 + i, 2 + j));
  float g_45 = abs(at(1 + i, 0 + j) + at(0 + i, 0 + j) + at(0 + i, 1 + j) - at(2 + i, 1 + j) - at(2 + i, 2 + j) - at(1 + i, 2 + j));
  float g_90 = abs(at(0 + i, 0 + j) + at(1 + i, 0 + j) + at(2 + i, 0 + j) - at(0 + i, 2 + j) - at(1 + i, 2 + j) - at(2 + i, 2 + j));
  float g_135 = abs(at(1 + i, 0 + j) + at(2 + i, 0 + j) + at(2 + i, 1 + j) - at(0 + i, 1 + j) - at(0 + i, 2 + j) - at(1 + i, 2 + j));
  float g_0_90_max = max(g_0, g_90);
  float g_0_90_min = min(g_0, g_90);
  float g_45_135_max = max(g_45, g_135);
  float g_45_135_min = min(g_45, g_135);
  if (g_0_90_max + g_45_135_max == 0.0) return vec4(0.0);
  float e_0_90 = min(g_0_90_max / (g_0_90_max + g_45_135_max), 1.0);
  float e_45_135 = 1.0 - e_0_90;
  bool c_0_90 = (g_0_90_max > (g_0_90_min * kDetectRatio)) && (g_0_90_max > kDetectThres) && (g_0_90_max > g_45_135_min);
  bool c_45_135 = (g_45_135_max > (g_45_135_min * kDetectRatio)) && (g_45_135_max > kDetectThres) && (g_45_135_max > g_0_90_min);
  bool c_g_0_90 = g_0_90_max == g_0;
  bool c_g_45_135 = g_45_135_max == g_45;
  float f_e_0_90 = (c_0_90 && c_45_135) ? e_0_90 : 1.0;
  float f_e_45_135 = (c_0_90 && c_45_135) ? e_45_135 : 1.0;
  return vec4(
    (c_0_90 && c_g_0_90) ? f_e_0_90 : 0.0,
    (c_0_90 && !c_g_0_90) ? f_e_0_90 : 0.0,
    (c_45_135 && c_g_45_135) ? f_e_45_135 : 0.0,
    (c_45_135 && !c_g_45_135) ? f_e_45_135 : 0.0);
}
float calcLTI(float p0, float p1, float p2, float p3, float p4, float p5, int phase) {
  bool selector = phase <= 32;
  float sel = selector ? p0 : p3;
  float a_min = min(min(p1, p2), sel);
  float a_max = max(max(p1, p2), sel);
  sel = selector ? p2 : p5;
  float b_min = min(min(p3, p4), sel);
  float b_max = max(max(p3, p4), sel);
  float a_cont = a_max - a_min;
  float b_cont = b_max - b_min;
  float cont_ratio = max(a_cont, b_cont) / (min(a_cont, b_cont) + kEps);
  return (1.0 - clamp((cont_ratio - kMinContrastRatio) * kRatioNorm, 0.0, 1.0)) * kContrastBoost;
}
float evalPoly6(float q0, float q1, float q2, float q3, float q4, float q5, int phase) {
  int o = phase * 6;
  float y = coefScale[o] * q0 + coefScale[o + 1] * q1 + coefScale[o + 2] * q2 + coefScale[o + 3] * q3 + coefScale[o + 4] * q4 + coefScale[o + 5] * q5;
  float y_usm = coefUsm[o] * q0 + coefUsm[o + 1] * q1 + coefUsm[o + 2] * q2 + coefUsm[o + 3] * q3 + coefUsm[o + 4] * q4 + coefUsm[o + 5] * q5;
  float y_scale = 1.0 - clamp((y - kSharpStartY) * kSharpScaleY, 0.0, 1.0);
  float y_sharpness = y_scale * kSharpStrengthScale + kSharpStrengthMin;
  y_usm *= y_sharpness;
  float y_sharpness_limit = (y_scale * kSharpLimitScale + kSharpLimitMin) * y;
  y_usm = min(y_sharpness_limit, max(-y_sharpness_limit, y_usm));
  y_usm *= calcLTI(q0, q1, q2, q3, q4, q5, phase);
  return y + y_usm;
}
float filterNormal(int px, int py) {
  float h_acc = 0.0;
  for (int j = 0; j < 6; ++j) {
    float v_acc = 0.0;
    for (int i = 0; i < 6; ++i) v_acc += at(i, j) * coefScale[py * 6 + i];
    h_acc += v_acc * coefScale[px * 6 + j];
  }
  return h_acc;
}
float addDirFilters(float fx, float fy, int px, int py, vec4 w) {
  float f = 0.0;
  if (w.x > 0.0) {
    f += evalPoly6(mix(at(0, 2), at(0, 3), fx), mix(at(1, 2), at(1, 3), fx), mix(at(2, 2), at(2, 3), fx),
      mix(at(3, 2), at(3, 3), fx), mix(at(4, 2), at(4, 3), fx), mix(at(5, 2), at(5, 3), fx), py) * w.x;
  }
  if (w.y > 0.0) {
    f += evalPoly6(mix(at(2, 0), at(3, 0), fy), mix(at(2, 1), at(3, 1), fy), mix(at(2, 2), at(3, 2), fy),
      mix(at(2, 3), at(3, 3), fy), mix(at(2, 4), at(3, 4), fy), mix(at(2, 5), at(3, 5), fy), px) * w.y;
  }
  if (w.z > 0.0) {
    float b45 = 0.5 + 0.5 * (fx - fy);
    float t[7];
    t[1] = mix(at(2, 1), at(1, 2), b45);
    t[3] = mix(at(3, 2), at(2, 3), b45);
    t[5] = mix(at(4, 3), at(3, 4), b45);
    b45 -= 0.5;
    bool pos = b45 >= 0.0;
    t[0] = mix(at(1, 1), pos ? at(0, 2) : at(2, 0), abs(b45));
    t[2] = mix(at(2, 2), pos ? at(1, 3) : at(3, 1), abs(b45));
    t[4] = mix(at(3, 3), pos ? at(2, 4) : at(4, 2), abs(b45));
    t[6] = mix(at(4, 4), pos ? at(3, 5) : at(5, 3), abs(b45));
    float p45 = fx + fy;
    if (p45 >= 1.0) {
      f += evalPoly6(t[1], t[2], t[3], t[4], t[5], t[6], int((p45 - 1.0) * 64.0)) * w.z;
    } else {
      f += evalPoly6(t[0], t[1], t[2], t[3], t[4], t[5], int(p45 * 64.0)) * w.z;
    }
  }
  if (w.w > 0.0) {
    float b135 = 0.5 * (fx + fy);
    float t[7];
    t[1] = mix(at(3, 1), at(4, 2), b135);
    t[3] = mix(at(2, 2), at(3, 3), b135);
    t[5] = mix(at(1, 3), at(2, 4), b135);
    b135 -= 0.5;
    bool pos = b135 >= 0.0;
    t[0] = mix(at(4, 1), pos ? at(5, 2) : at(3, 0), abs(b135));
    t[2] = mix(at(3, 2), pos ? at(4, 3) : at(2, 1), abs(b135));
    t[4] = mix(at(2, 3), pos ? at(3, 4) : at(1, 2), abs(b135));
    t[6] = mix(at(1, 4), pos ? at(2, 5) : at(0, 3), abs(b135));
    float p135 = 1.0 + (fx - fy);
    if (p135 >= 1.0) {
      f += evalPoly6(t[1], t[2], t[3], t[4], t[5], t[6], int((p135 - 1.0) * 64.0)) * w.w;
    } else {
      f += evalPoly6(t[0], t[1], t[2], t[3], t[4], t[5], int(p135 * 64.0)) * w.w;
    }
  }
  return f;
}
void main() {
  vec2 src = gl_FragCoord.xy * u_scale - 0.5;
  vec2 fl = floor(src);
  float fx = src.x - fl.x;
  float fy = src.y - fl.y;
  int fxi = min(int(fx * 64.0), 63);
  int fyi = min(int(fy * 64.0), 63);
  ivec2 corner = ivec2(fl) - 2;
  // P[行 i][列 j]：行是 y、列是 x，与原版的 p[i][j] 一致。
  for (int i = 0; i < 6; i++) {
    for (int j = 0; j < 6; j++) P[i * 6 + j] = guideOf(fetchClamped(u_src, corner + ivec2(j, i)));
  }
  vec4 e00 = getEdgeMap(1, 1);
  vec4 e01 = getEdgeMap(1, 2);
  vec4 e10 = getEdgeMap(2, 1);
  vec4 e11 = getEdgeMap(2, 2);
  vec4 w = mix(mix(e00, e01, fx), mix(e10, e11, fx), fy);
  float baseWeight = 1.0 - w.x - w.y - w.z - w.w;
  float opY = filterNormal(fxi, fyi) * baseWeight + addDirFilters(fx, fy, fxi, fyi, w);
  vec2 srcSize = vec2(textureSize(u_src, 0));
  vec4 op = legal(textureLod(u_src, (src + 0.5) / srcSize, 0.0));
  float corr = opY - guideOf(op);
  out_color = legal(applyGuideDelta(op, corr));
}`

/**
 * TAA 合成：按运动向量取历史（Catmull-Rom），夹在当前帧 3×3 邻域的范围内（预乘 RGBA 各通道），再与当前帧混合。
 * 速度目标里存的是按覆盖度加权的运动向量（xy·a，a），除以 a 得到这个像素上各层的覆盖度加权平均运动。
 */
const TAA_FS = `#version 300 es
precision highp float;
uniform sampler2D u_current;
uniform sampler2D u_velocity;
uniform sampler2D u_history;
uniform float u_blend;
uniform float u_has_history;
uniform float u_motion_scale;
uniform float u_variance;
out vec4 out_color;
${LEGAL}
vec4 historyAt(vec2 pos) {
  vec2 size = vec2(textureSize(u_history, 0));
  vec2 samplePos = pos;
  vec2 texPos1 = floor(samplePos - 0.5) + 0.5;
  vec2 f = samplePos - texPos1;
  vec2 w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
  vec2 w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
  vec2 w2 = f * (0.5 + f * (2.0 - 1.5 * f));
  vec2 w3 = f * f * (-0.5 + 0.5 * f);
  vec2 w12 = w1 + w2;
  vec2 t0 = (texPos1 - 1.0) / size;
  vec2 t3 = (texPos1 + 2.0) / size;
  vec2 t12 = (texPos1 + w2 / w12) / size;
  return textureLod(u_history, vec2(t0.x, t0.y), 0.0) * w0.x * w0.y
    + textureLod(u_history, vec2(t12.x, t0.y), 0.0) * w12.x * w0.y
    + textureLod(u_history, vec2(t3.x, t0.y), 0.0) * w3.x * w0.y
    + textureLod(u_history, vec2(t0.x, t12.y), 0.0) * w0.x * w12.y
    + textureLod(u_history, vec2(t12.x, t12.y), 0.0) * w12.x * w12.y
    + textureLod(u_history, vec2(t3.x, t12.y), 0.0) * w3.x * w12.y
    + textureLod(u_history, vec2(t0.x, t3.y), 0.0) * w0.x * w3.y
    + textureLod(u_history, vec2(t12.x, t3.y), 0.0) * w12.x * w3.y
    + textureLod(u_history, vec2(t3.x, t3.y), 0.0) * w3.x * w3.y;
}
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec4 c = fetchClamped(u_current, p);
  vec4 lo = c;
  vec4 hi = c;
  vec4 m1 = c;
  vec4 m2 = c * c;
  // 速度取 3×3 里覆盖度最大的那个（前景优先），减少轮廓上的拖影。
  vec4 vel = fetchClamped(u_velocity, p);
  for (int y = -1; y <= 1; y++) {
    for (int x = -1; x <= 1; x++) {
      if (x == 0 && y == 0) continue;
      vec4 n = fetchClamped(u_current, p + ivec2(x, y));
      lo = min(lo, n);
      hi = max(hi, n);
      m1 += n;
      m2 += n * n;
      vec4 v = fetchClamped(u_velocity, p + ivec2(x, y));
      if (v.a > vel.a + 0.05) vel = v;
    }
  }
  if (u_variance > 0.5) {
    vec4 mean = m1 / 9.0;
    vec4 sigma = sqrt(max(m2 / 9.0 - mean * mean, 0.0));
    lo = max(lo, mean - sigma);
    hi = min(hi, mean + sigma);
  }
  vec2 motion = (vel.a > 0.002 ? vel.xy / vel.a : vec2(0.0)) * u_motion_scale;
  vec4 h = historyAt(gl_FragCoord.xy - motion);
  h = clamp(h, lo, hi);
  float blend = u_has_history > 0.5 ? u_blend : 1.0;
  out_color = legal(mix(h, c, blend));
}`

const VELOCITY_FS = `#version 300 es
precision highp float;
uniform sampler2D u_src;
out vec4 out_color;
void main() {
  vec4 v = texelFetch(u_src, ivec2(gl_FragCoord.xy), 0);
  vec2 m = v.a > 0.002 ? v.xy / v.a : vec2(0.0);
  out_color = vec4(clamp(m / 8.0 + 0.5, 0.0, 1.0), clamp(v.a, 0.0, 1.0), 1.0);
}`

const COPY_FS = `#version 300 es
precision highp float;
uniform sampler2D u_src;
out vec4 out_color;
void main() { out_color = texelFetch(u_src, ivec2(gl_FragCoord.xy), 0); }`

// ---------------------------------------------------------------------------------------------------------------

interface PassProgram {
  program: WebGLProgram
  at: Map<string, WebGLUniformLocation | null>
}

function compile(gl: WebGL2RenderingContext, fs: string): PassProgram {
  const make = (type: number, src: string) => {
    const s = gl.createShader(type)!
    gl.shaderSource(s, src)
    gl.compileShader(s)
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(`atlas sampling shader: ${gl.getShaderInfoLog(s)}`)
    return s
  }
  const program = gl.createProgram()!
  const v = make(gl.VERTEX_SHADER, FULLSCREEN_VS)
  const f = make(gl.FRAGMENT_SHADER, fs)
  gl.attachShader(program, v)
  gl.attachShader(program, f)
  gl.linkProgram(program)
  gl.deleteShader(v)
  gl.deleteShader(f)
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(`atlas sampling link: ${gl.getProgramInfoLog(program)}`)
  return { program, at: new Map() }
}

function loc(gl: WebGL2RenderingContext, p: PassProgram, name: string): WebGLUniformLocation | null {
  if (!p.at.has(name)) p.at.set(name, gl.getUniformLocation(p.program, name))
  return p.at.get(name) ?? null
}

interface Target {
  width: number
  height: number
  framebuffer: WebGLFramebuffer
  texture: WebGLTexture
  /** 多重采样或带模板的绘制缓冲（画人物用）；没有就直接画进 texture。 */
  msaa: WebGLFramebuffer | null
  renderbuffers: WebGLRenderbuffer[]
  velocity: WebGLTexture | null
}

function texture2d(gl: WebGL2RenderingContext, w: number, h: number, internal: number, format: number, type: number, filter: number): WebGLTexture {
  const t = gl.createTexture()!
  gl.bindTexture(gl.TEXTURE_2D, t)
  gl.texImage2D(gl.TEXTURE_2D, 0, internal, w, h, 0, format, type, null)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
  return t
}

/** 画人物的离屏目标：带模板（渲染器要用），可选 4× 多重采样（与画布的 antialias 一致），可选速度附件（TAA）。 */
function figureTarget(gl: WebGL2RenderingContext, w: number, h: number, msaa: boolean, velocity: boolean): Target {
  const texture = texture2d(gl, w, h, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, gl.LINEAR)
  const framebuffer = gl.createFramebuffer()!
  gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer)
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0)
  const renderbuffers: WebGLRenderbuffer[] = []
  let draw: WebGLFramebuffer | null = null
  let vel: WebGLTexture | null = null
  if (msaa) {
    const samples = Math.min(4, gl.getParameter(gl.MAX_SAMPLES) as number)
    const color = gl.createRenderbuffer()!
    gl.bindRenderbuffer(gl.RENDERBUFFER, color)
    gl.renderbufferStorageMultisample(gl.RENDERBUFFER, samples, gl.RGBA8, w, h)
    const ds = gl.createRenderbuffer()!
    gl.bindRenderbuffer(gl.RENDERBUFFER, ds)
    gl.renderbufferStorageMultisample(gl.RENDERBUFFER, samples, gl.DEPTH24_STENCIL8, w, h)
    draw = gl.createFramebuffer()!
    gl.bindFramebuffer(gl.FRAMEBUFFER, draw)
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, color)
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_STENCIL_ATTACHMENT, gl.RENDERBUFFER, ds)
    renderbuffers.push(color, ds)
  } else {
    const ds = gl.createRenderbuffer()!
    gl.bindRenderbuffer(gl.RENDERBUFFER, ds)
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH24_STENCIL8, w, h)
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_STENCIL_ATTACHMENT, gl.RENDERBUFFER, ds)
    renderbuffers.push(ds)
    if (velocity) {
      const float = gl.getExtension('EXT_color_buffer_float')
      vel = float
        ? texture2d(gl, w, h, gl.RGBA16F, gl.RGBA, gl.HALF_FLOAT, gl.NEAREST)
        : texture2d(gl, w, h, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, gl.NEAREST)
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT1, gl.TEXTURE_2D, vel, 0)
      gl.drawBuffers([gl.COLOR_ATTACHMENT0, gl.COLOR_ATTACHMENT1])
    }
  }
  gl.bindRenderbuffer(gl.RENDERBUFFER, null)
  gl.bindFramebuffer(gl.FRAMEBUFFER, null)
  return { width: w, height: h, framebuffer, texture, msaa: draw, renderbuffers, velocity: vel }
}

function plainTarget(gl: WebGL2RenderingContext, w: number, h: number, half: boolean): Target {
  const float = half && gl.getExtension('EXT_color_buffer_float')
  const texture = float
    ? texture2d(gl, w, h, gl.RGBA16F, gl.RGBA, gl.HALF_FLOAT, gl.LINEAR)
    : texture2d(gl, w, h, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, gl.LINEAR)
  const framebuffer = gl.createFramebuffer()!
  gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer)
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0)
  gl.bindFramebuffer(gl.FRAMEBUFFER, null)
  return { width: w, height: h, framebuffer, texture, msaa: null, renderbuffers: [], velocity: null }
}

function dropTarget(gl: WebGL2RenderingContext, t: Target | null): void {
  if (!t) return
  gl.deleteFramebuffer(t.framebuffer)
  if (t.msaa) gl.deleteFramebuffer(t.msaa)
  gl.deleteTexture(t.texture)
  if (t.velocity) gl.deleteTexture(t.velocity)
  for (const r of t.renderbuffers) gl.deleteRenderbuffer(r)
}

/** Halton(2, 3) 前 8 个点，减 0.5：TAA 的亚像素抖动。 */
const JITTER: readonly (readonly [number, number])[] = [
  [0.5, 0.333333], [0.25, 0.666667], [0.75, 0.111111], [0.125, 0.444444],
  [0.625, 0.777778], [0.375, 0.222222], [0.875, 0.555556], [0.0625, 0.888889],
].map(([x, y]) => [x - 0.5, y - 0.5] as const)

/**
 * 一帧的后处理：把人物改画到离屏目标（renderer、手臂、眼白遮罩等照旧"画到画布"，画布在这一帧里被换成离屏目标），
 * 画完再经后处理画到画布。试验用的偷换：bindFramebuffer(null) 与 drawingBufferWidth/Height 在这一帧里指向离屏目标；
 * 真要上线应当把"人物的目标"当参数传下去。
 */
export class AtlasSamplingPasses {
  private figure: Target | null = null
  private figureKey = ''
  private intermediate: Target | null = null
  private history: [Target | null, Target | null] = [null, null]
  private historyIndex = 0
  private hasHistory = false
  private frameIndex = 0
  private readonly programs = new Map<string, PassProgram>()
  private vao: WebGLVertexArrayObject | null = null
  private active: { pass: AtlasPostPass; width: number; height: number } | null = null

  constructor(private readonly gl: WebGL2RenderingContext) {}

  /** 本帧 TAA 的抖动（缓冲像素），不开 TAA 时为 0。 */
  jitter(scale = 1): readonly [number, number] {
    if (this.active?.pass !== 'taa') return [0, 0]
    const [x, y] = JITTER[this.frameIndex % JITTER.length]
    return [x * scale, y * scale]
  }

  /** 离屏目标的尺寸（开了后处理时）；否则 null。 */
  size(): readonly [number, number] | null {
    return this.active ? [this.active.width, this.active.height] : null
  }

  begin(plan: AtlasSamplingPlan): void {
    const gl = this.gl
    if (plan.pass === 'none') {
      this.active = null
      return
    }
    const bw = gl.drawingBufferWidth
    const bh = gl.drawingBufferHeight
    const w = Math.max(1, Math.round(bw * plan.renderScale))
    const h = Math.max(1, Math.round(bh * plan.renderScale))
    const taa = plan.pass === 'taa'
    const key = `${w}x${h}|${taa}`
    if (key !== this.figureKey) {
      dropTarget(gl, this.figure)
      this.figure = figureTarget(gl, w, h, !taa, taa)
      this.figureKey = key
      this.hasHistory = false
    }
    if (!taa) this.hasHistory = false
    this.active = { pass: plan.pass, width: w, height: h }
    redirect(gl, this.figure!.msaa ?? this.figure!.framebuffer, w, h)
  }

  /** 画完人物：解开偷换，做后处理，画到画布。 */
  end(options: Readonly<AtlasSamplingOptions>): void {
    const active = this.active
    if (!active) return
    const gl = this.gl
    release(gl)
    const fig = this.figure!
    if (fig.msaa) {
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, fig.msaa)
      gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, fig.framebuffer)
      gl.blitFramebuffer(0, 0, fig.width, fig.height, 0, 0, fig.width, fig.height, gl.COLOR_BUFFER_BIT, gl.NEAREST)
    }
    const bw = gl.drawingBufferWidth
    const bh = gl.drawingBufferHeight
    const blend = gl.isEnabled(gl.BLEND)
    const stencil = gl.isEnabled(gl.STENCIL_TEST)
    gl.disable(gl.BLEND)
    gl.disable(gl.STENCIL_TEST)
    gl.colorMask(true, true, true, true)
    this.vao ??= gl.createVertexArray()
    gl.bindVertexArray(this.vao)
    const scale: [number, number] = [fig.width / bw, fig.height / bh]
    if (active.pass === 'sharpen') {
      this.run('sharpen', SHARPEN_FS, null, bw, bh, fig.texture, (p) => gl.uniform1f(loc(gl, p, 'u_amount'), options.sharpen))
    } else if (active.pass === 'easuRcas') {
      const mid = this.ensureIntermediate(bw, bh)
      this.run('easu', EASU_FS, mid.framebuffer, bw, bh, fig.texture, (p) => gl.uniform2f(loc(gl, p, 'u_scale'), scale[0], scale[1]))
      this.run('rcas', RCAS_FS, null, bw, bh, mid.texture, (p) => gl.uniform1f(loc(gl, p, 'u_sharpness'), 2 ** -options.rcasStops))
    } else if (active.pass === 'gsr') {
      this.run('gsr', GSR_FS, null, bw, bh, fig.texture, (p) => gl.uniform2f(loc(gl, p, 'u_scale'), scale[0], scale[1]))
    } else if (active.pass === 'nis') {
      this.run('nis', NIS_FS, null, bw, bh, fig.texture, (p) => gl.uniform2f(loc(gl, p, 'u_scale'), scale[0], scale[1]))
    } else if (active.pass === 'taa') {
      const read = this.ensureHistory(bw, bh, this.historyIndex)
      const write = this.ensureHistory(bw, bh, 1 - this.historyIndex)
      const p = this.program('taa', TAA_FS)
      gl.useProgram(p.program)
      gl.bindFramebuffer(gl.FRAMEBUFFER, write.framebuffer)
      gl.viewport(0, 0, bw, bh)
      this.bindUnit(0, fig.texture, p, 'u_current')
      this.bindUnit(1, fig.velocity!, p, 'u_velocity')
      this.bindUnit(2, read.texture, p, 'u_history')
      gl.uniform1f(loc(gl, p, 'u_blend'), options.taaBlend)
      gl.uniform1f(loc(gl, p, 'u_motion_scale'), options.taaMotion ? 1 : 0)
      gl.uniform1f(loc(gl, p, 'u_variance'), options.taaClamp === 'variance' ? 1 : 0)
      gl.uniform1f(loc(gl, p, 'u_has_history'), this.hasHistory ? 1 : 0)
      gl.drawArrays(gl.TRIANGLES, 0, 3)
      if (options.taaShowVelocity) this.run('velocity', VELOCITY_FS, null, bw, bh, fig.velocity!, () => {})
      else this.run('copy', COPY_FS, null, bw, bh, write.texture, () => {})
      for (const unit of [1, 2]) {
        gl.activeTexture(gl.TEXTURE0 + unit)
        gl.bindTexture(gl.TEXTURE_2D, null)
      }
      this.historyIndex = 1 - this.historyIndex
      this.hasHistory = true
      this.frameIndex += 1
    }
    gl.bindVertexArray(null)
    gl.activeTexture(gl.TEXTURE0)
    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    gl.viewport(0, 0, bw, bh)
    if (blend) gl.enable(gl.BLEND)
    if (stencil) gl.enable(gl.STENCIL_TEST)
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
    this.active = null
  }

  /** 历史作废（换装、尺寸变了、跳帧）。 */
  resetHistory(): void {
    this.hasHistory = false
  }

  dispose(): void {
    const gl = this.gl
    dropTarget(gl, this.figure)
    dropTarget(gl, this.intermediate)
    dropTarget(gl, this.history[0])
    dropTarget(gl, this.history[1])
    for (const p of this.programs.values()) gl.deleteProgram(p.program)
    if (this.vao) gl.deleteVertexArray(this.vao)
    this.programs.clear()
    this.figure = this.intermediate = null
    this.history = [null, null]
  }

  private program(name: string, fs: string): PassProgram {
    let p = this.programs.get(name)
    if (!p) this.programs.set(name, p = compile(this.gl, fs))
    return p
  }

  private bindUnit(unit: number, texture: WebGLTexture, p: PassProgram, name: string): void {
    const gl = this.gl
    gl.activeTexture(gl.TEXTURE0 + unit)
    gl.bindTexture(gl.TEXTURE_2D, texture)
    gl.uniform1i(loc(gl, p, name), unit)
  }

  private run(name: string, fs: string, into: WebGLFramebuffer | null, w: number, h: number, src: WebGLTexture, set: (p: PassProgram) => void): void {
    const gl = this.gl
    const p = this.program(name, fs)
    gl.useProgram(p.program)
    gl.bindFramebuffer(gl.FRAMEBUFFER, into)
    gl.viewport(0, 0, w, h)
    this.bindUnit(0, src, p, 'u_src')
    set(p)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
  }

  private ensureIntermediate(w: number, h: number): Target {
    const t = this.intermediate
    if (t && t.width === w && t.height === h) return t
    dropTarget(this.gl, t)
    return this.intermediate = plainTarget(this.gl, w, h, false)
  }

  private ensureHistory(w: number, h: number, i: number): Target {
    const t = this.history[i]
    if (t && t.width === w && t.height === h) return t
    dropTarget(this.gl, t)
    this.hasHistory = false
    return this.history[i] = plainTarget(this.gl, w, h, true)
  }
}

// ---------------------------------------------------------------------------------------------------------------
// 偷换画布：这一帧里 bindFramebuffer(null) 指向离屏目标，drawingBufferWidth/Height 是离屏尺寸。

interface Redirected {
  bind: WebGL2RenderingContext['bindFramebuffer']
}

const redirected = new WeakMap<WebGL2RenderingContext, Redirected>()

function redirect(gl: WebGL2RenderingContext, target: WebGLFramebuffer, w: number, h: number): void {
  const proto = Object.getPrototypeOf(gl) as WebGL2RenderingContext
  const bind = proto.bindFramebuffer
  redirected.set(gl, { bind })
  Object.defineProperty(gl, 'bindFramebuffer', {
    configurable: true,
    writable: true,
    value: (kind: number, fb: WebGLFramebuffer | null) => bind.call(gl, kind, fb ?? target),
  })
  Object.defineProperty(gl, 'drawingBufferWidth', { configurable: true, get: () => w })
  Object.defineProperty(gl, 'drawingBufferHeight', { configurable: true, get: () => h })
  bind.call(gl, gl.FRAMEBUFFER, target)
  gl.viewport(0, 0, w, h)
}

function release(gl: WebGL2RenderingContext): void {
  if (!redirected.has(gl)) return
  redirected.delete(gl)
  delete (gl as { bindFramebuffer?: unknown }).bindFramebuffer
  delete (gl as { drawingBufferWidth?: unknown }).drawingBufferWidth
  delete (gl as { drawingBufferHeight?: unknown }).drawingBufferHeight
}
