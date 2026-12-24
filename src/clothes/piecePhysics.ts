import type { Anime25DPart, Anime25DPartProfile, Anime25DPlaybackLayer } from '../package/types'
import type { ChainWeights, GivenChains } from './givenChains'
import { alongChain, chainWeights, givenChainsOf, isGarmentPiece } from './givenChains'
import { RestBrake } from './restBrake'

/**
 * How a piece split out of a garment (docs/format.md §5.14) moves on its own, as a rigger would rig it by what it is,
 * not one sway for everything.
 *
 * - A **bow** is a knot that stays where it is tied, and loops and tails that swing from it, each its own chain.
 * - A **panel** (an open cardigan's front, a hanging sleeve, a coat's tail) hangs from its top edge and turns about
 *   it, stiff across, bending a little down its length; it does not swing far, or it would leave the body.
 * - A **rope** (a tassel, a cord, a ribbon's end) is a soft chain that bends all along.
 * - A **pendant** (a charm, a gem on a chain) is a rigid pendulum on its anchor.
 * - A **collar** is sewn on at the neck: what lies on the shoulders and the front's points only lag a little behind.
 * - A **skirt** hangs from the waist in several chains side by side, so its hem sways across, not as one board.
 *
 * Each chain is simulated in the picture as drawn on screen: its root rides where the garment's own deformation
 * carries it (so a bust swings as its body turns, leans and breathes, as a standing figure does), its other joints are
 * pulled toward where the garment would carry them and toward hanging as drawn under gravity, and are held to their
 * lengths, so a lurch turns a piece about its root instead of shearing it. Each vertex is skinned to its chain: it
 * follows the joint before it and turns with the segment it is on.
 */
export type PieceKind = 'bow' | 'panel' | 'rope' | 'pendant' | 'collar' | 'skirt'

/** How a material moves: its spring (Hz, damping ratio), how much it hangs by gravity, how stiff it bends, how far. */
export interface PieceMaterial {
  frequency: number
  damping: number
  /** 0, carried as the garment is (turned with the body); 1, hanging straight down as drawn whatever the body does. */
  gravity: number
  /** 0, soft all along, its tip far slower than its root; 1, the chain swings as one rigid piece. */
  bend: number
  /** How far a segment may turn off where the garment carries it, in radians. */
  maxAngle: number
  /** How much of its kind's sway in idle air it takes (WIND_SWAY): light cloth more, what is heavy less. */
  air: number
  /**
   * How much of the body's acceleration it feels (0–1). A 2.5D turn or lean is drawn, not a body swung through
   * space, so a piece feels only part of how fast its root is carried across the screen.
   */
  inertia: number
}

const KIND_WORDS: ReadonlyArray<[PieceKind, RegExp]> = [
  ['rope', /tassel|fringe|cord|string|strap|lanyard|chain|流苏|[穗绳链]/i],
  ['pendant', /pendant|charm|earring|gem|jewel|bead|bell|[坠吊铃]|宝石/i],
  ['bow', /bow|ribbon|knot|蝴蝶|结|リボン/i],
  ['skirt', /skirt|hakama|[裙袴]|スカート/i],
  ['collar', /collar|领(?!结)|[衿襟]/i],
  ['panel', /front|panel|hem|tail|cape|coat|cardigan|sleeve|flap|apron|lapel|[片袖摆襟]|斗篷/i],
]

/** What kind of piece a part is: by what it is called (its piece id first), else by how it moves and its shape. */
export function pieceKindOf(part: Readonly<Anime25DPart>, names: readonly string[], box: { w: number, h: number }): PieceKind {
  for (const name of names) {
    for (const [kind, words] of KIND_WORDS) { if (words.test(name)) return kind
}
  }
  if (part.motion === 'dangle') return box.h > 2.5 * box.w ? 'rope' : 'pendant'
  if (part.motion === 'flutter') return box.w > 0.6 * box.h ? 'bow' : 'rope'
  return 'panel'
}

const MATERIALS: ReadonlyArray<[RegExp, PieceMaterial]> = [
  [/chiffon|lace|tulle|organza|gauze|纱|蕾丝/i, { frequency: 0.75, damping: 0.14, gravity: 0.3, bend: 0.3, maxAngle: 0.55, air: 1.4, inertia: 1 }],
  [/satin|silk|ribbon|绸|缎/i, { frequency: 0.85, damping: 0.14, gravity: 0.35, bend: 0.5, maxAngle: 0.45, air: 1, inertia: 0.9 }],
  [/knit|wool|cotton|cloth|fabric|linen|针织|毛|棉/i, { frequency: 1.1, damping: 0.4, gravity: 0.5, bend: 0.85, maxAngle: 0.12, air: 0.7, inertia: 0.8 }],
  [/leather|denim|felt|皮|牛仔/i, { frequency: 1.6, damping: 0.5, gravity: 0.55, bend: 0.95, maxAngle: 0.08, air: 0.35, inertia: 0.6 }],
  [/chain|bead|链|珠/i, { frequency: 0, damping: 0.12, gravity: 1, bend: 0.1, maxAngle: 0.6, air: 0.6, inertia: 1 }],
  [/metal|gem|gold|silver|crystal|stone|glass|[金银石玉]/i, { frequency: 0, damping: 0.1, gravity: 1, bend: 1, maxAngle: 0.5, air: 0.5, inertia: 1 }],
]
const KIND_MATERIAL: Readonly<Record<PieceKind, PieceMaterial>> = {
  bow: { frequency: 0.85, damping: 0.14, gravity: 0.35, bend: 0.5, maxAngle: 0.45, air: 1, inertia: 0.9 },
  panel: { frequency: 1.1, damping: 0.4, gravity: 0.5, bend: 0.85, maxAngle: 0.12, air: 1, inertia: 0.8 },
  rope: { frequency: 0, damping: 0.12, gravity: 0.9, bend: 0.15, maxAngle: 0.6, air: 1, inertia: 1 },
  pendant: { frequency: 0, damping: 0.1, gravity: 1, bend: 1, maxAngle: 0.5, air: 1, inertia: 1 },
  collar: { frequency: 1.1, damping: 0.4, gravity: 0.3, bend: 0.9, maxAngle: 0.18, air: 1, inertia: 0.85 },
  skirt: { frequency: 0.8, damping: 0.3, gravity: 0.5, bend: 0.8, maxAngle: 0.2, air: 1, inertia: 0.9 },
}

