import type { CollarClipMesh } from './collarRuntime'
import type { Anime25DDriver } from './driver'
import type { Anime25DEditAddition } from './editPreview'
import type { GpuLayerBuildContext } from './layerGpuAssembly'
import type { Anime25DGpuLayer } from './layerGpuBinding'
import type { Anime25DLayerMount } from './layerMount'
import type { Anime25DPlayback, Anime25DPlaybackLayer } from './types'
import type { CroppedLayerPixels } from './webglRuntime'
import { resolveAnime25DLayerSemantics } from '../rig/anime25dLayerSemantics'
import { packageLayerOf } from './editPreview'
import { figureRestOf } from './figureSkeleton'
import { headTurnFeatures } from './headTurn'
import { bindAnime25DLayerAttachment } from './layerAttachment'
import { buildAnime25DLayerBinding } from './layerBinding'
import { bindAttachmentRide, buildGpuLayer } from './layerGpuAssembly'
import { layerMount } from './layerMount'
import { createCutTexture } from './partSplit'
import { releaseCompiledGpu } from './playerPackage'
import { readLayerPixels } from './webglRuntime'

/** The depth the import tool gives a role (docs/format.md §5.3.1), as an added piece takes it (docs/edit-record.md §4.5). */
function conventionalDepth(role: string): number {
  return role === 'headwear' ? 1.2 : role === 'earwear' ? 0.97 : 1
}

/** The roles on the head: a piece worn on one of them is a head layer (docs/edit-record.md §4.5). */
const HEAD_ROLES = new Set(['front-hair', 'back-hair', 'face', 'ears'])

/** What an addition is mounted on, as the player reads `mount` on its layer (layerMount.ts); null for no mount it reads. */
function mountOf(addition: Readonly<Anime25DEditAddition>): Anime25DLayerMount | null {
  return layerMount({ role: roleOf(addition.name), mount: addition.mount })
}

function roleOf(name: string): string {
  return name.includes(':') ? name.slice(0, name.indexOf(':')) : name
}

/** The group a role keeps wherever it is worn (headwear on the head, neckwear on the body); null for `objects`. */
function roleGroup(role: string): 'head' | 'body' | null {
  return role === 'headwear' || role === 'earwear' ? 'head' : role === 'neckwear' ? 'body' : null
}

/**
 * The layer an `add` step would make of `addition` (docs/edit-record.md §4.5), its atlas the image alone. An `objects`
 * piece takes the group of the body part it is mounted on, or of the first of `layers` that is the piece it is
 * mounted on (body without one).
 */
export function addedLayer(addition: Readonly<Anime25DEditAddition>, layers: readonly Anime25DGpuLayer[] = []): Anime25DPlaybackLayer {
  const role = roleOf(addition.name)
  const mount = mountOf(addition)
  const group = roleGroup(role)
    ?? (mount?.roles ? (HEAD_ROLES.has(mount.roles[0]) ? 'head' : 'body') : null)
    ?? (mount && layers.map(layer => packageLayerOf(layer.source)).find(layer => mount.holds(layer))?.group)
    ?? 'body'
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
  /** The live package's atlas, which the hosts' pixels are read from; null where there is none to read. */
  atlas: HTMLImageElement | null
}

/** Reads a live layer's pixels from the atlas, each once. */
type HostPixels = (layer: Anime25DPlaybackLayer) => CroppedLayerPixels | null

function hostPixelsOf(atlas: HTMLImageElement | null): HostPixels {
  const read = new Map<Anime25DPlaybackLayer, CroppedLayerPixels | null>()
  return (layer) => {
    if (!atlas) return null
    if (!read.has(layer)) read.set(layer, readLayerPixels(atlas, layer))
    return read.get(layer) ?? null
  }
}

/**
 * A GPU layer drawing `source` from its own texture of `image`, to be put at `at` among the live `layers`, riding what
 * it is mounted on among them as the player would bind it in a package (bindLayerAttachments). The hosts' pixels are
 * the atlas's as drawn, without what the player paints into some as it binds the package (the skin under the hair, the
 * neck cut back), and there is no chest weight.
 */
function buildAddedLayer(
  source: Anime25DPlaybackLayer,
  image: Readonly<CroppedLayerPixels>,
  context: AddedLayerContext,
  layers: readonly Anime25DGpuLayer[],
  at: number,
  hostPixels: HostPixels,
): Anime25DGpuLayer {
  const { gl, program, playback, current, collarClip } = context
  const readBindingPixels = (layer: Anime25DPlaybackLayer) => layer === source ? image as CroppedLayerPixels : hostPixels(layer)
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
  try {
    layer.cutTexture = layer.ownTexture = createCutTexture(gl, image)
    const alpha = new Uint8Array(image.width * image.height)
    for (let i = 0; i < alpha.length; i++) alpha[i] = image.pixels[i * 4 + 3]
    layer.touchAlpha = { alpha, width: image.width, height: image.height }
    // As bindLayerAttachments binds it: among the live layers in their order with it in its place (where it lies
    // over the front hair counts), the collar's clip standing in for a neck drawn through it.
    const placed = [...layers.slice(0, at), layer, ...layers.slice(at)]
    const hosts = placed.map(host => host.renderKind === 'neck' && collarClip
      ? { ...host, rest: collarClip.rest, deformed: collarClip.deformed, indices: collarClip.indices }
      : host)
    layer.attachment = bindAnime25DLayerAttachment(source, hosts, playback.anchors, null, playback.pixelCanvas.width, readBindingPixels)
    bindAttachmentRide(layer, playback, readBindingPixels)
  }
  catch (error) {
    releaseCompiledGpu(gl, [layer], null, null)
    throw error
  }
  return layer
}

