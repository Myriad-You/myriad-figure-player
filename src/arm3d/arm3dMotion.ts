import type { Anime25DArmModel } from '../package/types'
import type { V3 } from './arm3dMath'
import { loopRate } from '../motion/loopRate'
import { add, bspline, carry, HAND_CHAINS, len, lerp, mul, norm, slerp, smoothstep, spin, sub } from './arm3dMath'

/** A gesture arm's model on the playback canvas: the archive's, moved from its layer's corner. */
export interface Arm3DShape extends Omit<Anime25DArmModel, 'rest' | 'raised' | 'hand' | 'restHand' | 'handOutline' | 'armOutline' | 'ground'> {
  rest: { s: V3; e: V3; w: V3 }
  raised: { s: V3; e: V3; w: V3 }
  /** The gesture's drawn hand, 21 points. */
  hand: Array<[number, number]>
  /** A standing figure's drawn hanging hand, 21 points; absent on a bust. */
  restHand?: Array<[number, number]>
  /**
   * A standing figure's short sleeve with something worn on its shoulder (a pauldron drawn into the arm's layer):
   * the upper arm's drawing is carried whole, a flat piece turning with the upper arm (set once its picture is read).
   */
  worn?: boolean
  /** A bust's sleeve goes over into its gesture's from where `restBand` begins (`arm3DPlainLifted`; set as it is bound). */
  restOver?: boolean
}

/** Pose space over which a figure's drawn hand turns into the gesture's. */
const HAND_TURNS = [0.25, 0.7] as const
/** A raise: how far the forearm runs ahead of the upper arm (a figure's and a bust's), and the upper arm behind (a figure's). */
const RISE_LEAD = 1.7
const RISE_LAG = 1.5
/** Held waving, how far a figure's elbow stands out from where the picture drew it (radians), and the forearm with it. */
const WAVE_OPEN = 0.3
const WAVE_LEAN = 0.12
/**
 * A bust's held wave about the elbow (radians) and its rate (Hz): seen near, the hand is big in the picture, and
 * the 0.2 rad at 1.6 Hz a figure waves with ran ~100 px in four frames and out past the picture's edge.
 */
const BUST_WAVE = 0.12
const BUST_WAVE_HZ = 1.15
/**
 * Let go from the gesture, a bust's arm is lowered over this long (seconds), easing out of the pose and into hanging, as
 * a hand is set down, not dropped. On the raise's spring a bust's hand left the picture five frames after being let
 * go: the straight way down turns the forearm through half a turn, most of it in the spring's first tenth of a second.
 */
const LOWER_SECONDS = 1.0
/** How far a bust's hand leans with its forearm on the way down (radians, at most). */
const LOWER_LEAN = 0.65
/** How far the forearm leads the upper arm down (an exponent on the forearm's share of the way): a bust's, a figure's. */
const FALL_LEAD = 0.4
const FIGURE_FALL_LEAD = 0.8
/**
 * Held (not waving), a bust's hand is never quite still: a slow drift of forearm and wrist (radians), two rates that
 * do not repeat together. Kept under a degree or so, as a resting hand's. From nothing as the hold begins, so a hand
 * let go hangs exactly as it did.
 */
const HOLD_DRIFT = 0.018
const HOLD_WRIST = 0.014

/**
 * A bust's forearm comes up before the body less far in across it than it goes down (in, toward the viewer): as far
 * in, a hand raised to wave slid across the chest; straighter at the viewer, the sleeve's end showed as a ring.
 */
const RISE_WAY = [0.6, 0.8] as const

export interface Arm3DPose { s: V3; e: V3; w: V3; hand: V3[] }

