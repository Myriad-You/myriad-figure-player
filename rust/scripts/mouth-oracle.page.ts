// The page's side of rust/scripts/mouth-oracle.ts, bundled into the page as `MouthOracle`: the player itself
// (`FigurePlayer`, its own driving) on a package, asked each frame for a driver whole as a host asks it (`set`), its
// package replaced (`replaceLivePackage`) between two frames where it is to be, and how far each of her mouths shows in
// every frame.

import type { Anime25DDriver } from '../../src/anime25drig/driver'
import type { Anime25DPlaybackDocument } from '../../src/anime25drig/types'
import { IDENTITY_DRIVER } from '../../src/anime25drig/driver'
import { FigurePlayer } from '../../src/player'

interface Request {
  packages: Anime25DPlaybackDocument[]
  /** Which package each frame is drawn of; another than the frame before's is taken before it. */
  of: number[]
  /** Each frame's driver numbers that are not at rest. */
  frames: Array<Partial<Record<keyof Anime25DDriver, number>>>
  /** How long each frame took, seconds. */
  dts: number[]
  switches: Partial<Anime25DDriver>
  /** The `fade` of each mouth reported. */
  mouths: string[]
}

export async function run({ packages, of, frames, dts, switches, mouths }: Request): Promise<number[][]> {
  const player = new FigurePlayer(document.createElement('canvas'), packages[of[0]!]!, undefined, () => 0.5)
  const { width, height } = packages[0]!.pixelCanvas
  player.resize(width, height, 1)
  await player.loadAtlas('/atlas.png')
  const out: number[][] = []
  for (let frame = 0; frame < frames.length; frame++) {
    if (frame > 0 && of[frame] !== of[frame - 1]) await player.replaceLivePackage(packages[of[frame]!]!, undefined, '/atlas.png')
    player.set({ ...IDENTITY_DRIVER, ...switches, ...frames[frame] })
    player.tick(dts[frame]!)
    const layers = new Map(packages[of[frame]!]!.layers.map(layer => [layer.name, layer.fade]))
    const seen = player.inspect().layers.filter(layer => mouths.includes(layers.get(layer.name) ?? ''))
    out.push(mouths.map(fade => Math.round(seen.find(layer => layers.get(layer.name) === fade)!.opacity * 1e6) / 1e6))
  }
  player.dispose()
  return out
}
