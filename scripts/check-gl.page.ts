// The page's side of scripts/check-gl.ts, bundled into the page as `MyriadGl`: draws the figure with this player's
// stage on a real WebGL2, unlit and then in every light, with a light atlas, a bust fade and the spinner sticker, at
// sizes that take each atlas sampling variant and back; then a figure with modelled arms (armFigure.test-support),
// raised. Reports every shader that did not compile, every program that did not link and which programs did, every
// light that left the frame as it was and every frame with nothing in it.

import type { Arm3DView } from '../src/arm3d/arm3dView'
import type { FigureLight } from '../src/light/light'
import type { Anime25DPlaybackDocument } from '../src/package/types'
import { loadArm3DRuntime } from '../src/arm3d/arm3dLoad'
import { FIGURE_CANVAS, modelledFigure } from '../src/arms/armFigure.test-support'
import { Anime25DArmVariants } from '../src/arms/armVariantPresenter'
import { AtlasReader, readAtlasOnPage } from '../src/bind/atlasReads'
import { runSteps } from '../src/bind/steps'
import { FIGURE_ARM_HEIGHT, FIGURE_HAND_HEIGHT, FIGURE_LIGHT_PRESETS } from '../src/light/light'
import { makeFigureLightAtlas } from '../src/light/lightAtlas'
import { FigureLighting } from '../src/light/lightPass'
import { Anime25DBasicDriving } from '../src/motion/basicDriving'
import { isRigManifest } from '../src/package/manifest/manifestValidation'
import { layerCropRect } from '../src/render/webglRuntime'
import { Anime25DStage } from '../src/stage/stage'
import { finerHead } from './finerHead'

interface Request {
  manifest: { anime25dPlayback: Anime25DPlaybackDocument }
  width: number
  height: number
}

/** Of one frame against another: how many pixels are apart by more than 2 of 255 and by more than 10, and the most any is. */
type Apart = [some: number, much: number, most: number]

export interface GlReport {
  renderer: string
  /** Each shader that did not compile, and each program that did not link, with what the driver said. */
  failures: string[]
  /** Shaders compiled, and of them how many different sources. */
  compiled: number
  sources: number
  linked: number
  /** Each program linked, in order, by what it draws (programName): the layers in each sampling variant, and so on. */
  programs: string[]
  /** For each light, how many pixels it changed against the unlit frame (more than 2/255 in some channel). */
  lights: Record<string, number>
  /** For each of the other frames drawn (each atlas sampling variant, the arms), how many of its pixels are drawn. */
  drawn: Record<string, number>
  /**
   * For each atlas sampling variant's frame, how many pixels the figure would cover had it been drawn whole: the
   * unlit figure's at the first size, scaled by the buffer's area.
   */
  whole: Record<string, number>
  /**
   * With the head packed twice as fine, how far the frame is from the one with it evenly packed: 1.3 times as large as
   * the atlas (its level 1 alone), 1.5 (four fifths of it) and 2 (none).
   */
  finer: [down: Apart, mixed: Apart, whole: Apart]
  /** How many pixels the spinner sticker changed against the same pose without it. */
  spinner: number
  /**
   * How many pixels of a garment the shadows cast change: by locks of hair with soft edges over it, by a collar, by a
   * thin cord; and how many of skin the hair's own shadow does: by a lock, by modelled hands and a sleeve; and how many
   * of the lock's differ once its edges read as high as an arm, as they do sharpened.
   */
  cast: { hair: number, collar: number, cord: number, lock: number, arm: number, sharpened: number }
  /** How many pixels an editor's tint changed, and how many of them to the lightness times the tint's. */
  tint: { changed: number, exact: number }
  /**
   * The modelled arms: the sides taken in modelled (a side whose model could not be bound is drawn flat), and what was
   * warned; and how many pixels of bare skin the left one draws, whose gesture keeps its whole drawn hand, and of those
   * how many the figure's surface for the light has at a sleeve's height.
   */
  arms: { modelled: string[], warned: string[], skin: number, low: number, picks: { drawn: number, front: number, clear: number, wrong: string[] } }
  /**
   * The atlas's layers as the player reads them, against a canvas kept on the CPU (willReadFrequently): how many bytes
   * the page's read and the worker's have otherwise, and how many a plain canvas has (0: this browser, on this
   * machine, cannot show a read of a plain canvas); of how many semi-transparent pixels; whether the worker did read.
   * It reads every layer twice: with the atlas, and asked for after.
   */
  reads: { page: number, worker: number, plain: number, translucent: number, inWorker: boolean }
  /** What gl.getError() said after the frames, if not NO_ERROR. */
  glError: number
}