/** What the view draws of one arm this frame. */
export interface Arm3DFrame {
  pose: Arm3DPose
  /** How much of the modelled arm is shown over the figure (a standing figure's fades in and out where it hangs). */
  presence: number
  /** How much a figure's hand still is the portrait's drawn one. */
  handRest: number
  hanging: number
  /** 1 with the arm where it hangs (its wrist), 0 once well away from it. */
  restNear: number
  /** How far the sleeve's own line is held off yet, as the hand first leaves hanging (1 hanging). */
  unlined: number
  view: { width: number; height: number }
  /** The picture's foot on the playback canvas, left to right: nothing of the arm below it. */
  foot: Array<[number, number]>
  /** The picture's left and right edges where they cut it (±Infinity where not): nothing of the arm past them. */
  sides: [number, number]
  /** The gesture layer's mesh as drawn this frame (canvas), its texture places, and how near the arm is held to the drawing. */
  held?: { pos: Float32Array; uv: Float32Array; idx: ArrayLike<number>; near: number; exact: number; toDrawn: [number, number, number, number, number, number] | null }
  /** Near its rest, the portrait's arm (`restArm`, laid under the tube, which falls short of it) carried to where the arm is now (its rect's corners), and how much of it; null away from it. */
  rest: { corners: number[]; alpha: number } | null
  /** A bust's sleeve on its way between gestures: other gestures' drawings of it (their `sleeve`, `lifted`, band), the first that much of it, the second that much of what that gives. */
  also?: Array<{ bound: { sleeve: WebGLTexture; lifted?: WebGLTexture; elbow?: WebGLTexture; shape: Pick<Arm3DShape, 'restBand' | 'restOver'> }; weight: number }>
  /** On its way from one gesture to another (Arm3DTransit), how much of the way is left; absent or 0 else. */
  switching?: number
}

/** Whether an arm's hand is its flat drawing wherever it is held (a bust's), not one modelled whole (a standing figure's). */
export function arm3DFlatHand(shape: Pick<Arm3DShape, 'restFore'>): boolean {
  return shape.restFore === undefined
}

export function arm3DShape(model: Anime25DArmModel, x: number, y: number): Arm3DShape {
  const at = (p: V3): V3 => [p[0] + x, p[1] + y, p[2]]
  const joints = (j: Anime25DArmModel['rest']) => ({ s: at(j.shoulder), e: at(j.elbow), w: at(j.wrist) })
  const { handOutline: _hand, armOutline: _arm, ground: _ground, ...rest } = model
  return {
    ...rest,
    rest: joints(model.rest),
    raised: joints(model.raised),
    hand: model.hand.map(([hx, hy]) => [hx + x, hy + y]),
    ...(model.restHand ? { restHand: model.restHand.map(([hx, hy]) => [hx + x, hy + y] as [number, number]) } : {}),
  }
}

/**
 * The drawn hand as 3D offsets from its wrist: a finger the drawing hides
 * goes back behind the hand (toward the viewer, it stood in front of the
 * palm drawn over it), and runs no longer than a finger beside its hand.
 * The hand's root where the drawing has it, not the detected wrist.
 */
function handOffsets(shape: Arm3DShape): V3[] {
  const h = shape.hand
  const w = shape.raised.w
  const hidden = shape.hiddenFingers
  const pts: V3[] = Array.from({ length: 21 })
  pts[0] = [h[0][0] - w[0], h[0][1] - w[1], 0]
  const size = Math.hypot(h[9][0] - h[0][0], h[9][1] - h[0][1])
  for (const [ci, chain] of HAND_CHAINS.entries()) {
    let total = 0
    for (let i = 1; i < chain.length; i += 1) {
      total += Math.hypot(h[chain[i]][0] - h[chain[i - 1]][0], h[chain[i]][1] - h[chain[i - 1]][1])
    }
    const hid = hidden.includes(ci)
    const sc = hid ? Math.min(1, size * (ci === 0 ? 0.85 : 1) / Math.max(1e-6, total)) : 1
    for (let i = 1; i < chain.length; i += 1) {
      const a = h[chain[i - 1]]
      const b = h[chain[i]]
      const l = Math.hypot(b[0] - a[0], b[1] - a[1])
      const prev = pts[chain[i - 1]]
      pts[chain[i]] = [prev[0] + (b[0] - a[0]) * sc, prev[1] + (b[1] - a[1]) * sc, prev[2] + (hid ? -l * 0.35 * sc : 0)]
    }
  }
  return pts
}

/** Progress from which a rise slows into the gesture. */
const ARRIVES = 0.8

class Spring {
  v = 0
  constructor(public x: number, private omega: number, private zeta: number) {}
  step(target: number, dt: number): void {
    const n = 4
    const h = dt / n
    for (let i = 0; i < n; i += 1) {
      this.v += (-(this.omega ** 2) * (this.x - target) - 2 * this.zeta * this.omega * this.v) * h
      this.x += this.v * h
    }
  }
}

