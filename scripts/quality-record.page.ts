// The page's side of scripts/quality-record.ts, bundled into the page as `MyriadQuality`.

import type { Pose, QualityStage, View } from './quality-stage.page'
import { encodeRgbaPng } from '../src/pose/framePng'
import { largestMove, seenMask, STILL_PX, STILL_SECONDS } from './quality-rules'
import { base64, drawnVertices, makeStage, readSolo, readView, redraw, run } from './quality-stage.page'

/**
 * The pose eased to (smoothstep, or a straight line with `linear`) over `ease` seconds, then held `hold`. With
 * `untilStill`, the hold goes on past `hold` until the figure is still (quality-rules.ts), for `untilStill` seconds
 * in all at most; the frames it goes on for are frames of the clip like any other.
 */
export interface Segment { to: Pose, ease: number, hold: number, untilStill?: number, linear?: boolean, key?: string }
export interface Clip { name: string, segments: Segment[] }

export interface HeadMeasure {
  /** The figure's outline at eye height, canvas pixels: the run of drawn pixels the face's middle is in. */
  left: number
  right: number
  eyeY: number
  faceX: number
  /** The top of what is drawn above the face's middle. */
  top: number
}

export interface RecordRequest {
  manifest: { anime25dPlayback: never }
  clip: Clip
  fps: number
  view: View
  /** Each layer drawn alone at the frames a segment names with `key`. */
  solo: boolean
  /** Only the key frames are read back and saved (a sweep of held poses, not a clip to watch). */
  keysOnly?: boolean
}

export interface FrameRecord {
  frame: number
  t: number
  asked: Record<string, number>
  drawn: Record<string, number>
  posture: { lift: number, pitch: number, torsoYaw: number, lean: number }
  key?: string
  /**
   * At a key frame: whether the figure was still when it was taken (false: the hold ran out first, so what hangs is
   * read while it moves), the furthest a vertex moved in the STILL_SECONDS before (frame pixels), and how many frames
   * the hold went on past its own length.
   */
  held?: { still: boolean, moved: number, extraFrames: number }
  /**
   * Each layer drawn alone (`file`), and where it is seen in the picture (`seenFile`: the same box, opaque where the
   * picture changes when the layer is taken out of it); `pixels` and `seen` count them.
   */
  solos?: Array<{ layer: number, name: string, x: number, y: number, width: number, height: number, pixels: number, file: string, seen: number, seenFile: string }>
}

export interface RecordAnswer {
  view: View
  fps: number
  pixelCanvas: { width: number, height: number }
  envelope: unknown
  layers: Array<{ name: string, role: string, group: string, side: string | null, vertices: number, indices: number, base: boolean, hangsFrom: string | null }>
  frames: FrameRecord[]
}

type Save = (path: string, base64: string) => Promise<void>
const save = (): Save => (window as unknown as { saveFile: Save }).saveFile

const TRACKED = ['headYaw', 'headPitch', 'headRoll', 'lidL', 'lidR', 'jaw', 'eyeSmile', 'lipCurve', 'bodyLean', 'torsoTurn', 'gazeX', 'gazeY'] as const

/** Where the head is in the art, from the figure drawn at rest at `scale`. */
export async function measureHead(manifest: { anime25dPlayback: never }, scale: number): Promise<HeadMeasure> {
  const q = await makeStage(manifest, scale)
  try {
    run(q, 1)
    const [bw, bh] = [q.gl.drawingBufferWidth, q.gl.drawingBufferHeight]
    const pixels = readView(q, { scale, x0: 0, y0: 0, width: bw, height: bh })
    const anchors = (manifest.anime25dPlayback as { anchors: { face: { cx: number }, eyeL: { y0: number, y1: number }, eyeR: { y0: number, y1: number } } }).anchors
    const s = bw / q.pixelCanvas.width
    const faceX = anchors.face.cx
    const eyeY = (anchors.eyeL.y0 + anchors.eyeL.y1 + anchors.eyeR.y0 + anchors.eyeR.y1) / 4
    const drawn = (x: number, y: number): boolean => pixels[(y * bw + x) * 4 + 3]! > 127
    const lefts: number[] = []
    const rights: number[] = []
    const cx = Math.round(faceX * s)
    for (let y = Math.round((eyeY - 20) * s); y <= Math.round((eyeY + 20) * s); y++) {
      if (y < 0 || y >= bh || !drawn(cx, y)) continue
      let l = cx
      let r = cx
      while (l > 0 && drawn(l - 1, y)) l--
      while (r < bw - 1 && drawn(r + 1, y)) r++
      lefts.push(l / s)
      rights.push(r / s)
    }
    const median = (v: number[]): number => v.toSorted((a, b) => a - b)[v.length >> 1] ?? Number.NaN
    const from = Math.round(median(lefts) * s)
    const to = Math.round(median(rights) * s)
    const rowDrawn = (y: number): boolean => {
      for (let x = from; x <= to; x++) {
        if (drawn(x, y)) return true
      }
      return false
    }
    let top = 0
    for (let y = 0; y < bh; y++) {
      if (rowDrawn(y)) {
        top = y / s
        break
      }
    }
    return { left: median(lefts), right: median(rights), eyeY, faceX, top }
  }
  finally {
    q.stage.dispose()
  }
}

