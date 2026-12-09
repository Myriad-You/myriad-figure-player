import type { CollarClipMesh } from './collarRuntime'
import type { Anime25DDriver } from './driver'
import type { Anime25DEditAddition } from './editPreview'
import type { GpuLayerBuildContext } from './layerGpuAssembly'
import type { Anime25DGpuLayer } from './layerGpuBinding'
import type { Anime25DPlayback, Anime25DPlaybackLayer } from './types'
import type { CroppedLayerPixels } from './webglRuntime'
import { resolveAnime25DLayerSemantics } from '../rig/anime25dLayerSemantics'
import { bindBodyTurnKeyform, playbackBodyKeys, standingLegOf } from './bodyTurnKeyforms'
import { packageLayerOf } from './editPreview'
import { figureRestOf } from './figureSkeleton'
import { headTurnFeatures } from './headTurn'
import { bindAnime25DLayerAttachment } from './layerAttachment'
import { buildAnime25DLayerBinding } from './layerBinding'
import { buildGpuLayer } from './layerGpuAssembly'
import { createCutTexture } from './partSplit'
import { releaseCompiledGpu } from './playerPackage'

/** The depth the import tool gives a role (docs/format.md §5.3.1), as an added piece takes it (docs/edit-record.md §4.5). */
function conventionalDepth(role: string): number {
  return role === 'headwear' ? 1.2 : role === 'earwear' ? 0.97 : 1
}

/** The parts of the body on the head: an `objects` piece worn there is a head layer (docs/edit-record.md §4.5). */
const HEAD_MOUNTS = new Set(['front-hair', 'back-hair', 'face', 'ears@l', 'ears@r'])

/** The layer an `add` step would make of `addition` (docs/edit-record.md §4.5), its atlas the image alone. */
export function addedLayer(addition: Readonly<Anime25DEditAddition>): Anime25DPlaybackLayer {
  const role = addition.name.includes(':') ? addition.name.slice(0, addition.name.indexOf(':')) : addition.name
  const group = role === 'headwear' || role === 'earwear'
    ? 'head'
    : role === 'objects' && HEAD_MOUNTS.has(addition.mount) ? 'head' : 'body'
  return resolveAnime25DLayerSemantics({
    name: addition.name,
    role,
    depth: conventionalDepth(role),
    group,
    phys: null,
    fade: null,
    side: addition.name.endsWith('@l') ? 'L' : addition.name.endsWith('@r') ? 'R' : null,
    x: addition.x,
    y: addition.y,
    w: addition.image.width,
    h: addition.image.height,
    atlas: { x: 0, y: 0, w: 1, h: 1 },
    strands: [],
    mount: addition.mount,
  })
}

export interface AddedLayerContext {
  gl: WebGL2RenderingContext
  program: WebGLProgram
  playback: Readonly<Anime25DPlayback>
  current: Anime25DDriver
  collarClip: CollarClipMesh | null
  /** The live layers, which it may ride. */
  layers: readonly Anime25DGpuLayer[]
}

/**
 * A GPU layer drawing `source` from its own texture of `image`, riding what it is mounted on among the live layers,
 * as the player would bind it in a package (layerGpuAssembly.ts), less what the package's atlas would give: the
 * hosts' pixels (the host is the nearest of the mount's layers, not the one it covers most) and the chest's weights.
 */
export function buildAddedLayer(source: Anime25DPlaybackLayer, image: Readonly<CroppedLayerPixels>, context: AddedLayerContext): Anime25DGpuLayer {
  const { gl, program, playback, current, collarClip, layers } = context
  const readBindingPixels = (layer: Anime25DPlaybackLayer) => layer === source ? image as CroppedLayerPixels : null
  const build: GpuLayerBuildContext = {
    gl,
    program,
    playback,
    shellProfile: playback.shellProfile,
    current,
    chestWeightField: null,
    readBindingPixels,
    collarContacts: new Map(),
    collarClip,
    torso: null,
    torsoPixels: null,
    linkedArmAnchorX: undefined,
    turnFeatures: headTurnFeatures([...playback.layers, source]),
    bindingFor: layer => buildAnime25DLayerBinding({
      source: layer,
      canvasWidth: playback.pixelCanvas.width,
      face: playback.anchors.face,
      layerZ: typeof layer.z === 'number' && Number.isFinite(layer.z) ? layer.z : playback.layers.length,
      faceShell: playback.shellProfile.enabled && playback.shellProfile.blend > 0 ? playback.shellProfile : undefined,
      figure: figureRestOf(playback.anchors) !== null,
    }),
    armBinding: () => ({ arm: null, armMesh: null }),
  }
  const layer = buildGpuLayer(source, build)
  layer.cutTexture = layer.ownTexture = createCutTexture(gl, image)
  const alpha = new Uint8Array(image.width * image.height)
  for (let i = 0; i < alpha.length; i++) alpha[i] = image.pixels[i * 4 + 3]
  layer.touchAlpha = { alpha, width: image.width, height: image.height }
  // As bindLayerAttachments binds it, the collar's clip standing in for a neck drawn through it.
  const hosts = layers.map(host => host.renderKind === 'neck' && collarClip
    ? { ...host, rest: collarClip.rest, deformed: collarClip.deformed, indices: collarClip.indices }
    : host)
  layer.attachment = bindAnime25DLayerAttachment(source, hosts, playback.anchors, null, playback.pixelCanvas.width, readBindingPixels)
  const attachment = layer.attachment
  if (attachment?.hostSource) {
    const points = Float32Array.of(attachment.x, attachment.y, attachment.x + 1, attachment.y)
    attachment.binding.bodyTurnKeyform = bindBodyTurnKeyform(playbackBodyKeys(playback), attachment.hostSource, points, standingLegOf(playback))
    const host = layers.find(candidate => candidate.source === attachment.hostSource)
    if (host) host.attachmentDependents = [...host.attachmentDependents ?? [], layer]
  }
  return layer
}

