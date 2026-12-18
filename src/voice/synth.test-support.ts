// Synthetic voices for the voice tests: a glottal pulse train through a cascade of formant resonators, the way a
// formant synthesiser makes a vowel, so each test hears a sound with a known shape instead of a recording.

import type { VoiceAnalysis, VoiceAnalysisOptions, VoiceState } from './analysis'
import { analyzeVoiceFrame } from './analysis'

export interface Formant {
  /** Centre frequency, Hz. */
  hz: number
  /** Bandwidth, Hz. */
  bandwidth: number
}

export interface VoiceSpec {
  /** Pitch, Hz. */
  f0: number
  /** Resonances, applied one after another. */
  formants: readonly Formant[]
  /** Anti-resonances (a nasal's zeros), applied after the resonances. */
  zeros?: readonly Formant[]
  /** RMS of the result; the shape is scaled to it. */
  rms: number
}

/** Formants of a few vowels, a woman's (F0 near 220 Hz) and a man's (near 120 Hz), after textbook averages. */
export const VOWELS = {
  female: {
    a: [{ hz: 850, bandwidth: 90 }, { hz: 1350, bandwidth: 110 }, { hz: 2850, bandwidth: 170 }, { hz: 3800, bandwidth: 250 }],
    i: [{ hz: 310, bandwidth: 60 }, { hz: 2700, bandwidth: 130 }, { hz: 3300, bandwidth: 200 }, { hz: 4100, bandwidth: 250 }],
    u: [{ hz: 370, bandwidth: 70 }, { hz: 950, bandwidth: 100 }, { hz: 2650, bandwidth: 170 }, { hz: 3700, bandwidth: 250 }],
    e: [{ hz: 560, bandwidth: 70 }, { hz: 2250, bandwidth: 120 }, { hz: 2950, bandwidth: 180 }, { hz: 3900, bandwidth: 250 }],
    o: [{ hz: 560, bandwidth: 80 }, { hz: 900, bandwidth: 100 }, { hz: 2800, bandwidth: 170 }, { hz: 3700, bandwidth: 250 }],
  },
  male: {
    a: [{ hz: 730, bandwidth: 80 }, { hz: 1100, bandwidth: 100 }, { hz: 2450, bandwidth: 160 }, { hz: 3500, bandwidth: 250 }],
    i: [{ hz: 270, bandwidth: 60 }, { hz: 2300, bandwidth: 120 }, { hz: 3000, bandwidth: 200 }, { hz: 3700, bandwidth: 250 }],
    u: [{ hz: 310, bandwidth: 70 }, { hz: 870, bandwidth: 100 }, { hz: 2250, bandwidth: 160 }, { hz: 3400, bandwidth: 250 }],
    e: [{ hz: 500, bandwidth: 70 }, { hz: 1850, bandwidth: 110 }, { hz: 2500, bandwidth: 170 }, { hz: 3500, bandwidth: 250 }],
    o: [{ hz: 500, bandwidth: 80 }, { hz: 830, bandwidth: 100 }, { hz: 2400, bandwidth: 160 }, { hz: 3400, bandwidth: 250 }],
  },
} as const satisfies Record<string, Record<string, readonly Formant[]>>

/**
 * A hummed m: the nasal murmur low down, a zero above it where the mouth's resonances would be, one faint resonance
 * higher still. Nearly all its power is below 600 Hz.
 */
export const NASAL_M = {
  formants: [{ hz: 260, bandwidth: 120 }, { hz: 2100, bandwidth: 350 }],
  zeros: [{ hz: 1600, bandwidth: 200 }],
} as const

/** A seeded random in [0, 1), so every run hears the same noise. */
export function seeded(seed: number): () => number {
  let s = seed >>> 0 || 1
  return () => {
    s ^= s << 13
    s >>>= 0
    s ^= s >>> 17
    s ^= s << 5
    s >>>= 0
    return s / 4294967296
  }
}

