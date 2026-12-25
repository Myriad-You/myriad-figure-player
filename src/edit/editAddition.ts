import type { GpuLayerBuildContext } from '../bind/layerGpuAssembly'
import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { CollarClipMesh } from '../clothes/collarRuntime'
import type { Anime25DLayerMount } from '../clothes/layerMount'
import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DPlayback, Anime25DPlaybackDocument, Anime25DPlaybackLayer } from '../package/types'
import type { CroppedLayerPixels } from '../render/webglRuntime'
import type { Anime25DEditAddition } from './editPreview'
import { bindAttachmentRide, buildGpuLayer } from '../bind/layerGpuAssembly'
import { releaseCompiledGpu } from '../bind/playerPackage'
import { figureRestOf } from '../body/figureSkeleton'
import { bindAnime25DLayerAttachment } from '../clothes/layerAttachment'
import { isPieceId, layerMount } from '../clothes/layerMount'
import { createCutTexture } from '../clothes/partSplit'
import { surfacePixels, wornSurface } from '../clothes/wornSurface'
import { headTurnFeatures } from '../head/headTurn'
import { buildAnime25DLayerBinding } from '../mesh/layerBinding'
import { resolveAnime25DLayerSemantics } from '../package/anime25dLayerSemantics'
import { MAX_RIG_PARTS } from '../package/manifest/contract'
import { MAX_PIECES, PIECES_VERSION } from '../package/pieces'
import { atlasTexelsPerUnit } from '../render/atlasSampling'
import { readLayerPixels } from '../render/webglRuntime'
import { packageLayerOf } from './editPreview'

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
 * Whether a package as written is of a version whose layers name pieces and that carries a piece table (version 9
 * on, edit/src/lib.rs `PIECES_VERSION`). The runtime holds every package as the current version (readAnime25DPlayback),
 * so only the document says: an `add` step on a version 8 package writes no `piece` and no table entry.
 */
export function holdsPieces(document: Readonly<Anime25DPlaybackDocument>): boolean {
  const { version } = document as { version?: unknown }
  return typeof version === 'number' && version >= PIECES_VERSION
}

/**
 * The layer an `add` step would make of `addition` (docs/edit-record.md §4.5), its atlas the image alone. An `objects`
 * piece takes the group of the body part it is mounted on, or of the first of the package's `layers` that is the piece
 * it is mounted on (body without one). On a package that holds pieces (holdsPieces) it names its own, its id.
 */
export function addedLayer(addition: Readonly<Anime25DEditAddition>, layers: readonly Anime25DPlaybackLayer[] = [], pieces = false): Anime25DPlaybackLayer {
  const role = roleOf(addition.name)
  const mount = mountOf(addition)
  const group = roleGroup(role)
    ?? (mount?.roles ? (HEAD_ROLES.has(mount.roles[0]) ? 'head' : 'body') : null)
    ?? (mount && layers.find(layer => isMountedOn(layer, mount))?.group)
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
    ...(pieces ? { piece: addition.name } : {}),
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
  /** Whether the live package as written holds pieces (holdsPieces): an addition then names its piece and takes a table entry. */
  pieces: boolean
}

/** Reads a live layer's pixels from the atlas, each once. */
type HostPixels = (layer: Anime25DPlaybackLayer) => CroppedLayerPixels | null

/**
 * A split figure's top pieces, which deform as one surface (wornSurface): to what rides them they are one host, the
 * first piece, read as the surface's pixels (bindLayerAttachments). Null for a figure not split so.
 */
interface SurfaceHost {
  split: readonly Anime25DPlaybackLayer[]
  pixels: CroppedLayerPixels | null
}

function surfaceHostOf(playback: Readonly<Anime25DPlayback>, hostPixels: HostPixels): SurfaceHost | null {
  const surface = wornSurface(playback.layers, 'topwear')
  return surface && surface.length > 1 ? { split: surface, pixels: surfacePixels(surface, hostPixels) } : null
}

