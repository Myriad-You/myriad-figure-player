import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Anime25DOwnTexture, Anime25DRenderableLayer } from '../render/renderer'
import type { IndexedDeformableMesh } from '../render/webglRuntime'
import type { AccessoryGlintSpot, MeshPlace } from './accessoryGlintSpots'
import { figureLightRandom } from '../light/light'
import { createPixelTexture } from '../render/pixelTexture'
import { createIndexedDeformableMesh, disposeIndexedDeformableMesh } from '../render/webglRuntime'
import { placeInMesh, pointAt } from './accessoryGlintSpots'

/**
 * Jewellery catching the light: now and then one of the highlights painted on
 * an earring, a hair ornament or a necklace (accessoryGlintSpots) flares into
 * a small four-pointed star and fades, the キラッ of a drawn gem. It glints
 * as the piece moves (the head turning, the earring swinging), as a real
 * reflection sweeps across it, and once in a while when she is still. Two
 * at most glint at once across the figure, one starting a moment after the
 * other.
 *
 * The star is a small quad drawn right after its piece (a follower), placed
 * each frame where the highlight is on the piece's deformed mesh and carried
 * by the piece's own transform, so it swings, turns and fades with it, goes
 * behind the face with it, and whatever is drawn over the piece covers it.
 * Nothing is drawn while no piece glints.
 */

/** A glint's course, in seconds: up quickly, held a moment, then fading as it shrinks. */
const RISE = 0.09
const HOLD = 0.05
const FALL = 0.31
const DURATION = RISE + HOLD + FALL
/** Its brightest, and its size rising from and falling to these shares of its full size. */
const PEAK = 0.9
const START_SIZE = 0.4
const END_SIZE = 0.7
/** Its rays' half length: this many times the highlight's radius, within these shares of the face's width. */
const REACH = 6
const MIN_REACH = 0.04
const MAX_REACH = 0.08
/** A glint takes this much of its highlight's own colour; the rest is white. */
const TINT = 0.3
/** When she is still, one of her pieces glints every this many seconds, at random between them; the first a little sooner. */
const IDLE_MIN = 6
const IDLE_MAX = 14
const FIRST_MIN = 3
const FIRST_MAX = 8
/**
 * Across the figure, at most this many glints in a burst, and one more for
 * each this many seconds since: a long turn of the head is not a shower.
 */
const BUDGET = 3
const REFILL = 6
/**
 * Moving a face's width sweeps the light this many times across a piece, but
 * only what moves faster than this many face widths a second: the breath,
 * the sway and the hair's wind keep everything stirring a little, and only a
 * turn of the head or a swing of the piece is a sweep.
 */
const SWEEP = 10
const SWEEP_FLOOR = 0.04
/** ...but a piece glints again only after this long, and a glint waits this long after another starts. */
const COOLDOWN = 1.5
const STAGGER = 0.4
/** At most this many at once across the figure. */
const MAX_AT_ONCE = 2
/** A move this large in one frame (a share of the face's width) is a jump, not motion. */
const JUMP = 0.5
/** The star texture's size, in pixels. */
const STAR_SIZE = 64

interface GlintSpotOnMesh {
  spot: AccessoryGlintSpot
  place: MeshPlace
  /** The light's colour times the piece's: (1 − TINT) white and TINT its own. */
  tint: [number, number, number]
}

interface GlintPiece {
  layer: Anime25DGpuLayer
  /** The mesh its spots are placed in: a preview may give the layer another (editChains.ts). */
  rest: Float32Array
  spots: GlintSpotOnMesh[]
  random: () => number
  mesh: IndexedDeformableMesh
  positions: Float32Array
  follower: Anime25DRenderableLayer
  multiply: Float32Array
  sweep: number
  last: { x: number, y: number } | null
  cooldownUntil: number
  glint: { spot: GlintSpotOnMesh, start: number } | null
}

/** How bright and how large a glint `elapsed` seconds into it is: 0 before and after. */
export function glintEnvelope(elapsed: number): { strength: number, size: number } {
  if (!(elapsed >= 0) || elapsed >= DURATION) return { strength: 0, size: 0 }
  if (elapsed < RISE) {
    const k = elapsed / RISE
    const eased = 1 - (1 - k) * (1 - k)
    return { strength: PEAK * eased, size: START_SIZE + (1 - START_SIZE) * eased }
  }
  if (elapsed < RISE + HOLD) return { strength: PEAK, size: 1 }
  const k = (elapsed - RISE - HOLD) / FALL
  return { strength: PEAK * (1 - k) * (1 - k), size: 1 - (1 - END_SIZE) * k }
}