/**
 * A part's material, by the word the inventory gave it (else its kind's), then tuned by its stiffness and weight:
 * stiffer cloth springs back faster and bends less; heavier cloth hangs more and settles sooner. A frequency of 0 is
 * a pendulum's, set by its length (pendulumFrequency).
 */
export function pieceMaterialOf(part: Readonly<Anime25DPart>, kind: PieceKind): PieceMaterial {
  const base = MATERIALS.find(([words]) => words.test(part.material))?.[1] ?? KIND_MATERIAL[kind]
  const stiffness = clamp01(part.stiffness)
  const weight = clamp01(part.weight)
  // A panel is stiff across whatever it is made of; a knot's loops are short and springy.
  const stiffAcross = kind === 'panel' || kind === 'collar' || kind === 'skirt'
  const bend = stiffAcross ? Math.max(base.bend, 0.75) : kind === 'pendant' ? 1 : base.bend
  // What hangs (a tassel, a pendant) swings as a pendulum on its length whatever it is made of; the cloth says only
  // how it damps and bends.
  const hangs = kind === 'rope' || kind === 'pendant'
  return {
    frequency: hangs ? 0 : base.frequency * (0.75 + 0.5 * stiffness),
    damping: base.damping + 0.15 * weight,
    gravity: Math.min(HANG[kind], Math.max(hangs ? 0.85 : 0, base.gravity + 0.2 * (weight - 0.5))),
    bend: kind === 'pendant' ? 1 : Math.min(1, bend + 0.2 * (stiffness - 0.5)),
    // A collar or skirt is cut to stand off the body, so its kind (not its cloth) says how far it turns.
    maxAngle: (kind === 'collar' || kind === 'skirt' ? MAX_TURN[kind] : Math.min(base.maxAngle, MAX_TURN[kind]))
      * (1.2 - 0.4 * stiffness),
    air: base.air * (1.3 - 0.6 * weight),
    inertia: hangs ? Math.max(base.inertia, 0.9) : base.inertia,
  }
}

/**
 * How much of the way to hanging as drawn each kind goes at most, whatever it is made of. What is worn (a cardigan's
 * front, a skirt, a collar) lies on the body and goes where a pose takes it: a turn shears a skirt's hem aside as it
 * does the hips, and a skirt hanging half of that back would look as if the body had not turned under it.
 */
const HANG: Readonly<Record<PieceKind, number>> = { bow: 1, panel: 0.3, rope: 1, pendant: 1, collar: 0.3, skirt: 0.3 }

/** How far each kind turns at most, whatever it is made of: a panel or skirt would leave the body, a collar its neck. */
const MAX_TURN: Readonly<Record<PieceKind, number>> = { bow: 1, panel: 0.14, rope: 1, pendant: 1, collar: 0.18, skirt: 0.2 }

/**
 * How many times harder than the body's own push each kind is swung, as a drawn figure's are: a 2.5D body turns by
 * shifting its chest a couple of centimetres, which would swing a real bow a few millimetres; drawn, its tails swing
 * a hand's width. Accessories most, worn cloth least, so the garment stays on the body.
 */
const DRIVE: Readonly<Record<PieceKind, number>> = { bow: 3.5, rope: 2.1, pendant: 1.4, collar: 3.2, skirt: 4.9, panel: 3.9 }

/**
 * A pose jumped to (a fifth of a second, as set() eases) pushes twenty times harder than a sway does, and that much
 * swung so many times over would kick a hem back across the body before it had moved. So a hard push is swung less,
 * and as an animator draws it: as the body starts, cloth is left about where it was (START); as the body stops, it
 * is thrown on past it (STOP, by its kind), and rings from there. GENTLE is where a push is half one and half the
 * other, in face heights/s²: a sway or an eased turn is under 1, a jumped pose over 10.
 */
const GENTLE = 3
const START = 0.85
const STOP: Readonly<Record<PieceKind, number>> = { bow: 2, rope: 1.8, pendant: 1.4, collar: 2, skirt: 2.2, panel: 1.7 }

/**
 * How far idle air holds each kind's tip aside, in face heights for each unit of wind (the hair's wind, which runs to
 * ±2.8): a bow's tails and a skirt's hem drift a centimetre or so either way as the rear hair does, a cardigan's
 * front half that, a collar and a charm barely.
 */
const WIND_SWAY: Readonly<Record<PieceKind, number>> = { bow: 0.016, rope: 0.012, pendant: 0.0032, collar: 0.002, skirt: 0.0175, panel: 0.0065 }

/**
 * How much softer cloth that bends freely is at its free end than where it is held, as a share of its spring (cloth
 * that bends less, less): its tip swings further and later than its root, so a tail bends into its swing and whips
 * out of it instead of turning as a stick.
 */
const TAPER = 1
/** Where along it cloth springs as its material says: near its tip, which is what is seen to swing. */
const TAPER_PIVOT = 0.85

/** The air through a figure: the hair's wind (hairPhysics.ts), so cloth and hair stir together. */
function windAt(time: number, phase: number): number {
  return 1.8 * Math.sin(time * 0.8 + phase) + Math.sin(time * 1.9 + phase * 2.3)
}

/**
 * How a push grows down each kind, as a power of how far along it is: what is held at its root is pushed as a lever
 * is, the more the further out (1); a cord whips more than that (under 1), a charm swings whole (0). A skirt lies on
 * the hips and a cardigan's front on the chest: their upper halves hardly move and their hems swing (over 1), or a
 * skirt's side would slide out from under the cardigan and show what is behind them.
 */
const LEVER: Readonly<Record<PieceKind, number>> = { bow: 1, rope: 0.5, pendant: 0, collar: 1, skirt: 1.7, panel: 1.5 }

/**
 * How fast a body's move counts for, as the speed that throws a chain's tip this share of the way to its limit when
 * the move stops at once (THROW × limit × its spring's rate ÷ its kind's STOP). A half figure's chest shifts a couple
 * of centimetres in a turn and stays under it; a whole figure leaning from its feet carries its chest a head's width
 * in the same time, and pushed by all of that a bow's tails would be thrown four times past their limit, lie against
 * it for a second and ring for five. The speed is eased into this (softLimit), start and stop alike, so the end of a
 * move still throws as its start left behind.
 */
const THROW = 1

/**
 * How far round its swing (rad) a joint is stepped at once, at most. A joint is sprung to the one before it too, up to
 * 5.5 times its own spring, and a step diverges from about 0.45; the quickest unbraked, a pendulum as short as they are
 * taken to be (3.5 Hz), goes 0.184 in 1/120 s and is not stepped finer.
 */
