import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { GivenChains } from '../clothes/givenChains'
import type { IndexedDeformableMesh } from '../render/webglRuntime'
import type { AddedLayerContext } from './editAddition'
import { bindHang } from '../bind/layerGpuAssembly'
import { areChains, chainCells, isGarmentPiece, takesChains, withChains } from '../clothes/givenChains'
import { bridgeWeights, rideAnew } from '../clothes/layerAttachment'
import { piecePhysicsFor } from '../clothes/piecePhysics'
import { buildAnime25DLayerBinding } from '../mesh/layerBinding'
import { createIndexedDeformableMesh, disposeIndexedDeformableMesh, readLayerPixels } from '../render/webglRuntime'
import { packageLayerOf } from './editPreview'

/** What an editor previews of the chains its parts swing by (`Anime25DEditPreview.chains`). */
export type PreviewedChains = Readonly<Record<string, GivenChains | null>>

/** What a layer had of its own before a preview gave it chains. */
type Kept = Pick<Anime25DGpuLayer, 'rest' | 'atlasUvs' | 'indices' | 'deformed' | 'piecePhysics' | 'earwearPhysics' | 'hangBend' | 'pinnedTurn' | 'attachmentTurn' | 'neckwearBridge'>

/** The live layers whose chains are a preview's: which (as text), and what each had before. */
export type ChainedLayers = Map<Anime25DGpuLayer, { chains: string, kept: Kept }>

/** Throws for chains a part cannot have (docs/format.md §5.10). */
export function checkPreviewedChains(chains: PreviewedChains): void {
  if (!Object.values(chains).every(given => given === null || areChains(given))) throw new Error('Invalid edit chains')
}

/** One layer whose chains are another now, and the mesh it is to have for them. */
interface Change { layer: Anime25DGpuLayer, chains: GivenChains | null | undefined, text: string, kept: Kept, mesh: LayerMesh, made: IndexedDeformableMesh | null }
type LayerMesh = Pick<Anime25DGpuLayer, 'rest' | 'atlasUvs' | 'indices'>

/**
 * Gives the live `layers` the chains a preview names for them and takes back those it no longer does, each on its own
 * from where it is carried; true when any changed. A layer that takes none (a hat's face, hair) is left as it is.
 * Throws with every layer as it was when a mesh cannot be made (a lost context).
 */
export function placeChains(chained: ChainedLayers, layers: readonly Anime25DGpuLayer[], chains: PreviewedChains, context: AddedLayerContext): boolean {
  if (chained.size === 0 && Object.keys(chains).length === 0) return false
  for (const layer of chained.keys()) {
    if (!layers.includes(layer)) chained.delete(layer)
  }
  const changes: Change[] = []
  try {
    for (const layer of layers) {
      // (As it was read of its package when it was bound.)
      const name = layer.packageName ?? packageLayerOf(layer.source).name
      const wanted = Object.hasOwn(chains, name) && takesChains(layer.source) ? chains[name]! : undefined
      const had = chained.get(layer)
      const text = JSON.stringify(wanted)
      if (had?.chains === text) continue
      const kept = had?.kept ?? keptOf(layer)
      const mesh = wanted ? finerMesh(layer, kept, context) : kept
      const change: Change = { layer, chains: wanted, text, kept, mesh, made: null }
      changes.push(change)
      if (mesh.rest !== layer.rest) change.made = createIndexedDeformableMesh(context.gl, context.program, mesh.rest, mesh.atlasUvs, mesh.indices)
    }
  }
  catch (error) {
    for (const { made } of changes) {
      if (made) disposeIndexedDeformableMesh(context.gl, made)
    }
    throw error
  }
  for (const change of changes) {
    apply(change, context)
    if (change.chains === undefined) chained.delete(change.layer)
    else chained.set(change.layer, { chains: change.text, kept: change.kept })
  }
  return changes.length > 0
}

function keptOf({ rest, atlasUvs, indices, deformed, piecePhysics, earwearPhysics, hangBend, pinnedTurn, attachmentTurn, neckwearBridge }: Anime25DGpuLayer): Kept {
  return { rest, atlasUvs, indices, deformed, piecePhysics, earwearPhysics, hangBend, pinnedTurn, attachmentTurn, neckwearBridge }
}

/** The layer as it was before any preview, then as it would be bound with the chains in its package, but on the host it has. */
function apply({ layer, chains, kept, mesh: { rest, atlasUvs, indices }, made }: Change, context: AddedLayerContext): void {
  const before = { rest: layer.rest, deformed: layer.deformed }
  Object.assign(layer, kept, { rest, atlasUvs, indices })
  if (chains !== undefined) {
    const { source } = layer
    const packaged = packageLayerOf(source)
    const playback = { ...context.playback, partProfile: withChains(context.playback.partProfile, packaged, chains) }
    if (layer.neckwearBridge && rest !== kept.rest) layer.neckwearBridge = { ...layer.neckwearBridge, weights: bridgeWeights(source, playback.anchors, rest) }
    const label = playback.pieces?.pieces.find(piece => piece.id === source.piece)?.label
    layer.piecePhysics = piecePhysicsFor(source, playback.partProfile, label, rest, indices, playback.anchors.face, packaged.name) ?? undefined
    if (!isGarmentPiece(source)) {
      layer.hangBend = layer.pinnedTurn = null
      bindHang(layer, playback, read => context.atlas ? readLayerPixels(context.atlas, read) : null)
    }
    // Vertices of its own: those it had, which what is worn on it reads, where they are of this mesh.
    layer.deformed = rest === kept.rest && kept.deformed !== kept.rest ? kept.deformed : rest.slice()
  }
  // (A garment's own vertices are deformed anew each frame; one worn, laid as it rests until its next.)
  if (layer.deformed !== rest) layer.deformed.set(rest)
  // Its keys are laid anew: they are as the head was turned before.
  if (layer.attachmentTurn) layer.attachmentTurn.amount = Number.NaN
  if (layer.pinnedTurn) layer.pinnedTurn.turn.amount = Number.NaN
  if (made) {
    disposeIndexedDeformableMesh(context.gl, { vao: layer.vao, positionBuffer: layer.vertexBuffer, uvBuffer: layer.uvBuffer, indexBuffer: layer.indexBuffer })
    layer.vao = made.vao
    layer.vertexBuffer = made.positionBuffer
    layer.uvBuffer = made.uvBuffer
    layer.indexBuffer = made.indexBuffer
    layer.indexCount = indices.length
  }
  if (layer.rest !== before.rest || layer.deformed !== before.deformed) {
    for (const child of layer.attachmentDependents ?? []) rideAnew(child, layer)
  }
  layer.uploaded = undefined
  layer.geometryDirty = true
  layer.deformationPlan.initialized = false
}

/**
 * A worn layer's mesh fine enough to bend by chains (chainCells), as it would be bound with them in its package. One
 * that stands with its limb is (standOnLimb); one a modelled arm follows keeps the mesh the arm reads.
 */
function finerMesh(layer: Anime25DGpuLayer, kept: Kept, { playback }: AddedLayerContext): LayerMesh {
  const { source } = layer
  if (isGarmentPiece(source) || layer.localDynamic || layer.followedByArms) return kept
  // Made for the chains before these.
  if (layer.rest !== kept.rest) return layer
  const finer = buildAnime25DLayerBinding({
    source,
    canvasWidth: playback.pixelCanvas.width,
    face: playback.anchors.face,
    layerZ: source.z ?? 0,
    leastCells: chainCells(packageLayerOf(source)),
  })
  return finer.rest.length > kept.rest.length ? finer : kept
}
