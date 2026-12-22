// scripts/quality-record.ts without a browser and without pictures: the same clips stepped through the stage in Node
// (a counting WebGL context that draws nothing, the atlas's pixels read from its PNG), every layer's vertices saved in
// the same files, so scripts/quality-measure.py's measurements of what hangs (its `stop`, `stop-roll`, `roll` and
// `yaw_dynamics`) read them as they read a recording's. For tuning how things swing: a clip takes a second or two, and
// nothing is drawn. The numbers a change is reported with are still a recording's.
//
//   pnpm exec tsx scripts/quality-sim.ts <package dir> <out dir> [--clips stop,roll,…] [--view scale,x0,y0] [--still]
//     [--fps 30] [--size 1080]
//
// `--view`: the recording's view (its clip.json's), so frame pixels are the same; without it, canvas pixels (scale 1).
// `--still`: physics off, so every vertex is where its pose alone carries it that frame: taken from the same clip with
// physics on, what is left is the swing itself.

import type { Clip, FrameRecord } from './quality-record.page'
import type { Pose, View } from './quality-stage.page'
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import process from 'node:process'
import { fileURLToPath } from 'node:url'
import { isRigManifest } from '../src/package/manifest/manifestValidation'
import { resetCachedAtlasImagesForTests } from '../src/render/webglRuntime'
import { Anime25DStage } from '../src/stage/stage'
import { fakeGl } from '../src/stage/stage.test-support'
import { readPng } from './parity'
import { ALL_CLIPS as CLIPS } from './quality-hang-clips'
import { DirectDriving, drawnVertices } from './quality-stage.page'

const USAGE = 'usage: quality-sim <package dir> <out dir> [--clips a,b] [--view scale,x0,y0] [--still] [--fps 30] [--size 1080]'

const TRACKED = ['headYaw', 'headPitch', 'headRoll', 'lidL', 'lidR', 'jaw', 'eyeSmile', 'lipCurve', 'bodyLean', 'torsoTurn', 'gazeX', 'gazeY'] as const

function restOf(key: string): number {
  return key === 'lidL' || key === 'lidR' ? 1 : 0
}

/** scripts/quality-record.page.ts's poseAt. */
function poseAt(clip: Clip, t: number): { pose: Pose, key?: string, holdEnds: boolean } {
  let from: Pose = {}
  let at = 0
  for (const segment of clip.segments) {
    const end = at + segment.ease + segment.hold
    if (t <= end + 1e-9) {
      const share = segment.ease > 0 ? Math.min(1, Math.max(0, (t - at) / segment.ease)) : 1
      const eased = segment.linear ? share : share * share * (3 - 2 * share)
      const pose: Pose = {}
      for (const key of new Set([...Object.keys(from), ...Object.keys(segment.to)]) as Set<keyof Pose>) {
        const a = from[key] ?? restOf(key)
        const b = segment.to[key] ?? restOf(key)
        pose[key] = typeof a === 'number' && typeof b === 'number' ? a + (b - a) * eased : b
      }
      return { pose, key: segment.key, holdEnds: Math.abs(t - end) < 1e-6 }
    }
    from = { ...Object.fromEntries(Object.keys(from).map(key => [key, restOf(key)])), ...segment.to }
    at = end
  }
  return { pose: from, holdEnds: false }
}

/** The page a stage asks of, in Node: canvases that read the atlas's own pixels, an image that is loaded at once. */
export function installPage(atlas: { width: number, height: number, rgba: Uint8Array }): void {
  const set = (name: string, value: unknown): void => {
    Object.defineProperty(globalThis, name, { value, configurable: true, writable: true })
  }
  const canvas2d = () => {
    let from = { sx: 0, sy: 0 }
    const context = {
      drawImage(_source: unknown, sx = 0, sy = 0) { from = { sx, sy } },
      getImageData(_x: number, _y: number, w: number, h: number) {
        const data = new Uint8ClampedArray(w * h * 4)
        for (let y = 0; y < h; y++) {
          const ay = from.sy + y
          if (ay >= atlas.height) break
          const width = Math.min(w, atlas.width - from.sx)
          if (width > 0) data.set(atlas.rgba.subarray((ay * atlas.width + from.sx) * 4, (ay * atlas.width + from.sx + width) * 4), y * w * 4)
        }
        return { data, width: w, height: h }
      },
    }
    return { width: 0, height: 0, getContext: () => context }
  }
  class FakeImage {
    width = atlas.width
    height = atlas.height
    naturalWidth = atlas.width
    naturalHeight = atlas.height
    complete = false
    crossOrigin = ''
    onload: (() => void) | null = null
    onerror: (() => void) | null = null
    get src(): string { return '' }
    set src(url: string) {
      if (!url) return
      this.complete = true
      queueMicrotask(() => this.onload?.())
    }

    async decode(): Promise<void> {}
  }
  set('document', { createElement: canvas2d, hidden: false })
  set('navigator', { userAgent: 'Mozilla/5.0 (Macintosh) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36' })
  set('Image', FakeImage)
  set('HTMLCanvasElement', class {})
  for (const name of ['Worker', 'OffscreenCanvas', 'createImageBitmap']) set(name, undefined)
  resetCachedAtlasImagesForTests()
}