const FINEST = 0.2

/** Where a turn starts to stiffen, as a share of its limit: below it cloth swings freely. */
const KNEE = 0.6

/**
 * A turn as far as cloth lets it go: unchanged up to the knee, then easing into the limit, never past it. Applied each
 * step, a curve that bends from zero (tanh) would pull every swing in a little each time and act as a second spring.
 */
export function softLimit(turn: number, limit: number): number {
  const size = Math.abs(turn)
  const knee = KNEE * limit
  if (size <= knee) return turn
  const room = limit - knee
  return Math.sign(turn) * (knee + room * Math.tanh((size - knee) / room))
}

/** A pendulum of this length (canvas px) at a figure's scale swings at about this, Hz: 1/(2π)·√(g/L). */
function pendulumFrequency(length: number, faceHeight: number): number {
  // A face is about 0.22 m: canvas px to metres by it.
  const metres = Math.max(0.02, (length / Math.max(1, faceHeight)) * 0.22)
  return Math.sqrt(9.81 / metres) / (2 * Math.PI)
}

/** How far below the chin a bow is tied to hang on the chest, in face heights: at the throat it is 0.2–0.3, a sailor's 0.6–0.9. */
const CHEST_DROP = 0.45
/** What a bow on the hips or a limb is carried by. */
const BELOW_CHEST = /pelvis|hip|waist|thigh|knee|leg|shin|ankle|foot|arm|elbow|wrist|hand/i

/**
 * Whether a piece is brought to rest once its body is still (restBrake.ts). All but a bow at the throat or on the
 * waist, which rings out as its spring does. Told by where it is tied: a sailor's bow is often named a neck bow.
 */
export function pieceSettles(kind: PieceKind, part: Readonly<Pick<Anime25DPart, 'anchor' | 'bone'>>, face: Readonly<{ y0: number, y1: number }>): boolean {
  return kind !== 'bow' || (!BELOW_CHEST.test(part.bone) && part.anchor[1] - face.y1 >= CHEST_DROP * (face.y1 - face.y0))
}

interface Chain {
  /** Joints at rest, in the layer's local px. */
  rest: Float32Array
  count: number
  /** Each joint's three nearest drawn vertices and their weights, to carry it as the garment does. */
  near: Int32Array
  nearWeight: Float32Array
  /** Simulated joints on screen: where the garment carries them, plus how far they are off it and how fast. */
  at: Float32Array
  offset: Float32Array
  velocity: Float32Array
  /** Where the garment carries each joint this frame and the last, on screen, and how fast it was carried. */
  carried: Float32Array
  lastCarried: Float32Array
  carriedVelocity: Float32Array
  /** How the body pushes each joint this frame: how fast its carry speeds up (screen px/s²), as many times over as it is swung. */
  carriedAcceleration: Float32Array
  /** Each joint's spring frequency (Hz): a pendulum's falls with its length. */
  frequency: Float32Array
  /** The highest of them. */
  quickest: number
  /** How far this chain turns, of its material's: a bow's loop, tied at both ends, turns half as far as its tail. */
  reach: number
  /** How far along the chain each joint is, 0 at its root to 1 at its tip. */
  along: Float32Array
  brake: RestBrake
}

interface Skin {
  chain: number
  segment: number
  t: number
  /** 0, held where the garment holds it (the knot, what is above a panel's top edge); 1, all its chain's. */
  share: number
  /** A second chain it rides too, and how much (a skirt's vertex between two of its chains). */
  blend?: { chain: number, segment: number, t: number, weight: number }
}

/** A piece's chains and how its vertices follow them. */
export class PiecePhysics {
  readonly kind: PieceKind
  readonly material: PieceMaterial
  private readonly chains: Chain[]
  private readonly skins: Skin[]
  /** For chains the package gives: how each vertex follows their joints, in place of its skin. */
  private readonly weights: ChainWeights | null
  /** Whether its chains are the package's (or an editor's preview's), not worked out here. */
  readonly given: boolean
  private time = Number.NaN
  private hanging = 0
  private readonly phase: number
  /** The screen's linear map at rest (the first frame): which way is down as drawn. */
  private restMap: [number, number, number, number] | null = null
  private readonly faceHeight: number
  /** Whether it is brought to rest once its body is still (restBrake.ts), or rings out as its spring does. */
  private readonly settles: boolean

  constructor(kind: PieceKind, material: PieceMaterial, rest: Float32Array, drawn: readonly number[], anchor: readonly [number, number], faceHeight: number, settles = true, given: GivenChains | null = null) {
    this.settles = settles
    this.kind = kind
    this.material = material
    this.phase = (anchor[0] * 0.013 + anchor[1] * 0.007) % (2 * Math.PI)
    const points = drawn.map(v => [rest[v * 2]!, rest[v * 2 + 1]!] as [number, number])
    const [ax, ay] = anchor
    // (A charm on one straight link turns whole about it, as the player's own does; by any other chains it is given it bends.)
    const { chains, skins, reaches } = given && kind !== 'pendant'
      ? { chains: given.map(joints => joints.map(([x, y]): [number, number] => [x, y])), skins: [], reaches: kind === 'bow' ? given.map(loopReach) : undefined }
      : buildChains(kind, points, rest, drawn, ax, ay, given?.[0])
    this.weights = given && kind !== 'pendant' ? chainWeights(given, rest) : null
    // Chains given are given as the package is drawn: down is down there, whatever pose they are first met in.
    if (given) this.restMap = [1, 0, 0, 1]
    this.given = given !== null
    this.faceHeight = faceHeight
    this.chains = chains.map((joints, index) => {
      const chain = makeChain(joints, rest, drawn)
      chain.reach = reaches?.[index] ?? 1
      const tip = joints[joints.length - 1]!
      // (A chain given may wind: it is as long as its line is, and its joints as far along it.)
      const wound = given && alongChain(joints)
      const reach = wound ? wound.length : Math.hypot(tip[0] - joints[0]![0], tip[1] - joints[0]![1])
      // Cloth springs: a short arm (a bow's loop) springs back faster than a long one (its tail), about as √(1/L).
      const arm = Math.min(1.2, Math.max(0.75, Math.sqrt((0.5 * faceHeight) / Math.max(1, reach))))
      for (let i = 1; i < chain.count; i++) {
        const length = wound ? wound.along[i]! * reach : Math.hypot(joints[i]![0] - joints[0]![0], joints[i]![1] - joints[0]![1])
        chain.along[i] = wound ? wound.along[i]! : reach > 0 ? Math.min(1, length / reach) : 1
        chain.frequency[i] = material.frequency > 0
          ? material.frequency * arm * (1 + TAPER * (1 - material.bend) * (TAPER_PIVOT - chain.along[i]!))
          : pendulumFrequency(length, faceHeight)
        chain.quickest = Math.max(chain.quickest, chain.frequency[i]!)
      }
      return chain
    })
    this.skins = skins
  }

