import type { ChestWeightField } from '../body/chestPhysics'
import type { HeadTurn, HeadTurnOffset } from '../head/headTurn'
import type { AttachmentTurn, HostKeyMove } from '../head/turnKeyforms'
import type { AttachmentMesh, AttachmentMeshSample, MovedPoint } from '../mesh/attachmentMesh'
import type { Anime25DPlaybackAnchors, Anime25DPlaybackLayer } from '../package/types'
import type { SurfaceContact } from '../skin/surfaceContact'
import type {
  Anime25DSecondaryDeformationBinding,
  Anime25DSecondaryDeformationFrame,
} from '../stage/secondaryDeformation'
import { sampleChestWeight } from '../body/chestPhysics'
import { packageLayerOf } from '../edit/editPreview'
import { headTurnOffset } from '../head/headTurn'
import { hostKeyMove, turnKeyformOffset, undoHostKey } from '../head/turnKeyforms'
import { bindAttachmentMesh, offsetAttachmentMeshSample, sampleAttachmentMesh, turnOf } from '../mesh/attachmentMesh'
import { isAnime25DRigidAttachment } from '../package/anime25dLayerSemantics'
import { deformAnime25DSecondaryPoint } from '../stage/secondaryDeformation'
import { layerMount } from './layerMount'
import { cutFrom } from './partSplit'

interface AttachmentHost {
  source: Anime25DPlaybackLayer
  secondaryDeformation: Anime25DSecondaryDeformationBinding
  rest?: Float32Array
  deformed?: Float32Array
  indices?: Uint16Array
  /** The triangles to ride, where they differ from those drawn (Anime25DLayerBinding.hostIndices). */
  hostIndices?: Uint16Array
  layerTransform?: Float32Array
}

export interface Anime25DAttachmentPixels {
  width: number
  height: number
  pixels: Uint8ClampedArray
}

type ReadAttachmentPixels = (
  source: Anime25DPlaybackLayer,
) => Anime25DAttachmentPixels | null
interface AttachmentSample {
  x: number
  y: number
  weight: number
}

function attachmentFootprint(
  source: Anime25DPlaybackLayer,
  image: Anime25DAttachmentPixels | null,
): AttachmentSample[] {
  if (
    !image ||
    image.width <= 0 ||
    image.height <= 0 ||
    image.pixels.length !== image.width * image.height * 4
  ) {
    return []
  }
  let top = image.height
  let bottom = -1
  let opaquePixels = 0
  for (let y = 0; y < image.height; y++) {
    for (let x = 0; x < image.width; x++) {
      if (image.pixels[(y * image.width + x) * 4 + 3] < 16) continue
      top = Math.min(top, y)
      bottom = Math.max(bottom, y)
      opaquePixels++
    }
  }
  if (bottom < top) return []
  const rootBottom =
    source.role === 'earwear'
      ? Math.min(bottom, top + (bottom - top + 1) * 0.12)
      : bottom
  const stride = Math.max(1, Math.ceil(opaquePixels / 4096))
  const samples: AttachmentSample[] = []
  let index = 0
  for (let y = top; y <= rootBottom; y++) {
    for (let x = 0; x < image.width; x++) {
      const alpha = image.pixels[(y * image.width + x) * 4 + 3]
      if (alpha < 16 || index++ % stride !== 0) continue
      samples.push({
        x: source.x + ((x + 0.5) / image.width) * source.w,
        y: source.y + ((y + 0.5) / image.height) * source.h,
        weight: alpha / 255,
      })
    }
  }
  return samples
}

function attachmentCoverage(
  samples: readonly AttachmentSample[],
  source: Anime25DPlaybackLayer,
  image: Anime25DAttachmentPixels,
): number {
  let weight = 0
  let supported = 0
  for (const sample of samples) {
    weight += sample.weight
    const x = Math.floor(((sample.x - source.x) / source.w) * image.width)
    const y = Math.floor(((sample.y - source.y) / source.h) * image.height)
    if (x < 0 || y < 0 || x >= image.width || y >= image.height) continue
    supported +=
      (sample.weight * image.pixels[(y * image.width + x) * 4 + 3]) / 255
  }
  return weight > 0 ? supported / weight : 0
}