/** Every light the player draws something different for: the presets, and one with every part of a light at once. */
const EVERYTHING: FigureLight = {
  angle: 120,
  key: { strength: 0.6, shadow: 0.6, spread: 1.4, round: 1, cel: 0.5 },
  cast: { strength: 0.6, reach: 0.03, rise: 0.1, hair: 1, hairReach: 0.02 },
  rim: { strength: 1, width: 0.01, wrap: 0.5 },
  glow: { strength: 0.5, radius: 0.03 },
  grade: { amount: 0.4, color: [1, 0.8, 0.6] },
  atmosphere: { bokeh: 1, dust: 1, seed: 3 },
}

/** What a program draws, by its fragment shader. Programs of the modelled arms are named apart, by when they link. */
function programName(fragment: string): string {
  if (fragment.includes('u_frame')) return 'light'
  if (fragment.includes('uniform float phase')) return 'spinner'
  if (fragment.includes('uniform float edge')) return 'bust fade'
  if (fragment.includes('atlas_uv(')) {
    if (fragment.includes('u_lod_bias')) return 'layers (LOD bias)'
    if (fragment.includes('u_atlas_level')) return 'layers (Catmull-Rom, by level)'
    if (fragment.includes('texPos12')) return 'layers (Catmull-Rom)'
    return 'layers'
  }
  return 'other'
}

let naming: ((fragment: string) => string) = programName

/** Counts and checks every compile and link the player asks of this page's WebGL2. */
function watchShaders(report: GlReport): void {
  const proto = WebGL2RenderingContext.prototype
  const { compileShader, linkProgram } = proto
  const sources = new Set<string>()
  proto.compileShader = function (this: WebGL2RenderingContext, shader: WebGLShader) {
    compileShader.call(this, shader)
    report.compiled += 1
    sources.add(this.getShaderSource(shader) ?? '')
    report.sources = sources.size
    if (!this.getShaderParameter(shader, this.COMPILE_STATUS) && !this.isContextLost()) {
      const source = this.getShaderSource(shader) ?? ''
      report.failures.push(`shader did not compile: ${this.getShaderInfoLog(shader)?.trim()}\n  in a shader beginning ${JSON.stringify(source.slice(0, 160))}`)
    }
  }
  proto.linkProgram = function (this: WebGL2RenderingContext, program: WebGLProgram) {
    linkProgram.call(this, program)
    report.linked += 1
    const fragment = (this.getAttachedShaders(program) ?? []).find(shader => this.getShaderParameter(shader, this.SHADER_TYPE) === this.FRAGMENT_SHADER)
    report.programs.push(naming(fragment ? this.getShaderSource(fragment) ?? '' : ''))
    if (!this.getProgramParameter(program, this.LINK_STATUS) && !this.isContextLost())
      report.failures.push(`program did not link: ${this.getProgramInfoLog(program)?.trim()}`)
  }
}

async function imageData(url: string): Promise<ImageData> {
  const image = new Image()
  image.src = url
  await image.decode()
  const canvas = document.createElement('canvas')
  canvas.width = image.naturalWidth
  canvas.height = image.naturalHeight
  const context = canvas.getContext('2d')!
  context.drawImage(image, 0, 0)
  return context.getImageData(0, 0, canvas.width, canvas.height)
}

