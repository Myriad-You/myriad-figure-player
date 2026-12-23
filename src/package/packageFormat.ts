import type { Anime25DCredit, Anime25DPlayback, Anime25DPlaybackDocument, Anime25DPlaybackV7, Anime25DPlaybackV8 } from './types'
import { poseCorrectionsFromV7, poseCorrectionsToV7 } from '../head/poseCorrections'
import {
  ANIME25D_PLAYBACK_CREDITS_VERSION,
  ANIME25D_PLAYBACK_CURRENT_KIND,
  ANIME25D_PLAYBACK_CURRENT_VERSION,
  ANIME25D_PLAYBACK_DRAWING_VERSION,
  ANIME25D_PLAYBACK_KIND,
  ANIME25D_PLAYBACK_VERSION,
  ANIME25D_PROJECT_NAME,
} from './credit'
import { DRAWING_CARRIED, DRAWING_FIELD } from './drawing'
import { FigureError } from './errors'
import { PIECES_CARRIED_SUFFIX, PIECES_LAYER_FIELDS, PIECES_PLAYBACK_FIELDS } from './pieces'

// A package's versions (docs/format.md) and the one form the runtime holds every package in, the current version's.
// Which version a package is of is its `version` field alone. Converting renames, keeping every field and its value;
// what cannot be kept fails the conversion instead of being dropped.

/** The versions this player reads, oldest first. */
export const ANIME25D_PLAYBACK_VERSIONS_READ = [ANIME25D_PLAYBACK_VERSION, ANIME25D_PLAYBACK_CREDITS_VERSION, ANIME25D_PLAYBACK_CURRENT_VERSION, ANIME25D_PLAYBACK_DRAWING_VERSION] as const

export type Anime25DPlaybackVersion = typeof ANIME25D_PLAYBACK_VERSIONS_READ[number]

/** The identity fields of version 7 and of the current version. */
const V7_IDENTITY = ['kind', 'version', 'engine', 'engineUrl', 'license', 'copyright'] as const
const CURRENT_IDENTITY = ['kind', 'version', 'credits'] as const

/**
 * Where the current form keeps a version 7 package's own `credits` field, which version 7 does not define: carried
 * under a name no version defines, and written back as `credits` in version 7.
 */
export const V7_CREDITS_CARRIED = 'credits@7'

/**
 * A package as the runtime holds it, whichever version it was written in: one of the current version is itself, as is
 * one of version 10, whose `drawing` the current version has no room for; one of
 * an older version is a copy with its identity (and, from version 7, its pose-correction axes) renamed, every other
 * field in its place, and the fields version 9 defines that it held undefined carried under other names (§3.4).
 * Converts only; whether the package holds, isAnime25DPlayback says. Throws a FigureError: `anime25dPlaybackVersion` for
 * a version this player does not read, `anime25dPlaybackInvalid` where an older package is not shaped as its conversion
 * needs, `anime25dPlaybackUnconvertible` where a name it would carry a field under is taken.
 */
export function readAnime25DPlayback(document: Anime25DPlaybackDocument): Anime25DPlayback {
  if (!isRecord(document)) throw invalid('package')
  const { version } = document
  if (version === ANIME25D_PLAYBACK_CURRENT_VERSION || version === ANIME25D_PLAYBACK_DRAWING_VERSION) return document as unknown as Anime25DPlayback
  if (version === ANIME25D_PLAYBACK_CREDITS_VERSION) {
    return convert(document, {
      replaced: { version: ANIME25D_PLAYBACK_CURRENT_VERSION },
      dropped: [],
      carried: {},
      pieces: 'carry',
    }) as unknown as Anime25DPlayback
  }
  if (version !== ANIME25D_PLAYBACK_VERSION) throw unreadable(version)
  const { engine, engineUrl, license, copyright } = document
  if (typeof engine !== 'string') throw invalid('engine')
  const texts = { url: engineUrl, license, copyright }
  for (const [field, text] of Object.entries(texts)) {
    if (text !== undefined && typeof text !== 'string') throw invalid(field === 'url' ? 'engineUrl' : field)
  }
  if (Object.hasOwn(document, V7_CREDITS_CARRIED)) throw unconvertible(ANIME25D_PLAYBACK_CURRENT_VERSION, V7_CREDITS_CARRIED)
  const credit: Anime25DCredit = { name: engine, ...defined(texts as Record<string, string | undefined>) }
  return convert(document, {
    identity: { kind: ANIME25D_PLAYBACK_CURRENT_KIND, version: ANIME25D_PLAYBACK_CURRENT_VERSION, credits: [credit] },
    dropped: V7_IDENTITY,
    carried: { credits: V7_CREDITS_CARRIED },
    corrections: corrections => poseCorrectionsFromV7(corrections as never),
    pieces: 'carry',
  }) as unknown as Anime25DPlayback
}

