// Which vowel a pair of resonances (F1, F2) is nearest to, for this speaker. Voices differ: a small vocal tract puts
// every resonance higher, a large one lower, by as much as a third, which is more than the distance between two
// vowels. So the reading learns the speaker's own spread of resonances as they talk (a running mean and variance of
// log F1 and log F2, as in Lobanov's normalisation) and moves each frame into a reference speaker's space before
// comparing it with the vowels there. Until the speaker has been heard across vowels (one sustained sound says
// nothing about where the others lie), it compares the frame as it is.

/** A reference speaker's five vowels: resonances (Hz) between a man's and a woman's, and the shape each makes. */
const VOWELS = [
  { viseme: 'open', f1: 800, f2: 1300, openness: 1 },
  { viseme: 'wide', f1: 500, f2: 2000, openness: 1 },
  // An i opens less than an e, a u less than an o, by the text reading's 0.72 and 0.65.
  { viseme: 'wide', f1: 290, f2: 2400, openness: 0.72 },
  { viseme: 'round', f1: 500, f2: 900, openness: 1 },
  // A u's F2 varies most between languages (a back u near 700 Hz, a centralised one near 1600 Hz).
  { viseme: 'round', f1: 340, f2: 1250, openness: 0.65, f2Spread: 1.7 },
] as const

export type VowelShape = (typeof VOWELS)[number]['viseme']

const [, E, I, O, U] = VOWELS

/** Spread of each vowel's log F1 and log F2 the nearest vowel is weighed with. */
const F1_SPREAD = 0.2
const F2_SPREAD = 0.17
/** Voiced seconds over which the speaker's spread is followed (older frames fade with this time constant). */
const ADAPT_SECONDS = 8
/** Voiced seconds before the speaker's spread is trusted at all, and fully. */
const TRUST_SECONDS: readonly [number, number] = [0.3, 1]
/** The speaker's spread against the reference's below which it is one vowel held, not a voice: then and fully. */
const VARIED: readonly [number, number] = [0.35, 0.7]
/** The most a speaker's spread is stretched or squeezed to the reference's. */
const SCALE_LIMIT: readonly [number, number] = [0.6, 1.6]

const REFERENCE = (() => {
  const f1 = VOWELS.map(vowel => Math.log(vowel.f1))
  const f2 = VOWELS.map(vowel => Math.log(vowel.f2))
  return { f1: mean(f1), f2: mean(f2), f1Sd: Math.sqrt(variance(f1)), f2Sd: Math.sqrt(variance(f2)) }
})()

/** A speaker's resonances so far: voiced seconds heard, and the running mean and variance of log F1 and log F2. */
export interface SpeakerSpread {
  seen: number
  f1: number
  f2: number
  f1Var: number
  f2Var: number
}

export function unheardSpeaker(): SpeakerSpread {
  return { seen: 0, f1: REFERENCE.f1, f2: REFERENCE.f2, f1Var: 0, f2Var: 0 }
}

/** The spread with one more voiced frame of `seconds` at F1, F2 (Hz). */
export function hearSpeaker(spread: SpeakerSpread, f1: number, f2: number, seconds: number): SpeakerSpread {
  const seen = spread.seen + seconds
  if (!(seconds > 0)) return spread
  // A plain mean at first, a fading one once ADAPT_SECONDS have been heard.
  const share = Math.min(1, Math.max(seconds / ADAPT_SECONDS, seconds / seen))
  const x1 = Math.log(f1)
  const x2 = Math.log(f2)
  const d1 = x1 - spread.f1
  const d2 = x2 - spread.f2
  return {
    seen,
    f1: spread.f1 + share * d1,
    f2: spread.f2 + share * d2,
    f1Var: (1 - share) * (spread.f1Var + share * d1 * d1),
    f2Var: (1 - share) * (spread.f2Var + share * d2 * d2),
  }
}

/** How far the speaker's own spread is used, 0…1: heard long enough, and across more than one vowel. */
export function speakerTrust(spread: SpeakerSpread): number {
  const varied = Math.min(Math.sqrt(spread.f1Var) / REFERENCE.f1Sd, Math.sqrt(spread.f2Var) / REFERENCE.f2Sd)
  return ramp(spread.seen, TRUST_SECONDS) * ramp(varied, VARIED)
}

export interface VowelReading {
  /** How likely each shape is, summing to 1. */
  shapes: Record<VowelShape, number>
  /** The openness inside each shape (an i is a narrower wide than an e). */
  openness: Record<VowelShape, number>
  /** F1 and F2 moved into the reference speaker's space, Hz. */
  f1: number
  f2: number
}

/** The shapes F1 and F2 (Hz) are likely to be, for a speaker with this spread. */
export function readVowel(f1: number, f2: number, spread: SpeakerSpread): VowelReading {
  const trust = speakerTrust(spread)
  const x1 = toReference(Math.log(f1), spread.f1, spread.f1Var, REFERENCE.f1, REFERENCE.f1Sd, trust)
  const x2 = toReference(Math.log(f2), spread.f2, spread.f2Var, REFERENCE.f2, REFERENCE.f2Sd, trust)
  const weights = VOWELS.map((vowel) => {
    const a = (x1 - Math.log(vowel.f1)) / F1_SPREAD
    const b = (x2 - Math.log(vowel.f2)) / (F2_SPREAD * ('f2Spread' in vowel ? vowel.f2Spread : 1))
    return Math.exp(-0.5 * (a * a + b * b))
  })
  const total = weights.reduce((sum, weight) => sum + weight, 0)
  const shapes: Record<VowelShape, number> = { open: 0, wide: 0, round: 0 }
  VOWELS.forEach((vowel, index) => {
    shapes[vowel.viseme] += total > 0 ? weights[index]! / total : 1 / VOWELS.length
  })
  // Inside a shape the openness follows F1, from the close vowel's (i, u) at its F1 to 1 at the mid vowel's (e, o).
  const f1Hz = Math.exp(x1)
  const openness: Record<VowelShape, number> = {
    open: 1,
    wide: between(f1Hz, I, E),
    round: between(f1Hz, U, O),
  }
  return { shapes, openness, f1: f1Hz, f2: Math.exp(x2) }
}

/** A log resonance moved into the reference's spread, as far as the speaker's is trusted. */
function toReference(value: number, speakerMean: number, speakerVar: number, mean: number, sd: number, trust: number): number {
  if (!(trust > 0)) return value
  const scale = Math.max(SCALE_LIMIT[0], Math.min(SCALE_LIMIT[1], sd / Math.max(1e-6, Math.sqrt(speakerVar))))
  const moved = mean + (value - speakerMean) * scale
  return value + (moved - value) * trust
}

/** The openness at F1 `hz`: the close vowel's at its F1 or under, 1 at the mid vowel's F1 or over. */
function between(hz: number, close: (typeof VOWELS)[number], mid: (typeof VOWELS)[number]): number {
  const share = ramp(hz, [close.f1, mid.f1])
  return close.openness + (mid.openness - close.openness) * share
}

function mean(values: readonly number[]): number {
  return values.reduce((sum, value) => sum + value, 0) / values.length
}

function variance(values: readonly number[]): number {
  const m = mean(values)
  return mean(values.map(value => (value - m) ** 2))
}

function ramp(value: number, [from, to]: readonly [number, number]): number {
  return Math.max(0, Math.min(1, (value - from) / (to - from)))
}
