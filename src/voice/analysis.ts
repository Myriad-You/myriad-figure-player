import type { SpeechArticulation, SpeechViseme } from './articulation'
import { bandPower, envelopePeaks, powerSpectrum, spectrumSize } from './spectrum'

// A mouth read from a voice alone, with no text to say what is being said: how loud it is, and from the shape of its
// spectrum which way the mouth is likely shaped. Pure: one frame of samples in, the frame's articulation and the
// state for the next frame out, so it runs the same in a page, a worker or a test.
//
// What it hears, frame by frame:
// - Loudness: the RMS of the newest ~50 ms, silent below a gate, scaled against the voice's own recent peak (or a
//   fixed gain) so a quiet microphone and a loud file both open the mouth about as far.
// - The vowel, from the first two resonances of the spectral envelope (all-pole fit, see envelopePeaks): a second
//   resonance high up (above ~1.65 kHz) is a front vowel, i or e, read as `wide`; a low one is a back vowel, and of
//   those a high first and second resonance (their geometric mean above ~820 Hz) is an a, `open`, the rest o and u,
//   `round`. The first resonance's height also gives the openness inside the shape: an i opens less than an e, a u
//   less than an o, by the same 0.72 and 0.65 the text reading uses.
// - A hum with the lips shut (m, n): nearly all its power below 600 Hz and almost none above 1.5 kHz: `closed`.
// - A hiss (s, sh, breath, noise): a tenth of the power or more above 3.5 kHz, where a vowel has a thousandth: `narrow`.
//
// Each shape gets a score for the frame; the scores are smoothed, and the shape shown changes only when another's
// score passes it by a margin and the current one has been held a while, so the mouth does not flicker between two
// close readings. The amount opens faster than it closes.

export interface VoiceAnalysisOptions {
  /** RMS below which the voice is silent. Default 0.004 (about −48 dBFS). */
  gate?: number
  /**
   * How loudness becomes `energy`. `'auto'` (the default) scales against the voice's recent peak, so any recording
   * level opens the mouth about the same; a number is a fixed gain, `energy = min(1, rms × gain)`; 2.4 is what the
   * text-driven site mouth uses.
   */
  gain?: 'auto' | number
  /** The shortest time a shape is held before another may take over, seconds. Default 0.065. */
  holdSeconds?: number
  /** Time constant of the amount while it grows, seconds. Default 0.02. */
  attackSeconds?: number
  /** Time constant of the amount while it falls, seconds. Default 0.05. */
  releaseSeconds?: number
}

/** One frame of mono PCM. */
export interface VoiceFrame {
  /** Samples, −1…1, oldest first; the newest ~50 ms are read. */
  samples: ArrayLike<number>
  sampleRate: number
  /** Seconds since the previous frame was read; default the frame's own length (frames back to back). */
  seconds?: number
}

/** What carries over from one frame to the next. Plain data: it can be kept, copied or dropped (back to silence). */
export interface VoiceState {
  /** Whether the gate is open (it closes a little below where it opens). */
  open: boolean
  /** The recent peak RMS the auto gain scales against. */
  peak: number
  /** Smoothed score of each shape. */
  scores: Record<VoiceShape, number>
  /** The shape shown, or rest. */
  viseme: SpeechViseme
  /** Seconds the shown shape has been held. */
  held: number
  /** The smoothed amount. */
  amount: number
  /** The smoothed openness inside the shape. */
  openness: number
}

/** What one frame was heard as; for tuning and tests. */
export interface VoiceFeatures {
  /** RMS of the frame read. */
  rms: number
  /** Loudness, 0…1, after the gate and gain; 0 when silent. */
  level: number
  /** The envelope's first and second resonance, Hz; null when there was no spectrum to read or no such peak. */
  f1: number | null
  f2: number | null
  /** The frame's own score for each shape (before smoothing); all 0 when silent. */
  scores: Record<VoiceShape, number>
}

export interface VoiceAnalysis {
  articulation: SpeechArticulation
  state: VoiceState
  features: VoiceFeatures
}

/** The shapes a voiced frame can be heard as. */
export type VoiceShape = Exclude<SpeechViseme, 'rest'>

const SHAPES: readonly VoiceShape[] = ['open', 'wide', 'round', 'narrow', 'closed']