/**
 * Where the modelled arm is: from hanging (the portrait) up to the gesture
 * along a curve near the drawn poses, held with the wave or a sway, and let
 * go straight down to hanging.
 */
export class Arm3DMotion {
  private dirsU: V3[]
  private dirsF: V3[]
  private hands: V3[][]
  // A hand raised to the chest or chin takes a person about half a second: stiffer, it springs up.
  private p = new Spring(0, 2 * Math.PI * 1.25, 0.72)
  private flick = new Spring(0, 2 * Math.PI * 3.6, 0.38)
  private held = 0
  /** How much of the held motion (wave, idle sway) is on: eases in when held, out when let go. */
  private sway = 0
  private last: number | null = null
  /** How much the arm follows the straight way between hanging and the gesture instead of the curve (lowering). */
  private direct = 0
  /** How far the forearm leads the upper arm down (1 let go from raised, 0 raised or at rest); eased, so raising mid-fall never snaps. */
  private fall = 0
  /** Where the progress was let go from (null while wanted), how fast it was going then, and for how long it has been lowered. */
  private lowerFrom: number | null = null
  private lowerV = 0
  private lowerT = 0
  private get fallLead(): number {
    return this.figure ? FIGURE_FALL_LEAD : FALL_LEAD
  }

  private walkF: number[] = [0]
  private walkA: number[] = [0]
  wanted = false
  /** The loop its held motion comes round in, seconds; 0 for none. */
  loop = 0

  private readonly figure: boolean

  /**
   * `out` is which way is away from the body for a standing figure's arm (1 the picture's right, -1 its left):
   * given, the arm is raised elbow first, as a person's is; without it, as the pictures' poses run into each other.
   * `keepHand`: a figure's hand hangs as the gesture's own, turned down with its forearm, never the portrait's drawn
   * one (an arm that is the modelled one from the first frame on has no drawn hand to change into).
   * `hang`: the arm it hangs as (a bust's one arm for all its gestures hangs as the leading one's: each picture
   * gives the forearm another length, and the arm would hang another for each gesture last made), its bones turning
   * into this gesture's own lengths on the way up.
   */
  /**
   * `away`: which way is away from the body for any arm (1 the picture's right, -1 its left; `out` for a figure), the
   * side a lowered forearm swings by, so it is not seen end on as it passes the viewer.
   */
  constructor(private d: Arm3DShape, private wave: boolean, private out = 0, private keepHand = false, private hang?: Pick<Arm3DShape, 'rest' | 'upper' | 'fore'>, private away = out) {
    this.figure = Boolean(d.restHand)
    const all = [d.rest, d.raised]
    // Every pose hangs from the portrait's shoulder, its elbow where the picture drew it and as deep as the
    // bone needs: each picture's shoulder is found a little off the portrait's, and the arm turned from there
    // would carry the cuff and hand short of the picture by as much.
    const s0 = d.rest.s
    this.dirsU = all.map((k) => {
      const x = k.e[0] - s0[0]
      const y = k.e[1] - s0[1]
      const z = Math.sqrt(Math.max(0, d.upper * d.upper - x * x - y * y))
      return norm([x, y, k.e[2] - k.s[2] < 0 ? -z : z])
    })
    this.dirsF = all.map((k) => norm(sub(k.w, k.e)))
    if (hang) {
      const x = hang.rest.e[0] - hang.rest.s[0]
      const y = hang.rest.e[1] - hang.rest.s[1]
      const z = Math.sqrt(Math.max(0, hang.upper * hang.upper - x * x - y * y))
      this.dirsU[0] = norm([x, y, hang.rest.e[2] - hang.rest.s[2] < 0 ? -z : z])
      this.dirsF[0] = norm(sub(hang.rest.w, hang.rest.e))
    }
    // A bust's portrait has no hand hanging (it is out of frame): it is the gesture's. A figure's is drawn: it
    // hangs as drawn, flat in the picture, about where the portrait's wrist has it.
    const hand = handOffsets(d)
    const drawn = d.restHand
    this.hands = [drawn ? drawn.map(([x, y]) => [x - d.rest.w[0], y - d.rest.w[1], 0] as V3) : hand, hand]
    if (drawn && keepHand) {
      // By way of toward the viewer, as a hand on an arm is turned (straight over has no one way to take it).
      const mid = norm(add(add(this.dirsF[1], this.dirsF[0]), [0, 0, 0.6]))
      this.hands[0] = hand.map((q) => carry(carry(q, this.dirsF[1], mid), mid, this.dirsF[0]))
    }
    // Progress runs along the way the hand travels as it is seen, not evenly in pose: a stretch going mostly
    // toward the viewer would creep on screen where the next shoots across it (a twitch).
    const STEPS = 64
    const points = (f: number): V3[] => {
      const q = this.shape(f)
      return [0, 9, 4, 8, 12, 16, 20].map((j) => add(q.w, q.hand[j]))
    }
    let prev = points(0)
    for (let i = 1; i <= STEPS; i += 1) {
      const f = i / STEPS
      const q = points(f)
      const step = q.reduce((acc, p, j) => acc + Math.hypot(p[0] - prev[j][0], p[1] - prev[j][1]), 0) / q.length
      this.walkF.push(f)
      this.walkA.push(this.walkA[i - 1] + step + 1e-3)
      prev = q
    }
    const walked = this.walkA[this.walkA.length - 1]
    this.walkA = this.walkA.map((x) => x / walked)
  }

