import type { Anime25DPiece, Anime25DPieceTable, Anime25DPlaybackLayer } from './types'
import { everyItem } from './manifest/lists'
import {
  isAbsent,
  isAtlasRect,
  isCoordinate,
  isNumbers,
  isOneOf,
  isRecord,
  isShare,
  isText,
  MAX_ATLAS_CUTS,
  MAX_NAME,
  MAX_TAG,
  PART_MOTIONS,
} from './playbackValidation'

// A figure split into pieces (docs/format.md §5.14), from version 9 on: which piece each layer is of, and the
// playback's table of its pieces. What a version 9 package holds of them is checked here; the rest of it as any
// version's.

/** The classes a piece id begins with (docs/format.md §5.14.1): the roles of what is worn or held, and the skin. */
export const PIECE_CLASSES = [
  'headwear', 'eyewear', 'earwear', 'neckwear', 'topwear', 'bottomwear', 'handwear', 'legwear', 'footwear', 'objects', 'skin',
] as const

export type Anime25DPieceClass = typeof PIECE_CLASSES[number]

/** The parts of the body a piece may be worn on, as a layer's `mount` names them (§5.3.7). */
export const PIECE_BODY_HOSTS = [
  'front-hair', 'back-hair', 'face', 'ears@l', 'ears@r', 'neck', 'torso', 'waist',
  'handwear@l', 'handwear@r', 'legwear@l', 'legwear@r', 'footwear@l', 'footwear@r',
] as const

/** The fields of a piece a person may have set by hand, which finding the pieces again keeps. */
export const PIECE_HUMAN_FIELDS = ['label', 'kind', 'host', 'over', 'hiddenComplete', 'follow', 'motion', 'accents'] as const

/** The most pieces a table lists, and the most items in each of a piece's or a layer's lists: the most layers. */
export const MAX_PIECES = 128
/** The first playback version whose layers may name a piece and that carries a piece table (edit/src/lib.rs `PIECES_VERSION`). */
export const PIECES_VERSION = 9
const MAX_LABEL = 64
const MAX_SLUG = 32
const SLUG = /^[a-z0-9]+(?:-[a-z0-9]+)*$/
/** A slug's last segment may not be one the player's role resolution strips as a suffix (§5.3.1), nor all digits. */
const STRIPPED = new Set(['l', 'r', 'left', 'right', 'top', 'bottom', 'lining', 'copy'])
const CLASSES: ReadonlySet<string> = new Set(PIECE_CLASSES)
const BODY_HOSTS: ReadonlySet<string> = new Set(PIECE_BODY_HOSTS)
const HUMAN_FIELDS: ReadonlySet<string> = new Set(PIECE_HUMAN_FIELDS)
const KINDS: Readonly<Record<Anime25DPiece['kind'], true>> = { garment: true, accessory: true, body: true }
const FOLLOWS: Readonly<Record<NonNullable<Anime25DPiece['follow']>, true>> = { own: true, host: true, family: true }
const SOURCES: Readonly<Record<Anime25DPiece['source'], true>> = { 'ai-vision': true, human: true, none: true }

/**
 * A piece id's class: `<class>`, or `<class>:<slug>` then `@l` or `@r` for one of a pair (§5.14.1); null for a string
 * that is not a piece id.
 */
export function pieceClass(id: unknown): Anime25DPieceClass | null {
  if (typeof id !== 'string') return null
  const colon = id.indexOf(':')
  const head = colon < 0 ? id : id.slice(0, colon)
  if (!CLASSES.has(head)) return null
  if (colon < 0) return head as Anime25DPieceClass
  const rest = id.slice(colon + 1)
  const slug = rest.endsWith('@l') || rest.endsWith('@r') ? rest.slice(0, -2) : rest
  if (slug.length > MAX_SLUG || !SLUG.test(slug)) return null
  const last = slug.slice(slug.lastIndexOf('-') + 1)
  return /^\d+$/.test(last) || STRIPPED.has(last) ? null : head as Anime25DPieceClass
}

/** The side of the picture a piece id names (§2.2): `@l` is `L`, `@r` is `R`. */
export function pieceSide(id: string): 'L' | 'R' | null {
  return id.endsWith('@l') ? 'L' : id.endsWith('@r') ? 'R' : null
}

function isPieceId(value: unknown): value is string {
  return pieceClass(value) !== null
}

function isPieceIds(value: unknown): value is string[] {
  return Array.isArray(value) && value.length <= MAX_PIECES && everyItem(value, isPieceId)
}

/**
 * A version 9 package's pieces as it holds them: the table, and each layer's piece fields, with the atlas cut out no
 * more than §5.12 lets it be once the masks are counted with the layers' own cuts.
 */
