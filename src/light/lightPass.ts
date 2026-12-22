import type { Anime25DFrameWork } from '../player/performanceTelemetry'
import type { FigureLight, ResolvedFigureLight } from './light'
import { easeFigureLight, FIGURE_BOKEH_COUNT, FIGURE_BOKEH_PEAK, FIGURE_CAST_STEPS, FIGURE_CASTER_HEIGHT, FIGURE_CLEAR_ABOUT, FIGURE_CLEAR_HEIGHT, FIGURE_CLEAR_LEVEL, FIGURE_DUST_COUNT, FIGURE_DUST_PEAK, FIGURE_HAIR_ABOUT, FIGURE_HAIR_HEIGHT, FIGURE_HAIR_OVER, FIGURE_KEY_REACH, FIGURE_LIGHT_HEIGHT, FIGURE_SKIN_HEIGHT, FIGURE_SURFACE_ACROSS, FIGURE_SURFACE_FORM, figureAtmosphere, figureLightIsOff, resolveFigureLight } from './light'

/** Mip levels of the frame's copy: the blur reaches 2^(LEVELS-1) buffer pixels. */
const LEVELS = 7
/** A number as a GLSL float literal, exactly as JavaScript prints it. */
const glslFloat = (value: number): string => Number.isInteger(value) ? value.toFixed(1) : String(value)

const VERTEX = `#version 300 es
void main() {
  gl_Position = vec4(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0, 0.0, 1.0);
}`

