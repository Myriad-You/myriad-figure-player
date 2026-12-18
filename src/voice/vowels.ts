// Which vowel a pair of resonances (F1, F2) is nearest to, for this speaker. Voices differ: a small vocal tract puts
// every resonance higher, a large one lower, by as much as a third, which is more than the distance between two
// vowels. So the reading learns the speaker's own spread of resonances as they talk (a running mean and variance of
// log F1 and log F2, as in Lobanov's normalisation) and moves each frame into a reference speaker's space before
// comparing it with the vowels there. Until the speaker has been heard across vowels (one sustained sound says
// nothing about where the others lie), it compares the frame as it is.
//
// Two things would mislead it. A sound held on (a sung note, a long "aaa") is one vowel, not the speaker's spread:
// past about half a second of the same resonances, frames stop counting. And another speaker (a child after a deep
// voice) has its resonances all higher or all lower than the spread learned from the first. When the last second or
// so, heard across several vowels, sits off the learned mean in both F1 and F2 the same way, the learned spread is
// trusted less, and from some way off a trial spread is started beside it, learned afresh as at a cold start; once
// heard across vowels and off the learned spread the same way in both, it is read by. After a second and a half it is
// settled: heard across vowels and still off that way, it becomes the spread learned (the seconds heard are kept, so
// a voice that only changed its colour, excited or tired, loses nothing); heard on a few vowels only, or no longer
// off both ways (a few vowels said for a while move the recent mean too), it is dropped. Nothing learned is ever
// cleared by this: the learned spread goes on learning all the while.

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
/** How far (log Hz, about 15%) F1 or F2 may move and still be the same sound held. */
const HELD_RADIUS = 0.14
/** Voiced seconds of one sound held after which its frames count less, and not at all. */
const HELD_SECONDS: readonly [number, number] = [0.5, 1]
/**
 * The most held time kept: a quarter second past where frames stop counting, so the odd stray frame in a long note
 * (a syllable's tail) does not bring it back to counting, and speech after the note counts again within half a second.
 */
const HELD_KEPT_SECONDS = 1.25
/** How much faster a frame off the sound held wears its held time down than one on it builds it up. */
const HELD_WEAR = 2
/** Voiced seconds over which the sound held is followed as it drifts. */
const HELD_FOLLOW_SECONDS = 0.5
/** Voiced seconds over which the recent resonances are followed (to notice another speaker). */
const RECENT_SECONDS = 0.7
/**
 * How far the recent mean sits off the learned one, in the speaker's spreads and alike in F1 and F2 (another voice
 * moves both one way; a few vowels said over and over move them apart), at which the learned spread is trusted less,
 * and not at all.
 */
const SHIFTED: readonly [number, number] = [0.25, 0.45]
/** The recent spread against the reference's under which it is a few vowels, not enough to tell a new voice by. */
const RECENT_VARIED: readonly [number, number] = [0.5, 0.8]
/** How far apart (0…1, as in shifted) starts a trial spread. */
const TRIAL_AT = 0.5
/** Voiced seconds (counted or not, see HELD_SECONDS) a trial spread runs before it is settled. */
const TRIAL_SECONDS = 1.5
/** How settled (heard long and varied enough, 0…1) a trial spread must be to be read by, and to be taken. */
const TRIAL_READ = 0.5
const TRIAL_TAKEN = 0.9
/** How far the trial spread's mean must sit off the learned one, alike in F1 and F2 (speaker spreads), for either. */
const TRIAL_APART = 0.15

const REFERENCE = (() => {
  const f1 = VOWELS.map(vowel => Math.log(vowel.f1))
  const f2 = VOWELS.map(vowel => Math.log(vowel.f2))
  return { f1: mean(f1), f2: mean(f2), f1Sd: Math.sqrt(variance(f1)), f2Sd: Math.sqrt(variance(f2)) }
})()

