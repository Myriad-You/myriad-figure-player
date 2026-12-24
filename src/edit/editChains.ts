import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { GivenChains } from '../clothes/givenChains'
import type { AddedLayerContext } from './editAddition'
import { bindHang } from '../bind/layerGpuAssembly'
import { areChains, chainCells, isGarmentPiece, takesChains, withChains } from '../clothes/givenChains'
import { bridgeWeights } from '../clothes/layerAttachment'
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

/**
 * Gives the live `layers` the chains a preview names for them and takes back those it no longer does, each on its own
 * from where it is carried; true when any changed. A layer that takes none (a hat's face, hair) is left as it is.
 */
export function placeChains(chained: ChainedLayers, layers: readonly Anime25DGpuLayer[], chains: PreviewedChains, context: AddedLayerContext): boolean {
  if (chained.size === 0 && Object.keys(chains).length === 0) return false
  let changed = false
  for (const layer of chained.keys()) { if (!layers.includes(layer)) chained.delete(layer)
}
  for (const layer of layers) {
    // (As it was read of its package when it was bound.)
    const name = layer.packageName ?? packageLayerOf(layer.source).name
    const wanted = Object.hasOwn(chains, name) && takesChains(layer.source) ? chains[name]! : undefined
    const had = chained.get(layer)
    const text = JSON.stringify(wanted)
    if (had?.chains === text) continue
    if (had) {
      takeBack(layer, had.kept, context)
      chained.delete(layer)
    }
    if (wanted !== undefined) {
      const { rest, atlasUvs, indices, deformed, piecePhysics, earwearPhysics, hangBend, pinnedTurn, attachmentTurn, neckwearBridge } = layer
      chained.set(layer, { chains: text, kept: { rest, atlasUvs, indices, deformed, piecePhysics, earwearPhysics, hangBend, pinnedTurn, attachmentTurn, neckwearBridge } })
      giveChains(layer, wanted, context)
    }
    changed = true
  }
  return changed
}

/** As the layer would be bound with the chains in its package, but on the host it has. */
function giveChains(layer: Anime25DGpuLayer, chains: GivenChains | null, context: AddedLayerContext): void {
  const { source } = layer
  const packaged = packageLayerOf(source)
  const playback = { ...context.playback, partProfile: withChains(context.playback.partProfile, packaged, chains) }
  if (chains && !isGarmentPiece(source)) meshFiner(layer, context)
  const label = playback.pieces?.pieces.find(piece => piece.id === source.piece)?.label
  layer.piecePhysics = piecePhysicsFor(source, playback.partProfile, label, layer.rest, layer.indices, playback.anchors.face, packaged.name) ?? undefined
  // (A garment's own vertices are deformed anew each frame; one worn, laid as it rests until its next.)
  layer.deformed = layer.rest.slice()
  if (!isGarmentPiece(source)) {
    layer.hangBend = layer.pinnedTurn = null
    bindHang(layer, playback, read => context.atlas ? readLayerPixels(context.atlas, read) : null)
  }
  drawAnew(layer)
}

function takeBack(layer: Anime25DGpuLayer, kept: Kept, context: AddedLayerContext): void {
  const remeshed = layer.rest !== kept.rest
  Object.assign(layer, kept)
  // Its keys are laid anew: they are as the head was turned before.
  if (layer.attachmentTurn) layer.attachmentTurn.amount = Number.NaN
  if (layer.pinnedTurn) layer.pinnedTurn.turn.amount = Number.NaN
  if (remeshed) uploadMesh(layer, context)
  drawAnew(layer)
}

function drawAnew(layer: Anime25DGpuLayer): void {
  layer.uploaded = undefined
  layer.geometryDirty = true
  layer.deformationPlan.initialized = false
}

/**
 * A worn layer's mesh fine enough to bend by chains (chainCells), as it would be bound with them in its package. One
 * that stands with its limb is (standOnLimb), and one that something else is worn on keeps the mesh that rides.
 */
function meshFiner(layer: Anime25DGpuLayer, context: AddedLayerContext): void {
  if (layer.localDynamic || layer.attachmentDependents?.length || layer.followedByArms) return
  const { source } = layer
  const { playback } = context
  const finer = buildAnime25DLayerBinding({
    source,
    canvasWidth: playback.pixelCanvas.width,
    face: playback.anchors.face,
    layerZ: source.z ?? 0,
    leastCells: chainCells(packageLayerOf(source)),
  })
  if (finer.rest.length <= layer.rest.length) return
  layer.rest = finer.rest
  layer.atlasUvs = finer.atlasUvs
  layer.indices = finer.indices
  if (layer.neckwearBridge) layer.neckwearBridge = { ...layer.neckwearBridge, weights: bridgeWeights(source, playback.anchors, finer.rest) }
  uploadMesh(layer, context)
}

function uploadMesh(layer: Anime25DGpuLayer, { gl, program }: AddedLayerContext): void {
  const mesh = createIndexedDeformableMesh(gl, program, layer.rest, layer.atlasUvs, layer.indices)
  disposeIndexedDeformableMesh(gl, { vao: layer.vao, positionBuffer: layer.vertexBuffer, uvBuffer: layer.uvBuffer, indexBuffer: layer.indexBuffer })
  layer.vao = mesh.vao
  layer.vertexBuffer = mesh.positionBuffer
  layer.uvBuffer = mesh.uvBuffer
  layer.indexBuffer = mesh.indexBuffer
  layer.indexCount = layer.indices.length
}
