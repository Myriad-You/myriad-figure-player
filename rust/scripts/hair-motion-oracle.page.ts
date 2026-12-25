// The page's side of rust/scripts/hair-motion-oracle.ts, bundled into the page as `HairMotionOracle`: the player itself
// (`FigurePlayer`, its own driving) on a playback of locks of hair, asked each frame for a driver whole as a host asks it
// (`set`). Each frame, the driver its stage drew from (`carried`: followed, then weighted) and the one its posture
// followed (`followed`: before that weight, `poseInertia`); at each sampled frame, each lock's vertices as it placed
// them (inspect(): its deformation, before the body stage every layer takes).

import type { Anime25DDriver } from '../../src/motion/driver'
import type { Anime25DPlaybackDocument } from '../../src/package/types'
import { IDENTITY_DRIVER } from '../../src/motion/driver'
import { FigurePlayer } from '../../src/player/player'

interface Request {
  playback: Anime25DPlaybackDocument
  /** Each frame's driver numbers that are not at rest. */
  frames: Array<Partial<Record<keyof Anime25DDriver, number>>>
  /** The frames to report the locks of, by index. */
  sampled: number[]
  dt: number
  switches: Partial<Anime25DDriver>
  /** The loop asked for (`setLoop`), seconds; none if absent. */
  loop?: number
}

/** The stage's own driver and its pose inertia: what it draws from and what it hands back (`release`). */
interface Stage {
  current: Anime25DDriver
  poseInertia: { release: (pose: Anime25DDriver) => void }
}

/** A driver's numbers off their rest. */
function numbers(driver: Anime25DDriver): Record<string, number> {
  const out: Record<string, number> = {}
  for (const [key, value] of Object.entries(driver)) {
    if (typeof value === 'number' && value !== (IDENTITY_DRIVER as unknown as Record<string, unknown>)[key]) out[key] = value
  }
  return out
}

/** As short as still reads back to the same Float32. */
const f32 = (v: number) => Number(Math.fround(v).toPrecision(9))

export async function run({ playback, frames, sampled, dt, switches, loop }: Request): Promise<unknown> {
  const canvas = document.createElement('canvas')
  // With no blinks, sway, breeze or pointer, nothing in it is random; seeded all the same.
  let seed = 1
  const player = new FigurePlayer(canvas, playback, undefined, () => (seed = (seed * 16807) % 2147483647) / 2147483647)
  const { width, height } = playback.pixelCanvas
  player.resize(width, height, 1)
  await player.loadAtlas('/atlas.png')
  if (loop !== undefined) player.setLoop(loop)
  const stage = (player as unknown as { stage: Stage }).stage
  const drivers: unknown[] = []
  const samples: unknown[] = []
  for (let frame = 0; frame < frames.length; frame++) {
    player.set({ ...IDENTITY_DRIVER, ...switches, ...frames[frame] })
    player.tick(dt)
    const carried = { ...stage.current }
    const followed = { ...carried }
    stage.poseInertia.release(followed)
    drivers.push({ carried: numbers(carried), followed: numbers(followed) })
    if (!sampled.includes(frame)) continue
    const seen = player.inspect()
    samples.push({
      frame,
      layers: seen.layers.filter(layer => layer.role.endsWith('hair')).map((layer) => {
        // Placed by its own transform, which for a lock is none.
        if (Array.from(layer.transform).join() !== '1,0,0,0,1,0,0,0,1') throw new Error(`${layer.name} has a transform`)
        return { name: layer.name, placed: Array.from(layer.placed, f32) }
      }),
    })
  }
  player.dispose()
  return { drivers, samples }
}
