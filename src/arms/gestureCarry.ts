import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DArmSide } from './armVariantPresenter'

/**
 * The body answers a raised hand, a little. A gesture's arm alone moving, the head and trunk standing as they did
 * while it rose, held and fell, read as an arm pasted on a figure that ignored it. A person raising a hand leans a
 * touch toward it and tips the head that way; a hand to the chin takes the head's weight; a hand to the chest bows
 * the head a little. Each is held small (a few hundredths of the drivers' range, the head's tilt about 2–3°), and
 * comes on with the arm's rise, which takes some 0.4 s, so the body is already on its way as the hand comes up.
 * Let go, it settles back with a slight give past rest (damping under critical), not a stop.
 *
 * Added after the pose's own composition and inertia; taken off again before the next step composes, as the pose's
 * inertia hands its pose back, so nothing that composes ever sees it. With no gesture ever raised it adds nothing
 * at all: the pose's numbers are left exactly as they were.
 */

type CarryKey = 'headRoll' | 'headPitch' | 'bodyLean'
const KEYS: readonly CarryKey[] = ['headRoll', 'headPitch', 'bodyLean']

/**
 * Per gesture, for a hand on the picture's right (the left mirrors the tilt and the lean, not the nod): + tilts the
 * head and leans the body toward that side (image right), + raises the face.
 */
const ANSWERS: Record<string, Record<CarryKey, number>> = {
  wave: { headRoll: 0.09, headPitch: 0.02, bodyLean: 0.07 },
  point: { headRoll: 0.06, headPitch: 0.03, bodyLean: 0.04 },
  chest: { headRoll: 0.04, headPitch: -0.05, bodyLean: 0.02 },
  chin: { headRoll: 0.1, headPitch: -0.03, bodyLean: 0.03 },
}

/** The answer's spring: about the arm's own rise, and a little under critical so letting go settles with a give. */
const OMEGA = 2 * Math.PI * 1.3
const ZETA = 0.62
/** Back at rest this close, it is put exactly at rest (so a figure left alone is left exactly as it was). */
const REST = 1e-5

export class Anime25DGestureCarry {
  private readonly x: Record<CarryKey, number> = { headRoll: 0, headPitch: 0, bodyLean: 0 }
  private readonly v: Record<CarryKey, number> = { headRoll: 0, headPitch: 0, bodyLean: 0 }
  private readonly applied: Record<CarryKey, number> = { headRoll: 0, headPitch: 0, bodyLean: 0 }

  /**
   * Takes off what the last step added, for the composition to go on from its own pose. (The stage calls it just
   * before the pose's inertia hands its own composed pose back, which would put these keys back as composed anyway:
   * taken off here too, the carry is right whatever comes after it.)
   */
  release(pose: Anime25DDriver): void {
    for (const key of KEYS) {
      if (this.applied[key] !== 0) pose[key] -= this.applied[key]
      this.applied[key] = 0
    }
  }

  /** Moves the answer toward what the gestures `raised` on each side ask, and adds it to `pose`. */
  step(pose: Anime25DDriver, dt: number, raised: Readonly<Record<Anime25DArmSide, string | null>>): void {
    if (!(dt > 0)) return
    const target: Record<CarryKey, number> = { headRoll: 0, headPitch: 0, bodyLean: 0 }
    for (const side of ['L', 'R'] as const) {
      const name = raised[side]
      // (Own keys only: a gesture named as an object's own method would read a function, and its NaN would stay.)
      const answer = name && Object.hasOwn(ANSWERS, name) ? ANSWERS[name] : undefined
      if (!answer) continue
      const s = side === 'R' ? 1 : -1
      target.headRoll += s * answer.headRoll
      target.bodyLean += s * answer.bodyLean
      target.headPitch += answer.headPitch
    }
    const n = Math.ceil(dt / (1 / 240) - 1e-9)
    const h = dt / n
    for (const key of KEYS) {
      let x = this.x[key]
      let v = this.v[key]
      const t = target[key]
      if (x === t && v === 0) continue
      for (let i = 0; i < n; i += 1) {
        v += (-(OMEGA * OMEGA) * (x - t) - 2 * ZETA * OMEGA * v) * h
        x += v * h
      }
      if (Math.abs(x - t) < REST && Math.abs(v) < REST * 10) {
        x = t
        v = 0
      }
      this.x[key] = x
      this.v[key] = v
    }
    for (const key of KEYS) {
      const off = this.x[key]
      if (off === 0) continue
      pose[key] += off
      this.applied[key] = off
    }
  }
}
