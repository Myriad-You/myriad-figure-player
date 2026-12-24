import type { HairBetween } from './hairSurface'
import { rearStrandCharacters } from './hairPhysics'

/**
 * Long twin tails trail a turning head. Their strands swing with where the head is carried (hairChain.ts), and a turn
 * hardly carries their ties: the tails stayed all but still in a quick turn. So a turn also bends them, the further down
 * the more, away from the way the head turns, and spreads their ends a little. Nothing is kept of it once she is still.
 */
export interface TwinTails {
  readonly tails: readonly TwinTail[]
  /** Where the swing has followed the head's turn to: how far it is behind it, and how fast it goes (turn per second). */
  turn: number
  lag: number
  speed: number
  placed: boolean
}

interface TwinTail {
  /** −1: on the picture's left. 1: on its right. */
  readonly side: -1 | 1
  readonly tieX: number
  readonly tieY: number
  /** Its vertices, how much of the bend each takes, how far down the tail it lies (0 at the tie, 1 at the end) and how far across. */
  readonly vertices: Uint16Array
  readonly share: Float64Array
  readonly down: Float64Array
  readonly across: Float64Array
  readonly length: number
  /** The vertices about its tie, by which its turn with the head is read, and their mean at rest. */
  readonly about: Uint16Array
  readonly aboutX: number
  readonly aboutY: number
}

/** Shorter than this share of the face's height, a pair is the ends of short hair beside the face, not tails. */
const MIN_LENGTH = 0.45
/** The tie: beyond the face's edge by this share of its width, and below the strand's root by this share of its height. */
const TIE_OUT = 0.17
const TIE_DROP = 0.03
/** A tail spreads outward as it hangs: its hair reaches this much further from the tie than its strand is long. */
const REACH = 1.25
/** How far about the tie its turn with the head is read, in face heights. */
const ABOUT = 0.44
/** The swing follows the turn as a spring of this frequency (rad/s) and damping ratio: past its rest once, slightly. */
const FOLLOW = 14
const FOLLOW_DAMPING = 0.75
/** The turn's speed at which the swing nears its most, and how much further than asked it goes before it is held there. */
const FULL_SPEED = 4
const DRIVE = 1.5
/** The most a tail's end bends, and the most the hair at its edge spreads from its middle, radians. */
const BEND = 0.44
const SPREAD = 0.11
/** The tail's middle and half its width, as seen from its tie, degrees outward from straight down. */
const MIDDLE = 28
const HALF_WIDTH = 48
/** Pieces the bend down a tail is summed in. */
const PIECES = 32
const STILL = 1e-5

export function bindTwinTails(
  rest: Float32Array,
  strands: readonly { x: number, rootY: number, tipY: number }[],
  face: { x0: number, x1: number, y0: number, y1: number },
  /** What lies between the cells the hair swings by, which `carryHairBetween` bends with them. */
  between: HairBetween | null = null,
): TwinTails | null {
  const height = face.y1 - face.y0
  const long = strands.filter(strand => strand.tipY - strand.rootY >= height * MIN_LENGTH)
  const paired = rearStrandCharacters(long, face)
  const tails: TwinTail[] = []
  for (const side of [-1, 1] as const) {
    // One tail a side, whatever strands it was given: its longest.
    let strand: typeof long[number] | null = null
    for (let i = 0; i < long.length; i++) {
      if (!paired[i] || (long[i].x < face.x0 ? -1 : 1) !== side) continue
      if (!strand || long[i].tipY - long[i].rootY > strand.tipY - strand.rootY) strand = long[i]
    }
    if (!strand) return null
    const tail = bindTail(rest, side, strand, face, between?.is)
    if (!tail) return null
    tails.push(tail)
  }
  return { tails, turn: 0, lag: 0, speed: 0, placed: false }
}