/**
 * A package written in `version`, every field in its place. Only version 10 holds a `drawing`: a package with one cannot
 * be written in another. Versions 7 and 8 hold no pieces: a package with any (the
 * playback's `pieces`, a layer's `piece`, `pieces` or `pieceRegions`, a part profile a person changed) cannot be
 * written in them. Version 7 names its one credit, the reference project, as `engine` with that credit's url, licence
 * and copyright: a package whose credits are not exactly that one cannot be written in version 7, nor one carrying a
 * field version 7 gives another meaning. Throws a FigureError (`anime25dPlaybackUnconvertible`,
 * `anime25dPlaybackInvalid`, `anime25dPlaybackVersion`) rather than lose a value.
 */
export function writeAnime25DPlayback(playback: Anime25DPlayback, version: typeof ANIME25D_PLAYBACK_VERSION): Anime25DPlaybackV7
export function writeAnime25DPlayback(playback: Anime25DPlayback, version: typeof ANIME25D_PLAYBACK_CREDITS_VERSION): Anime25DPlaybackV8
export function writeAnime25DPlayback(playback: Anime25DPlayback, version: typeof ANIME25D_PLAYBACK_CURRENT_VERSION | typeof ANIME25D_PLAYBACK_DRAWING_VERSION): Anime25DPlayback
export function writeAnime25DPlayback(playback: Anime25DPlayback, version: Anime25DPlaybackVersion): Anime25DPlaybackDocument
export function writeAnime25DPlayback(playback: Anime25DPlayback, version: Anime25DPlaybackVersion): Anime25DPlaybackDocument {
  if (isRecord(playback) && playback.version === ANIME25D_PLAYBACK_DRAWING_VERSION) {
    return version === ANIME25D_PLAYBACK_DRAWING_VERSION ? playback : writeAnime25DPlayback(withoutDrawing(playback, version), version)
  }
  if (version === ANIME25D_PLAYBACK_CURRENT_VERSION) return playback
  if (version === ANIME25D_PLAYBACK_DRAWING_VERSION) return withDrawing(playback)
  if (version !== ANIME25D_PLAYBACK_VERSION && version !== ANIME25D_PLAYBACK_CREDITS_VERSION) throw unreadable(version)
  if (!isRecord(playback)) throw invalid('package')
  refusePieces(playback, version)
  if (version === ANIME25D_PLAYBACK_CREDITS_VERSION) {
    return convert(playback, {
      replaced: { version: ANIME25D_PLAYBACK_CREDITS_VERSION },
      dropped: [],
      carried: {},
      pieces: version,
    }) as unknown as Anime25DPlaybackV8
  }
  const credits: unknown = playback.credits
  const credit = Array.isArray(credits) && credits.length === 1 && isRecord(credits[0]) ? credits[0] : null
  if (credit?.name !== ANIME25D_PROJECT_NAME) throw unconvertible(ANIME25D_PLAYBACK_VERSION, 'credits')
  for (const field of Object.keys(credit)) {
    if (!['name', 'url', 'license', 'copyright'].includes(field)) throw unconvertible(ANIME25D_PLAYBACK_VERSION, `credits.0.${field}`)
  }
  for (const field of V7_IDENTITY) {
    if (!(CURRENT_IDENTITY as readonly string[]).includes(field) && Object.hasOwn(playback, field)) throw unconvertible(ANIME25D_PLAYBACK_VERSION, field)
  }
  return convert(playback, {
    identity: {
      kind: ANIME25D_PLAYBACK_KIND,
      version: ANIME25D_PLAYBACK_VERSION,
      engine: ANIME25D_PROJECT_NAME,
      ...defined({ engineUrl: credit.url, license: credit.license, copyright: credit.copyright } as Record<string, string | undefined>),
    },
    dropped: CURRENT_IDENTITY,
    carried: { [V7_CREDITS_CARRIED]: 'credits' },
    corrections: corrections => poseCorrectionsToV7(corrections as never),
    pieces: version,
  }) as unknown as Anime25DPlaybackV7
}