// figureLightPixel (light.ts) and figureAtmosphereBehind, per pixel; docs/light.md writes both out.
const FRAGMENT = `#version 300 es
precision highp float;
uniform sampler2D u_frame;
uniform vec2 u_size;
uniform vec2 u_toward;
uniform vec4 u_key;
uniform vec3 u_key_color;
uniform vec3 u_key_shadow_color;
uniform vec2 u_key_reach;
uniform sampler2D u_surface;
uniform vec4 u_shadow;
uniform vec4 u_style;
uniform vec2 u_hair;
uniform vec3 u_hair_color;
uniform vec4 u_rim;
uniform vec3 u_rim_color;
uniform vec3 u_glow;
uniform vec3 u_glow_color;
uniform vec4 u_grade;
uniform vec2 u_atmosphere;
uniform vec3 u_atmosphere_color;
uniform vec3 u_atmosphere_accent;
uniform vec4 u_bokeh[${FIGURE_BOKEH_COUNT}];
uniform float u_bokeh_hue[${FIGURE_BOKEH_COUNT}];
uniform vec4 u_dust[${FIGURE_DUST_COUNT}];
uniform float u_dust_hue[${FIGURE_DUST_COUNT}];
out vec4 out_color;

const vec3 LUMA = vec3(0.2126, 0.7152, 0.0722);

// Coverage blurred over about a texel of mip level lod: four taps of it, half a texel out each way.
float coverage(vec2 at, float lod) {
  vec2 d = exp2(lod) * 0.5 / u_size;
  return 0.25 * (textureLod(u_frame, at + vec2(d.x, d.y), lod).a
    + textureLod(u_frame, at + vec2(-d.x, d.y), lod).a
    + textureLod(u_frame, at + vec2(d.x, -d.y), lod).a
    + textureLod(u_frame, at + vec2(-d.x, -d.y), lod).a);
}

// A height of the surface as filtered: its premultiplied blue over its alpha, 0 where there is next to none.
float height_of(vec4 q) {
  return q.a > 0.02 ? q.b / q.a : 0.0;
}

// The height at a point as an arm may have it: where the surface is flat, as an arm is laid on it. A lock of hair drawn
// larger than its atlas has it (Catmull-Rom) reads as high at its edge, but is rounded there; nearly clear, any may.
float arm_at(vec2 there) {
  vec4 q = textureLod(u_surface, there, 0.0);
  return q.a > 0.5 && all(lessThan(abs(q.rg / q.a - 0.5), vec2(0.01))) ? q.b / q.a : 0.0;
}

// How much of hair the surface is at a point, blurred.
float hair_at(vec2 there) {
  float height = height_of(textureLod(u_surface, there, 2.5));
  float hair = smoothstep(${glslFloat(FIGURE_HAIR_HEIGHT[0])}, ${glslFloat(FIGURE_HAIR_HEIGHT[1])}, height);
  if (hair <= 0.0) return 0.0;
  // Up to hair's height and no further: what stands above it (a modelled arm) is no hair, and casts no hair's shadow.
  // Its blurred edge goes down through hair's height, so the heights about it are looked at unblurred.
  float most = max(height, arm_at(there));
  for (int k = 0; k < 4; k++) {
    vec2 way = vec2(k < 2 ? 1.0 : -1.0, k % 2 == 0 ? 1.0 : -1.0) * ${glslFloat(FIGURE_HAIR_ABOUT)};
    most = max(most, arm_at(there + way / u_size));
  }
  return hair * (1.0 - smoothstep(${glslFloat(FIGURE_HAIR_OVER[0])}, ${glslFloat(FIGURE_HAIR_OVER[1])}, most));
}

vec4 over(vec4 back, float hue, float a) {
  vec3 c = mix(u_atmosphere_color, u_atmosphere_accent, hue);
  return vec4(c * a + back.rgb * (1.0 - a), a + back.a * (1.0 - a));
}

vec4 behind(vec2 p) {
  vec4 back = vec4(0.0);
  if (u_atmosphere.x > 0.0) {
    for (int i = 0; i < ${FIGURE_BOKEH_COUNT}; i++) {
      vec4 s = u_bokeh[i];
      float d = length(p - s.xy) / s.z;
      back = over(back, u_bokeh_hue[i], s.w * u_atmosphere.x * ${glslFloat(FIGURE_BOKEH_PEAK)} * (1.0 - smoothstep(0.35, 1.0, d)) * (0.85 + 0.15 * smoothstep(0.55, 0.95, d)));
    }
  }
  if (u_atmosphere.y > 0.0) {
    for (int i = 0; i < ${FIGURE_DUST_COUNT}; i++) {
      vec4 s = u_dust[i];
      back = over(back, u_dust_hue[i], s.w * u_atmosphere.y * ${glslFloat(FIGURE_DUST_PEAK)} * (1.0 - smoothstep(0.0, 1.0, length(p - s.xy) / s.z)));
    }
  }
  return back;
}

void main() {
  vec2 uv = gl_FragCoord.xy / u_size;
  vec4 figure = texelFetch(u_frame, ivec2(gl_FragCoord.xy), 0);
  vec3 straight = figure.a > 0.0 ? figure.rgb / figure.a : vec3(0.0);
  if (u_grade.w > 0.0) {
    float before = dot(straight, LUMA);
    vec3 tinted = straight * u_grade.rgb;
    float after = dot(tinted, LUMA);
    tinted = min(vec3(1.0), tinted * (after > 1e-4 ? before / after : 1.0));
    straight += (tinted - straight) * u_grade.w;
  }
  if (u_key.x > 0.0 || u_key.y > 0.0) {
    vec2 o = u_key_reach.x / u_size;
    float lod = u_key_reach.y;
    // One sample each way: at this level a texel is about half the reach, and filtering between texels blurs it over
    // about the reach.
    vec2 slope = vec2(textureLod(u_frame, uv + vec2(o.x, 0.0), lod).a - textureLod(u_frame, uv - vec2(o.x, 0.0), lod).a,
      textureLod(u_frame, uv + vec2(0.0, o.y), lod).a - textureLod(u_frame, uv - vec2(0.0, o.y), lod).a);
    float across = clamp(dot(uv - 0.5, u_toward) * u_key.z, -1.0, 1.0);
    float facing = clamp(-dot(slope, u_toward) * 1.5, -1.0, 1.0);
    float t = clamp(across + facing * u_key.w, -1.0, 1.0);
    float cast_shade = 0.0;
    float hair_shade = 0.0;
    if (u_shadow.x > 0.0) {
      // The figure's surface at the pixel, drawn from the package's light atlas: normal xy, height, premultiplied.
      vec4 s = texelFetch(u_surface, ivec2(gl_FragCoord.xy), 0);
      if (s.a > 0.02) {
        vec2 nxy = (s.rg / s.a) * 2.0 - 1.0;
        nxy.y = -nxy.y;
        vec3 n = normalize(vec3(nxy, sqrt(max(0.0, 1.0 - dot(nxy, nxy))) + 0.05));
        vec3 L = normalize(vec3(u_toward, u_shadow.w));
        float form = clamp((dot(n, L) - L.z) * 1.8, -1.0, 1.0);
        float h0 = s.b / s.a;
        float skin = 1.0 - smoothstep(${glslFloat(FIGURE_SKIN_HEIGHT[0])}, ${glslFloat(FIGURE_SKIN_HEIGHT[1])}, h0);
        float shade = 0.0;
        for (int i = 1; i <= ${FIGURE_CAST_STEPS}; i++) {
          float f = float(i) / ${FIGURE_CAST_STEPS}.0;
          // On skin the heights are read unblurred: blurred, hair's height mixed with the skin's passes for a collar's.
          vec2 there = uv + u_toward * (u_shadow.y * f) / u_size;
          float hq = height_of(textureLod(u_surface, there, (0.5 + 2.5 * f) * (1.0 - skin)));
          float most = hq;
          if (skin > 0.0 && hq - h0 - u_shadow.z * f > 0.03) {
            // Hair's soft edge over a garment reads as some height between the two, a collar's: what is about it tells.
            vec2 o = vec2(max(1.0, u_size.y / 1000.0)) / u_size;
            for (int k = 0; k < 8; k++) {
              vec2 way = k < 4 ? vec2(k < 2 ? 1.0 : -1.0, k % 2 == 0 ? 1.0 : -1.0) : vec2(k < 6 ? 2.5 : 0.0, k < 6 ? 0.0 : 2.5) * (k % 2 == 0 ? 1.0 : -1.0);
              most = max(most, height_of(textureLod(u_surface, there + o * way, 0.0)));
            }
          }
          // On skin, only what stands a little above it casts (a chin, a collar): hair, and its soft edges, are left
          // to the hair's own shadow.
          shade = max(shade, smoothstep(0.03, 0.09, hq - h0 - u_shadow.z * f) * (1.0 - 0.6 * f) * (1.0 - skin * smoothstep(${glslFloat(FIGURE_CASTER_HEIGHT[0])}, ${glslFloat(FIGURE_CASTER_HEIGHT[1])}, most)));
        }
        if (u_hair.x > 0.0) {
          vec2 moved = u_toward * u_hair.y / u_size;
          // Faint, thin and soft, as hair's shadow on a face is: the two taps' mean, so it thins out toward its far edge.
          hair_shade = 0.5 * (hair_at(uv + moved * 0.5) + hair_at(uv + moved)) * skin * u_hair.x;
        }
        // u_style: how much the form counts, how much it falls into flat bands (cel), how much of across stays.
        // What stands clear of the figure (a modelled arm) is out of the light's fall across the canvas.
        float clear = smoothstep(${glslFloat(FIGURE_CLEAR_HEIGHT[0])}, ${glslFloat(FIGURE_CLEAR_HEIGHT[1])}, h0);
        if (clear > 0.0) {
          // And about the pixel too: the edge of one layer over another can read as high, a pixel or two wide.
          vec4 about = textureLod(u_surface, uv, ${FIGURE_CLEAR_LEVEL}.0);
          clear *= smoothstep(${glslFloat(FIGURE_CLEAR_ABOUT[0])}, ${glslFloat(FIGURE_CLEAR_ABOUT[1])}, about.a > 0.02 ? about.b / about.a : 0.0);
        }
        t = clamp(across * u_style.z * (1.0 - clear) + form * u_key.w * u_style.x, -1.0, 1.0);
        cast_shade = shade * u_shadow.x;
      }
    }
    float band = smoothstep(0.18, 0.3, t) - smoothstep(0.18, 0.3, -t);
    t = mix(t, band * 0.8, u_style.y);
    t = mix(t, min(t, -0.8), cast_shade);
    vec3 lit = straight * (1.0 + u_key_color * u_key.x * max(t, 0.0) - (1.0 - u_key_shadow_color) * u_key.y * max(-t, 0.0));
    vec3 rolled = mix(lit, 0.75 + 0.25 * (1.0 - exp(-(lit - 0.75) / 0.25)), step(0.75, lit));
    straight = mix(lit, max(straight, rolled), step(straight, lit));
    straight *= mix(vec3(1.0), u_hair_color, hair_shade);
  }
  if (u_rim.x > 0.0) {
    float toward = coverage(uv + u_toward * u_rim.y / u_size, u_rim.w);
    float near = coverage(uv, u_rim.w);
    float facing = 1.0 - toward;
    float around_ = clamp(2.0 * (1.0 - near), 0.0, 1.0);
    float rim = u_rim.x * (facing + (around_ - facing) * u_rim.z);
    straight = 1.0 - (1.0 - straight) * (1.0 - u_rim_color * rim);
  }
  float glow = u_glow.x > 0.0 ? u_glow.x * coverage(uv, u_glow.z) * (1.0 - figure.a) : 0.0;
  vec4 back = vec4(0.0);
  float under = 1.0 - glow;
  if (u_atmosphere.x > 0.0 || u_atmosphere.y > 0.0) {
    back = behind(gl_FragCoord.xy);
    // The atmosphere keeps its distance from the outline.
    under *= 1.0 - min(1.0, 2.0 * textureLod(u_frame, uv, ${LEVELS - 1}.0).a);
  }
  vec3 around = u_glow_color * glow + back.rgb * under;
  out_color = vec4(straight * figure.a + around * (1.0 - figure.a), figure.a + (glow + back.a * under) * (1.0 - figure.a));
}`

