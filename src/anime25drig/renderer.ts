import type { Anime25DBodyLift } from './bodyLift'
import type { CollarClipMesh } from './collarRuntime'
import type { NeckSurfaceContour } from './neckSurfaceContour'
import type { Anime25DFrameWork } from './performanceTelemetry'
import type { Anime25DPlaybackLayer } from './types'
import { bodyPitchUniform } from './bodyLift'
import { requiredUniform } from './webglRuntime'

const COLLAR_STENCIL = 4
const CROWN_STENCIL = 8
const EYE_MASK_UNIT = 1
const bodyPitchValue = new Float32Array(3)

/** Mask channel per eye: red for the left, green for the right. */
function eyeMaskChannel(layer: Anime25DRenderableLayer): 0 | 1 | null {
  return layer.source.side === 'L' ? 0 : layer.source.side === 'R' ? 1 : null
}

export interface Anime25DRenderableLayer {
  source: Anime25DPlaybackLayer
  vao: WebGLVertexArrayObject | null
  indexCount: number
  layerTransform: Float32Array
  frameOpacity: number
  /** The keyed multiply colour this frame (r, g, b); white without one. */
  frameMultiply?: Float32Array
  renderKind: Anime25DRenderKind
  retainWhenHidden: boolean
  cryDirection: number
  neckSurfaceFade?: { start: number; end: number; contour?: NeckSurfaceContour }
  crownOccluders?: { layer: Anime25DRenderableLayer; start: number; end: number }[]
  /** Painted live into its own texture instead of read from the atlas. */
  ownTexture?: Anime25DOwnTexture | null
  /**
   * The share of it seen from behind the face this frame, drawn there instead
   * of in its own place: an earring on the side the head turns away.
   */
  behindFace?: number
  /** Drawn right after this one, in its place, whatever this one's own opacity. */
  followers?: Anime25DRenderableLayer[]
  /** Drawn in another layer's place (its followers), not in its own. */
  follows?: boolean
  /**
   * The share of it drawn again over the front hair this frame: a brow raised
   * or knit shows through the bangs that hide it at rest (browOverHair).
   */
  overHair?: number
}

export interface Anime25DOwnTexture {
  texture: WebGLTexture
  /** Offset and scale of the drawing within that texture, in its UVs. */
  uv: readonly [x: number, y: number, width: number, height: number]
}

export type Anime25DRenderKind = 'ordinary' | 'neck' | 'eyewhite' | 'iris'

export function anime25DLayerUsesOwnGeometry(
  renderKind: Anime25DRenderKind,
  hasCollarClip: boolean,
): boolean {
  return renderKind !== 'neck' || !hasCollarClip
}

export interface Anime25DRendererBindings {
  view: WebGLUniformLocation
  layerTransform: WebGLUniformLocation
  bodyTransform: WebGLUniformLocation
  bodyLift: WebGLUniformLocation
  bodyPitch: WebGLUniformLocation
  opacity: WebGLUniformLocation
  multiply: WebGLUniformLocation
  cut: WebGLUniformLocation
  cryTime: WebGLUniformLocation
  cry: WebGLUniformLocation
  atlasRect: WebGLUniformLocation
  ownUv: WebGLUniformLocation
  neckSurfaceFade: WebGLUniformLocation
  neckSurfaceContour: WebGLUniformLocation
  neckSurfaceBounds: WebGLUniformLocation
  crownBand: WebGLUniformLocation
  eyeMaskChannel: WebGLUniformLocation
  eyeMaskPass: WebGLUniformLocation
  /** Set while a brow is drawn over the hair: it shows only over the face's skin (the mask's blue). */
  faceMask: WebGLUniformLocation
  /** Canvas-sized eye-white coverage, rebuilt when the drawing buffer resizes. */
  eyeMask: Anime25DEyeMaskTarget
  /** 试验（atlasSampling.ts）：TAA 变体才有的 uniform；默认着色器下为 null，一个 uniform 也不多发。 */
  taa?: Anime25DTaaBindings | null
}

export interface Anime25DTaaBindings {
  prevLayerTransform: WebGLUniformLocation
  prevBodyTransform: WebGLUniformLocation
  prevBodyLift: WebGLUniformLocation
  prevBodyPitch: WebGLUniformLocation
  jitter: WebGLUniformLocation
}

