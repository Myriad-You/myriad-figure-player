import type { SpeechArticulation, SpeechViseme } from './articulation'
import type { SpeakerSpread } from './vowels'
import { bandPower, envelopePeaks, powerSpectrum, spectrumSize } from './spectrum'
import { hearSpeaker, readVowel, soundSpeaker, unheardSpeaker } from './vowels'

// A mouth read from a voice alone, with no text to say what is being said: how loud it is, and from the shape of its
// spectrum which way the mouth is likely shaped. Pure: one frame of samples in, the frame's articulation and the
// state for the next frame out, so it runs the same in a page, a worker or a test.
//
// What it hears, frame by frame:
// - Loudness: the RMS of the newest 32–46 ms (the most samples, a power of two, within 50 ms), silent below a gate,
//   scaled against the voice's own recent peak (or a fixed gain) so a quiet microphone and a loud file both open the
//   mouth about as far.
// - The vowel, from the first two resonances of the spectral envelope (all-pole fit, see envelopePeaks), compared
//   with five reference vowels after moving them into a reference speaker's space (vowels.ts): a is `open`, i and e
//   `wide`, o and u `round`, an i and a u opening less inside their shape. When two shapes are about as likely the
//   frame counts as `open`: a plain open mouth reads better than a confident wrong one.
// - A hum with the lips shut (m, n): nearly all its power below 600 Hz and almost none above 1.5 kHz: `closed`.
// - A hiss (s, sh, breath, noise): a tenth of the power or more above 3.5 kHz, where a vowel has a thousandth:
//   `narrow`. Not read below about 9 kHz sampling (there is no 3.5–4.5 kHz band to read).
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

/**
 * One frame of mono PCM. The frames are a rolling window: each holds the newest 32–50 ms or more, however often they
 * are taken. The most samples, a power of two, within 50 ms are read: 2048 at 44.1/48 kHz, 512 (32 ms) at 16 kHz;
 * under ~16 ms no vowel is read, only the loudness.
 */