const DEFAULT_GATE = 0.004
/** The gate closes at this share of where it opens. */
const GATE_CLOSE = 0.7
/** Under auto gain, also silent this far below the recent peak (−26 dB): room noise between words. */
const RELATIVE_GATE = 0.05
/** The peak the auto gain starts from, and the lowest it falls to (so near-silence is not raised to a shout). */
const START_PEAK = 0.03
const MIN_PEAK = 0.01
/** Seconds for the peak to fall by 1/e while the voice goes on more quietly. */
const PEAK_RELEASE_SECONDS = 2.5
/** The level the recent peak reads as: a syllable at the peak opens fully, one 6 dB down to about 0.55. */
const PEAK_REFERENCE = 0.9
const DEFAULT_HOLD_SECONDS = 0.065
const DEFAULT_ATTACK_SECONDS = 0.02
const DEFAULT_RELEASE_SECONDS = 0.05
/** Time constant the shape scores are smoothed with. */
const SCORE_SECONDS = 0.03
/** Time constant of the openness inside a shape. */
const OPENNESS_SECONDS = 0.05
/** How far another shape's smoothed score must pass the shown one's to take over. */
const SWITCH_MARGIN = 0.15
/** Below this amount a silent mouth is at rest. */
const REST_AMOUNT = 0.02
/** The envelope is read up to here (where the first two resonances of any voice lie). */
const ENVELOPE_TOP_HZ = 4000
/** Second resonance above which a vowel is front (i, e). */
const FRONT_F2_HZ = 1650
/** Geometric mean of the first two resonances above which a back vowel is an a. */
const OPEN_MEAN_HZ = 818
/** First resonance of a close and of a mid vowel: openness runs from the close vowel's to 1 between them. */
const SPREAD_F1_HZ: readonly [number, number] = [300, 520]
const ROUND_F1_HZ: readonly [number, number] = [340, 500]
/** Openness of a close vowel in its shape: an i in `wide`, a u in `round` (as the text reading has them). */
const CLOSE_SPREAD = 0.72
const CLOSE_ROUND = 0.65
/** A hum: power between 600 Hz and 1.5 kHz under −20.5 dB and above 1.5 kHz under −34 dB of the whole. */
const HUM_MID_DB = -20.5
const HUM_HIGH_DB = -34
/** A hiss: power above 3.5 kHz over −10 dB of the whole (a vowel's is under −28 dB). */
const HISS_DB = -10

/** A frame of silence's state: the mouth at rest, the auto gain where it starts. */
export function restingVoiceState(): VoiceState {
  return {
    open: false,
    peak: START_PEAK,
    scores: { open: 0, wide: 0, round: 0, narrow: 0, closed: 0 },
    viseme: 'rest',
    held: 0,
    amount: 0,
    openness: 1,
  }
}