/**
 * Soft eye-white coverage for clipping irises. A stencil is binary and alpha
 * tested, so a stencil clip stair-steps along the white's edge.
 */
export interface Anime25DEyeMaskTarget {
  framebuffer: WebGLFramebuffer | null
  texture: WebGLTexture | null
  width: number
  height: number
}

export interface Anime25DRenderFrame {
  viewWidth: number
  viewHeight: number
  bodyPivotX: number
  bodyPivotY: number
  /** The lean the shoulders and everything above them take. */
  bodyRotationCosine: number
  bodyRotationSine: number
  /** Height above the pivot over which the torso bends into the lean; 0 is rigid. */
  bodyBendHeight: number
  bodyLift?: Readonly<Anime25DBodyLift>
  time: number
  eyeCry: number
}

export function createAnime25DRendererBindings(
  gl: WebGL2RenderingContext,
  program: WebGLProgram,
): Anime25DRendererBindings {
  const bindings: Anime25DRendererBindings = {
    ...rendererUniforms(gl, program),
    eyeMask: { framebuffer: null, texture: null, width: 0, height: 0 },
  }
  gl.useProgram(program)
  gl.uniform1i(requiredUniform(gl, program, 'u_texture'), 0)
  gl.uniform1i(requiredUniform(gl, program, 'u_eye_mask'), EYE_MASK_UNIT)
  gl.enable(gl.BLEND)
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
  gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, 1)
  return bindings
}

function rendererUniforms(gl: WebGL2RenderingContext, program: WebGLProgram): Omit<Anime25DRendererBindings, 'eyeMask' | 'taa'> {
  return {
    view: requiredUniform(gl, program, 'u_view'),
    layerTransform: requiredUniform(gl, program, 'u_layer_transform'),
    bodyTransform: requiredUniform(gl, program, 'u_body_transform'),
    bodyLift: requiredUniform(gl, program, 'u_body_lift'),
    bodyPitch: requiredUniform(gl, program, 'u_body_pitch'),
    opacity: requiredUniform(gl, program, 'u_opacity'),
    multiply: requiredUniform(gl, program, 'u_multiply'),
    cut: requiredUniform(gl, program, 'u_cut'),
    cryTime: requiredUniform(gl, program, 'u_cry_time'),
    cry: requiredUniform(gl, program, 'u_cry'),
    atlasRect: requiredUniform(gl, program, 'u_atlas_rect'),
    ownUv: requiredUniform(gl, program, 'u_own_uv'),
    neckSurfaceFade: requiredUniform(gl, program, 'u_neck_surface_fade'),
    neckSurfaceContour: requiredUniform(
      gl,
      program,
      'u_neck_surface_contour[0]',
    ),
    neckSurfaceBounds: requiredUniform(gl, program, 'u_neck_surface_bounds'),
    crownBand: requiredUniform(gl, program, 'u_crown_band'),
    eyeMaskChannel: requiredUniform(gl, program, 'u_eye_mask_channel'),
    eyeMaskPass: requiredUniform(gl, program, 'u_eye_mask_pass'),
    faceMask: requiredUniform(gl, program, 'u_face_mask'),
  }
}

/** 试验：程序重新链接成另一个变体后，就地换掉 bindings 里的 uniform 位置，并重设取样单元。 */
export function refreshAnime25DRendererBindings(
  gl: WebGL2RenderingContext,
  program: WebGLProgram,
  bindings: Anime25DRendererBindings,
  taa: boolean,
): void {
  Object.assign(bindings, rendererUniforms(gl, program))
  bindings.taa = taa
    ? {
        prevLayerTransform: requiredUniform(gl, program, 'u_prev_layer_transform'),
        prevBodyTransform: requiredUniform(gl, program, 'u_prev_body_transform'),
        prevBodyLift: requiredUniform(gl, program, 'u_prev_body_lift'),
        prevBodyPitch: requiredUniform(gl, program, 'u_prev_body_pitch'),
        jitter: requiredUniform(gl, program, 'u_jitter'),
      }
    : null
  gl.useProgram(program)
  gl.uniform1i(requiredUniform(gl, program, 'u_texture'), 0)
  gl.uniform1i(requiredUniform(gl, program, 'u_eye_mask'), EYE_MASK_UNIT)
}