export interface VoiceFrame {
  /** Samples, −1…1 (louder ones are clipped, non-finite ones read as 0), oldest first; the newest ≤ 50 ms are read. */
  samples: ArrayLike<number>
  sampleRate: number
  /**
   * Seconds since the previous frame was read. Give it whenever frames overlap (an analyser read each animation
   * frame does): the default, the frame's own length, is right only for frames back to back, and for overlapping
   * ones would run every time constant several times too fast.
   */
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
  /** The speaker's resonances heard so far. */
  speaker: SpeakerSpread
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
/** The relative gate rises at most to this many times the gate: after a shout, a quiet voice still opens it. */
const RELATIVE_GATE_CAP = 2.5
/** The peak the auto gain starts from, and the lowest it falls to (so near-silence is not raised to a shout). */
const START_PEAK = 0.03
const MIN_PEAK = 0.01
/** Time constant the peak rises with: a short pop moves it only part of the way. */
const PEAK_RISE_SECONDS = 0.1
/** Seconds for the peak to fall by 1/e once the voice is quieter, or silent. */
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
/** The lowest a first resonance is looked for (a deep voice's i can read near 140 Hz). */
const F1_LOWEST_HZ = 120
/** The highest a second resonance is looked for (a high voice's i reaches 3.4 kHz). */
const F2_HIGHEST_HZ = 3600
/** A peak this far under F1 (dB, on the envelope) is not taken for F2. */
const F2_LOST_DB = 25
/** Where F2 is put above F1 for a back vowel whose two merged into one peak (an o near 1.8, a u near 2). */
const MERGED_F2_RATIO = 1.8
/**
 * How much likelier the likeliest vowel shape must be than the next for the frame to show it: under the first
 * difference it counts as open, over the second wholly as itself.
 */
const SURE: readonly [number, number] = [0.15, 0.45]
/** First resonance (in the reference space) over which an unsure open mouth opens from 0.6 to fully. */
const OPEN_F1_HZ: readonly [number, number] = [330, 700]
/** Loudness at which a frame starts and fully counts towards learning the speaker's resonances. */
const LEARN_LEVEL: readonly [number, number] = [0.25, 0.5]
/** A hum: power between 600 Hz and 1.5 kHz under −20.5 dB and above 1.5 kHz under −34 dB of the whole. */
const HUM_MID_DB = -20.5
const HUM_HIGH_DB = -34
/** A hiss: power above 3.5 kHz over −10 dB of the whole (a vowel's is under −28 dB). */
const HISS_DB = -10

/** The loudest a sample is taken as: louder ones (and the overflow they would bring) are clipped here. */
const SAMPLE_LIMIT = 1

/** A frame of silence's state: the mouth at rest, the auto gain where it starts, the speaker unheard. */
export function restingVoiceState(): VoiceState {
  return {
    open: false,
    peak: START_PEAK,
    scores: { open: 0, wide: 0, round: 0, narrow: 0, closed: 0 },
    viseme: 'rest',
    held: 0,
    amount: 0,
    openness: 1,
    speaker: unheardSpeaker(),
  }
}

/**
 * The state with the speaker forgotten and everything else kept (the auto gain's peak, the mouth as it is): for when
 * the host knows another person is about to speak. A new voice is also noticed without it, in a second or two.
 */
export function forgetSpeaker(state: VoiceState): VoiceState {
  return { ...state, speaker: unheardSpeaker() }
}

/** Reads one frame: how loud, which shape, how far, given the state the previous frame left (none: from silence). */
export function analyzeVoiceFrame(
  frame: VoiceFrame,
  previous?: VoiceState,
  options: VoiceAnalysisOptions = {},
): VoiceAnalysis {
  const before = soundState(previous)
  const sampleRate = frame.sampleRate > 0 && Number.isFinite(frame.sampleRate) ? frame.sampleRate : 48000
  const given = frame.samples
  const dt = clamp(
    frame.seconds !== undefined && Number.isFinite(frame.seconds) ? frame.seconds : given.length / sampleRate,
    0,
    0.5,
  )
  const size = spectrumSize(given.length, sampleRate)
  // At most 50 ms are read (spectrumSize keeps within that too).
  const samples = readable(given, Math.round(sampleRate * 0.05))
  const rms = frameRms(samples, size || samples.length)

  // Loudness.
  const auto = options.gain === undefined || options.gain === 'auto'
  const absolute = Math.max(0, finiteOr(options.gate, DEFAULT_GATE))
  const relative = auto ? Math.min(before.peak * RELATIVE_GATE, absolute * RELATIVE_GATE_CAP) : 0
  const gate = Math.max(absolute, relative)
  const open = rms >= (before.open ? gate * GATE_CLOSE : gate) && rms > 0
  const peak = rms > before.peak
    ? before.peak + (rms - before.peak) * (1 - Math.exp(-dt / PEAK_RISE_SECONDS))
    : Math.max(MIN_PEAK, before.peak * Math.exp(-dt / PEAK_RELEASE_SECONDS), open ? rms : 0)
  const level = !open ? 0 : auto
    ? clamp(rms / (peak * PEAK_REFERENCE), 0, 1)
    : clamp(rms * Math.max(0, finiteOr(options.gain as number, 2.4)), 0, 1)

  // Shape.
  let f1: number | null = null
  let f2: number | null = null
  let speaker = before.speaker
  const opennessOf: Record<VoiceShape, number> = { open: 1, wide: 1, round: 1, narrow: 1, closed: 1 }
  const frameScores: Record<VoiceShape, number> = { open: 0, wide: 0, round: 0, narrow: 0, closed: 0 }
  if (open && size === 0) {
    // Too short a window for a spectrum: the loudness alone, as a plain open mouth.
    frameScores.open = 1
  }
  else if (open) {
    const power = powerSpectrum(samples, size)
    const binHz = sampleRate / size
    const nyquist = sampleRate / 2
    const whole = bandPower(power, binHz, 80, Math.min(8000, nyquist))
    const lower = bandPower(power, binHz, 80, Math.min(5000, nyquist))
    const hissDb = nyquist > 4500 ? db(bandPower(power, binHz, 3500, Math.min(8000, nyquist)) / whole) : -100
    const midDb = db(bandPower(power, binHz, 600, 1500) / lower)
    const highDb = db(bandPower(power, binHz, 1500, Math.min(5000, nyquist)) / lower)
    const peaks = envelopePeaks(power, binHz, sampleRate, Math.min(ENVELOPE_TOP_HZ, nyquist))
    const first = peaks.find(peak => peak.hz >= F1_LOWEST_HZ && peak.hz <= 1100)
    // F2: the next resonance not lost far under F1. With none, the first was likely F1 and F2 of a back vowel
    // merged into one (o, u), and F2 is put a back vowel's distance above F1.
    const second = first
      ? peaks.find(peak => peak.hz > first.hz + 150 && peak.hz <= F2_HIGHEST_HZ && peak.db >= first.db - F2_LOST_DB)
      : undefined
    f1 = first?.hz ?? null
    f2 = second?.hz ?? null

    const hiss = sigmoid((hissDb - HISS_DB) / 2)
    const hum = sigmoid((HUM_MID_DB - midDb) / 1) * sigmoid((HUM_HIGH_DB - highDb) / 1.5) * (f1 === null || f1 < 450 ? 1 : 0)
    const voiced = (1 - hiss) * (1 - hum)
    frameScores.narrow = hiss
    frameScores.closed = (1 - hiss) * hum
    if (f1 !== null) {
      const vowel = readVowel(f1, second?.hz ?? f1 * MERGED_F2_RATIO, speaker)
      const ranked = (['open', 'wide', 'round'] as const).toSorted((a, b) => vowel.shapes[b] - vowel.shapes[a])
      const best = ranked[0]!
      const sure = ramp(vowel.shapes[best] - vowel.shapes[ranked[1]!], SURE)
      frameScores[best] += voiced * sure
      frameScores.open += voiced * (1 - sure)
      opennessOf.wide = vowel.openness.wide
      opennessOf.round = vowel.openness.round
      opennessOf.open = best === 'open' ? 1 : lerp(0.6, 1, ramp(vowel.f1, OPEN_F1_HZ))
      // The speaker is learned only from resonances both found.
      const learn = second ? voiced * ramp(level, LEARN_LEVEL) : 0
      if (second && learn > 0) speaker = hearSpeaker(speaker, f1, second.hz, dt * learn)
    }
    else {
      frameScores.open += voiced
    }
  }

  // Smoothing, holding, switching.
  const hold = Math.max(0, finiteOr(options.holdSeconds, DEFAULT_HOLD_SECONDS))
  const scores = { ...before.scores }
  let viseme = before.viseme
  let held = before.held + dt
  let openness = before.openness
  if (open) {
    let switched = false
    if (viseme === 'rest') {
      // A voice starting: take the shape heard now, at once, free to change at once while its onset settles.
      Object.assign(scores, frameScores)
      viseme = strongest(frameScores)
      openness = opennessOf[viseme]
      held = hold
    }
    else {
      const follow = 1 - Math.exp(-dt / SCORE_SECONDS)
      for (const shape of SHAPES) scores[shape] += (frameScores[shape] - scores[shape]) * follow
      const best = strongest(scores)
      if (best !== viseme && held >= hold && scores[best] > scores[viseme as VoiceShape] + SWITCH_MARGIN) {
        viseme = best
        switched = true
      }
    }
    // The openness of the shape shown: taken at once on a change of shape, followed smoothly within one.
    const wanted = opennessOf[viseme as VoiceShape]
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

  const state: VoiceState = { open, peak, scores, viseme, held, amount, openness, speaker }
  const articulation: SpeechArticulation = viseme === 'rest'
    ? { energy: level, viseme: 'rest', amount: 0 }
    : { energy: level, viseme, amount, ...(viseme === 'narrow' || viseme === 'closed' ? {} : { openness: round3(openness) }) }
  return { articulation, state, features: { rms, level, f1, f2, scores: frameScores } }
}

/**
 * The state to go on from, every field sound: a missing or broken one (NaN, Infinity, out of range, from a host's
 * copy or an earlier overflow) starts afresh instead of sticking for good.
 */
function soundState(previous: VoiceState | undefined): VoiceState {
  const fresh = restingVoiceState()
  if (!previous || typeof previous !== 'object') return fresh
  const pick = (value: unknown, fallback: number, low: number, high: number): number =>
    typeof value === 'number' && Number.isFinite(value) ? clamp(value, low, high) : fallback
  // The peak is never out of range on its own (samples are clipped, so no RMS passes 1): one that is starts afresh,
  // rather than being held at the top and keeping a voice after it quiet until it falls back.
  const peak = typeof previous.peak === 'number' && previous.peak >= MIN_PEAK && previous.peak <= SAMPLE_LIMIT ? previous.peak : fresh.peak
  const scores = { ...fresh.scores }
  for (const shape of SHAPES) scores[shape] = pick(previous.scores?.[shape], 0, 0, 1)
  const viseme = previous.viseme === 'rest' || SHAPES.includes(previous.viseme as VoiceShape) ? previous.viseme : 'rest'
  return {
    open: previous.open === true,
    peak,
    scores,
    viseme,
    held: pick(previous.held, 0, 0, 3600),
    amount: pick(previous.amount, 0, 0, 1),
    openness: pick(previous.openness, 1, 0, 1.2),
    speaker: soundSpeaker(previous.speaker),
  }
}

/** The newest `count` samples (or all), each finite and within ±SAMPLE_LIMIT. */
function readable(samples: ArrayLike<number>, count: number): Float32Array {
  const start = Math.max(0, samples.length - count)
  const out = new Float32Array(samples.length - start)
  for (let index = 0; index < out.length; index += 1) {
    const value = samples[start + index]!
    out[index] = Number.isFinite(value) ? clamp(value, -SAMPLE_LIMIT, SAMPLE_LIMIT) : 0
  }
  return out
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