interface LightProgram {
  program: WebGLProgram
  vao: WebGLVertexArrayObject
  at: Record<string, WebGLUniformLocation | null>
}

const UNIFORMS = ['u_hair', 'u_hair_color', 'u_style', 'u_surface', 'u_shadow', 'u_frame', 'u_size', 'u_toward', 'u_key', 'u_key_color', 'u_key_shadow_color', 'u_key_reach', 'u_rim', 'u_rim_color', 'u_glow', 'u_glow_color', 'u_grade', 'u_atmosphere', 'u_atmosphere_color', 'u_atmosphere_accent', 'u_bokeh[0]', 'u_bokeh_hue[0]', 'u_dust[0]', 'u_dust_hue[0]'] as const

/**
 * The figure's light (light.ts) over a frame already drawn: the frame is copied out of the canvas, its coverage
 * blurred by mipmapping, and the lit frame written back over it in one full-canvas pass. Nothing is compiled,
 * allocated or sent to the GPU until a light is asked for; a light eased all the way out sends nothing again.
 */
export class FigureLighting {
  private target: ResolvedFigureLight = resolveFigureLight(null)
  private readonly current: ResolvedFigureLight = resolveFigureLight(null)
  private gpu: LightProgram | null = null
  private failed = false
  /** The canvas size a copy of the frame could not be made at: not tried again until the size changes. */
  private copyFailed: { width: number, height: number } | null = null
  private copy: { texture: WebGLTexture, framebuffer: WebGLFramebuffer, width: number, height: number } | null = null
  private readonly bokeh = new Float32Array(FIGURE_BOKEH_COUNT * 4)
  private readonly dust = new Float32Array(FIGURE_DUST_COUNT * 4)
  private readonly bokehHue = new Float32Array(FIGURE_BOKEH_COUNT)
  private readonly dustHue = new Float32Array(FIGURE_DUST_COUNT)