/** TAA：每个图层上一帧的变换、顶点缓冲的副本；整帧上一帧的身体变换。 */
const previousTransforms = new WeakMap<object, Float32Array>()
const previousVertices = new WeakMap<WebGLVertexArrayObject, { buffer: WebGLBuffer; bytes: number }>()
const previousBody = new WeakMap<object, { transform: Float32Array; lift: Float32Array; pitch: Float32Array }>()
let taaJitter: readonly [number, number, number, number] = [1, 1, 0, 0]

/** 本帧的缓冲尺寸与抖动（缓冲像素），TAA 变体画之前设。 */
export function setAnime25DTaaJitter(width: number, height: number, x: number, y: number): void {
  taaJitter = [width, height, x, y]
}

function bodyUniformValues(frame: Readonly<Anime25DRenderFrame>) {
  const lift = frame.bodyLift
  const pitch = bodyPitchUniform(lift, new Float32Array(3))
  return {
    transform: Float32Array.of(frame.bodyPivotX, frame.bodyPivotY, Math.atan2(frame.bodyRotationSine, frame.bodyRotationCosine), frame.bodyBendHeight),
    lift: Float32Array.of(lift?.centerX ?? 0, lift?.upperY ?? 0, lift?.lowerY ?? 1, lift?.amount ?? 0),
    pitch: Float32Array.from(pitch),
  }
}

/**
 * TAA：一帧画完，记下这一帧的图层变换、身体变换，并把各图层的顶点缓冲复制一份当"上一帧"（GPU 内复制），
 * 第一次见到的图层顺便把副本接到它 VAO 的 a_prev 上。
 */
export function recordAnime25DTaaFrame(
  gl: WebGL2RenderingContext,
  bindings: Anime25DRendererBindings,
  layers: readonly Anime25DRenderableLayer[],
  frame: Readonly<Anime25DRenderFrame>,
): void {
  previousBody.set(bindings, bodyUniformValues(frame))
  const visit = (layer: Anime25DRenderableLayer) => {
    previousTransforms.set(layer, Float32Array.from(layer.layerTransform))
    const source = (layer as { vertexBuffer?: WebGLBuffer | null }).vertexBuffer
    if (!layer.vao || !source) return
    let prev = previousVertices.get(layer.vao)
    gl.bindBuffer(gl.COPY_READ_BUFFER, source)
    const bytes = gl.getBufferParameter(gl.COPY_READ_BUFFER, gl.BUFFER_SIZE) as number
    if (!prev || prev.bytes !== bytes) {
      const buffer = gl.createBuffer()
      if (!buffer) return
      gl.bindBuffer(gl.COPY_WRITE_BUFFER, buffer)
      gl.bufferData(gl.COPY_WRITE_BUFFER, bytes, gl.DYNAMIC_COPY)
      prev = { buffer, bytes }
      previousVertices.set(layer.vao, prev)
      gl.bindVertexArray(layer.vao)
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer)
      gl.enableVertexAttribArray(2)
      gl.vertexAttribPointer(2, 2, gl.FLOAT, false, 0, 0)
      gl.bindVertexArray(null)
    }
    gl.bindBuffer(gl.COPY_WRITE_BUFFER, prev.buffer)
    gl.copyBufferSubData(gl.COPY_READ_BUFFER, gl.COPY_WRITE_BUFFER, 0, 0, bytes)
  }
  for (const layer of layers) {
    visit(layer)
    for (const follower of layer.followers ?? []) visit(follower)
  }
  gl.bindBuffer(gl.COPY_READ_BUFFER, null)
  gl.bindBuffer(gl.COPY_WRITE_BUFFER, null)
  gl.bindBuffer(gl.ARRAY_BUFFER, null)
  // 没接上一帧缓冲的几何（领口裁剪、饰品高光）：通用值 w = 0，着色器当作不动。
  gl.vertexAttrib4f(2, 0, 0, 0, 0)
}

/**
 * While the figure is drawn from its light atlas (its surface, for the light to read) rather than its colours:
 * no tint, since its texels are not colours, and nothing with a texture of its own, which the light atlas lacks.
 */