export interface Anime25DLayerAttachment {
  hostName: string
  hostSource?: Anime25DPlaybackLayer
  meshSamples?: [AttachmentMeshSample, AttachmentMeshSample]
  /** On the back hair: the hair under it, whose turn as a whole it takes (hairUnder). */
  patch?: HairPatch
  x: number
  y: number
  binding: Anime25DSecondaryDeformationBinding
  origin: { x: number; y: number }
  tangent: { x: number; y: number }
  /** A head ornament on the back hair drawn over the front hair: it sits on the head's side (carryWithCoiffure). */
  coiffure?: boolean
}

/** Points of the hair an ornament lies on, each read on the hair's mesh. */
export interface HairPatch {
  samples: readonly AttachmentMeshSample[]
  points: readonly MovedPoint[]
}

export interface Anime25DNeckwearBridge {
  upper: Anime25DLayerAttachment
  lower: Anime25DLayerAttachment
  weights: Float32Array
  upperMatrix: Float32Array
  lowerMatrix: Float32Array
}

export function bindNeckwearBridge(
  source: Anime25DPlaybackLayer,
  hosts: readonly AttachmentHost[],
  anchors: Anime25DPlaybackAnchors,
  chestWeights: ChestWeightField | null,
  canvasWidth: number,
  rest: Float32Array,
  readPixels: ReadAttachmentPixels,
): Anime25DNeckwearBridge | null {
  if (
    source.role !== 'neckwear' ||
    // One that follows what it is worn on rides that, not the neck and the body both.
    layerMount(source) ||
    source.y >= anchors.neckBottom ||
    source.y + source.h <= anchors.neckBottom
  ) {
    return null
}
  const samples = attachmentFootprint(source, readPixels(source))
  const upperPoints = samples.filter((p) => p.y < anchors.neckBottom)
  const lowerPoints = samples.filter((p) => p.y >= anchors.neckBottom)
  if (upperPoints.length < 8 || lowerPoints.length < 8) return null
  const bind = (points: AttachmentSample[], role: string) => {
    const candidates = hosts.filter((h) => h.source.role === role)
    if (candidates.length !== 1) return null
    const pixels = readPixels(candidates[0].source)
    if (!pixels) return null
    // A knot/ribbon may project beyond the neck. Bind its supported root,
    // rather than requiring the entire ornament to lie on skin.
    const contact = points.filter(
      (p) => attachmentCoverage([p], candidates[0].source, pixels) >= 0.8,
    )
    if (contact.length < 8 || contact.length < points.length * 0.25) return null
    const mass = contact.reduce((s, p) => s + p.weight, 0)
    const x = contact.reduce((s, p) => s + p.x * p.weight, 0) / mass
    const y = contact.reduce((s, p) => s + p.y * p.weight, 0) / mass
    return bindAnime25DLayerAttachment(
      { ...source, x: x - 0.5, y: y - 0.5, w: 1, h: 1 },
      candidates,
      anchors,
      chestWeights,
      canvasWidth,
    )
  }
  const upper = bind(upperPoints, 'neck')
    const lower = bind(lowerPoints, 'topwear')
  if (!upper || !lower) return null
  return {
    upper,
    lower,
    weights: bridgeWeights(source, anchors, rest),
    upperMatrix: new Float32Array(9),
    lowerMatrix: new Float32Array(9),
  }
}

/** How much of each vertex of a neck bridge goes with the body, not the neck. */
export function bridgeWeights(source: Readonly<Anime25DPlaybackLayer>, anchors: Readonly<Anime25DPlaybackAnchors>, rest: Float32Array): Float32Array {
  const span = Math.max(
    1,
    Math.min(source.h * 0.35, (anchors.neckBottom - anchors.neckTop) * 0.5),
  )
  return Float32Array.from({ length: rest.length / 2 }, (_, i) => {
    const t = Math.max(
      0,
      Math.min(1, (rest[i * 2 + 1] - (anchors.neckBottom - span / 2)) / span),
    )
    return t * t * (3 - 2 * t)
  })
}

const keyed = { x: 0, y: 0 }
const upperRest = { x: 0, y: 0 }
const neckKey: HostKeyMove = { x: 0, y: 0, cosine: 1, sine: 0 }

/**
 * A keyed bridge (a choker and its pendant) goes by its own key; its upper
 * share rides the neck's carry with the neck's own key at the anchor taken
 * off, as an attachment does.
 */
