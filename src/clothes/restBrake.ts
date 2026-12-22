/**
 * What brings a hanging thing to rest once what carries it is still.
 *
 * How far a spring swings as it is carried to and fro, and how long it rings once let go, are one number: damped
 * enough to be still in half a second, it would follow a sway, a nod and a shake of the head each by a different
 * share of what it did, and no push makes up for all of them. So a thing swings as its own spring says for as long as
 * its support moves, and is thrown past as far when the support stops; only on its way back from there, with the
 * support still, is it braked: sprung harder and all but critically damped, the way an animator draws one follow-through
 * and a settle. The brake is off once the support moves again.
 *
 * Still is told by share, not by speed: the support moves slower than STILL of how fast it did in the last second.
 * That holds at any size of move and any scale of figure, and a breath or a slow sway going on by itself is never still.
 * One that starts right after a quick move stops is, beside that move: the brake stays on through its start, for as
 * long as it lasts at most (LASTS), and the thing swings less with it. Let go at that start, it would swing out again
 * with what the stop had thrown it.
 */
const STILL = 0.25
/** How long the support's speed is held over (s), so the ends of a sway, where it stands an instant, are not stops. */
const HOLD = 0.12
/** How long how fast it was is remembered (s). */
const MEMORY = 1
/** The support's way is told while it goes at least this share of its fastest. */
const HEADING = 0.3
/** How quickly the brake comes on and goes off (s). */
const ON = 0.06
const OFF = 0.04
/** How long it is held (s): by then what it brakes is at rest, and idle air is to find it as free as it was. */
const LASTS = 1.2

/** How many times its spring's rate a braked thing is sprung at, and its damping ratio. */
export const BRAKED_RATE = 2.5
export const BRAKED_DAMPING = 0.9

export class RestBrake {
  /** 0, off; 1, full on. */
  amount = 0
  private level = 0
  private fastest = 0
  /** Its speed alone, remembered the same. */
  private swiftest = 0
  private still = false
  /** Still this frame, held or not: a quick thing is thrown and on its way back before HOLD is over. */
  private paused = false
  private braked = 0
  /** The way the support last went. */
  private headingX = 0
  private headingY = 0
  /** Whether it has swung out that way, past where it rests, since the support stopped (and not only been left behind). */
  private thrown = false

  reset(): void {
    this.amount = this.level = this.fastest = this.swiftest = this.braked = this.headingX = this.headingY = 0
    this.still = this.paused = this.thrown = false
  }

  /**
   * The support this frame: how fast it goes (any two axes the thing swings on), and how fast that changes, as the
   * speed the thing's own spring would make of it (÷ its ω).
   */
  carry(dt: number, vx: number, vy: number, change: number): void {
    const speed = Math.hypot(vx, vy)
    const now = Math.hypot(speed, change)
    this.level = Math.max(now, this.level * Math.exp(-dt / HOLD))
    this.fastest = Math.max(now, this.fastest * Math.exp(-dt / MEMORY))
    this.swiftest = Math.max(speed, this.swiftest * Math.exp(-dt / MEMORY))
    if (speed > HEADING * this.swiftest) {
      this.headingX = vx
      this.headingY = vy
    }
    this.still = this.level < STILL * this.fastest
    this.paused = now < STILL * this.fastest
    if (!this.still) this.braked = 0
    if (!this.paused) this.thrown = false
  }

  /** One step of the thing's motion: how far it is from where it rests, and its velocity, on the axes of `carry`. */
  step(h: number, x: number, y: number, vx: number, vy: number): void {
    const returning = x * vx + y * vy < 0
    if (this.paused && !returning && x * this.headingX + y * this.headingY > 0) this.thrown = true
    const on = this.still && this.braked < LASTS && (this.braked > 0 || (this.thrown && returning))
    if (on) this.braked += h
    this.amount += ((on ? 1 : 0) - this.amount) * (1 - Math.exp(-h / (on ? ON : OFF)))
  }

  /** A spring's rate (ω) under the brake. */
  rate(omega: number): number {
    return omega * (1 + (BRAKED_RATE - 1) * this.amount)
  }

  /** A damping ratio under the brake: never less than its own. */
  damping(ratio: number): number {
    return ratio + Math.max(0, BRAKED_DAMPING - ratio) * this.amount
  }
}
