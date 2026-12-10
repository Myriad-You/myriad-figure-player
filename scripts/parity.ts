// Sets one package's frames from the three players side by side: this player (headless Chromium), the Rust player
// (rust/examples/render.rs) and the Swift player (swift/Tests/…/RenderForComparison.swift), each asked for the same
// frame, and reports how far apart each two are.
//
//   pnpm parity run <package dir> <out dir> <cases.json> [--ports ts,rs,sw] [--render <ports>] [--rust <render binary>] [--slot <wrapper>] [--software]
//   pnpm parity diff <a.png> <b.png> [--heat <out.png>]
//
// cases.json is an array of { name, driver, seconds, width, height, dpr?, light?, atlas?, bustFade?, physics? }: the
// driver by the TypeScript driver's names (docs/driver.json), the canvas by its CSS size and device pixel ratio (the
// native players draw the buffer the TypeScript player makes of it: runtimePolicy.ts). `--rust` defaults to rust/target/release/examples/render
// (built beforehand); the Swift frames come from one `swift test --filter rendersAPackageForComparison` run, behind
// `--slot` (a command the run is wrapped in, such as a machine's build queue) when given. `--render` draws only those
// ports again (none: compares the frames out dir has); a frame a port cannot draw (Swift without a driver field) is
// reported as not drawn.
//
// Each two frames are compared premultiplied, channel by channel, in 1/255 units: the largest and mean difference of
// each channel, how many pixels differ by more than 1/255, and where: on her outline (within 2 px of where coverage
// changes, so sampling) or inside her, in clusters with their boxes. out dir gets the frames, report.json and, per
// pair and case, a heat map of the differences (×8).

import type { ParityFrame } from './parity.page'
import { Buffer } from 'node:buffer'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import process from 'node:process'
import { deflateSync, inflateSync } from 'node:zlib'
import { build } from 'esbuild'
import { chromium } from 'playwright'
import { resolveAnime25DRenderSurface } from '../src/anime25drig/runtimePolicy'

const USAGE = `usage: parity run <package dir> <out dir> <cases.json> [--ports ts,rs,sw] [--render <ports>] [--rust <render binary>] [--slot <wrapper>] [--software]
       parity diff <a.png> <b.png> [--heat <out.png>]`

interface Case extends ParityFrame { name: string, physics?: boolean }
type Port = 'ts' | 'rs' | 'sw'
const REPO = resolve(new URL('..', import.meta.url).pathname)

// ---- PNG ------------------------------------------------------------------------------------------------------------

export interface Picture { width: number, height: number, rgba: Uint8Array }

/** A PNG's straight RGBA pixels: 8-bit RGBA, RGB, grey or grey-alpha, not interlaced, any row filter. */
export function readPng(png: Uint8Array): Picture {
  const view = Buffer.from(png)
  if (view.toString('latin1', 1, 4) !== 'PNG') throw new Error('not a PNG')
  const width = view.readUInt32BE(16)
  const height = view.readUInt32BE(20)
  const [depth, color, , , interlace] = view.subarray(24, 29)
  const channels = ({ 0: 1, 2: 3, 4: 2, 6: 4 } as Record<number, number>)[color!]
  if (depth !== 8 || channels === undefined || interlace !== 0) throw new Error(`a PNG of depth ${depth}, colour type ${color}, interlace ${interlace} is not read here`)
  const data: Buffer[] = []
  for (let at = 8; at < view.length;) {
    const length = view.readUInt32BE(at)
    if (view.toString('latin1', at + 4, at + 8) === 'IDAT') data.push(view.subarray(at + 8, at + 8 + length))
    at += 12 + length
  }
  const raw = inflateSync(Buffer.concat(data))
  const row = width * channels
  const out = new Uint8Array(row * height)
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (row + 1)]!
    const src = y * (row + 1) + 1
    for (let x = 0; x < row; x++) {
      const a = x >= channels ? out[y * row + x - channels]! : 0
      const b = y > 0 ? out[(y - 1) * row + x]! : 0
      const c = x >= channels && y > 0 ? out[(y - 1) * row + x - channels]! : 0
      let predicted = 0
      if (filter === 1) { predicted = a
}
      else if (filter === 2) { predicted = b
}
      else if (filter === 3) { predicted = (a + b) >> 1
}
      else if (filter === 4) {
        const p = a + b - c
        const pa = Math.abs(p - a)
        const pb = Math.abs(p - b)
        const pc = Math.abs(p - c)
        predicted = pa <= pb && pa <= pc ? a : pb <= pc ? b : c
      }
      out[y * row + x] = (raw[src + x]! + predicted) & 0xFF
    }
  }
  if (channels === 4) return { width, height, rgba: out }
  const rgba = new Uint8Array(width * height * 4)
  for (let i = 0; i < width * height; i++) {
    const s = out.subarray(i * channels, i * channels + channels)
    const [r, g, b] = channels >= 3 ? [s[0]!, s[1]!, s[2]!] : [s[0]!, s[0]!, s[0]!]
    rgba.set([r, g, b, channels === 2 ? s[1]! : channels === 4 ? s[3]! : 255], i * 4)
  }
  return { width, height, rgba }
}