export function deformNeckwearBridge(
  bridge: Anime25DNeckwearBridge,
  frame: Readonly<Anime25DSecondaryDeformationFrame>,
  rest: Float32Array,
  output: Float32Array,
  turn?: Readonly<AttachmentTurn> | null,
): boolean {
  writeAnime25DAttachmentTransform(bridge.upper, frame, bridge.upperMatrix)
  writeAnime25DAttachmentTransform(bridge.lower, frame, bridge.lowerMatrix)
  leanAnime25DAttachment(bridge.upper, frame, bridge.upperMatrix)
  leanAnime25DAttachment(bridge.lower, frame, bridge.lowerMatrix)
  const a = bridge.upperMatrix
    const b = bridge.lowerMatrix
  const amount = frame.headTurn?.amount ?? 0
  const nod = frame.headTurn?.nodAmount ?? 0
  if (turn) hostKeyMove(turn, amount, nod, neckKey)
  let changed = false
  for (let i = 0; i < bridge.weights.length; i++) {
    const x = rest[i * 2]
      const y = rest[i * 2 + 1]
      const w = bridge.weights[i]
    keyed.x = keyed.y = 0
    upperRest.x = x
    upperRest.y = y
    if (turn) {
      turnKeyformOffset(turn.own, i, amount, keyed, nod)
      undoHostKey(turn, neckKey, x, y, upperRest)
    }
    const ux = upperRest.x
    const uy = upperRest.y
    const nextX = Math.fround(
      (a[0] * ux + a[3] * uy + a[6]) * (1 - w) + (b[0] * x + b[3] * y + b[6]) * w + keyed.x,
    )
    const nextY = Math.fround(
      (a[1] * ux + a[4] * uy + a[7]) * (1 - w) + (b[1] * x + b[4] * y + b[7]) * w + keyed.y,
    )
    if (output[i * 2] !== nextX || output[i * 2 + 1] !== nextY) {
      output[i * 2] = nextX
      output[i * 2 + 1] = nextY
      changed = true
    }
  }
  return changed
}