  /**
   * Each chain's joints, root to tip: at rest (canvas px), and as last posed, where the layer's transform puts them,
   * before the body's lean (null before it is first stepped).
   */
  joints(): Array<{ rest: Array<[number, number]>, now: Array<[number, number]> | null }> {
    const pairs = (flat: Float32Array) => Array.from({ length: flat.length / 2 }, (_, i): [number, number] => [flat[i * 2]!, flat[i * 2 + 1]!])
    return this.chains.map(({ rest, at }) => ({ rest: pairs(rest), now: Number.isFinite(this.time) ? pairs(at) : null }))
  }

  /** For a package taken in place of another: its next two frames hang it as it is carried (`EarwearPhysics.hangStill`). */
  hangStill(): void {
    this.hanging = 2
  }

  /**
   * Moves the garment's vertices (`deformed`, local px, as `transform` puts them on screen) by the chains, after
   * stepping them to `time` (s). With physics off it holds them where the garment carries them; with `wind`, idle
   * air stirs them as it does the hair. Returns whether a vertex moved.
   */
  apply(time: number, physics: boolean, wind: boolean, rest: Float32Array, deformed: Float32Array, transform: Float32Array): boolean {
    const dt = Number.isFinite(this.time) ? Math.min(1 / 15, Math.max(0, time - this.time)) : 0
    const settle = !Number.isFinite(this.time) || !physics || this.hanging > 0
    if (dt > 0 || !Number.isFinite(this.time)) this.hanging = Math.max(0, this.hanging - 1)
    this.time = time
    const [a, b, , c, d, , tx, ty] = transform as unknown as number[]
    this.restMap ??= [a!, b!, c!, d!]
    for (const chain of this.chains) carry(chain, rest, deformed, a!, b!, c!, d!, tx!, ty!)
    if (settle) {
      for (const chain of this.chains) {
        chain.at.set(chain.carried)
        chain.offset.fill(0)
        chain.velocity.fill(0)
        chain.lastCarried.set(chain.carried)
        chain.carriedVelocity.fill(0)
        chain.carriedAcceleration.fill(0)
        chain.brake.reset()
      }
      return false
    }
    if (dt > 0) {
      // How hard the body pushes each joint: its carry's change of speed, no more than a body moves (about 30 face
      // heights/s², some 7 m/s²), so a jump in a pose does not fling a piece off.
      const face = this.faceHeight * Math.sqrt(Math.abs(a! * d! - b! * c!))
      const cap = 30 * face
      for (const chain of this.chains) {
        const { carried, lastCarried, carriedVelocity, carriedAcceleration } = chain
        const tip = chain.count * 2 - 2
        const swiftest = THROW * this.material.maxAngle * chain.reach * (this.weights ? lineLength(carried) : Math.hypot(carried[tip]! - carried[0]!, carried[tip + 1]! - carried[1]!))
          * 2 * Math.PI * chain.frequency[chain.count - 1]! / STOP[this.kind]
        // The joint carried fastest says how its body moves: a tilt carries a front's top and leaves its hem.
        let ledX = 0; let ledY = 0; let pushed = 0
        for (let k = 0; k < chain.count * 2; k += 2) {
          let vx = (carried[k]! - lastCarried[k]!) / dt
          let vy = (carried[k + 1]! - lastCarried[k + 1]!) / dt
          const speed = Math.hypot(vx, vy)
          if (speed > KNEE * swiftest) { const eased = softLimit(speed, swiftest) / speed; vx *= eased; vy *= eased }
          let ax = (vx - carriedVelocity[k]!) / dt
          let ay = (vy - carriedVelocity[k + 1]!) / dt
          const size = Math.hypot(ax, ay)
          if (size > cap) { ax *= cap / size; ay *= cap / size }
          // How many times over it is swung: as a sway while the push is gentle; a hard one by whether the body is
          // gathering speed (1) or losing it (-1), told from its speed halfway through this frame.
          const mx = (vx + carriedVelocity[k]!) / 2; const my = (vy + carriedVelocity[k + 1]!) / 2
          const hard = Math.min(size, cap) / face
          const gentle = 1 / (1 + (hard / GENTLE) ** 2)
          const gathering = (ax * mx + ay * my) / (Math.hypot(ax, ay) * (Math.hypot(mx, my) + 0.05 * face) || 1)
          const swung = gentle * DRIVE[this.kind] + (1 - gentle) * (STOP[this.kind] + (START - STOP[this.kind]) * (0.5 + 0.5 * gathering))
          carriedAcceleration[k] = ax * swung
          carriedAcceleration[k + 1] = ay * swung
          carriedVelocity[k] = vx
          carriedVelocity[k + 1] = vy
          if (Math.hypot(vx, vy) > Math.hypot(ledX, ledY)) { ledX = vx; ledY = vy }
          pushed = Math.max(pushed, size)
        }
        if (this.settles) chain.brake.carry(dt, ledX, ledY, pushed / (2 * Math.PI * chain.frequency[chain.count - 1]!))
        lastCarried.set(carried)
      }
      const steps = Math.max(1, Math.ceil(dt / (1 / 120)))
      for (let s = 0; s < steps; s++) {
        for (const chain of this.chains) {
          // A braked spring is a quicker one: a short chain's is stepped finer, or it would run away.
          const cuts = Math.max(1, Math.ceil(chain.brake.rate(2 * Math.PI * chain.quickest) * (dt / steps) / FINEST))
          for (let c = 0; c < cuts; c++) this.step(chain, dt / steps / cuts, wind ? time - dt + (s + 1) * dt / steps : Number.NaN)
        }
      }
    }
    for (const chain of this.chains) this.pose(chain)
    // Skin: each vertex moves as its chain has moved at its height, between the joints either side of it. Moved, not
    // turned: a wide panel turned about its chain would lift its far corner off the hem and open a fold where two
    // segments turn apart; cloth swinging sideways shears, its hem staying where it hangs. A pendant is rigid: it turns.
    const det = a! * d! - b! * c!
    if (!(Math.abs(det) > 1e-9)) return false
    let moved = false
    if (this.weights) return this.follow(this.weights, deformed, a!, b!, c!, d!, det)
    for (let v = 0; v < this.skins.length; v++) {
      const skin = this.skins[v]!
      if (!(skin.share > 0)) continue
      const lx = deformed[v * 2]!; const ly = deformed[v * 2 + 1]!
      const wx = a! * lx + c! * ly + tx!
      const wy = b! * lx + d! * ly + ty!
      const rigid = this.kind === 'pendant'
      let [mx, my] = rigid
        ? ride(this.chains[skin.chain]!, skin.segment, skin.t, wx, wy)
        : shift(this.chains[skin.chain]!, skin.segment, skin.t)
      if (skin.blend) {
        const [bx, by] = shift(this.chains[skin.blend.chain]!, skin.blend.segment, skin.blend.t)
        mx += skin.blend.weight * (bx - mx)
        my += skin.blend.weight * (by - my)
      }
      const nx = wx + skin.share * mx
      const ny = wy + skin.share * my
      // Back to the layer's own px.
      const dx = nx - tx!; const dy = ny - ty!
      const x = Math.fround((d! * dx - c! * dy) / det)
      const y = Math.fround((-b! * dx + a! * dy) / det)
      if (x !== deformed[v * 2] || y !== deformed[v * 2 + 1]) moved = true
      deformed[v * 2] = x
      deformed[v * 2 + 1] = y
    }
    return moved
  }