let drawingSurface = false

export function drawAnime25DFrame(
  gl: WebGL2RenderingContext,
  program: WebGLProgram,
  bindings: Readonly<Anime25DRendererBindings>,
  layers: readonly Anime25DRenderableLayer[],
  atlasTexture: WebGLTexture | null,
  collarClip: CollarClipMesh | null,
  frame: Readonly<Anime25DRenderFrame>,
  work?: Anime25DFrameWork,
  surface = false,
): void {
  drawingSurface = surface
  gl.disable(gl.STENCIL_TEST)
  gl.stencilMask(255)
  gl.clearStencil(0)
  gl.colorMask(true, true, true, true)
  gl.clearColor(0, 0, 0, 0)
  gl.clear(gl.COLOR_BUFFER_BIT | gl.STENCIL_BUFFER_BIT)
  gl.useProgram(program)
  gl.uniform2f(bindings.view, frame.viewWidth, frame.viewHeight)
  gl.uniform4f(
    bindings.bodyTransform,
    frame.bodyPivotX,
    frame.bodyPivotY,
    Math.atan2(frame.bodyRotationSine, frame.bodyRotationCosine),
    frame.bodyBendHeight,
  )
  gl.uniform1f(bindings.cryTime, frame.time)
  const lift = frame.bodyLift
  gl.uniform4f(bindings.bodyLift, lift?.centerX ?? 0, lift?.upperY ?? 0, lift?.lowerY ?? 1, lift?.amount ?? 0)
  const pitch = bodyPitchUniform(lift, bodyPitchValue)
  gl.uniform3f(bindings.bodyPitch, pitch[0], pitch[1], pitch[2])
  if (bindings.taa) {
    const prev = previousBody.get(bindings) ?? bodyUniformValues(frame)
    gl.uniform4fv(bindings.taa.prevBodyTransform, prev.transform)
    gl.uniform4fv(bindings.taa.prevBodyLift, prev.lift)
    gl.uniform3fv(bindings.taa.prevBodyPitch, prev.pitch)
    gl.uniform4f(bindings.taa.jitter, taaJitter[0], taaJitter[1], taaJitter[2], taaJitter[3])
  }
  gl.activeTexture(gl.TEXTURE0)
  if (!atlasTexture) return
  gl.bindTexture(gl.TEXTURE_2D, atlasTexture)
  gl.uniform4f(bindings.ownUv, 0, 0, 0, 0)
  const overHairAfter = lastFrontHairShowingBrows(layers)
  drawEyeMask(gl, bindings, layers, frame, overHairAfter >= 0, work)
  let behindDrawn = false
  for (let index = 0; index < layers.length; index += 1) {
    const layer = layers[index]
    if (layer.follows) continue
    if (!behindDrawn && layer.source.role === 'face') {
      behindDrawn = true
      drawBehindFace(gl, bindings, layers, frame, atlasTexture, work)
    }
    drawLayer(gl, bindings, layer, atlasTexture, collarClip, frame, work)
    for (const follower of layer.followers ?? []) drawLayer(gl, bindings, follower, atlasTexture, collarClip, frame, work)
    if (index === overHairAfter) {
      // Over the face's skin only: never onto the side hair past the face.
      gl.uniform1f(bindings.faceMask, 1)
      for (const brow of layers) {
        if (brow.overHair) drawLayer(gl, bindings, brow, atlasTexture, collarClip, frame, work, brow.overHair)
      }
      gl.uniform1f(bindings.faceMask, 0)
    }
  }
  gl.stencilMask(255)
  gl.bindVertexArray(null)
}

