import type { Anime25DPart, Anime25DPartProfile, Anime25DPlayback, Anime25DPlaybackLayer } from '../package/types'
import type {
  Anime25DAttachmentPixels,
  Anime25DLayerAttachment,
} from './layerAttachment'
import type { PendulumTuning } from './partPhysics'
import { movingPartIn, PENDULUM_DEFAULT, pendulumTuning } from './partPhysics'
import { cutFrom } from './partSplit'
import { RestBrake } from './restBrake'

/**
 * What swings from a layer's attachment: a part the inventory says hangs
 * swings by what it is made of; an earring it said nothing of still swings
 * when its drawing hangs.
 */
export function bindHangingPhysics(
  source: Anime25DPlaybackLayer,
  attachment: Pick<Anime25DLayerAttachment, 'x' | 'y'> | null,
  playback: Pick<Anime25DPlayback, 'partProfile' | 'anchors'> & Partial<Pick<Anime25DPlayback, 'layers'>>,
  readPixels: (source: Anime25DPlaybackLayer) => Anime25DAttachmentPixels | null,
): EarwearPhysics | null {
  const faceHeight = playback.anchors.face.y1 - playback.anchors.face.y0
  // A part drawn alone in its layer, or cut out to one, swings its layer; one
  // drawn with other things only marks where its host sways or is cut.
  const part = movingPartIn(playback.partProfile, source.name)
  const own = part && (part.separate || cutFrom(source) !== undefined)
  if (part && own && attachment && source.role === 'headwear' && cutFrom(source) === undefined) {
    // A head ornament is pinned in the hair: only what hangs from it swings.
    const from = ornamentHangStart(source, readPixels(source))
    return from ? bindPartPhysics(source, attachment, part, faceHeight, playback.anchors.face.cx, from, false) : null
  }
  if (part && own && attachment) {
    // A charm cut out of her hair or of a head ornament rings out as they do; any other is brought to rest (restBrake.ts).
    const host = cutFrom(source) !== undefined ? playback.layers?.find(layer => layer.name === part.layer)?.role : undefined
    return bindPartPhysics(source, attachment, part, faceHeight, playback.anchors.face.cx, null, !(host === 'headwear' || host?.endsWith('hair')))
  }
  return source.role === 'earwear' ? bindEarwearPhysics(source, attachment, readPixels(source), faceHeight) : null
}

/** Rows of a head ornament filled less than this share of its fullest row hang from it: chains, tassels. */
const HANG_COVER = 0.45
/** Less than this share of a head ornament hanging below the piece pinned in the hair is nothing that swings. */
const HANG_MIN = 0.15
/** The share of what hangs that the swing takes to take over below the pinned piece. */
const HANG_BLEND = 0.08

/**
 * Where a head ornament drawn whole in its layer starts to hang: below the
 * last row it fills at least HANG_COVER as much as its fullest row, under the
 * middle of what hangs there. Above is the piece pinned in the hair, which
 * goes with the head and never swings. Null when too little hangs below it.
 */
export function ornamentHangStart(
  source: Pick<Anime25DPlaybackLayer, 'x' | 'y' | 'w' | 'h'>,
  art: Anime25DAttachmentPixels | null,
): { x: number; y: number } | null {
  if (!art || art.width <= 0 || art.height <= 0 || art.pixels.length !== art.width * art.height * 4) return null
  const cover = new Float32Array(art.height)
  let fullest = 0
  let bottom = -1
  for (let y = 0; y < art.height; y++) {
    for (let x = 0; x < art.width; x++) { if (art.pixels[(y * art.width + x) * 4 + 3] >= 32) cover[y]++
}
    fullest = Math.max(fullest, cover[y])
    if (cover[y] > 0) bottom = y
  }
  if (fullest <= 0) return null
  let pinned = -1
  for (let y = 0; y <= bottom; y++) { if (cover[y] >= fullest * HANG_COVER) pinned = y
}
  if (pinned < 0 || bottom - pinned < (bottom + 1) * HANG_MIN) return null
  // Across, the middle of the top of what hangs.
  const band = Math.min(bottom, pinned + Math.max(2, Math.round((bottom - pinned) * 0.1)))
  let sum = 0
  let count = 0
  for (let y = pinned + 1; y <= band; y++) {
    for (let x = 0; x < art.width; x++) {
      if (art.pixels[(y * art.width + x) * 4 + 3] < 32) continue
      sum += x + 0.5
      count++
    }
  }
  if (!count) return null
  return {
    x: source.x + (sum / count / art.width) * source.w,
    y: source.y + ((pinned + 1) / art.height) * source.h,
  }
}