  /** Moves each vertex as the joints it follows have moved off where the garment carries them. */
  private follow({ start, joint, share }: ChainWeights, deformed: Float32Array, a: number, b: number, c: number, d: number, det: number): boolean {
    const offX: number[] = []
    const offY: number[] = []
    for (const { at, carried } of this.chains) {
      for (let k = 0; k < at.length; k += 2) {
        offX.push(at[k]! - carried[k]!)
        offY.push(at[k + 1]! - carried[k + 1]!)
      }
    }
    let moved = false
    for (let v = 0; v + 1 < start.length; v++) {
      let mx = 0; let my = 0
      for (let i = start[v]!; i < start[v + 1]!; i++) {
        mx += share[i]! * offX[joint[i]!]!
        my += share[i]! * offY[joint[i]!]!
      }
      if (mx === 0 && my === 0) continue
      const x = Math.fround(deformed[v * 2]! + (d * mx - c * my) / det)
      const y = Math.fround(deformed[v * 2 + 1]! + (-b * mx + a * my) / det)
      if (x !== deformed[v * 2] || y !== deformed[v * 2 + 1]) moved = true
      deformed[v * 2] = x
      deformed[v * 2 + 1] = y
    }
    return moved
  }

  /**
   * One step of a chain, in how far each joint is off where the garment carries it: a damped spring back toward
   * hanging as drawn, pushed the other way by the body's acceleration (it lags as the body starts, overshoots as it
   * stops) and aside by the air (at `time`; none when it is not a number).
   *
   * Each joint is its own spring, softer and pushed harder the further down the cloth it is, and sprung again toward
   * the line of the joint before it (the stiffer the cloth, the harder): the tip swings furthest and latest, so a
   * tail bends into its swing and whips out of it, and does not wriggle. Nothing here holds it to its lengths or its
   * limits: that is how it is posed (pose), not how it moves. Were a limit fed back into the motion, a quick move
   * would lose its start against the limit and keep all of its stop, and flick the piece the other way.
   */
  private step(chain: Chain, h: number, time: number): void {
    const { offset, velocity, carried, carriedAcceleration, frequency, count, brake } = chain
    const m = this.material
    const rootX = carried[0]!; const rootY = carried[1]!
    const [ra, rb, rc, rd] = this.restMap!
    // The air: across the picture a face height or so behind each radian (a gust crosses the figure), and down the
    // cloth too, so it ripples toward its tip; it pushes the tip most, by as much however stiff the cloth is.
    const face = this.faceHeight * Math.sqrt(Math.abs(ra * rd - rb * rc))
    const sway = !Number.isNaN(time) && m.air > 0 ? WIND_SWAY[this.kind] * m.air * chain.reach * face : 0
    const across = this.phase + rootX / Math.max(1, face)
    const drive = m.inertia
    // How hard a joint is sprung toward the line from the root through the joint before it, of its own spring, and
    // how that is damped: what keeps cloth from wriggling joint by joint.
    const straighten = 0.5 + 4 * m.bend
    const damping = brake.damping(m.damping)
    // Where the joint before hangs, and so how far it is off that: the line is drawn through what has swung, not
    // through how a held pose has sheared the garment (or that share of a shear would be passed on down the cloth
    // and grow with it, and a skirt held in a turn would hang as if the body had not turned).
    let hungX = 0; let hungY = 0
    for (let i = 1; i < count; i++) {
      const kx = carried[i * 2]!; const ky = carried[i * 2 + 1]!
      // Hanging as drawn: the way the joint hung at rest, from the root, at the length the garment carries it to.
      const lx = chain.rest[i * 2]! - chain.rest[0]!
      const ly = chain.rest[i * 2 + 1]! - chain.rest[1]!
      const restX = ra * lx + rc * ly
      const restY = rb * lx + rd * ly
      const reach = Math.hypot(kx - rootX, ky - rootY)
      const restReach = Math.hypot(restX, restY) || 1
      const targetX = m.gravity * (rootX + (restX / restReach) * reach - kx)
      const targetY = m.gravity * (rootY + (restY / restReach) * reach - ky)
      const omega = brake.rate(2 * Math.PI * frequency[i]!)
      const s = chain.along[i]!
      const lever = s ** LEVER[this.kind]
      const blown = sway ? sway * s * windAt(time, across - 0.9 * s) * omega * omega : 0
      const ux = offset[i * 2]!; const uy = offset[i * 2 + 1]!
      const vx = velocity[i * 2]!; const vy = velocity[i * 2 + 1]!
      let ax = omega * omega * (targetX - ux) - 2 * damping * omega * vx - drive * lever * carriedAcceleration[i * 2]! + blown
      let ay = omega * omega * (targetY - uy) - 2 * damping * omega * vy - drive * lever * carriedAcceleration[i * 2 + 1]!
      if (i > 1) {
        const out = (s / Math.max(1e-6, chain.along[i - 1]!)) ** LEVER[this.kind]
        const pull = straighten * omega * omega
        const drag = 2 * 0.35 * Math.sqrt(straighten) * omega
        ax += pull * (out * (offset[i * 2 - 2]! - hungX) - (ux - targetX)) + drag * (out * velocity[i * 2 - 2]! - vx)
        ay += pull * (out * (offset[i * 2 - 1]! - hungY) - (uy - targetY)) + drag * (out * velocity[i * 2 - 1]! - vy)
      }
      hungX = targetX; hungY = targetY
      velocity[i * 2] = vx + ax * h
      velocity[i * 2 + 1] = vy + ay * h
      offset[i * 2] = ux + velocity[i * 2]! * h
      offset[i * 2 + 1] = uy + velocity[i * 2 + 1]! * h
    }
    const tip = count * 2 - 2
    if (this.settles) brake.step(h, offset[tip]! - hungX, offset[tip + 1]! - hungY, velocity[tip]!, velocity[tip + 1]!)
  }