/** One layer in its place: its own geometry (or the collar's clip), its own texture if it has one. */
function drawLayer(
  gl: WebGL2RenderingContext,
  bindings: Readonly<Anime25DRendererBindings>,
  layer: Anime25DRenderableLayer,
  atlasTexture: WebGLTexture,
  collarClip: CollarClipMesh | null,
  frame: Readonly<Anime25DRenderFrame>,
  work?: Anime25DFrameWork,
  share = 1,
): void {
  const opacity = layer.frameOpacity * (1 - (layer.behindFace ?? 0)) * share
  if (opacity < 0.004 && (share !== 1 || !layer.retainWhenHidden)) return
  if (layer.renderKind === 'iris' && eyeMaskChannel(layer) === null) return
  if (drawingSurface && layer.ownTexture) return
  const usesOwnGeometry = anime25DLayerUsesOwnGeometry(
    layer.renderKind,
    Boolean(collarClip),
  )
  if (usesOwnGeometry && !layer.vao) return
  if (work) {
    work.drawnLayers += 1
    work.drawCalls += usesOwnGeometry ? 1 : 2
  }
  bindLayerUniforms(gl, bindings, layer, frame, share)
  if (!usesOwnGeometry && collarClip) {
    drawCollarMaskedLayer(gl, bindings, collarClip, opacity)
    return
  }
  gl.bindVertexArray(layer.vao)
  if (layer.renderKind === 'iris') {
    const channel = eyeMaskChannel(layer)
    gl.uniform2f(
      bindings.eyeMaskChannel,
      channel === 0 ? 1 : 0,
      channel === 1 ? 1 : 0,
    )
    gl.uniform1f(bindings.cut, 0)
    gl.drawElements(gl.TRIANGLES, layer.indexCount, gl.UNSIGNED_SHORT, 0)
    gl.uniform2f(bindings.eyeMaskChannel, 0, 0)
  } else if (layer.ownTexture) {
    const own = layer.ownTexture
    gl.bindTexture(gl.TEXTURE_2D, own.texture)
    gl.uniform4f(bindings.ownUv, own.uv[0], own.uv[1], own.uv[2], own.uv[3])
    gl.uniform1f(bindings.cut, 0)
    gl.drawElements(gl.TRIANGLES, layer.indexCount, gl.UNSIGNED_SHORT, 0)
    gl.uniform4f(bindings.ownUv, 0, 0, 0, 0)
    gl.bindTexture(gl.TEXTURE_2D, atlasTexture)
  } else {
    gl.uniform1f(bindings.cut, 0)
    gl.drawElements(gl.TRIANGLES, layer.indexCount, gl.UNSIGNED_SHORT, 0)
  }
  if (layer.crownOccluders?.length) {
    // Restrict the upper hair replay to opaque face pixels. The original
    // back-hair draw still owns everything outside the face, including its
    // antialiased silhouette; drawing it twice there would darken the fringe.
    gl.enable(gl.STENCIL_TEST)
    gl.stencilMask(CROWN_STENCIL)
    gl.clear(gl.STENCIL_BUFFER_BIT)
    gl.stencilFunc(gl.ALWAYS, CROWN_STENCIL, CROWN_STENCIL)
    gl.stencilOp(gl.KEEP, gl.KEEP, gl.REPLACE)
    gl.colorMask(false, false, false, false)
    gl.uniform1f(bindings.cut, 0.25)
    gl.drawElements(gl.TRIANGLES, layer.indexCount, gl.UNSIGNED_SHORT, 0)
    if (work) work.drawCalls += 1
    gl.colorMask(true, true, true, true)
    gl.stencilMask(0)
    gl.stencilFunc(gl.EQUAL, CROWN_STENCIL, CROWN_STENCIL)
    gl.stencilOp(gl.KEEP, gl.KEEP, gl.KEEP)
    for (const crown of layer.crownOccluders) {
      if (!crown.layer.vao || crown.layer.frameOpacity < 0.004) continue
      bindLayerUniforms(gl, bindings, crown.layer, frame)
      gl.uniform2f(bindings.crownBand, crown.start, crown.end)
      gl.uniform1f(bindings.cut, 0)
      gl.bindVertexArray(crown.layer.vao)
      gl.drawElements(gl.TRIANGLES, crown.layer.indexCount, gl.UNSIGNED_SHORT, 0)
      if (work) work.drawCalls += 1
    }
    gl.disable(gl.STENCIL_TEST)
  }
}

/**
 * Ordinary `layers` drawn again over the frame, wherever the stencil the
 * caller set up passes: what the portrait draws over a modelled arm's
 * shoulder stays in front of it. `cut`, only where they are at least that
 * opaque (to mark where they are drawn, not to draw them). With `surface`, `atlasTexture` is the light atlas and
 * they are drawn as the figure's surface is: no tint, and none that carries a texture of its own.
 */