/** A version 9 package as version 10: a field it holds undefined under the name version 10 defines is carried (§3.4). */
function withDrawing(playback: Anime25DPlayback): Anime25DPlayback {
  if (!isRecord(playback)) throw invalid('package')
  if (playback[DRAWING_CARRIED] !== undefined) throw unconvertible(ANIME25D_PLAYBACK_DRAWING_VERSION, DRAWING_CARRIED)
  return renamed(playback, ANIME25D_PLAYBACK_DRAWING_VERSION, DRAWING_FIELD, DRAWING_CARRIED)
}

/** A version 10 package as version 9, to be written as `version`: only one that says nothing of its drawing can be. */
function withoutDrawing(playback: Anime25DPlayback, version: Anime25DPlaybackVersion): Anime25DPlayback {
  if (playback.drawing !== undefined) throw unconvertible(version, DRAWING_FIELD)
  return renamed(playback, ANIME25D_PLAYBACK_CURRENT_VERSION, DRAWING_CARRIED, DRAWING_FIELD)
}

/** `playback` with another `version` and one field under another name, each in its place. */
function renamed(playback: object, version: number, from: string, to: string): Anime25DPlayback {
  return Object.fromEntries(Object.entries(playback).flatMap(([key, value]): Array<[string, unknown]> => {
    if (key === 'version') return [[key, version]]
    // A field left undefined is none (§2.6).
    if (key === from || key === to) return key === from && value !== undefined ? [[to, value]] : []
    return [[key, value]]
  })) as unknown as Anime25DPlayback
}

interface Conversion {
  /** The identity written, where the source's `kind` was (first, if it has none); absent, `kind` is kept. */
  identity?: Record<string, unknown>
  /** Fields given another value, each in its place. */
  replaced?: Readonly<Record<string, unknown>>
  /** The source's identity fields, replaced by `identity`. */
  dropped: readonly string[]
  /** Fields moved to another name, in place. */
  carried: Readonly<Record<string, string>>
  /** The pose corrections renamed; absent, they are kept as they are. */
  corrections?: (corrections: unknown[]) => unknown
  /**
   * The fields version 9 defines: `carry` them, read from an older version, under their carried names; or write them
   * back in the older version given, failing where the package holds them as version 9 means them.
   */
  pieces: 'carry' | number
}