const CRC_TABLE = Array.from({ length: 256 }, (_, n) => {
  let c = n
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xEDB88320 ^ (c >>> 1) : c >>> 1
  return c >>> 0
})

function chunk(type: string, body: Uint8Array): Buffer {
  const head = Buffer.alloc(8)
  head.writeUInt32BE(body.length, 0)
  head.write(type, 4, 'latin1')
  let crc = 0xFFFFFFFF
  for (const byte of Buffer.concat([head.subarray(4), body])) crc = CRC_TABLE[(crc ^ byte) & 0xFF]! ^ (crc >>> 8)
  const tail = Buffer.alloc(4)
  tail.writeUInt32BE((crc ^ 0xFFFFFFFF) >>> 0, 0)
  return Buffer.concat([head, body, tail])
}

export function writePng({ width, height, rgba }: Picture): Buffer {
  const header = Buffer.alloc(13)
  header.writeUInt32BE(width, 0)
  header.writeUInt32BE(height, 4)
  header.set([8, 6, 0, 0, 0], 8)
  const raw = Buffer.alloc((width * 4 + 1) * height)
  for (let y = 0; y < height; y++) raw.set(rgba.subarray(y * width * 4, (y + 1) * width * 4), y * (width * 4 + 1) + 1)
  return Buffer.concat([Buffer.from([0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]), chunk('IHDR', header), chunk('IDAT', deflateSync(raw)), chunk('IEND', new Uint8Array())])
}

// ---- Differences ----------------------------------------------------------------------------------------------------

export interface Cluster { px: number, box: [number, number, number, number], max: number }
export interface Difference {
  max: [number, number, number, number]
  mean: [number, number, number, number]
  /** Pixels differing by more than 1/255 in some channel, and of those on her outline and inside her. */
  over: number
  outline: number
  inside: number
  insideMax: number
  clusters: Cluster[]
}

/** Grows a mask by one pixel to its four neighbours, `times` times (scipy's binary_dilation with its default cross). */
function grow(mask: Uint8Array, width: number, height: number, times: number): Uint8Array {
  let from = mask
  for (let t = 0; t < times; t++) {
    const to = from.slice()
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        const i = y * width + x
        if (from[i]) continue
        if ((x > 0 && from[i - 1]) || (x < width - 1 && from[i + 1]) || (y > 0 && from[i - width]) || (y < height - 1 && from[i + width])) to[i] = 1
      }
    }
    from = to
  }
  return from
}