/** Neckwear is an upstream region, not a material */
export function bindAnime25DLayerAttachment(
  source: Anime25DPlaybackLayer,
  hosts: readonly AttachmentHost[],
  anchors: Anime25DPlaybackAnchors,
  chestWeights: ChestWeightField | null,
  canvasWidth: number,
  readPixels?: ReadAttachmentPixels,
  surfaceAliases?: ReadonlyMap<Anime25DPlaybackLayer, readonly Anime25DPlaybackLayer[]>,
): Anime25DLayerAttachment | null {
  if (!isAnime25DRigidAttachment(source)) return null
  // A piece cut out of a layer (partSplit) hangs from that layer, whatever its role.
  const cutHostName = cutFrom(source)
  const samples = attachmentFootprint(source, readPixels?.(source) ?? null)
  const totalWeight = samples.reduce((sum, point) => sum + point.weight, 0)
  let x =
    totalWeight > 0
      ? samples.reduce((sum, point) => sum + point.x * point.weight, 0) /
        totalWeight
      : source.x + source.w / 2
  let y =
    totalWeight > 0
      ? samples.reduce((sum, point) => sum + point.y * point.weight, 0) /
        totalWeight
      : source.y + source.h * (source.role === 'earwear' ? 0.12 : 0.5)
  const cutHost = cutHostName ? hosts.find((candidate) => candidate.source.name === cutHostName) : undefined
  // What it is worn on, where the package says (layerMount.ts) and has it: else its host is guessed by its role. A
  // piece cut out of a layer hangs from that layer whatever the layer is worn on. A host is the package's layer it is
  // drawn for, whatever halves or pieces the player draws it as.
  const mount = cutHost ? null : layerMount(source)
  const matchesMount = (layer: Anime25DPlaybackLayer): boolean =>
    layer !== source && mount!.holds({ ...layer, name: packageLayerOf(layer).name })
  const holding = mount
    ? hosts.filter((candidate) =>
        matchesMount(candidate.source)
        || (surfaceAliases?.get(candidate.source)?.some(matchesMount) ?? false),
      )
    : []
  // A body part's first role that is drawn (a waist: the skirt, else the top); a piece's layers, whatever their roles.
  const first = mount?.roles?.find((role) => holding.some((candidate) => candidate.source.role === role))
  const mounted = first ? holding.filter((candidate) => candidate.source.role === first) : holding
  const roles = mounted.length
    ? [...new Set(mounted.map((candidate) => candidate.source.role))]
    : cutHost
    ? [cutHost.source.role]
    : source.group === 'head'
      ? source.role === 'headwear'
        ? ['front-hair', 'back-hair', 'face']
        : source.role === 'earwear'
          ? ['ears', 'face']
          : ['face']
      : source.role === 'neckwear' && y < anchors.neckBottom
        ? ['neck', 'topwear', 'bottomwear']
        // A charm on a stocking or a shoe of a standing figure rides its leg.
        : ['topwear', 'bottomwear', 'neck', 'legwear', 'footwear']
  let host: AttachmentHost | undefined
  let fallbackHost: AttachmentHost | undefined
  let bestCoverage = -1
  for (const role of roles) {
    let distance = Number.POSITIVE_INFINITY
    let coverage = -1
    let fallbackDistance = Number.POSITIVE_INFINITY
    let roleFallback: AttachmentHost | undefined
    for (const candidate of hosts) {
      if (candidate.source === source || candidate.source.role !== role || (cutHost && candidate !== cutHost))
        continue
      if (mounted.length) {
        if (!mounted.includes(candidate)) continue
      }
      else if (
        source.side &&
        candidate.source.side &&
        candidate.source.side !== source.side
      ) {
        continue
      }
      const bounds = candidate.source
      const dx = Math.max(bounds.x - x, 0, x - bounds.x - bounds.w)
      const dy = Math.max(bounds.y - y, 0, y - bounds.y - bounds.h)
      const nextDistance = dx * dx + dy * dy
      if (nextDistance < fallbackDistance) {
        fallbackDistance = nextDistance
        roleFallback = candidate
      }
      const pixels = samples.length ? readPixels?.(candidate.source) : null
      const nextCoverage = pixels
        ? attachmentCoverage(samples, candidate.source, pixels)
        : -1
      // Do not bind to that fragment when a sibling actually contains the attachment.
      if (nextCoverage === 0) continue
      if (
        nextCoverage > coverage ||
        (nextCoverage === coverage && nextDistance < distance)
      ) {
        distance = nextDistance
        coverage = nextCoverage
        if (nextCoverage > bestCoverage) {
          host = candidate
          bestCoverage = nextCoverage
        }
      }
    }
    fallbackHost ??= roleFallback
    // Compare evidence across semantic roles, not just fragments of the first role.
    if (host && !readPixels) break
  }
  // Keep its semantic surface fallback instead of losing shell follow in that case.
  host ??= fallbackHost
  if (!host) return null
  // Anchor the supported root, not the centre of a pendant protruding beyond
  // its surface. This also keeps mesh sampling inside the actual contact.
  const hostPixels = readPixels?.(host.source)
  let supported: readonly AttachmentSample[] = []
  if (hostPixels && samples.length) {
    supported = samples.filter(
      (p) => attachmentCoverage([p], host!.source, hostPixels) > 0.5,
    )
    const mass = supported.reduce((sum, p) => sum + p.weight, 0)
    if (mass > 0) {
      x = supported.reduce((sum, p) => sum + p.x * p.weight, 0) / mass
      y = supported.reduce((sum, p) => sum + p.y * p.weight, 0) / mass
    }
  }
  const binding = { ...host.secondaryDeformation }
  binding.shaderGlobalTransform = false
  binding.chestWeights =
    binding.topwear && chestWeights
      ? Float32Array.from([
          sampleChestWeight(chestWeights, x / canvasWidth, y / canvasWidth),
          sampleChestWeight(
            chestWeights,
            (x + 1) / canvasWidth,
            y / canvasWidth,
          ),
        ])
      : null
  binding.hairlinePinWeights = null
  binding.frontHairParallaxScale = null
  const mesh =
    host.rest &&
    host.deformed &&
    host.indices &&
    (!host.secondaryDeformation.shaderGlobalTransform || host.layerTransform)
      ? {
          rest: host.rest,
          deformed: host.deformed,
          indices: host.hostIndices ?? host.indices,
          transform: host.layerTransform,
        }
      : null
  const originSample = mesh ? bindAttachmentMesh(mesh, x, y) : null
  const tangentSample = originSample ? offsetAttachmentMeshSample(originSample, 1, 0) : null
  const patch = mesh && originSample && !cutHost && host.source.role === 'back-hair' ? hairUnder(mesh, supported) : null
  return {
    hostName: host.source.name,
    hostSource: host.source,
    meshSamples:
      originSample && tangentSample ? [originSample, tangentSample] : undefined,
    ...(patch ? { patch } : {}),
    x,
    y,
    binding,
    origin: { x, y },
    tangent: { x: x + 1, y },
    ...(source.role === 'headwear' && host.source.role === 'back-hair' && overFrontHair(source, samples, hosts, readPixels)
      ? { coiffure: true }
      : {}),
  }
}