/** How far down a cut piece the swing takes over from its host, as a share of its length. */
const BEND_REACH = 0.6
/** A piece this stiff or stiffer bends only over its link, this share of its length. */
const BEND_STIFFNESS = 0.5
const LINK_REACH = 0.25

/**
 * A piece cut out of the layer it shared (partSplit) bends from its cut
 * instead of swinging stiff: its top stays on its host and its swing takes
 * over below, so the cut never opens. Each vertex's share of the swing.
 */
export function bindHangBend(layer: {
  source: Anime25DPlaybackLayer
  rest: Float32Array
  deformed?: Float32Array | null
  attachment: Pick<Anime25DLayerAttachment, 'y'> | null
  earwearPhysics?: EarwearPhysics | null
  hangBend?: Float32Array | null
}, profile: Anime25DPartProfile | undefined): void {
  const { source, rest, attachment } = layer
  layer.hangBend = null
  // Ribbon and cloth bend over much of their length; a gem or a charm of metal
  // only at its link, and swings whole below it.
  const part = movingPartIn(profile, source.name)
  const from = layer.earwearPhysics?.from
  if (layer.earwearPhysics && from) {
    // A head ornament: the pinned piece stays on its host, what hangs below swings.
    const blend = HANG_BLEND * Math.max(1, source.y + source.h - from.y)
    const weights = new Float32Array(rest.length / 2)
    for (let i = 0; i < weights.length; i++) {
      const t = clamp((rest[i * 2 + 1] - from.y) / blend, 0, 1)
      weights[i] = t * t * (3 - 2 * t)
    }
    layer.hangBend = weights
    layer.deformed = rest.slice()
    return
  }
  if (!layer.earwearPhysics || !attachment || cutFrom(source) === undefined || !part) return
  const share = part.stiffness >= BEND_STIFFNESS ? LINK_REACH : BEND_REACH
  const reach = share * Math.max(1, source.y + source.h - attachment.y)
  const weights = new Float32Array(rest.length / 2)
  for (let i = 0; i < weights.length; i++) {
    const t = clamp((rest[i * 2 + 1] - attachment.y) / reach, 0, 1)
    weights[i] = t * t * (3 - 2 * t)
  }
  layer.hangBend = weights
  layer.deformed = rest.slice()
}

/**
 * Bends a cut piece's vertices by its swing: `host` carries it as drawn,
 * `swung` where its swing would carry it whole (both column-major 3×3).
 * Returns whether a vertex is elsewhere than the GPU has it (`onGpu`), however
 * little: a slow swing moves next to nothing each frame, and left unsent would
 * be drawn further and further from where it is.
 */
export function bendHanging(
  weights: Readonly<Float32Array>,
  host: Readonly<Float32Array>,
  swung: Readonly<Float32Array>,
  rest: Readonly<Float32Array>,
  deformed: Float32Array,
  onGpu: Readonly<Float32Array>,
): boolean {
  const det = host[0] * host[4] - host[3] * host[1]
  if (!det) return false
  // The swing in the piece's own space: host⁻¹ · swung.
  const ia = host[4] / det
  const ib = -host[1] / det
  const ic = -host[3] / det
  const id = host[0] / det
  const r0 = ia * swung[0] + ic * swung[1]
  const r1 = ib * swung[0] + id * swung[1]
  const r3 = ia * swung[3] + ic * swung[4]
  const r4 = ib * swung[3] + id * swung[4]
  const r6 = ia * (swung[6] - host[6]) + ic * (swung[7] - host[7])
  const r7 = ib * (swung[6] - host[6]) + id * (swung[7] - host[7])
  let moved = false
  for (let i = 0; i < weights.length; i++) {
    const x = rest[i * 2]
    const y = rest[i * 2 + 1]
    const w = weights[i]
    const nx = x + w * (r0 * x + r3 * y + r6 - x)
    const ny = y + w * (r1 * x + r4 * y + r7 - y)
    deformed[i * 2] = nx
    deformed[i * 2 + 1] = ny
    moved ||= deformed[i * 2] !== onGpu[i * 2] || deformed[i * 2 + 1] !== onGpu[i * 2 + 1]
  }
  return moved
}