/** `seconds` of a voiced sound: pulses at `f0` with a little jitter, the glottal tilt, the resonances, the lips. */
export function voice(spec: VoiceSpec, seconds: number, sampleRate: number, random = seeded(7)): Float32Array {
  const length = Math.round(seconds * sampleRate)
  const out = new Float32Array(length)
  // The glottal source: one pulse a period, softened by two one-pole low-passes (about −12 dB an octave).
  let phase = random()
  let lowA = 0
  let lowB = 0
  const pole = Math.exp(-2 * Math.PI * 100 / sampleRate)
  for (let index = 0; index < length; index += 1) {
    phase += spec.f0 * (1 + (random() - 0.5) * 0.01) / sampleRate
    let pulse = 0
    if (phase >= 1) {
      phase -= 1
      pulse = 1
    }
    lowA = pulse + pole * lowA
    lowB = lowA + pole * lowB
    out[index] = lowB
  }
  for (const formant of spec.formants) resonate(out, formant, sampleRate)
  for (const zero of spec.zeros ?? []) antiresonate(out, zero, sampleRate)
  // The lips radiate the first difference.
  let previous = 0
  for (let index = 0; index < length; index += 1) {
    const value = out[index]!
    out[index] = value - previous
    previous = value
  }
  return scaleTo(out, spec.rms)
}

/** Gaussian-ish white noise at `rms`. */
export function whiteNoise(seconds: number, sampleRate: number, rms: number, random = seeded(11)): Float32Array {
  const out = new Float32Array(Math.round(seconds * sampleRate))
  for (let index = 0; index < out.length; index += 1)
    out[index] = random() + random() + random() - 1.5
  return scaleTo(out, rms)
}

export function silence(seconds: number, sampleRate: number): Float32Array {
  return new Float32Array(Math.round(seconds * sampleRate))
}

export function concat(...parts: Float32Array[]): Float32Array {
  const out = new Float32Array(parts.reduce((sum, part) => sum + part.length, 0))
  let offset = 0
  for (const part of parts) {
    out.set(part, offset)
    offset += part.length
  }
  return out
}

export function scaleTo(samples: Float32Array, rms: number): Float32Array {
  let sum = 0
  for (const value of samples) sum += value * value
  const now = Math.sqrt(sum / Math.max(1, samples.length))
  const scale = now > 0 ? rms / now : 0
  for (let index = 0; index < samples.length; index += 1) samples[index]! *= scale
  return samples
}

/** Two-pole resonator with unit gain at 0 Hz. */
function resonate(samples: Float32Array, { hz, bandwidth }: Formant, sampleRate: number): void {
  const c = -Math.exp(-2 * Math.PI * bandwidth / sampleRate)
  const b = 2 * Math.exp(-Math.PI * bandwidth / sampleRate) * Math.cos(2 * Math.PI * hz / sampleRate)
  const a = 1 - b - c
  let y1 = 0
  let y2 = 0
  for (let index = 0; index < samples.length; index += 1) {
    const y = a * samples[index]! + b * y1 + c * y2
    y2 = y1
    y1 = y
    samples[index] = y
  }
}

/** The resonator's inverse: a pair of zeros, unit gain at 0 Hz. */
function antiresonate(samples: Float32Array, { hz, bandwidth }: Formant, sampleRate: number): void {
  const c = -Math.exp(-2 * Math.PI * bandwidth / sampleRate)
  const b = 2 * Math.exp(-Math.PI * bandwidth / sampleRate) * Math.cos(2 * Math.PI * hz / sampleRate)
  const a = 1 - b - c
  let x1 = 0
  let x2 = 0
  for (let index = 0; index < samples.length; index += 1) {
    const x = samples[index]!
    samples[index] = (x - b * x1 - c * x2) / a
    x2 = x1
    x1 = x
  }
}

/**
 * Reads `samples` the way a page reading an analyser every animation frame would: a `window`-sample frame ending
 * every `hop` samples (default 2048 and 800, 60 frames a second at 48 kHz), from state `from` (default silence).
 */
export function listen(
  samples: Float32Array,
  sampleRate: number,
  options?: VoiceAnalysisOptions,
  hop = Math.round(sampleRate / 60),
  window = 2 ** Math.round(Math.log2(sampleRate * 0.043)),
  from?: VoiceState,
): VoiceAnalysis[] {
  const out: VoiceAnalysis[] = []
  let state = from
  for (let end = hop; end <= samples.length; end += hop) {
    const frame = samples.subarray(Math.max(0, end - window), end)
    const reading = analyzeVoiceFrame({ samples: frame, sampleRate, seconds: hop / sampleRate }, state, options)
    state = reading.state
    out.push(reading)
  }
  return out
}
