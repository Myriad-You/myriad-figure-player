import type { VoiceState } from './analysis'
import type { SpeechViseme } from './articulation'
import assert from 'node:assert/strict'
import test from 'node:test'
import { forgetSpeaker } from './analysis'
import { concat, listen, seeded, silence, voice, VOWELS } from './synth.test-support'
import { unheardSpeaker } from './vowels'

// Learning the speaker's spread of resonances over time (vowels.ts): following one voice, noticing another, not
// being led off by one sound held on or a few said over and over. All with synthetic voices: syllables of 0.2 s
// with 0.06 s between, cycling through the five vowels.

const SAMPLE_RATE = 48000
type Vowel = 'a' | 'i' | 'u' | 'e' | 'o'
const EXPECTED: Record<Vowel, SpeechViseme> = { a: 'open', i: 'wide', u: 'round', e: 'wide', o: 'round' }
const CYCLE: readonly Vowel[] = ['a', 'i', 'u', 'e', 'o', 'i', 'a', 'o', 'e', 'u']

interface Speaker { formants: typeof VOWELS.male, f0: number, scale: number }
const MAN: Speaker = { formants: VOWELS.male, f0: 120, scale: 1 }
const WOMAN: Speaker = { formants: VOWELS.female, f0: 220, scale: 1 }
const CHILD: Speaker = { formants: VOWELS.female, f0: 300, scale: 1.2 }
const BIG: Speaker = { formants: VOWELS.male, f0: 85, scale: 0.82 }

let seed = 1
function say(who: Speaker, name: Vowel, seconds: number, rms = 0.1): Float32Array {
  const formants = who.formants[name].map(formant => ({ hz: formant.hz * who.scale, bandwidth: formant.bandwidth }))
  return voice({ f0: who.f0, formants, rms }, seconds, SAMPLE_RATE, seeded(seed++))
}

interface Talk {
  state: VoiceState
  /** Per syllable: whether its middle read as its shape. */
  right: boolean[]
}

/** `seconds` of syllables from `who`, read on from `from`. */
function talk(who: Speaker, seconds: number, from?: VoiceState, vowels: readonly Vowel[] = CYCLE, rms = 0.1, options?: Parameters<typeof listen>[2]): Talk {
  const right: boolean[] = []
  let state = from
  for (let index = 0; index * 0.26 < seconds; index += 1) {
    const name = vowels[index % vowels.length]!
    const readings = listen(concat(say(who, name, 0.2, rms), silence(0.06, SAMPLE_RATE)), SAMPLE_RATE, options, undefined, undefined, state)
    right.push(readings.slice(5, 12).filter(reading => reading.articulation.viseme === EXPECTED[name]).length >= 6)
    state = readings.at(-1)!.state
  }
  return { state: state!, right }
}

/** Seconds of syllables until every later one reads right. */
function settled(right: boolean[]): number {
  return (right.lastIndexOf(false) + 1) * 0.26
}

function share(right: boolean[]): number {
  return right.filter(Boolean).length / right.length
}

function hz(log: number): number {
  return Math.exp(log)
}

test('one voice is read right throughout, and its spread is not forgotten along the way', () => {
  for (const who of [MAN, WOMAN, CHILD, BIG]) {
    const heard = talk(who, 12)
    assert.ok(settled(heard.right) <= 0.6, `settled after ${settled(heard.right)} s`)
    // Over 12 s about 7 s of vowel are learned from; a spread wrongly taken for another voice's would fall back.
    assert.ok(heard.state.speaker.seen > 6, `seen ${heard.state.speaker.seen}`)
  }
})

test('another voice is noticed: a deep voice after 20 s of a child reads right within about 2 s', () => {
  // Seconds of speech until every later syllable reads right; from a cold start these voices take 0 to 0.3 s.
  const within = [[CHILD, BIG, 1.3], [WOMAN, BIG, 2.1], [MAN, CHILD, 1.6], [CHILD, MAN, 0.8]] as const
  for (const [first, second, seconds] of within) {
    const before = talk(first, 20).state
    const after = talk(second, 8, before)
    assert.ok(settled(after.right) <= seconds, `settled after ${settled(after.right)} s`)
    assert.ok(share(after.right.slice(0, 8)) >= 0.6, `first 2 s ${share(after.right.slice(0, 8))}`)
    // By the end it is the new voice's spread, not a mix: F1 within 10% of what the new voice alone leaves.
    const alone = talk(second, 8).state.speaker
    assert.ok(Math.abs(after.state.speaker.f1 - alone.f1) < 0.1, `F1 ${hz(after.state.speaker.f1)} against ${hz(alone.f1)}`)
  }
  // The other way round, from a deep voice to a higher one or between a man and a woman, the new voice reads right
  // from its first syllables: the old spread is trusted less at once, and the trial spread only read once heard
  // long and varied enough.
  for (const [first, second] of [[BIG, CHILD], [BIG, WOMAN], [WOMAN, MAN], [MAN, WOMAN]] as const) {
    const before = talk(first, 20).state
    const after = talk(second, 8, before)
    assert.ok(settled(after.right) <= 0.3, `settled after ${settled(after.right)} s`)
  }
})