/** The basic driving, but for a spinner sticker shown while `spinning`. */
class SpinningDriving extends Anime25DBasicDriving {
  spinning = false
  override spinnerLevel(): number {
    return this.spinning ? 1 : 0
  }
}

/**
 * A surface laid out by hand, a garment with two locks of hair, a collar and a cord over it, lit from the left with
 * cast shadows and without: on how many pixels of the garment the two differ, right of each. Then skin with a lock,
 * modelled hands and a sleeve over it, with the hair's own shadow and without. One lock's edge is a
 * pixel wide, as an outline is, the other's softer: they go through the heights between, which are a collar's. The
 * cord is three pixels wide.
 */
function castOnGarment(): GlReport['cast'] {
  const WIDTH = 480
  const canvas = document.createElement('canvas')
  canvas.width = WIDTH
  canvas.height = 1500
  const gl = canvas.getContext('webgl2', { antialias: false })!
  const lighting = new FigureLighting()
  const column = (from: number, to: number, height: number, across = 0.5): void => {
    gl.enable(gl.SCISSOR_TEST)
    gl.scissor(from, 0, to - from, canvas.height)
    gl.clearColor(across, 0.5, height, 1)
    gl.clear(gl.COLOR_BUFFER_BIT)
    gl.disable(gl.SCISSOR_TEST)
  }
  const row = (light: FigureLight, lay: () => void): Uint8Array => {
    lay()
    lighting.captureSurface(gl)
    column(0, WIDTH, 0.6)
    lighting.set(light, true)
    lighting.paint(gl, 0)
    const pixels = new Uint8Array(WIDTH * 4)
    gl.readPixels(0, 750, WIDTH, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixels)
    return pixels
  }
  const garment = (): void => {
    column(0, WIDTH, 0.45)
    column(40, 60, 0.88)
    column(60, 61, 0.62)
    column(140, 160, 0.88)
    for (const [i, height] of [0.8, 0.71, 0.62, 0.53].entries()) column(160 + i, 161 + i, height)
    column(260, 280, 0.55)
    column(380, 383, 0.55)
  }
  // Skin with a lock over it, then modelled hands and a sleeve, each hand's edge on another part of a mip texel.
  const skin = (sharpened = false): void => {
    column(0, WIDTH, 0.58)
    column(40, 60, 0.86)
    // The edges of locks over one another as Catmull-Rom has them: too high beside too low, and turned to the side.
    if (sharpened) {
      for (let x = 40; x < 60; x += 4) {
        column(x, x + 2, 0.91, 0.7)
        column(x + 2, x + 4, 0.81, 0.7)
      }
    }
    for (let i = 0; i < 8; i += 1) {
      column(120 + i * 40, 140 + i * 41, 1)
      column(140 + i * 41, 141 + i * 41, 0.79)
    }
    column(446, 460, 0.9)
  }
  const light = (strength: number, hair: number): FigureLight => ({ angle: 180, key: { strength: 0.4, shadow: 0.6 }, cast: { strength, hair } })
  const differ = (without: Uint8Array, cast: Uint8Array) => (from: number, to: number): number => {
    let count = 0
    for (let x = from; x < to; x += 1) {
      if ([0, 1, 2].some(i => Math.abs(cast[x * 4 + i]! - without[x * 4 + i]!) > 2)) count += 1
    }
    return count
  }
  const changed = differ(row(light(0, 0), garment), row(light(1, 0), garment))
  const hairs = row(light(0, 1), skin)
  const shaded = differ(row(light(0, 0), skin), hairs)
  const sharpened = differ(hairs, row(light(0, 1), () => skin(true)))(60, 120)
  const report = { hair: changed(61, 140) + changed(164, 260), collar: changed(280, 380), cord: changed(383, WIDTH), lock: shaded(60, 120), arm: shaded(120, WIDTH), sharpened }
  lighting.dispose(gl)
  return report
}