  /**
   * Where a chain's joints are drawn, from how far each has moved: held to its lengths from the root down (a swing
   * turns a piece about its root, it does not stretch it), each segment turned no further than the cloth goes,
   * softly. The motion itself is not limited (step), so a piece thrown past its limit rests there a moment and comes
   * back as it went.
   */
  private pose(chain: Chain): void {
    const { at, offset, carried, count } = chain
    at[0] = carried[0]!
    at[1] = carried[1]!
    const limit = this.material.maxAngle * chain.reach
    for (let i = 1; i < count; i++) {
      const px = at[i * 2 - 2]!; const py = at[i * 2 - 1]!
      const kx = carried[i * 2]! - carried[i * 2 - 2]!
      const ky = carried[i * 2 + 1]! - carried[i * 2 - 1]!
      const length = Math.hypot(kx, ky)
      const carriedAngle = Math.atan2(ky, kx)
      const wantX = carried[i * 2]! + offset[i * 2]! - px
      const wantY = carried[i * 2 + 1]! + offset[i * 2 + 1]! - py
      const turn = softLimit(wrap(Math.atan2(wantY, wantX) - carriedAngle), limit)
      at[i * 2] = px + Math.cos(carriedAngle + turn) * length
      at[i * 2 + 1] = py + Math.sin(carriedAngle + turn) * length
    }
  }
}

/** How far a point on screen moves riding a chain's segment rigidly: along with it, turned as it turns. */
function ride(chain: Chain, j: number, t: number, wx: number, wy: number): [number, number] {
  const k0x = chain.carried[j * 2]!; const k0y = chain.carried[j * 2 + 1]!
  const k1x = chain.carried[j * 2 + 2]!; const k1y = chain.carried[j * 2 + 3]!
  const p0x = chain.at[j * 2]!; const p0y = chain.at[j * 2 + 1]!
  const p1x = chain.at[j * 2 + 2]!; const p1y = chain.at[j * 2 + 3]!
  const angle = Math.atan2(p1y - p0y, p1x - p0x) - Math.atan2(k1y - k0y, k1x - k0x)
  const cos = Math.cos(angle)
  const sin = Math.sin(angle)
  const bx = k0x + t * (k1x - k0x); const by = k0y + t * (k1y - k0y)
  const qx = p0x + t * (p1x - p0x); const qy = p0y + t * (p1y - p0y)
  const ox = wx - bx; const oy = wy - by
  return [qx + cos * ox - sin * oy - wx, qy + sin * ox + cos * oy - wy]
}

/** How far a chain has moved off where the garment carries it at segment `j`, `t` of the way along (clamped to it). */
function shift(chain: Chain, j: number, t: number): [number, number] {
  const u = Math.max(0, Math.min(1, t))
  const k = j * 2
  const x0 = chain.at[k]! - chain.carried[k]!; const y0 = chain.at[k + 1]! - chain.carried[k + 1]!
  const x1 = chain.at[k + 2]! - chain.carried[k + 2]!; const y1 = chain.at[k + 3]! - chain.carried[k + 3]!
  return [x0 + u * (x1 - x0), y0 + u * (y1 - y0)]
}

/** How far a chain given to a bow turns, of its material's: a loop, out to a side of the knot, half as far as a tail. */
function loopReach(joints: ReadonlyArray<readonly [number, number]>): number {
  const [x0, y0] = joints[0]!
  const [x1, y1] = joints[joints.length - 1]!
  return isTail(x1 - x0, y1 - y0) ? 1 : 0.5
}

/** Whether what lies this way from a bow's knot is a tail, not a loop. */
function isTail(dx: number, dy: number): boolean {
  return dy > 0.55 * Math.abs(dx)
}

/** A chain's length along its line, joints at x, y, x, y, … */
function lineLength(at: Readonly<Float32Array>): number {
  let length = 0
  for (let k = 2; k < at.length; k += 2) length += Math.sqrt((at[k]! - at[k - 2]!) ** 2 + (at[k + 1]! - at[k - 1]!) ** 2)
  return length
}

function wrap(angle: number): number {
  return Math.atan2(Math.sin(angle), Math.cos(angle))
}

function clamp01(value: number): number {
  return Math.max(0, Math.min(1, Number.isFinite(value) ? value : 0.5))
}

function smoothstep(value: number): number {
  const t = Math.max(0, Math.min(1, value))
  return t * t * (3 - 2 * t)
}

/** Where the garment's deformation carries each joint: its nearest vertices' move, on screen. */
function carry(chain: Chain, rest: Float32Array, deformed: Float32Array, a: number, b: number, c: number, d: number, tx: number, ty: number): void {
  for (let i = 0; i < chain.count; i++) {
    let x = chain.rest[i * 2]!
    let y = chain.rest[i * 2 + 1]!
    for (let k = 0; k < 3; k++) {
      const v = chain.near[i * 3 + k]!
      const w = chain.nearWeight[i * 3 + k]!
      x += w * (deformed[v * 2]! - rest[v * 2]!)
      y += w * (deformed[v * 2 + 1]! - rest[v * 2 + 1]!)
    }
    chain.carried[i * 2] = a * x + c * y + tx
    chain.carried[i * 2 + 1] = b * x + d * y + ty
  }
}