/** An addition made before (in `made`) is read from its own image, which is not in the atlas. */
function hostPixelsOf(atlas: HTMLImageElement | null, made: ReadonlyMap<Anime25DPlaybackLayer, CroppedLayerPixels>): HostPixels {
  const read = new Map<Anime25DPlaybackLayer, CroppedLayerPixels | null>()
  return (layer) => {
    const own = made.get(packageLayerOf(layer))
    if (own) return own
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
  surface: SurfaceHost | null,
): Anime25DGpuLayer {
  const { gl, program, playback, current, collarClip } = context
  const readBindingPixels = (layer: Anime25DPlaybackLayer) => layer === source ? image as CroppedLayerPixels : hostPixels(layer)
  const readHostPixels = (layer: Anime25DPlaybackLayer) => surface?.split[0] === layer ? surface.pixels : readBindingPixels(layer)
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
    layer.cutTexture = layer.ownTexture = createCutTexture(gl, image, source, atlasTexelsPerUnit(playback.layers, context.atlas?.naturalWidth ?? 0))
    const alpha = new Uint8Array(image.width * image.height)
    for (let i = 0; i < alpha.length; i++) alpha[i] = image.pixels[i * 4 + 3]
    layer.touchAlpha = { alpha, width: image.width, height: image.height }
    // As bindLayerAttachments binds it: among the live layers in their order with it in its place (where it lies
    // over the front hair counts), the collar's clip standing in for a neck drawn through it, and a split figure's
    // top pieces one host, the first, read as the surface they draw.
    const placed = [...layers.slice(0, at), layer, ...layers.slice(at)]
    const hosts = placed.flatMap(host => surface && surface.split.indexOf(host.source) > 0
      ? []
      : host.renderKind === 'neck' && collarClip
        ? [{ ...host, rest: collarClip.rest, deformed: collarClip.deformed, indices: collarClip.indices }]
        : [host])
    const aliases = surface ? new Map([[surface.split[0], surface.split]]) : undefined
    layer.attachment = bindAnime25DLayerAttachment(source, hosts, playback.anchors, null, playback.pixelCanvas.width, readHostPixels, aliases)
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

/**
 * Whether `layer` is (part of) `target` as docs/edit-record.md §2 names one (edit/src/lib.rs `is_target`): the piece
 * it names; a layer named the target or one of its sub-layers; or, for a layer that names no piece, its coarse class.
 * A layer names a piece only from version 9: the runtime reads an older package's `piece` under another name (§3.4).
 */
function isTarget(layer: Readonly<Anime25DPlaybackLayer>, target: string): boolean {
  const named = layer.name === target || layer.name.startsWith(`${target}.`)
  return layer.piece !== undefined ? layer.piece === target || named : named || layer.role === target
}

/**
 * Whether `layer` is what an `add` step finds `mount` to be (edit/src/added.rs `mount_layers`): a body part's, as the
 * player reads it; a piece's or a coarse class's layers, as §2 names them. The player rides a piece's by name
 * (docs/format.md §5.14.2), and one it finds none so named it rides the host its role guesses (§5.3.7).
 */
function isMountedOn(layer: Readonly<Anime25DPlaybackLayer>, mount: Readonly<Anime25DLayerMount>): boolean {
  return mount.roles ? mount.holds(layer) : isTarget(layer, mount.name)
}

/** Where an addition goes among the drawn `layers`, one of which is its reference: over the last of what `above` names, under the first of `below`. */
function stackedAt(layers: readonly Anime25DGpuLayer[], addition: Readonly<Anime25DEditAddition>): number {
  const reference = (addition.above ?? addition.below)!
  const matching = layers.flatMap((layer, index) => isTarget(packageLayerOf(layer.source), reference) ? [index] : [])
  return addition.above !== undefined ? matching[matching.length - 1] + 1 : matching[0]
}

/**
 * Where an `add` step puts the addition among the package's layers (`known`, with those added before it), and its
 * `z`, as the edit program places a layer (edit/src/lib.rs `place`): over every layer `above` names and under the one
 * it then meets, or the other way about. Null where the step would skip it: no layer is the reference, or the `z` is
 * out of bounds.
 */
function packagePlace(known: readonly Anime25DPlaybackLayer[], addition: Readonly<Anime25DEditAddition>): { index: number; z: number } | null {
  const reference = (addition.above ?? addition.below)!
  const rest = known.flatMap((layer, index) => isTarget(layer, reference) ? [index] : [])
  if (!rest.length) return null
  const zOf = (index: number) => typeof known[index].z === 'number' && Number.isFinite(known[index].z) ? known[index].z! : index
  const stacked = rest.map(zOf)
  let index: number
  let low: number
  let high: number
  if (addition.above !== undefined) {
    index = rest[rest.length - 1] + 1
    low = Math.max(...stacked)
    // The layer it meets, counted where it will be (after the addition).
    const next = index < known.length ? (typeof known[index].z === 'number' && Number.isFinite(known[index].z) ? known[index].z! : index + 1) : null
    high = next !== null && next > low ? next : low + 1
  }
  else {
    index = rest[0]
    high = Math.min(...stacked)
    const before = index > 0 ? zOf(index - 1) : null
    low = before !== null && before < high ? before : high - 1
  }
  const z = low + (high - low) / 2
  return Number.isFinite(z) && Math.abs(z) <= 16_384 ? { index, z } : null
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
  if (typeof addition.name !== 'string' || !/^(?:headwear|earwear|neckwear|objects):/.test(addition.name) || !isPieceId(addition.name))
    return false
  // Exactly one of `above` and `below`, a text (docs/format.md §2.4).
  const reference = [addition.above, addition.below].filter(side => side !== undefined)
  if (reference.length !== 1 || typeof reference[0] !== 'string' || !reference[0].trim() || reference[0].length > 512) return false
  const mount = typeof addition.mount === 'string' ? mountOf(addition) : null
  // A body part fits a class that keeps a group when it is of that group (docs/edit-record.md §4.5): a hat on the head.
  const fixed = roleGroup(roleOf(addition.name))
  const fits = !!mount && (!mount.roles || !fixed || (HEAD_ROLES.has(mount.roles[0]) ? 'head' : 'body') === fixed)
  const opacity = addition.opacity === undefined || (Number.isFinite(addition.opacity) && addition.opacity >= 0 && addition.opacity <= 1)
  return fits && opacity && coordinate(addition.x) && coordinate(addition.y) &&
    edge(image?.width) && edge(image?.height) && image.pixels?.length === image.width * image.height * 4
}

/**
 * The live layers with `additions` in place of the ones `added` holds. The same additions (the same objects, in the
 * same order) keep their layers and the list itself; any other list makes them all anew, the old released once the
 * new are made. An addition the `add` step would skip (docs/edit-record.md §7) is drawn as nothing, as is one whose
 * reference or mount is only a layer the player does not draw. A host forgets a layer taken away and learns of one put
 * on it.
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
  // The package's layers with those added so far, as the edit program has them when it reaches each step.
  let known: readonly Anime25DPlaybackLayer[] = context.playback.layers
  // The piece table, version 9 on: what it lists, and how many with those added so far (each adds one).
  const listed = context.pieces ? context.playback.pieces?.pieces ?? [] : []
  let pieces = listed.length
  const made = new Map<Anime25DPlaybackLayer, CroppedLayerPixels>()
  const hostPixels = hostPixelsOf(context.atlas, made)
  let surface: SurfaceHost | null | undefined
  const entries: AddedLayers['entries'] = []
  try {
    for (const addition of additions) {
      const mount = mountOf(addition)!
      const place = packagePlace(known, addition)
      const reference = (addition.above ?? addition.below)!
      // As the step skips it; and where what it goes over (under) or rides is only a layer the player does not draw,
      // it has nowhere to be drawn.
      const skipped = known.some(layer => isTarget(layer, addition.name)) || listed.some(piece => piece.id === addition.name) ||
        !place || !known.some(layer => isMountedOn(layer, mount)) || known.length >= MAX_RIG_PARTS || (context.pieces && pieces >= MAX_PIECES) ||
        !live.some(layer => isTarget(packageLayerOf(layer.source), reference)) ||
        !live.some(layer => isMountedOn(packageLayerOf(layer.source), mount))
      if (skipped) {
        entries.push({ addition, layer: null })
        continue
      }
      const at = stackedAt(live, addition)
      const source = { ...addedLayer(addition, known, context.pieces), z: place.z }
      if (surface === undefined) surface = surfaceHostOf(context.playback, hostPixels)
      const layer = buildAddedLayer(source, addition.image, context, live, at, hostPixels, surface)
      live = [...live.slice(0, at), layer, ...live.slice(at)]
      known = [...known.slice(0, place.index), source, ...known.slice(place.index)]
      pieces += 1
      made.set(source, addition.image as CroppedLayerPixels)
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
    if (layer && host) {
      host.attachmentDependents = [...host.attachmentDependents ?? [], layer]
      layer.attachmentHosts = [host]
    }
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
