import type { Anime25DDriver } from '../motion/driver'
import type { MeropeRigManifest } from '../package/manifest/types'
import type { Anime25DPlaybackDocument } from '../package/types'
import { IDENTITY_DRIVER } from '../motion/driver'
import { FigurePlayer } from '../player/player'
import { encodeRgbaPng, sha256Hex, straightFromReadPixels } from './framePng'

// The figure drawn by this player as sequence frames (docs/engine-export.md §4): clips of an idle breath, a blink,
// mouth shapes, expressions and the head turned eight ways, each frame read back from the canvas as a transparent PNG.
// The fallback any game engine can play. Runs in a page with WebGL2 (the studio's webview, or headless Chromium from
// scripts/record-frames.ts); the clock is the recorder's, so the same package and options make the same frames on
// the same browser and GPU.

/** One clip: from rest, the driver eased toward `set` while frames are taken. */
export interface FigureFrameClip {
  /** Its name, and its frames' folder: lower-case letters, digits and `-`. */
  name: string
  /** Whether its last frame leads back to its first. */
  loop: boolean
  /** How long it runs, in seconds. */
  seconds: number
  /** What the driver is asked for from its first frame; the figure eases there as set() eases. */
  set: Partial<Anime25DDriver>
  /** Blinks once on its first frame. */
  blink?: boolean
  /** Breathes while it runs (otherwise held still at mid-breath, so clips follow one another). */
  breathing?: boolean
  /**
   * Seconds run from rest before its first frame, unrecorded. Default 1.5, or 4 after a clip that breathed (the
   * breath fades out over about 3 s).
   */
  settle?: number
}

/** The player's breath (bodyFrames.ts): 3.4 s, so a breath recorded from a whole number of them loops. */
const BREATH_SECONDS = 3.4
const SHAPE_SECONDS = 0.4
const EXPRESSION_SECONDS = 0.8
const LOOK_SECONDS = 0.8

/** The eight ways the head turns, by compass on the picture: north is up, east is image right. */
const LOOKS: Array<[string, number, number]> = [
  ['n', 0, -1],
  ['ne', Math.SQRT1_2, -Math.SQRT1_2],
  ['e', 1, 0],
  ['se', Math.SQRT1_2, Math.SQRT1_2],
  ['s', 0, 1],
  ['sw', -Math.SQRT1_2, Math.SQRT1_2],
  ['w', -1, 0],
  ['nw', -Math.SQRT1_2, -Math.SQRT1_2],
]

/** The clips recorded unless others are given. */
export const FIGURE_FRAME_CLIPS: readonly FigureFrameClip[] = [
  { name: 'idle', loop: true, seconds: BREATH_SECONDS, set: {}, breathing: true, settle: 2 * BREATH_SECONDS },
  { name: 'blink', loop: false, seconds: 0.5, set: {}, blink: true },
  // Mouth shapes for lip sync, by the five vowels.
  { name: 'mouth-a', loop: false, seconds: SHAPE_SECONDS, set: { jaw: 0.85 } },
  { name: 'mouth-i', loop: false, seconds: SHAPE_SECONDS, set: { jaw: 0.25, mouthWide: 0.85 } },
  { name: 'mouth-u', loop: false, seconds: SHAPE_SECONDS, set: { jaw: 0.3, mouthRound: 0.85 } },
  { name: 'mouth-e', loop: false, seconds: SHAPE_SECONDS, set: { jaw: 0.5, mouthWide: 0.5 } },
  { name: 'mouth-o', loop: false, seconds: SHAPE_SECONDS, set: { jaw: 0.6, mouthRound: 0.6 } },
  { name: 'smile', loop: false, seconds: EXPRESSION_SECONDS, set: { eyeSmile: 0.85, lipCurve: 0.7 } },
  { name: 'angry', loop: false, seconds: EXPRESSION_SECONDS, set: { anger: 1, browLift: -0.7, lipCurve: -0.5 } },
  { name: 'sad', loop: false, seconds: EXPRESSION_SECONDS, set: { browLift: 0.5, lipCurve: -0.7, lidL: 0.8, lidR: 0.8, gazeY: 0.3 } },
  { name: 'surprised', loop: false, seconds: EXPRESSION_SECONDS, set: { eyeWide: 1, browLift: 0.8, jaw: 0.4, mouthRound: 0.4 } },
  { name: 'blush', loop: false, seconds: EXPRESSION_SECONDS, set: { accentBlush: 1, eyeSmile: 0.4, lipCurve: 0.4 } },
  ...LOOKS.map(([way, x, y]): FigureFrameClip => ({
    name: `look-${way}`,
    loop: false,
    seconds: LOOK_SECONDS,
    // headPitch raises the face; gazeY looks down the picture.
    set: { headYaw: 0.8 * x, headPitch: -0.8 * y, gazeX: 0.6 * x, gazeY: 0.6 * y },
  })),
]

