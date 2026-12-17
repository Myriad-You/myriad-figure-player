// The page's side of scripts/parity.ts, bundled into the page as `MyriadParity`: one run of the player as the native
// players' comparison renders step and draw it (rust/examples/render.rs, swift/Tests/…/RenderForComparison.swift). She
// is held still (no idle sway, breathing, wind, blinks or pointer), asked for the driver, stepped at 60 frames a second
// and asked for more on the way (`then`); each frame of `seconds` is read back as a straight RGBA PNG.

import type { Anime25DBasicDriving } from '../src/anime25drig/basicDriving'
import type { Anime25DDriver } from '../src/anime25drig/driver'
import type { FigureLight } from '../src/anime25drig/light'
import { makeFigureLightAtlas } from '../src/anime25drig/lightAtlas'
import { FigurePlayer } from '../src/player'
import { isRigManifest } from '../src/rig/manifestValidation'
import { frameAt, framesBefore } from './parityFrames'

type DriverPatch = Partial<Record<keyof Anime25DDriver, number | boolean>>

/** What a case asks of her on the way, in this order, before the first frame past `at` seconds (0: before any). */
export interface ParityStep {
  at: number
  /** The package `--next` names takes the place of hers (`replaceLivePackage`), the canvas laid out anew for it. */
  package?: boolean
  driver?: DriverPatch
  /** Where the pointer is, −1…1 across and down the canvas; null: off it. */
  pointer?: [number, number] | null
  /** How strongly her driving shows the thinking sticker (`spinnerLevel`), 0 to 1; the basic driving's own is 0. */
  spinner?: number
  /** How far her driving opens her jaw past what `jaw` asks (`jawBoost`), 0 to 1, as one that speaks does; its own is 0. */
  jawBoost?: number
  /** She blinks now. */
  blink?: boolean
  /** Another light (null: none), eased toward from the light then unless `immediate`. */
  light?: FigureLight | null
  immediate?: boolean
  /** The light atlas made from the package she then has. */
  atlas?: boolean
}

export interface ParityRun {
  driver: DriverPatch
  /** The seconds she is drawn at, ascending. */
  seconds: number[]
  then?: ParityStep[]
  /** Her chances (0 to 1), taken in turn and over again: what decides her blinks. Each 0.5 without. */
  random?: number[]
  /**
   * The canvas's CSS size and device pixel ratio; its buffer is what runtimePolicy.ts makes of them (the package's
   * canvas scaled by the share of it shown, to a power, times the ratio up to 2), which the native players are asked for.
   */
  width: number
  height: number
  dpr?: number
  light?: FigureLight
  /** With `light`: the light atlas made from the package's own atlas, as a host makes it (from its straight pixels). */
  atlas?: boolean
  bustFade?: boolean
}

const STILL: Partial<Anime25DDriver> = { breathing: false, torsoBreath: false, hairWind: false, idleSway: false, autoBlink: false, followPointer: false, talking: false }

/**
 * The light atlas made from the atlas's straight pixels, which the script serves decoded (as the native players read
 * them). Premultiplied here, as its image is on upload: WebGL leaves an ImageBitmap's pixels as they were made.
 */
async function lightAtlasOf(manifest: { anime25dPlayback: { layers: never } }, name: 'atlas' | 'next'): Promise<ImageBitmap> {
  const response = await fetch(`/${name}.rgba`)
  const width = Number(response.headers.get('x-width'))
  const height = Number(response.headers.get('x-height'))
  const pixels = new Uint8ClampedArray(await response.arrayBuffer())
  const out = makeFigureLightAtlas(pixels, width, height, manifest.anime25dPlayback.layers)
  return createImageBitmap(new ImageData(new Uint8ClampedArray(out), width, height), { premultiplyAlpha: 'premultiply' })
}

/** The renderer WebGL reports, for the report. */
export function renderer(): string {
  const gl = document.createElement('canvas').getContext('webgl2')
  const info = gl?.getExtension('WEBGL_debug_renderer_info')
  const name = gl && info ? String(gl.getParameter(info.UNMASKED_RENDERER_WEBGL)) : 'unknown'
  gl?.getExtension('WEBGL_lose_context')?.loseContext()
  return name
}

/** The canvas as it is now, as a base64 PNG with its size. */
async function taken(canvas: HTMLCanvasElement): Promise<{ png: string, width: number, height: number }> {
  const blob = await new Promise<Blob | null>(resolve => canvas.toBlob(resolve, 'image/png'))
  if (!blob) throw new Error('the canvas gave no PNG')
  const bytes = new Uint8Array(await blob.arrayBuffer())
  let binary = ''
  for (let i = 0; i < bytes.length; i += 0x8000) binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000))
  return { png: btoa(binary), width: canvas.width, height: canvas.height }
}

interface Manifest { anime25dPlayback: never }

/** Each frame of the run's `seconds`, in order. `next` is the manifest of the package a step swaps in. */
export async function render(manifest: Manifest, run: ParityRun, next: Manifest | null = null): Promise<Array<{ png: string, width: number, height: number }>> {
  const canvas = document.createElement('canvas')
  document.body.append(canvas)
  const chances = run.random ?? [0.5]
  let chance = 0
  const player = new FigurePlayer(canvas, manifest.anime25dPlayback, isRigManifest(manifest) ? manifest : undefined, () => chances[chance++ % chances.length]!)
  const layOut = () => player.resize(run.width, run.height, run.dpr ?? 1)
  let live: { manifest: Manifest, name: 'atlas' | 'next' } = { manifest, name: 'atlas' }
  try {
    layOut()
    await player.loadAtlas('/atlas.png')
    if (run.light !== undefined) player.setLight(run.light, { immediate: true })
    // As the native renders: the atlas only with a light.
    if (run.light !== undefined && run.atlas) player.setLightAtlas(await lightAtlasOf(manifest, 'atlas'))
    if (run.bustFade) player.setBustFade(true)
    player.set({ ...STILL, ...run.driver } as Partial<Anime25DDriver>)
    const steps = [...run.then ?? []]
    const out = []
    let frames = 0
    for (const seconds of run.seconds) {
      for (; frames < frameAt(seconds); frames++) {
        while (steps.length > 0 && framesBefore(steps[0]!.at) <= frames) {
          const step = steps.shift()!
          if (step.package) {
            if (!next) throw new Error('a step swaps her package, and none was given (--next)')
            await player.replaceLivePackage(next.anime25dPlayback, isRigManifest(next) ? next : undefined, '/next.png')
            layOut()
            live = { manifest: next, name: 'next' }
          }
          if (step.driver) player.set(step.driver as Partial<Anime25DDriver>)
          if (step.pointer !== undefined) player.setPointer(step.pointer?.[0] ?? 0, step.pointer?.[1] ?? 0, step.pointer !== null)
          // Her driving is the basic one but for these, which it leaves at 0.
          if (step.spinner !== undefined) Object.assign(Reflect.get(player, 'driving') as Anime25DBasicDriving, { spinnerLevel: () => step.spinner! })
          if (step.jawBoost !== undefined) Object.assign(Reflect.get(player, 'driving') as Anime25DBasicDriving, { jawBoost: step.jawBoost })
          if (step.blink) player.blinkNow()
          if (step.light !== undefined) player.setLight(step.light, { immediate: step.immediate === true })
          if (step.atlas) player.setLightAtlas(await lightAtlasOf(live.manifest, live.name))
        }
        player.tick(1 / 60)
      }
      out.push(await taken(canvas))
    }
    return out
  }
  finally {
    player.dispose()
    canvas.remove()
  }
}