/** Whether this browser gives a WebGL2 context, and if not what it said (webglcontextcreationerror's statusMessage). */
export function webgl2(): string | null {
  const canvas = document.createElement('canvas')
  let said = ''
  canvas.addEventListener('webglcontextcreationerror', event => { said = (event as WebGLContextEvent).statusMessage })
  return canvas.getContext('webgl2') ? null : `no WebGL2: ${said || 'the browser did not say why'}`
}

export async function check({ manifest, width, height }: Request): Promise<GlReport> {
  const report: GlReport = { renderer: '', failures: [], compiled: 0, sources: 0, linked: 0, programs: [], lights: {}, drawn: {}, whole: {}, finer: [[0, 0, 0], [0, 0, 0], [0, 0, 0]], spinner: 0, cast: castOnGarment(), tint: { changed: 0, exact: 0 }, arms: { modelled: [], warned: [], skin: 0, low: 0, picks: { drawn: 0, front: 0, clear: 0, wrong: [] } }, reads: await reads(manifest.anime25dPlayback), glError: 0 }
  watchShaders(report)
  const canvas = document.createElement('canvas')
  document.body.append(canvas)
  let seed = 1
  const driving = new SpinningDriving(() => (seed = (seed * 16807) % 2147483647) / 2147483647)
  // The whole manifest goes with the playback when it is a rig manifest (bones and parts), as a host passes it.
  const stage = new Anime25DStage(canvas, manifest.anime25dPlayback, isRigManifest(manifest) ? manifest : undefined, driving, driving.shared)
  await stage.loadAtlas('/atlas.png')
  stage.resize(width, height, 1)
  const atlas = await imageData('/atlas.png')
  const surface = makeFigureLightAtlas(atlas.data, atlas.width, atlas.height, manifest.anime25dPlayback.layers)
  stage.setLightAtlas(await createImageBitmap(new ImageData(new Uint8ClampedArray(surface), atlas.width, atlas.height), { premultiplyAlpha: 'premultiply' }))
  stage.setBustFade(true)

  const gl = canvas.getContext('webgl2')!
  const info = gl.getExtension('WEBGL_debug_renderer_info')
  report.renderer = String(gl.getParameter(info ? info.UNMASKED_RENDERER_WEBGL : gl.RENDERER))
  // Each light drawn on one pose of the figure (renderPose draws a pose again to the pixel), so that the light is the
  // only thing that differs from the unlit frame: ticked, the figure would breathe and sway between frames.
  for (let i = 0; i < 3; i += 1) stage.tick(1 / 60)
  const pose = stage.getPose()
  if (!pose) throw new Error('no pose drawn')
  const frame = (light: FigureLight | null): Uint8Array => {
    stage.setLight(light, { immediate: true })
    if (!stage.renderPose(pose)) throw new Error('the pose was not drawn again')
    const pixels = new Uint8Array(canvas.width * canvas.height * 4)
    gl.readPixels(0, 0, canvas.width, canvas.height, gl.RGBA, gl.UNSIGNED_BYTE, pixels)
    return pixels
  }
  const unlit = frame(null)
  const lights: Record<string, FigureLight> = { ...FIGURE_LIGHT_PRESETS, everything: EVERYTHING }
  for (const [name, light] of Object.entries(lights)) {
    const lit = frame(light)
    let changed = 0
    for (let i = 0; i < lit.length; i += 4) {
      if (Math.abs(lit[i]! - unlit[i]!) > 2 || Math.abs(lit[i + 1]! - unlit[i + 1]!) > 2 || Math.abs(lit[i + 2]! - unlit[i + 2]!) > 2 || Math.abs(lit[i + 3]! - unlit[i + 3]!) > 2)
        changed += 1
    }
    report.lights[name] = changed
  }
  // The spinner sticker: a pose drawn with it, against the same pose with it taken out.
  const read = (): Uint8Array => {
    const pixels = new Uint8Array(canvas.width * canvas.height * 4)
    gl.readPixels(0, 0, canvas.width, canvas.height, gl.RGBA, gl.UNSIGNED_BYTE, pixels)
    return pixels
  }
  stage.setLight(null, { immediate: true })
  // An editor's tint (editPreview.ts), on the top alone: made grey first, what is only the top's is
  // the pose's lightness times the tint's colour (tinted first, it would be a grey).
  const TINT = [0x40, 0x80, 0xC0]
  stage.previewEdits({ recolor: [{ layers: ['topwear'], hue: 0, saturation: -100, lightness: 0, tint: { color: '#4080c0', strength: 100 } }] })
  if (!stage.renderPose(pose)) throw new Error('the pose was not drawn again')
  const tinted = read()
  stage.previewEdits(null)
  for (let i = 0; i < tinted.length; i += 4) {
    const off = [0, 1, 2].map(at => Math.abs(tinted[i + at]! - unlit[i + at]!))
    if (Math.max(...off) <= 2) continue
    report.tint.changed += 1
    const channels = [0, 1, 2].map(at => unlit[i + at]!)
    const grey = (Math.max(...channels) + Math.min(...channels)) / 2
    if (TINT.every((value, at) => Math.abs(tinted[i + at]! - grey * value / 255) <= 2)) report.tint.exact += 1
  }
  driving.spinning = true
  for (let i = 0; i < 30; i += 1) stage.tick(1 / 60)
  driving.spinning = false
  const spinning = stage.getPose()
  if (!spinning?.sticker) throw new Error('no spinner sticker in the pose drawn while spinning')
  if (!stage.renderPose({ ...spinning, sticker: null })) throw new Error('the pose was not drawn again')
  const without = read()
  if (!stage.renderPose(spinning)) throw new Error('the pose was not drawn again')
  const sticker = read()
  for (let i = 0; i < without.length; i += 4) {
    if (without[i] !== sticker[i] || without[i + 1] !== sticker[i + 1] || without[i + 2] !== sticker[i + 2] || without[i + 3] !== sticker[i + 3])
      report.spinner += 1
  }
  // Unlit (so nothing but the figure is drawn), the atlas drawn far smaller than it is (the LOD-bias variant of the
  // layer shader); at twice the pixels, larger (the Catmull-Rom one): the canvas's buffer is never larger than the
  // package's pixels times the device pixel ratio (atlasSampling.ts, runtimePolicy.ts); and back to the default.
  const first = { pixels: covered(without), area: canvas.width * canvas.height }
  for (const [name, scale, ratio] of [['smaller', 0.2, 1], ['larger', 1, 2], ['back', 1, 1]] as const) {
    stage.resize(Math.round(width * scale), Math.round(height * scale), ratio)
    for (let i = 0; i < 3; i += 1) stage.tick(1 / 60)
    report.drawn[name] = covered(read())
    report.whole[name] = Math.round(first.pixels * canvas.width * canvas.height / first.area)
  }
  report.glError = gl.getError()
  stage.dispose()
  await finer(report, manifest.anime25dPlayback, atlas, width, height)
  await arms(report)
  return report
}

