// Records a package pushed straight to head poses, for measuring it as a reference video is measured (frame by frame,
// on full-size frames): the head turned, nodded, tilted, the four diagonals, a sudden stop, and two expressions held
// at three poses. Nothing drives the figure but the clip: no idle sway, no blinks, no breath, no wind, no easing by a
// driving. The stage's own pose inertia and its physics run as they do in any player.
//
//   pnpm exec tsx scripts/quality-record.ts <package dir> <out dir> [--clips yaw,pitch,…] [--size 1080] [--head 0.62]
//     [--frame head|full] [--fps 30] [--settle 16] [--resume] [--no-solo] [--software]
//
// <out dir>/<clip>/ gets:
//   frames/NNNN.png   each frame, straight RGBA on transparent (lay it on white to look at it)
//   verts/NNNN.f32    every layer's vertices as drawn that frame, canvas pixels: per layer its opacity, then x, y
//                     interleaved, then (hair layers) the same without the hair's own follow-through
//   static/           rest.f32 (the meshes as bound), uv.f32 (their atlas coordinates), indices.u16
//   solo/NNNN/III.png each visible layer drawn alone at the frames the clip marks (the end of a hold), cropped;
//                     III.seen.png, the same box, opaque where the layer is seen in the picture (where the picture
//                     changes when the layer is taken out of it: not judged by colour)
//   clip.json         the view (frame pixel = canvas pixel × scale − (x0, y0)), the layers, per frame what was
//                     asked, what the stage drew (after its inertia), and the solos' places; and what recorded it
//                     (`recorded`: the player's commit, the package's checksums, how it was framed)
//
// A hold that names a key frame goes on until the figure is still (no coordinate of any vertex ranging over more
// than 0.25 px in the last 1.3 s: scripts/quality-still.json, the rule scripts/quality-measure.py's "at rest" is held
// to as well), for `--settle` seconds in all at most (0: every hold as long as written): what hangs is read where it
// comes to rest, however long it swings. A key frame says whether it was (`held.still`).
//
// A clip already in <out dir> is recorded again, over the old one. With `--resume` it is kept if its clip.json says
// it is this clip of this package drawn by this player (the same commit, nothing uncommitted) and framed the same.
//
// `--frame head` (default) frames the head: its outline at eye height is `--head` of the frame's width; `full` fits
// the whole canvas. "Full" is ±1 through the package's own motion envelope. Chromium draws with the GPU (Metal on
// macOS); `--software` uses SwiftShader. Waits while the disk has under 9 GB free.

import type { Clip, HeadMeasure, RecordAnswer } from './quality-record.page'
import type { RecordingStamp } from './quality-rules'
import type { Pose, View } from './quality-stage.page'
import { Buffer } from 'node:buffer'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import process from 'node:process'
import { fileURLToPath } from 'node:url'
import { build } from 'esbuild'
import { chromium } from 'playwright'
import { staleReason } from './quality-rules'

const USAGE = 'usage: quality-record <package dir> <out dir> [--clips a,b] [--size 1080] [--head 0.62] [--frame head|full] [--fps 30] [--settle 16] [--resume] [--no-solo] [--software]'

const L: Pose = { headYaw: -1 }
const R: Pose = { headYaw: 1 }
const U: Pose = { headPitch: 1 }
const D: Pose = { headPitch: -1 }
const SMILE: Pose = { lidL: 0, lidR: 0, eyeSmile: 1, lipCurve: 0.7 }
const OPEN: Pose = { jaw: 0.85 }

/** There and back along one axis: rest, one end, rest, the other end, rest. Each way 0.6 s, eased; each end held. */
function sweep(name: string, a: Pose, keyA: string, b: Pose, keyB: string, hold = 1): Clip {
  return {
    name,
    segments: [
      { to: {}, ease: 0, hold: 0.5, key: 'front' },
      { to: a, ease: 0.6, hold, key: keyA },
      { to: {}, ease: 0.6, hold: 0.3, key: 'front2' },
      { to: b, ease: 0.6, hold, key: keyB },
      { to: {}, ease: 0.6, hold: 0.5, key: 'front3' },
    ],
  }
}