  /** Pose space (0 hanging, 1 the gesture) at progress x along the hand's way. */
  private keyAt(x: number): number {
    // The progress still runs when it reaches 1 and is held there: the hand would come in at speed and stop
    // dead in a frame. Over the last stretch it is slowed to a stop, by a curve that leaves the rest alone.
    const u = Math.max(0, Math.min(1, (x - ARRIVES) / (1 - ARRIVES)))
    const t = Math.max(0, Math.min(1, x < ARRIVES ? x : ARRIVES + (1 - ARRIVES) * (u + u * u - u * u * u)))
    const a = this.walkA
    let lo = 0
    let hi = a.length - 1
    while (hi - lo > 1) {
      const mid = (lo + hi) >> 1
      if (a[mid] <= t) lo = mid
      else hi = mid
    }
    return this.walkF[lo] + (this.walkF[hi] - this.walkF[lo]) * (t - a[lo]) / Math.max(1e-9, a[hi] - a[lo])
  }

  /** How much a figure's hand still is the portrait's drawn one (1 at rest), before it turns into the gesture's. */
  get handRest(): number {
    if (!this.figure || this.keepHand) return 0
    // Between the curve's pose space and the straight way's, as far as the arm follows each: switched at once,
    // the drawn hand's picture would jump as a raise is asked again on the way down.
    const along = this.keyAt(this.p.x)
    const straight = Math.max(0, Math.min(1, this.p.x)) ** (1 + this.fallLead * this.fall)
    const f = along + (straight - along) * this.direct
    // Over the hand's turn: gone sooner, the drawn picture would go in a frame or two of a quick rise.
    return 1 - smoothstep(HAND_TURNS[0] - 0.05, HAND_TURNS[1], f)
  }

  /** Its hand as it hangs, from the wrist. */
  get hangHand(): V3[] {
    return this.hands[0]
  }

  /**
   * Hanging, it has the hand `hand` (the one gesture's whose hand the arm hangs in, as that hangs) and turns into
   * its own on the way up, back into it on the way down: with each gesture's own hand hanging at its side, a curled
   * one would come down as a claw, and the hand would be another the frame the next gesture is asked for.
   */
  hangIn(hand: V3[]): void {
    if (this.keepHand && this.figure) this.hands[0] = hand
  }

  /** How far a figure's hand is the gesture's own (0 the one it hangs in). */
  get handTurned(): number {
    if (!this.figure) return 1
    const along = this.keyAt(this.p.x)
    const straight = Math.max(0, Math.min(1, this.p.x)) ** (1 + this.fallLead * this.fall)
    return smoothstep(HAND_TURNS[0], HAND_TURNS[1], along + (straight - along) * this.direct)
  }

  /** How near hanging the arm is (1 hanging): the sleeve takes the portrait's outline there. */
  get hanging(): number {
    const t = Math.min(1, Math.max(0, this.p.x / 0.7))
    return 1 - t * t * (3 - 2 * t)
  }

  get progress(): number {
    return this.p.x
  }