function makeChain(joints: ReadonlyArray<[number, number]>, rest: Float32Array, drawn: readonly number[]): Chain {
  const count = joints.length
  const chain: Chain = {
    rest: new Float32Array(joints.flat()),
    count,
    near: new Int32Array(count * 3),
    nearWeight: new Float32Array(count * 3),
    at: new Float32Array(count * 2),
    offset: new Float32Array(count * 2),
    velocity: new Float32Array(count * 2),
    carried: new Float32Array(count * 2),
    lastCarried: new Float32Array(count * 2),
    carriedVelocity: new Float32Array(count * 2),
    carriedAcceleration: new Float32Array(count * 2),
    frequency: new Float32Array(count),
    quickest: 0,
    reach: 1,
    along: new Float32Array(count),
    brake: new RestBrake(),
  }
  joints.forEach(([x, y], i) => {
    const best: Array<[number, number]> = []
    for (const v of drawn) {
      const dist = Math.hypot(rest[v * 2]! - x, rest[v * 2 + 1]! - y)
      if (best.length < 3 || dist < best[2]![1]) {
        best.push([v, dist])
        best.sort((p, q) => p[1] - q[1])
        if (best.length > 3) best.pop()
      }
    }
    const weights = best.map(([, dist]) => 1 / Math.max(1, dist))
    const sum = weights.reduce((s, w) => s + w, 0) || 1
    best.forEach(([v], k) => {
      chain.near[i * 3 + k] = v
      chain.nearWeight[i * 3 + k] = weights[k]! / sum
    })
  })
  return chain
}

/** Joints along a line from the root to the tip, `segments` of them. */
function line(x0: number, y0: number, x1: number, y1: number, segments: number): Array<[number, number]> {
  return Array.from({ length: segments + 1 }, (_, i) => [x0 + (x1 - x0) * i / segments, y0 + (y1 - y0) * i / segments])
}

/** Where a point is along a chain: its segment and how far along it (clamped to the chain, extended past its tip). */
function along(joints: ReadonlyArray<[number, number]>, x: number, y: number): { segment: number, t: number, before: number } {
  let best = { segment: 0, t: 0, before: 0, dist: Infinity }
  for (let j = 0; j < joints.length - 1; j++) {
    const [x0, y0] = joints[j]!
    const [x1, y1] = joints[j + 1]!
    const ex = x1 - x0; const ey = y1 - y0
    const len2 = ex * ex + ey * ey || 1
    const raw = ((x - x0) * ex + (y - y0) * ey) / len2
    const t = Math.max(j === 0 ? -Infinity : 0, Math.min(j === joints.length - 2 ? Infinity : 1, raw))
    const cx = x0 + Math.max(0, Math.min(1, t)) * ex; const cy = y0 + Math.max(0, Math.min(1, t)) * ey
    const dist = Math.hypot(x - cx, y - cy)
    if (dist < best.dist) best = { segment: j, t, before: j === 0 ? -raw * Math.sqrt(len2) : 0, dist }
  }
  return { segment: best.segment, t: Math.max(0, best.t), before: best.before }
}

/** The chains a piece is rigged with, by its kind, and each vertex's place on them. */
function buildChains(kind: PieceKind, points: ReadonlyArray<[number, number]>, rest: Float32Array, drawn: readonly number[], anchorX: number, anchorY: number, link?: ReadonlyArray<readonly [number, number]>): {
  chains: Array<Array<[number, number]>>
  skins: Skin[]
  /** Each chain's turn, of its material's (1 unless said). */
  reaches?: number[]
} {
  // (`link`, for a pendant: the one it is given.)
  const [ax, ay] = link?.[0] ?? [anchorX, anchorY]
  const count = rest.length / 2
  const skins: Skin[] = Array.from({ length: count }, () => ({ chain: 0, segment: 0, t: 0, share: 0 }))
  const chains: Array<Array<[number, number]>> = []
  let x0 = Infinity; let y0 = Infinity; let x1 = -Infinity; let y1 = -Infinity
  for (const [x, y] of points) { x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y) }
  const size = Math.max(1, Math.min(x1 - x0, y1 - y0))
  const assign = (chain: number, joints: Array<[number, number]>, v: number, share: number): void => {
    const { segment, t } = along(joints, rest[v * 2]!, rest[v * 2 + 1]!)
    skins[v] = { chain, segment, t, share }
  }
  if (kind === 'bow') {
    // The knot is where it is tied; around it, four arms: a loop each side, a tail each side below.
    const knot = Math.max(4, 0.16 * size)
    const groups: number[][] = [[], [], [], []]
    const groupOf = (x: number, y: number): number => {
      const dx = x - ax; const dy = y - ay
      return (dx < 0 ? 0 : 1) + (isTail(dx, dy) ? 2 : 0)
    }
    for (let v = 0; v < count; v++) {
      const x = rest[v * 2]!; const y = rest[v * 2 + 1]!
      if (Math.hypot(x - ax, y - ay) > knot) groups[groupOf(x, y)]!.push(v)
    }
    const isDrawn = new Set(drawn)
    const reaches: number[] = []
    groups.forEach((members, group) => {
      const drawnMembers = members.filter(v => isDrawn.has(v))
      if (drawnMembers.length < 3) return
      let tip = drawnMembers[0]!; let far = -1
      for (const v of drawnMembers) {
        const dist = Math.hypot(rest[v * 2]! - ax, rest[v * 2 + 1]! - ay)
        if (dist > far) { far = dist; tip = v }
      }
      const joints = line(ax, ay, rest[tip * 2]!, rest[tip * 2 + 1]!, 4)
      const index = chains.push(joints) - 1
      reaches.push(group < 2 ? 0.5 : 1)
      for (const v of members) {
        const dist = Math.hypot(rest[v * 2]! - ax, rest[v * 2 + 1]! - ay)
        assign(index, joints, v, smoothstep((dist - knot) / knot))
      }
    })
    return { chains, skins, reaches }
  }
  if (kind === 'collar') {
    // Sewn on at the neck (its anchor): each side's shoulder flap and front point lag, the more the further out.
    const groups: number[][] = [[], [], [], []]
    const isDrawn = new Set(drawn)
    for (let v = 0; v < count; v++) {
      const dx = rest[v * 2]! - ax; const dy = rest[v * 2 + 1]! - ay
      groups[(dx < 0 ? 0 : 1) + (Math.abs(dx) > 1.2 * Math.max(0, dy) ? 0 : 2)]!.push(v)
    }
    groups.forEach((members) => {
      const own = members.filter(v => isDrawn.has(v))
      if (own.length < 3) return
      let tip = own[0]!; let far = -1
      for (const v of own) {
        const dist = Math.hypot(rest[v * 2]! - ax, rest[v * 2 + 1]! - ay)
        if (dist > far) { far = dist; tip = v }
      }
      const joints = line(ax, ay, rest[tip * 2]!, rest[tip * 2 + 1]!, 3)
      const index = chains.push(joints) - 1
      const inner = 0.4 * far
      for (const v of members) {
        const dist = Math.hypot(rest[v * 2]! - ax, rest[v * 2 + 1]! - ay)
        assign(index, joints, v, smoothstep((dist - inner) / (far - inner)))
      }
    })
    return { chains, skins }
  }
  if (kind === 'skirt') {
    // From the waist (its top, by its anchor) to the hem, LANES chains side by side across it; each vertex rides the
    // two it is between, by where it is across its row's width.
    const LANES = 5
    const top = Math.max(y0, Math.min(ay, y1))
    const span = Math.max(1, y1 - top)
    const extent = (from: number, to: number): [number, number] => {
      const xs = points.filter(([, y]) => y >= from && y <= to).map(([x]) => x)
      return xs.length ? [Math.min(...xs), Math.max(...xs)] : [x0, x1]
    }
    const [wl, wr] = extent(top, top + 0.15 * span)
    const [hl, hr] = extent(y1 - 0.15 * span, y1)
    for (let k = 0; k < LANES; k++) {
      const f = k / (LANES - 1)
      chains.push(line(wl + f * (wr - wl), top, hl + f * (hr - hl), y1, 4))
    }
    const fade = Math.max(1, 0.15 * span)
    for (let v = 0; v < count; v++) {
      const x = rest[v * 2]!; const y = rest[v * 2 + 1]!
      const g = Math.max(0, Math.min(1, (y - top) / span))
      const left = wl + g * (hl - wl); const right = wr + g * (hr - wr)
      const across = Math.max(0, Math.min(1, (x - left) / Math.max(1, right - left))) * (LANES - 1)
      const lane = Math.min(LANES - 2, Math.floor(across))
      const share = smoothstep((y - top) / fade)
      const main = along(chains[lane]!, x, y)
      const next = along(chains[lane + 1]!, x, y)
      skins[v] = { chain: lane, segment: main.segment, t: main.t, share, blend: { chain: lane + 1, segment: next.segment, t: next.t, weight: across - lane } }
    }
    return { chains, skins }
  }
  if (kind === 'panel') {
    // Down its middle from its top edge, by the middle of what is drawn at each height.
    const top = Math.max(y0, Math.min(ay, y1))
    const levels = 5
    const joints: Array<[number, number]> = [[ax, top]]
    for (let k = 1; k <= levels; k++) {
      const yk = top + (y1 - top) * k / levels
      const band = (y1 - top) / levels / 2
      const xs = points.filter(([, y]) => Math.abs(y - yk) <= band).map(([x]) => x)
      joints.push([xs.length ? (Math.min(...xs) + Math.max(...xs)) / 2 : joints[k - 1]![0], yk])
    }
    chains.push(joints)
    const fade = Math.max(1, 0.12 * (y1 - top))
    for (let v = 0; v < count; v++) assign(0, joints, v, smoothstep((rest[v * 2 + 1]! - top) / fade))
    return { chains, skins }
  }
  // A rope or a pendant: from its anchor to its far end.
  let tx = ax; let ty = ay; let far = -1
  for (const [x, y] of points) {
    const dist = Math.hypot(x - ax, y - ay)
    if (dist > far) { far = dist; tx = x; ty = y }
  }
  if (link) { [tx, ty] = link[1]!; far = Math.hypot(tx - ax, ty - ay) }
  const joints = kind === 'pendant' ? line(ax, ay, tx, ty, 1) : line(ax, ay, tx, ty, 5)
  chains.push(joints)
  const hold = Math.max(2, 0.06 * far)
  for (let v = 0; v < count; v++) {
    const { before } = along(joints, rest[v * 2]!, rest[v * 2 + 1]!)
    const dist = Math.hypot(rest[v * 2]! - ax, rest[v * 2 + 1]! - ay)
    assign(0, joints, v, before > 0 ? 0 : smoothstep(dist / hold))
  }
  return { chains, skins }
}

