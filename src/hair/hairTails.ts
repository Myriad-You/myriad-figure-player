import type { Anime25DTail } from '../package/types'
import type { HairBetween } from './hairSurface'

/**
 * Hair tied in tails trails a turning head, where the package says which hair is (`tails` of a layer of rear hair,
 * docs/format.md §5.3.8). Its strands swing with where the head is carried (hairChain.ts), and a turn hardly carries the
 * ties: the tails stayed all but still in a quick turn. So a turn also bends them, the further down the more, away from
 * the way the head turns, and spreads their ends a little. Nothing is kept of it once she is still.
 */
export interface HairTails {
  readonly tails: readonly HairTail[]
  /** Where the swing has followed the head's turn to: how far it is behind it, and how fast it goes (turn per second). */
  turn: number
  lag: number
  speed: number
  placed: boolean
}

interface HairTail {
  /** Which way it hangs, a unit long, how long its bend is, and how wide it is. */
  readonly alongX: number
  readonly alongY: number
  readonly length: number
  readonly width: number
  /** The most its end bends, radians: toward the picture's right for one hanging down, back for one that stands up. */
  readonly bend: number
  /** Its vertices, and how much of the bend each takes. */
  readonly vertices: Uint16Array
  readonly share: Float64Array
  /** How far down the tail each lies (0 at the tie, 1 at the end), how far beside its middle line (canvas pixels, to the right of one hanging down), and how much it spreads. */
  readonly down: Float64Array
  readonly beside: Float64Array
  readonly spread: Float64Array
  /** The vertices about its tie, by which its turn with the head is read, and their mean at rest. */
  readonly about: Uint16Array
  readonly aboutX: number
  readonly aboutY: number
}

/** The most tails a layer has. */
export const MAX_TAILS = 8
/** Its bend runs on past the tip it is given by this much of its length: hair spreads as it hangs, past its middle's end. */
const REACH = 1.25
/** How far about the tie its turn with the head is read, as a share of its length. */
const ABOUT = 0.55
/** The swing follows the turn as a spring of this frequency (rad/s) and damping ratio: past its rest once, slightly. */
const FOLLOW = 14
const FOLLOW_DAMPING = 0.75
/** The turn's speed at which the swing nears its most, and how much further than asked it goes before it is held there. */
const FULL_SPEED = 4
const DRIVE = 1.5
/** The most the end of a tail hanging straight down bends, radians, and the most its edge spreads, as a share of its width or its length, the less. */
const BEND = 0.46
const SPREAD = 0.09
/** Hair beside the tail goes with it less and less, none of it this many widths past its edge: loose hair beside it does not tear off or fold. */
const FADE = 1.5
/** So that it does not, the end of a long thin tail swings no further than about this share of its width. */
const ROOM = 0.5
/** Nor does a tail wide for its length bend more than this, radians, for each time its bend is as long as it is wide: its edges would cross. */
const WIDE = 0.44
/** The shortest and the narrowest a tail is, canvas pixels, and how often what is looked at about its tie is doubled. */
const LEAST = 1
const DOUBLINGS = 32
/** Pieces the bend down a tail is summed in. */
const PIECES = 32
const STILL = 1e-5

/** Whether tails are ones a layer may have (docs/format.md §5.3.8). Where they lie is not checked against the layer. */
export function areTails(value: unknown): value is Anime25DTail[] {
  const coordinate = (v: unknown) => Number.isFinite(v) && Math.abs(v as number) <= 16_384
  const point = (v: unknown): v is [number, number] => Array.isArray(v) && v.length === 2 && Array.from(v).every(coordinate)
  return Array.isArray(value) && value.length >= 1 && value.length <= MAX_TAILS && Array.from(value).every((tail) => {
    if (typeof tail !== 'object' || tail === null || Array.isArray(tail)) return false
    const { tie, tip, width } = tail as Record<string, unknown>
    return point(tie) && point(tip) && lengthOf(tie, tip) >= LEAST && coordinate(width) && (width as number) >= LEAST
  })
}

function lengthOf(tie: readonly number[], tip: readonly number[]): number {
  const x = tip[0]! - tie[0]!
  const y = tip[1]! - tie[1]!
  return Math.sqrt(x * x + y * y)
}

