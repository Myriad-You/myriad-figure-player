// Sets one package's frames from the three players side by side: this player (headless Chromium), the Rust player
// (rust/examples/render.rs) and the Swift player (swift/Tests/…/RenderForComparison.swift), each asked for the same
// frame, and reports how far apart each two are.
//
//   pnpm parity run <package dir> <out dir> <cases.json> [--next <package dir>] [--ports ts,rs,sw] [--render <ports>|none] [--rust <render binary>] [--slot <wrapper>] [--software] [--size <w>x<h>]
//   pnpm parity diff <a.png> <b.png> [--heat <out.png>]
//
// cases.json is an array of { name, driver, seconds, width, height, dpr?, light?, atlas?, bustFade?, physics?, then?,
// random? }: the driver by the TypeScript driver's names (docs/driver.json), the canvas by its CSS size and device
// pixel ratio (the native players draw the buffer the TypeScript player makes of it: runtimePolicy.ts). `seconds` may
// be a list: one run drawn at each, its frames named `<name>-<seconds>`. `then` is what is asked of her on the way
// (`ParityStep` in parity.page.ts: a pointer, another driver or light, a blink, the thinking sticker, the package
// `--next` names in place of hers); `random` her chances in turn, the same in all three. `--rust` defaults to
// rust/target/release/examples/render (built beforehand); each Rust frame is drawn twice or more (up to the constant
// `RUST_DRAWS`), the picture drawn most kept. The Swift frames come from one `swift test --filter rendersAPackageForComparison` run, behind `--slot` (a
// command the run is wrapped in, such as a machine's build queue) when given. `--render` draws only those ports again
// (`none`: compares the frames out dir has); a frame a port cannot draw (Swift without a driver field) is reported as
// not drawn.
//
// Each is asked for the driver through its own player's driving (set(), eased toward over `seconds`, kept within her
// motion envelope, her head following her torso's turn): this player's FigurePlayer, the Rust one's FigurePlayer and the
// Swift one's RigFigurePlayer. So a difference in a pose is in how a port drives her or how it draws her.
//
// A switch in the driver (`autoBlink`, `idleSway`, …) is set over holding her still, in all three. Blinks are decided by
// chance: each is 0.5 in all three, or the case's `random`.
//
// The thinking sticker is never shown by a player's own driving (the basic one): a case that shows it gives each player
// a driving that is the basic one but for `spinnerLevel` (and `jawBoost`, for one that speaks). A swap in the native
// players is as a host does it: the player takes the package, and a renderer is made for it. The Rust one's light is then
// taken as it was last asked for, at once (its renderer cannot go on from another's), while in the other two it goes on
// easing: a swap while a light changes differs there.
//
// The case files in this folder between them ask for every number of docs/driver.json: parity-cases-gestures.json,
// -standing.json, -head.json (her head's turn, her body, hair and arms), -face.json (her eyes, brows, mouth and
// stickers) and -light.json (docs/light.md); -moving.json (following the pointer, singing, the thinking sticker, a light
// coming on, changing and going, her idle life, a blink after the first), -pixels.json (device pixel ratios) and
// -swap.json (another package taken, `--next`) have what happens on the way. All but the first two are at a bust's size;
// `--size 1150x1533` draws them for a standing figure. Those with a gesture's number are for a package with gesture arms.
//
// Each two frames are compared premultiplied, channel by channel, in 1/255 units: the largest and mean difference of
// each channel, how many pixels differ by more than 1/255, and where: on her outline (within 2 px of where coverage
// changes steeply, so sampling), where she is translucent (partly covered in either frame, away from such an edge: hair
// tips, a glow) or inside her, the last in clusters with their boxes. The same either way round. out dir gets the
// frames, report.json and, per pair and case, a heat map of the differences (×8).