/** The star a glint draws, premultiplied white: a soft core, a halo, a long upright ray and a shorter level one. */
export function glintStarPixels(size = STAR_SIZE): Uint8Array {
  const pixels = new Uint8Array(size * size * 4)
  for (let y = 0; y < size; y += 1) {
    for (let x = 0; x < size; x += 1) {
      const u = ((x + 0.5) / size) * 2 - 1
      const v = ((y + 0.5) / size) * 2 - 1
      const r2 = u * u + v * v
      const core = Math.exp(-r2 / (2 * 0.12 * 0.12))
      const halo = 0.25 * Math.exp(-r2 / (2 * 0.3 * 0.3))
      const ray = (across: number, along: number, length: number) => {
        const t = Math.abs(along) / length
        if (t >= 1) return 0
        const width = Math.max(0.006, 0.07 * (1 - t))
        return Math.exp(-((across / width) ** 2)) * (1 - t) ** 1.2
      }
      const value = Math.min(1, core + halo + Math.max(ray(u, v, 1), ray(v, u, 0.6)))
      const level = Math.round(value * 255)
      pixels.set([level, level, level, level], (y * size + x) * 4)
    }
  }
  return pixels
}

/** Finds the piece's spots in the mesh its layer has now. */
function placeAnew(piece: GlintPiece): void {
  const { layer: { rest, indices }, spots } = piece
  for (const at of spots) at.place = placeInMesh(rest, indices, at.spot.x, at.spot.y) ?? at.place
  piece.rest = rest
}

/** A seed of its own for each piece, from its name: the same glints every time it is played. */
function seedOf(name: string): number {
  let hash = 0x811C9DC5
  for (let index = 0; index < name.length; index += 1) hash = Math.imul(hash ^ name.charCodeAt(index), 0x01000193)
  return hash | 0
}

export class Anime25DAccessoryGlints {
  private readonly pieces: GlintPiece[] = []
  private readonly star: Anime25DOwnTexture | null = null
  private lastStart = -Infinity
  private lastTime: number | null = null
  private budget = BUDGET
  private nextIdle = Infinity
  private random: () => number = () => 0
  private readonly point = { x: 0, y: 0 }

  constructor(
    private readonly gl: WebGL2RenderingContext,
    program: WebGLProgram,
    layers: readonly Anime25DGpuLayer[],
    private readonly faceWidth: number,
  ) {
    const shining = layers.filter((layer) => layer.glintSpots?.length && layer.vao && !layer.ownTexture)
    if (shining.length === 0 || !(faceWidth > 0)) return
    try {
      this.star = { texture: createPixelTexture(gl, STAR_SIZE, STAR_SIZE, glintStarPixels()), uv: [0, 0, 1, 1] }
      for (const layer of shining) {
        const spots = layer.glintSpots!.flatMap((spot) => {
          const place = placeInMesh(layer.rest, layer.indices, spot.x, spot.y)
          if (!place) return []
          const tint = spot.color.map((channel) => 1 - TINT + TINT * channel) as [number, number, number]
          return [{ spot, place, tint }]
        })
        if (spots.length === 0) continue
        const { atlas } = layer.source
        const positions = new Float32Array(8)
        const uvs = Float32Array.of(
          atlas.x, atlas.y, atlas.x + atlas.w, atlas.y,
          atlas.x, atlas.y + atlas.h, atlas.x + atlas.w, atlas.y + atlas.h,
        )
        const mesh = createIndexedDeformableMesh(gl, program, positions, uvs, Uint16Array.of(0, 1, 2, 2, 1, 3))
        const multiply = new Float32Array(3)
        const random = figureLightRandom(seedOf(layer.source.name))
        this.pieces.push({
          layer,
          rest: layer.rest,
          spots,
          random,
          mesh,
          positions,
          multiply,
          follower: {
            source: layer.source,
            packageName: layer.packageName,
            vao: mesh.vao,
            indexCount: 6,
            layerTransform: layer.layerTransform,
            frameOpacity: 0,
            frameMultiply: multiply,
            renderKind: 'ordinary',
            retainWhenHidden: false,
            cryDirection: 0,
            ownTexture: this.star,
            follows: true,
          },
          sweep: random(),
          last: null,
          cooldownUntil: 0,
          glint: null,
        })
      }
      this.random = figureLightRandom(seedOf(this.pieces.map((piece) => piece.layer.source.name).join('\n')))
    } catch (error) {
      this.dispose()
      throw error
    }
  }

  /** Whether any piece of this figure can glint. */
  get shining(): boolean {
    return this.pieces.length > 0
  }