/** The tails of a layer of rear hair as its vertices follow them; one with no hair of the layer in its reach is left out. */
export function bindHairTails(
  rest: Float32Array,
  tails: readonly Readonly<Anime25DTail>[] | undefined,
  /** What lies between the cells the hair swings by, which `carryHairBetween` bends with them. */
  between: HairBetween | null = null,
): HairTails | null {
  if (!tails) return null
  const bound = tails.map(tail => bindTail(rest, tail, between?.is)).filter(tail => tail !== null)
  // Hair in the reach of several goes partly with each, together as far as with the one it goes with most.
  const sum = new Float64Array(rest.length / 2)
  const most = new Float64Array(rest.length / 2)
  for (const tail of bound) {
    tail.vertices.forEach((v, i) => {
      sum[v]! += tail.share[i]!
      most[v] = Math.max(most[v]!, tail.share[i]!)
    })
  }
  for (const tail of bound) tail.vertices.forEach((v, i) => { tail.share[i]! *= most[v]! / sum[v]! })
  return bound.length ? { tails: bound, turn: 0, lag: 0, speed: 0, placed: false } : null
}

function bindTail(rest: Float32Array, { tie, tip, width }: Readonly<Anime25DTail>, between: Uint8Array | undefined): HairTail | null {
  const [tieX, tieY] = tie
  const given = lengthOf(tie, tip)
  if (!(given >= LEAST && width >= LEAST)) return null
  const alongX = (tip[0] - tieX) / given
  const alongY = (tip[1] - tieY) / given
  const length = REACH * given
  const vertices: number[] = []
  const share: number[] = []
  const down: number[] = []
  const beside: number[] = []
  const spread: number[] = []
  const swung: number[] = []
  for (let v = 0; v < rest.length / 2; v++) {
    if (between?.[v]) continue
    swung.push(v)
    const x = rest[v * 2]! - tieX
    const y = rest[v * 2 + 1]! - tieY
    const far = (x * alongX + y * alongY) / length
    const off = x * alongY - y * alongX
    // Hair by the tie, over it, and well beside the tail or below its end stays as it is.
    const own = smooth((far - 0.12) / 0.38) * ramp((width * (0.5 + FADE) - Math.abs(off)) / (width * FADE)) * ramp(1 - (far - 1) * length / (width * FADE))
    if (own <= 0) continue
    vertices.push(v)
    share.push(own)
    down.push(Math.min(1, far))
    // (Past its edge, hair goes the way the edge goes.)
    const across = Math.max(-1, Math.min(1, off / (width / 2)))
    beside.push(across * width / 2)
    spread.push(across * smooth((far - 0.1) / 0.5) * Math.min(1, far))
  }
  // As far about the tie as takes in four vertices, however coarse the mesh.
  let about: number[] = []
  for (let reach = ABOUT * given, n = 0; about.length < Math.min(4, swung.length); reach *= 2, n++) {
    if (n === DOUBLINGS) return null
    about = swung.filter(v => lengthOf(tie, [rest[v * 2]!, rest[v * 2 + 1]!]) < reach)
  }
  if (!vertices.length || about.length < 2) return null
  const mean = (axis: 0 | 1) => about.reduce((sum, v) => sum + rest[v * 2 + axis]!, 0) / about.length
  return {
    alongX, alongY, length, width, bend: Math.min(BEND, ROOM * width / (length / 2), WIDE * length / width) * alongY,
    vertices: Uint16Array.from(vertices), share: Float64Array.from(share),
    down: Float64Array.from(down), beside: Float64Array.from(beside), spread: Float64Array.from(spread),
    about: Uint16Array.from(about), aboutX: mean(0), aboutY: mean(1),
  }
}

/**
 * Follows the head's turn (`headYaw`) over `elapsed` seconds. What is followed is where the head is, not how fast it
 * went since the last frame, and each step is exact: the same turn swings them alike at any frame rate, and over a
 * dropped frame.
 */