test('forgetSpeaker reads the next voice as from a cold start, and keeps the gain', () => {
  const before = talk(CHILD, 20).state
  const forgotten = forgetSpeaker(before)
  assert.deepEqual(forgotten.speaker, unheardSpeaker())
  assert.equal(forgotten.peak, before.peak)
  assert.equal(forgotten.viseme, before.viseme)
  assert.deepEqual(talk(BIG, 4, forgotten).right, talk(BIG, 4).right)
})

test('a voice drifting a little is followed over about ADAPT seconds, not a minute', () => {
  // The same man with every resonance 8% higher: too close to be taken for another voice, so it is followed as one
  // voice drifting, about 1 − e^(−learned/8 s) of the way in 12 s of speech.
  const higher: Speaker = { ...MAN, scale: 1.08 }
  const before = talk(MAN, 40).state
  const after = talk(higher, 12, before).state.speaker
  const alone = talk(higher, 20).state.speaker
  const moved = (after.f2 - before.speaker.f2) / (alone.f2 - before.speaker.f2)
  assert.ok(moved > 0.5 && moved < 1, `moved ${moved.toFixed(2)} of the way`)
  assert.ok(after.seen > before.speaker.seen, 'not taken for another voice')
})

test('a voice whose vowels lie close together is read right once its spread is learned', () => {
  // Every vowel's F1 and F2 half as far (in log) from the voice's centre as a man's: the reading stretches the
  // spread out to the reference's.
  const centre = [Math.log(430), Math.log(1250)]
  const pulled = Object.fromEntries(Object.entries(VOWELS.male).map(([name, formants]) => [name, formants.map((formant, index) => ({
    hz: index < 2 ? Math.exp(centre[index]! + (Math.log(formant.hz) - centre[index]!) * 0.5) : formant.hz,
    bandwidth: formant.bandwidth,
  }))])) as unknown as typeof VOWELS.male
  const narrow: Speaker = { formants: pulled, f0: 120, scale: 1 }
  const learned = talk(narrow, 10)
  assert.equal(share(talk(narrow, 4, learned.state).right), 1)
})

test('a few vowels said over and over move the spread only a little, and the others still read right after', () => {
  // Three runs with different voice jitter each (the seeds): how far a few vowels pull depends on the spread before.
  for (const start of [1, 1000, 1200]) {
    seed = start
    const before = talk(MAN, 10).state
    for (const vowels of [['a', 'o'], ['a', 'e'], ['u', 'o']] as Vowel[][]) {
      const few = talk(MAN, 3, before, vowels)
      const name = `${vowels.join('')} (seed ${start})`
      assert.equal(share(few.right), 1, name)
      const speaker = few.state.speaker
      // Under 0.13 in log Hz, where the few vowels' own mean lies 0.3 to 0.4 off the learned one.
      const moved = Math.max(Math.abs(speaker.f1 - before.speaker.f1), Math.abs(speaker.f2 - before.speaker.f2))
      assert.ok(moved < 0.13, `${name}: moved ${moved.toFixed(3)}`)
      // Not taken for another voice: most of what was learned is kept.
      assert.ok(speaker.seen > 0.6 * before.speaker.seen, `${name}: seen ${speaker.seen.toFixed(1)} of ${before.speaker.seen.toFixed(1)}`)
      assert.equal(share(talk(MAN, 2, few.state, ['i', 'e', 'u']).right), 1, name)
    }
  }
})

test('the same voice saying only a few vowels, or speaking with feeling, is not taken for another and loses nothing learned', () => {
  // With feeling: pitch ×1.6, F1 20% up (the mouth opened wider), all 5% up (lips spread). The resonances move
  // apart from the learned ones, but not the way another voice's do, so what was learned is kept.
  const moved = (who: Speaker): Speaker => ({
    f0: who.f0 * 1.6,
    scale: who.scale * 1.05,
    formants: Object.fromEntries(Object.entries(who.formants).map(([name, formants]) =>
      [name, formants.map((formant, which) => ({ ...formant, hz: formant.hz * (which === 0 ? 1.2 : 1) }))])) as Speaker['formants'],
  })
  const few: readonly (readonly Vowel[])[] = [['u', 'o'], ['a', 'e'], ['i', 'e', 'a']]
  for (const [label, who] of [['man', MAN], ['woman', WOMAN], ['child', CHILD], ['deep', BIG]] as const) {
    const before = talk(who, 12).state
    for (const vowels of few) {
      const after = talk(who, 6, before, vowels)
      assert.ok(after.state.speaker.seen >= before.speaker.seen, `${label} ${vowels.join('')}: seen ${before.speaker.seen.toFixed(1)} → ${after.state.speaker.seen.toFixed(1)}`)
      assert.equal(share(after.right), 1, `${label} ${vowels.join('')}`)
      assert.equal(share(talk(who, 4, after.state).right), 1, `${label} after ${vowels.join('')}`)
    }
    const feeling = moved(who)
    const after = talk(feeling, 6, before)
    assert.ok(after.state.speaker.seen >= before.speaker.seen, `${label} with feeling: seen ${before.speaker.seen.toFixed(1)} → ${after.state.speaker.seen.toFixed(1)}`)
    // Nearly as well read as from a cold start (some of these shapes are hard to read at all). The learned spread
    // follows the moved voice over a few seconds, and in that while its o, F1 now near its a's, may read open (up to
    // 4 of 24 syllables across seeds, most in the first 2 s).
    const cold = talk(feeling, 6)
    assert.ok(share(after.right) >= share(cold.right) - 0.2, `${label} with feeling ${share(after.right)} against ${share(cold.right)} cold`)
    assert.ok(share(after.right.slice(8)) >= share(cold.right.slice(8)) - 0.15, `${label} with feeling, after 2 s`)
  }
})