/** A speaker's resonances so far: voiced seconds heard, and the running mean and variance of log F1 and log F2. */
export interface SpeakerSpread {
  /** Voiced seconds learned from. */
  seen: number
  /** Running mean and variance of log F1 and log F2. */
  f1: number
  f2: number
  f1Var: number
  f2Var: number
  /** The same over the last second or so. */
  recentF1: number
  recentF2: number
  recentF1Var: number
  recentF2Var: number
  /**
   * A trial spread learned afresh since the recent resonances moved apart: voiced seconds since it started (0 when
   * there is none), voiced seconds learned from, then as above.
   */
  trialAge: number
  trialSeen: number
  trialF1: number
  trialF2: number
  trialF1Var: number
  trialF2Var: number
  /** The sound being held (log F1 and log F2) and for how many voiced seconds. */
  heldF1: number
  heldF2: number
  heldSeconds: number
}

export function unheardSpeaker(): SpeakerSpread {
  return { seen: 0, f1: REFERENCE.f1, f2: REFERENCE.f2, f1Var: 0, f2Var: 0, recentF1: REFERENCE.f1, recentF2: REFERENCE.f2, recentF1Var: 0, recentF2Var: 0, trialAge: 0, trialSeen: 0, trialF1: REFERENCE.f1, trialF2: REFERENCE.f2, trialF1Var: 0, trialF2Var: 0, heldF1: 0, heldF2: 0, heldSeconds: 0 }
}

const TRIAL_FIELDS = ['trialAge', 'trialSeen', 'trialF1', 'trialF2', 'trialF1Var', 'trialF2Var'] as const satisfies readonly (keyof SpeakerSpread)[]

/**
 * The spread as given if every field is a finite number in range, otherwise a fresh one: one broken field says the
 * rest cannot be relied on either (a seen count or a variance kept from a broken spread would still be trusted).
 */
export function soundSpeaker(given: Partial<SpeakerSpread> | undefined): SpeakerSpread {
  const fresh = unheardSpeaker()
  if (!given || typeof given !== 'object') return fresh
  // A state kept from before there were trial spreads has none of their fields: no trial is running, and what was
  // learned is kept. Some of them missing is a broken state like any other.
  const spread = TRIAL_FIELDS.every(field => given[field] === undefined)
    ? { ...given, ...Object.fromEntries(TRIAL_FIELDS.map(field => [field, fresh[field]])) }
    : given
  const sound = (value: unknown, low: number, high: number): value is number =>
    typeof value === 'number' && Number.isFinite(value) && value >= low && value <= high
  const ok = sound(spread.seen, 0, 1e9)
    && sound(spread.f1, 3, 9) && sound(spread.f2, 3, 9) && sound(spread.f1Var, 0, 4) && sound(spread.f2Var, 0, 4)
    && sound(spread.recentF1, 3, 9) && sound(spread.recentF2, 3, 9)
    && sound(spread.recentF1Var, 0, 4) && sound(spread.recentF2Var, 0, 4)
    && sound(spread.trialAge, 0, 1e9) && sound(spread.trialSeen, 0, 1e9) && sound(spread.trialF1, 3, 9) && sound(spread.trialF2, 3, 9)
    && sound(spread.trialF1Var, 0, 4) && sound(spread.trialF2Var, 0, 4)
    && sound(spread.heldF1, 0, 9) && sound(spread.heldF2, 0, 9) && sound(spread.heldSeconds, 0, 1e9)
  return ok ? spread as SpeakerSpread : fresh
}