export interface FigureFrameOptions {
  /**
   * Each frame's size in pixels; the figure is fitted inside it and centred. The player draws a figure at most twice
   * its package's canvas: in a larger frame it is that size, centred. Default: the package's canvas, scaled to 768
   * pixels wide where it is wider.
   */
  width?: number
  height?: number
  /** Frames a second. Default 30. */
  fps?: number
  clips?: readonly FigureFrameClip[]
  /** Seeds the blinks and anything else left to chance. Default 1. */
  seed?: number
  /** Each frame as it is made, in order: its path under `frames/` and its PNG. */
  onFrame?: (path: string, png: Uint8Array) => void | Promise<void>
}

/** The frames index (docs/engine-export.md §4), each clip with what drove it. */
export interface FigureFramesIndex {
  framesVersion: 1
  fps: number
  width: number
  height: number
  clips: Array<{ name: string, loop: boolean, frames: string[], set: Partial<Anime25DDriver>, blink?: boolean, breathing?: boolean }>
}

/** The rest of every number, the switches set for recording: nothing moves her but the clip. */
function restDriver(breathing: boolean): Partial<Anime25DDriver> {
  return {
    ...IDENTITY_DRIVER,
    breathing,
    torsoBreath: breathing,
    // The wind and the idle sway do not come round again within a clip, and a clip should loop or hold.
    hairWind: false,
    idleSway: false,
    autoBlink: false,
    followPointer: false,
    talking: false,
    singing: false,
    thinking: false,
  }
}

const CLIP_NAME = /^[a-z0-9][a-z0-9-]*$/
/** Names Windows keeps for devices, which no folder may have (docs/engine-export.md §4). */
const DEVICE_NAME = /^(?:con|prn|aux|nul|com\d|lpt\d)$/
/** The most frames a bundle carries (`MAX_FRAMES` in export/src/lib.rs). */
export const MAX_RECORDED_FRAMES = 60_000

/**
 * Checks the clips before anything is drawn, by the rules the bundle writer holds frames to: names that are folder
 * names, once each; times that make frames; not more frames in all than a bundle carries.
 */
export function checkFrameClips(clips: readonly FigureFrameClip[], fps: number): void {
  if (!(fps > 0 && fps <= 240)) throw new RangeError(`fps ${fps} is not over 0 and up to 240`)
  const names = new Set<string>()
  let frames = 0
  for (const clip of clips) {
    if (!CLIP_NAME.test(clip.name) || clip.name.length > 64 || DEVICE_NAME.test(clip.name)) throw new RangeError(`clip name ${JSON.stringify(clip.name)} is not lower-case letters, digits and -, or is a device's name`)
    if (names.has(clip.name)) throw new RangeError(`two clips are named ${clip.name}`)
    names.add(clip.name)
    if (!(clip.seconds > 0 && clip.seconds <= 60)) throw new RangeError(`clip ${clip.name} runs ${clip.seconds} s`)
    if (clip.settle !== undefined && !(clip.settle >= 0 && clip.settle <= 60)) throw new RangeError(`clip ${clip.name} settles ${clip.settle} s`)
    frames += frameCount(clip, fps)
  }
  if (frames > MAX_RECORDED_FRAMES) throw new RangeError(`${frames} frames, more than a bundle carries (${MAX_RECORDED_FRAMES})`)
}

/**
 * How many frames a clip has: its seconds at `fps`, rounded, at least one. A loop runs as many times over (up to 10)
 * as it takes to come out a whole number of frames, so its last frame leads into its first: the 3.4 s breath is one
 * breath at 30 or 60 fps, five at 12 or 24.
 */
export function frameCount(clip: FigureFrameClip, fps: number): number {
  if (clip.loop) {
    for (let times = 1; times <= 10; times++) {
      const frames = times * clip.seconds * fps
      if (Math.abs(frames - Math.round(frames)) < 1e-6) return Math.max(1, Math.round(frames))
    }
  }
  return Math.max(1, Math.round(clip.seconds * fps))
}

/** The stage draws the package's canvas into a buffer of it × `fitted ^ 0.85 × dpr` (runtimePolicy.ts); this asks it for one of it × `scale`, `scale` at most 2. */
function surfaceFor(width: number, height: number, scale: number): [number, number, number] {
  if (scale >= 1) return [width, height, scale]
  const fitted = scale ** (1 / 0.85)
  return [width * fitted, height * fitted, 1]
}

