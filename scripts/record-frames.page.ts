// The page's side of scripts/record-frames.ts, bundled into the page as `MyriadFrames`: records the clips named (all
// when none are) and hands each frame to the script's `saveFrame` as base64.

import type { FigureFramesIndex } from '../src/anime25drig/frameRecorder'
import { FIGURE_FRAME_CLIPS, recordFigureFrames } from '../src/anime25drig/frameRecorder'
import { isRigManifest } from '../src/rig/manifestValidation'

interface Request {
  manifest: { anime25dPlayback: never }
  width?: number
  height?: number
  fps?: number
  names?: string[]
}

export async function record({ manifest, width, height, fps, names }: Request): Promise<FigureFramesIndex> {
  const save = (window as unknown as { saveFrame: (path: string, base64: string) => Promise<void> }).saveFrame
  const clips = names ? FIGURE_FRAME_CLIPS.filter(c => names.includes(c.name)) : FIGURE_FRAME_CLIPS
  const unknown = (names ?? []).filter(n => !clips.some(c => c.name === n))
  if (unknown.length > 0) throw new Error(`no clip named ${unknown.join(', ')}`)
  // The whole manifest goes with the playback when it is a rig manifest (bones and parts), as a host passes it.
  return recordFigureFrames(manifest.anime25dPlayback, '/atlas.png', isRigManifest(manifest) ? manifest : undefined, {
    width,
    height,
    fps,
    clips,
    onFrame: async (path, png) => {
      let binary = ''
      for (let i = 0; i < png.length; i += 0x8000) binary += String.fromCharCode(...png.subarray(i, i + 0x8000))
      await save(path, btoa(binary))
    },
  })
}
