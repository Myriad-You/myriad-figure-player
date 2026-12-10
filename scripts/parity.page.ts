// The page's side of scripts/parity.ts, bundled into the page as `MyriadParity`: one frame of the player as the
// native players' comparison renders draw it (rust/examples/render.rs, swift/Tests/…/RenderForComparison.swift). She is
// held still (no idle sway, breathing, wind, blinks or pointer), asked for the driver, stepped at 60 frames a second
// for `seconds` and read back as a straight RGBA PNG.

import type { Anime25DDriver } from '../src/anime25drig/driver'
import type { FigureLight } from '../src/anime25drig/light'
import { makeFigureLightAtlas } from '../src/anime25drig/lightAtlas'
import { FigurePlayer } from '../src/player'
import { isRigManifest } from '../src/rig/manifestValidation'

export interface ParityFrame {
  driver: Partial<Record<keyof Anime25DDriver, number | boolean>>
  seconds: number
  /** The canvas's CSS size; its buffer is each side rounded after `dpr`. */
  width: number
  height: number
  dpr?: number
  light?: FigureLight
  /** With `light`: the light atlas made from the package's own atlas, as a host makes it. */
  atlas?: boolean
  bustFade?: boolean
}

const STILL: Partial<Anime25DDriver> = { breathing: false, torsoBreath: false, hairWind: false, idleSway: false, autoBlink: false, followPointer: false, talking: false }

async function lightAtlasOf(manifest: { anime25dPlayback: { layers: never } }): Promise<ImageBitmap> {
  const image = await createImageBitmap(await (await fetch('/atlas.png')).blob(), { premultiplyAlpha: 'none', colorSpaceConversion: 'none' })
  const canvas = new OffscreenCanvas(image.width, image.height)
  const g = canvas.getContext('2d', { colorSpace: 'srgb' })!
  g.drawImage(image, 0, 0)
  const pixels = g.getImageData(0, 0, image.width, image.height).data
  const out = makeFigureLightAtlas(pixels, image.width, image.height, manifest.anime25dPlayback.layers)
  return createImageBitmap(new ImageData(new Uint8ClampedArray(out), image.width, image.height), { premultiplyAlpha: 'none' })
}

/** The frame as a base64 PNG, with the buffer's size and the renderer WebGL reports. */
export async function render(manifest: { anime25dPlayback: never }, frame: ParityFrame): Promise<{ png: string, width: number, height: number, renderer: string }> {
  const canvas = document.createElement('canvas')
  document.body.append(canvas)
  // Nothing in a held-still frame is random; a constant all the same.
  const player = new FigurePlayer(canvas, manifest.anime25dPlayback, isRigManifest(manifest) ? manifest : undefined, () => 0.5)
  try {
    player.resize(frame.width, frame.height, frame.dpr ?? 1)
    await player.loadAtlas('/atlas.png')
    if (frame.light !== undefined) player.setLight(frame.light, { immediate: true })
    if (frame.atlas) player.setLightAtlas(await lightAtlasOf(manifest))
    if (frame.bustFade) player.setBustFade(true)
    player.set({ ...STILL, ...frame.driver } as Partial<Anime25DDriver>)
    const frames = Math.max(1, Math.round(frame.seconds * 60))
    for (let i = 0; i < frames; i++) player.tick(1 / 60)
    const blob = await new Promise<Blob | null>(resolve => canvas.toBlob(resolve, 'image/png'))
    if (!blob) throw new Error('the canvas gave no PNG')
    const bytes = new Uint8Array(await blob.arrayBuffer())
    let binary = ''
    for (let i = 0; i < bytes.length; i += 0x8000) binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000))
    const gl = document.createElement('canvas').getContext('webgl2')
    const info = gl?.getExtension('WEBGL_debug_renderer_info')
    const renderer = gl && info ? String(gl.getParameter(info.UNMASKED_RENDERER_WEBGL)) : 'unknown'
    return { png: btoa(binary), width: canvas.width, height: canvas.height, renderer }
  }
  finally {
    player.dispose()
    canvas.remove()
  }
}