/**
 * The physics of a layer that is a piece of a split garment, with a moving part drawn alone in it, or of a layer whose
 * part the package gives chains (givenChains.ts), a worn one's too; null for any other layer. Its rest mesh is in
 * canvas px; `indices` say which vertices are drawn; `name` is the package's for it.
 */
export function piecePhysicsFor(
  source: Readonly<Anime25DPlaybackLayer>,
  profile: Anime25DPartProfile | undefined,
  label: string | undefined,
  rest: Float32Array,
  indices: Uint16Array,
  face: Readonly<{ y0: number, y1: number }>,
  name = source.name,
): PiecePhysics | null {
  const given = givenChainsOf(source, name, profile)
  // A garment's piece only: what is worn on the ear, in the hair or in the hand swings its own way (earwearPhysics.ts).
  const part = given?.part ?? (isGarmentPiece(source) ? profile?.parts.find(p => p.layer === source.name && p.separate && p.motion !== 'rigid') : undefined)
  if (!part) return null
  // Its own vertices: those drawn, within the part's box (a piece meshed on even cells, as one under a collar's
  // contact lines is, is drawn over its garment's whole rectangle). Chains given say themselves where it is.
  const [bx0, by0, bx1, by1] = part.box
  const margin = 0.05 * Math.max(bx1 - bx0, by1 - by0)
  const inBox = (v: number): boolean => {
    const x = rest[v * 2]!; const y = rest[v * 2 + 1]!
    return x >= bx0 - margin && x <= bx1 + margin && y >= by0 - margin && y <= by1 + margin
  }
  const drawn = [...new Set(indices)].filter(v => given !== null || inBox(v))
  if (drawn.length < 3) return null
  let x0 = Infinity; let y0 = Infinity; let x1 = -Infinity; let y1 = -Infinity
  for (const v of drawn) {
    x0 = Math.min(x0, rest[v * 2]!); x1 = Math.max(x1, rest[v * 2]!)
    y0 = Math.min(y0, rest[v * 2 + 1]!); y1 = Math.max(y1, rest[v * 2 + 1]!)
  }
  const slug = (source.piece ?? name).split(':')[1] ?? ''
  const named = pieceKindOf(part, [slug, label ?? '', part.name], { w: x1 - x0, h: y1 - y0 })
  // A charm given more than one straight link is to bend, as a cord does.
  const kind = given && named === 'pendant' && (given.chains.length > 1 || given.chains[0]!.length > 2) ? 'rope' : named
  return new PiecePhysics(kind, pieceMaterialOf(part, kind), rest, drawn, part.anchor, face.y1 - face.y0, pieceSettles(kind, part, face), given?.chains ?? null)
}