/** The spread with one more voiced frame of `seconds` at F1, F2 (Hz). */
export function hearSpeaker(spread: SpeakerSpread, f1: number, f2: number, seconds: number): SpeakerSpread {
  if (!(seconds > 0) || !(f1 > 0) || !(f2 > 0)) return spread
  const x1 = Math.log(f1)
  const x2 = Math.log(f2)
  // The same sound held on counts less, then not at all. A frame off it (another vowel, or a syllable's onset or
  // tail read through the silence beside it) wears the held time down, twice as fast as it built up, and only
  // once worn away is the new sound the one held.
  const off = Math.abs(x1 - spread.heldF1) > HELD_RADIUS || Math.abs(x2 - spread.heldF2) > HELD_RADIUS
  const heldWorn = off ? spread.heldSeconds - seconds * HELD_WEAR : spread.heldSeconds + seconds
  const anew = off && heldWorn <= 0
  const heldFollow = anew ? 1 : off ? 0 : Math.min(1, seconds / HELD_FOLLOW_SECONDS)
  const heldSeconds = Math.max(0, Math.min(HELD_KEPT_SECONDS, heldWorn))
  const heldF1 = spread.heldF1 + (x1 - spread.heldF1) * heldFollow
  const heldF2 = spread.heldF2 + (x2 - spread.heldF2) * heldFollow
  // A frame off the sound held counts by how long it had been held before it: a stray frame in a long note does not.
  const counted = seconds * (1 - ramp(Math.max(heldSeconds, spread.heldSeconds), HELD_SECONDS))
  if (!(counted > 0)) {
    const aged = spread.trialAge > 0 ? spread.trialAge + seconds : 0
    return aged >= TRIAL_SECONDS ? endTrial({ ...spread, heldF1, heldF2, heldSeconds }) : { ...spread, trialAge: aged, heldF1, heldF2, heldSeconds }
  }

  // A plain mean at first, a fading one once ADAPT_SECONDS have been heard.
  const seen = spread.seen + counted
  const share = Math.min(1, Math.max(counted / ADAPT_SECONDS, counted / seen))
  const recent = Math.min(1, Math.max(counted / RECENT_SECONDS, counted / seen))
  const r1 = x1 - spread.recentF1
  const r2 = x2 - spread.recentF2
  const d1 = x1 - spread.f1
  const d2 = x2 - spread.f2
  const heard: SpeakerSpread = {
    seen,
    f1: spread.f1 + share * d1,
    f2: spread.f2 + share * d2,
    f1Var: (1 - share) * (spread.f1Var + share * d1 * d1),
    f2Var: (1 - share) * (spread.f2Var + share * d2 * d2),
    recentF1: spread.recentF1 + recent * r1,
    recentF2: spread.recentF2 + recent * r2,
    recentF1Var: (1 - recent) * (spread.recentF1Var + recent * r1 * r1),
    recentF2Var: (1 - recent) * (spread.recentF2Var + recent * r2 * r2),
    trialAge: spread.trialAge,
    trialSeen: spread.trialSeen,
    trialF1: spread.trialF1,
    trialF2: spread.trialF2,
    trialF1Var: spread.trialF1Var,
    trialF2Var: spread.trialF2Var,
    heldF1,
    heldF2,
    heldSeconds,
  }
  // The trial spread: started once the recent resonances sit well apart, a plain mean from then on.
  const running = spread.trialAge > 0
  if (!running && shifted(spread) < TRIAL_AT) return heard
  const trialAge = (running ? spread.trialAge : 0) + seconds
  const trialSeen = (running ? spread.trialSeen : 0) + counted
  const t = counted / trialSeen
  const t1 = x1 - (running ? spread.trialF1 : x1)
  const t2 = x2 - (running ? spread.trialF2 : x2)
  const trial: SpeakerSpread = {
    ...heard,
    trialAge,
    trialSeen,
    trialF1: (running ? spread.trialF1 : x1) + t * t1,
    trialF2: (running ? spread.trialF2 : x2) + t * t2,
    trialF1Var: running ? (1 - t) * (spread.trialF1Var + t * t1 * t1) : 0,
    trialF2Var: running ? (1 - t) * (spread.trialF2Var + t * t2 * t2) : 0,
  }
  return trialAge >= TRIAL_SECONDS ? endTrial(trial) : trial
}

/**
 * A trial spread run its time, settled: taken as the spread learned if heard across vowels and off the learned one
 * the way another voice is (both resonances one way; the seconds heard are kept), dropped if not (a few vowels said
 * for a while, which also move the recent mean).
 */