/** What a layer rides its hosts by. */
interface Rider {
  attachment?: Anime25DLayerAttachment | null
  neckwearBridge?: Anime25DNeckwearBridge | null
  surfaceContact?: SurfaceContact | null
}

/** Has `rider` read `host` by the vertices, and the mesh, it has now: they were others when it was bound on it. */
export function rideAnew(rider: Rider, host: AttachmentMesh & { hostIndices?: Uint16Array, layerTransform: Float32Array }): void {
  const mesh = { rest: host.rest, deformed: host.deformed, indices: host.hostIndices ?? host.indices, transform: host.layerTransform }
  for (const attachment of [rider.attachment, rider.neckwearBridge?.upper, rider.neckwearBridge?.lower]) {
    if (attachment?.meshSamples?.[0].mesh.transform !== host.layerTransform) continue
    const origin = bindAttachmentMesh(mesh, attachment.x, attachment.y)
    attachment.meshSamples = origin ? [origin, offsetAttachmentMeshSample(origin, 1, 0)] : undefined
  }
  // (A sleeve's contact is with a garment, whose mesh stays.)
  for (const sample of rider.surfaceContact?.samples ?? []) {
    if (sample?.mesh.transform === host.layerTransform) sample.mesh.deformed = host.deformed
  }
}

/** How many points across, and down, an ornament's hair is read at. */
const PATCH_POINTS = 5

/**
 * The hair an ornament lies on, as points evenly over what of it lies there. As
 * the head tilts, each lock of the back hair falls its own way: between two of
 * them the drawing shears, and a pixel across the anchor can stand upright
 * there while the hair about it has turned as the head has. An ornament is
 * wider than that and stiff, so it takes the turn of the whole.
 */
function hairUnder(mesh: AttachmentMesh, supported: readonly AttachmentSample[]): HairPatch | null {
  if (!supported.length) return null
  let left = Infinity
  let right = -Infinity
  let top = Infinity
  let bottom = -Infinity
  for (const { x, y } of supported) {
    left = Math.min(left, x)
    right = Math.max(right, x)
    top = Math.min(top, y)
    bottom = Math.max(bottom, y)
  }
  const samples: AttachmentMeshSample[] = []
  for (let row = 0; row < PATCH_POINTS; row++) {
    for (let column = 0; column < PATCH_POINTS; column++) {
      const x = left + ((right - left) * column) / (PATCH_POINTS - 1)
      const y = top + ((bottom - top) * row) / (PATCH_POINTS - 1)
      const sample = bindAttachmentMesh(mesh, x, y)
      if (sample) samples.push(sample)
    }
  }
  // Two rows and two columns at least, or it is no better than the one triangle.
  if (!samples.some(({ x }) => x !== samples[0].x) || !samples.some(({ y }) => y !== samples[0].y)) return null
  return { samples, points: samples.map(({ x, y }) => ({ x, y, toX: x, toY: y })) }
}

/** Least share of a head ornament lying on the front hair for it to be pinned on the head's side. */
const COIFFURE_OVER = 0.05

/**
 * A head ornament drawn over the front hair is pinned on the side of the head,
 * on hair that turns with it. One drawn behind the front hair sits in the back
 * hair, on a braid, a bun or a lock, and goes as that hair does.
 */
function overFrontHair(
  source: Anime25DPlaybackLayer,
  samples: readonly AttachmentSample[],
  hosts: readonly AttachmentHost[],
  readPixels: ReadAttachmentPixels | undefined,
): boolean {
  if (!readPixels || !samples.length) return false
  const drawn = (index: number) => hosts[index].source.z ?? index
  const own = hosts.findIndex((candidate) => candidate.source === source)
  if (own < 0) return false
  return hosts.some((candidate, index) => {
    if (candidate.source.role !== 'front-hair' || drawn(index) >= drawn(own)) return false
    const pixels = readPixels(candidate.source)
    return !!pixels && attachmentCoverage(samples, candidate.source, pixels) >= COIFFURE_OVER
  })
}

