import type { Anime25DPlayback, Anime25DPlaybackLayer } from '../package/types'
import { packageLayerOf } from '../edit/editPreview'
import { isAnime25DRigidAttachment, resolveAnime25DLayerSemantics } from '../package/anime25dLayerSemantics'
import { layerMount } from './layerMount'

// How the player plays a figure split into pieces (docs/format.md §5.14.5), apart from what it reads of one
// (pieces.ts), which validation needs and this does not.

/** The roles whose layers are worn as one surface (§5.14.5): what lies on it takes no key or host of a piece's own. */
const SURFACE_ROLES: ReadonlySet<string> = new Set(['topwear', 'bottomwear'])

/** Layers of a piece that follows its own key (§5.14.5), and the piece's id, the key's name. */
const OWN_KEYS = new WeakMap<object, string>()

/** The key a layer takes as its piece's own, where its piece follows its own key (playPieces); else undefined. */
export function ownPieceKey(layer: object): string | undefined {
  return OWN_KEYS.get(layer) ?? OWN_KEYS.get(packageLayerOf(layer as Anime25DPlaybackLayer))
}

/**
 * A package's layers as the player plays their pieces (§5.14.5). A layer of a piece that follows its host, and is a
 * layer §5.3.7 reads a `mount` on, is played as one whose `mount` is the host: a copy of it is, in a copy of the
 * playback, which is left as it is. A layer of a piece that follows its own key is marked to take it (ownPieceKey). A
 * layer with a `mount` of its own, and a layer of the worn surface, takes neither. Without a table, the playback.
 */
export function playPieces(playback: Anime25DPlayback): Anime25DPlayback {
  const table = playback.pieces?.pieces
  if (!table?.length) return playback
  const byId = new Map(table.map(piece => [piece.id, piece]))
  let copied = false
  const layers = playback.layers.map((raw) => {
    // Resolve role/group first so unknown roles and mismatched groups match before checking surface/rigid rules, and
    // so subsequent resolveAnime25DLayerSemantics calls keep this exact layer reference for OWN_KEYS.
    const layer = resolveAnime25DLayerSemantics(raw)
    if (layer !== raw) copied = true
    const piece = byId.get(layer.piece ?? layer.role)
    if (!piece || SURFACE_ROLES.has(layer.role) || layerMount(layer)) return layer
    if (piece.follow === 'host' && piece.host && isAnime25DRigidAttachment(layer)) {
      copied = true
      return { ...layer, mount: piece.host }
    }
    if (piece.follow === 'own') OWN_KEYS.set(layer, piece.id)
    return layer
  })
  return copied ? { ...playback, layers } : playback
}

/** Whether a layer is a piece already (§5.14.5, not cut again): its `piece` names more than a class. */
export function isSplitPiece(layer: Readonly<Pick<Anime25DPlaybackLayer, 'piece'>>): boolean {
  return typeof layer.piece === 'string' && layer.piece.includes(':')
}