function poseAt(clip: Clip, t: number): { pose: Pose, key?: string, holdEnds: boolean, hold: number, upTo: number } {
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
      return { pose, key: segment.key, holdEnds: Math.abs(t - end) < 1e-6, hold: segment.hold, upTo: Math.max(segment.hold, segment.untilStill ?? 0) }
    }
    from = { ...Object.fromEntries(Object.keys(from).map(key => [key, restOf(key as keyof Pose)])), ...segment.to }
    at = end
  }
  return { pose: from, holdEnds: false, hold: 0, upTo: 0 }
}

/** Rest values of what a clip may ask for (the rest of REST is left alone). */
function restOf(key: keyof Pose): number {
  return key === 'lidL' || key === 'lidR' ? 1 : 0
}

export function clipSeconds(clip: Clip): number {
  return clip.segments.reduce((sum, segment) => sum + segment.ease + segment.hold, 0)
}

async function soloLayers(q: QualityStage, view: View, frame: number, names: string[]): Promise<NonNullable<FrameRecord['solos']>> {
  const solos: NonNullable<FrameRecord['solos']> = []
  const layers = q.inside.layers
  // What is drawn with every layer hidden (modelled arms are not layers): taken out of each layer's own picture.
  const none = readSolo(q, view, () => false)
  // The picture drawn as each picture without a layer is drawn, to be told from them pixel by pixel.
  const whole = readSolo(q, view, () => true)
  for (let index = 0; index < layers.length; index++) {
    if (layers[index]!.frameOpacity < 0.004 || !layers[index]!.vao) continue
    const pixels = readSolo(q, view, i => i === index)
    let [x0, y0, x1, y1, count] = [view.width, view.height, -1, -1, 0]
    for (let y = 0; y < view.height; y++) {
      for (let x = 0; x < view.width; x++) {
        const at = (y * view.width + x) * 4
        if (none[at + 3]! > 0 && pixels[at] === none[at] && pixels[at + 1] === none[at + 1] && pixels[at + 2] === none[at + 2] && pixels[at + 3] === none[at + 3]) pixels[at + 3] = 0
        if (pixels[at + 3]! < 8) continue
        count++
        if (x < x0) x0 = x
        if (x > x1) x1 = x
        if (y < y0) y0 = y
        if (y > y1) y1 = y
      }
    }
    if (count === 0) continue
    const [width, height] = [x1 - x0 + 1, y1 - y0 + 1]
    const crop = new Uint8Array(width * height * 4)
    for (let y = 0; y < height; y++) crop.set(pixels.subarray(((y0 + y) * view.width + x0) * 4, ((y0 + y) * view.width + x0 + width) * 4), y * width * 4)
    const file = `solo/${String(frame).padStart(4, '0')}/${String(index).padStart(3, '0')}.png`
    await save()(file, base64(await encodeRgbaPng(crop, width, height)))
    const seen = seenMask(whole, readSolo(q, view, i => i !== index), pixels)
    const seenCrop = new Uint8Array(width * height * 4)
    let seenCount = 0
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        if (seen[(y0 + y) * view.width + x0 + x] === 0) continue
        seenCrop.fill(255, (y * width + x) * 4, (y * width + x) * 4 + 4)
        seenCount++
      }
    }
    const seenFile = file.replace(/\.png$/, '.seen.png')
    await save()(seenFile, base64(await encodeRgbaPng(seenCrop, width, height)))
    solos.push({ layer: index, name: names[index]!, x: x0, y: y0, width, height, pixels: count, file, seen: seenCount, seenFile })
  }
  redraw(q)
  return solos
}