export function redrawAnime25DLayers(
  gl: WebGL2RenderingContext,
  program: WebGLProgram,
  bindings: Readonly<Anime25DRendererBindings>,
  layers: readonly Anime25DRenderableLayer[],
  atlasTexture: WebGLTexture,
  frame: Readonly<Anime25DRenderFrame>,
  cut = 0,
  surface = false,
): void {
  drawingSurface = surface
  gl.useProgram(program)
  gl.activeTexture(gl.TEXTURE0)
  gl.bindTexture(gl.TEXTURE_2D, atlasTexture)
  gl.uniform4f(bindings.ownUv, 0, 0, 0, 0)
  for (const layer of layers) {
    if (layer.renderKind !== 'ordinary' || !layer.vao) continue
    if (layer.frameOpacity * (1 - (layer.behindFace ?? 0)) < 0.004) continue
    if (surface && layer.ownTexture) continue
    bindLayerUniforms(gl, bindings, layer, frame)
    gl.uniform1f(bindings.cut, cut)
    gl.bindVertexArray(layer.vao)
    const own = layer.ownTexture
    if (own) {
      gl.bindTexture(gl.TEXTURE_2D, own.texture)
      gl.uniform4f(bindings.ownUv, own.uv[0], own.uv[1], own.uv[2], own.uv[3])
    }
    gl.drawElements(gl.TRIANGLES, layer.indexCount, gl.UNSIGNED_SHORT, 0)
    if (own) {
      gl.uniform4f(bindings.ownUv, 0, 0, 0, 0)
      gl.bindTexture(gl.TEXTURE_2D, atlasTexture)
    }
  }
  gl.bindVertexArray(null)
  drawingSurface = false
}

/**
 * Paints every eye white's own alpha into its eye's mask channel. Hidden
 * ordinary whites still count, so an iris stays clipped during expression fades.
 */
function drawEyeMask(
  gl: WebGL2RenderingContext,
  bindings: Readonly<Anime25DRendererBindings>,
  layers: readonly Anime25DRenderableLayer[],
  frame: Readonly<Anime25DRenderFrame>,
  browsOverHair: boolean,
  work?: Anime25DFrameWork,
): void {
  const whites = layers.filter(
    (layer) =>
      layer.renderKind === 'eyewhite' &&
      layer.vao &&
      eyeMaskChannel(layer) !== null &&
      (layer.frameOpacity >= 0.004 || layer.retainWhenHidden),
  )
  const hasIris = layers.some((layer) => layer.renderKind === 'iris')
  // Brows drawn over the hair this frame keep to the face's skin: the face
  // goes into the mask's blue.
  const faces = browsOverHair ? layers.filter(isHeadFace) : []
  if (!hasIris && faces.length === 0) return
  const target = ensureEyeMaskTarget(gl, bindings.eyeMask)
  // The mask is written below; it must not also sit on a sampled unit.
  gl.activeTexture(gl.TEXTURE0 + EYE_MASK_UNIT)
  gl.bindTexture(gl.TEXTURE_2D, null)
  gl.bindFramebuffer(gl.FRAMEBUFFER, target.framebuffer)
  gl.colorMask(true, true, true, true)
  gl.clearColor(0, 0, 0, 0)
  gl.clear(gl.COLOR_BUFFER_BIT)
  gl.uniform1f(bindings.eyeMaskPass, 1)
  for (const layer of whites) {
    const channel = eyeMaskChannel(layer)
    bindLayerUniforms(gl, bindings, layer, frame)
    gl.uniform1f(bindings.cut, 0)
    gl.colorMask(channel === 0, channel === 1, false, false)
    gl.bindVertexArray(layer.vao)
    gl.drawElements(gl.TRIANGLES, layer.indexCount, gl.UNSIGNED_SHORT, 0)
    if (work) work.drawCalls += 1
  }
  for (const face of faces) {
    bindLayerUniforms(gl, bindings, face, frame)
    gl.uniform1f(bindings.cut, 0)
    gl.colorMask(false, false, true, false)
    gl.bindVertexArray(face.vao)
    gl.drawElements(gl.TRIANGLES, face.indexCount, gl.UNSIGNED_SHORT, 0)
    if (work) work.drawCalls += 1
  }
  gl.uniform1f(bindings.eyeMaskPass, 0)
  gl.colorMask(true, true, true, true)
  gl.bindFramebuffer(gl.FRAMEBUFFER, null)
  gl.bindTexture(gl.TEXTURE_2D, target.texture)
  gl.activeTexture(gl.TEXTURE0)
}