const coiffureMove: HeadTurnOffset = { x: 0, y: 0 }
const rearMove: HeadTurnOffset = { x: 0, y: 0 }

/**
 * A computed turn for an ornament pinned on the side of the head (coiffure).
 * Its host is the back hair, which below the skull's widest row is the back
 * of the ball and stays behind the outline as the head turns, so the
 * ornament would be left where it was while the head turned under it. It
 * goes across as the coiffure's surface does instead; the back hair still
 * carries its sway and its nod. A keyed ornament takes its own keys.
 */
export function carryWithCoiffure(
  attachment: Readonly<Anime25DLayerAttachment>,
  turn: Readonly<HeadTurn> | null | undefined,
  output: Float32Array,
): void {
  if (!attachment.coiffure || !turn?.active || turn.sine === 0) return
  // Both on the full crown, so their nods match and only the turn across differs.
  headTurnOffset(turn, attachment.x, attachment.y, 'front-hair', 0, 1, coiffureMove)
  headTurnOffset(turn, attachment.x, attachment.y, 'back-hair', 0, 1, rearMove)
  output[6] += coiffureMove.x - rearMove.x
  output[7] += coiffureMove.y - rearMove.y
}

const nearness = { scale: 1, x: 0, y: 0 }

/**
 * A standing figure leaning toward the viewer or away shows what it carries
 * nearer or further (figurePitch). An attachment is placed by a point of its
 * host and drawn rigid, so it takes its host's size there, about that point:
 * left as drawn, an earring or a hair clip would stay small on a head grown a fifth.
 * For its transform once everything else (its swing, its bend) has been done.
 */
export function leanAnime25DAttachment(
  attachment: Readonly<Pick<Anime25DLayerAttachment, 'x' | 'y' | 'binding'>>,
  frame: Readonly<Anime25DSecondaryDeformationFrame>,
  m: Float32Array,
): void {
  const pitch = frame.figure?.pitch
  const binding = attachment.binding.figurePitch
  if (!pitch?.active || !binding) return
  const { x, y } = attachment
  const scale = pitch.carryAt(binding, x, y, nearness).scale
  const atX = m[0] * x + m[3] * y + m[6]
  const atY = m[1] * x + m[4] * y + m[7]
  m[0] *= scale; m[1] *= scale
  m[3] *= scale; m[4] *= scale
  m[6] = atX - (m[0] * x + m[3] * y)
  m[7] = atY - (m[1] * x + m[4] * y)
}

const patchPoint = { x: 0, y: 0 }
const patchTurn = { cosine: 1, sine: 0 }

/** The tangent (or the hair under it) carries rotation, but never scale/shear. */
export function writeAnime25DAttachmentTransform(
  attachment: Anime25DLayerAttachment,
  frame: Readonly<Anime25DSecondaryDeformationFrame>,
  output: Float32Array,
): void {
  const { x, y, origin, tangent, binding } = attachment
  origin.x = x
  origin.y = y
  tangent.x = x + 1
  tangent.y = y
  if (attachment.meshSamples) {
    sampleAttachmentMesh(attachment.meshSamples[0], origin)
    sampleAttachmentMesh(attachment.meshSamples[1], tangent)
  } else {
    deformAnime25DSecondaryPoint(origin, x, y, 0, binding, frame)
    deformAnime25DSecondaryPoint(tangent, x + 1, y, 1, binding, frame)
  }
  const dx = tangent.x - origin.x
  const dy = tangent.y - origin.y
  const length = Math.hypot(dx, dy)
  let cosine = length > 1e-6 ? dx / length : 1
  let sine = length > 1e-6 ? dy / length : 0
  if (attachment.patch) {
    const { samples, points } = attachment.patch
    for (let i = 0; i < samples.length; i++) {
      sampleAttachmentMesh(samples[i], patchPoint)
      points[i].toX = patchPoint.x
      points[i].toY = patchPoint.y
    }
    turnOf(points, patchTurn)
    cosine = patchTurn.cosine
    sine = patchTurn.sine
  }
  output[0] = cosine
  output[1] = sine
  output[2] = 0
  output[3] = -sine
  output[4] = cosine
  output[5] = 0
  output[6] = origin.x - cosine * x + sine * y
  output[7] = origin.y - sine * x - cosine * y
  output[8] = 1
}