/** Two frames of one size, premultiplied, channel by channel in 1/255 units (see the top of this file). */
export function difference(a: Picture, b: Picture): { difference: Difference, heat: Picture } {
  if (a.width !== b.width || a.height !== b.height) throw new Error(`${a.width} × ${a.height} against ${b.width} × ${b.height}`)
  const { width, height } = a
  const n = width * height
  const d = new Float64Array(n * 4)
  const worst = new Float64Array(n)
  for (let i = 0; i < n; i++) {
    const aa = a.rgba[i * 4 + 3]!
    const ba = b.rgba[i * 4 + 3]!
    for (let c = 0; c < 4; c++) {
      const av = c === 3 ? aa : a.rgba[i * 4 + c]! * aa / 255
      const bv = c === 3 ? ba : b.rgba[i * 4 + c]! * ba / 255
      d[i * 4 + c] = Math.abs(av - bv)
      worst[i] = Math.max(worst[i]!, d[i * 4 + c]!)
    }
  }
  // Her outline: where coverage changes steeply (Sobel of the larger alpha over 64) or is partial in the first frame.
  const alpha = (x: number, y: number) => {
    const cx = Math.min(width - 1, Math.max(0, x))
    const cy = Math.min(height - 1, Math.max(0, y))
    const i = cy * width + cx
    return Math.max(a.rgba[i * 4 + 3]!, b.rgba[i * 4 + 3]!)
  }
  const steep = new Uint8Array(n)
  const partial = new Uint8Array(n)
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const gx = alpha(x + 1, y - 1) + 2 * alpha(x + 1, y) + alpha(x + 1, y + 1) - alpha(x - 1, y - 1) - 2 * alpha(x - 1, y) - alpha(x - 1, y + 1)
      const gy = alpha(x - 1, y + 1) + 2 * alpha(x, y + 1) + alpha(x + 1, y + 1) - alpha(x - 1, y - 1) - 2 * alpha(x, y - 1) - alpha(x + 1, y - 1)
      steep[y * width + x] = Math.abs(gx) + Math.abs(gy) > 64 ? 1 : 0
      const own = a.rgba[(y * width + x) * 4 + 3]!
      partial[y * width + x] = own > 0 && own < 255 ? 1 : 0
    }
  }
  const edgeSteep = grow(steep, width, height, 2)
  const edgePartial = grow(partial, width, height, 2)
  const inside = new Uint8Array(n)
  let over = 0
  let outline = 0
  let insideCount = 0
  let insideMax = 0
  const max: [number, number, number, number] = [0, 0, 0, 0]
  const sum = [0, 0, 0, 0]
  for (let i = 0; i < n; i++) {
    for (let c = 0; c < 4; c++) {
      max[c] = Math.max(max[c]!, d[i * 4 + c]!)
      sum[c]! += d[i * 4 + c]!
    }
    if (worst[i]! <= 1 + 1e-9) continue
    over++
    if (edgeSteep[i] || edgePartial[i]) { outline++
}
    else {
      inside[i] = 1
      insideCount++
      insideMax = Math.max(insideMax, worst[i]!)
    }
  }
  // Clusters of what differs inside her: joined through a 3 px margin, boxed.
  const joined = grow(inside, width, height, 3)
  const label = new Int32Array(n)
  const clusters: Cluster[] = []
  for (let start = 0; start < n; start++) {
    if (!joined[start] || label[start]) continue
    const id = clusters.length + 1
    const stack = [start]
    label[start] = id
    let px = 0
    let cmax = 0
    let x0 = width
    let y0 = height
    let x1 = 0
    let y1 = 0
    while (stack.length > 0) {
      const i = stack.pop()!
      const x = i % width
      const y = (i - x) / width
      if (inside[i]) {
        px++
        cmax = Math.max(cmax, worst[i]!)
        x0 = Math.min(x0, x)
        y0 = Math.min(y0, y)
        x1 = Math.max(x1, x)
        y1 = Math.max(y1, y)
      }
      for (const j of [x > 0 ? i - 1 : -1, x < width - 1 ? i + 1 : -1, y > 0 ? i - width : -1, y < height - 1 ? i + width : -1]) {
        if (j >= 0 && joined[j] && !label[j]) {
          label[j] = id
          stack.push(j)
        }
      }
    }
    clusters.push({ px, box: [x0, y0, x1 - x0 + 1, y1 - y0 + 1], max: Math.round(cmax * 10) / 10 })
  }
  clusters.sort((p, q) => q.px - p.px)
  const heat = new Uint8Array(n * 4)
  for (let i = 0; i < n; i++) {
    const v = Math.min(255, Math.round(worst[i]! * 8))
    heat.set(worst[i]! > 1 + 1e-9 ? [255, 255 - v, 255 - v, 255] : [v, v, v, 255], i * 4)
  }
  const round = (v: number, places: number) => Math.round(v * 10 ** places) / 10 ** places
  return {
    difference: {
      max: max.map(v => round(v, 2)) as Difference['max'],
      mean: sum.map(v => round(v / n, 3)) as Difference['mean'],
      over,
      outline,
      inside: insideCount,
      insideMax: round(insideMax, 1),
      clusters: clusters.slice(0, 8),
    },
    heat: { width, height, rgba: heat },
  }
}