async function main(): Promise<void> {
  const argv = process.argv.slice(2)
  const paths: string[] = []
  const options: Record<string, string> = {}
  let still = false
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]!
    if (arg === '--still') still = true
    else if (arg.startsWith('--')) options[arg] = argv[++i] ?? ''
    else paths.push(arg)
  }
  if (paths.length !== 2) throw new Error(USAGE)
  const [pkg, out] = [resolve(paths[0]!), resolve(paths[1]!)]
  const fps = Number(options['--fps'] ?? 30)
  const size = Number(options['--size'] ?? 1080)
  const names = options['--clips']?.split(',')
  const clips = names ? CLIPS.filter(c => names.includes(c.name)) : CLIPS
  const unknown = (names ?? []).filter(n => !clips.some(c => c.name === n))
  if (unknown.length > 0) throw new Error(`no clip named ${unknown.join(', ')} (there are ${CLIPS.map(c => c.name).join(', ')})`)
  const manifest = JSON.parse(readFileSync(join(pkg, 'manifest.json'), 'utf8')) as { anime25dPlayback: never }
  const pixelCanvas = (manifest.anime25dPlayback as { pixelCanvas: { width: number, height: number } }).pixelCanvas
  const [scale, x0, y0] = (options['--view'] ?? '1,0,0').split(',').map(Number) as [number, number, number]
  const view: View = options['--view'] ? { scale, x0, y0, width: size, height: size } : { scale: 1, x0: 0, y0: 0, width: Math.ceil(pixelCanvas.width), height: Math.ceil(pixelCanvas.height) }
  installPage(readPng(readFileSync(join(pkg, 'atlas.png'))))

  for (const clip of clips) {
    const dir = join(out, clip.name)
    mkdirSync(join(dir, 'verts'), { recursive: true })
    mkdirSync(join(dir, 'static'), { recursive: true })
    const canvas = new (globalThis.HTMLCanvasElement as unknown as new () => Record<string, unknown>)()
    Object.assign(canvas, { width: 300, height: 150, style: {}, getContext: (kind: string) => (kind === 'webgl2' ? gl : null) })
    const gl = fakeGl({ live: {}, draws: 0 }, canvas)
    const driving = new DirectDriving(() => 0.5)
    const stage = new Anime25DStage(canvas as unknown as HTMLCanvasElement, manifest.anime25dPlayback, isRigManifest(manifest) ? manifest : undefined, driving as never, driving.shared) as Anime25DStage<unknown>
    stage.resize(pixelCanvas.width, pixelCanvas.height, 1)
    await stage.loadAtlas('/atlas.png')
    const held: Pose = still ? { physics: false } : {}
    driving.pose = held
    for (let i = 0; i < 90; i++) stage.tick(1 / 60)
    const first = stage.inspect()
    const inside = (stage as unknown as { layers: Array<{ atlasUvs: Float32Array }> }).layers
    const concat = (parts: Float32Array[]): Float32Array => {
      const all = new Float32Array(parts.reduce((n, p) => n + p.length, 0))
      let at = 0
      for (const p of parts) { all.set(p, at); at += p.length }
      return all
    }
    const bytes = (array: Float32Array | Uint16Array): Uint8Array => new Uint8Array(array.buffer, array.byteOffset, array.byteLength)
    writeFileSync(join(dir, 'static/rest.f32'), bytes(concat(first.layers.map(l => l.rest))))
    writeFileSync(join(dir, 'static/uv.f32'), bytes(concat(inside.map(l => new Float32Array(l.atlasUvs)))))
    const indices = new Uint16Array(first.layers.reduce((n, l) => n + l.indices.length, 0))
    let at = 0
    for (const l of first.layers) { indices.set(l.indices, at); at += l.indices.length }
    writeFileSync(join(dir, 'static/indices.u16'), bytes(indices))
    const layers = first.layers.map(layer => ({ name: layer.name, role: layer.role, group: layer.group, side: layer.side, vertices: layer.rest.length / 2, indices: layer.indices.length, base: Boolean(layer.hairBase), hangsFrom: layer.hangsFrom?.host ?? null }))

    const frames: FrameRecord[] = []
    const count = Math.round(clip.segments.reduce((sum, s) => sum + s.ease + s.hold, 0) * fps)
    const perFrame = Math.round(60 / fps)
    for (let f = 1; f <= count; f++) {
      let asked: Pose = {}
      let key: string | undefined
      let holdEnds = false
      for (let sub = perFrame - 1; sub >= 0; sub--) {
        const now = poseAt(clip, f / fps - sub / 60)
        asked = now.pose
        key = now.key
        holdEnds = now.holdEnds
        driving.pose = { ...asked, ...held }
        stage.tick(1 / 60)
      }
      const seen = stage.inspect()
      const numbers = (from: Record<string, unknown>): Record<string, number> => Object.fromEntries(TRACKED.map(k => [k, Number(from[k] ?? restOf(k))]))
      const record: FrameRecord = { frame: f, t: f / fps, asked: numbers(asked), drawn: numbers(seen.driver as never), posture: seen.posture }
      if (key && holdEnds) record.key = key
      frames.push(record)
      const vertices = drawnVertices(seen)
      const blob = new Float32Array(vertices.reduce((n, v) => n + 1 + v.drawn.length + (v.base?.length ?? 0), 0))
      let w = 0
      for (const v of vertices) {
        blob[w++] = v.opacity
        blob.set(v.drawn, w); w += v.drawn.length
        if (v.base) { blob.set(v.base, w); w += v.base.length }
      }
      writeFileSync(join(dir, `verts/${String(f).padStart(4, '0')}.f32`), bytes(blob))
    }
    writeFileSync(join(dir, 'clip.json'), `${JSON.stringify({ package: pkg, clip, simulated: true, still, view, fps, pixelCanvas, envelope: driving.envelope, layers, frames })}\n`)
    console.log(`${clip.name}: ${frames.length} frames${still ? ' (physics off)' : ''}`)
    stage.dispose()
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  main().catch((error: unknown) => {
    console.error(error instanceof Error ? error.stack : error)
    process.exit(1)
  })
}