function bindTail(
  rest: Float32Array,
  side: -1 | 1,
  strand: { rootY: number, tipY: number },
  face: { x0: number, x1: number, y0: number, y1: number },
  between: Uint8Array | undefined,
): TwinTail | null {
  const height = face.y1 - face.y0
  const tieX = (side < 0 ? face.x0 : face.x1) + side * TIE_OUT * (face.x1 - face.x0)
  const tieY = strand.rootY + TIE_DROP * height
  const length = REACH * (strand.tipY - strand.rootY)
  const vertices: number[] = []
  const share: number[] = []
  const down: number[] = []
  const across: number[] = []
  const about: number[] = []
  let aboutX = 0
  let aboutY = 0
  for (let v = 0; v < rest.length / 2; v++) {
    if (between?.[v]) continue
    const x = (rest[v * 2] - tieX) * side
    const y = rest[v * 2 + 1] - tieY
    const distance = Math.sqrt(x * x + y * y)
    if (distance < height * ABOUT) {
      about.push(v)
      aboutX += rest[v * 2]
      aboutY += rest[v * 2 + 1]
    }
    const outward = Math.atan2(x, y) * 180 / Math.PI
    // Hair by the tie, over it, and in behind her head stays as it is.
    const own = smooth((distance / length - 0.12) / 0.38) * smooth((outward + 50) / 54) * smooth((150 - outward) / 50)
    if (own <= 0) continue
    vertices.push(v)
    share.push(own)
    down.push(distance / length)
    across.push(Math.max(-1, Math.min(1, (outward - MIDDLE) / HALF_WIDTH)) * smooth((distance / length - 0.1) / 0.5))
  }
  if (!vertices.length || about.length < 2) return null
  return {
    side, tieX, tieY, length,
    vertices: Uint16Array.from(vertices), share: Float64Array.from(share), down: Float64Array.from(down), across: Float64Array.from(across),
    about: Uint16Array.from(about), aboutX: aboutX / about.length, aboutY: aboutY / about.length,
  }
}

/**
 * Follows the head's turn (`headYaw`) over `elapsed` seconds. What is followed is where the head is, not how fast it
 * went since the last frame, and each step is exact: the same turn swings them alike at any frame rate, and over a
 * dropped frame.
 */
export function stepTwinTails(state: TwinTails, turn: number, elapsed: number, swinging: boolean): void {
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
export function twinTailSwing(state: Readonly<TwinTails>, amplitude: number): number {
  if (state.speed === 0) return 0
  return Math.max(-1, Math.min(1, -DRIVE * Math.tanh(state.speed / FULL_SPEED) * amplitude))
}

const bentX = new Float64Array(PIECES + 1)
const bentY = new Float64Array(PIECES + 1)

/** Bends the tails of a rear layer's swung vertices (`candidate`), turned as the head has turned its hair (`base`). */
export function bendTwinTails(
  state: Readonly<TwinTails>,
  rest: Float32Array,
  base: Float32Array,
  candidate: Float32Array,
  amplitude: number,
): void {
  const swing = twinTailSwing(state, amplitude)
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
    const outward = swing * tail.side
    // Where the tail's middle line, bent, comes to at each piece's end, by the way each piece points: 1 along it at the tie.
    const bend = BEND * outward
    for (let piece = 0; piece < PIECES; piece++) {
      const turned = bend * smooth((piece + 0.5) / PIECES)
      bentX[piece + 1] = bentX[piece] + Math.sin(turned) / PIECES
      bentY[piece + 1] = bentY[piece] + Math.cos(turned) / PIECES
    }
    const endX = Math.sin(bend)
    const endY = Math.cos(bend)
    // It spreads whichever way it swings.
    const spread = SPREAD * Math.abs(outward) * Math.tanh(3 * Math.abs(outward))
    for (let i = 0; i < tail.vertices.length; i++) {
      const v = tail.vertices[i]
      const x = (rest[v * 2] - tail.tieX) * tail.side
      const y = rest[v * 2 + 1] - tail.tieY
      const down = tail.down[i]
      const piece = Math.min(PIECES - 1, Math.floor(down * PIECES))
      const over = down * PIECES - piece
      const lineX = down >= 1 ? bentX[PIECES] + (down - 1) * endX : bentX[piece] + (bentX[piece + 1] - bentX[piece]) * over
      const lineY = down >= 1 ? bentY[PIECES] + (down - 1) * endY : bentY[piece] + (bentY[piece + 1] - bentY[piece]) * over
      // Turned from the tie by the line, then by its own place across the tail.
      const angle = spread * tail.across[i]
      const c = Math.cos(angle)
      const s = Math.sin(angle)
      const turnX = (lineX * c + lineY * s) / down
      const turnY = (lineY * c - lineX * s) / down
      const movedX = (x * turnY + y * turnX - x) * tail.share[i] * tail.side
      const movedY = (y * turnY - x * turnX - y) * tail.share[i]
      candidate[v * 2] += movedX * cosine - movedY * sine
      candidate[v * 2 + 1] += movedX * sine + movedY * cosine
    }
  }
}

function smooth(value: number): number {
  const t = Math.max(0, Math.min(1, value))
  return t * t * (3 - 2 * t)
}