/** A rigid pendant, not a deformable strand; it needs nothing in the package beyond its drawing. */
export function bindEarwearPhysics(
  source: Anime25DPlaybackLayer,
  attachment: Pick<Anime25DLayerAttachment, 'y'> | null,
  art: Anime25DAttachmentPixels | null,
  faceHeight: number,
): EarwearPhysics | null {
  if (
    source.role !== 'earwear' ||
    !attachment ||
    !art ||
    source.phys ||
    source.fade
  ) {
    return null
}
  if (
    art.width <= 0 ||
    art.height <= 0 ||
    art.pixels.length !== art.width * art.height * 4
  ) {
    return null
}
  let left = art.width
  let right = -1
  let top = art.height
  let bottom = -1
  for (let y = 0; y < art.height; y++) {
    for (let x = 0; x < art.width; x++) {
      if (art.pixels[(y * art.width + x) * 4 + 3] < 32) continue
      left = Math.min(left, x)
      right = Math.max(right, x)
      top = Math.min(top, y)
      bottom = Math.max(bottom, y)
    }
  }
  if (right < left || bottom < top || faceHeight <= 0) return null
  const width = ((right - left + 1) * source.w) / art.width
  const height = ((bottom - top + 1) * source.h) / art.height
  // Conservative silhouette evidence: studs and unresolved paired drawings stay rigid.
  if (height < faceHeight * 0.09 || height < width * 1.25) return null
  const length =
    source.y + ((bottom + 1) * source.h) / art.height - attachment.y
  if (length <= 0) return null
  return new EarwearPhysics(length, faceHeight, source.side === 'L' ? -1 : 1)
}

/**
 * A part the inventory (partProfile) says hangs and swings (partPhysics), whatever
 * its layer: its pendulum runs from its anchor to the bottom of its drawing,
 * tuned by what it is made of.
 */
export function bindPartPhysics(
  source: Anime25DPlaybackLayer,
  attachment: Pick<Anime25DLayerAttachment, 'x' | 'y'> | null,
  part: Readonly<Anime25DPart>,
  faceHeight: number,
  centerX: number,
  from: Readonly<{ x: number; y: number }> | null = null,
  settles = true,
): EarwearPhysics | null {
  if (!attachment || faceHeight <= 0) return null
  const pivot = from ?? attachment
  const length = Math.max(source.y + source.h, from ? 0 : part.box[3]) - pivot.y
  if (!(length > faceHeight * 0.05)) return null
  return new EarwearPhysics(length, faceHeight, attachment.x < centerX ? -1 : 1, pendulumTuning(part), from, settles)
}

/**
 * Damped angular pendula driven by support acceleration, with a rigid 3D projection.
 * Its drive, its pendulum state and the transform it writes are kept apart;
 * constants are artistic, not
 * measured jewellery properties. There is no wind/random forcing at rest.
 */
export class EarwearPhysics {
  private time: number | null = null
  private x = 0
  private y = 0
  private z = 0
  private vx = 0
  private vy = 0
  private vz = 0
  private hasVelocity = false
  private roll = 0
  private rollVelocity = 0
  private pitch = 0
  private pitchVelocity = 0
  private hanging = 0
  private readonly brake = new RestBrake()

  constructor(
    /** From where it hangs to its foot, canvas pixels. */
    readonly length: number,
    private readonly faceHeight: number,
    private readonly side: number,
    private readonly tuning: Readonly<PendulumTuning> = PENDULUM_DEFAULT,
    /** Where it hangs from when that is not its attachment: the bottom of a head ornament's pinned piece. */
    readonly from: Readonly<{ x: number; y: number }> | null = null,
    /** Whether it is brought to rest once what it hangs from is still (restBrake.ts), or rings out as its spring does. */
    private readonly settles = true,
  ) {}

  /**
   * For a package taken in place of another: its next two frames hang it still as it hangs from where they find its
   * host, the first of them on bones not yet posed, rather than carried as drawn and then swung by the jump.
   */
  hangStill(): void {
    this.hanging = 2
  }

