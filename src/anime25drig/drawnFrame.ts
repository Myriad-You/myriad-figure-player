import type { Anime25DArmVariants, DrawnArms } from './armVariantPresenter'
import type { AtlasSamplingOptions, AtlasSamplingPasses, AtlasSamplingPlan } from './atlasSampling'
import type { CollarClipMesh } from './collarRuntime'
import type { FigureLighting } from './lightPass'
import type { Anime25DFrameWork } from './performanceTelemetry'
import type { Anime25DRenderableLayer, Anime25DRendererBindings, Anime25DRenderFrame } from './renderer'
import type { Anime25DSpinnerFrame, SpinnerSticker } from './spinnerSticker'
import { FIGURE_ARM_HEIGHT, FIGURE_HAND_HEIGHT } from './light'
import { drawAnime25DFrame, recordAnime25DTaaFrame, redrawAnime25DLayers, setAnime25DTaaJitter } from './renderer'

/** All that drawing one frame takes: the live figure's, or a pose's. */
export interface DrawnFrame {
  /** In drawing order. */
  layers: readonly Anime25DRenderableLayer[]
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
  /** 试验：图集取样方式（atlasSampling.ts）；没有就是默认。 */
  sampling?: FrameSampling
}

/** 试验：这一帧怎么取样图集。 */
export interface FrameSampling {
  options: Readonly<AtlasSamplingOptions>
  passes: AtlasSamplingPasses
  /** 本帧的方案；需要时把程序换成它的变体。 */
  plan: () => AtlasSamplingPlan
}

/** Draws one frame; nothing of the figure moves. Its vertices are on the GPU by now. */
export function drawFrame(parts: DrawingParts, atlas: WebGLTexture | null, frame: DrawnFrame, work?: Anime25DFrameWork): void {
  const sampling = parts.sampling
  const plan = sampling?.plan()
  if (!sampling || !plan || plan.pass === 'none') {
    drawFigure(parts, atlas, frame, work)
    return
  }
  sampling.passes.begin(plan)
  if (plan.pass === 'taa') {
    const size = sampling.passes.size()!
    const [jx, jy] = sampling.passes.jitter(sampling.options.taaJitter)
    setAnime25DTaaJitter(size[0], size[1], jx, jy)
  }
  try {
    drawFigure(parts, atlas, frame, work)
    if (plan.pass === 'taa') recordAnime25DTaaFrame(parts.gl, parts.bindings, frame.layers, frame.renderFrame)
  } finally {
    sampling.passes.end(sampling.options)
  }
}

function drawFigure(parts: DrawingParts, atlas: WebGLTexture | null, frame: DrawnFrame, work?: Anime25DFrameWork): void {
  const { gl, program, bindings } = parts
  // With a light that reads it: the figure once from its light atlas, kept as its surface; then as ever.
  const surface = atlas ? parts.lighting.surfaceFor() : null
  if (surface) {
    drawAnime25DFrame(gl, program, bindings, frame.layers, surface, frame.collarClip, frame.renderFrame, undefined, true)
    parts.lighting.captureSurface(gl)
  }
  drawAnime25DFrame(gl, program, bindings, frame.layers, atlas, frame.collarClip, frame.renderFrame, work)
  if (!atlas) return
  // A modelled arm goes onto the surface as it goes onto the figure, flat and in front of all the rest: what lies
  // behind a raised hand (hair, the body's edge) is not the hand's surface.
  const kept = surface && parts.lighting.surfaceTarget()
  parts.armVariants.drawModelled(frame.arms, gl.drawingBufferWidth, gl.drawingBufferHeight,
    (layers, cut) => redrawAnime25DLayers(gl, program, bindings, layers, atlas, frame.renderFrame, cut),
    surface && kept ? { framebuffer: kept, height: FIGURE_ARM_HEIGHT, hand: FIGURE_HAND_HEIGHT, redraw: (layers) => redrawAnime25DLayers(gl, program, bindings, layers, surface, frame.renderFrame, 0, true) } : null)
  if (frame.sticker) parts.sticker.paint(gl, frame.sticker, frame.renderFrame.viewWidth, frame.renderFrame.viewHeight)
  parts.lighting.paint(gl, frame.renderFrame.time, work)
}
