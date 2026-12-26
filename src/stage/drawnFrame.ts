import type { Anime25DArmVariants, DrawnArms } from '../arms/armVariantPresenter'
import type { CollarClipMesh } from '../clothes/collarRuntime'
import type { Anime25DSpinnerFrame, SpinnerSticker } from '../face/spinnerSticker'
import type { FigureLighting } from '../light/lightPass'
import type { Anime25DDrawing } from '../package/drawing'
import type { Anime25DFrameWork } from '../player/performanceTelemetry'
import type { BustFade } from '../render/bustFade'
import type { Anime25DRenderableLayer, Anime25DRendererBindings, Anime25DRenderFrame } from '../render/renderer'
import { FIGURE_ARM_HEIGHT, FIGURE_HAND_HEIGHT } from '../light/light'
import { drawAnime25DFrame, markAnime25DFace, redrawAnime25DLayers } from '../render/renderer'
import { switchedStack } from './drawSwitches'

/** All that drawing one frame takes: the live figure's, or a pose's. */
export interface DrawnFrame {
  /** In drawing order, but for what `switched` moves. */
  layers: readonly Anime25DRenderableLayer[]
  /** The package's switches and clips (docs/format.md §5.15), when it has any. */
  drawing?: Readonly<Anime25DDrawing>
  /** How far each of its switches has moved its layers, 0 … 1 (DrawSwitches). */
  switched?: readonly number[]
  collarClip: CollarClipMesh | null
  renderFrame: Anime25DRenderFrame
  arms: readonly DrawnArms[]
  sticker: Anime25DSpinnerFrame | null
}

/** What a figure draws with. */
export interface DrawingParts {
  gl: WebGL2RenderingContext
  program: WebGLProgram
  bindings: Anime25DRendererBindings
  armVariants: Anime25DArmVariants
  sticker: SpinnerSticker
  /** The figure's light, over all the rest; nothing while none is asked for. */
  lighting: FigureLighting
  /** A bust's soft lower edge, over the finished figure, light and all; null while it ends in a cut. */
  bustFade: () => BustFade | null
}

/** Draws one frame; nothing of the figure moves. Its vertices are on the GPU by now. */
export function drawFrame(parts: DrawingParts, atlas: WebGLTexture | null, frame: DrawnFrame, work?: Anime25DFrameWork): void {
  const { gl, program, bindings } = parts
  const switched = (among?: readonly Anime25DRenderableLayer[]) => switchedStack(frame.layers, frame.drawing?.switches, frame.switched, among)
  const layers = switched()
  const clips = frame.drawing?.clips
  // With a light that reads it: the figure once from its light atlas, kept as its surface; then as ever.
  const surface = atlas ? parts.lighting.surfaceFor() : null
  if (surface) {
    drawAnime25DFrame(gl, program, bindings, layers, surface, frame.collarClip, frame.renderFrame, undefined, true, clips, frame.layers)
    parts.lighting.captureSurface(gl)
  }
  drawAnime25DFrame(gl, program, bindings, layers, atlas, frame.collarClip, frame.renderFrame, work, false, clips, frame.layers)
  if (!atlas) return
  // A modelled arm goes onto the surface as it goes onto the figure, flat and in front of all the rest: what lies
  // behind a raised hand (hair, the body's edge) is not the hand's surface.
  const kept = surface && parts.lighting.surfaceTarget()
  if (surface && kept && frame.arms.length > 0) {
    gl.bindFramebuffer(gl.FRAMEBUFFER, kept)
    markAnime25DFace(gl, program, bindings, layers, surface, frame.renderFrame)
    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
  }
  parts.armVariants.drawModelled(frame.arms, gl.drawingBufferWidth, gl.drawingBufferHeight,
    (layers, cut) => redrawAnime25DLayers(gl, program, bindings, switched(layers), atlas, frame.renderFrame, cut),
    surface && kept ? { framebuffer: kept, height: FIGURE_ARM_HEIGHT, hand: FIGURE_HAND_HEIGHT, redraw: (layers) => redrawAnime25DLayers(gl, program, bindings, switched(layers), surface, frame.renderFrame, 0, true) } : null)
  if (frame.sticker) parts.sticker.paint(gl, frame.sticker, frame.renderFrame.viewWidth, frame.renderFrame.viewHeight)
  parts.lighting.paint(gl, frame.renderFrame.time, work)
  parts.bustFade()?.paint(gl, gl.drawingBufferWidth, gl.drawingBufferHeight)
}