  /**
   * Called after the host's final mesh; matrix must be freshly written each frame.
   * `keyRoll`, for a keyed earring: the rotation of the host's key at the
   * anchor, which its vertices have taken off (the carry is to bring it back).
   * The pendulum swings about the keyed pose: it hangs from the host's carry
   * without that rotation, gives it back, and leaves foreshortening to the key.
   */
  apply(
    a: Pick<Anime25DLayerAttachment, 'x' | 'y'>,
    m: Float32Array,
    time: number,
    yaw: number,
    nod: number,
    enabled: boolean,
    keyRoll: number | null = null,
    ahead = 0,
  ): void {
    if (this.from) a = this.from
    const x = m[0] * a.x + m[3] * a.y + m[6]
    const y = m[1] * a.x + m[4] * a.y + m[7]
    // Depth is unavailable in the raster host mesh. This is an explicit bounded
    // pose-derived proxy, not a second application of its screen-space translation.
    // (`ahead`: how far toward the viewer a standing figure's lean has carried the head besides, pixels.)
    const z = this.faceHeight * (this.side * yaw * 0.12 + nod * 0.08) + ahead
    const dt = this.time === null ? 0 : time - this.time
    const hostRoll = Math.atan2(m[1], m[0]) - (keyRoll ?? 0)
    if (enabled && this.hanging > 0) {
      if (dt !== 0 || this.time === null) this.hanging -= 1
      // Where the spring below rests: a share of the host's roll, and no pitch.
      this.roll = hostRoll * 0.15
      this.pitch = 0
      this.rollVelocity = this.pitchVelocity = 0
      this.hasVelocity = false
    } else if (
      !enabled ||
      this.time === null ||
      dt < 0 ||
      dt > 0.1 ||
      Math.hypot(x - this.x, y - this.y, z - this.z) > this.faceHeight * 0.4
    ) {
      this.brake.reset()
      this.roll = hostRoll
      this.pitch = 0
      this.rollVelocity = this.pitchVelocity = 0
      this.hasVelocity = false
    } else if (dt > 0) {
      const vx = (x - this.x) / dt
      const vy = (y - this.y) / dt
      const vz = (z - this.z) / dt
      const limit = this.faceHeight * 30
      const ax = this.hasVelocity
        ? clamp((vx - this.vx) / dt, -limit, limit)
        : 0
      const ay = this.hasVelocity
        ? clamp((vy - this.vy) / dt, -limit, limit)
        : 0
      const az = this.hasVelocity
        ? clamp((vz - this.vz) / dt, -limit, limit)
        : 0
      const omega2 = clamp((this.faceHeight / this.length) * 24, 36, 180) * this.tuning.stiffness
      const omega = Math.sqrt(omega2)
      if (this.settles && this.hasVelocity) this.brake.carry(dt, vx, vz, Math.hypot(ax, ay, az) / omega)
      const rollLimit = 0.65 * this.tuning.reach
      const pitchLimit = 0.55 * this.tuning.reach
      const count = Math.ceil(dt * 240)
      const h = dt / count
      for (let i = 0; i < count; i++) {
        const rate = this.brake.rate(omega)
        const spring = rate * rate
        const damping = 2 * this.brake.damping(this.tuning.damping / 2) * rate
        this.rollVelocity +=
          (-spring * Math.sin(this.roll - hostRoll * 0.15) -
            damping * this.rollVelocity +
            (ax * Math.cos(this.roll) + ay * Math.sin(this.roll)) /
              this.length) *
          h
        this.pitchVelocity +=
          (-spring * Math.sin(this.pitch) -
            damping * this.pitchVelocity +
            (-az * Math.cos(this.pitch) + ay * Math.sin(this.pitch)) /
              this.length) *
          h
        this.roll += this.rollVelocity * h
        this.pitch += this.pitchVelocity * h
        // Its foot goes against the roll, and with the pitch.
        if (this.settles) this.brake.step(h, hostRoll * 0.15 - this.roll, this.pitch, -this.rollVelocity, this.pitchVelocity)
        if (Math.abs(this.roll) > rollLimit) {
          this.roll = clamp(this.roll, -rollLimit, rollLimit)
          this.rollVelocity = 0
        }
        if (Math.abs(this.pitch) > pitchLimit) {
          this.pitch = clamp(this.pitch, -pitchLimit, pitchLimit)
          this.pitchVelocity = 0
        }
      }
      this.vx = vx
      this.vy = vy
      this.vz = vz
      this.hasVelocity = true
    }
    if (dt !== 0 || this.time === null) {
      this.x = x
      this.y = y
      this.z = z
      this.time = time
    }
    if (!enabled) return
    const c = Math.cos(this.roll)
    const s = Math.sin(this.roll)
    const cp = Math.cos(this.pitch)
    const sp = Math.sin(this.pitch)
    const twist = keyRoll === null ? clamp(yaw * 0.4, -0.45, 0.45) : 0
    const ct = Math.cos(twist)
    const st = Math.sin(twist)
    // XY projection of Rz(roll) Rx(pitch) Ry(twist): no stretching in 3D,
    // no invented back-face texture and no modification of draw order.
    const m0 = c * ct - s * sp * st
    const m1 = s * ct + c * sp * st
    const m3 = -s * cp
    const m4 = c * cp
    // Then Rz(keyRoll), the key's rotation the vertices took off.
    const kc = Math.cos(keyRoll ?? 0)
    const ks = Math.sin(keyRoll ?? 0)
    m[0] = m0 * kc + m3 * ks
    m[1] = m1 * kc + m4 * ks
    m[3] = m3 * kc - m0 * ks
    m[4] = m4 * kc - m1 * ks
    m[6] = x - m[0] * a.x - m[3] * a.y
    m[7] = y - m[1] * a.x - m[4] * a.y
  }
}

