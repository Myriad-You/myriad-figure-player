import type { Anime25DBodyLift } from '../body/bodyLift'
import type { CollarClipMesh } from '../clothes/collarRuntime'
import type { Anime25DEditLook } from '../edit/editPreview'
import type { Anime25DDrawClip } from '../package/drawing'
import type { Anime25DPlaybackLayer } from '../package/types'
import type { Anime25DFrameWork } from '../player/performanceTelemetry'
import type { NeckSurfaceContour } from '../skin/neckSurfaceContour'
import type { AtlasDensity } from './atlasSampling'
import { bodyPitchUniform } from '../body/bodyLift'
import { atlasLayerFiner, texelsFiner } from './atlasSampling'
import { ClipMasks } from './clipMasks'
import { ARM3D_STENCIL, COLLAR_STENCIL, CROWN_STENCIL, FACE_STENCIL } from './stencilBits'
import { requiredUniform } from './webglRuntime'

/** Where the face is painted at least this much it is what hides, its soft edge laid over what is behind it. */
const FACE_PAINTED = 1 / 16
const EYE_MASK_UNIT = 1
const bodyPitchValue = new Float32Array(3)

/** Mask channel per eye: red for the left, green for the right. */
function eyeMaskChannel(layer: Anime25DRenderableLayer): 0 | 1 | null {
  return layer.source.side === 'L' ? 0 : layer.source.side === 'R' ? 1 : null
}

export interface Anime25DRenderableLayer {
  source: Anime25DPlaybackLayer
  /** The name of the package's layer it is drawn for (packageLayerOf), read as it is made: an editor's preview marks it by it. */
  packageName?: string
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
   * 1 while it is seen from behind the face, 0 otherwise: an earring on the side the head turns away. The face hides
   * what of it they share; past the face it is drawn in its own place, whole.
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
  /** How an editor's preview draws it (editPreview.ts); absent, as ever. */
  editLook?: Anime25DEditLook
}

export interface Anime25DOwnTexture {
  texture: WebGLTexture
  /** Offset and scale of the drawing within that texture, in its UVs. */
  uv: readonly [x: number, y: number, width: number, height: number]
  /**
   * How many texels the drawing is across and down, where the texture has a level 1: a drawing finer than the rest of
   * the atlas is then read as such a layer of the atlas is. Without, it is read whole.
   */
  texels?: readonly [across: number, down: number]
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
  editShift: WebGLUniformLocation
  editTint: WebGLUniformLocation
  editSelected: WebGLUniformLocation
  /**
   * Set while the atlas has layers packed finer than the rest: the atlas, and the finest level those are read at
   * (atlasFinerLevel): by the shader ('catmullRomLevels' has a uniform for it), or by `finerSampler` where the level is
   * the GPU's to choose. The others are read as if there were none.
   */
  atlasLevels?: { atlas: Readonly<AtlasDensity>; uniform: WebGLUniformLocation | null; level: number }
  /** Reads the atlas no finer than level 1 (createFinerAtlasSampler); made once an atlas has finer layers. */
  finerSampler?: WebGLSampler | null
  /** Canvas-sized eye-white coverage, rebuilt when the drawing buffer resizes. */
  eyeMask: Anime25DEyeMaskTarget
  /** The masks of a package that cuts layers to others (docs/format.md §5.15.2); absent until one does. */
  clipMasks?: ClipMasks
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
  bindSamplerUnits(gl, program)
  gl.enable(gl.BLEND)
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
  gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, 1)
  return bindings
}

/**
 * After the program is linked again in another atlas sampling variant (linkProgram): its uniforms are looked up
 * anew into the same bindings, which whatever draws with them holds, and its samplers put back on their units.
 */
export function refreshAnime25DRendererBindings(
  gl: WebGL2RenderingContext,
  program: WebGLProgram,
  bindings: Anime25DRendererBindings,
): void {
  Object.assign(bindings, rendererUniforms(gl, program))
  bindSamplerUnits(gl, program)
}

function bindSamplerUnits(gl: WebGL2RenderingContext, program: WebGLProgram): void {
  gl.useProgram(program)
  gl.uniform1i(requiredUniform(gl, program, 'u_texture'), 0)
  gl.uniform1i(requiredUniform(gl, program, 'u_eye_mask'), EYE_MASK_UNIT)
}

