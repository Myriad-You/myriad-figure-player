// Sets one package's vertices from the players side by side: every layer's vertices where each player draws them (the
// package's pixel canvas, after the shared body stage: the lean, lift and pitch the GPU gives every layer), at the
// frames asked for. A frame's pixels say where two players differ; its vertices say which layer, by how much.
//
//   pnpm vertices run <package dir> <out dir> <cases.json> [--ports ts,sw] [--slot <wrapper>] [--release]
//   pnpm vertices diff <a.json> <b.json> [--case <name>] [--frame <n>] [--top <n>] [--skip <layer,…>]
//
// cases.json is scripts/parity.ts's (its width, height and light are not read here), each case with an optional
// `sampled`: the frames to read, 1 for the first sixtieth of a second (the last frame, `seconds` × 60, when not given),
// so scripts/parity-cases-standing.json serves as it is. A case with several `seconds`, or with what is asked on the way
// (`then`, `random`), is not taken. Every player is held and driven as for scripts/parity.ts: this
// player in headless Chromium (scripts/vertices.page.ts, through FigurePlayer.inspect), the Swift one in one
// `swift test --filter dumpsVerticesForComparison` run (swift/Tests/…/RenderForComparison.swift), behind `--slot` when
// given, built for release with `--release` (slower to build, much faster to step). out dir gets <port>.json: per
// case, per sampled frame, each layer's name, role, opacity, rest and drawn vertices (x, y interleaved, to 1e-4 px).
//
// `diff` reports, per case and frame, the layers furthest apart (largest and mean distance between a vertex and its
// own in the other run, px; where the two cut a layer's mesh differently, between the vertices at the same rest point,
// with how many there are), a layer drawn by only one of them, and per case the largest of all; layers both runs hide
// (opacity under 0.004) are left out. It exits non-zero when two runs do not have the same cases, frames or layers, a
// layer name is not one layer's, or `--case` / `--frame` matches nothing.
//
// `--slot <wrapper>`: a script the Swift command is run through as `zsh <wrapper> swift test …` (a build slot shared with
// other work, say); without it the command is run as it is.
//
// The JSON is the same for every player, so a dump any other player writes in it (the Rust one, from its own render
// binary) is read by `diff` the same way; a port of its own is one more runner here (PORTS, and one beside runSwift).
// It is (scripts/vertices.page.ts `VertexRun`):
//
//   [{ name: <case>, samples: [{ frame: <n>, layers: [{ name, role, opacity, rest: [x, y, …], drawn: [x, y, …] }] }] }]
//
// - name: the package's layer name exactly (layers pair by it); role its role; opacity as drawn this frame.
// - rest: its mesh's vertices as bound, pixel canvas; drawn: the same vertices this frame, the layer's transform put
//   through in Float32 as the GPU has it, then the body stage (its roll about bodyPivot by each point's share, then the
//   lift and pitch field) in doubles. Rounded to 1e-4 px.
// - frame: 1 for the state after the first 1/60 s step (as parity.ts counts them).
// `diff` prints text only: per frame `<case> frame <n>: <layer> <max> (mean <m>…); …`, per case `== <case>: largest …`.

import type { VertexCase, VertexLayer, VertexRun } from './vertices.page'
import { spawnSync } from 'node:child_process'
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import process from 'node:process'
import { fileURLToPath } from 'node:url'
import { build } from 'esbuild'
import { chromium } from 'playwright'
import { framesOf } from './vertices.page'

const USAGE = `usage: vertices run <package dir> <out dir> <cases.json> [--ports ts,sw] [--slot <wrapper>] [--release]
       vertices diff <a.json> <b.json> [--case <name>] [--frame <n>] [--top <n>] [--skip <layer,…>]`

type Port = 'ts' | 'sw'
const PORTS: readonly Port[] = ['ts', 'sw']
const REPO = fileURLToPath(new URL('..', import.meta.url))
const MAX_BUFFER = 256 << 20