/** `from` converted as `conversion` says: every other field is the same value, in the same place. */
function convert(from: Record<string, unknown>, conversion: Conversion): Record<string, unknown> {
  const { identity, replaced = {}, dropped, carried, corrections, pieces } = conversion
  const entries = Object.entries(from).flatMap(([key, value]): Array<[string, unknown]> => {
    if (key === 'kind' && identity) return Object.entries(identity)
    if (Object.hasOwn(replaced, key)) return [[key, replaced[key]]]
    if (dropped.includes(key)) return []
    if (Object.hasOwn(carried, key)) return [[carried[key]!, value]]
    if (key === 'layers' && Array.isArray(value)) {
      return [[key, value.map((layer: unknown, index) => isRecord(layer)
        ? Object.fromEntries(renamePieces(layer, PIECES_LAYER_FIELDS, pieces, `layers.${index}.`))
        : layer)]]
    }
    if (key !== 'shellProfile' || !corrections) return [[key, value]]
    if (!isRecord(value)) throw invalid('shellProfile')
    return [[key, Object.fromEntries(Object.entries(value).map(([field, inner]) =>
      [field, field === 'poseCorrections' ? corrections(checkedCorrections(inner)) : inner]))]]
  })
  const renamed = renamePieces(Object.fromEntries(entries), PIECES_PLAYBACK_FIELDS, pieces, '')
  return Object.fromEntries(!identity || Object.hasOwn(from, 'kind') ? renamed : [...Object.entries(identity), ...renamed])
}

/**
 * `record`'s entries, in place, with the fields version 9 defines carried (`carry`) or written back (a version before
 * 9). `path` is the record's place in the package, for the error naming the field.
 */
function renamePieces(record: Record<string, unknown>, fields: readonly string[], pieces: 'carry' | number, path: string): Array<[string, unknown]> {
  const carriedName = (field: string) => field + PIECES_CARRIED_SUFFIX
  for (const field of fields) {
    if (pieces === 'carry' && record[carriedName(field)] !== undefined) throw unconvertible(ANIME25D_PLAYBACK_CURRENT_VERSION, path + carriedName(field))
    if (pieces !== 'carry' && record[field] !== undefined) throw unconvertible(pieces, path + field)
  }
  // A field left undefined is none (§2.6): dropped, so that renaming never puts it in place of one that has a value.
  const named = (key: string) => fields.includes(key) || fields.some(field => carriedName(field) === key)
  return Object.entries(record).filter(([key, value]) => value !== undefined || !named(key)).map(([key, value]) => {
    if (pieces === 'carry') return [fields.includes(key) ? carriedName(key) : key, value]
    const own = fields.find(field => carriedName(field) === key)
    return [own ?? key, value]
  })
}

/** Pose corrections shaped as renaming their axes needs: a list of records, each with a record `at`. */
function checkedCorrections(value: unknown): unknown[] {
  if (!Array.isArray(value)) throw invalid('shellProfile.poseCorrections')
  value.forEach((correction, index) => {
    if (!isRecord(correction) || !isRecord(correction.at)) throw invalid(`shellProfile.poseCorrections.${index}.at`)
  })
  return value
}

function unreadable(version: unknown): FigureError {
  return new FigureError('anime25dPlaybackVersion', { version: String(version), read: ANIME25D_PLAYBACK_VERSIONS_READ.join(', ') })
}

function invalid(field: string): FigureError {
  return new FigureError('anime25dPlaybackInvalid', { field })
}

function unconvertible(version: number, field: string): FigureError {
  return new FigureError('anime25dPlaybackUnconvertible', { version, field })
}

/**
 * Fails where `playback` holds pieces as version 9 means them (§5.14), which `version` (7 or 8) has no room for: the
 * table, a layer's piece fields, a part profile a person changed. Checked before anything else of the conversion.
 */
function refusePieces(playback: Record<string, unknown>, version: number): void {
  const profile: unknown = playback.partProfile
  if (isRecord(profile) && profile.source === 'human') throw unconvertible(version, 'partProfile.source')
  renamePieces(playback, PIECES_PLAYBACK_FIELDS, version, '')
  const { layers } = playback
  if (Array.isArray(layers)) layers.forEach((layer: unknown, index) => { if (isRecord(layer)) renamePieces(layer, PIECES_LAYER_FIELDS, version, `layers.${index}.`) })
}

/** The fields that have a value. */
function defined(fields: Record<string, string | undefined>): Record<string, string> {
  return Object.fromEntries(Object.entries(fields).filter(([, value]) => value !== undefined)) as Record<string, string>
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value)
}
