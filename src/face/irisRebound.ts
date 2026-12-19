import type { JellyTuning } from '../body/jellyVolume'
import { JellyVolume } from '../body/jellyVolume'

/**
 * The iris is a soft, wet thing, not a sticker: when the lid snaps open or
 * the eyes go wide it dips, swells and bounces back a few times, the プルプル
 * of a hand-rigged eye, and its middle (the pupil) swells more than its rim.
 * A darting gaze only squashes and stretches it a little, keeping its area.
 * None of it is travel: the iris stays where the gaze puts it. Its main
 * highlight, when the package lifts it off the iris (`irides-highlight`),
 * is not stretched with it: it rides up as the iris swells, glints larger and
 * smaller, and trails a darting gaze a little, as a reflection on a wet surface.
 */

/**
 * A soft, slow body: about three and a half bounces a second, three of them
 * seen before it settles within a second, as a rigger's eye wobble is timed.
 */
const LID_JELLY: Readonly<JellyTuning> = {
  hz: 3.6,
  damping: 0.2,
  gain: 0.12,
  stretchLimit: 0.06,
  swayLimit: 0,
}

/** Eyes going wide is a jolt of its own: the iris swells further than after a blink. */
const WIDE_JELLY: Readonly<JellyTuning> = {
  hz: 3.6,
  damping: 0.2,
  gain: 0.32,
  stretchLimit: 0.08,
  swayLimit: 0,
}

const GAZE_JELLY: Readonly<JellyTuning> = {
  hz: 6.5,
  damping: 0.26,
  gain: 0.19,
  stretchLimit: 0.04,
  swayLimit: 0,
}

/** The highlight trails the gaze: a light, quick spring, a pixel or two at most. */
const HIGHLIGHT_DRIFT_JELLY: Readonly<JellyTuning> = {
  hz: 5,
  damping: 0.3,
  gain: 0.3,
  stretchLimit: 0.02,
  swayLimit: 0.02,
}

/** A wide eye opens further than a plain one; the lid feels that too. */
const WIDE_TRAVEL = 0.3
/** An iris swells taller than it does wide, as a drop of water does. */
const SWELL_ACROSS = 0.7
const SWELL_DOWN = 1.3
/** It dips before it swells, but only about half as far, as the drop it is. */
const DIP = 0.5
/** The pupil swells this many times as much as the iris around it. */
const PUPIL_SWELL = 2.5
/**
 * The highlight rises this far (in half the eye's width) for each unit of the
 * iris's swell, and glints this many times larger: a full surprise lifts it a
 * few pixels and grows it by about a sixth, as in a hand-rigged eye.
 */
const HIGHLIGHT_RISE = 1.1
const HIGHLIGHT_GLINT = 2
/**
 * Eyes relaxing from wide ease back over about this long (seconds), so only
 * the widening jolts the iris, not the letting go.
 */
const WIDE_RELAX = 0.4
/**
 * Below this the wobble is gone to the eye (a twentieth of a pixel on a
 * 40 px iris); report the iris as still, or the eye's cached geometry would
 * be rebuilt every frame for nothing.
 */
const REST = 1e-3

export class Anime25DIrisRebound {
  /** Horizontal and vertical scale of the iris about its centre. */
  x = 1
  y = 1
  /**
   * How much more its middle swells than its rim, as a share of the rim's
   * distance from the centre: the pupil growing and shrinking (layerDeformation).
   */
  swell = 0
  /** The highlight's own move (in half the eye's width, down positive) and scale about its centre. */
  highlightX = 0
  highlightY = 0
  highlightScale = 1
  private readonly lid = new JellyVolume(LID_JELLY)
  private readonly wide = new JellyVolume(WIDE_JELLY)
  private readonly gazeX = new JellyVolume(GAZE_JELLY)
  private readonly gazeY = new JellyVolume(GAZE_JELLY)
  private readonly drift = new JellyVolume(HIGHLIGHT_DRIFT_JELLY)
  /** How wide the eyes are, as the springs feel it: at once going wide, slowly coming back. */
  private wideFelt = 0

  /**
   * `eyeOpen` is how open the eye is drawn now, `gazeX/Y` where it looks.
   * `suppressed` holds the iris still under effects that redraw the eye.
   */
  step(
    elapsed: number,
    eyeOpen: number,
    eyeWide: number,
    gazeX: number,
    gazeY: number,
    suppressed: boolean,
  ): void {
    const wide = Number.isFinite(eyeWide) ? eyeWide : 0
    const dt = Number.isFinite(elapsed) ? Math.max(0, elapsed) : 0
    this.wideFelt = suppressed || wide >= this.wideFelt
      ? wide
      : this.wideFelt + (wide - this.wideFelt) * (1 - Math.exp(-dt / WIDE_RELAX))
    this.lid.step(0, eyeOpen + WIDE_TRAVEL * this.wideFelt, 0, 1, 1, elapsed, !suppressed)
    this.wide.step(0, this.wideFelt, 0, 1, 1, elapsed, !suppressed)
    this.gazeX.step(gazeX, 0, 1, 0, 1, elapsed, !suppressed)
    this.gazeY.step(0, gazeY, 0, 1, 1, elapsed, !suppressed)
    this.drift.step(gazeX, gazeY, 0, 1, 1, elapsed, !suppressed)
    // The lid and the widening swell it all round; the gaze stretches it one
    // way and narrows it the other, keeping its area.
    const wobble = this.lid.stretch + this.wide.stretch
    const bulge = wobble < 0 ? DIP * wobble : wobble
    const vertical = 1 + this.gazeY.stretch
    const horizontal = 1 + this.gazeX.stretch
    this.x = (horizontal / vertical) * (1 + SWELL_ACROSS * bulge)
    this.y = (vertical / horizontal) * (1 + SWELL_DOWN * bulge)
    this.swell = PUPIL_SWELL * bulge
    // Hung below the gaze, the drift's sideways lean points away from where it went.
    this.highlightX = -this.drift.sway
    this.highlightY = this.drift.stretch - HIGHLIGHT_RISE * bulge
    this.highlightScale = 1 + HIGHLIGHT_GLINT * bulge
    // The iris and its highlight come to rest each on its own: a package without a
    // highlight waits for no drift.
    if (Math.abs(this.x - 1) < REST && Math.abs(this.y - 1) < REST && Math.abs(this.swell) < REST) {
      this.x = 1
      this.y = 1
      this.swell = 0
    }
    if (Math.abs(this.highlightX) < REST && Math.abs(this.highlightY) < REST && Math.abs(this.highlightScale - 1) < REST) {
      this.highlightX = 0
      this.highlightY = 0
      this.highlightScale = 1
    }
  }
}