/**
 * The figure with its head packed twice as fine, the finer pixels a check that averages to what the head was
 * (finerHead.ts): drawn a little larger than the atlas the check must not show, a little more so it must faintly, and
 * drawn twice as large it must.
 */
async function finer(report: GlReport, figure: Anime25DPlaybackDocument, even: ImageData, width: number, height: number): Promise<void> {
  const playback = structuredClone(figure)
  const picture = finerHead(playback.layers, { width: even.width, height: even.height, rgba: even.data })
  const url = await new Promise<string>((done) => {
    const canvas = document.createElement('canvas')
    canvas.width = picture.width
    canvas.height = picture.height
    canvas.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray(picture.rgba), picture.width, picture.height), 0, 0)
    canvas.toBlob(blob => done(URL.createObjectURL(blob!)))
  })
  const frames = async (document_: Anime25DPlaybackDocument, atlas: string): Promise<Uint8Array[]> => {
    const canvas = document.createElement('canvas')
    const driving = new Anime25DBasicDriving(() => 0.5)
    const stage = new Anime25DStage(canvas, document_, undefined, driving, driving.shared)
    await stage.loadAtlas(atlas)
    const gl = canvas.getContext('webgl2')!
    const drawn = [1.3, 1.5, 2].map((ratio) => {
      stage.resize(width, height, ratio)
      const pose = (stage.tick(1 / 60), stage.getPose())
      if (!pose || !stage.renderPose(pose)) throw new Error('no pose drawn')
      const pixels = new Uint8Array(canvas.width * canvas.height * 4)
      gl.readPixels(0, 0, canvas.width, canvas.height, gl.RGBA, gl.UNSIGNED_BYTE, pixels)
      return pixels
    })
    report.glError ||= gl.getError()
    stage.dispose()
    return drawn
  }
  const [fine, plain] = [await frames(playback, url), await frames(figure, '/atlas.png')]
  URL.revokeObjectURL(url)
  report.finer = fine.map((pixels, index) => {
    const apart: Apart = [0, 0, 0]
    for (let i = 0; i < pixels.length; i += 4) {
      const most = Math.max(...[0, 1, 2, 3].map(c => Math.abs(pixels[i + c]! - plain[index]![i + c]!)))
      if (most > 2) apart[0] += 1
      if (most > 10) apart[1] += 1
      apart[2] = Math.max(apart[2], most)
    }
    return apart
  }) as GlReport['finer']
}