import type { ParityRun, ParityStep } from './parity.page'
import { Buffer } from 'node:buffer'
import { spawnSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import process from 'node:process'
import { fileURLToPath } from 'node:url'
import { deflateSync, inflateSync } from 'node:zlib'
import { build } from 'esbuild'
import { chromium } from 'playwright'
import { resolveAnime25DRenderSurface } from '../src/anime25drig/runtimePolicy'
import { frameAt, framesBefore } from './parityFrames'

const USAGE = `usage: parity run <package dir> <out dir> <cases.json> [--next <package dir>] [--ports ts,rs,sw] [--render <ports>|none] [--rust <render binary>] [--slot <wrapper>] [--software] [--size <w>x<h>]
       parity diff <a.png> <b.png> [--heat <out.png>]`

/** `sampled` is scripts/vertices.ts's, whose cases these may be too; nothing here reads it. */
interface Case extends Omit<ParityRun, 'seconds'> { name: string, seconds: number | number[], physics?: boolean, sampled?: number[] }
type Port = 'ts' | 'rs' | 'sw'
const REPO = fileURLToPath(new URL('..', import.meta.url))
const PORTS: readonly Port[] = ['ts', 'rs', 'sw']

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
      out[y * row + x] = (raw[src + x]! + predict(filter, a, b, c)) & 0xFF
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

/** A row filter's prediction of a byte from the one to its left (a), above (b) and above-left (c). */
function predict(filter: number, a: number, b: number, c: number): number {
  switch (filter) {
    case 1: return a
    case 2: return b
    case 3: return (a + b) >> 1
    case 4: {
      const p = a + b - c
      const pa = Math.abs(p - a)
      const pb = Math.abs(p - b)
      const pc = Math.abs(p - c)
      return pa <= pb && pa <= pc ? a : pb <= pc ? b : c
    }
    default: return 0
  }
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
  /** Pixels differing by more than 1/255 in some channel, and of those on her outline, where she is translucent and inside her. */
  over: number
  outline: number
  translucent: number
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
  // Her outline: where coverage changes steeply (Sobel of the larger alpha over 64); translucent, partly covered in either.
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
      const i = y * width + x
      const partly = (v: number) => v > 0 && v < 255
      partial[i] = partly(a.rgba[i * 4 + 3]!) || partly(b.rgba[i * 4 + 3]!) ? 1 : 0
    }
  }
  const edge = grow(steep, width, height, 2)
  const inside = new Uint8Array(n)
  let over = 0
  let outline = 0
  let translucent = 0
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
    if (edge[i]) {
      outline++
    }
    else if (partial[i]) {
      translucent++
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
      translucent,
      inside: insideCount,
      insideMax: round(insideMax, 1),
      clusters: clusters.slice(0, 8),
    },
    heat: { width, height, rgba: heat },
  }
}

export function describe(d: Difference): string {
  const clusters = d.clusters.slice(0, 4).map(c => `${c.px}px@${c.box.join(',')} max ${c.max}`).join('; ')
  return `max ${d.max.join('/')}  mean ${d.mean.join('/')}  >1/255 ${d.over} (outline ${d.outline}, translucent ${d.translucent}, inside ${d.inside}, inside max ${d.insideMax})${clusters ? `  [${clusters}]` : ''}`
}

// ---- Rendering ------------------------------------------------------------------------------------------------------

/** A package by its directory, and the size of its canvas. */
interface Package { dir: string, pixels: { width: number, height: number } }

function packageAt(dir: string): Package {
  return { dir, pixels: (JSON.parse(readFileSync(join(dir, 'manifest.json'), 'utf8')) as { anime25dPlayback: { pixelCanvas: Package['pixels'] } }).anime25dPlayback.pixelCanvas }
}

/** Her package, and the one a step takes in its place. */
interface Packages { live: Package, next?: Package }

const CASE_KEYS = new Set<string>(['name', 'driver', 'seconds', 'width', 'height', 'dpr', 'light', 'atlas', 'bustFade', 'physics', 'then', 'random', 'sampled'] satisfies Array<keyof Case>)
const STEP_KEYS = new Set<string>(['at', 'package', 'driver', 'pointer', 'spinner', 'jawBoost', 'blink', 'light', 'immediate', 'atlas'] satisfies Array<keyof ParityStep>)

/**
 * Throws for a case that would be drawn otherwise than it is written, alike in every player and so unseen in the
 * comparison, or otherwise in one of them: a field of the case, a step or the driver by a name there is none of, a
 * number past its bounds (which not every player keeps it to), no chances at all, a step no frame comes after.
 */
