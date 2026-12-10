// The page's side of scripts/check-gl.ts, bundled into the page as `MyriadGl`: draws the figure with this player's
// stage on a real WebGL2, unlit and then in every light, with a light atlas, a bust fade and the spinner sticker, at
// sizes that take each atlas sampling variant, and reports every shader that did not compile and every program that
// did not link, and every light that left the frame as it was.

import type { FigureLight } from '../src/anime25drig/light'
import type { Anime25DPlaybackDocument } from '../src/anime25drig/types'
import { Anime25DBasicDriving } from '../src/anime25drig/basicDriving'
import { FIGURE_LIGHT_PRESETS } from '../src/anime25drig/light'
import { makeFigureLightAtlas } from '../src/anime25drig/lightAtlas'
import { Anime25DStage } from '../src/anime25drig/stage'
import { isRigManifest } from '../src/rig/manifestValidation'

interface Request {
  manifest: { anime25dPlayback: Anime25DPlaybackDocument }
  width: number
  height: number
}

export interface GlReport {
  renderer: string
  /** Each shader that did not compile, and each program that did not link, with what the driver said. */
  failures: string[]
  /** Shaders compiled, and of them how many different sources. */
  compiled: number
  sources: number
  linked: number
  /** For each light, how many pixels it changed against the unlit frame (more than 2/255 in some channel). */
  lights: Record<string, number>
  /** For each of the other frames drawn (the spinner, each atlas sampling variant), how many of its pixels are drawn. */
  drawn: Record<string, number>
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

export async function check({ manifest, width, height }: Request): Promise<GlReport> {
  const report: GlReport = { renderer: '', failures: [], compiled: 0, sources: 0, linked: 0, lights: {}, drawn: {}, glError: 0 }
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
  stage.setLightAtlas(await createImageBitmap(new ImageData(new Uint8ClampedArray(surface), atlas.width, atlas.height), { premultiplyAlpha: 'none' }))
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
  // The spinner sticker; then the atlas drawn far smaller than it is (the LOD-bias variant of the layer shader) and,
  // at twice the pixels, larger (the Catmull-Rom one): the canvas's buffer is never larger than the package's pixels
  // times the device pixel ratio (atlasSampling.ts, runtimePolicy.ts).
  const live = (name: string) => {
    for (let i = 0; i < 3; i += 1) stage.tick(1 / 60)
    const pixels = new Uint8Array(canvas.width * canvas.height * 4)
    gl.readPixels(0, 0, canvas.width, canvas.height, gl.RGBA, gl.UNSIGNED_BYTE, pixels)
    let covered = 0
    for (let i = 3; i < pixels.length; i += 4) covered += pixels[i]! > 0 ? 1 : 0
    report.drawn[name] = covered
  }
  driving.spinning = true
  live('spinner')
  driving.spinning = false
  for (const [name, scale, ratio] of [['smaller', 0.2, 1], ['larger', 1, 2]] as const) {
    stage.resize(Math.round(width * scale), Math.round(height * scale), ratio)
    live(name)
  }
  report.glError = gl.getError()
  stage.dispose()
  return report
}