/** The atlas's layers read by the player, on the page and in its worker, against canvases asked for here. */
async function reads({ layers }: Anime25DPlaybackDocument): Promise<GlReport['reads']> {
  const image = new Image()
  image.src = '/atlas.png'
  await image.decode()
  const drawn = (rect: [number, number, number, number], settings?: CanvasRenderingContext2DSettings): Uint8ClampedArray => {
    const canvas = document.createElement('canvas')
    canvas.width = rect[2]
    canvas.height = rect[3]
    const context = canvas.getContext('2d', settings)!
    context.drawImage(image, ...rect, 0, 0, rect[2], rect[3])
    return context.getImageData(0, 0, rect[2], rect[3]).data
  }
  const reader = new AtlasReader()
  // Every layer with the atlas in one and asked for after in the other.
  const [most, last] = [layers.slice(0, -1), layers.slice(-1)]
  const ahead = await reader.read(image, '/atlas.png', most)
  const after = await reader.read(image, '/atlas.png', last)
  await Promise.all([ahead.ahead(last), after.ahead(most)])
  // What the worker did not read is read on the page when its layer is asked for: none may be.
  const context = CanvasRenderingContext2D.prototype
  const { getImageData } = context
  let onPageReads = 0
  context.getImageData = function (...args: Parameters<typeof getImageData>) {
    onPageReads += 1
    return getImageData.apply(this, args)
  }
  const inWorker = layers.map(layer => [ahead.layer(layer)!.pixels, after.layer(layer)!.pixels] as const)
  context.getImageData = getImageData
  const onPage = readAtlasOnPage(image)
  const out = { page: 0, worker: 0, plain: 0, translucent: 0, inWorker: onPageReads === 0 }
  for (const [index, layer] of layers.entries()) {
    const rect = layerCropRect(image, layer)
    const [withAtlas, askedAfter] = inWorker[index]!
    const cpu = drawn(rect, { willReadFrequently: true })
    const read = [
      ['page', onPage.layer(layer)!.pixels],
      ['worker', withAtlas],
      ['worker', askedAfter],
      ['plain', drawn(rect)],
    ] as const
    for (const [name, pixels] of read) {
      if (pixels.length !== cpu.length) throw new Error(`the ${name} read of ${layer.name} is of another size`)
      for (let i = 0; i < cpu.length; i += 1) out[name] += pixels[i] === cpu[i] ? 0 : 1
    }
    for (let i = 3; i < cpu.length; i += 4) out.translucent += cpu[i]! > 0 && cpu[i]! < 255 ? 1 : 0
  }
  ahead.release()
  after.release()
  reader.dispose()
  return out
}

function covered(pixels: Uint8Array): number {
  let count = 0
  for (let i = 3; i < pixels.length; i += 4) count += pixels[i]! > 0 ? 1 : 0
  return count
}