  /**
   * Moves the glints on to `time` (the figure's own seconds), once the layers
   * are deformed for it and before they are drawn: starts the ones due,
   * places and fades the ones under way, and sets them as their pieces'
   * followers while they show.
   */
  update(time: number): void {
    if (!Number.isFinite(time)) return
    for (const piece of this.pieces) {
      if (piece.rest !== piece.layer.rest) placeAnew(piece)
    }
    // The figure's clock goes on across outfits: the first glint is timed from the first frame drawn with these.
    if (this.lastTime === null || time < this.lastTime) {
      this.lastTime = time
      this.budget = BUDGET
      this.nextIdle = time + FIRST_MIN + (FIRST_MAX - FIRST_MIN) * this.random()
      this.lastStart = -Infinity
      for (const piece of this.pieces) {
        piece.glint = null
        piece.cooldownUntil = time
        piece.last = null
      }
    }
    const dt = time - this.lastTime
    this.lastTime = time
    this.budget = Math.min(BUDGET, this.budget + dt / REFILL)
    let showing = 0
    for (const piece of this.pieces) {
      if (piece.glint && time - piece.glint.start >= DURATION) piece.glint = null
      if (piece.glint) showing += 1
    }
    const ready = (piece: GlintPiece) => !piece.glint && time >= piece.cooldownUntil && piece.layer.frameOpacity > 0.05
    const room = () => showing < MAX_AT_ONCE && time - this.lastStart >= STAGGER && this.budget >= 1
    const start = (piece: GlintPiece) => {
      piece.glint = { spot: this.pick(piece), start: time }
      piece.cooldownUntil = time + COOLDOWN
      this.lastStart = time
      this.budget -= 1
      showing += 1
    }
    for (const piece of this.pieces) {
      piece.sweep += Math.max(0, this.movement(piece) - SWEEP_FLOOR * dt) * SWEEP
      if (piece.sweep < 1) continue
      piece.sweep -= Math.floor(piece.sweep)
      if (ready(piece) && room()) start(piece)
    }
    if (time >= this.nextIdle) {
      const candidates = room() ? this.pieces.filter(ready) : []
      if (candidates.length > 0) {
        start(this.pickPiece(candidates))
        this.nextIdle = time + IDLE_MIN + (IDLE_MAX - IDLE_MIN) * this.random()
      }
      else {
        this.nextIdle = time + STAGGER
      }
    }
    for (const piece of this.pieces) this.present(piece, time)
  }

  /** One of the pieces, the one with the stronger highlight more often. */
  private pickPiece(pieces: readonly GlintPiece[]): GlintPiece {
    const total = pieces.reduce((sum, piece) => sum + piece.spots[0]!.spot.score, 0)
    let left = this.random() * total
    for (const piece of pieces) {
      left -= piece.spots[0]!.spot.score
      if (left <= 0) return piece
    }
    return pieces[0]!
  }

  /** How far the piece's first highlight moved since the last frame, as a share of the face's width. */
  private movement(piece: GlintPiece): number {
    const { layer } = piece
    const at = pointAt(layer.deformed, layer.indices, piece.spots[0]!.place, this.point)
    const m = layer.layerTransform
    const x = m[0]! * at.x + m[3]! * at.y + m[6]!
    const y = m[1]! * at.x + m[4]! * at.y + m[7]!
    const last = piece.last
    piece.last = { x, y }
    if (!last) return 0
    const moved = Math.hypot(x - last.x, y - last.y) / this.faceWidth
    return moved < JUMP && Number.isFinite(moved) ? moved : 0
  }

  /** One of the piece's highlights, the stronger more often. */
  private pick(piece: GlintPiece): GlintSpotOnMesh {
    const total = piece.spots.reduce((sum, { spot }) => sum + spot.score, 0)
    let left = piece.random() * total
    for (const spot of piece.spots) {
      left -= spot.spot.score
      if (left <= 0) return spot
    }
    return piece.spots[0]!
  }

  private present(piece: GlintPiece, time: number): void {
    const { layer, follower } = piece
    const ours = layer.followers === undefined || layer.followers.includes(follower)
    const { strength, size } = piece.glint ? glintEnvelope(time - piece.glint.start) : { strength: 0, size: 0 }
    if (!piece.glint || strength <= 0 || !ours) {
      if (ours && layer.followers) layer.followers = undefined
      return
    }
    const { spot, place, tint } = piece.glint.spot
    const reach = Math.min(MAX_REACH * this.faceWidth, Math.max(MIN_REACH * this.faceWidth, REACH * spot.radius)) * size
    const at = pointAt(layer.deformed, layer.indices, place, this.point)
    const p = piece.positions
    p[0] = at.x - reach
    p[1] = at.y - reach
    p[2] = at.x + reach
    p[3] = at.y - reach
    p[4] = at.x - reach
    p[5] = at.y + reach
    p[6] = at.x + reach
    p[7] = at.y + reach
    const gl = this.gl
    gl.bindBuffer(gl.ARRAY_BUFFER, piece.mesh.positionBuffer)
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, p)
    const host = layer.frameMultiply
    for (let channel = 0; channel < 3; channel += 1) piece.multiply[channel] = tint[channel]! * (host ? host[channel]! : 1)
    follower.frameOpacity = strength * layer.frameOpacity
    follower.behindFace = layer.behindFace
    follower.layerTransform = layer.layerTransform
    layer.followers = [follower]
  }

  dispose(): void {
    for (const piece of this.pieces) {
      if (piece.layer.followers?.includes(piece.follower)) piece.layer.followers = undefined
      disposeIndexedDeformableMesh(this.gl, piece.mesh)
    }
    this.pieces.length = 0
    if (this.star) this.gl.deleteTexture(this.star.texture)
  }
}