function rendererUniforms(
  gl: WebGL2RenderingContext,
  program: WebGLProgram,
): Omit<Anime25DRendererBindings, 'eyeMask'> {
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
    editShift: requiredUniform(gl, program, 'u_edit_shift'),
    editTint: requiredUniform(gl, program, 'u_edit_tint'),
    editSelected: requiredUniform(gl, program, 'u_edit_selected'),
  }
}

/**
 * While the figure is drawn from its light atlas (its surface, for the light to read) rather than its colours:
 * no tint, since its texels are not colours, and nothing with a texture of its own, which the light atlas lacks.
 */
let drawingSurface = false

export function drawAnime25DFrame(
  gl: WebGL2RenderingContext,
  program: WebGLProgram,
  bindings: Anime25DRendererBindings,
  layers: readonly Anime25DRenderableLayer[],
  atlasTexture: WebGLTexture | null,
  collarClip: CollarClipMesh | null,
  frame: Readonly<Anime25DRenderFrame>,
  work?: Anime25DFrameWork,
  surface = false,
  clips?: readonly Anime25DDrawClip[],
  /** Each layer once, whole: what the masks are made by, where `layers` has one in two places (a switch part way). */
  once: readonly Anime25DRenderableLayer[] = layers,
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
  gl.activeTexture(gl.TEXTURE0)
  if (!atlasTexture) return
  gl.bindTexture(gl.TEXTURE_2D, atlasTexture)
  gl.uniform4f(bindings.ownUv, 0, 0, 0, 0)
  const overHairAfter = lastFrontHairShowingBrows(layers)
  drawEyeMask(gl, bindings, once, frame, overHairAfter >= 0, work)
  drawClipMasks(gl, bindings, once, clips, atlasTexture, collarClip, frame, work)
  let behindDrawn = false
  const faceMarked = layers.some(seenFromBehind) && markFace(gl, bindings, layers, frame, atlasTexture, work)
  for (let index = 0; index < layers.length; index += 1) {
    const layer = layers[index]
    if (layer.follows) continue
    if (!behindDrawn && layer.source.role === 'face') {
      behindDrawn = true
      if (faceMarked) drawBehindFace(gl, bindings, layers, frame, atlasTexture, work)
    }
    const past = faceMarked && seenFromBehind(layer)
    if (past) keepWhereFace(gl, false)
    drawLayer(gl, bindings, layer, atlasTexture, collarClip, frame, work)
    // A layer an editor hides takes what follows it (a glint on it) along.
    if (!layer.editLook?.hidden) {
      for (const follower of layer.followers ?? []) drawLayer(gl, bindings, follower, atlasTexture, collarClip, frame, work)
    }
    if (past) gl.disable(gl.STENCIL_TEST)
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
  if (bindings.atlasLevels) gl.bindSampler(0, null)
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
  if (layer.editLook?.hidden) return
  const opacity = layer.frameOpacity * share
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
  // A brow drawn again over the hair (a share of it) is kept to the face's skin instead, by the eye mask.
  let clipped = share === 1 && clipTo(gl, bindings, layer)
  if (!usesOwnGeometry && collarClip) {
    drawCollarMaskedLayer(gl, bindings, collarClip, opacity)
    if (clipped) unclip(gl, bindings)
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
    // The hair is cut to its own mask, not the face's.
    if (clipped) unclip(gl, bindings)
    clipped = false
    for (const crown of layer.crownOccluders) {
      if (!crown.layer.vao || crown.layer.frameOpacity < 0.004 || crown.layer.editLook?.hidden) continue
      bindLayerUniforms(gl, bindings, crown.layer, frame)
      gl.uniform2f(bindings.crownBand, crown.start, crown.end)
      gl.uniform1f(bindings.cut, 0)
      gl.bindVertexArray(crown.layer.vao)
      const hairClipped = clipTo(gl, bindings, crown.layer)
      gl.drawElements(gl.TRIANGLES, crown.layer.indexCount, gl.UNSIGNED_SHORT, 0)
      if (hairClipped) unclip(gl, bindings)
      if (work) work.drawCalls += 1
    }
    gl.disable(gl.STENCIL_TEST)
  }
  if (clipped) unclip(gl, bindings)
}

/**
 * Ordinary `layers` drawn again over the frame, wherever the stencil the
 * caller set up passes: what the portrait draws over a modelled arm's
 * shoulder stays in front of it. `cut`, only where they are at least that
 * opaque (to mark where they are drawn, not to draw them). With `surface`, `atlasTexture` is the light atlas and
 * they are drawn as the figure's surface is: no tint, and none that carries a texture of its own. One seen from behind
 * the face (behindFace) is still only past it, by the mark the frame left (FACE_STENCIL; on the surface, markAnime25DFace),
 * within the caller's own mark.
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
    if (layer.renderKind !== 'ordinary' || !layer.vao || layer.editLook?.hidden) continue
    if (layer.frameOpacity < 0.004) continue
    if (surface && layer.ownTexture) continue
    bindLayerUniforms(gl, bindings, layer, frame)
    gl.uniform1f(bindings.cut, cut)
    gl.bindVertexArray(layer.vao)
    const own = layer.ownTexture
    if (own) {
      gl.bindTexture(gl.TEXTURE_2D, own.texture)
      gl.uniform4f(bindings.ownUv, own.uv[0], own.uv[1], own.uv[2], own.uv[3])
    }
    const clipped = clipTo(gl, bindings, layer)
    // Marking (`cut`), the caller's test passes everywhere; drawing, only where it has marked.
    if (layer.behindFace) gl.stencilFunc(gl.EQUAL, ARM3D_STENCIL, cut ? FACE_STENCIL : ARM3D_STENCIL | FACE_STENCIL)
    gl.drawElements(gl.TRIANGLES, layer.indexCount, gl.UNSIGNED_SHORT, 0)
    if (layer.behindFace) gl.stencilFunc(cut ? gl.ALWAYS : gl.EQUAL, ARM3D_STENCIL, ARM3D_STENCIL)
    if (clipped) unclip(gl, bindings)
    if (own) {
      gl.uniform4f(bindings.ownUv, 0, 0, 0, 0)
      gl.bindTexture(gl.TEXTURE_2D, atlasTexture)
    }
  }
  gl.bindVertexArray(null)
  if (bindings.atlasLevels) gl.bindSampler(0, null)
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

/** The masks of the package's clips that have a layer showing, painted by the layers each is cut to as they now lie. */
function drawClipMasks(
  gl: WebGL2RenderingContext,
  bindings: Anime25DRendererBindings,
  layers: readonly Anime25DRenderableLayer[],
  clips: readonly Anime25DDrawClip[] | undefined,
  atlasTexture: WebGLTexture,
  collarClip: CollarClipMesh | null,
  frame: Readonly<Anime25DRenderFrame>,
  work?: Anime25DFrameWork,
): void {
  if (!clips?.length) {
    // Another package's.
    bindings.clipMasks?.dispose()
    bindings.clipMasks = undefined
    return
  }
  const masks = bindings.clipMasks ??= new ClipMasks(gl)
  const shown = (clip: Anime25DDrawClip) => layers.some(layer => layer.frameOpacity >= 0.004 && !layer.editLook?.hidden && clip.layers.includes(packageNameOf(layer)))
  gl.uniform1f(bindings.eyeMaskPass, 1)
  masks.paint(clips, shown, (names) => {
    // (A mask made just now was bound here.)
    gl.bindTexture(gl.TEXTURE_2D, atlasTexture)
    for (const layer of layers) {
      // (Nor by one an editor hides: the preview is the figure without it.)
      if (layer.editLook?.hidden || !names.includes(packageNameOf(layer))) continue
      // By its drawing alone, however faint it is now, as an eye white is: what fades with its mask fades once.
      const mesh = anime25DLayerUsesOwnGeometry(layer.renderKind, Boolean(collarClip)) ? layer : collarClip!
      if (!mesh.vao) continue
      bindLayerUniforms(gl, bindings, layer, frame)
      gl.uniform1f(bindings.cut, 0)
      const own = layer.ownTexture
      if (own) {
        gl.bindTexture(gl.TEXTURE_2D, own.texture)
        gl.uniform4f(bindings.ownUv, own.uv[0], own.uv[1], own.uv[2], own.uv[3])
      }
      gl.bindVertexArray(mesh.vao)
      gl.drawElements(gl.TRIANGLES, mesh.indexCount, gl.UNSIGNED_SHORT, 0)
      if (own) {
        gl.uniform4f(bindings.ownUv, 0, 0, 0, 0)
        gl.bindTexture(gl.TEXTURE_2D, atlasTexture)
      }
      if (work) work.drawCalls += 1
    }
  })
  gl.uniform1f(bindings.eyeMaskPass, 0)
}

function packageNameOf(layer: Readonly<Anime25DRenderableLayer>): string {
  return layer.packageName ?? layer.source.name
}

/** Cuts what is drawn next to `layer`'s mask, read where an iris reads its eye's; false for a layer without one. */
function clipTo(gl: WebGL2RenderingContext, bindings: Readonly<Anime25DRendererBindings>, layer: Readonly<Anime25DRenderableLayer>): boolean {
  const mask = bindings.clipMasks?.of(packageNameOf(layer))
  // (An iris reads its own mask there.)
  if (!mask || layer.renderKind === 'iris') return false
  gl.activeTexture(gl.TEXTURE0 + EYE_MASK_UNIT)
  gl.bindTexture(gl.TEXTURE_2D, mask.texture)
  gl.activeTexture(gl.TEXTURE0)
  gl.uniform2f(bindings.eyeMaskChannel, mask.channel === 0 ? 1 : 0, mask.channel === 1 ? 1 : 0)
  return true
}

function unclip(gl: WebGL2RenderingContext, bindings: Readonly<Anime25DRendererBindings>): void {
  gl.uniform2f(bindings.eyeMaskChannel, 0, 0)
  gl.activeTexture(gl.TEXTURE0 + EYE_MASK_UNIT)
  gl.bindTexture(gl.TEXTURE_2D, bindings.eyeMask.texture)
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
  if (bindings.finerSampler) gl.deleteSampler(bindings.finerSampler)
  bindings.finerSampler = null
  bindings.atlasLevels = undefined
  bindings.clipMasks?.dispose()
  bindings.clipMasks = undefined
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
  // A preview's faded addition (editPreview.ts); 1 for any other layer, which leaves the product exactly as it was.
  const faded = layer.editLook?.opacity ?? 1
  gl.uniform1f(bindings.opacity, share === 1
    ? layer.frameOpacity * faded
    : layer.frameOpacity * share * faded)
  const multiply = layer.frameMultiply
  const tint = drawingSurface ? undefined : multiply
  gl.uniform3f(bindings.multiply, tint ? tint[0] : 1, tint ? tint[1] : 1, tint ? tint[2] : 1)
  // The light atlas is drawn as it is: a preview's colours are the figure's, not its surface's.
  const look = drawingSurface ? undefined : layer.editLook
  const shift = look?.shift
  gl.uniform4f(bindings.editShift, shift ? shift[0] : 0, shift ? shift[1] : 0, shift ? shift[2] : 0, shift ? 1 : 0)
  const dye = look?.tint
  gl.uniform3f(bindings.editTint, dye ? dye[0] : 1, dye ? dye[1] : 1, dye ? dye[2] : 1)
  gl.uniform1f(bindings.editSelected, look?.selected ? 1 : 0)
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
  const levels = bindings.atlasLevels
  if (levels) {
    const own = layer.ownTexture
    const finer = own
      ? own.texels !== undefined && texelsFiner(layer.source, own.texels, levels.atlas.texelsPerUnit)
      : atlasLayerFiner(layer.source, levels.atlas)
    const level = finer ? levels.level : 0
    if (levels.uniform) gl.uniform1f(levels.uniform, level)
    gl.bindSampler(0, level >= 1 ? bindings.finerSampler ?? null : null)
  }
  gl.uniform1f(bindings.cry, layer.cryDirection * frame.eyeCry)
  gl.uniform4f(
    bindings.atlasRect,
    layer.source.atlas.x,
    layer.source.atlas.y,
    layer.source.atlas.w,
    layer.source.atlas.h,
  )
}

/** Whether a layer is drawn from behind the face this frame, as far as it is drawn at all. */
function seenFromBehind(layer: Readonly<Anime25DRenderableLayer>): boolean {
  return Boolean(layer.behindFace && layer.frameOpacity >= 0.004 && layer.vao && !layer.editLook?.hidden)
}

/**
 * Marks FACE_STENCIL where the face is painted, for the rest of the frame; false without a face drawn, with no mark of a
 * frame before left either. A face fainter than FACE_PAINTED all over marks nothing: it hides nothing.
 */
function markFace(
  gl: WebGL2RenderingContext,
  bindings: Readonly<Anime25DRendererBindings>,
  layers: readonly Anime25DRenderableLayer[],
  frame: Readonly<Anime25DRenderFrame>,
  atlasTexture: WebGLTexture,
  work?: Anime25DFrameWork,
): boolean {
  const face = layers.find((layer) => layer.source.role === 'face')
  gl.stencilMask(FACE_STENCIL)
  gl.clear(gl.STENCIL_BUFFER_BIT)
  if (!face?.vao || face.frameOpacity < 0.004 || face.editLook?.hidden) return false
  gl.enable(gl.STENCIL_TEST)
  gl.stencilFunc(gl.ALWAYS, FACE_STENCIL, FACE_STENCIL)
  gl.stencilOp(gl.KEEP, gl.KEEP, gl.REPLACE)
  gl.colorMask(false, false, false, false)
  gl.bindTexture(gl.TEXTURE_2D, atlasTexture)
  bindLayerUniforms(gl, bindings, face, frame)
  gl.uniform1f(bindings.cut, FACE_PAINTED / face.frameOpacity)
  gl.bindVertexArray(face.vao)
  gl.drawElements(gl.TRIANGLES, face.indexCount, gl.UNSIGNED_SHORT, 0)
  if (work) work.drawCalls += 1
  gl.colorMask(true, true, true, true)
  gl.disable(gl.STENCIL_TEST)
  return true
}

/**
 * Marks the face (FACE_STENCIL) in a buffer other than the frame's own, bound now, for what is drawn again there
 * (redrawAnime25DLayers): the figure's surface, whose stencil the frame's own mark is not in. Nothing to do while
 * nothing is seen from behind the face.
 */
export function markAnime25DFace(
  gl: WebGL2RenderingContext,
  program: WebGLProgram,
  bindings: Readonly<Anime25DRendererBindings>,
  layers: readonly Anime25DRenderableLayer[],
  atlasTexture: WebGLTexture,
  frame: Readonly<Anime25DRenderFrame>,
): void {
  if (!layers.some(seenFromBehind)) return
  gl.useProgram(program)
  gl.activeTexture(gl.TEXTURE0)
  gl.uniform4f(bindings.ownUv, 0, 0, 0, 0)
  markFace(gl, bindings, layers, frame, atlasTexture)
  gl.bindVertexArray(null)
  if (bindings.atlasLevels) gl.bindSampler(0, null)
}

/** Keeps what is drawn next to where the face is marked (`onFace`), or to where it is not; until the test is disabled. */
function keepWhereFace(gl: WebGL2RenderingContext, onFace: boolean): void {
  gl.enable(gl.STENCIL_TEST)
  gl.stencilMask(0)
  gl.stencilFunc(onFace ? gl.EQUAL : gl.NOTEQUAL, FACE_STENCIL, FACE_STENCIL)
  gl.stencilOp(gl.KEEP, gl.KEEP, gl.KEEP)
}

/**
 * What is seen from behind the face, drawn just before it where the two share: the face hides it by its own soft edge.
 * The rest of it is drawn in its own place, over the hair it hangs over. Each pixel of it is drawn once, whole.
 */
function drawBehindFace(
  gl: WebGL2RenderingContext,
  bindings: Readonly<Anime25DRendererBindings>,
  layers: readonly Anime25DRenderableLayer[],
  frame: Readonly<Anime25DRenderFrame>,
  atlasTexture: WebGLTexture,
  work?: Anime25DFrameWork,
): void {
  keepWhereFace(gl, true)
  for (const layer of layers) {
    if (!seenFromBehind(layer)) continue
    if (drawingSurface && layer.ownTexture) continue
    bindLayerUniforms(gl, bindings, layer, frame)
    gl.uniform1f(bindings.cut, 0)
    const own = layer.ownTexture
    if (own) {
      gl.bindTexture(gl.TEXTURE_2D, own.texture)
      gl.uniform4f(bindings.ownUv, own.uv[0], own.uv[1], own.uv[2], own.uv[3])
    }
    gl.bindVertexArray(layer.vao)
    const clipped = clipTo(gl, bindings, layer)
    gl.drawElements(gl.TRIANGLES, layer.indexCount, gl.UNSIGNED_SHORT, 0)
    if (clipped) unclip(gl, bindings)
    if (own) {
      gl.uniform4f(bindings.ownUv, 0, 0, 0, 0)
      gl.bindTexture(gl.TEXTURE_2D, atlasTexture)
    }
    if (work) {
      work.drawnLayers += 1
      work.drawCalls += 1
    }
  }
  gl.disable(gl.STENCIL_TEST)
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