export function describe(d: Difference): string {
  const clusters = d.clusters.slice(0, 4).map(c => `${c.px}px@${c.box.join(',')} max ${c.max}`).join('; ')
  return `max ${d.max.join('/')}  mean ${d.mean.join('/')}  >1/255 ${d.over} (outline ${d.outline}, inside ${d.inside}, inside max ${d.insideMax})${clusters ? `  [${clusters}]` : ''}`
}

// ---- Rendering ------------------------------------------------------------------------------------------------------

async function renderTs(pkg: string, cases: Case[], out: string, software: boolean): Promise<string> {
  const bundled = await build({
    entryPoints: [join(REPO, 'scripts/parity.page.ts')],
    bundle: true,
    format: 'iife',
    globalName: 'MyriadParity',
    platform: 'browser',
    target: 'es2022',
    write: false,
    logLevel: 'warning',
  })
  const manifest = readFileSync(join(pkg, 'manifest.json'), 'utf8')
  const atlas = readFileSync(join(pkg, 'atlas.png'))
  const browser = await chromium.launch({
    headless: true,
    args: software ? ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] : ['--enable-gpu', '--ignore-gpu-blocklist'],
  })
  let renderer = 'unknown'
  try {
    const page = await browser.newPage({ deviceScaleFactor: 1 })
    page.on('pageerror', error => console.error(`page: ${error.message}`))
    page.on('console', message => message.type() === 'error' && console.error(`page: ${message.text()}`))
    await page.route('http://figure.test/**', route => {
      const path = new URL(route.request().url()).pathname
      if (path === '/') return route.fulfill({ contentType: 'text/html', body: '<!doctype html><meta charset="utf-8"><body style="margin:0"></body>' })
      if (path === '/atlas.png') return route.fulfill({ contentType: 'image/png', body: atlas })
      return route.fulfill({ status: 404 })
    })
    await page.goto('http://figure.test/')
    await page.addScriptTag({ content: bundled.outputFiles[0]!.text })
    await page.evaluate(`window.parityManifest = ${manifest}`)
    for (const c of cases) {
      const frame: ParityFrame = { ...c, driver: c.physics === false ? { ...c.driver, physics: false } : c.driver }
      const got = await page.evaluate(`MyriadParity.render(window.parityManifest, ${JSON.stringify(frame)})`) as { png: string, width: number, height: number, renderer: string }
      const [w, h] = bufferSize(c)
      if (got.width !== w || got.height !== h) throw new Error(`${c.name}: the TypeScript player drew ${got.width} × ${got.height}, not ${w} × ${h}`)
      writeFileSync(join(out, `ts-${c.name}.png`), Buffer.from(got.png, 'base64'))
      renderer = got.renderer
    }
  }
  finally {
    await browser.close()
  }
  return renderer
}

let pixelCanvas = { width: 1, height: 1 }