/** A picture's pixels (RGBA, straight alpha) as an image a 2D canvas draws from, as the atlas is. */
async function imageOf({ width, height, pixels }: { width: number, height: number, pixels: Uint8ClampedArray }): Promise<HTMLImageElement> {
  const canvas = document.createElement('canvas')
  canvas.width = width
  canvas.height = height
  canvas.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray(pixels), width, height), 0, 0)
  const image = new Image()
  image.src = canvas.toDataURL('image/png')
  await image.decode()
  return image
}

/** Draws the whole of what is bound green, within its stencil. */
function greenSheet(gl: WebGL2RenderingContext): () => void {
  const named = naming
  naming = () => 'sheet'
  const program = gl.createProgram()
  for (const [type, source] of [
    [gl.VERTEX_SHADER, '#version 300 es\nvoid main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0); }'],
    [gl.FRAGMENT_SHADER, '#version 300 es\nprecision mediump float; out vec4 o; void main() { o = vec4(0.0, 1.0, 0.0, 1.0); }'],
  ] as const) {
    const shader = gl.createShader(type)!
    gl.shaderSource(shader, source)
    gl.compileShader(shader)
    gl.attachShader(program, shader)
  }
  gl.linkProgram(program)
  naming = named
  const none = gl.createVertexArray()
  return () => {
    gl.useProgram(program)
    gl.bindVertexArray(none)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
    gl.bindVertexArray(null)
  }
}