export function checkCase(c: Case): void {
  const manifest = JSON.parse(readFileSync(join(REPO, 'docs/driver.json'), 'utf8')) as Record<'numbers' | 'switches', Array<{ name: string, min?: number, max?: number }>>
  const other = Object.keys(c).find(key => !CASE_KEYS.has(key))
  if (other) throw new Error(`${c.name}: a case has no ${other}`)
  const bounds = new Map(manifest.numbers.map(({ name, min = -Infinity, max = Infinity }) => [name, [min, max]] as const))
  const kinds = new Map([...manifest.numbers.map(({ name }) => [name, 'number'] as const), ...manifest.switches.map(({ name }) => [name, 'boolean'] as const)])
  for (const [name, value] of [c.driver, ...(c.then ?? []).map(step => step.driver ?? {})].flatMap(driver => Object.entries(driver))) {
    const kind = kinds.get(name)
    if (!kind) throw new Error(`${c.name}: the driver has no ${name}`)
    // eslint-disable-next-line valid-typeof
    if (typeof value !== kind) throw new Error(`${c.name}: the driver's ${name} is a ${kind}`)
    const [min, max] = bounds.get(name) ?? [-Infinity, Infinity]
    if (typeof value === 'number' && !(value >= min && value <= max)) throw new Error(`${c.name}: the driver's ${name} is ${min} to ${max}`)
  }
  if (c.random?.length === 0) throw new Error(`${c.name}: \`random\` is one chance at least`)
  const last = frameAt(Math.max(...[c.seconds].flat()))
  for (const step of c.then ?? []) {
    const unknown = Object.keys(step).find(key => !STEP_KEYS.has(key))
    if (unknown) throw new Error(`${c.name}: a step has no ${unknown}`)
    if (!(step.at >= 0 && framesBefore(step.at) < last)) throw new Error(`${c.name}: no frame is drawn after a step at ${step.at}`)
  }
}

/** The frames a case draws: its name, or its name and their seconds when it draws several; and their sizes. */
export function framesOf(c: Case, { live, next }: Packages): Array<{ name: string, seconds: number, size: [number, number] }> {
  const all = [c.seconds].flat()
  if (all.length === 0 || all.some((s, i) => i > 0 && frameAt(s) <= frameAt(all[i - 1]!))) throw new Error(`${c.name}: \`seconds\` are each a later frame than the one before`)
  const steps = c.then ?? []
  if (steps.some((s, i) => i > 0 && s.at < steps[i - 1]!.at)) throw new Error(`${c.name}: \`then\` is in the order it happens`)
  const swap = steps.find(s => s.package)
  if (swap && !next) throw new Error(`${c.name}: a step swaps her package; name the other one with --next`)
  return all.map(seconds => ({
    name: Array.isArray(c.seconds) ? `${c.name}-${seconds}` : c.name,
    seconds,
    size: bufferSize(c, swap && framesBefore(swap.at) < frameAt(seconds) ? next! : live),
  }))
}

async function renderTs(packages: Packages, cases: Case[], out: string, software: boolean): Promise<string> {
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
  // The light atlas is made from the atlas's straight pixels, decoded here as the native players decode them (a 2D
  // canvas would keep them premultiplied).
  const lit = cases.some(c => (c.atlas && c.light !== undefined) || c.then?.some(step => step.atlas))
  const served = new Map<string, { contentType: string, headers?: Record<string, string>, body: Buffer }>()
  for (const [name, pkg] of [['atlas', packages.live], ['next', packages.next]] as const) {
    if (!pkg) continue
    const atlas = readFileSync(join(pkg.dir, 'atlas.png'))
    served.set(`/${name}.png`, { contentType: 'image/png', body: atlas })
    if (!lit) continue
    const straight = readPng(atlas)
    served.set(`/${name}.rgba`, { contentType: 'application/octet-stream', headers: { 'x-width': String(straight.width), 'x-height': String(straight.height) }, body: Buffer.from(straight.rgba) })
  }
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
      return route.fulfill(served.get(path) ?? { status: 404 })
    })
    await page.goto('http://figure.test/')
    await page.addScriptTag({ content: bundled.outputFiles[0]!.text })
    const manifestOf = (pkg: Package | undefined) => pkg ? readFileSync(join(pkg.dir, 'manifest.json'), 'utf8') : 'null'
    await page.evaluate(`window.parityManifest = ${manifestOf(packages.live)}; window.parityNext = ${manifestOf(packages.next)}; null`)
    renderer = await page.evaluate('MyriadParity.renderer()') as string
    for (const c of cases) {
      const run: ParityRun = { ...c, seconds: [c.seconds].flat(), driver: c.physics === false ? { ...c.driver, physics: false } : c.driver }
      const got = await page.evaluate(`MyriadParity.render(window.parityManifest, ${JSON.stringify(run)}, window.parityNext)`) as Array<{ png: string, width: number, height: number }>
      framesOf(c, packages).forEach(({ name, size: [w, h] }, i) => {
        const { png, width, height } = got[i]!
        if (width !== w || height !== h) throw new Error(`${name}: the TypeScript player drew ${width} × ${height}, not ${w} × ${h}`)
        writeFileSync(join(out, `ts-${name}.png`), Buffer.from(png, 'base64'))
      })
    }
  }
  finally {
    await browser.close()
  }
  return renderer
}

