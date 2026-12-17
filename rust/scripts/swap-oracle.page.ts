// The page's side of rust/scripts/swap-oracle.ts, bundled into the page as `SwapOracle`: the player itself
// (`FigurePlayer`, its own driving) on one package, asked each frame for a driver whole as a host asks it (`set`), its
// package replaced by another (`replaceLivePackage`) between two frames, and what it drew at each sampled frame: every
// layer's opacity and its vertices where the GPU puts them (inspect().draw of each placed point), and the order the
// layers were drawn in. Its driving asks for the thinking sticker as `spinner` has it each frame (`spinnerLevel`, which
// the basic driving's is 0), and every frame's sticker as drawn is reported, and how far her brows show through her
// hair.

import type { Anime25DDriver } from '../../src/anime25drig/driver'
import type { Anime25DPlaybackDocument } from '../../src/anime25drig/types'
import { IDENTITY_DRIVER } from '../../src/anime25drig/driver'
import { FigurePlayer } from '../../src/player'

interface Request {
  first: Anime25DPlaybackDocument
  next: Anime25DPlaybackDocument
  /** The frame (by index) before which `next` is taken. */
  swapAt: number
  /** Each frame's driver numbers that are not at rest. */
  frames: Array<Partial<Record<keyof Anime25DDriver, number>>>
  /** The frames to report, by index. */
  sampled: number[]
  /** How long each frame took, seconds. */
  dts: number[]
  switches: Partial<Anime25DDriver>
  /** How strongly the driving asks for the thinking sticker through each frame. */
  spinner: number[]
  /** Only these layers are reported, by name. */
  lone?: string[]
}

/** The stage's own, read for the sticker it drew (`frameNow`): not part of the player's interface. */
interface Seen {
  driving: { spinnerLevel: () => number }
  stage: {
    drawn: { sticker: { amount: number; x: number; y: number; size: number } | null } | null
    layers: Array<{ source: { role: string }; overHair?: number }>
  }
}

export async function run({ first, next, swapAt, frames, sampled, dts, switches, spinner, lone }: Request): Promise<{ samples: unknown[]; stickers: unknown[]; brows: unknown[] }> {
  const canvas = document.createElement('canvas')
  // With no blinks, sway or pointer, nothing in it is random; seeded all the same.
  let seed = 1
  const player = new FigurePlayer(canvas, first, undefined, () => (seed = (seed * 16807) % 2147483647) / 2147483647)
  const { width, height } = first.pixelCanvas
  player.resize(width, height, 1)
  await player.loadAtlas('/atlas.png')
  const own = player as unknown as Seen
  let level = 0
  own.driving.spinnerLevel = () => level
  const out: unknown[] = []
  const stickers: unknown[] = []
  const brows: unknown[] = []
  const round = (v: number) => Math.round(v * 1e5) / 1e5
  for (let frame = 0; frame < frames.length; frame++) {
    // Taken between two frames: no frame is drawn while it is made.
    if (frame === swapAt) await player.replaceLivePackage(next, undefined, '/atlas.png')
    player.set({ ...IDENTITY_DRIVER, ...switches, ...frames[frame] })
    level = spinner[frame]!
    player.tick(dts[frame]!)
    const brow = own.stage.layers.find(layer => layer.source.role === 'eyebrow')
    brows.push(brow?.overHair === undefined ? null : round(brow.overHair))
    const sticker = own.stage.drawn?.sticker ?? null
    stickers.push(sticker && { amount: round(sticker.amount), x: round(sticker.x), y: round(sticker.y), size: round(sticker.size) })
    if (!sampled.includes(frame)) continue
    const seen = player.inspect()
    const pose = player.getPose()
    out.push({
      frame,
      order: pose ? Array.from(pose.order) : null,
      layers: seen.layers.filter(layer => !lone || lone.includes(layer.name)).map((layer) => {
        const drawn: number[] = []
        for (let i = 0; i < layer.placed.length; i += 2) {
          const p = seen.draw({ x: layer.placed[i]!, y: layer.placed[i + 1]! })
          drawn.push(round(p.x), round(p.y))
        }
        return { name: layer.name, opacity: round(layer.opacity), drawn }
      }),
    })
  }
  player.dispose()
  return { samples: out, stickers, brows }
}
