// Records a package's sequence frames (docs/engine-export.md §4) with this player in headless Chromium:
//
//   pnpm record-frames <package dir> <out dir> [--width W] [--height H] [--fps N] [--clips a,b] [--software] [--check]
//
// <package dir> holds manifest.json and atlas.png; <out dir> (new) gets index.json and each clip's frames, ready for
// `myriad-figure-export --frames <out dir>`. --software draws with SwiftShader (no GPU, as on CI). --check fails when a
// frame is all but empty or a clip never moves. Chromium comes from `pnpm exec playwright install
// chromium`.

import type { FigureFramesIndex } from '../src/anime25drig/frameRecorder'
import { Buffer } from 'node:buffer'
import { existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, resolve } from 'node:path'
import process from 'node:process'
import { inflateSync } from 'node:zlib'
import { build } from 'esbuild'
import { chromium } from 'playwright'

const USAGE = 'usage: record-frames <package dir> <out dir> [--width W] [--height H] [--fps N] [--clips a,b] [--software] [--check]'

interface Args { pkg: string, out: string, width?: number, height?: number, fps?: number, clips?: string[], software: boolean, check: boolean }

function parseArgs(argv: string[]): Args {
  const paths: string[] = []
  const args: Partial<Args> = { software: false, check: false }
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]!
    const value = () => {
      const v = argv[++i]
      if (v === undefined) throw new Error(USAGE)
      return v
    }
    const number = () => {
      const v = Number(value())
      if (!Number.isFinite(v) || v <= 0) throw new Error(`${arg} takes a number over 0`)
      return v
    }
    if (arg === '--width') args.width = number()
    else if (arg === '--height') args.height = number()
    else if (arg === '--fps') args.fps = number()
    else if (arg === '--clips') args.clips = value().split(',')
    else if (arg === '--software') args.software = true
    else if (arg === '--check') args.check = true
    else if (arg.startsWith('--')) throw new Error(`unknown option ${arg}\n${USAGE}`)
    else paths.push(arg)
  }
  if (paths.length !== 2) throw new Error(USAGE)
  return { ...args, pkg: resolve(paths[0]!), out: resolve(paths[1]!) } as Args
}

/** The recorder, bundled for the page: it sets `MyriadFrames` on the window. */
async function recorderScript(): Promise<string> {
  const bundled = await build({
    entryPoints: [new URL('record-frames.page.ts', import.meta.url).pathname],
    bundle: true,
    format: 'iife',
    globalName: 'MyriadFrames',
    platform: 'browser',
    target: 'es2022',
    write: false,
    logLevel: 'warning',
  })
  return bundled.outputFiles[0]!.text
}

/** A PNG's straight RGBA pixels (only what the recorder writes: 8-bit RGBA, rows filtered None or Sub). */
function pixelsOf(png: Uint8Array): { width: number, height: number, rgba: Uint8Array } {
  const view = Buffer.from(png)
  const width = view.readUInt32BE(16)
  const height = view.readUInt32BE(20)
  const data: Buffer[] = []
  for (let at = 8; at < view.length;) {
    const length = view.readUInt32BE(at)
    if (view.toString('ascii', at + 4, at + 8) === 'IDAT') data.push(view.subarray(at + 8, at + 8 + length))
    at += 12 + length
  }
  const raw = inflateSync(Buffer.concat(data))
  const row = width * 4
  const rgba = new Uint8Array(row * height)
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (row + 1)]
    for (let x = 0; x < row; x++) {
      const v = raw[y * (row + 1) + 1 + x]!
      rgba[y * row + x] = filter === 1 && x >= 4 ? (v + rgba[y * row + x - 4]!) & 0xFF : v
    }
  }
  return { width, height, rgba }
}

/** How many pixels of two frames differ by more than 8/255 in any channel. */
function differing(a: Uint8Array, b: Uint8Array): number {
  let n = 0
  for (let i = 0; i < a.length; i += 4) {
    if (Math.abs(a[i]! - b[i]!) > 8 || Math.abs(a[i + 1]! - b[i + 1]!) > 8 || Math.abs(a[i + 2]! - b[i + 2]!) > 8 || Math.abs(a[i + 3]! - b[i + 3]!) > 8) n++
  }
  return n
}

