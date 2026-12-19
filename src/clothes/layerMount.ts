import type { Anime25DPlaybackLayer } from '../package/types'
import { isAnime25DRigidAttachment } from '../package/anime25dLayerSemantics'

/**
 * What a layer is worn on and follows (`mount`, docs/format.md §5.3.7): the layers it may ride. A piece added by an
 * editor names its mount instead of taking the turn keys its role shares with whatever else was worn there, which
 * were fitted on other pieces and would pull a new one apart.
 */
export interface Anime25DLayerMount {
  /** As the layer gives it. */
  name: string
  /** The roles of the layers a body part is, in the order a host is looked for among them; null for a piece. */
  roles: readonly string[] | null
  /** Whether `host` is (part of) what the layer is worn on. */
  holds: (host: Readonly<Pick<Anime25DPlaybackLayer, 'name' | 'role' | 'side'>>) => boolean
}

/** The parts of the body a piece is worn on: the roles of the layers that are each, in order, and a side. */
const BODY_MOUNTS: Readonly<Record<string, { roles: readonly string[]; side: 'L' | 'R' | null }>> = {
  'front-hair': { roles: ['front-hair'], side: null },
  'back-hair': { roles: ['back-hair'], side: null },
  'face': { roles: ['face'], side: null },
  'ears@l': { roles: ['ears'], side: 'L' },
  'ears@r': { roles: ['ears'], side: 'R' },
  'neck': { roles: ['neck'], side: null },
  'torso': { roles: ['topwear'], side: null },
  'waist': { roles: ['bottomwear', 'topwear'], side: null },
  'handwear@l': { roles: ['handwear'], side: 'L' },
  'handwear@r': { roles: ['handwear'], side: 'R' },
  'legwear@l': { roles: ['legwear'], side: 'L' },
  'legwear@r': { roles: ['legwear'], side: 'R' },
  'footwear@l': { roles: ['footwear'], side: 'L' },
  'footwear@r': { roles: ['footwear'], side: 'R' },
}

/** The classes a piece id may be of (docs/format.md §5.14.1): what is worn or held, and skin taken out of a garment. */
const PIECE_CLASSES = new Set(['headwear', 'eyewear', 'earwear', 'neckwear', 'topwear', 'bottomwear', 'handwear', 'legwear', 'footwear', 'objects', 'skin'])
const SLUG = /^[a-z0-9]+(?:-[a-z0-9]+)*$/
const STRIPPED_SUFFIX = /(?:^|-)(?:\d+|l|r|left|right|top|bottom|lining|copy)$/

/** A piece id (`<class>:<slug>`, then `@l`/`@r` for one of a pair), or a class alone (docs/format.md §5.14.1). */
export function isPieceId(value: string): boolean {
  const colon = value.indexOf(':')
  if (colon < 0) return PIECE_CLASSES.has(value)
  if (!PIECE_CLASSES.has(value.slice(0, colon))) return false
  const slug = value.slice(colon + 1).replace(/@[lr]$/, '')
  return slug.length <= 32 && SLUG.test(slug) && !STRIPPED_SUFFIX.test(slug)
}

/**
 * The mount a layer follows; null when it names none the player reads, or when the player does not carry the layer
 * rigid on what it is worn on (docs/format.md §5.3.7). Such a layer plays as its role says.
 */
export function layerMount(source: Readonly<{ role: string; fade?: string | null; phys?: string | null; mount?: unknown }>): Anime25DLayerMount | null {
  const name = source.mount
  if (typeof name !== 'string' || !isAnime25DRigidAttachment(source)) return null
  const body = Object.hasOwn(BODY_MOUNTS, name) ? BODY_MOUNTS[name] : undefined
  if (body) {
    return {
      name,
      roles: body.roles,
      holds: host => body.roles.includes(host.role) && (!body.side || !host.side || host.side === body.side),
    }
  }
  if (!isPieceId(name)) return null
  // A piece's layers: named it, or one of its sub-layers; a coarse class's, its role (docs/edit-record.md §2).
  return {
    name,
    roles: null,
    holds: host => host.name === name || host.name.startsWith(`${name}.`) || (!name.includes(':') && host.role === name),
  }
}