  /** Back at hanging, if its wrist still settles. */
  get down(): boolean {
    return !this.wanted && Math.abs(this.p.x) < 0.002 && Math.abs(this.p.v) < 0.01 && this.sway < 0.01
  }

  /** Back at hanging and still: nothing left to move. */
  get resting(): boolean {
    return this.down && Math.abs(this.flick.x) < 1e-3
  }

  /**
   * Put at the gesture, held, or at hanging, at once and still: the arm's way there from wherever it was is
   * another's to make (`Arm3DTransit`).
   */
  snap(raised: boolean): void {
    this.wanted = raised
    this.p.x = raised ? 1 : 0
    this.p.v = 0
    this.flick.x = 0
    this.flick.v = 0
    this.direct = raised ? 0 : 1
    this.fall = 0
    this.lowerFrom = null
    this.sway = 0
    this.held = 0
  }

  /**
   * Let go: down along an eased curve over LOWER_SECONDS (less from part of the way up), setting out at the speed it
   * had (let go on its way up, it carries on up a little and turns, not stopped dead in a frame).
   */
  private lower(dt: number): void {
    if (this.lowerFrom === null) {
      this.lowerFrom = this.p.x
      this.lowerV = this.p.v
      this.lowerT = 0
    }
    const from = this.lowerFrom
    const v0 = this.lowerV
    // At hanging and still (an arm never raised): nothing to lower, and its numbers left exactly as they were.
    if (from === 0 && v0 === 0) return
    const span = LOWER_SECONDS * Math.max(0.4, Math.min(1, from))
    this.lowerT += dt
    const u = Math.min(1, this.lowerT / span)
    // Hermite from (from, v0) to (0, 0).
    this.p.x = from * (2 * u * u * u - 3 * u * u + 1) + v0 * span * (u * u * u - 2 * u * u + u)
    this.p.v = u < 1 ? from * (6 * u * u - 6 * u) / span + v0 * (3 * u * u - 4 * u + 1) : 0
  }

  step(time: number): void {
    const dt = this.last === null ? 0 : Math.min(1 / 30, Math.max(0, time - this.last))
    this.last = time
    const before = this.p.x
    // (A whole figure's arm keeps the spring both ways: its modelled forearm, crossing the body, is not yet one to
    // be seen at length.)
    if (this.wanted || this.figure) {
      this.lowerFrom = null
      this.p.step(this.wanted ? 1 : 0, dt)
    }
    else {
      this.lower(dt)
    }
    // Let go, the arm comes straight down from where it is to hanging: back along the curve it would play the
    // gesture backward, not how anyone lowers a hand.
    this.direct += ((this.wanted ? 0 : 1) - this.direct) * Math.min(1, dt / 0.08)
    this.fall += ((!this.wanted && this.p.x > 0.05 ? 1 : 0) - this.fall) * Math.min(1, dt / 0.08)
    // The held motion's clock keeps running while it eases out, so letting go never snaps the arm.
    const holding = this.wanted && this.p.x > 0.9
    this.sway += ((holding ? 1 : 0) - this.sway) * Math.min(1, dt / (holding ? 0.35 : 0.12))
    this.held = holding || this.sway > 0.01 ? this.held + dt : 0
    const speed = dt > 0 ? (this.p.x - before) / dt : 0
    this.flick.step(Math.max(-0.5, Math.min(0.5, -0.1 * speed)), dt)
  }

  /** The gesture exactly as drawn: no run past it, no wave. */
  restPose(anchor: V3): Arm3DPose {
    return this.keyPose(1, anchor)
  }

  /** The forearm's length at pose space f: a figure's as each picture draws it, between them. */
  private foreAt(f: number): number {
    const r = this.d.restFore ?? this.hang?.fore
    const t = Math.max(0, Math.min(1, f))
    return r === undefined ? this.d.fore : r + (this.d.fore - r) * t
  }

  /** The upper arm's length at pose space f: its own, but from the one it hangs as (`hang`). */
  private upperAt(f: number): number {
    const r = this.hang?.upper
    return r === undefined ? this.d.upper : r + (this.d.upper - r) * Math.max(0, Math.min(1, f))
  }

  /** The upper arm's length as posed now. */
  get upper(): number {
    return this.upperAt(this.p.x)
  }

