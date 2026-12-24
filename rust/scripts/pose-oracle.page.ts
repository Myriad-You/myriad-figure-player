// The page's side of rust/scripts/pose-oracle.ts, bundled into the page as `PoseOracle`: the player itself
// (`FigurePlayer`, its basic driving held still) on one package, its poses taken at the times asked for, and what it
// makes of a pose changed (`renderPose`).

import type { Anime25DDriver } from '../../src/motion/driver'
import type { Anime25DPose } from '../../src/pose/pose'
import type { Anime25DPlaybackDocument } from '../../src/package/types'
import { blendPoses, poseFromJSON, poseToJSON } from '../../src/pose/pose'
import { FigurePlayer } from '../../src/player/player'

/** What is put at `path` in a manifest's playback; past a list's end, added to it. A text `copy:name` is that layer's. */
export type Put = [path: Array<string | number>, value: unknown]

/** A change to what is at `path` in a pose. */
export type Change = 'missing' | 'null' | 'text' | 'none' | 'list' | 'nan' | 'endless' | 'shorter' | 'longer'
export interface Refusal { path: Array<string | number>, change: Change, fits: boolean }

export interface Request {
  playback: Anime25DPlaybackDocument
  atlas: string
  /** Each stretch: asked for, for so many frames of `delta` seconds (a sixtieth), the thinking sticker asked for so strongly; its pose taken at its end. */
  stretches: Array<{ driver: Partial<Record<keyof Anime25DDriver, number | boolean>>, frames: number, delta?: number, spinner?: number }>
  /** Whether to say what becomes of the last pose changed at each place of it. */
  refusals: boolean
}

const STILL: Partial<Anime25DDriver> = { breathing: false, torsoBreath: false, hairWind: false, idleSway: false, autoBlink: false, followPointer: false, talking: false }

interface Seen { driving: { spinnerLevel: () => number } }

/** A manifest's playback with `changes` made to it. */
export function put(playback: Record<string, any>, changes: Put[]): Record<string, any> {
  for (const [path, value] of changes) {
    let at = playback as any
    for (const key of path.slice(0, -1)) at = at[key]
    const key = path.at(-1)!
    if (key === -1) {
      const { copy, ...given } = value as Record<string, unknown>
      at.push({ ...structuredClone(at.find((layer: { name: string }) => layer.name === copy)), z: at.length, ...given })
    }
    else if (value === undefined) {
      delete at[key]
    }
    else {
      at[key] = value
    }
  }
  return playback
}

/** The same value with every object's keys in order: one text for one pose, whoever wrote it. */
function sorted(value: unknown): unknown {
  if (typeof value !== 'object' || value === null || ArrayBuffer.isView(value)) return value
  if (Array.isArray(value)) return value.map(sorted)
  return Object.fromEntries(Object.entries(value).sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0).map(([key, own]) => [key, sorted(own)]))
}
export const text = (pose: Anime25DPose) => poseToJSON(sorted(pose) as Anime25DPose)

export async function run({ playback, atlas, stretches, refusals }: Request): Promise<{ poses: string[], refusals: Refusal[] }> {
  const canvas = document.createElement('canvas')
  const player = new FigurePlayer(canvas, playback, undefined, () => 0.5)
  player.resize(playback.pixelCanvas.width, playback.pixelCanvas.height, 1)
  await player.loadAtlas(atlas)
  let spinner = 0
  ;(player as unknown as Seen).driving.spinnerLevel = () => spinner
  player.set(STILL)
  const poses: Anime25DPose[] = []
  for (const stretch of stretches) {
    player.set(stretch.driver as Partial<Anime25DDriver>)
    spinner = stretch.spinner ?? 0
    for (let i = 0; i < stretch.frames; i++) player.tick(stretch.delta ?? 1 / 60)
    poses.push(player.getPose()!)
  }
  const last = poses.at(-1)!
  const out: Refusal[] = []
  if (refusals) {
    for (const { path, change } of changes(last)) out.push({ path, change, fits: player.renderPose(changed(last, path, change)) })
  }
  player.dispose()
  return { poses: poses.map(text), refusals: out }
}

/** Every key of a pose, and of each list in it the first that is there, changed each way that means something to it. */
function changes(pose: Anime25DPose): Array<{ path: Array<string | number>, change: Change }> {
  const out: Array<{ path: Array<string | number>, change: Change }> = []
  const walk = (value: unknown, path: Array<string | number>): void => {
    const ways: Change[] = ['missing', 'null', 'text', 'list']
    if (typeof value === 'number') ways.push('nan', 'endless')
    if (ArrayBuffer.isView(value)) ways.push('nan', 'shorter', 'longer', 'none')
    if (Array.isArray(value)) ways.push('shorter', 'longer', 'none')
    // (A driver is not read to draw a pose: one of it stands for all.)
    if (path.length > 0) out.push(...ways.map(change => ({ path, change })))
    if (path[0] === 'driver' || typeof value !== 'object' || value === null || ArrayBuffer.isView(value)) return
    if (Array.isArray(value)) {
      // In a list of layers, one whose vertices move and one that is carried whole; else the first.
      const seen = new Set<string>()
      value.forEach((own, i) => {
        const kind = path[0] === 'arms' && path.length === 1 ? String(i) : typeof own === 'object' && own ? String((own as { vertices?: unknown }).vertices === null) : typeof own
        if (!seen.has(kind)) {
          seen.add(kind)
          walk(own, [...path, i])
        }
      })
      return
    }
    for (const [key, own] of Object.entries(value)) walk(own, [...path, key])
  }
  walk(pose, [])
  return out
}

function changed(pose: Anime25DPose, path: Array<string | number>, change: Change): Anime25DPose {
  const out = structuredClone(pose)
  let at = out as unknown as Record<string | number, unknown>
  for (const key of path.slice(0, -1)) at = at[key] as Record<string | number, unknown>
  const key = path.at(-1)!
  const own = at[key]
  if (change === 'missing') {
    if (Array.isArray(at)) at.splice(key as number, 1)
    else delete at[key]
    return out
  }
  at[key] = ((): unknown => {
    switch (change) {
      case 'null': return null
      case 'text': return 'other'
      case 'list': return [0]
      case 'none': return ArrayBuffer.isView(own) ? new (own.constructor as Float32ArrayConstructor)(0) : []
      case 'endless': return Number.POSITIVE_INFINITY
      case 'nan': {
        if (typeof own === 'number') return Number.NaN
        const view = (own as Float32Array).slice()
        // (Of whole numbers, one past every other.)
        view[0] = own instanceof Float32Array ? Number.NaN : 65535
        return view
      }
      case 'shorter': return (own as unknown[]).slice(0, -1)
      case 'longer': {
        if (Array.isArray(own)) return [...own, own.at(-1)]
        const view = new ((own as Float32Array).constructor as Float32ArrayConstructor)((own as Float32Array).length + 1)
        view.set(own as Float32Array)
        return view
      }
    }
  })()
  return out
}

/** What each text is read as, written again; or the error it is refused with. */
export function read(texts: string[]): Array<{ text: string } | { version: string } | { unreadable: true }> {
  return texts.map((json) => {
    try {
      return { text: text(poseFromJSON(json)) }
    }
    catch (error) {
      const params = (error as { params?: { version?: string } }).params
      return params?.version === undefined ? { unreadable: true } : { version: params.version }
    }
  })
}

export function blend(asked: Array<{ a: string, b: string, share: number }>): string[] {
  return asked.map(({ a, b, share }) => text(blendPoses(poseFromJSON(a), poseFromJSON(b), share)))
}
