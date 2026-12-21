// Sweeps a package through its head poses and looks for what breaks: holes that open in the figure, cracks between
// layers, triangles turned over, triangles stretched out of shape. To run again after any change to the player or
// the package.
//
//   pnpm exec tsx scripts/quality-sweep.ts <package dir> <out dir> [--size 1080] [--head 0.62] [--frame head|full]
//     [--software] [--grid 7x5x3] [--keep]
//
// Every pose of the grid (turn × nod × tilt, each from −1 to 1 through the package's motion envelope) and three
// expressions at nine poses is eased to and held 1.4 s (so what hangs has settled), then its picture and every
// layer's vertices are saved (scripts/quality-record's format, in <out dir>/sweep); scripts/quality-sweep.py reads
// them and writes poses.csv, summary.json and pictures of the worst poses into <out dir>. The python to run it with
// is $QUALITY_PYTHON (default python3; it needs numpy, opencv-python and Pillow). The saved poses are deleted after
// unless `--keep`.

import type { Clip, Segment } from './quality-record.page'
import type { Pose } from './quality-stage.page'
import { spawnSync } from 'node:child_process'
import { rmSync } from 'node:fs'
import { join } from 'node:path'
import process from 'node:process'
import { fileURLToPath } from 'node:url'
import { parseArgs, POSES, recordClips } from './quality-record'

const USAGE = 'usage: quality-sweep <package dir> <out dir> [--size 1080] [--head 0.62] [--frame head|full] [--software] [--grid 7x5x3] [--keep]'

const steps = (n: number): number[] => n === 1 ? [0] : Array.from({ length: n }, (_, i) => Math.round((-1 + 2 * i / (n - 1)) * 1000) / 1000)
const signed = (v: number): string => `${v < 0 ? '-' : '+'}${Math.abs(v).toFixed(2)}`

/** The sweep as one clip: the front, each expression at the front, then every pose, each held and named. */
export function sweepClip(yaws: number, pitches: number, rolls: number): Clip {
  const expressions: Array<[string, Pose]> = [['smile', POSES.SMILE], ['open', POSES.OPEN], ['closed', { lidL: 0, lidR: 0 }]]
  const hold = (to: Pose, key: string): Segment => ({ to, ease: 0.4, hold: 1.4, key })
  const segments: Segment[] = [{ to: {}, ease: 0, hold: 1, key: 'front' }]
  for (const roll of steps(rolls)) {
    for (const pitch of steps(pitches)) {
      for (const yaw of steps(yaws)) {
        if (yaw === 0 && pitch === 0 && roll === 0) continue
        segments.push(hold({ headYaw: yaw, headPitch: pitch, headRoll: roll }, `y${signed(yaw)}_p${signed(pitch)}_r${signed(roll)}`))
      }
    }
  }
  for (const [name, expression] of expressions) {
    segments.push(hold(expression, `front_${name}`))
    for (const pitch of [-1, 0, 1]) {
      for (const yaw of [-1, 0, 1]) {
        if (yaw === 0 && pitch === 0) continue
        segments.push(hold({ ...expression, headYaw: yaw, headPitch: pitch }, `y${signed(yaw)}_p${signed(pitch)}_r${signed(0)}_${name}`))
      }
    }
  }
  return { name: 'sweep', segments }
}

async function main(): Promise<void> {
  const argv = process.argv.slice(2)
  let grid = [7, 5, 3]
  let keep = false
  const rest: string[] = []
  for (let i = 0; i < argv.length; i++) {
    if (argv[i] === '--grid') grid = argv[++i]!.split('x').map(Number)
    else if (argv[i] === '--keep') keep = true
    else rest.push(argv[i]!)
  }
  if (grid.length !== 3 || grid.some(n => !Number.isInteger(n) || n < 1)) throw new Error(USAGE)
  const args = { ...parseArgs(rest, USAGE), solo: false, fps: 30 }
  const clip = sweepClip(grid[0]!, grid[1]!, grid[2]!)
  console.log(`sweep: ${clip.segments.length} poses`)
  await recordClips(args, [clip], true)
  const python = process.env.QUALITY_PYTHON ?? 'python3'
  const done = spawnSync(python, [fileURLToPath(new URL('quality-sweep.py', import.meta.url)), join(args.out, 'sweep'), args.out], { stdio: 'inherit' })
  if (done.status !== 0) throw new Error(`quality-sweep.py failed (${done.status ?? done.signal})`)
  if (!keep) rmSync(join(args.out, 'sweep'), { recursive: true, force: true })
}

main().catch((error: unknown) => {
  console.error(error instanceof Error ? error.message : error)
  process.exit(1)
})