  /** Pose i (0 hanging, 1 the gesture) exactly as drawn. */
  keyPose(i: number, anchor: V3): Arm3DPose {
    const e = add(anchor, mul(this.dirsU[i], this.upperAt(i)))
    const w = add(e, mul(this.dirsF[i], this.foreAt(i)))
    return { s: anchor, e, w, hand: this.hands[i].map((o) => add(w, o)) }
  }

  /** The arm's directions and the hand (from its wrist) at pose space f, before any wave or turn. */
  private shape(f: number): { du: V3; df: V3; w: V3; hand: V3[] } {
    const u = Math.max(0, Math.min(1, f))
    // Near the poses, not through each; the ends exact.
    const way = (get: (i: number) => V3, at: number): V3 => {
      const P = (i: number): V3 => (i < 0 ? sub(mul(get(0), 2), get(1)) : i > 1 ? sub(mul(get(1), 2), get(0)) : get(i))
      return norm(bspline(P(-1), P(0), P(1), P(2), at))
    }
    // A standing figure bends its elbow first and lifts the upper arm after: both turned together, the arm
    // would swing out straight to the side before it folds. Its forearm comes up before the body and a little out,
    // not level across the picture.
    const elbowFirst = this.figure && this.out !== 0
    const du = way((i) => this.dirsU[i], elbowFirst ? u ** RISE_LAG : u)
    // A bust's forearm comes up before the body, as it goes down, and ahead of the upper arm: hanging and raised all but
    // opposite, the turn between them took it out past the picture's edge, the hand rising alone from the side before
    // its arm; and ahead, it points at the viewer (its sleeve's end a ring) while still below the picture's foot.
    const df = elbowFirst ? this.before(this.dirsF[0], this.dirsF[1], 1 - (1 - u) ** RISE_LEAD) : this.figure ? way((i) => this.dirsF[i], u) : this.way(this.dirsF[0], this.dirsF[1], 1 - (1 - u) ** RISE_LEAD, RISE_WAY)
    // A figure's drawn hand first goes up as drawn, carried by the forearm (it wears the portrait's picture
    // there), and turns into the gesture's only on the way.
    const h = this.figure ? smoothstep(HAND_TURNS[0], HAND_TURNS[1], u) : u
    const hands = this.figure ? [this.hands[0].map((q) => carry(q, this.dirsF[0], df)), this.hands[1]] : this.hands
    const along = (get: (i: number) => V3): V3 => {
      const P = (i: number): V3 => (i < 0 ? sub(mul(get(0), 2), get(1)) : i > 1 ? sub(mul(get(1), 2), get(0)) : get(i))
      return norm(bspline(P(-1), P(0), P(1), P(2), h))
    }
    // The hand by its bones, not its points: each bone turns along a smooth curve and keeps its length.
    const hand: V3[] = Array.from({ length: 21 })
    hand[0] = lerp(hands[0][0], hands[1][0], h)
    for (const chain of HAND_CHAINS) {
      for (let j = 1; j < chain.length; j += 1) {
        const a = chain[j - 1]
        const b = chain[j]
        const bone = (q: V3[]) => sub(q[b], q[a])
        const dir = along((i) => norm(bone(hands[i])))
        const l = len(bone(hands[0])) * (1 - h) + len(bone(hands[1])) * h
        hand[b] = add(hand[a], mul(dir, l))
      }
    }
    return { du, df, w: add(mul(du, this.upperAt(u)), mul(df, this.foreAt(u))), hand }
  }

  /**
   * One end's direction to the other's through in front of the body, the way a hand is lowered and a bust's raised
   * (the shortest turn between a raised forearm and a hanging one could take it through the body, or out of the
   * picture). `[inward, forward]`: how far it leans in across the body and toward the viewer on the way.
   */
  private way(a: V3, b: V3, f: number, [inward, forward]: readonly [number, number] = [0.85, 1]): V3 {
    // A bust's: before the body and a little in across it. Straight at the viewer, a forearm passing there showed its
    // sleeve end on, a round disc, for a frame or two; out from the body, a hand lowered from a wave left the picture.
    const far = (1 - (a[0] * b[0] + a[1] * b[1] + a[2] * b[2])) / 2
    const m = norm(add(add(a, b), mul([this.figure ? 0 : -this.away * inward, 0, forward], 1.2 * far)))
    return slerp(slerp(a, m, f), slerp(m, b, f), f)
  }

