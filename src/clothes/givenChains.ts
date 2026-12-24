import type { Anime25DPart, Anime25DPartProfile, Anime25DPlaybackLayer } from '../package/types'
import { GARMENT_MESH_ROLES } from '../mesh/layerGrid'
import { isAnime25DRigidAttachment } from '../package/anime25dLayerSemantics'
import { cutFrom } from './partSplit'

/**
 * The chains of joints a package gives a part (docs/format.md §5.10 `chains`), in place of those the player would work
 * out for it: which layers take them, and how their vertices follow them. The swing itself is piecePhysics.ts's.
 */
export type GivenChains = ReadonlyArray<ReadonlyArray<readonly [number, number]>>

/** The most chains a part has, and joints a chain. */
export const MAX_PART_CHAINS = 8
export const MAX_CHAIN_JOINTS = 16
/** What is worn is meshed for its chains with at least this many cells along its longer side (chainCells). */
const CHAIN_CELLS = 16
/** Across a chain's bend a vertex follows every segment about as near as the nearest: this share further off, and a pixel. */
const BEND_REACH = 0.5
/** A chain over about three times as far off as the nearest has no say in a vertex. */
const FAR_SHARE = 0.1
/** A joint is told apart from the one before it as if at least this share of its chain's length further along. */
const LEAST_STEP = 0.02

/** Whether a layer's part may be given chains: a piece of a split garment, or what is worn or held. */
export function takesChains(source: Readonly<Anime25DPlaybackLayer>): boolean {
  return isGarmentPiece(source) || isWorn(source)
}

/** A piece of a split garment: its mesh deforms with the body, and it swings over that. */
export function isGarmentPiece(source: Readonly<Anime25DPlaybackLayer>): boolean {
  return GARMENT_MESH_ROLES.has(source.role) && typeof source.piece === 'string' && source.piece.includes(':')
}

function isWorn(source: Readonly<Anime25DPlaybackLayer>): boolean {
  return isAnime25DRigidAttachment(source) && !source.fade && cutFrom(source) === undefined
}

/**
 * The part whose chains `source` swings by, and those of them that are its own: null for a layer that takes none or is
 * given none. `name` is the package's name for it. Of a pair in one layer drawn as two halves, each takes the chains
 * on its side of where they part.
 */
export function givenChainsOf(source: Readonly<Anime25DPlaybackLayer>, name: string, profile: Readonly<Anime25DPartProfile> | undefined): { part: Anime25DPart, chains: GivenChains } | null {
  if (!takesChains(source)) return null
  const part = profile?.parts.find(p => p.layer === name && p.separate && p.chains !== undefined)
  if (!part) return null
  const all = part.chains!.map(({ joints }) => joints)
  const chains = source.name === name || !source.side
    ? all
    : all.filter((joints) => {
        const middle = joints.reduce((sum, [x]) => sum + x, 0) / joints.length
        return source.side === 'L' ? middle < source.x + source.w : middle >= source.x
      })
  return chains.length ? { part, chains } : null
}

/** The least cells each way a worn layer's mesh needs to bend by chains (LayerBindingInput.leastCells). */
export function chainCells(source: Readonly<{ w: number, h: number }>): [cols: number, rows: number] {
  const cell = Math.max(source.w, source.h, 1) / CHAIN_CELLS
  return [Math.max(2, Math.ceil(source.w / cell)), Math.max(2, Math.ceil(source.h / cell))]
}

/** The worn layers a package gives chains, and the cells they need for them. */
export function chainedCells(layers: readonly Anime25DPlaybackLayer[], profile: Readonly<Anime25DPartProfile> | undefined): ReadonlyMap<string, [number, number]> {
  const cells = new Map<string, [number, number]>()
  if (!profile?.parts.some(part => part.chains)) return cells
  for (const layer of layers) { if (isWorn(layer) && givenChainsOf(layer, layer.name, profile)) cells.set(layer.name, chainCells(layer))
}
  return cells
}

/**
 * The profile with `chains` as the ones `layer`'s part swings by, or with none (null): the player's own again. A layer
 * with no part drawn alone in it is given one, of soft cloth (metal, at the ear): the `chain` step's, as it is saved.
 */
export function withChains(profile: Readonly<Anime25DPartProfile> | undefined, layer: Readonly<Anime25DPlaybackLayer>, chains: GivenChains | null): Anime25DPartProfile | undefined {
  const parts = profile?.parts ?? []
  const alone = (part: Readonly<Anime25DPart>) => part.layer === layer.name && part.separate
  if (!chains) return profile && { ...profile, parts: parts.map((part) => { const { chains: _, ...rest } = part; return alone(part) ? rest : part }) }
  const given = { chains: chains.map(joints => ({ joints: joints.map(([x, y]): [number, number] => [x, y]) })) }
  // The one that has them; else the one that moves; else the first.
  const own = parts.find(part => alone(part) && part.chains) ?? parts.find(part => alone(part) && part.motion !== 'rigid') ?? parts.find(alone)
  if (own) {
    const { chains: _, ...rest } = own
    return { ...profile!, parts: parts.map(part => part === own ? { ...rest, ...given } : part) }
  }
  const earring = layer.role === 'earwear'
  const added: Anime25DPart = {
    name: layer.name.slice(layer.name.indexOf(':') + 1),
    layer: layer.name,
    separate: true,
    box: [layer.x, layer.y, layer.x + layer.w, layer.y + layer.h],
    anchor: [...given.chains[0]!.joints[0]!],
    bone: layer.group === 'head' ? 'head' : 'chest',
    motion: earring ? 'dangle' : 'flutter',
    material: earring ? 'metal' : 'ribbon',
    stiffness: 0.3,
    weight: 0.3,
    ...given,
  }
  return { version: 1, source: profile?.source ?? 'none', parts: [...parts, added] }
}

