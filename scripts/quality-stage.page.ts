// Shared by the pages of scripts/quality-record.ts and scripts/quality-sweep.ts: a stage whose pose is written
// directly (no idle sway, no blink, no easing by a driving; the stage's own pose inertia and physics still run, as
// they do under any driving), framed on the head or on the whole figure, with its frames and single layers read back.

import type { Anime25DDriver } from '../src/motion/driver'
import type { Anime25DMotionEnvelopeProfile, Anime25DMotionEnvelopeResult } from '../src/motion/motionEnvelope'
import type { Anime25DInspection } from '../src/player/playerInspection'
import { Anime25DBasicDriving } from '../src/motion/basicDriving'
import { IDENTITY_DRIVER } from '../src/motion/driver'
import { projectAnime25DMotionEnvelope } from '../src/motion/motionEnvelope'
import { isRigManifest } from '../src/package/manifest/manifestValidation'
import { straightFromReadPixels } from '../src/pose/framePng'
import { Anime25DStage } from '../src/stage/stage'

export type Pose = Partial<Record<keyof Anime25DDriver, number | boolean>>

/** Everything at rest and nothing moving on its own; physics on. */
export const REST: Anime25DDriver = {
  ...IDENTITY_DRIVER,
  breathing: false,
  torsoBreath: false,
  hairWind: false,
  idleSway: false,
  autoBlink: false,
  followPointer: false,
  talking: false,
  singing: false,
  thinking: false,
  physics: true,
}

/**
 * Writes `pose` over REST into the stage's `current` every substep, through the package's own motion envelope (so
 * "full" is what the package allows) and nothing else.
 */
export class DirectDriving extends Anime25DBasicDriving {
  pose: Pose = {}
  envelope: Anime25DMotionEnvelopeProfile | null = null
  private readonly projected: Anime25DMotionEnvelopeResult = { clippedEnergy: 0, transferredEnergy: 0 }

  override bind(figure: Parameters<Anime25DBasicDriving['bind']>[0], profile: Anime25DMotionEnvelopeProfile): void {
    super.bind(figure, profile)
    this.envelope = profile
  }

  override step(dt: number, _time: number): void {
    const working = { ...REST, ...this.pose } as Anime25DDriver
    if (this.envelope) projectAnime25DMotionEnvelope(working, this.envelope, this.projected)
    this.shared.closedEyes.step(working, dt)
    Object.assign(this.shared.current, working)
    this.shared.irisRebound.step(dt, Math.max(working.lidL, working.lidR), working.eyeWide, working.gazeX, working.gazeY, false)
  }
}

/** The stage's parts this file reaches past its public face for. */
interface StageInside {
  layers: Array<{
    source: { name: string, role: string }
    atlasUvs: Float32Array
    frameOpacity: number
    vao: unknown
    editLook?: { hidden: boolean, shift: null, tint: null, selected: boolean, opacity: number }
  }>
  draw: () => void
}

/** The square (or any) window of the drawing buffer a frame is: `scale` buffer pixels per canvas pixel, its corner at (`x0`, `y0`) buffer pixels. */
export interface View { scale: number, x0: number, y0: number, width: number, height: number }

export interface QualityStage {
  canvas: HTMLCanvasElement
  stage: Anime25DStage<unknown>
  driving: DirectDriving
  gl: WebGL2RenderingContext
  pixelCanvas: { width: number, height: number }
  inside: StageInside
}

export async function makeStage(manifest: { anime25dPlayback: never }, scale: number): Promise<QualityStage> {
  const canvas = document.createElement('canvas')
  const driving = new DirectDriving(() => 0.5)
  const stage = new Anime25DStage(canvas, manifest.anime25dPlayback, isRigManifest(manifest) ? manifest : undefined, driving as never, driving.shared) as Anime25DStage<unknown>
  const pixelCanvas = (manifest.anime25dPlayback as { pixelCanvas: { width: number, height: number } }).pixelCanvas
  resizeTo(stage, pixelCanvas, scale)
  await stage.loadAtlas('/atlas.png')
  const gl = canvas.getContext('webgl2')
  if (!gl) throw new Error('no WebGL2 context to read')
  return { canvas, stage, driving, gl, pixelCanvas, inside: stage as unknown as StageInside }
}