async function runTs(pkg: string, cases: VertexCase[]): Promise<VertexRun[]> {
  const bundled = await build({ entryPoints: [join(REPO, 'scripts/vertices.page.ts')], bundle: true, format: 'iife', globalName: 'MyriadVertices', platform: 'browser', target: 'es2022', write: false, logLevel: 'warning' })
  const manifest = readFileSync(join(pkg, 'manifest.json'), 'utf8')
  const atlas = readFileSync(join(pkg, 'atlas.png'))
  const browser = await chromium.launch({ headless: true, args: ['--enable-unsafe-swiftshader'] })
  try {
    const page = await browser.newPage()
    page.on('pageerror', error => console.error(`page: ${error.message}`))
    page.on('console', message => message.type() === 'error' && console.error(`page: ${message.text()}`))
    await page.route('http://figure.test/**', (route) => {
      const path = new URL(route.request().url()).pathname
      if (path === '/') return route.fulfill({ contentType: 'text/html', body: '<!doctype html><meta charset="utf-8"><body></body>' })
      if (path === '/atlas.png') return route.fulfill({ contentType: 'image/png', body: atlas })
      return route.fulfill({ status: 404 })
    })
    await page.goto('http://figure.test/')
    await page.addScriptTag({ content: bundled.outputFiles[0]!.text })
    await page.evaluate(`window.vertexManifest = ${manifest}`)
    return await page.evaluate(`MyriadVertices.run(window.vertexManifest, ${JSON.stringify(cases)})`) as VertexRun[]
  }
  finally {
    await browser.close()
  }
}

function runSwift(pkg: string, cases: VertexCase[], out: string, slot: string | undefined, release: boolean): VertexRun[] {
  const runs: VertexRun[] = []
  // Physics is the run's (PHYSICS=0), so one run for each asked for; the cases come back in their own order.
  const byPhysics = new Map<boolean, VertexCase[]>()
  for (const c of cases) byPhysics.set(c.physics !== false, [...byPhysics.get(c.physics !== false) ?? [], c])
  const got = new Map<string, VertexRun>()
  for (const [physics, some] of byPhysics) {
    const files = some.map((c, i) => join(out, `sw-${i}-${physics ? 'p' : 'n'}.json`))
    const specs = some.map((c, i) => [pkg, JSON.stringify(c.driver), String(c.seconds), framesOf(c).sampled.join(','), files[i]].join('|'))
    const command = ['swift', 'test', ...(release ? ['-c', 'release'] : []), '--filter', 'dumpsVerticesForComparison']
    const [file, ...args] = slot ? ['zsh', slot, ...command] : command
    const env = { ...process.env }
    for (const name of ['BUST_FADE', 'PHYSICS', 'MYRIAD_RENDER', 'MYRIAD_LIGHT_ONLY', 'MYRIAD_VERTICES']) delete env[name]
    env.MYRIAD_VERTICES = specs.join('\n')
    env.DEVELOPER_DIR ??= '/Applications/Xcode.app/Contents/Developer'
    if (!physics) env.PHYSICS = '0'
    for (const f of files) rmSync(f, { force: true })
    const run = spawnSync(file!, args, { cwd: join(REPO, 'swift'), env, stdio: ['ignore', 'pipe', 'pipe'], encoding: 'utf8', maxBuffer: MAX_BUFFER })
    if (run.error) throw run.error
    if (run.status !== 0) throw new Error(`the Swift run failed\n${run.stdout.slice(-3000)}\n${run.stderr.slice(-3000)}`)
    some.forEach((c, i) => {
      got.set(c.name, { name: c.name, samples: JSON.parse(readFileSync(files[i]!, 'utf8')) })
      rmSync(files[i]!, { force: true })
    })
  }
  for (const c of cases) runs.push(got.get(c.name)!)
  return runs
}

async function run(argv: string[]): Promise<void> {
  const paths: string[] = []
  let ports: Port[] = [...PORTS]
  let slot: string | undefined
  let release = false
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]!
    const value = (): string => {
      const v = argv[++i]
      if (v === undefined || v.startsWith('--')) throw new Error(`${arg} takes a value\n${USAGE}`)
      return v
    }
    if (arg === '--ports') {
      ports = value().split(',').filter(Boolean) as Port[]
      if (ports.length === 0) throw new Error(`--ports names none of ${PORTS.join(', ')}`)
      const unknown = ports.filter(p => !PORTS.includes(p))
      if (unknown.length > 0) throw new Error(`no port ${unknown.join(', ')}: ports are ${PORTS.join(', ')}`)
    }
    else if (arg === '--slot') { slot = resolve(value()) }
    else if (arg === '--release') { release = true }
    else if (arg.startsWith('--')) { throw new Error(`unknown option ${arg}\n${USAGE}`) }
    else { paths.push(arg) }
  }
  if (paths.length !== 3) throw new Error(USAGE)
  const [pkg, out, casesFile] = paths.map(p => resolve(p)) as [string, string, string]
  const cases = JSON.parse(readFileSync(casesFile, 'utf8')) as VertexCase[]
  const moving = cases.find(c => typeof c.seconds !== 'number' || 'then' in c || 'random' in c)
  if (moving) throw new Error(`${moving.name}: only a driver set once, read at one \`seconds\`, is taken here`)
  mkdirSync(out, { recursive: true })
  for (const port of ports) {
    const started = Date.now()
    const runs = port === 'ts' ? await runTs(pkg, cases) : runSwift(pkg, cases, out, slot, release)
    writeFileSync(join(out, `${port}.json`), `${JSON.stringify(runs)}\n`)
    console.log(`${port}: ${cases.length} cases in ${((Date.now() - started) / 1000).toFixed(1)} s`)
  }
}