function ensureEyeMaskTarget(
  gl: WebGL2RenderingContext,
  target: Anime25DEyeMaskTarget,
): Anime25DEyeMaskTarget {
  const width = Math.max(1, gl.drawingBufferWidth)
  const height = Math.max(1, gl.drawingBufferHeight)
  if (
    target.framebuffer &&
    target.texture &&
    target.width === width &&
    target.height === height
  ) {
    return target
  }
  target.texture ??= gl.createTexture()
  target.framebuffer ??= gl.createFramebuffer()
  gl.activeTexture(gl.TEXTURE0 + EYE_MASK_UNIT)
  gl.bindTexture(gl.TEXTURE_2D, target.texture)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
  gl.texImage2D(
    gl.TEXTURE_2D,
    0,
    gl.RGBA,
    width,
    height,
    0,
    gl.RGBA,
    gl.UNSIGNED_BYTE,
    null,
  )
  gl.bindTexture(gl.TEXTURE_2D, null)
  gl.bindFramebuffer(gl.FRAMEBUFFER, target.framebuffer)
  gl.framebufferTexture2D(
    gl.FRAMEBUFFER,
    gl.COLOR_ATTACHMENT0,
    gl.TEXTURE_2D,
    target.texture,
    0,
  )
  gl.bindFramebuffer(gl.FRAMEBUFFER, null)
  gl.activeTexture(gl.TEXTURE0)
  target.width = width
  target.height = height
  return target
}

export function disposeAnime25DRendererBindings(
  gl: WebGL2RenderingContext,
  bindings: Anime25DRendererBindings,
): void {
  if (bindings.eyeMask.framebuffer) {
    gl.deleteFramebuffer(bindings.eyeMask.framebuffer)
  }
  if (bindings.eyeMask.texture) gl.deleteTexture(bindings.eyeMask.texture)
  bindings.eyeMask.framebuffer = null
  bindings.eyeMask.texture = null
  bindings.eyeMask.width = 0
  bindings.eyeMask.height = 0
}

function bindLayerUniforms(
  gl: WebGL2RenderingContext,
  bindings: Readonly<Anime25DRendererBindings>,
  layer: Anime25DRenderableLayer,
  frame: Readonly<Anime25DRenderFrame>,
  share = 1,
): void {
  gl.uniformMatrix3fv(bindings.layerTransform, false, layer.layerTransform)
  if (bindings.taa) gl.uniformMatrix3fv(bindings.taa.prevLayerTransform, false, previousTransforms.get(layer) ?? layer.layerTransform)
  gl.uniform1f(bindings.opacity, share === 1
    ? layer.frameOpacity * (1 - (layer.behindFace ?? 0))
    : layer.frameOpacity * (1 - (layer.behindFace ?? 0)) * share)
  const multiply = layer.frameMultiply
  const tint = drawingSurface ? undefined : multiply
  gl.uniform3f(bindings.multiply, tint ? tint[0] : 1, tint ? tint[1] : 1, tint ? tint[2] : 1)
  gl.uniform2f(bindings.crownBand, 0, 0)
  gl.uniform2f(
    bindings.neckSurfaceFade,
    layer.neckSurfaceFade?.start ?? 0,
    layer.neckSurfaceFade?.end ?? 0,
  )
  const contour = layer.neckSurfaceFade?.contour
  gl.uniform2f(
    bindings.neckSurfaceBounds,
    contour?.left ?? 0,
    contour?.right ?? 0,
  )
  if (contour) gl.uniform2fv(bindings.neckSurfaceContour, contour.bands)
  gl.uniform1f(bindings.cry, layer.cryDirection * frame.eyeCry)
  gl.uniform4f(
    bindings.atlasRect,
    layer.source.atlas.x,
    layer.source.atlas.y,
    layer.source.atlas.w,
    layer.source.atlas.h,
  )
}