/** What an editor's preview has added to the live layers (placeAddedLayers), and what each was made of. */
export interface AddedLayers {
  entries: { addition: Readonly<Anime25DEditAddition>; layer: Anime25DGpuLayer | null }[]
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

/**
 * Throws for an addition the preview cannot draw: one an `add` step would refuse in form (its name, a mount it does
 * not read or that does not fit the piece's class, its place), or an image that is not one.
 */
export function checkAdditions(additions: readonly Readonly<Anime25DEditAddition>[]): void {
  if (!additions.every(isAddition)) throw new Error('Invalid edit addition')
}

function isAddition(addition: Readonly<Anime25DEditAddition>): boolean {
  const { image } = addition
  const edge = (value: number) => Number.isInteger(value) && value >= 1 && value <= 8192
  const coordinate = (value: number) => Number.isFinite(value) && Math.abs(value) <= 16_384
  if (typeof addition.name !== 'string' || !/^(?:headwear|earwear|neckwear|objects):/.test(addition.name)) return false
  const mount = typeof addition.mount === 'string' ? mountOf(addition) : null
  // A body part fits a class that keeps a group when it is of that group (docs/edit-record.md §4.5): a hat on the head.
  const fixed = roleGroup(roleOf(addition.name))
  const fits = !!mount && (!mount.roles || !fixed || (HEAD_ROLES.has(mount.roles[0]) ? 'head' : 'body') === fixed)
  return fits && coordinate(addition.x) && coordinate(addition.y) &&
    edge(image?.width) && edge(image?.height) && image.pixels?.length === image.width * image.height * 4
}

/**
 * The live layers with `additions` in place of the ones `added` holds. The same additions (the same objects, in the
 * same order) keep their layers and the list itself; any other list makes them all anew, the old released once the
 * new are made. As an `add` step skips one, an addition named as a layer already is (an earlier addition among them),
 * or mounted on what no layer is, is drawn as nothing. A host forgets a layer taken away and learns of one put on it.
 */
export function placeAddedLayers(
  added: AddedLayers,
  layers: Anime25DGpuLayer[],
  additions: readonly Readonly<Anime25DEditAddition>[],
  context: AddedLayerContext,
): Anime25DGpuLayer[] {
  checkAdditions(additions)
  if (additions.length === added.entries.length && additions.every((addition, index) => added.entries[index].addition === addition))
    return layers
  const gone = new Set(added.entries.flatMap(({ layer }) => layer ? [layer] : []))
  let live = layers.filter(layer => !gone.has(layer))
  const hostPixels = hostPixelsOf(context.atlas)
  const entries: AddedLayers['entries'] = []
  try {
    for (const addition of additions) {
      const mount = mountOf(addition)!
      const taken = live.some(layer => isTarget(packageLayerOf(layer.source), addition.name))
      const held = live.some(layer => mount.holds(packageLayerOf(layer.source)))
      if (taken || !held) {
        entries.push({ addition, layer: null })
        continue
      }
      const at = stackedAt(live, addition)
      const source = { ...addedLayer(addition, live), z: stackedZ(live, at) }
      const layer = buildAddedLayer(source, addition.image, context, live, at, hostPixels)
      live = [...live.slice(0, at), layer, ...live.slice(at)]
      entries.push({ addition, layer })
    }
  }
  catch (error) {
    // Nothing changed: what was made goes, and no host has learnt of it yet.
    releaseCompiledGpu(context.gl, entries.flatMap(({ layer }) => layer ? [layer] : []), null, null)
    throw error
  }
  for (const { layer } of entries) {
    const host = layer?.attachment && live.find(candidate => candidate.source === layer.attachment!.hostSource)
    if (layer && host) host.attachmentDependents = [...host.attachmentDependents ?? [], layer]
  }
  forget(live, gone)
  releaseCompiledGpu(context.gl, [...gone], null, null)
  added.entries = entries
  return live
}

/** `layers` no longer carrying any of `gone` as dependents. */
function forget(layers: readonly Anime25DGpuLayer[], gone: ReadonlySet<Anime25DGpuLayer>): void {
  if (!gone.size) return
  for (const layer of layers) {
    if (layer.attachmentDependents?.some(child => gone.has(child)))
      layer.attachmentDependents = layer.attachmentDependents.filter(child => !gone.has(child))
  }
}