/** What an editor's preview has added to the live layers (placeAddedLayers), and what each was made of. */
export interface AddedLayers {
  entries: { addition: Readonly<Anime25DEditAddition>; layer: Anime25DGpuLayer }[]
}

/** Whether `layer` is (part of) `target` as docs/edit-record.md §2 names one, on a package read without pieces. */
function isTarget(layer: Readonly<Anime25DPlaybackLayer>, target: string): boolean {
  return layer.name === target || layer.name.startsWith(`${target}.`) || layer.role === target
}

/** Where an addition goes among `layers`: over the last of `above`, under the first of `below`, else over all. */
function stackedAt(layers: readonly Anime25DGpuLayer[], addition: Readonly<Anime25DEditAddition>): number {
  const reference = addition.above ?? addition.below
  const matching = reference === undefined
    ? []
    : layers.flatMap((layer, index) => isTarget(packageLayerOf(layer.source), reference) ? [index] : [])
  if (!matching.length) return layers.length
  return addition.above !== undefined ? matching[matching.length - 1] + 1 : matching[0]
}

/** A place in the stacking the player compares (docs/format.md §5.3 `z`) between the layers either side of `at`. */
function stackedZ(layers: readonly Anime25DGpuLayer[], at: number): number {
  const z = (index: number) => layers[index].source.z ?? index
  if (layers.length === 0) return 0
  if (at === 0) return z(0) - 1
  if (at === layers.length) return z(at - 1) + 1
  return (z(at - 1) + z(at)) / 2
}

/** Throws for an addition the preview cannot draw: one an `add` step would refuse in form, or an image that is not one. */
export function checkAdditions(additions: readonly Readonly<Anime25DEditAddition>[]): void {
  if (!additions.every(isAddition)) throw new Error('Invalid edit addition')
}

function isAddition(addition: Readonly<Anime25DEditAddition>): boolean {
  const { image } = addition
  const edge = (value: number) => Number.isInteger(value) && value >= 1 && value <= 8192
  const coordinate = (value: number) => Number.isFinite(value) && Math.abs(value) <= 16_384
  return typeof addition.name === 'string' && /^(?:headwear|earwear|neckwear|objects):/.test(addition.name) &&
    typeof addition.mount === 'string' && coordinate(addition.x) && coordinate(addition.y) &&
    edge(image?.width) && edge(image?.height) && image.pixels?.length === image.width * image.height * 4
}

/**
 * The live layers with `additions` in place of the ones `added` holds: a layer kept for an addition passed again (the
 * same object), the others released and made anew. The list itself is new whenever it changes (what the drawing
 * order keys on), the same otherwise. A host forgets a layer taken away and learns of one put on it.
 */
export function placeAddedLayers(
  added: AddedLayers,
  layers: Anime25DGpuLayer[],
  additions: readonly Readonly<Anime25DEditAddition>[],
  context: Omit<AddedLayerContext, 'layers'>,
): Anime25DGpuLayer[] {
  checkAdditions(additions)
  if (additions.length === added.entries.length && additions.every((addition, index) => added.entries[index].addition === addition))
    return layers
  const gone = new Set(added.entries.map(({ layer }) => layer))
  let live = layers.filter(layer => !gone.has(layer))
  for (const layer of live) {
    if (layer.attachmentDependents?.some(child => gone.has(child)))
      layer.attachmentDependents = layer.attachmentDependents.filter(child => !gone.has(child))
  }
  releaseCompiledGpu(context.gl, [...gone], null, null)
  added.entries = []
  for (const addition of additions) {
    const at = stackedAt(live, addition)
    const source = { ...addedLayer(addition), z: stackedZ(live, at) }
    const layer = buildAddedLayer(source, addition.image, { ...context, layers: live })
    live = [...live.slice(0, at), layer, ...live.slice(at)]
    added.entries.push({ addition, layer })
  }
  return live
}