const there = (to: Pose, key: string, hold = 0.8): Clip['segments'] => [{ to, ease: 0.6, hold, key }, { to: {}, ease: 0.6, hold: 0.2 }]

export const POSES = { L, R, U, D, SMILE, OPEN }

export const CLIPS: readonly Clip[] = [
  sweep('yaw', L, 'left', R, 'right'),
  sweep('pitch', U, 'up', D, 'down'),
  sweep('roll', { headRoll: -1 }, 'roll-neg', { headRoll: 1 }, 'roll-pos', 1.2),
  { name: 'diag', segments: [{ to: {}, ease: 0, hold: 0.4, key: 'front' }, ...there({ ...L, ...U }, 'left-up'), ...there({ ...R, ...U }, 'right-up'), ...there({ ...L, ...D }, 'left-down'), ...there({ ...R, ...D }, 'right-down')] },
  // A turn in 0.2 s (as fast as the stage's inertia lets the head go), then nothing for 4 s, and longer while anything
  // still swings (`--settle`): what is measured after the stop is measured against where it comes to rest. And back
  // the same way.
  { name: 'stop', segments: [{ to: {}, ease: 0, hold: 0.5, key: 'front' }, { to: L, ease: 0.2, hold: 4, linear: true, key: 'left' }, { to: {}, ease: 0.2, hold: 4, linear: true, key: 'front2' }] },
  { name: 'stop-roll', segments: [{ to: {}, ease: 0, hold: 0.5, key: 'front' }, { to: { headRoll: 1 }, ease: 0.2, hold: 4, linear: true, key: 'roll-pos' }, { to: {}, ease: 0.2, hold: 4, linear: true, key: 'front2' }] },
  {
    name: 'expr',
    segments: [
      { to: SMILE, ease: 0.4, hold: 0.8, key: 'smile-front' },
      { to: { ...SMILE, ...L }, ease: 0.5, hold: 0.8, key: 'smile-left' },
      { to: { ...SMILE, ...L, ...U }, ease: 0.5, hold: 0.8, key: 'smile-left-up' },
      { to: OPEN, ease: 0.6, hold: 0.8, key: 'open-front' },
      { to: { ...OPEN, ...L }, ease: 0.5, hold: 0.8, key: 'open-left' },
      { to: { ...OPEN, ...L, ...U }, ease: 0.5, hold: 0.8, key: 'open-left-up' },
      { to: {}, ease: 0.5, hold: 0.3 },
    ],
  },
]

export interface Args { pkg: string, out: string, clips?: string[], size: number, head: number, frame: 'head' | 'full', fps: number, settle: number, resume: boolean, solo: boolean, software: boolean }

/** `clip` with every hold that names a key frame going on until the figure is still, `seconds` in all at most. */
export function untilStill(clip: Clip, seconds: number): Clip {
  return { ...clip, segments: clip.segments.map(segment => segment.key && seconds > segment.hold ? { ...segment, untilStill: seconds } : segment) }
}