export function isPieceContent(table: unknown, layers: readonly Anime25DPlaybackLayer[]): boolean {
  if (table !== undefined && !isPieceTable(table)) return false
  if (!everyItem(layers, isLayerPieces)) return false
  let cut = 0
  for (const layer of layers) {
    cut += layer.atlas.w * layer.atlas.h
    for (const region of layer.pieceRegions ?? []) cut += region.mask.w * region.mask.h
  }
  for (const piece of (table as Anime25DPieceTable | undefined)?.pieces ?? []) {
    for (const accent of piece.accents ?? []) cut += accent.mask.w * accent.mask.h
  }
  return cut <= MAX_ATLAS_CUTS
}

function isPieceTable(value: unknown): value is Anime25DPieceTable {
  if (!isRecord(value) || value.version !== 1 || !Array.isArray(value.pieces) || value.pieces.length > MAX_PIECES) return false
  const ids = new Set<unknown>()
  return everyItem(value.pieces, piece => {
    if (!isPiece(piece) || ids.has(piece.id)) return false
    ids.add(piece.id)
    return true
  })
}

function isPiece(value: unknown): value is Anime25DPiece {
  if (!isRecord(value)) return false
  const { id } = value
  const kind = pieceClass(id)
  return kind !== null &&
    isText(value.label, MAX_LABEL) &&
    isOneOf(KINDS, value.kind) && (value.kind === 'body') === (kind === 'skin') &&
    (isAbsent(value.side) ? pieceSide(id as string) === null : value.side === pieceSide(id as string)) &&
    (isAbsent(value.host) || (typeof value.host === 'string' && (BODY_HOSTS.has(value.host) || isPieceId(value.host)) && value.host !== id)) &&
    (value.over === undefined || (isPieceIds(value.over) && !value.over.includes(id as string))) &&
    (value.hiddenComplete === undefined || typeof value.hiddenComplete === 'boolean') &&
    (value.follow === undefined || isOneOf(FOLLOWS, value.follow)) &&
    (isAbsent(value.motion) || isPieceMotion(value.motion)) &&
    isOneOf(SOURCES, value.source) &&
    (value.humanFields === undefined || isHumanFields(value.humanFields)) &&
    (value.mergedFrom === undefined || isPieceIds(value.mergedFrom)) &&
    (value.accents === undefined || (Array.isArray(value.accents) && value.accents.length <= MAX_PIECES && everyItem(value.accents, isAccent)))
}

/** How a piece moves on its own: a part of the part profile (§5.10) but for its name, layer, box and `separate`. */
function isPieceMotion(value: unknown): boolean {
  return isRecord(value) &&
    isOneOf(PART_MOTIONS, value.motion) &&
    isNumbers(value.anchor, 2, isCoordinate) &&
    isText(value.bone, MAX_TAG) &&
    isText(value.material, MAX_TAG) &&
    isShare(value.stiffness) &&
    isShare(value.weight)
}

function isHumanFields(value: unknown): boolean {
  return Array.isArray(value) && value.length <= HUMAN_FIELDS.size && new Set(value).size === value.length &&
    everyItem(value, field => typeof field === 'string' && HUMAN_FIELDS.has(field))
}

function isAccent(value: unknown): boolean {
  return isRecord(value) && isText(value.label, MAX_LABEL) && isText(value.layer, MAX_NAME) && isAtlasRect(value.mask)
}

/** A layer's piece, the pieces it holds part of, and where each of those is in it. */
function isLayerPieces(value: unknown): boolean {
  const layer = value as Record<string, unknown>
  if (layer.piece !== undefined && !isPieceId(layer.piece)) return false
  if (layer.pieces !== undefined && !isPieceIds(layer.pieces)) return false
  if (layer.pieceRegions === undefined) return true
  const held = (layer.pieces ?? []) as string[]
  return Array.isArray(layer.pieceRegions) && layer.pieceRegions.length <= MAX_PIECES && everyItem(layer.pieceRegions, region =>
    isRecord(region) && isPieceId(region.piece) && held.includes(region.piece) && isAtlasRect(region.mask))
}

/**
 * The fields version 9 gives a meaning to that a version 7 or 8 document may hold undefined (§2.5): the playback's
 * `pieces`, and on each layer `piece`, `pieces` and `pieceRegions`. Read into version 9 they are carried under these
 * names with `@8` added, and written back to 7 or 8 under their own (§3.4).
 */
export const PIECES_PLAYBACK_FIELDS = ['pieces'] as const
export const PIECES_LAYER_FIELDS = ['piece', 'pieces', 'pieceRegions'] as const
export const PIECES_CARRIED_SUFFIX = '@8'
