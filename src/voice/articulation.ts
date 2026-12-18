import type { Anime25DDriver } from '../anime25drig/driver'

// The words a mouth is described in while speaking, and how they become driver values. Both are kept the same as
// the figure mechanism layer's (Myriad's `figure` package: src/speech/articulation.ts for the words,
// src/anime25drig/speechDriver.ts, speechArticulationDriverPatch, for the mapping), so a mouth read from a voice here
// moves the way a mouth read from text does there. Change one, change the other.

/** The mouth's shape: shut and still, lips pressed, open (a), spread (i/e), rounded (o/u), narrowed (s, a hiss). */
export type SpeechViseme = 'rest' | 'closed' | 'open' | 'wide' | 'round' | 'narrow'

export interface SpeechArticulation {
  /** How loud the voice is now, 0…1; null when nothing is known. */
  energy: number | null
  viseme: SpeechViseme
  /** How strongly the shape is made, 0…1. */
  amount: number
  /**
   * How far this vowel opens against its shape's usual opening (a u is a smaller round than an o, an i a flatter
   * spread than an e). Default 1; read up to 1.2.
   */
  openness?: number
}

/** The driver values a mouth sets: `player.set()` takes them as they are. */
export type VoiceMouthPatch = Pick<Anime25DDriver, 'jaw' | 'mouthWide' | 'mouthRound' | 'mouthNarrow' | 'mouthSeal' | 'talking'>

/** The jaw each shape opens to at full amount; shut for `closed` and `rest`. */
export const VISEME_JAW: Readonly<Record<SpeechViseme, number>> = {
  rest: 0,
  closed: 0,
  wide: 0.54,
  round: 0.64,
  narrow: 0.34,
  open: 0.78,
}

/** The mouth shut and still: what a silent voice sets. */
export const RESTING_MOUTH: Readonly<VoiceMouthPatch> = {
  jaw: 0,
  mouthWide: 0,
  mouthRound: 0,
  mouthNarrow: 0,
  mouthSeal: 0,
  talking: false,
}

/**
 * The driver values for an articulation: the jaw opens by the shape's opening times `amount` times `openness`, the
 * shape's own value is `amount`, the others 0. `talking` stays off: the stage would otherwise lift the torso with the
 * breath for as long as the mouth moves.
 */
export function articulationDriverPatch(articulation: SpeechArticulation): VoiceMouthPatch {
  const amount = clamp01(articulation.amount)
  const viseme = articulation.viseme
  const vowel = articulation.openness
  const opening = vowel !== undefined && Number.isFinite(vowel) ? Math.max(0, Math.min(1.2, vowel)) : 1
  return {
    jaw: (Object.hasOwn(VISEME_JAW, viseme) ? VISEME_JAW[viseme] : VISEME_JAW.open) * amount * opening,
    mouthWide: viseme === 'wide' ? amount : 0,
    mouthRound: viseme === 'round' ? amount : 0,
    mouthNarrow: viseme === 'narrow' ? amount : 0,
    mouthSeal: viseme === 'closed' ? amount : 0,
    talking: false,
  }
}

function clamp01(value: number): number {
  return Number.isFinite(value) ? Math.max(0, Math.min(1, value)) : 0
}
