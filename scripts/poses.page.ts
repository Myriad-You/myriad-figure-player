// The page's side of scripts/poses.ts, bundled into the page as `MyriadPoses`: this player's poses of a package taken,
// and any player's drawn.

import type { Anime25DDriver } from '../src/motion/driver'
import { isRigManifest } from '../src/package/manifest/manifestValidation'
import { FigurePlayer } from '../src/player/player'
import { blendPoses, poseFromJSON, poseToJSON } from '../src/pose/pose'

export interface PoseRequest {
  /** Asked for, held still otherwise, and stepped at 60 frames a second for `seconds`. */
  driver: Partial<Record<keyof Anime25DDriver, number | boolean>>
  seconds: number
  width: number
  height: number
  /** A pose's JSON to draw in place of the frame stepped to; with `to`, blended `share` of the way to it. */
  pose?: string
  to?: string
  share?: number
}

export interface PoseAnswer {
  /** The frame's own pose; null if the figure gives none. */
  taken: string | null
  /** The canvas, as a base64 PNG: the frame stepped to, or `pose` drawn. */
  png: string
  /** Whether `pose` was this figure's and drawn. */
  drawn: boolean
}

const STILL: Partial<Anime25DDriver> = { breathing: false, torsoBreath: false, hairWind: false, idleSway: false, autoBlink: false, followPointer: false, talking: false }

export async function run(manifest: { anime25dPlayback: never }, requests: PoseRequest[]): Promise<PoseAnswer[]> {
  const answers: PoseAnswer[] = []
  for (const request of requests) {
    const canvas = document.createElement('canvas')
    const player = new FigurePlayer(canvas, manifest.anime25dPlayback, isRigManifest(manifest) ? manifest : undefined, () => 0.5)
    try {
      player.resize(request.width, request.height, 1)
      await player.loadAtlas('/atlas.png')
      player.set({ ...STILL, ...request.driver } as Partial<Anime25DDriver>)
      for (let i = 0; i < Math.max(1, Math.round(request.seconds * 60)); i++) player.tick(1 / 60)
      const pose = player.getPose()
      let drawn = false
      if (request.pose !== undefined) {
        const asked = poseFromJSON(request.pose)
        drawn = player.renderPose(request.to === undefined ? asked : blendPoses(asked, poseFromJSON(request.to), request.share ?? 0.5))
      }
      answers.push({ taken: pose && poseToJSON(pose), png: canvas.toDataURL('image/png').split(',')[1]!, drawn })
    }
    finally {
      player.dispose()
    }
  }
  return answers
}
