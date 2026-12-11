// The page's side of rust/scripts/canvas-oracle.ts, bundled into the page as `CanvasOracle`: `composeArm3DPicture`
// itself, on the atlas the script serves, each job's picture as getImageData gives it.

import { composeArm3DPicture } from '../../src/anime25drig/arm3dPrepare'

interface Job {
  rect: number[]
  size?: number[]
  blur?: number
  layers: Array<{ x: number; y: number; w: number; h: number; atlas: { x: number; y: number; w: number; h: number } }>
}

export async function run(jobs: Job[]): Promise<number[][]> {
  const atlas = new Image()
  atlas.src = '/atlas.png'
  await atlas.decode()
  return jobs.map((job) => {
    const [x, y, w, h] = job.rect as [number, number, number, number]
    const size = job.size ? { width: job.size[0]!, height: job.size[1]! } : undefined
    return [...composeArm3DPicture(atlas, job.layers, { x, y, w, h }, size, job.blur ?? 0).pixels]
  })
}