  /** The package's light atlas, and the frame last drawn from it: the figure's surface, for the light to read. */
  private surfaceAtlas: WebGLTexture | null = null
  private surface: { texture: WebGLTexture, framebuffer: WebGLFramebuffer, stencil: WebGLRenderbuffer | null, width: number, height: number } | null = null
  /** Whether the surface was kept anew since its mip levels were last made. */
  private surfaceFresh = false

  /** Takes the package's light atlas (null: none), letting go of the one before and of the surface drawn from it. */
  setAtlas(gl: WebGL2RenderingContext, atlas: WebGLTexture | null): void {
    if (this.surfaceAtlas) gl.deleteTexture(this.surfaceAtlas)
    this.surfaceAtlas = atlas
    this.dropSurface(gl)
  }

  private dropSurface(gl: WebGL2RenderingContext): void {
    if (!this.surface) return
    gl.deleteTexture(this.surface.texture)
    gl.deleteFramebuffer(this.surface.framebuffer)
    gl.deleteRenderbuffer(this.surface.stencil)
    this.surface = null
  }

  /** The light atlas to draw the figure's surface from before its colours, while a light that reads it is on. */
  surfaceFor(): WebGLTexture | null {
    return this.surfaceAtlas && (this.current.keyStrength > 0 || this.current.keyShadow > 0) ? this.surfaceAtlas : null
  }