test('a vowel held for 20 s stays itself, and does not skew the reading of the speech after it', () => {
  const before = talk(MAN, 10).state
  for (const name of ['i', 'a', 'o'] as const) {
    const held = listen(say(MAN, name, 20), SAMPLE_RATE, undefined, undefined, undefined, before)
    const shown = new Set(held.slice(15).map(reading => reading.articulation.viseme))
    assert.deepEqual(shown, new Set([EXPECTED[name]]), `held ${name}`)
    const speaker = held.at(-1)!.state.speaker
    assert.ok(speaker.seen - before.speaker.seen < 1.2, `${name}: learned from ${speaker.seen - before.speaker.seen} s of it`)
    assert.ok(Math.abs(speaker.f1 - before.speaker.f1) < 0.08 && Math.abs(speaker.f2 - before.speaker.f2) < 0.08, name)
    const after = talk(MAN, 4, held.at(-1)!.state)
    assert.equal(share(after.right), 1, `speech after a held ${name}`)
    // And the speech after the note is learned from again at once, not only once the note's length has worn off.
    assert.ok(talk(MAN, 2, held.at(-1)!.state).state.speaker.seen - speaker.seen > 0.8, `learning after a held ${name}`)
  }
})

test('a held vowel wavering ±8%, steady or drifting 10%, is still one sound held', () => {
  // A real long note is never quite steady: its F1 and F2 jump by up to ±8% every 50 ms here, and may drift 10% up
  // over the 20 s. Each frame is near enough the sound held, which follows the drift.
  const wavering = (name: Vowel, seconds: number, drift: number): Float32Array => {
    const random = seeded(99)
    return concat(...Array.from({ length: Math.round(seconds / 0.05) }, (_, index) => {
      const along = 1 + drift * index * 0.05 / seconds
      const formants = MAN.formants[name].map((formant, which) => ({
        hz: formant.hz * along * (which < 2 ? 1 + 0.08 * (2 * random() - 1) : 1),
        bandwidth: formant.bandwidth,
      }))
      return voice({ f0: MAN.f0, formants, rms: 0.1 }, 0.05, SAMPLE_RATE, seeded(seed++))
    }))
  }
  const before = talk(MAN, 10).state
  for (const drift of [0, 0.1]) {
    const held = listen(wavering('e', 20, drift), SAMPLE_RATE, undefined, undefined, undefined, before)
    assert.ok(held.slice(15).every(reading => reading.articulation.viseme === 'wide'), `drift ${drift}`)
    const speaker = held.at(-1)!.state.speaker
    // Under a second of the 20 learned from (about 3 s if the sound held did not follow the drift, all 20 if each
    // frame's wavering were taken for a new sound).
    assert.ok(speaker.seen - before.speaker.seen < 1.5, `drift ${drift}: learned from ${(speaker.seen - before.speaker.seen).toFixed(1)} s of it`)
    assert.ok(Math.abs(speaker.f1 - before.speaker.f1) < 0.06 && Math.abs(speaker.f2 - before.speaker.f2) < 0.06, `drift ${drift}`)
    assert.equal(share(talk(MAN, 4, held.at(-1)!.state).right), 1, `speech after, drift ${drift}`)
  }
})

test('the same vowel sung over and over, with breaths between, counts as one sound held', () => {
  const before = talk(MAN, 10).state
  const sung = talk(MAN, 10, before, ['i'])
  assert.equal(share(sung.right), 1)
  assert.ok(sung.state.speaker.seen - before.speaker.seen < 1.6, `learned from ${sung.state.speaker.seen - before.speaker.seen} s of it`)
  assert.ok(Math.abs(sung.state.speaker.f2 - before.speaker.f2) < 0.1)
  assert.equal(share(talk(MAN, 4, sung.state).right), 1)
})

test('frames too quiet to open the mouth much teach nothing about the speaker', () => {
  // Fixed gain 2.4: rms 0.05 opens to 0.12, under the loudness learning starts at.
  const quiet = talk(MAN, 3, undefined, CYCLE, 0.05, { gain: 2.4 })
  assert.equal(quiet.state.speaker.seen, 0)
  const loud = talk(MAN, 3, undefined, CYCLE, 0.3, { gain: 2.4 })
  assert.ok(loud.state.speaker.seen > 1.5)
})