export function stepHairTails(state: HairTails, turn: number, elapsed: number, swinging: boolean): void {
  if (!Number.isFinite(turn) || !Number.isFinite(elapsed) || elapsed <= 0) return
  if (!swinging || !state.placed) {
    state.turn = turn
    state.lag = 0
    state.speed = 0
    state.placed = swinging
    return
  }
  const pace = (turn - state.turn) / elapsed
  state.turn = turn
  // Behind a head turning evenly by `behind`, and swinging about there.
  const behind = -2 * FOLLOW_DAMPING * pace / FOLLOW
  const decay = FOLLOW_DAMPING * FOLLOW
  const beat = FOLLOW * Math.sqrt(1 - FOLLOW_DAMPING * FOLLOW_DAMPING)
  const left = Math.exp(-decay * elapsed)
  const cosine = Math.cos(beat * elapsed)
  const sine = Math.sin(beat * elapsed) / beat
  const lag = state.lag - behind
  const speed = state.speed - pace
  state.lag = behind + left * (lag * (cosine + decay * sine) + speed * sine)
  state.speed = pace + left * (speed * (cosine - decay * sine) - lag * FOLLOW * FOLLOW * sine)
  if (pace === 0 && Math.abs(state.lag) < STILL && Math.abs(state.speed) < STILL) {
    state.lag = 0
    state.speed = 0
  }
}

/** How far the tails swing now, −1 (toward the picture's left) … 1. */
export function hairTailSwing(state: Readonly<HairTails>, amplitude: number): number {
  if (state.speed === 0) return 0
  return Math.max(-1, Math.min(1, -DRIVE * Math.tanh(state.speed / FULL_SPEED) * amplitude))
}

const bentX = new Float64Array(PIECES + 1)
const bentY = new Float64Array(PIECES + 1)

/** Bends the tails of a layer of rear hair's swung vertices (`candidate`), turned as the head has turned its hair (`base`). */
export function bendHairTails(
  state: Readonly<HairTails>,
  rest: Float32Array,
  base: Float32Array,
  candidate: Float32Array,
  amplitude: number,
): void {
  const swing = hairTailSwing(state, amplitude)
  if (swing === 0) return
  for (const tail of state.tails) {
    // How the head has turned the hair about the tie.
    let along = 0
    let aside = 0
    for (const v of tail.about) {
      const x = rest[v * 2] - tail.aboutX
      const y = rest[v * 2 + 1] - tail.aboutY
      along += x * base[v * 2] + y * base[v * 2 + 1]
      aside += x * base[v * 2 + 1] - y * base[v * 2]
    }
    const size = Math.sqrt(along * along + aside * aside)
    if (!(size > 0)) continue
    const cosine = along / size
    const sine = aside / size
    const bend = tail.bend * swing
    // Where the tail's middle line, bent, comes to at each piece's end, by the way each piece points: 1 along it at the tie.
    for (let piece = 0; piece < PIECES; piece++) {
      const turned = bend * smooth((piece + 0.5) / PIECES)
      bentX[piece + 1] = bentX[piece] + Math.sin(turned) / PIECES
      bentY[piece + 1] = bentY[piece] + Math.cos(turned) / PIECES
    }
    // It spreads whichever way it swings.
    const spread = SPREAD * Math.min(tail.width, tail.length) * Math.abs(swing) * Math.tanh(3 * Math.abs(swing))
    for (let i = 0; i < tail.vertices.length; i++) {
      const v = tail.vertices[i]
      const down = tail.down[i]
      const beside = tail.beside[i]
      const piece = Math.min(PIECES - 1, Math.floor(down * PIECES))
      const over = down * PIECES - piece
      const lineX = bentX[piece] + (bentX[piece + 1] - bentX[piece]) * over
      const lineY = bentY[piece] + (bentY[piece + 1] - bentY[piece]) * over
      // Carried with the line, and turned as it is there, as far beside it as the spread has it.
      const angle = bend * smooth(down)
      const out = beside + spread * tail.spread[i]
      const across = (lineX * tail.length + out * Math.cos(angle) - beside) * tail.share[i]
      const along = ((lineY - down) * tail.length - out * Math.sin(angle)) * tail.share[i]
      const movedX = across * tail.alongY + along * tail.alongX
      const movedY = along * tail.alongY - across * tail.alongX
      candidate[v * 2] += movedX * cosine - movedY * sine
      candidate[v * 2 + 1] += movedX * sine + movedY * cosine
    }
  }
}

function smooth(value: number): number {
  const t = Math.max(0, Math.min(1, value))
  return t * t * (3 - 2 * t)
}

/** From 0 to 1 as evenly as it goes with soft ends: no steeper than 4/3, where `smooth` is 3/2. */
function ramp(value: number): number {
  const t = Math.max(0, Math.min(1, value))
  if (t < 0.25) return t * t * 8 / 3
  return t < 0.75 ? (t - 0.125) * 4 / 3 : 1 - (1 - t) * (1 - t) * 8 / 3
}