  /** A forearm's direction from hanging to raised by way of before the body and out from it. */
  private before(a: V3, b: V3, f: number): V3 {
    const far = (1 - (a[0] * b[0] + a[1] * b[1] + a[2] * b[2])) / 2
    const m = norm(add(add(a, b), mul([this.out * 0.25, 0, 0.95], 1.2 * far)))
    return slerp(slerp(a, m, f), slerp(m, b, f), f)
  }

  /** Pose i's hand carried with the forearm along the straight way, a step at a time (never twisting about it). */
  private carried(i: number, from: number, to: number): V3[] {
    let h = this.hands[i]
    let at = this.way(this.dirsF[0], this.dirsF[1], from)
    for (let k = 1; k <= 12; k += 1) {
      const next = this.way(this.dirsF[0], this.dirsF[1], from + (to - from) * k / 12)
      h = h.map((q) => carry(q, at, next))
      at = next
    }
    return h
  }

  private straight(f: number, fall: number): { du: V3; df: V3; hand: V3[] } {
    // Let go, the forearm falls ahead of the upper arm: level, it would come down last, pointing at the viewer
    // (its sleeve end a round ring) just where the arm slows into hanging. Not raised from it (the start of a raise).
    const ff = f ** (1 + this.fallLead * fall)
    const du = this.way(this.dirsU[0], this.dirsU[1], f)
    const df = this.way(this.dirsF[0], this.dirsF[1], ff)
    if (!this.figure) {
      // A bust's hand keeps the side the picture drew toward the viewer, as on its way up, and only leans with the
      // forearm in the picture's plane: turned over with it, as it passes pointing at the viewer, it showed sides no
      // picture has, its fingers torn into splinters.
      const r = this.dirsF[1]
      const lean = LOWER_LEAN * (r[0] * df[1] - r[1] * df[0]) / Math.max(1e-6, Math.hypot(r[0], r[1])) * smoothstep(0.05, 0.3, ff)
      return { du, df, hand: this.hands[1].map((q) => spin(q, lean)) }
    }
    const a = this.carried(0, 0, ff)
    const b = this.carried(1, 1, ff)
    return { du, df, hand: blendHands(a, b, smoothstep(HAND_TURNS[0], HAND_TURNS[1], ff)) }
  }

  pose(anchor: V3): Arm3DPose {
    let { du, hand, df } = this.shape(this.keyAt(this.p.x))
    if (this.direct > 0.001) {
      const g = this.straight(Math.max(0, Math.min(1, this.p.x)), this.fall)
      const t = this.direct
      du = slerp(du, g.du, t)
      df = slerp(df, g.df, t)
      hand = blendHands(hand, g.hand, t)
    }
    // Past the gesture the forearm runs on a little; held, it waves about the elbow.
    const ramp = this.sway
    let turn = Math.max(0, this.p.x - 1) * -0.9
    const waveAmp = this.figure ? 0.2 : BUST_WAVE
    const rate = (hz: number) => loopRate(hz, this.loop, 1)
    const waveHz = rate(this.figure ? 1.6 : BUST_WAVE_HZ)
    if (this.wave) turn += ramp * waveAmp * Math.sin(this.held * 2 * Math.PI * waveHz)
    else turn += ramp * (0.025 * Math.sin(this.held * 2 * Math.PI * rate(0.4)) + (this.figure ? 0 : HOLD_DRIFT) * Math.sin(this.held * 2 * Math.PI * rate(0.13)))
    df = spin(df, turn)
    // The picture draws a wave with the elbow at the waist, the hand by the face: small on a whole figure seen
    // from far. Held, a figure's elbow comes out from the body, the forearm leaning with it.
    if (this.wave && this.figure && this.out !== 0) {
      du = spin(du, this.out * ramp * -WAVE_OPEN)
      df = spin(df, this.out * ramp * WAVE_LEAN)
    }
    const s = anchor
    const e = add(s, mul(du, this.upper))
    const w = add(e, mul(df, this.foreAt(this.p.x)))
    const wristTurn = turn + this.flick.x + (this.wave
      ? -ramp * (this.figure ? 0.12 : 0.08) * Math.sin(this.held * 2 * Math.PI * waveHz - 0.9)
      : ramp * (this.figure ? 0 : HOLD_WRIST) * Math.sin(this.held * 2 * Math.PI * rate(0.21)))
    return { s, e, w, hand: hand.map((o) => add(w, spin(o, wristTurn))) }
  }
}

