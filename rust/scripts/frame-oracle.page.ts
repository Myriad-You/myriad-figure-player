// The page's side of rust/scripts/frame-oracle.ts, bundled into the page as `FrameOracle`: the player itself
// (`FigurePlayer`, its own driving) on a package, asked each frame for a driver whole as a host asks it (`set`), and
// what it drew at each sampled frame: every layer's opacity and its vertices where the GPU puts them (inspect().draw
// of each placed point), and the order the layers were drawn in.

import type { Anime25DDriver } from '../../src/anime25drig/driver'
import type { Anime25DPlaybackDocument } from '../../src/anime25drig/types'
import { IDENTITY_DRIVER } from '../../src/anime25drig/driver'
import { FigurePlayer } from '../../src/player'

interface Request {
  manifest: { anime25dPlayback: Anime25DPlaybackDocument }
  /** Each frame's driver numbers that are not at rest. */
  frames: Array<Partial<Record<keyof Anime25DDriver, number>>>
  /** The frames to report, by index. */
  sampled: number[]
  dt: number
  switches: Partial<Anime25DDriver>
  /** Only these layers' (by name) when given. */
  only?: string[]
  /** How many of each layer's vertices are reported at most, evenly from the first; all of them when not given. */
  most?: number
}

export async function run({ manifest, frames, sampled, dt, switches, only, most }: Request): Promise<unknown[]> {
  const canvas = document.createElement('canvas')
  const playback = manifest.anime25dPlayback
  // With no blinks, sway or pointer, nothing in it is random; seeded all the same.
  let seed = 1
  const player = new FigurePlayer(canvas, playback, undefined, () => (seed = (seed * 16807) % 2147483647) / 2147483647)
  const { width, height } = playback.pixelCanvas
  player.resize(width, height, 1)
  await player.loadAtlas('/atlas.png')
  const out: unknown[] = []
  for (let frame = 0; frame < frames.length; frame++) {
    player.set({ ...IDENTITY_DRIVER, ...switches, ...frames[frame] })
    player.tick(dt)
    if (!sampled.includes(frame)) continue
    const seen = player.inspect()
    const pose = player.getPose()
    const round = (v: number) => Math.round(v * 1e5) / 1e5
    out.push({
      frame,
      order: pose ? Array.from(pose.order) : null,
      layers: seen.layers.filter((layer) => !only || only.includes(layer.name)).map((layer) => {
        const drawn: number[] = []
        const step = most === undefined ? 1 : Math.ceil(layer.placed.length / 2 / most) | 1
        for (let i = 0; i < layer.placed.length; i += 2 * step) {
          const p = seen.draw({ x: layer.placed[i]!, y: layer.placed[i + 1]! })
          drawn.push(round(p.x), round(p.y))
        }
        return { name: layer.name, opacity: round(layer.opacity), drawn, ...(most !== undefined ? { vertices: layer.placed.length / 2, every: step } : {}) }
      }),
    })
  }
  player.dispose()
  return out
}
