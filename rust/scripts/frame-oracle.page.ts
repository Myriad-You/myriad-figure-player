// The page's side of rust/scripts/frame-oracle.ts, bundled into the page as `FrameOracle`: the TypeScript stage on a
// package, driven frame by frame by a driver given whole each frame (no easing, no blinks), and what it drew at each
// sampled frame: every layer's opacity and its vertices where the GPU puts them (inspect().draw of each placed point),
// and the order the layers were drawn in.

import type { Anime25DDriver } from '../../src/anime25drig/driver'
import type { Anime25DDriving } from '../../src/anime25drig/driving'
import { Anime25DClosedEyePresentation } from '../../src/anime25drig/closedEyePresentation'
import { IDENTITY_DRIVER } from '../../src/anime25drig/driver'
import { Anime25DIrisRebound } from '../../src/anime25drig/irisRebound'
import { Anime25DStage } from '../../src/anime25drig/stage'

interface Request {
  manifest: { anime25dPlayback: never }
  /** Each frame's driver numbers that are not at rest. */
  frames: Array<Partial<Record<keyof Anime25DDriver, number>>>
  /** The frames to report, by index. */
  sampled: number[]
  dt: number
  switches: Partial<Anime25DDriver>
}

export async function run({ manifest, frames, sampled, dt, switches }: Request): Promise<unknown[]> {
  const shared = { current: { ...IDENTITY_DRIVER }, closedEyes: new Anime25DClosedEyePresentation(), irisRebound: new Anime25DIrisRebound() }
  let frame = 0
  const driving: Anime25DDriving = {
    directedBodyWeight: () => 0,
    jawBoost: 0,
    stickerFaceMotion: null,
    stickerFaceHeadShare: 0,
    stickerMouthShare: 1,
    // Written into the stage's own driver (it keeps the object it was given), whole each substep.
    step: () => {
      Object.assign(shared.current, IDENTITY_DRIVER, switches, frames[frame])
    },
    spinnerLevel: () => 0,
    drawn: () => {},
    frame: () => {},
    measure: () => undefined,
    bind: () => {},
    measureCapabilities: () => [],
    bindCapabilities: () => {},
  }
  const canvas = document.createElement('canvas')
  const playback = manifest.anime25dPlayback
  const stage = new Anime25DStage(canvas, playback, undefined, driving, shared)
  const { width, height } = (playback as { pixelCanvas: { width: number, height: number } }).pixelCanvas
  stage.resize(width, height, 1)
  await stage.loadAtlas('/atlas.png')
  const out: unknown[] = []
  for (frame = 0; frame < frames.length; frame++) {
    stage.tick(dt)
    if (!sampled.includes(frame)) continue
    const seen = stage.inspect()
    const pose = stage.getPose()
    const round = (v: number) => Math.round(v * 1e4) / 1e4
    out.push({
      frame,
      order: pose ? Array.from(pose.order) : null,
      layers: seen.layers.map((layer) => {
        const drawn: number[] = []
        for (let i = 0; i < layer.placed.length; i += 2) {
          const p = seen.draw({ x: layer.placed[i]!, y: layer.placed[i + 1]! })
          drawn.push(round(p.x), round(p.y))
        }
        return { name: layer.name, opacity: round(layer.opacity), drawn }
      }),
    })
  }
  stage.dispose()
  return out
}