/** The buffer the TypeScript player gives a canvas of the case's CSS size: what the native players are asked to draw. */
function bufferSize(c: Case, { pixels }: Package): [number, number] {
  const surface = resolveAnime25DRenderSurface({ sourceWidth: pixels.width, sourceHeight: pixels.height, cssWidth: c.width, cssHeight: c.height, devicePixelRatio: c.dpr ?? 1 })
  return [surface.bufferWidth, surface.bufferHeight]
}

/**
 * What a native render is asked for past one frame of a driver set once, as JSON: the frames drawn before the last (the
 * picture it is asked for), what is asked on the way (by the frames drawn before it), and her chances.
 */
function scriptOf(c: Case, packages: Packages, file: (name: string) => string): string | undefined {
  const before = framesOf(c, packages).slice(0, -1)
  if (before.length === 0 && !c.then && !c.random) return undefined
  const { next } = packages
  const [width, height] = next ? bufferSize(c, next) : []
  return JSON.stringify({
    random: c.random ?? [0.5],
    shots: before.map(({ name, seconds }) => ({ frames: frameAt(seconds), file: file(name) })),
    then: (c.then ?? []).map(({ at, package: swaps, ...asked }) => ({ ...asked, frames: framesBefore(at), ...(swaps ? { package: { dir: next!.dir, width, height } } : {}) })),
  })
}

/** What a child's output may run to (a cold Swift build behind --slot says a lot). */
const MAX_BUFFER = 256 << 20

/** The environment without the settings the native renders read, so none is left over from the caller's. */
function withoutRenderSettings(): NodeJS.ProcessEnv {
  const env = { ...process.env }
  for (const name of ['BUST_FADE', 'PHYSICS', 'LIGHT_OVER', 'LIGHT_ATLAS_OUT', 'GLINTS', 'MYRIAD_RENDER', 'MYRIAD_LIGHT_ONLY']) delete env[name]
  return env
}

/**
 * How many times at most a Rust frame is drawn. The same frame drawn again in a new process is not always the same to
 * the byte: Metal compiles the shaders anew in each, and about one compile in seventy draws a few pixels 1/255 or so
 * apart (more where coverage changes). Within a process every draw is the same, so each draw is a process of its own.
 */
const RUST_DRAWS = 5

/** Draws each case's Rust frames twice, more when they differ, and keeps those drawn most; how many took more. */
function renderRust(packages: Packages, cases: Case[], out: string, binary: string): number {
  if (!existsSync(binary)) throw new Error(`no ${binary}: build it with cargo build --release --example render (in rust/)`)
  let redrawn = 0
  for (const c of cases) {
    const frames = framesOf(c, packages)
    const fileOf = (name: string) => join(out, `rs-${name}.png`)
    const files = frames.map(({ name }) => fileOf(name))
    const last = frames.at(-1)!
    const args = [packages.live.dir, JSON.stringify(c.driver), String(last.seconds), ...bufferSize(c, packages.live).map(String), fileOf(last.name)]
    if (c.light !== undefined) args.push(JSON.stringify(c.light), ...(c.atlas ? ['atlas'] : []))
    const script = scriptOf(c, packages, fileOf)
    if (script) args.push(`script=${script}`)
    const env = withoutRenderSettings()
    if (c.physics === false) env.PHYSICS = '0'
    if (c.bustFade) env.BUST_FADE = '1'
    const drawn: Buffer[] = []
    const kept = (): Buffer | undefined => mostDrawn(drawn)
    while (kept() === undefined && drawn.length < RUST_DRAWS) {
      for (const file of files) rmSync(file, { force: true })
      const run = spawnSync(binary, args, { env, stdio: ['ignore', 'ignore', 'pipe'], encoding: 'utf8', maxBuffer: MAX_BUFFER })
      if (run.error) throw run.error
      if (run.status !== 0) throw new Error(`${c.name}: the Rust render failed\n${run.stderr}`)
      drawn.push(Buffer.concat(files.map(file => readFileSync(file))))
    }
    // The draw that settles it is of the picture kept, and the last written.
    if (kept() === undefined) throw new Error(`${c.name}: the Rust render drew ${RUST_DRAWS} times without one picture drawn more than any other`)
    if (drawn.length > 2) redrawn++
  }
  return redrawn
}