function endTrial(spread: SpeakerSpread): SpeakerSpread {
  const trial = { seen: spread.trialSeen, f1Var: spread.trialF1Var, f2Var: spread.trialF2Var }
  const ended = { ...spread, trialAge: 0, trialSeen: 0, trialF1: REFERENCE.f1, trialF2: REFERENCE.f2, trialF1Var: 0, trialF2Var: 0 }
  const apart = alikeApart(spread.trialF1 - spread.f1, spread.trialF2 - spread.f2, spread)
  if (settled(trial) < TRIAL_TAKEN || apart < TRIAL_APART) return ended
  return { ...ended, f1: spread.trialF1, f2: spread.trialF2, f1Var: spread.trialF1Var, f2Var: spread.trialF2Var }
}

/** How far the speaker's own spread is used, 0…1: heard long enough, and across more than one vowel. */
export function speakerTrust(spread: SpeakerSpread): number {
  return settled(spread) * (1 - shifted(spread))
}

/**
 * The spread a frame is read by, and how far it is used. While there is a trial spread, the learned one is trusted
 * no further than the trial one is not; once the trial one is half settled, and so far off the learned one the way
 * another voice would be, it is read by instead.
 */
function readingSpread(spread: SpeakerSpread): { f1: number, f2: number, f1Var: number, f2Var: number, trust: number } {
  const learned = { f1: spread.f1, f2: spread.f2, f1Var: spread.f1Var, f2Var: spread.f2Var, trust: speakerTrust(spread) }
  if (!(spread.trialAge > 0)) return learned
  const trial = { seen: spread.trialSeen, f1: spread.trialF1, f2: spread.trialF2, f1Var: spread.trialF1Var, f2Var: spread.trialF2Var }
  const trust = settled(trial)
  const another = alikeApart(trial.f1 - spread.f1, trial.f2 - spread.f2, spread) >= TRIAL_APART
  return trust >= TRIAL_READ && another ? { ...trial, trust } : { ...learned, trust: learned.trust * (1 - trust) }
}

/** How far the spread has been heard long enough and across more than one vowel, 0…1. */
function settled(spread: Pick<SpeakerSpread, 'seen' | 'f1Var' | 'f2Var'>): number {
  const varied = Math.min(Math.sqrt(spread.f1Var) / REFERENCE.f1Sd, Math.sqrt(spread.f2Var) / REFERENCE.f2Sd)
  return ramp(spread.seen, TRUST_SECONDS) * ramp(varied, VARIED)
}

/** How surely the recent resonances are another voice's than the learned spread's, 0…1. */
function shifted(spread: SpeakerSpread): number {
  const { alike, varied } = speakerShift(spread)
  return ramp(alike, SHIFTED) * ramp(varied, RECENT_VARIED)
}

/**
 * How far the recent mean sits off the learned one alike in F1 and F2 (in the speaker's spreads), and how varied the
 * recent frames are against the reference.
 */
function speakerShift(spread: SpeakerSpread): { alike: number, varied: number } {
  const varied = Math.min(Math.sqrt(spread.recentF1Var) / REFERENCE.f1Sd, Math.sqrt(spread.recentF2Var) / REFERENCE.f2Sd)
  return { alike: alikeApart(spread.recentF1 - spread.f1, spread.recentF2 - spread.f2, spread), varied }
}

/**
 * How far a mean sits off the learned one by `d1`, `d2` (log Hz), in the learned spread's own widths, alike in both:
 * the smaller of the two when they agree in sign, none when they do not.
 */
function alikeApart(d1: number, d2: number, spread: SpeakerSpread): number {
  const z1 = d1 / Math.max(Math.sqrt(spread.f1Var), REFERENCE.f1Sd / 2)
  const z2 = d2 / Math.max(Math.sqrt(spread.f2Var), REFERENCE.f2Sd / 2)
  return Math.sign(z1) === Math.sign(z2) ? Math.min(Math.abs(z1), Math.abs(z2)) : 0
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
  const read = readingSpread(spread)
  const x1 = toReference(Math.log(f1), read.f1, read.f1Var, REFERENCE.f1, REFERENCE.f1Sd, read.trust)
  const x2 = toReference(Math.log(f2), read.f2, read.f2Var, REFERENCE.f2, REFERENCE.f2Sd, read.trust)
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