/** A drawing buffer of the package's canvas × `scale` (the stage draws at most twice the canvas). */
export function resizeTo(stage: Anime25DStage<unknown>, pixelCanvas: { width: number, height: number }, scale: number): void {
  if (scale >= 1) {
    stage.resize(pixelCanvas.width, pixelCanvas.height, Math.min(2, scale))
  }
  else {
    const fitted = scale ** (1 / 0.85)
    stage.resize(pixelCanvas.width * fitted, pixelCanvas.height * fitted, 1)
  }
}

/** Moves the figure on by `seconds`, in sixtieths, `pose(t)` asked before each. */
export function run(q: QualityStage, seconds: number, pose?: (t: number) => Pose, from = 0): void {
  const steps = Math.max(1, Math.round(seconds * 60))
  for (let i = 1; i <= steps; i++) {
    if (pose) q.driving.pose = pose(from + i / 60)
    q.stage.tick(1 / 60)
  }
}

/** The view's pixels as drawn, straight RGBA, top row first; outside the buffer is transparent. */
export function readView(q: QualityStage, view: View): Uint8Array {
  const { gl } = q
  const [bw, bh] = [gl.drawingBufferWidth, gl.drawingBufferHeight]
  const out = new Uint8Array(view.width * view.height * 4)
  const x0 = Math.max(0, view.x0)
  const y0 = Math.max(0, view.y0)
  const x1 = Math.min(bw, view.x0 + view.width)
  const y1 = Math.min(bh, view.y0 + view.height)
  if (x1 <= x0 || y1 <= y0) return out
  const [w, h] = [x1 - x0, y1 - y0]
  const read = new Uint8Array(w * h * 4)
  gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null)
  gl.pixelStorei(gl.PACK_ALIGNMENT, 4)
  gl.readPixels(x0, bh - y1, w, h, gl.RGBA, gl.UNSIGNED_BYTE, read)
  const straight = straightFromReadPixels(read, w, h)
  for (let y = 0; y < h; y++) out.set(straight.subarray(y * w * 4, (y + 1) * w * 4), ((y0 - view.y0 + y) * view.width + (x0 - view.x0)) * 4)
  return out
}

/** Draws the frame again with only the layers `keep` says, reads the view, and puts every layer back. */
export function readSolo(q: QualityStage, view: View, keep: (index: number) => boolean): Uint8Array {
  const layers = q.inside.layers
  const before = layers.map(layer => layer.editLook)
  layers.forEach((layer, i) => {
    if (!keep(i)) layer.editLook = { hidden: true, shift: null, tint: null, selected: false, opacity: 1 }
  })
  q.inside.draw.call(q.stage)
  const pixels = readView(q, view)
  layers.forEach((layer, i) => { layer.editLook = before[i] })
  return pixels
}

/** Draws the frame as it is (after solos). */
export function redraw(q: QualityStage): void {
  q.inside.draw.call(q.stage)
}

/** Every layer's vertices as drawn, in canvas pixels, x and y interleaved; `base` the same for hair without its own follow-through. */
export function drawnVertices(seen: Anime25DInspection): Array<{ opacity: number, drawn: Float32Array, base: Float32Array | null }> {
  const put = (placed: Float32Array): Float32Array => {
    const out = new Float32Array(placed.length)
    for (let i = 0; i < placed.length; i += 2) {
      const p = seen.draw({ x: placed[i]!, y: placed[i + 1]! })
      out[i] = p.x
      out[i + 1] = p.y
    }
    return out
  }
  return seen.layers.map(layer => ({ opacity: layer.opacity, drawn: put(layer.placed), base: layer.hairBase ? put(layer.hairBase) : null }))
}

export function base64(bytes: Uint8Array): string {
  let binary = ''
  for (let i = 0; i < bytes.length; i += 0x8000) binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000))
  return btoa(binary)
}

/** The atlas's alpha, for telling which of a mesh's triangles carry paint. */
export async function atlasAlpha(): Promise<{ width: number, height: number, alpha: Uint8Array }> {
  const image = new Image()
  image.src = '/atlas.png'
  await image.decode()
  const canvas = new OffscreenCanvas(image.naturalWidth, image.naturalHeight)
  const context = canvas.getContext('2d', { willReadFrequently: true })!
  context.drawImage(image, 0, 0)
  const data = context.getImageData(0, 0, canvas.width, canvas.height).data
  const alpha = new Uint8Array(canvas.width * canvas.height)
  for (let i = 0; i < alpha.length; i++) alpha[i] = data[i * 4 + 3]!
  return { width: canvas.width, height: canvas.height, alpha }
}