/** The buffer the TypeScript player gives a canvas of the case's CSS size: what the native players are asked to draw. */
function bufferSize(c: Case): [number, number] {
  const surface = resolveAnime25DRenderSurface({ sourceWidth: pixelCanvas.width, sourceHeight: pixelCanvas.height, cssWidth: c.width, cssHeight: c.height, devicePixelRatio: c.dpr ?? 1 })
  return [surface.bufferWidth, surface.bufferHeight]
}

function renderRust(pkg: string, cases: Case[], out: string, binary: string): void {
  if (!existsSync(binary)) throw new Error(`no ${binary}: build it with cargo build --release --example render (in rust/)`)
  for (const c of cases) {
    const [w, h] = bufferSize(c)
    const args = [pkg, JSON.stringify(c.driver), String(c.seconds), String(w), String(h), join(out, `rs-${c.name}.png`)]
    if (c.light !== undefined) args.push(JSON.stringify(c.light), ...(c.atlas ? ['atlas'] : []))
    const env = { ...process.env, ...(c.physics === false ? { PHYSICS: '0' } : {}), ...(c.bustFade ? { BUST_FADE: '1' } : {}) }
    const run = spawnSync(binary, args, { env, stdio: ['ignore', 'ignore', 'pipe'], encoding: 'utf8' })
    if (run.status !== 0) throw new Error(`${c.name}: the Rust render failed\n${run.stderr}`)
  }
}

function renderSwift(pkg: string, cases: Case[], out: string, slot: string | undefined): void {
  // One spec a line, all in one run (RenderForComparison.swift); the bust fade is the run's, so one run for each.
  for (const fade of [false, true]) {
    const some = cases.filter(c => Boolean(c.bustFade) === fade)
    if (some.length === 0) continue
    const specs = some.map((c) => {
      const [w, h] = bufferSize(c)
      const fields = [pkg, JSON.stringify(c.driver), String(c.seconds), String(w), String(h), join(out, `sw-${c.name}.png`)]
      if (c.light !== undefined) fields.push(JSON.stringify(c.light), ...(c.atlas ? ['atlas'] : []))
      return fields.join('|')
    })
    const command = ['swift', 'test', '--filter', 'rendersAPackageForComparison']
    const [file, ...args] = slot ? ['zsh', slot, ...command] : command
    const env: NodeJS.ProcessEnv = { ...process.env, MYRIAD_RENDER: specs.join('\n'), DEVELOPER_DIR: process.env.DEVELOPER_DIR ?? '/Applications/Xcode.app/Contents/Developer' }
    delete env.BUST_FADE
    if (fade) env.BUST_FADE = '1'
    for (const c of some) rmSync(join(out, `sw-${c.name}.png`), { force: true })
    const run = spawnSync(file!, args, { cwd: REPO, env, stdio: ['ignore', 'pipe', 'pipe'], encoding: 'utf8' })
    // A frame it cannot draw (a driver field it does not have) is recorded and the rest drawn: reported, not fatal.
    const issues = run.stdout.split('\n').filter(line => /recorded an issue|↳ .* is not a key here/.test(line))
    if (issues.length > 0) console.warn(`sw: ${issues.join('\n    ')}`)
    if (run.status !== 0 && issues.length === 0) throw new Error(`the Swift render failed\n${run.stdout.slice(-3000)}\n${run.stderr.slice(-3000)}`)
  }
}

// ---- Commands -------------------------------------------------------------------------------------------------------