  /** Keeps the canvas as it is now (the figure drawn from its light atlas) as the surface the light reads. */
  captureSurface(gl: WebGL2RenderingContext): void {
    const width = gl.drawingBufferWidth
    const height = gl.drawingBufferHeight
    if (this.surface && (this.surface.width !== width || this.surface.height !== height)) this.dropSurface(gl)
    if (!this.surface) {
      const texture = gl.createTexture()
      const framebuffer = gl.createFramebuffer()
      if (!texture || !framebuffer) {
        gl.deleteTexture(texture)
        gl.deleteFramebuffer(framebuffer)
        return
      }
      gl.activeTexture(gl.TEXTURE2)
      gl.bindTexture(gl.TEXTURE_2D, texture)
      // Four levels, fewer for a canvas under 8 pixels.
      gl.texStorage2D(gl.TEXTURE_2D, Math.max(1, Math.min(4, Math.floor(Math.log2(Math.max(1, Math.min(width, height)))) + 1)), gl.RGBA8, width, height)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
      gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer)
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0)
      // A stencil too: what is drawn onto it after the figure (a modelled arm) marks where the portrait lies over it.
      let stencil: WebGLRenderbuffer | null = gl.createRenderbuffer()
      if (stencil) {
        gl.bindRenderbuffer(gl.RENDERBUFFER, stencil)
        gl.renderbufferStorage(gl.RENDERBUFFER, gl.STENCIL_INDEX8, width, height)
        gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.STENCIL_ATTACHMENT, gl.RENDERBUFFER, stencil)
        gl.bindRenderbuffer(gl.RENDERBUFFER, null)
        // Where the two do not go together, the surface is kept as before, without one.
        if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
          gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.STENCIL_ATTACHMENT, gl.RENDERBUFFER, null)
          gl.deleteRenderbuffer(stencil)
          stencil = null
        }
      }
      gl.bindFramebuffer(gl.FRAMEBUFFER, null)
      this.surface = { texture, framebuffer, stencil, width, height }
    }
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null)
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, this.surface.framebuffer)
    gl.blitFramebuffer(0, 0, width, height, 0, 0, width, height, gl.COLOR_BUFFER_BIT, gl.NEAREST)
    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    this.surfaceFresh = true
  }

  /**
   * The surface kept for this frame, to draw onto what is drawn over the figure after it (a modelled arm): as large
   * as the canvas, with a stencil. Null with none kept, or none with a stencil.
   */
  surfaceTarget(): WebGLFramebuffer | null {
    return this.surface?.stencil ? this.surface.framebuffer : null
  }

  /** Asks for `light` (null: none), eased toward from the light now; `immediate` takes it at once (drawn next). */
  set(light: FigureLight | null, immediate = false): void {
    this.target = resolveFigureLight(light)
    if (immediate) Object.assign(this.current, structuredClone(this.target))
  }

  /** The light drawn now, as eased toward what was asked. */
  now(): Readonly<ResolvedFigureLight> {
    return this.current
  }

  /** Moves the light on by `seconds` toward what was asked: with the stage's ticks, not with each drawing. */
  advance(seconds: number): void {
    easeFigureLight(this.current, this.target, seconds)
  }

  /**
   * Lights the frame on the canvas, drawn for `time` (its own seconds: a shown pose's, or the stage's), which moves
   * the atmosphere. Nothing at all while the light is off.
   */
  paint(gl: WebGL2RenderingContext, time: number, work?: Anime25DFrameWork): void {
    if (figureLightIsOff(this.current)) {
      this.dropSurface(gl)
      this.release(gl)
      return
    }
    if (this.failed) return
    const gpu = this.gpu ?? this.compile(gl)
    if (!gpu) return
    const width = gl.drawingBufferWidth
    const height = gl.drawingBufferHeight
    const copy = this.copyOf(gl, width, height)
    if (!copy) return
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null)
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, copy.framebuffer)
    gl.blitFramebuffer(0, 0, width, height, 0, 0, width, height, gl.COLOR_BUFFER_BIT, gl.NEAREST)
    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    gl.activeTexture(gl.TEXTURE0)
    gl.bindTexture(gl.TEXTURE_2D, copy.texture)
    gl.generateMipmap(gl.TEXTURE_2D)
    this.send(gl, gpu, width, height, time)
    gl.disable(gl.STENCIL_TEST)
    gl.disable(gl.BLEND)
    gl.colorMask(true, true, true, true)
    gl.bindVertexArray(gpu.vao)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
    gl.bindVertexArray(null)
    gl.enable(gl.BLEND)
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
    gl.bindTexture(gl.TEXTURE_2D, null)
    if (work) work.drawCalls += 1
  }

  dispose(gl: WebGL2RenderingContext): void {
    this.setAtlas(gl, null)
    this.release(gl)
    if (this.gpu) {
      gl.deleteProgram(this.gpu.program)
      gl.deleteVertexArray(this.gpu.vao)
    }
    this.gpu = null
  }

  private send(gl: WebGL2RenderingContext, gpu: LightProgram, width: number, height: number, time: number): void {
    const l = this.current
    const { at } = gpu
    gl.useProgram(gpu.program)
    gl.uniform1i(at.u_frame!, 0)
    gl.uniform2f(at.u_size!, width, height)
    // The canvas is y down; the GL frame, y up.
    gl.uniform2f(at.u_toward!, l.towardX, -l.towardY)
    const keyPixels = FIGURE_KEY_REACH * height
    gl.uniform4f(at.u_key!, l.keyStrength, l.keyShadow, l.keySpread, l.keyRound)
    gl.uniform3f(at.u_key_color!, l.keyColor[0], l.keyColor[1], l.keyColor[2])
    gl.uniform3f(at.u_key_shadow_color!, l.keyShadowColor[0], l.keyShadowColor[1], l.keyShadowColor[2])
    gl.uniform2f(at.u_key_reach!, keyPixels, lodFor(keyPixels))
    gl.uniform2f(at.u_hair!, l.castHair, l.castHairReach * height)
    gl.uniform3f(at.u_hair_color!, l.castHairColor[0], l.castHairColor[1], l.castHairColor[2])
    gl.uniform4f(at.u_style!, FIGURE_SURFACE_FORM, l.keyCel, FIGURE_SURFACE_ACROSS, 0)
    gl.uniform1i(at.u_surface!, 2)
    // x: whether there is a surface to read (then the cast shadows' strength, kept above 0); y, z: their reach and rise.
    gl.uniform4f(at.u_shadow!, this.surface ? Math.max(l.castStrength, 1e-4) : 0, l.castReach * height, l.castRise, FIGURE_LIGHT_HEIGHT)
    gl.activeTexture(gl.TEXTURE2)
    gl.bindTexture(gl.TEXTURE_2D, this.surface?.texture ?? null)
    // Its levels only now: all that goes onto the surface this frame is on it.
    if (this.surface && this.surfaceFresh) gl.generateMipmap(gl.TEXTURE_2D)
    this.surfaceFresh = false
    gl.activeTexture(gl.TEXTURE0)
    const rimPixels = l.rimWidth * height
    const glowPixels = l.glowRadius * height
    gl.uniform4f(at.u_rim!, l.rimStrength, rimPixels, l.rimWrap, lodFor(rimPixels))
    gl.uniform3f(at.u_rim_color!, l.rimColor[0], l.rimColor[1], l.rimColor[2])
    gl.uniform3f(at.u_glow!, l.glowStrength, glowPixels, lodFor(glowPixels))
    gl.uniform3f(at.u_glow_color!, l.glowColor[0], l.glowColor[1], l.glowColor[2])
    gl.uniform4f(at.u_grade!, l.gradeColor[0], l.gradeColor[1], l.gradeColor[2], l.gradeAmount)
    gl.uniform2f(at.u_atmosphere!, l.bokeh, l.dust)
    gl.uniform3f(at.u_atmosphere_color!, l.atmosphereColor[0], l.atmosphereColor[1], l.atmosphereColor[2])
    gl.uniform3f(at.u_atmosphere_accent!, l.atmosphereAccent[0], l.atmosphereAccent[1], l.atmosphereAccent[2])
    if (l.bokeh > 0 || l.dust > 0) {
      const { bokeh, dust } = figureAtmosphere(l.seed, time)
      spots(this.bokeh, this.bokehHue, bokeh, width, height)
      spots(this.dust, this.dustHue, dust, width, height)
      gl.uniform4fv(at['u_bokeh[0]']!, this.bokeh)
      gl.uniform1fv(at['u_bokeh_hue[0]']!, this.bokehHue)
      gl.uniform4fv(at['u_dust[0]']!, this.dust)
      gl.uniform1fv(at['u_dust_hue[0]']!, this.dustHue)
    }
  }

  private compile(gl: WebGL2RenderingContext): LightProgram | null {
    const program = gl.createProgram()
    const vao = gl.createVertexArray()
    const shaders: WebGLShader[] = []
    let linked = false
    if (program && vao) {
      for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
        const shader = gl.createShader(type)
        if (!shader) break
        gl.shaderSource(shader, source)
        gl.compileShader(shader)
        gl.attachShader(program, shader)
        shaders.push(shader)
      }
      if (shaders.length === 2) {
        gl.linkProgram(program)
        linked = Boolean(gl.getProgramParameter(program, gl.LINK_STATUS))
      }
    }
    for (const shader of shaders) gl.deleteShader(shader)
    if (!linked || !program || !vao) {
      if (program) gl.deleteProgram(program)
      if (vao) gl.deleteVertexArray(vao)
      // Without its shader the figure is drawn unlit, as it would be with no light asked for.
      this.failed = true
      return null
    }
    const at: LightProgram['at'] = {}
    for (const name of UNIFORMS) at[name] = gl.getUniformLocation(program, name)
    this.gpu = { program, vao, at }
    return this.gpu
  }

  /** The frame's copy at the canvas's size, made or remade. */
  private copyOf(gl: WebGL2RenderingContext, width: number, height: number): FigureLighting['copy'] {
    if (this.copy && this.copy.width === width && this.copy.height === height) return this.copy
    if (this.copyFailed && this.copyFailed.width === width && this.copyFailed.height === height) return null
    this.release(gl)
    const texture = gl.createTexture()
    const framebuffer = gl.createFramebuffer()
    if (!texture || !framebuffer) {
      if (texture) gl.deleteTexture(texture)
      if (framebuffer) gl.deleteFramebuffer(framebuffer)
      this.copyFailed = { width, height }
      return null
    }
    const levels = Math.max(1, Math.min(LEVELS, Math.floor(Math.log2(Math.max(width, height))) + 1))
    gl.activeTexture(gl.TEXTURE0)
    gl.bindTexture(gl.TEXTURE_2D, texture)
    gl.texStorage2D(gl.TEXTURE_2D, levels, gl.RGBA8, width, height)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAX_LEVEL, levels - 1)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
    // Clamped: a figure the canvas cuts off at its edge reads as going on past it, with no rim along the cut.
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
    gl.bindTexture(gl.TEXTURE_2D, null)
    gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer)
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0)
    const complete = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE
    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    if (!complete) {
      gl.deleteTexture(texture)
      gl.deleteFramebuffer(framebuffer)
      this.copyFailed = { width, height }
      return null
    }
    this.copyFailed = null
    this.copy = { texture, framebuffer, width, height }
    return this.copy
  }

  private release(gl: WebGL2RenderingContext): void {
    if (!this.copy) return
    gl.deleteFramebuffer(this.copy.framebuffer)
    gl.deleteTexture(this.copy.texture)
    this.copy = null
  }
}

/** The mip level whose texels are about half of `pixels` across: four taps of it blur over about `pixels`. */
export function lodFor(pixels: number): number {
  return Math.min(LEVELS - 1, Math.max(0, Math.log2(Math.max(1, pixels)) - 1))
}

/** Spots as the shader takes them: centre and radius in buffer pixels, y up, and brightness; their hues apart. */
function spots(out: Float32Array, hues: Float32Array, from: ReturnType<typeof figureAtmosphere>['bokeh'], width: number, height: number): void {
  from.forEach((spot, i) => {
    out[i * 4] = spot.x * width
    out[i * 4 + 1] = (1 - spot.y) * height
    out[i * 4 + 2] = spot.radius * height
    out[i * 4 + 3] = spot.alpha
    hues[i] = spot.hue
  })
}