function clamp(v: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, v))
}

/** An earring hung this far out from the face's middle, as a share of its half-width, is on a side of the head. */
const EAR_SIDE_OUT = 0.3

/** Which side of the head an earring hangs on (+1 the right of the picture), or 0 in front of the face. */
export function earSideOf(x: number, face: Readonly<{ cx: number; x0: number; x1: number }>): number {
  const out = (x - face.cx) / Math.max(1, (face.x1 - face.x0) / 2)
  return Math.abs(out) < EAR_SIDE_OUT ? 0 : Math.sign(out)
}

/** An earring drawn over the face by more than this share of it lies on it; one beside it only touches its edge. */
const LIES_ON_FACE = 0.02

/** Whether an earring, all its layers together (`pieces`), is drawn over the face at rest: it stays there, in front, however the head turns. */
export function liesOnFace(
  pieces: readonly (readonly [source: Readonly<{ x: number; y: number; w: number; h: number }>, pixels: Readonly<Anime25DAttachmentPixels> | null])[],
  face: Readonly<{ x: number; y: number; w: number; h: number }>,
  facePixels: Readonly<Anime25DAttachmentPixels> | null,
): boolean {
  if (!facePixels) return false
  let drawn = 0
  let over = 0
  for (const [source, pixels] of pieces) {
    if (!pixels) continue
    for (let row = 0; row < pixels.height; row++) {
      for (let column = 0; column < pixels.width; column++) {
        if (pixels.pixels[(row * pixels.width + column) * 4 + 3] < 128) continue
        drawn++
        const x = Math.floor(((source.x + ((column + 0.5) * source.w) / pixels.width - face.x) * facePixels.width) / face.w)
        const y = Math.floor(((source.y + ((row + 0.5) * source.h) / pixels.height - face.y) * facePixels.height) / face.h)
        if (x < 0 || y < 0 || x >= facePixels.width || y >= facePixels.height) continue
        if (facePixels.pixels[(y * facePixels.width + x) * 4 + 3] >= 128) over++
      }
    }
  }
  return over > drawn * LIES_ON_FACE
}

/** An ear drawn past the face's edge by more than this share of the face's half-width is a long one. */
const LONG_EAR_OUT = 0.5

/**
 * Whether the ear on a side of the head, among the figure's `layers`, is a long one (an elf's): it still stands out past
 * the cheek at a full turn away, its earring with it, where a plain one has gone behind. A layer reaching up over the face
 * says nothing of it: a cat's ears may be drawn there, in one with her own.
 */
export function longEar(side: number, face: Readonly<{ x0: number; x1: number; y0: number }>, layers: readonly Readonly<{ role: string; x: number; y: number; w: number }>[]): boolean {
  return layers.some((ear) => ['ears', 'ears-l', 'ears-r'].includes(ear.role) && ear.y >= face.y0 &&
    (side > 0 ? ear.x + ear.w - face.x1 : face.x0 - ear.x) > LONG_EAR_OUT * (face.x1 - face.x0) / 2)
}