/** Whether two layers' meshes are cut alike: as many vertices, each at the same rest point (to 1e-3 px). */
function alike(a: VertexLayer, b: VertexLayer): boolean {
  return a.rest.length === b.rest.length && a.rest.every((v, i) => Math.abs(v - b.rest[i]!) < 1e-3)
}

/**
 * Which vertex of `b` each of `a`'s is (offsets into `drawn`): the same one, when the two meshes are cut alike; else
 * the one at the same rest point, to 1e-3 px, so two meshes cut differently are compared where their vertices coincide.
 */
function pairsOf(a: VertexLayer, b: VertexLayer): [number, number][] {
  if (alike(a, b)) return Array.from({ length: a.drawn.length / 2 }, (_, k) => [2 * k, 2 * k])
  const key = (rest: number[], i: number): string => `${Math.round(rest[i]! * 1e3)},${Math.round(rest[i + 1]! * 1e3)}`
  const at = new Map<string, number>()
  for (let j = 0; j < b.rest.length; j += 2) at.set(key(b.rest, j), j)
  const pairs: [number, number][] = []
  for (let i = 0; i < a.rest.length; i += 2) {
    const j = at.get(key(a.rest, i))
    if (j !== undefined) pairs.push([i, j])
  }
  return pairs
}

/** Hidden: under the opacity a layer is drawn with at all (eye whites excepted, which fade to 0 as drawn). */
const hidden = (name: string, opacity: number): boolean => opacity < 0.004 && !name.startsWith('eyewhite')

/** A whole number of at least `least` given for `option`. */
function count(option: string, value: string, least: number): number {
  const n = Number(value)
  if (!Number.isInteger(n) || n < least) throw new Error(`${option} takes a whole number from ${least}, not ${value}\n${USAGE}`)
  return n
}

