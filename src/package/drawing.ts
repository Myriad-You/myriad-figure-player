import type { OwnFace } from './ownFace'
import type { Anime25DPlayback, Anime25DPlaybackLayer } from './types'
import { everyItem } from './manifest/lists'
import { isOwnFace } from './ownFace'
import { isRecord, isText, MAX_NAME, saysOnly } from './playbackValidation'

// How a figure's layers are drawn beyond their array order (docs/format.md §5.15), from version 10 on: layers that
// change places as the head turns, and layers cut to others. A layer is named as `layers` names it; a name stands for
// every layer that has it.

/** Layers drawn in another place in the stack while the head is turned past an angle. */
export interface Anime25DDrawSwitch {
  /** What moves. They keep their order among themselves. */
  layers: string[]
  axis: 'headYaw' | 'headPitch'
  /** They move once the head is this far or further; which way is further, `back` says. */
  past: number
  /** And move back once it is here again or short of here: nearer than `past`, so that a head held at either stays put. */
  back: number
  /** Drawn just under the lowest layer of this name while moved; or `over`, just over its uppermost. One of the two. */
  under?: string
  over?: string
  /** How long a move is faded over; 0 is at once, for layers that do not lie over what they pass. DRAW_SWITCH_SECONDS without. */
  seconds?: number
}

/** Layers drawn only where others are (`inside`), only where others are not (`outside`), or both. */
export interface Anime25DDrawClip {
  layers: string[]
  /** Shown where any of these is drawn. */
  inside?: string[]
  /** Not shown where any of these is drawn. */
  outside?: string[]
}

export interface Anime25DDrawing {
  version: 1
  switches?: Anime25DDrawSwitch[]
  clips?: Anime25DDrawClip[]
  /** The figure's own eyes and mouth (§5.15.3). */
  ownFace?: OwnFace
}

/** How long a move is faded over when its switch does not say. Half of it is seen: the other place fades in first, under what will cover it. */
export const DRAW_SWITCH_SECONDS = 0.3
/** The least a switch's `past` and `back` lie apart: more than a head held still sways. */
export const DRAW_SWITCH_MARGIN = 0.02
const MAX_SWITCH_SECONDS = 2
/** The most switches, clips, and names in each of their lists: the most layers. */
const MAX_DRAWING = 128
/** What a `drawing`, a switch and a clip may say (`saysOnly`). */
const DRAWING_FIELDS = new Set(['version', 'switches', 'clips', 'ownFace'])
const SWITCH_FIELDS = new Set(['layers', 'axis', 'past', 'back', 'under', 'over', 'seconds'])
const CLIP_FIELDS = new Set(['layers', 'inside', 'outside'])

/** What a package says of its drawing; undefined for one of a version without it, whatever it holds under the name. */
export function drawingOf(playback: Readonly<Anime25DPlayback>): Anime25DDrawing | undefined {
  return playback.version === 10 ? playback.drawing : undefined
}

/** A version 10 package's `drawing`, naming only layers it has. */
export function isDrawing(value: unknown, layers: readonly Anime25DPlaybackLayer[]): value is Anime25DDrawing {
  if (!isRecord(value) || value.version !== 1) return false
  if (!saysOnly(value, DRAWING_FIELDS)) return false
  const names = new Set(layers.map(layer => layer.name))
  const named = (name: unknown): name is string => isText(name, MAX_NAME) && names.has(name)
  const listed = (list: unknown): list is string[] => Array.isArray(list) && list.length > 0 && list.length <= MAX_DRAWING && everyItem(list, named)
  const apart = (list: unknown, from: string[]) => list === undefined || (listed(list) && !list.some(name => from.includes(name)))
  const items = (list: unknown, is: (item: unknown) => boolean) => list === undefined || (Array.isArray(list) && list.length <= MAX_DRAWING && everyItem(list, is))
  // One mask a layer: what a second would add goes into the first.
  const clipped = new Set<string>()
  // An iris is cut to its eye white already (§5.3.1), and has no second mask.
  const irises = new Set(layers.filter(isIris).map(layer => layer.name))
  return items(value.switches, (item) => {
    if (!isRecord(item) || !saysOnly(item, SWITCH_FIELDS) || !listed(item.layers) || (item.axis !== 'headYaw' && item.axis !== 'headPitch')) return false
    if (!isTurn(item.past) || !isTurn(item.back) || Math.abs(item.past - item.back) < DRAW_SWITCH_MARGIN - 1e-9) return false
    if ((item.under === undefined) === (item.over === undefined)) return false
    const place = item.under ?? item.over
    return named(place) && !item.layers.includes(place) &&
      (item.seconds === undefined || (typeof item.seconds === 'number' && item.seconds >= 0 && item.seconds <= MAX_SWITCH_SECONDS))
  }) && items(value.clips, (item) => {
    if (!isRecord(item) || !saysOnly(item, CLIP_FIELDS) || !listed(item.layers) || (item.inside === undefined && item.outside === undefined)) return false
    if (!apart(item.inside, item.layers) || !apart(item.outside, item.layers)) return false
    return item.layers.every((name) => {
      if (clipped.has(name) || irises.has(name)) return false
      clipped.add(name)
      return true
    })
  }) && (value.ownFace === undefined || isOwnFace(value.ownFace, layers, value.clips as Anime25DDrawClip[] | undefined))
}

/** A layer drawn inside its eye's white. */
export function isIris(layer: Readonly<Pick<Anime25DPlaybackLayer, 'name' | 'role'>>): boolean {
  return layer.name.startsWith('irides') || layer.role === 'iris-silly' || layer.role === 'lovestruck-heart'
}

function isTurn(value: unknown): value is number {
  return typeof value === 'number' && value >= -1 && value <= 1
}

/** The field version 10 gives a meaning to that a version 9 document may hold undefined, and the name it is carried under in version 10 (§3.4). */
export const DRAWING_FIELD = 'drawing'
export const DRAWING_CARRIED = 'drawing@9'