/** The modelled arms' programs, worked out, taken in and drawn raised on a context of their own. */
async function arms(report: GlReport): Promise<void> {
  const canvas = document.createElement('canvas')
  canvas.width = FIGURE_CANVAS.width
  canvas.height = FIGURE_CANVAS.height
  document.body.append(canvas)
  const gl = canvas.getContext('webgl2', { alpha: true, premultipliedAlpha: true, stencil: true, antialias: true, preserveDrawingBuffer: true })
  if (!gl) throw new Error('no WebGL2 for the arms')
  const { atlas, layers } = modelledFigure()
  const image = await imageOf(atlas as unknown as { width: number, height: number, pixels: Uint8ClampedArray })
  const warn = console.warn
  console.warn = (...args: unknown[]) => { report.arms.warned.push(args.map(String).join(' ')) }
  naming = fragment => `arm ${programName(fragment) === 'other' ? 'program' : programName(fragment)}`
  const presenter = new Anime25DArmVariants()
  // Readied straight through (runSteps), a modelled arm needs its code loaded first (arm3dLoad.ts).
  await loadArm3DRuntime()
  try {
    const binding = presenter.measure(layers, FIGURE_CANVAS.height, { gl, atlas: image, canvasWidth: FIGURE_CANVAS.width })
    runSteps(presenter.readySteps(binding))
    runSteps(presenter.adoptSteps(binding))
    report.arms.modelled = presenter.modelledArms().map(({ side }) => side)
    for (const { side, arm } of presenter.modelledArms()) presenter.request(side, arm.gestures[0]!.gesture)
    for (let i = 0; i <= 30; i += 1) {
      presenter.applyOpacity(i / 30)
      presenter.applyLift(i / 30)
      gl.clearColor(0, 0, 0, 0)
      gl.clear(gl.COLOR_BUFFER_BIT)
      presenter.drawModelled(presenter.drawnArms(), FIGURE_CANVAS.width, FIGURE_CANVAS.height, () => {})
    }
    const { width, height } = canvas
    const pixels = new Uint8Array(width * height * 4)
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, pixels)
    report.drawn.arms = covered(pixels)
    // Again onto a surface for the light too: a hand's skin, modelled or the drawn hand laid by it, is at a hand's height.
    const framebuffer = gl.createFramebuffer()!
    gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer)
    const texture = gl.createTexture()
    gl.bindTexture(gl.TEXTURE_2D, texture)
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, width, height)
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0)
    const stencil = gl.createRenderbuffer()
    gl.bindRenderbuffer(gl.RENDERBUFFER, stencil)
    gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH24_STENCIL8, width, height)
    gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.DEPTH_STENCIL_ATTACHMENT, gl.RENDERBUFFER, stencil)
    gl.clearColor(0, 0, 0, 0)
    gl.clear(gl.COLOR_BUFFER_BIT)
    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    presenter.drawModelled(presenter.drawnArms(), width, height, () => {}, { framebuffer, height: FIGURE_ARM_HEIGHT, hand: FIGURE_HAND_HEIGHT, redraw: () => {} })
    const surface = new Uint8Array(pixels.length)
    gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer)
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, surface)
    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    // (The figure's skin is far lighter than its sleeves: SKIN and SLEEVE, armFigure.test-support.)
    for (let i = 0; i < pixels.length; i += 4) {
      if (i / 4 % width >= width / 2 || pixels[i + 3]! < 255 || surface[i + 3]! < 255 || pixels[i + 1]! < 180) continue
      report.arms.skin += 1
      if (surface[i + 2]! < (FIGURE_ARM_HEIGHT + FIGURE_HAND_HEIGHT) / 2 * 255) report.arms.low += 1
    }
    // A pick finds the arms where they are drawn and nowhere else (below her picture's end the target still holds a
    // hand), and what the portrait draws in front of them where it is drawn over them again: raised, then hanging.
    const sheet = greenSheet(gl)
    const frame = (redraw: () => void) => {
      gl.clearColor(0, 0, 0, 0)
      gl.clear(gl.COLOR_BUFFER_BIT)
      presenter.drawModelled(presenter.drawnArms(), width, height, redraw)
      const drawn = new Uint8Array(pixels.length)
      gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, drawn)
      return drawn
    }
    for (const pose of ['raised', 'hanging']) {
      if (pose === 'hanging') {
        for (const { side } of presenter.modelledArms()) presenter.request(side, null)
        for (let i = 31; i <= 150; i += 1) {
          presenter.applyOpacity(i / 30)
          presenter.applyLift(i / 30)
        }
      }
      const drawn = frame(() => {})
      const over = frame(sheet)
      const at = (x: number, y: number) => ((height - 1 - y) * width + x) * 4
      const green = (i: number) => over[i + 1]! === 255 && over[i]! === 0
      for (let y = 3; y < height - 3; y += 11) {
        for (let x = 3; x < width - 3; x += 7) {
          const i = at(x, y)
          // (Not at an edge, of the arm or of what is in front of it.)
          const about = [at(x - 2, y), at(x + 2, y), at(x, y - 2), at(x, y + 2)]
          const solid = drawn[i + 3]! === 255
          // (Most of the canvas is clear: a quarter of that will do.)
          if (!solid && (x + y) % 4 !== 0) continue
          if (!solid && drawn[i + 3]! > 0 || about.some(k => drawn[k + 3] !== drawn[i + 3] || green(k) !== green(i))) continue
          const found = presenter.modelledAt(x + 0.5, y + 0.5, { x: 1, y: 1 }, width, height).find(({ layer }) => layer)
          const front = found?.over.some(layers => presenter.modelledArms().some(({ arm }) => arm.front === layers)) ?? false
          const { picks } = report.arms
          if (solid) picks.drawn += 1
          else picks.clear += 1
          if (solid && green(i)) picks.front += 1
          // Her picture ended just above it, it would not be there: the target it is laid in may hold it still.
          const view = Reflect.get(presenter, 'view') as Arm3DView
          const cut = solid && presenter.drawnArms().some(({ now }) => now && view.pickAt(now.bound, { ...now.frame, foot: [[0, y - 2], [width, y - 2]] }, width, height, x + 0.5, y + 0.5).alpha > 0)
          if (cut || Boolean(found) !== solid || solid && front !== green(i)) picks.wrong.push(`${pose} ${x},${y}`)
        }
      }
    }
    report.glError ||= gl.getError()
  }
  finally {
    console.warn = warn
    naming = programName
    presenter.dispose()
  }
}