/** What a recording made now is made of and with (see RecordingStamp). */
export function recordingStamp(args: Args, keysOnly: boolean): RecordingStamp {
  const repo = fileURLToPath(new URL('..', import.meta.url))
  const git = (...command: string[]): string | null => {
    try {
      return execFileSync('git', command, { cwd: repo, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim()
    }
    catch {
      return null
    }
  }
  const changes = git('status', '--porcelain')
  const sha = (file: string): string => createHash('sha256').update(readFileSync(join(args.pkg, file))).digest('hex')
  return {
    player: { commit: git('rev-parse', 'HEAD'), dirty: changes === null || changes !== '' },
    package: { manifest: sha('manifest.json'), atlas: sha('atlas.png') },
    options: { size: args.size, head: args.head, frame: args.frame, fps: args.fps, solo: args.solo, software: args.software, keysOnly },
  }
}

export function parseArgs(argv: string[], usage = USAGE): Args {
  const paths: string[] = []
  const args: Partial<Args> = { size: 1080, head: 0.62, frame: 'head', fps: 30, settle: 16, resume: false, solo: true, software: false }
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]!
    const value = (): string => {
      const v = argv[++i]
      if (v === undefined) throw new Error(usage)
      return v
    }
    if (arg === '--clips') args.clips = value().split(',')
    else if (arg === '--size') args.size = Number(value())
    else if (arg === '--head') args.head = Number(value())
    else if (arg === '--frame') args.frame = value() as Args['frame']
    else if (arg === '--fps') args.fps = Number(value())
    else if (arg === '--settle') args.settle = Number(value())
    else if (arg === '--resume') args.resume = true
    else if (arg === '--no-solo') args.solo = false
    else if (arg === '--software') args.software = true
    else if (arg.startsWith('--')) throw new Error(`unknown option ${arg}\n${usage}`)
    else paths.push(arg)
  }
  if (paths.length !== 2 || !Number.isFinite(args.settle) || args.settle! < 0) throw new Error(usage)
  return { ...args, pkg: resolve(paths[0]!), out: resolve(paths[1]!) } as Args
}

/** Free space on the volume `path` is on, in GB. */
export function freeGb(path: string): number {
  const line = execFileSync('df', ['-k', path], { encoding: 'utf8' }).trim().split('\n').at(-1)!
  return Number(line.split(/\s+/)[3]) / 1024 / 1024
}

export async function waitForDisk(path: string, gb = 9): Promise<void> {
  for (let waited = 0; freeGb(path) < gb; waited++) {
    if (waited === 0) console.log(`under ${gb} GB free: waiting`)
    await new Promise(done => setTimeout(done, 30_000))
  }
}

export async function bundle(entry: string, globalName: string): Promise<string> {
  const bundled = await build({ entryPoints: [fileURLToPath(new URL(entry, import.meta.url))], bundle: true, format: 'iife', globalName, platform: 'browser', target: 'es2022', write: false, logLevel: 'warning' })
  return bundled.outputFiles[0]!.text
}

export function launchArgs(software: boolean): string[] {
  if (software) return ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader']
  return process.platform === 'darwin' ? ['--use-angle=metal'] : ['--enable-unsafe-swiftshader']
}