/**
 * What is seen from behind the face, drawn just before it: the face and
 * everything over it hide what of it they cover, and its own place draws the
 * rest of its share (behindFace). Here too it fades with that share, gone
 * once its ear is behind the cheek: past the head's outline nothing covers
 * it, and an earring left there would float off the head.
 */
function drawBehindFace(
  gl: WebGL2RenderingContext,
  bindings: Readonly<Anime25DRendererBindings>,
  layers: readonly Anime25DRenderableLayer[],
  frame: Readonly<Anime25DRenderFrame>,
  atlasTexture: WebGLTexture,
  work?: Anime25DFrameWork,
): void {
  for (const layer of layers) {
    const behind = layer.behindFace ?? 0
    const opacity = layer.frameOpacity * (1 - behind)
    if (behind < 0.004 || opacity < 0.004 || !layer.vao) continue
    if (drawingSurface && layer.ownTexture) continue
    bindLayerUniforms(gl, bindings, layer, frame)
    gl.uniform1f(bindings.opacity, opacity)
    gl.uniform1f(bindings.cut, 0)
    const own = layer.ownTexture
    if (own) {
      gl.bindTexture(gl.TEXTURE_2D, own.texture)
      gl.uniform4f(bindings.ownUv, own.uv[0], own.uv[1], own.uv[2], own.uv[3])
    }
    gl.bindVertexArray(layer.vao)
    gl.drawElements(gl.TRIANGLES, layer.indexCount, gl.UNSIGNED_SHORT, 0)
    if (own) {
      gl.uniform4f(bindings.ownUv, 0, 0, 0, 0)
      gl.bindTexture(gl.TEXTURE_2D, atlasTexture)
    }
    if (work) {
      work.drawnLayers += 1
      work.drawCalls += 1
    }
  }
}

function drawCollarMaskedLayer(
  gl: WebGL2RenderingContext,
  bindings: Readonly<Anime25DRendererBindings>,
  collarClip: Readonly<CollarClipMesh>,
  opacity: number,
): void {
  gl.enable(gl.STENCIL_TEST)
  gl.stencilMask(COLLAR_STENCIL)
  gl.clear(gl.STENCIL_BUFFER_BIT)
  gl.stencilFunc(gl.ALWAYS, COLLAR_STENCIL, COLLAR_STENCIL)
  gl.stencilOp(gl.KEEP, gl.KEEP, gl.REPLACE)
  gl.colorMask(false, false, false, false)
  gl.uniform1f(bindings.opacity, 1)
  gl.uniform1f(bindings.cry, 0)
  gl.uniform1f(bindings.cut, 0)
  gl.bindVertexArray(collarClip.vao)
  gl.drawElements(gl.TRIANGLES, collarClip.indexCount, gl.UNSIGNED_SHORT, 0)
  gl.colorMask(true, true, true, true)
  gl.stencilMask(0)
  gl.stencilFunc(gl.EQUAL, COLLAR_STENCIL, COLLAR_STENCIL)
  gl.stencilOp(gl.KEEP, gl.KEEP, gl.KEEP)
  gl.uniform1f(bindings.opacity, opacity)
  gl.bindVertexArray(collarClip.vao)
  gl.drawElements(gl.TRIANGLES, collarClip.indexCount, gl.UNSIGNED_SHORT, 0)
  gl.stencilMask(0)
  gl.disable(gl.STENCIL_TEST)
}

/**
 * The last front hair drawn, after which brows showing through the bangs are
 * drawn again; -1 when no brow shows through this frame, or there is no hair
 * or no face skin to keep them to.
 */
function lastFrontHairShowingBrows(layers: readonly Anime25DRenderableLayer[]): number {
  let showing = false
  let face = false
  let last = -1
  for (let index = 0; index < layers.length; index += 1) {
    const layer = layers[index]
    if (layer.overHair) showing = true
    if (isHeadFace(layer)) face = true
    if (layer.source.role === 'front-hair' && layer.source.group === 'head') last = index
  }
  return showing && face ? last : -1
}

function isHeadFace(layer: Readonly<Anime25DRenderableLayer>): boolean {
  return layer.source.role === 'face' && layer.source.group === 'head' && Boolean(layer.vao)
}