async function run(argv: string[]): Promise<void> {
  const paths: string[] = []
  let ports: Port[] = ['ts', 'rs', 'sw']
  let render: Port[] | undefined
  let rust = join(REPO, 'rust/target/release/examples/render')
  let slot: string | undefined
  let software = false
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]!
    if (arg === '--ports') ports = argv[++i]!.split(',') as Port[]
    else if (arg === '--render') render = argv[++i]!.split(',').filter(Boolean) as Port[]
    else if (arg === '--rust') rust = resolve(argv[++i]!)
    else if (arg === '--slot') slot = resolve(argv[++i]!)
    else if (arg === '--software') software = true
    else if (arg.startsWith('--')) throw new Error(`unknown option ${arg}\n${USAGE}`)
    else paths.push(arg)
  }
  if (paths.length !== 3) throw new Error(USAGE)
  const [pkg, out, casesFile] = paths.map(p => resolve(p)) as [string, string, string]
  const cases = JSON.parse(readFileSync(casesFile, 'utf8')) as Case[]
  pixelCanvas = (JSON.parse(readFileSync(join(pkg, 'manifest.json'), 'utf8')) as { anime25dPlayback: { pixelCanvas: typeof pixelCanvas } }).anime25dPlayback.pixelCanvas
  mkdirSync(out, { recursive: true })
  const drawing = render ?? ports
  const report: Record<string, unknown> = { package: pkg, cases: {} }
  if (drawing.includes('ts')) {
    const started = Date.now()
    report.tsRenderer = await renderTs(pkg, cases, out, software)
    console.log(`ts: ${cases.length} frames in ${((Date.now() - started) / 1000).toFixed(1)} s on ${report.tsRenderer}`)
  }
  if (drawing.includes('rs')) {
    const started = Date.now()
    renderRust(pkg, cases, out, rust)
    console.log(`rs: ${cases.length} frames in ${((Date.now() - started) / 1000).toFixed(1)} s`)
  }
  if (drawing.includes('sw')) {
    const started = Date.now()
    renderSwift(pkg, cases, out, slot)
    console.log(`sw: ${cases.length} frames in ${((Date.now() - started) / 1000).toFixed(1)} s`)
  }
  for (const c of cases) {
    const drawn = ports.filter(p => existsSync(join(out, `${p}-${c.name}.png`)))
    const pictures = Object.fromEntries(drawn.map(p => [p, readPng(readFileSync(join(out, `${p}-${c.name}.png`)))])) as Partial<Record<Port, Picture>>
    const pairs: Record<string, Difference | 'not drawn'> = {}
    console.log(`== ${c.name}${drawn.length < ports.length ? `  (not drawn: ${ports.filter(p => !drawn.includes(p)).join(', ')})` : ''}`)
    for (const [x, y] of [['ts', 'rs'], ['ts', 'sw'], ['rs', 'sw']] as const) {
      if (!ports.includes(x) || !ports.includes(y)) continue
      if (!pictures[x] || !pictures[y]) {
        pairs[`${x}-${y}`] = 'not drawn'
        continue
      }
      const { difference: d, heat } = difference(pictures[x], pictures[y])
      pairs[`${x}-${y}`] = d
      writeFileSync(join(out, `heat-${x}-${y}-${c.name}.png`), writePng(heat))
      console.log(`  ${x}-${y}  ${describe(d)}`)
    }
    ;(report.cases as Record<string, unknown>)[c.name] = pairs
  }
  writeFileSync(join(out, 'report.json'), `${JSON.stringify(report, null, 1)}\n`)
}

function diff(argv: string[]): void {
  const heatAt = argv.indexOf('--heat')
  const heatPath = heatAt >= 0 ? argv.splice(heatAt, 2)[1] : undefined
  if (argv.length !== 2) throw new Error(USAGE)
  const [a, b] = argv.map(p => readPng(readFileSync(p)))
  const { difference: d, heat } = difference(a!, b!)
  if (heatPath) writeFileSync(heatPath, writePng(heat))
  console.log(describe(d))
  console.log(JSON.stringify(d))
}

// Run, not imported (its PNG and difference helpers are for other scripts too).
if (process.argv[1] && resolve(process.argv[1]) === new URL(import.meta.url).pathname) {
  const [command, ...rest] = process.argv.slice(2)
  const main = command === 'run' ? run(rest) : command === 'diff' ? Promise.resolve(diff(rest)) : Promise.reject(new Error(USAGE))
  main.catch((error: unknown) => {
    console.error(error instanceof Error ? error.message : error)
    process.exit(1)
  })
}