/** The picture drawn at least twice and more often than any other, if there is one. */
export function mostDrawn(drawn: readonly Buffer[]): Buffer | undefined {
  const counts = drawn.map(a => drawn.filter(b => a.equals(b)).length)
  const most = Math.max(0, ...counts)
  const at = counts.indexOf(most)
  return most >= 2 && counts.every((n, i) => n < most || drawn[i]!.equals(drawn[at]!)) ? drawn[at] : undefined
}

function renderSwift(packages: Packages, cases: Case[], out: string, slot: string | undefined): void {
  // One spec a line, all in one run (RenderForComparison.swift); the bust fade and physics are the run's, so one run
  // for each of them asked for.
  const runs = new Map<string, Case[]>()
  for (const c of cases) {
    const key = `${Boolean(c.bustFade)}|${c.physics !== false}`
    runs.set(key, [...runs.get(key) ?? [], c])
  }
  for (const some of runs.values()) {
    const specs = some.map((c) => {
      const fileOf = (name: string) => join(out, `sw-${name}.png`)
      const last = framesOf(c, packages).at(-1)!
      const fields = [packages.live.dir, JSON.stringify(c.driver), String(last.seconds), ...bufferSize(c, packages.live).map(String), fileOf(last.name)]
      if (c.light !== undefined) fields.push(JSON.stringify(c.light), ...(c.atlas ? ['atlas'] : []))
      const script = scriptOf(c, packages, fileOf)
      if (script) fields.push(`script=${script}`)
      return fields.join('|')
    })
    const command = ['swift', 'test', '--filter', 'rendersAPackageForComparison']
    const [file, ...args] = slot ? ['zsh', slot, ...command] : command
    const env = withoutRenderSettings()
    env.MYRIAD_RENDER = specs.join('\n')
    env.DEVELOPER_DIR ??= '/Applications/Xcode.app/Contents/Developer'
    if (some[0]!.bustFade) env.BUST_FADE = '1'
    if (some[0]!.physics === false) env.PHYSICS = '0'
    for (const { name } of some.flatMap(c => framesOf(c, packages))) rmSync(join(out, `sw-${name}.png`), { force: true })
    const run = spawnSync(file!, args, { cwd: REPO, env, stdio: ['ignore', 'pipe', 'pipe'], encoding: 'utf8', maxBuffer: MAX_BUFFER })
    if (run.error) throw run.error
    // A frame it cannot draw (a driver field it does not have) is recorded and the rest drawn: reported, not fatal.
    const issues = run.stdout.split('\n').filter(line => /recorded an issue|↳ .* is not a (?:key|switch) here/.test(line))
    if (issues.length > 0) console.warn(`sw: ${issues.join('\n    ')}`)
    if (run.status !== 0 && issues.length === 0) throw new Error(`the Swift render failed\n${run.stdout.slice(-3000)}\n${run.stderr.slice(-3000)}`)
  }
}

// ---- Commands -------------------------------------------------------------------------------------------------------

/** `1150x1533` as a width and a height. */
function sizeOf(named: string): [number, number] {
  const found = /^(\d+)x(\d+)$/.exec(named)
  if (!found) throw new Error(`--size takes <w>x<h>, as 1150x1533\n${USAGE}`)
  return [Number(found[1]), Number(found[2])]
}