/** Reads one frame: how loud, which shape, how far, given the state the previous frame left (none: from silence). */
export function analyzeVoiceFrame(
  frame: VoiceFrame,
  previous?: VoiceState,
  options: VoiceAnalysisOptions = {},
): VoiceAnalysis {
  const before = previous ?? restingVoiceState()
  const sampleRate = frame.sampleRate > 0 && Number.isFinite(frame.sampleRate) ? frame.sampleRate : 48000
  const samples = frame.samples
  const dt = clamp(
    frame.seconds !== undefined && Number.isFinite(frame.seconds) ? frame.seconds : samples.length / sampleRate,
    0,
    0.5,
  )
  const size = spectrumSize(samples.length, sampleRate)
  const rms = frameRms(samples, size || samples.length)

  // Loudness.
  const auto = options.gain === undefined || options.gain === 'auto'
  const gate = Math.max(0, finiteOr(options.gate, DEFAULT_GATE), auto ? before.peak * RELATIVE_GATE : 0)
  const open = rms >= (before.open ? gate * GATE_CLOSE : gate) && rms > 0
  let peak = before.peak
  if (open) peak = rms > peak ? rms : Math.max(MIN_PEAK, rms, peak * Math.exp(-dt / PEAK_RELEASE_SECONDS))
  const level = !open ? 0 : auto
    ? clamp(rms / (peak * PEAK_REFERENCE), 0, 1)
    : clamp(rms * Math.max(0, finiteOr(options.gain as number, 2.4)), 0, 1)

  // Shape.
  let f1: number | null = null
  let f2: number | null = null
  let spreadOpenness = 1
  let roundOpenness = 1
  const frameScores: Record<VoiceShape, number> = { open: 0, wide: 0, round: 0, narrow: 0, closed: 0 }
  if (open && size > 0) {
    const power = powerSpectrum(samples, size)
    const binHz = sampleRate / size
    const nyquist = sampleRate / 2
    const whole = bandPower(power, binHz, 80, Math.min(8000, nyquist))
    const lower = bandPower(power, binHz, 80, Math.min(5000, nyquist))
    const hissDb = nyquist > 4500 ? db(bandPower(power, binHz, 3500, Math.min(8000, nyquist)) / whole) : -100
    const midDb = db(bandPower(power, binHz, 600, 1500) / lower)
    const highDb = db(bandPower(power, binHz, 1500, Math.min(5000, nyquist)) / lower)
    const peaks = envelopePeaks(power, binHz, sampleRate, Math.min(ENVELOPE_TOP_HZ, nyquist))
    const first = peaks.find(peak => peak.hz >= 200 && peak.hz <= 1100)
    const second = first ? peaks.find(peak => peak.hz > first.hz + 150 && peak.hz <= 3200) : undefined
    f1 = first?.hz ?? null
    f2 = second?.hz ?? null

    const hiss = sigmoid((hissDb - HISS_DB) / 2)
    const hum = sigmoid((HUM_MID_DB - midDb) / 1) * sigmoid((HUM_HIGH_DB - highDb) / 1.5) * (f1 === null || f1 < 450 ? 1 : 0)
    const voiced = (1 - hiss) * (1 - hum)
    const front = f2 === null ? 0 : sigmoid((f2 - FRONT_F2_HZ) / 80)
    const wideOpen = f1 !== null && f2 !== null ? sigmoid((Math.sqrt(f1 * f2) - OPEN_MEAN_HZ) / 15) : 0.5
    frameScores.narrow = hiss
    frameScores.closed = (1 - hiss) * hum
    frameScores.wide = voiced * front
    frameScores.open = voiced * (1 - front) * wideOpen
    frameScores.round = voiced * (1 - front) * (1 - wideOpen)
    if (f1 !== null) {
      spreadOpenness = lerp(CLOSE_SPREAD, 1, ramp(f1, SPREAD_F1_HZ))
      roundOpenness = lerp(CLOSE_ROUND, 1, ramp(f1, ROUND_F1_HZ))
    }
  }

  // Smoothing, holding, switching.
  const hold = Math.max(0, finiteOr(options.holdSeconds, DEFAULT_HOLD_SECONDS))
  const scores = { ...before.scores }
  let viseme = before.viseme
  let held = before.held + dt
  let openness = before.openness
  if (open && size > 0) {
    let switched = false
    if (viseme === 'rest') {
      // A voice starting: take the shape heard now, at once, free to change at once while its onset settles.
      Object.assign(scores, frameScores)
      viseme = strongest(frameScores)
      openness = viseme === 'wide' ? spreadOpenness : viseme === 'round' ? roundOpenness : 1
      held = hold
    }
    else {
      const follow = 1 - Math.exp(-dt / SCORE_SECONDS)
      for (const shape of SHAPES) scores[shape] += (frameScores[shape] - scores[shape]) * follow
      const best = strongest(scores)
      if (best !== viseme && held >= hold
        && scores[best] > scores[viseme as VoiceShape] + SWITCH_MARGIN) {
        viseme = best
        switched = true
      }
    }
    // The openness of the shape shown: taken at once on a change of shape, followed smoothly within one.
    const wanted = viseme === 'wide' ? spreadOpenness : viseme === 'round' ? roundOpenness : 1
    if (switched) {
      held = 0
      openness = wanted
    }
    else {
      openness += (wanted - openness) * (1 - Math.exp(-dt / OPENNESS_SECONDS))
    }
  }
  const target = open ? level : 0
  const constant = target > before.amount
    ? finiteOr(options.attackSeconds, DEFAULT_ATTACK_SECONDS)
    : finiteOr(options.releaseSeconds, DEFAULT_RELEASE_SECONDS)
  let amount = before.amount + (target - before.amount) * (constant > 0 ? 1 - Math.exp(-dt / constant) : 1)
  // A silent mouth keeps its last shape while it closes, and rests once shut.
  if (!open && amount < REST_AMOUNT) {
    amount = 0
    if (viseme !== 'rest') held = 0
    viseme = 'rest'
  }

  const state: VoiceState = { open, peak, scores, viseme, held, amount, openness }
  const articulation: SpeechArticulation = viseme === 'rest'
    ? { energy: level, viseme: 'rest', amount: 0 }
    : { energy: level, viseme, amount, ...(viseme === 'wide' || viseme === 'round' ? { openness: round3(openness) } : {}) }
  return { articulation, state, features: { rms, level, f1, f2, scores: frameScores } }
}

function frameRms(samples: ArrayLike<number>, count: number): number {
  const start = Math.max(0, samples.length - count)
  let sum = 0
  let mean = 0
  for (let index = start; index < samples.length; index += 1) mean += finiteOr(samples[index], 0)
  const length = samples.length - start
  if (length === 0) return 0
  mean /= length
  for (let index = start; index < samples.length; index += 1) {
    const value = finiteOr(samples[index], 0) - mean
    sum += value * value
  }
  return Math.sqrt(sum / length)
}

function strongest(scores: Record<VoiceShape, number>): VoiceShape {
  let best: VoiceShape = SHAPES[0]!
  for (const shape of SHAPES) {
    if (scores[shape] > scores[best]) best = shape
  }
  return best
}

function db(ratio: number): number {
  return ratio > 0 ? 10 * Math.log10(ratio) : -100
}

function sigmoid(x: number): number {
  return 1 / (1 + Math.exp(-x))
}

function ramp(value: number, [from, to]: readonly [number, number]): number {
  return clamp((value - from) / (to - from), 0, 1)
}

function lerp(from: number, to: number, share: number): number {
  return from + (to - from) * share
}

function clamp(value: number, low: number, high: number): number {
  return Math.max(low, Math.min(high, value))
}

function finiteOr(value: number | undefined, fallback: number): number {
  return typeof value === 'number' && Number.isFinite(value) ? value : fallback
}

function round3(value: number): number {
  return Math.round(value * 1000) / 1000
}
