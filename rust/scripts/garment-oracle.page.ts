// The page's side of rust/scripts/garment-oracle.ts, bundled into the page as `GarmentOracle`: the player itself
// (`FigurePlayer`) on a package, and what it bound and drew of it: each garment's mesh as bound (its vertices at rest,
// to the bit, and its triangles), and at each sampled frame the opacity of every layer of her body (not of her head,
// which no garment moves) and its vertices where the GPU puts them, as rust/scripts/frame-oracle.page.ts gives them;
// and what rides each layer or follows it.

import type { Anime25DDriver } from '../../src/motion/driver'
import type { Anime25DPlaybackDocument } from '../../src/package/types'
import { IDENTITY_DRIVER } from '../../src/motion/driver'
import type { Anime25DGpuLayer } from '../../src/bind/layerGpuBinding'
import { GARMENT_MESH_ROLES } from '../../src/mesh/layerGrid'
import { FigurePlayer } from '../../src/player/player'

interface Request {
  manifest: { anime25dPlayback: Anime25DPlaybackDocument }
  /** Each frame's driver numbers that are not at rest. */
  frames: Array<Partial<Record<keyof Anime25DDriver, number>>>
  /** The frames to report, by index. */
  sampled: number[]
  dt: number
  switches: Partial<Anime25DDriver>
  /** The seconds she is asked to come round whole in (`setLoop`). */
  loop?: number
}

export async function run({ manifest, frames, sampled, dt, switches, loop }: Request): Promise<{ garments: unknown[], samples: unknown[], riders: unknown[] }> {
  const canvas = document.createElement('canvas')
  const playback = manifest.anime25dPlayback
  // With no blinks, sway or pointer, nothing in it is random; seeded all the same.
  let seed = 1
  const player = new FigurePlayer(canvas, playback, undefined, () => (seed = (seed * 16807) % 2147483647) / 2147483647)
  // Vertices are in the package's pixel canvas whatever the canvas's size: a small one draws faster.
  const { width, height } = playback.pixelCanvas
  player.resize(Math.round(width / 4), Math.round(height / 4), 1)
  await player.loadAtlas('/atlas.png')
  const garments = player.inspect().layers
    .filter(layer => GARMENT_MESH_ROLES.has(layer.role))
    .map(layer => ({ name: layer.name, rest: Array.from(layer.rest), indices: Array.from(layer.indices) }))
  if (loop) player.setLoop(loop)
  const samples: unknown[] = []
  for (let frame = 0; frame < frames.length; frame++) {
    player.set({ ...IDENTITY_DRIVER, ...switches, ...frames[frame] })
    player.tick(dt)
    if (!sampled.includes(frame)) continue
    const seen = player.inspect()
    const round = (v: number) => Math.round(v * 1e5) / 1e5
    samples.push({
      frame,
      layers: seen.layers.filter(layer => layer.group !== 'head').map((layer) => {
        const drawn: number[] = []
        for (let i = 0; i < layer.placed.length; i += 2) {
          const p = seen.draw({ x: layer.placed[i]!, y: layer.placed[i + 1]! })
          drawn.push(round(p.x), round(p.y))
        }
        return { name: layer.name, opacity: round(layer.opacity), drawn }
      }),
    })
  }
  // Each layer something rides (`attachmentDependents`, by name) or a modelled arm follows (`followedByArms`), as bound.
  const bound = (player as unknown as { stage: { layers: Anime25DGpuLayer[] } }).stage.layers
  const riders = bound
    .filter(layer => (layer.attachmentDependents?.length ?? 0) > 0 || (layer.followedByArms ?? 0) > 0)
    .map(layer => ({ name: layer.source.name, riders: (layer.attachmentDependents ?? []).map(rider => rider.source.name), followed: (layer.followedByArms ?? 0) > 0 }))
  player.dispose()
  return { garments, samples, riders }
}