async function run(argv: string[]): Promise<void> {
  const paths: string[] = []
  let ports: Port[] = ['ts', 'rs', 'sw']
  let render: Port[] | undefined
  let rust = join(REPO, 'rust/target/release/examples/render')
  let slot: string | undefined
  let software = false
  let size: [number, number] | undefined
  let next: Package | undefined
  const value = (i: number): string => {
    const v = argv[i]
    if (v === undefined || v.startsWith('--')) throw new Error(`${argv[i - 1]} takes a value\n${USAGE}`)
    return v
  }
  const portsOf = (list: string): Port[] => {
    const named = list.split(',').filter(Boolean)
    const unknown = named.filter(p => !PORTS.includes(p as Port))
    if (unknown.length > 0) throw new Error(`no port ${unknown.join(', ')}: ports are ${PORTS.join(', ')}`)
    return named as Port[]
  }
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]!
    if (arg === '--ports') ports = portsOf(value(++i))
    else if (arg === '--render') render = value(++i) === 'none' ? [] : portsOf(argv[i]!)
    else if (arg === '--next') next = packageAt(resolve(value(++i)))
    else if (arg === '--rust') rust = resolve(value(++i))
    else if (arg === '--slot') slot = resolve(value(++i))
    else if (arg === '--software') software = true
    else if (arg === '--size') size = sizeOf(value(++i))
    else if (arg.startsWith('--')) throw new Error(`unknown option ${arg}\n${USAGE}`)
    else paths.push(arg)
  }
  if (paths.length !== 3) throw new Error(USAGE)
  const [pkg, out, casesFile] = paths.map(p => resolve(p)) as [string, string, string]
  const cases = (JSON.parse(readFileSync(casesFile, 'utf8')) as Case[]).map(c => size ? { ...c, width: size[0], height: size[1] } : c)
  cases.forEach(checkCase)
  const packages: Packages = { live: packageAt(pkg), next }
  const frames = cases.flatMap(c => framesOf(c, packages))
  if (new Set(frames.map(({ name }) => name)).size < frames.length) throw new Error('two frames of one name')
  mkdirSync(out, { recursive: true })
  const drawing = render ?? ports
  const report: Record<string, unknown> = { package: pkg, ...(next ? { next: next.dir } : {}), cases: {} }
  if (drawing.includes('ts')) {
    const started = Date.now()
    report.tsRenderer = await renderTs(packages, cases, out, software)
    console.log(`ts: ${frames.length} frames in ${((Date.now() - started) / 1000).toFixed(1)} s on ${report.tsRenderer}`)
  }
  if (drawing.includes('rs')) {
    const started = Date.now()
    const redrawn = renderRust(packages, cases, out, rust)
    console.log(`rs: ${frames.length} frames in ${((Date.now() - started) / 1000).toFixed(1)} s${redrawn > 0 ? ` (${redrawn} drawn more than twice: two draws differed)` : ''}`)
  }
  if (drawing.includes('sw')) {
    const started = Date.now()
    renderSwift(packages, cases, out, slot)
    console.log(`sw: ${frames.length} frames in ${((Date.now() - started) / 1000).toFixed(1)} s`)
  }
  for (const { name } of frames) {
    const pictures: Partial<Record<Port, Picture>> = {}
    const pairs: Record<string, Difference | 'not drawn' | { error: string }> = {}
    for (const p of ports.filter(p => existsSync(join(out, `${p}-${name}.png`)))) {
      try {
        pictures[p] = readPng(readFileSync(join(out, `${p}-${name}.png`)))
      }
      catch (error) {
        // A frame that does not read is reported with the pairs it is in, not the run's end.
        console.log(`  ${p}-${name}.png: ${error instanceof Error ? error.message : error}`)
      }
    }
    const drawn = ports.filter(p => pictures[p])
    console.log(`== ${name}${drawn.length < ports.length ? `  (not drawn: ${ports.filter(p => !drawn.includes(p)).join(', ')})` : ''}`)
    for (const [x, y] of [['ts', 'rs'], ['ts', 'sw'], ['rs', 'sw']] as const) {
      if (!ports.includes(x) || !ports.includes(y)) continue
      if (!pictures[x] || !pictures[y]) {
        pairs[`${x}-${y}`] = 'not drawn'
        continue
      }
      let compared: ReturnType<typeof difference>
      try {
        compared = difference(pictures[x], pictures[y])
      }
      catch (error) {
        // Both drawn, at different sizes (a frame left from another run).
        const message = error instanceof Error ? error.message : String(error)
        pairs[`${x}-${y}`] = { error: message }
        console.log(`  ${x}-${y}  ${message}`)
        continue
      }
      const { difference: d, heat } = compared
      pairs[`${x}-${y}`] = d
      writeFileSync(join(out, `heat-${x}-${y}-${name}.png`), writePng(heat))
      console.log(`  ${x}-${y}  ${describe(d)}`)
    }
    ;(report.cases as Record<string, unknown>)[name] = pairs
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
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [command, ...rest] = process.argv.slice(2)
  const main = command === 'run' ? run(rest) : command === 'diff' ? Promise.resolve().then(() => diff(rest)) : Promise.reject(new Error(USAGE))
  main.catch((error: unknown) => {
    console.error(error instanceof Error ? error.message : error)
    process.exit(1)
  })
}