/** Whether chains are ones a part may have (docs/format.md §5.10): their numbers, and every joint on or about the canvas. */
export function areChains(chains: unknown): chains is GivenChains {
  const list = (value: unknown, least: number, most: number): value is unknown[] => Array.isArray(value) && value.length >= least && value.length <= most
  return list(chains, 1, MAX_PART_CHAINS) && Array.from(chains).every(joints =>
    list(joints, 2, MAX_CHAIN_JOINTS) && Array.from(joints).every(joint =>
      Array.isArray(joint) && joint.length === 2 && Array.from(joint).every(value => Number.isFinite(value) && Math.abs(value as number) <= 16_384)))
}

/**
 * How far along a chain each joint is, from 0 at its root to 1 at its tip, and its length: along its own line, however
 * it winds. Joints drawn on one another still come one after the other.
 */
export function alongChain(joints: ReadonlyArray<readonly [number, number]>): { along: number[], length: number } {
  const steps = joints.map(([x, y], i) => i ? Math.sqrt((x - joints[i - 1]![0]) ** 2 + (y - joints[i - 1]![1]) ** 2) : 0)
  const length = steps.reduce((sum, step) => sum + step, 0)
  const least = Math.max(1e-3, LEAST_STEP * length)
  const at: number[] = [0]
  for (let i = 1; i < joints.length; i++) at.push(at[i - 1]! + Math.max(least, steps[i]!))
  return { along: at.map(value => value / at[at.length - 1]!), length }
}

/** How each vertex follows the joints: `share[i]` of joint `joint[i]`, numbered through the chains, for `i` from `start[v]` to `start[v + 1]`. */
export interface ChainWeights { start: Int32Array, joint: Uint8Array, share: Float32Array }

/**
 * Each vertex goes as its nearest place on the nearest chain does: what is past a root, or beside it, is held with it.
 * Where another segment is about as near (inside a bend) or another chain (between two tails), it goes partly with that
 * too, by how near each is, so nothing parts or folds from one to the next. (A chain doubled back close beside itself,
 * or drawn over another, asks two ways of the same cloth: thrown hard, some of it folds there.)
 */
export function chainWeights(chains: GivenChains, rest: Float32Array): ChainWeights {
  const first: number[] = []
  let total = 0
  for (const joints of chains) { first.push(total); total += joints.length }
  const start = new Int32Array(rest.length / 2 + 1)
  const joint: number[] = []
  const share: number[] = []
  const shares = new Float64Array(total)
  for (let v = 0; v < rest.length / 2; v++) {
    shares.fill(0)
    const reached = chains.map(joints => nearSegments(joints, rest[v * 2]!, rest[v * 2 + 1]!))
    const nearest = Math.min(...reached.map(({ distance }) => distance))
    const says = reached.map(({ distance }) => Math.max(0, ((nearest + 1) / (distance + 1)) ** 2 - FAR_SHARE))
    const said = says.reduce((sum, value) => sum + value, 0)
    reached.forEach(({ segments }, c) => {
      for (const { segment, t, weight } of segments) {
        const own = weight * says[c]! / said
        shares[first[c]! + segment] += own * (1 - t)
        shares[first[c]! + segment + 1] += own * t
      }
    })
    // (A root does not swing: its share says only that the vertex is held.)
    for (const [index, value] of shares.entries()) {
      if (value > 0 && !first.includes(index)) { joint.push(index); share.push(value) }
    }
    start[v + 1] = joint.length
  }
  return { start, joint: Uint8Array.from(joint), share: Float32Array.from(share) }
}

/** How far a point is from a chain, and the segments it is about nearest to, with how much each has of it (together 1). */
function nearSegments(joints: ReadonlyArray<readonly [number, number]>, x: number, y: number): { distance: number, segments: Array<{ segment: number, t: number, weight: number }> } {
  const reached = joints.slice(1).map(([x1, y1], segment) => {
    const [x0, y0] = joints[segment]!
    const ex = x1 - x0; const ey = y1 - y0
    const t = Math.max(0, Math.min(1, ((x - x0) * ex + (y - y0) * ey) / (ex * ex + ey * ey || 1)))
    return { segment, t, distance: Math.sqrt((x - x0 - t * ex) ** 2 + (y - y0 - t * ey) ** 2) }
  })
  const distance = Math.min(...reached.map(at => at.distance))
  const band = BEND_REACH * distance + 1
  const segments = reached.map(at => ({ segment: at.segment, t: at.t, weight: Math.max(0, 1 - (at.distance - distance) / band) ** 2 }))
  const sum = segments.reduce((all, { weight }) => all + weight, 0)
  return { distance, segments: segments.filter(({ weight }) => weight > 0).map(at => ({ ...at, weight: at.weight / sum })) }
}