export async function record(request: RecordRequest): Promise<RecordAnswer> {
  const { clip, fps, view } = request
  const q = await makeStage(request.manifest, view.scale)
  try {
    run(q, 1.5)
    const first = q.stage.inspect()
    const inside = q.inside.layers
    const layers = first.layers.map((layer, i) => ({ name: layer.name, role: layer.role, group: layer.group, side: layer.side, vertices: layer.rest.length / 2, indices: layer.indices.length, base: Boolean(layer.hairBase), hangsFrom: layer.hangsFrom?.host ?? null, uv: inside[i]!.atlasUvs }))
    const concat = (parts: Float32Array[]): Float32Array => {
      const out = new Float32Array(parts.reduce((n, p) => n + p.length, 0))
      let at = 0
      for (const p of parts) { out.set(p, at); at += p.length }
      return out
    }
    await save()('static/rest.f32', base64(new Uint8Array(concat(first.layers.map(l => l.rest)).buffer)))
    await save()('static/uv.f32', base64(new Uint8Array(concat(layers.map(l => new Float32Array(l.uv))).buffer)))
    const indices = new Uint16Array(first.layers.reduce((n, l) => n + l.indices.length, 0))
    let at = 0
    for (const l of first.layers) { indices.set(l.indices, at); at += l.indices.length }
    await save()('static/indices.u16', base64(new Uint8Array(indices.buffer)))

    const frames: FrameRecord[] = []
    const steps = Math.round(clipSeconds(clip) * fps)
    const perFrame = Math.round(60 / fps)
    if (Math.abs(perFrame - 60 / fps) > 1e-9) throw new Error(`fps ${fps} does not divide 60`)
    const numbers = (from: Record<string, unknown>): Record<string, number> => Object.fromEntries(TRACKED.map(k => [k, Number(from[k] ?? (k === 'lidL' || k === 'lidR' ? 1 : 0))]))
    // The last STILL_SECONDS of every vertex as drawn, for telling when the figure is still.
    const span = Math.round(STILL_SECONDS * fps) + 1
    const history: Float32Array[] = []
    let f = 0
    for (let step = 1; step <= steps; step++) {
      let now = poseAt(clip, step / fps)
      for (let sub = perFrame - 1; sub >= 0; sub--) {
        now = poseAt(clip, step / fps - sub / 60)
        q.driving.pose = now.pose
        q.stage.tick(1 / 60)
      }
      const ends = Boolean(now.key && now.holdEnds)
      const mostExtra = Math.round((now.upTo - now.hold) * fps)
      // A frame of the clip's own time, then (at the end of a hold that waits for the figure to be still) as many more
      // of the same pose as it takes.
      for (let extra = 0; ; extra++) {
        f++
        const seen = q.stage.inspect()
        const vertices = drawnVertices(seen)
        history.push(concat(vertices.flatMap(v => v.base ? [v.drawn, v.base] : [v.drawn])))
        if (history.length > span) history.shift()
        const moved = ends ? largestMove(history) * view.scale : 0
        const still = history.length === span && moved <= STILL_PX
        const goesOn = ends && !still && extra < mostExtra
        const name = String(f).padStart(4, '0')
        const record: FrameRecord = { frame: f, t: f / fps, asked: numbers(now.pose), drawn: numbers(seen.driver as never), posture: seen.posture }
        frames.push(record)
        if (!request.keysOnly || (ends && !goesOn)) {
          const pixels = readView(q, view)
          await save()(`frames/${name}.png`, base64(await encodeRgbaPng(pixels, view.width, view.height)))
          const blob = new Float32Array(vertices.reduce((n, v) => n + 1 + v.drawn.length + (v.base?.length ?? 0), 0))
          let w = 0
          for (const v of vertices) {
            blob[w++] = v.opacity
            blob.set(v.drawn, w); w += v.drawn.length
            if (v.base) { blob.set(v.base, w); w += v.base.length }
          }
          await save()(`verts/${name}.f32`, base64(new Uint8Array(blob.buffer)))
        }
        // A key frame is the last frame of the hold that names it: the most settled one.
        if (ends && !goesOn) {
          record.key = now.key
          record.held = { still, moved: Math.round(moved * 1000) / 1000, extraFrames: extra }
          if (request.solo) record.solos = await soloLayers(q, view, f, layers.map(l => l.name))
        }
        if (!goesOn) break
        for (let sub = 0; sub < perFrame; sub++) q.stage.tick(1 / 60)
      }
    }
    return { view, fps, pixelCanvas: q.pixelCanvas, envelope: q.driving.envelope, layers: layers.map(({ uv: _uv, ...rest }) => rest), frames }
  }
  finally {
    q.stage.dispose()
  }
}