function diff(argv: string[]): void {
  const paths: string[] = []
  let only: string | undefined
  let frame: number | undefined
  let top = 8
  let skip: string[] = []
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]!
    const value = (): string => {
      const v = argv[++i]
      if (v === undefined || v.startsWith('--')) throw new Error(`${arg} takes a value\n${USAGE}`)
      return v
    }
    if (arg === '--case') only = value()
    else if (arg === '--frame') frame = count(arg, value(), 1)
    else if (arg === '--top') top = count(arg, value(), 1)
    else if (arg === '--skip') skip = value().split(',')
    else if (arg.startsWith('--')) throw new Error(`unknown option ${arg}\n${USAGE}`)
    else paths.push(arg)
  }
  if (paths.length !== 2) throw new Error(USAGE)
  const [a, b] = paths.map(p => JSON.parse(readFileSync(resolve(p), 'utf8')) as VertexRun[]) as [VertexRun[], VertexRun[]]
  let mismatched = false
  const fail = (message: string): void => {
    console.log(`  ! ${message}`)
    mismatched = true
  }
  for (const cb of b) {
    if ((only === undefined || cb.name === only) && !a.some(c => c.name === cb.name)) fail(`${cb.name}: not in ${paths[0]}`)
  }
  if (only !== undefined && !a.some(c => c.name === only) && !b.some(c => c.name === only)) fail(`no case ${only} in either run`)
  for (const [run, cases] of [[paths[0], a], [paths[1], b]] as const) {
    for (const c of cases) {
      for (const sample of c.samples) {
        for (const l of sample.layers) {
          if (l.rest.length !== l.drawn.length || l.rest.length % 2 !== 0) fail(`${c.name} frame ${sample.frame}: ${l.name} in ${run} has ${l.rest.length} rest and ${l.drawn.length} drawn coordinates`)
        }
      }
    }
  }
  for (const ca of a) {
    if (only !== undefined && ca.name !== only) continue
    const cb = b.find(c => c.name === ca.name)
    if (!cb) {
      fail(`${ca.name}: not in ${paths[1]}`)
      continue
    }
    let caseMax = { px: 0, layer: '', frame: 0 }
    for (const sb of cb.samples) {
      if ((frame === undefined || sb.frame === frame) && !ca.samples.some(s => s.frame === sb.frame)) fail(`${ca.name} frame ${sb.frame}: not in ${paths[0]}`)
    }
    if (frame !== undefined && !ca.samples.some(s => s.frame === frame) && !cb.samples.some(s => s.frame === frame)) fail(`${ca.name}: no frame ${frame} in either run`)
    for (const sa of ca.samples) {
      if (frame !== undefined && sa.frame !== frame) continue
      const sb = cb.samples.find(s => s.frame === sa.frame)
      if (!sb) {
        fail(`${ca.name} frame ${sa.frame}: not in ${paths[1]}`)
        continue
      }
      const rows: { name: string, max: number, mean: number, opacity: [number, number], shared?: string }[] = []
      const theirs = new Map(sb.layers.map(l => [l.name, l]))
      for (const [run, layers] of [[paths[0], sa.layers], [paths[1], sb.layers]] as const) {
        if (new Set(layers.map(l => l.name)).size !== layers.length) fail(`${ca.name} frame ${sa.frame}: two layers of one name in ${run}`)
      }
      for (const la of sa.layers) {
        if (skip.includes(la.name)) continue
        const lb = theirs.get(la.name)
        theirs.delete(la.name)
        if (!lb) {
          if (!hidden(la.name, la.opacity)) fail(`${ca.name} frame ${sa.frame}: ${la.name} only in ${paths[0]}`)
          continue
        }
        if (hidden(la.name, la.opacity) && hidden(lb.name, lb.opacity)) continue
        const pairs = pairsOf(la, lb)
        if (pairs.length === 0) {
          fail(`${ca.name} frame ${sa.frame}: ${la.name} has ${la.drawn.length / 2} vertices, ${lb.drawn.length / 2} in ${paths[1]}, none at the same rest point`)
          continue
        }
        let max = 0
        let sum = 0
        for (const [i, j] of pairs) {
          const d = Math.hypot(la.drawn[i]! - lb.drawn[j]!, la.drawn[i + 1]! - lb.drawn[j + 1]!)
          max = Math.max(max, d)
          sum += d
        }
        const shared = alike(la, lb) ? undefined : `${pairs.length} of ${la.drawn.length / 2}/${lb.drawn.length / 2}`
        rows.push({ name: la.name, max, mean: sum / pairs.length, opacity: [la.opacity, lb.opacity], shared })
        if (max > caseMax.px) caseMax = { px: max, layer: la.name, frame: sa.frame }
      }
      for (const lb of theirs.values()) {
        if (!skip.includes(lb.name) && !hidden(lb.name, lb.opacity)) fail(`${ca.name} frame ${sa.frame}: ${lb.name} only in ${paths[1]}`)
      }
      rows.sort((x, y) => y.max - x.max)
      console.log(`${ca.name} frame ${sa.frame}: ${rows.slice(0, top).map(r => `${r.name} ${r.max.toFixed(4)} (mean ${r.mean.toFixed(4)}${r.shared ? `, vertices ${r.shared}` : ''}${r.opacity[0] !== r.opacity[1] ? `, opacity ${r.opacity[0]}/${r.opacity[1]}` : ''})`).join('; ')}`)
    }
    console.log(`== ${ca.name}: largest ${caseMax.px.toFixed(4)} px (${caseMax.layer || '-'}, frame ${caseMax.frame})`)
  }
  if (mismatched) process.exitCode = 1
}

const [command, ...rest] = process.argv.slice(2)
const main = command === 'run' ? run(rest) : command === 'diff' ? Promise.resolve().then(() => diff(rest)) : Promise.reject(new Error(USAGE))
main.catch((error: unknown) => {
  console.error(error instanceof Error ? error.message : error)
  process.exit(1)
})