function mulberry32(seed: number): () => number {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6D2B79F5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

/** The canvas's pixels as drawn, whatever the stage left bound for reading (put back after). */
function readCanvas(gl: WebGL2RenderingContext, width: number, height: number, into: Uint8Array): void {
  const framebuffer = gl.getParameter(gl.READ_FRAMEBUFFER_BINDING) as WebGLFramebuffer | null
  const pack = gl.getParameter(gl.PIXEL_PACK_BUFFER_BINDING) as WebGLBuffer | null
  const alignment = gl.getParameter(gl.PACK_ALIGNMENT) as number
  gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null)
  gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null)
  gl.pixelStorei(gl.PACK_ALIGNMENT, 4)
  gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, into)
  gl.bindFramebuffer(gl.READ_FRAMEBUFFER, framebuffer)
  gl.bindBuffer(gl.PIXEL_PACK_BUFFER, pack)
  gl.pixelStorei(gl.PACK_ALIGNMENT, alignment)
}

/**
 * Records the clips of one package: the index, and each frame through `onFrame` as it is made. A frame the same as
 * one already made (a held pose) is not made again: the index names the first.
 */
export async function recordFigureFrames(
  playback: Anime25DPlaybackDocument,
  atlasUrl: string,
  rigManifest?: MeropeRigManifest,
  options: FigureFrameOptions = {},
): Promise<FigureFramesIndex> {
  const fps = options.fps ?? 30
  const clips = options.clips ?? FIGURE_FRAME_CLIPS
  checkFrameClips(clips, fps)
  const source = playback.pixelCanvas
  const defaultWidth = Math.min(768, source.width)
  const width = Math.round(options.width ?? defaultWidth)
  const height = Math.round(options.height ?? (options.width ?? defaultWidth) * source.height / source.width)
  if (!(width >= 1 && width <= 16384 && height >= 1 && height <= 16384)) throw new RangeError(`frames of ${width} × ${height}`)

  const canvas = document.createElement('canvas')
  const player = new FigurePlayer(canvas, playback, rigManifest, mulberry32(options.seed ?? 1))
  try {
    // The figure fitted inside the frame: a drawing buffer of the package's canvas at that scale (its size rounded
    // as the stage rounds it, so a little smaller when it would round over), laid centred into the frame.
    let scale = Math.min(width / source.width, height / source.height, 2)
    const [cssWidth, cssHeight] = surfaceFor(source.width, source.height, scale)
    // The stage keeps its size when asked for less than a pixel: say so, not that it drew too much.
    if (cssWidth < 1 || cssHeight < 1) throw new RangeError(`a ${width} × ${height} frame is too small for a ${source.width} × ${source.height} figure: it would be drawn under a pixel across`)
    for (let tries = 0; ; tries++) {
      player.resize(...surfaceFor(source.width, source.height, scale))
      if ((canvas.width <= width && canvas.height <= height) || tries === 20) break
      scale *= 0.999
    }
    const [bufferWidth, bufferHeight] = [canvas.width, canvas.height]
    if (bufferWidth > width || bufferHeight > height) throw new Error(`the stage draws ${bufferWidth} × ${bufferHeight}, more than a ${width} × ${height} frame`)
    const [left, top] = [Math.floor((width - bufferWidth) / 2), Math.floor((height - bufferHeight) / 2)]
    await player.loadAtlas(atlasUrl)
    const gl = canvas.getContext('webgl2')
    if (!gl) throw new Error('the player has no WebGL2 context to read')
    const read = new Uint8Array(bufferWidth * bufferHeight * 4)
    const frame = new Uint8Array(width * height * 4)
    const dt = 1 / fps
    const made = new Map<string, string>()
    const index: FigureFramesIndex = { framesVersion: 1, fps, width, height, clips: [] }
    let breathed = false
    for (const clip of clips) {
      player.set(restDriver(clip.breathing ?? false))
      for (let t = 0, settle = Math.round((clip.settle ?? (breathed ? 4 : 1.5)) * fps); t < settle; t++) player.tick(dt)
      breathed = clip.breathing ?? false
      player.set(clip.set)
      if (clip.blink) player.blinkNow()
      const frames: string[] = []
      for (let f = 0, count = frameCount(clip, fps); f < count; f++) {
        player.tick(dt)
        readCanvas(gl, bufferWidth, bufferHeight, read)
        const drawn = straightFromReadPixels(read, bufferWidth, bufferHeight)
        for (let y = 0; y < bufferHeight; y++) frame.set(drawn.subarray(y * bufferWidth * 4, (y + 1) * bufferWidth * 4), ((top + y) * width + left) * 4)
        const png = await encodeRgbaPng(frame, width, height)
        const key = sha256Hex(png)
        const same = made.get(key)
        if (same) {
          frames.push(same)
          continue
        }
        const path = `${clip.name}/${String(f).padStart(4, '0')}.png`
        made.set(key, path)
        frames.push(path)
        await options.onFrame?.(path, png)
      }
      index.clips.push({
        name: clip.name,
        loop: clip.loop,
        frames,
        set: { ...clip.set },
        ...(clip.blink ? { blink: true } : {}),
        ...(clip.breathing ? { breathing: true } : {}),
      })
    }
    return index
  }
  finally {
    player.dispose()
  }
}