/** Each frame has the figure in it, and each clip moves: some frame of it differs from its first. */
function check(index: FigureFramesIndex, dir: string): string[] {
  const problems: string[] = []
  const read = (path: string) => pixelsOf(readFileSync(join(dir, path))).rgba
  for (const clip of index.clips) {
    const first = read(clip.frames[0]!)
    let moved = false
    for (const path of new Set(clip.frames)) {
      const rgba = read(path)
      let covered = 0
      for (let i = 3; i < rgba.length; i += 4) covered += rgba[i]! > 0 ? 1 : 0
      if (covered < rgba.length / 4 / 50) problems.push(`${path} is all but empty (${covered} pixels drawn)`)
      if (differing(rgba, first) > 20) moved = true
    }
    if (!moved) problems.push(`${clip.name} never moves`)
    console.log(`${clip.name}: ${clip.frames.length} frames, ${new Set(clip.frames).size} files${moved ? '' : ' (still)'}`)
  }
  return problems
}

async function main(): Promise<void> {
  const args = parseArgs(process.argv.slice(2))
  if (existsSync(args.out)) throw new Error(`${args.out} already exists`)
  const manifest = JSON.parse(readFileSync(join(args.pkg, 'manifest.json'), 'utf8'))
  const atlas = readFileSync(join(args.pkg, 'atlas.png'))
  const script = await recorderScript()

  const browser = await chromium.launch({
    headless: true,
    // SwiftShader is WebGL2 on the CPU: slow, but on any machine; Chromium only falls back to it when told it may.
    args: args.software ? ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] : ['--enable-unsafe-swiftshader'],
  })
  // Written beside the out dir, moved into place when whole; gone again if stopped.
  const partial = `${args.out}.partial-${process.pid}`
  process.once('SIGINT', () => {
    rmSync(partial, { recursive: true, force: true })
    process.exit(130)
  })
  try {
    const page = await browser.newPage()
    page.on('console', message => message.type() === 'error' && console.error(`page: ${message.text()}`))
    page.on('pageerror', error => console.error(`page: ${error.message}`))
    await page.route('http://figure.test/**', route => {
      const path = new URL(route.request().url()).pathname
      if (path === '/') return route.fulfill({ contentType: 'text/html', body: '<!doctype html><meta charset="utf-8"><body></body>' })
      if (path === '/atlas.png') return route.fulfill({ contentType: 'image/png', body: atlas })
      return route.fulfill({ status: 404 })
    })
    await page.goto('http://figure.test/')
    await page.addScriptTag({ content: script })
    mkdirSync(partial, { recursive: true })
    let made = 0
    await page.exposeFunction('saveFrame', (path: string, base64: string) => {
      const file = join(partial, path)
      mkdirSync(dirname(file), { recursive: true })
      writeFileSync(file, Buffer.from(base64, 'base64'))
      if (++made % 50 === 0) console.log(`${made} frames`)
    })
    // A string, not a function: the function would be sent with the helpers this script's own compiler wraps it in.
    const request = JSON.stringify({ manifest, width: args.width, height: args.height, fps: args.fps, names: args.clips })
    const index = await page.evaluate(`MyriadFrames.record(${request})`) as FigureFramesIndex
    writeFileSync(join(partial, 'index.json'), `${JSON.stringify(index, null, 1)}\n`)
    const problems = args.check ? check(index, partial) : []
    if (problems.length > 0) throw new Error(`the frames do not hold up:\n${problems.join('\n')}`)
    renameSync(partial, args.out)
    console.log(`${made} frames in ${index.clips.length} clips, ${index.width} × ${index.height} at ${index.fps} fps: ${args.out}`)
  }
  finally {
    rmSync(partial, { recursive: true, force: true })
    await browser.close()
  }
}

main().catch((error: unknown) => {
  console.error(error instanceof Error ? error.message : error)
  process.exit(1)
})