/** Two hands bone by bone: each bone's direction turned between theirs, its length between theirs. */
export function blendHands(a: V3[], b: V3[], t: number): V3[] {
  const hand: V3[] = Array.from({ length: 21 })
  hand[0] = lerp(a[0], b[0], t)
  for (const chain of HAND_CHAINS) {
    for (let j = 1; j < chain.length; j += 1) {
      const p = chain[j - 1]
      const q = chain[j]
      const ba = sub(a[q], a[p])
      const bb = sub(b[q], b[p])
      hand[q] = add(hand[p], mul(slerp(norm(ba), norm(bb), t), len(ba) * (1 - t) + len(bb) * t))
    }
  }
  return hand
}

/** How far the wrist lies over the upper arm on screen (0–1), and the upper arm's radius there. */
export function wristOverUpper(d: Arm3DShape, pose: Arm3DPose) {
  const se = sub(pose.e, pose.s)
  const l2 = se[0] * se[0] + se[1] * se[1]
  const t = Math.max(0, Math.min(1, ((pose.w[0] - pose.s[0]) * se[0] + (pose.w[1] - pose.s[1]) * se[1]) / Math.max(1e-6, l2)))
  const ru = d.radius[Math.round(t * (d.radius.length / 2 - 1))]
  const off = Math.hypot(pose.w[0] - (pose.s[0] + se[0] * t), pose.w[1] - (pose.s[1] + se[1] * t))
  return { se, t, ru, over: 1 - smoothstep(ru, ru * 1.5, off) }
}

/**
 * Folded back up over the upper arm, the forearm lies in front of it, as a bent arm's does: the pictures say
 * nothing of their depths there, and the upper sleeve would come through the forearm and hand. Only where the
 * wrist is over the upper arm on screen, and only toward the viewer, so nothing moves on screen.
 */
export function liftForearm(d: Arm3DShape, pose: Arm3DPose): Arm3DPose {
  const { se, t, ru, over } = wristOverUpper(d, pose)
  const lift = over * Math.max(0, ru * 1.1 - (pose.w[2] - (pose.s[2] + se[2] * t)))
  if (lift <= 0) return pose
  return { s: pose.s, e: pose.e, w: [pose.w[0], pose.w[1], pose.w[2] + lift], hand: pose.hand.map((q) => [q[0], q[1], q[2] + lift] as V3) }
}

/**
 * What a picture of the arm posed so has lying over its upper sleeve: the forearm's sleeve and the hand to the
 * middle knuckle, a band `r` to either side of the line `from`–`to` (the picture's own pixels). From a sleeve's
 * width past the elbow on: the elbow itself is the upper sleeve's end, in every pose. A sleeve off its bone
 * (`foreShift`) has the band out to its two sides, and no closer than its end is wide to the hand's.
 */
export function forearmOver(d: Pick<Arm3DShape, 'radius' | 'foreShift'>, pose: Arm3DPose): { from: [number, number]; to: [number, number]; r: number } {
  const r = 1.05 * Math.max(...d.radius.slice(d.radius.length >> 1))
  const way = sub(pose.w, pose.e)
  const start = Math.min(1, r / Math.max(1e-6, len(way)))
  const from: [number, number] = [pose.e[0] + way[0] * start, pose.e[1] + way[1] * start]
  const to: [number, number] = [pose.hand[9][0], pose.hand[9][1]]
  const seen = Math.hypot(way[0], way[1])
  if (!d.foreShift || seen < 1e-6) return { from, to, r }
  const turned = seen / Math.max(1e-6, len(way))
  const first = d.radius.length - d.foreShift.length
  let near = 1.05 * d.radius[d.radius.length - 1]
  let far = near
  d.foreShift.forEach((s, k) => {
    near = Math.max(near, 1.05 * d.radius[first + k] - s * turned)
    far = Math.max(far, 1.05 * d.radius[first + k] + s * turned)
  })
  const by = (far - near) / 2 / seen
  return { from: [from[0] - way[1] * by, from[1] + way[0] * by], to: [to[0] - way[1] * by, to[1] + way[0] * by], r: (near + far) / 2 }
}