/** Records `clips` of the package into `<args.out>/<clip's name>/`; `keysOnly` saves only the frames a hold names. */
export async function recordClips(args: Args, clips: readonly Clip[], keysOnly = false): Promise<void> {
  const manifestText = readFileSync(join(args.pkg, 'manifest.json'), 'utf8')
  const atlas = readFileSync(join(args.pkg, 'atlas.png'))
  const script = await bundle('quality-record.page.ts', 'MyriadQuality')
  const stamp = recordingStamp(args, keysOnly)
  if (stamp.player.dirty) console.log('the player has changes not committed: the recording\'s commit does not say what drew it')
  mkdirSync(args.out, { recursive: true })

  const browser = await chromium.launch({ headless: true, args: launchArgs(args.software) })
  try {
    let view: View | null = null
    for (const written of clips) {
      const clip = untilStill(written, args.settle)
      const dir = join(args.out, clip.name)
      if (existsSync(join(dir, 'clip.json'))) {
        // Never left as it is unasked: after a change to the player the folder would give the numbers from before it.
        const stale = args.resume ? staleReason(JSON.parse(readFileSync(join(dir, 'clip.json'), 'utf8')), stamp, clip) : 'not asked to keep it (--resume)'
        if (stale === null) {
          console.log(`${clip.name}: already recorded by this player from this package, kept`)
          continue
        }
        console.log(`${clip.name}: recorded before, recording again (${stale})`)
      }
      // Only what a recording writes is taken away, whatever else the folder holds.
      for (const made of ['clip.json', 'frames', 'verts', 'static', 'solo']) rmSync(join(dir, made), { recursive: true, force: true })
      await waitForDisk(args.out)
      // A page per clip: each starts from a figure just made, and the last one's buffers are let go.
      const page = await browser.newPage()
      page.on('console', message => message.type() === 'error' && console.error(`page: ${message.text()}`))
      page.on('pageerror', error => console.error(`page: ${error.message}`))
      await page.route('http://figure.test/**', (route) => {
        const path = new URL(route.request().url()).pathname
        if (path === '/') return route.fulfill({ contentType: 'text/html', body: '<!doctype html><meta charset="utf-8"><body></body>' })
        if (path === '/atlas.png') return route.fulfill({ contentType: 'image/png', body: atlas })
        return route.fulfill({ status: 404 })
      })
      await page.goto('http://figure.test/')
      await page.addScriptTag({ content: script })
      await page.evaluate(`window.qualityManifest = ${manifestText}`)
      let saved = 0
      await page.exposeFunction('saveFile', (path: string, base64: string) => {
        const file = join(dir, path)
        mkdirSync(dirname(file), { recursive: true })
        writeFileSync(file, Buffer.from(base64, 'base64'))
        if (path.startsWith('frames/') && ++saved % 30 === 0) console.log(`${clip.name}: ${saved} frames`)
      })
      if (!view) {
        const canvas = JSON.parse(manifestText).anime25dPlayback.pixelCanvas as { width: number, height: number }
        if (args.frame === 'full') {
          const scale = Math.min(2, args.size / canvas.height, args.size / canvas.width)
          view = { scale, x0: Math.round((canvas.width * scale - args.size) / 2), y0: Math.round((canvas.height * scale - args.size) / 2), width: args.size, height: args.size }
        }
        else {
          const head = await page.evaluate(`MyriadQuality.measureHead(window.qualityManifest, ${Math.min(1, 1600 / canvas.height)})`) as HeadMeasure
          const scale = Math.min(2, args.head * args.size / (head.right - head.left))
          // The eyes sit a little above the middle, as in the reference frames; the outline at eye height is centred.
          view = { scale, x0: Math.round((head.left + head.right) / 2 * scale - args.size / 2), y0: Math.round(head.eyeY * scale - args.size * 0.47), width: args.size, height: args.size }
          console.log(`head: outline ${head.left.toFixed(0)}–${head.right.toFixed(0)} at eye height ${head.eyeY.toFixed(0)}, top ${head.top.toFixed(0)}; drawn at × ${scale.toFixed(3)}`)
        }
      }
      const request = JSON.stringify({ clip, fps: args.fps, view, solo: args.solo, keysOnly })
      const answer = await page.evaluate(`MyriadQuality.record({ manifest: window.qualityManifest, ...${request} })`) as RecordAnswer
      writeFileSync(join(dir, 'clip.json'), `${JSON.stringify({ package: args.pkg, recorded: stamp, clip, ...answer })}\n`)
      const keyFrames = answer.frames.filter(f => f.key)
      const moving = keyFrames.filter(f => clip.segments.some(s => s.key === f.key && s.untilStill) && !f.held?.still)
      console.log(`${clip.name}: ${answer.frames.length} frames, ${keyFrames.length} key frames`)
      if (moving.length > 0) console.log(`${clip.name}: NOT STILL after ${args.settle} s at ${moving.map(f => `${f.key} (${f.held?.moved} px)`).join(', ')}: what hangs there is read while it moves`)
      await page.close()
    }
  }
  finally {
    await browser.close()
  }
}

async function main(): Promise<void> {
  const args = parseArgs(process.argv.slice(2))
  const clips = args.clips ? CLIPS.filter(c => args.clips!.includes(c.name)) : CLIPS
  const unknown = (args.clips ?? []).filter(n => !clips.some(c => c.name === n))
  if (unknown.length > 0) throw new Error(`no clip named ${unknown.join(', ')} (there are ${CLIPS.map(c => c.name).join(', ')})`)
  await recordClips(args, clips)
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error: unknown) => {
    console.error(error instanceof Error ? error.message : error)
    process.exit(1)
  })
}
