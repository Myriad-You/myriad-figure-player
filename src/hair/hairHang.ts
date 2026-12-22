import { bodyLeanShare } from '../head/poseScale'
import { hairHangShare } from './hairPhysics'

/** Heights the hang is worked out at, from where it starts down to the layer's lowest hair. */
const HANG_STEPS = 32
/** The share of a head tilt that the lowest hair still takes. */
const HAIR_DRAPE_ROLL_FLOOR = 0.2

/**
 * How one layer of hair hangs back from a tilt of the head, toward the vertical: gravity stays down while the head
 * tilts. Hair lies on the head down to the eyes and hangs free below the chin, so what hangs back is a height's, the
 * same all across the layer: hair side by side moves together, however high each of its locks starts in the drawing.
 */
export interface HairHang {
  /** How much of its tilt hair hanging free gives up, by its longest lock. */
  share: number
  /** Where it starts to hang (the eyes) and hangs free (the chin). */
  heldY: number
  freeY: number
  /** Between two of the heights it is worked out at. */
  stepY: number
  /** This frame's offset at each of them, from the hair carried with the head. */
  x: Float64Array
  y: Float64Array
}

/** What of a frame the hair's carry reads (secondaryDeformation.ts). */
export interface HairCarryFrame {
  headRollAngle?: number
  hairDrapeLength?: number
  bodyPivotY?: number
  bodyBendHeight?: number
  neckPivotY: number
  neckBottom: number
  /** A standing figure's bones, which carry its head's layers whole; a bust has none. */
  figure?: object | null
}

/** The share of the head's roll the head's layers (`head`), or what follows the head, take at a height. */
export function headRollShare(y: number, frame: Readonly<HairCarryFrame>, head: boolean): number {
  if (!(y > frame.neckBottom)) return 1
  // Anything the canvas cuts stays on the cut, so a tilt carried below
  // the neck fades out toward it the way the torso's own lean does.
  const share = frame.bodyBendHeight ? bodyLeanShare(y, frame.bodyPivotY ?? y, frame.bodyBendHeight) : 1
  if (!head || !frame.hairDrapeLength) return share
  // Long hair hangs over the shoulders: it swings with a tilted head
  // near the neck, but its lower length rests on the body.
  const t = Math.max(0, Math.min(1, (y - frame.neckBottom) / frame.hairDrapeLength))
  return share * (1 - (1 - HAIR_DRAPE_ROLL_FLOOR) * (t * t * (3 - 2 * t)))
}

/** The hang of a layer whose lowest hair is at `bottomY` and whose locks are `lengthRatios` face heights long; null where none hangs. */
export function bindHairHang(
  lengthRatios: readonly number[],
  frontHair: boolean,
  face: { cy: number; y1: number },
  bottomY: number,
): HairHang | null {
  const share = hairHangShare(Math.max(0, ...lengthRatios), frontHair)
  if (!(share > 0) || !(bottomY > face.cy)) return null
  return {
    share,
    heldY: face.cy,
    freeY: Math.max(face.cy + 1, face.y1),
    stepY: (bottomY - face.cy) / HANG_STEPS,
    x: new Float64Array(HANG_STEPS + 1),
    y: new Float64Array(HANG_STEPS + 1),
  }
}

/**
 * Works out this frame's hang: down the hair from where it starts, each piece as the head's roll carries it (it takes
 * less of the roll lower down, headRollShare) turned back by its share of the tilt it is left with, so it keeps its
 * length. `bodyTilt` is what the body's lean adds to the roll: down a bust less and less of it (the shader turns the
 * layer afterwards), and all of it down a standing figure's hair, which its chest has turned already.
 */
export function writeHairHang(hang: HairHang, frame: Readonly<HairCarryFrame>, bodyTilt: number): void {
  const roll = frame.headRollAngle ?? 0
  if (roll === 0 && bodyTilt === 0) {
    hang.x.fill(0)
    hang.y.fill(0)
    return
  }
  const carried = (y: number) => {
    const angle = roll * headRollShare(y, frame, true)
    return { x: -(y - frame.neckPivotY) * Math.sin(angle), y: (y - frame.neckPivotY) * Math.cos(angle) }
  }
  const standing = Boolean(frame.figure)
  const lean = (y: number) => (!standing && frame.bodyBendHeight ? bodyLeanShare(y, frame.bodyPivotY ?? y, frame.bodyBendHeight) : 1)
  let above = carried(hang.heldY)
  let across = 0
  let down = 0
  for (let step = 1; step < hang.x.length; step++) {
    const y = hang.heldY + hang.stepY * step
    const middle = y - hang.stepY / 2
    const below = carried(y)
    const dx = below.x - above.x
    const dy = below.y - above.y
    const tilt = Math.atan2(-dx, dy) + bodyTilt * lean(middle)
    const t = Math.max(0, Math.min(1, (middle - hang.heldY) / (hang.freeY - hang.heldY)))
    const turn = -tilt * hang.share * (t * t * (3 - 2 * t))
    const sine = Math.sin(turn)
    const cosine = Math.cos(turn)
    across += dx * cosine - dy * sine - dx
    down += dx * sine + dy * cosine - dy
    // Upright it reaches lower than it did aslant: hair the canvas cuts still ends on the cut.
    hang.x[step] = standing ? across * Math.cos(bodyTilt) - down * Math.sin(bodyTilt) : across
    hang.y[step] = standing ? across * Math.sin(bodyTilt) + down * Math.cos(bodyTilt) : down * lean(y)
    above = below
  }
}

/** The hang's offset at rest height `y`. */
export function hairHangOffset(hang: Readonly<HairHang>, y: number, out: { x: number; y: number }): { x: number; y: number } {
  const last = hang.x.length - 1
  const position = Math.max(0, Math.min(last, (y - hang.heldY) / hang.stepY))
  const index = Math.min(last - 1, Math.floor(position))
  const t = position - index
  out.x = hang.x[index] + (hang.x[index + 1] - hang.x[index]) * t
  out.y = hang.y[index] + (hang.y[index + 1] - hang.y[index]) * t
  return out
}
