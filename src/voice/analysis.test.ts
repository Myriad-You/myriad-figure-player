import type { VoiceAnalysis, VoiceState } from './analysis'
import type { SpeechViseme } from './articulation'
import assert from 'node:assert/strict'
import test from 'node:test'
import { analyzeVoiceFrame, forgetSpeaker, restingVoiceState } from './analysis'
import { concat, listen, NASAL_M, scaleTo, silence, voice, VOWELS, whiteNoise } from './synth.test-support'

// Every reading here is of a synthetic voice (synth.test-support.ts): a pulse train through formant resonators.
// They pin what the reading does with sounds of a known shape; how it fares on a real voice is not tested here.

const RATES = [48000, 44100, 16000] as const
const VOICES = [
  { name: 'a woman', formants: VOWELS.female, f0: 220, scale: 1 },
  { name: 'a man', formants: VOWELS.male, f0: 120, scale: 1 },
  { name: 'a high voice', formants: VOWELS.female, f0: 330, scale: 1.1 },
  { name: 'a deep voice', formants: VOWELS.male, f0: 95, scale: 0.95 },
] as const
const EXPECTED: Record<'a' | 'i' | 'u' | 'e' | 'o', SpeechViseme> = { a: 'open', i: 'wide', u: 'round', e: 'wide', o: 'round' }

function vowel(who: (typeof VOICES)[number], name: keyof typeof EXPECTED, seconds: number, sampleRate: number, rms = 0.1): Float32Array {
  const formants = who.formants[name].map(formant => ({ hz: formant.hz * who.scale, bandwidth: formant.bandwidth }))
  return voice({ f0: who.f0, formants, rms }, seconds, sampleRate)
}

/** The shapes shown from `fromSeconds` on. */
function shownFrom(readings: VoiceAnalysis[], sampleRate: number, fromSeconds: number): Set<SpeechViseme> {
  const hop = Math.round(sampleRate / 60)
  return new Set(readings.filter((_, index) => (index + 1) * hop / sampleRate >= fromSeconds).map(reading => reading.articulation.viseme))
}

test('silence rests the mouth', () => {
  for (const sampleRate of RATES) {
    for (const reading of listen(silence(0.5, sampleRate), sampleRate))
      assert.deepEqual(reading.articulation, { energy: 0, viseme: 'rest', amount: 0 })
  }
})

test('noise under the gate rests the mouth', () => {
  for (const reading of listen(whiteNoise(0.5, 48000, 0.002), 48000))
    assert.equal(reading.articulation.viseme, 'rest')
})

test('loud white noise is a hiss: narrowed, never a vowel', () => {
  for (const sampleRate of [48000, 16000]) {
    const readings = listen(whiteNoise(0.5, sampleRate, 0.05), sampleRate)
    // From the first full window on (shorter ones read the loudness alone, as an open mouth).
    assert.deepEqual(shownFrom(readings, sampleRate, 0.05), new Set(['narrow']))
    assert.ok(readings.at(-1)!.articulation.amount > 0.3)
  }
})

test('each vowel is read as its shape, for four voices at three sample rates', () => {
  for (const sampleRate of RATES) {
    for (const who of VOICES) {
      for (const [name, shape] of Object.entries(EXPECTED) as [keyof typeof EXPECTED, SpeechViseme][]) {
        const readings = listen(vowel(who, name, 0.4, sampleRate), sampleRate)
        // After the onset settles (one hold), the shape does not waver.
        assert.deepEqual(shownFrom(readings, sampleRate, 0.1), new Set([shape]), `${who.name} saying ${name} at ${sampleRate} Hz`)
      }
    }
  }
})

test('the close vowels open less inside their shape: i less than e, u less than o', () => {
  for (const who of VOICES) {
    const openness = (name: keyof typeof EXPECTED): number =>
      listen(vowel(who, name, 0.4, 48000), 48000).at(-1)!.articulation.openness ?? 1
    assert.ok(openness('i') < 0.8 && openness('e') > 0.9, `${who.name}: i ${openness('i')}, e ${openness('e')}`)
    assert.ok(openness('u') < 0.8 && openness('o') > 0.9, `${who.name}: u ${openness('u')}, o ${openness('o')}`)
  }
})

test('a man\'s u and i open as much as the text reading\'s u and i, his o and e fully', () => {
  const openness = (name: keyof typeof EXPECTED): number =>
    listen(vowel(VOICES[1], name, 0.4, 48000), 48000).at(-1)!.articulation.openness ?? 1
  assert.ok(Math.abs(openness('u') - 0.65) < 0.03, `u ${openness('u')}`)
  assert.ok(Math.abs(openness('i') - 0.72) < 0.03, `i ${openness('i')}`)
  assert.ok(openness('o') > 0.95 && openness('e') > 0.95)
})

test('a hummed m shuts the lips', () => {
  for (const sampleRate of RATES) {
    for (const f0 of [95, 120, 220, 330]) {
      const readings = listen(voice({ f0, ...NASAL_M, rms: 0.05 }, 0.4, sampleRate), sampleRate)
      assert.deepEqual(shownFrom(readings, sampleRate, 0.1), new Set(['closed']), `${f0} Hz at ${sampleRate} Hz`)
      assert.ok(readings.at(-1)!.articulation.amount > 0.5)
    }
  }
})

test('a shape is held at least the hold time, even when the sound flips faster', () => {
  const sampleRate = 48000
  const parts: Float32Array[] = []
  for (let index = 0; index < 24; index += 1) parts.push(vowel(VOICES[0], index % 2 ? 'i' : 'a', 0.025, sampleRate))
  const readings = listen(concat(...parts), sampleRate)
  const frame = 1 / 60
  let run = 0
  const runs: number[] = []
  for (let index = 1; index < readings.length; index += 1) {
    run += 1
    if (readings[index]!.articulation.viseme !== readings[index - 1]!.articulation.viseme) {
      runs.push(run)
      run = 0
    }
  }
  // The first run is the onset, free to change at once; every later one lasts at least the hold time (65 ms).
  assert.ok(runs.length > 0)
  for (const length of runs.slice(1)) assert.ok(length * frame >= 0.065 - 1e-9, `held only ${length} frames`)
})

test('a vowel that wavers a little does not flicker', () => {
  const sampleRate = 48000
  // An a whose formants drift 6% to and fro every 30 ms, with breath noise under it.
  const parts: Float32Array[] = []
  for (let index = 0; index < 20; index += 1) {
    const drift = index % 2 ? 1.06 : 0.94
    parts.push(voice({ f0: 220, formants: VOWELS.female.a.map(f => ({ hz: f.hz * drift, bandwidth: f.bandwidth })), rms: 0.1 }, 0.03, sampleRate))
  }
  const sound = concat(...parts)
  const noise = whiteNoise(sound.length / sampleRate, sampleRate, 0.004)
  for (let index = 0; index < sound.length; index += 1) sound[index]! += noise[index]!
  assert.deepEqual(shownFrom(listen(sound, sampleRate), sampleRate, 0.05), new Set(['open']))
})

test('a change of vowel shows within about a hold time and a half', () => {
  const sampleRate = 48000
  const readings = listen(concat(vowel(VOICES[0], 'a', 0.3, sampleRate), vowel(VOICES[0], 'i', 0.3, sampleRate)), sampleRate)
  const hop = Math.round(sampleRate / 60)
  const switchedAt = readings.findIndex((reading, index) => (index + 1) * hop / sampleRate > 0.3 && reading.articulation.viseme === 'wide')
  const delay = (switchedAt + 1) * hop / sampleRate - 0.3
  assert.ok(delay > 0 && delay < 0.1, `switched ${delay * 1000} ms after`)
})

test('the mouth opens faster than it closes, keeps its shape while closing, then rests', () => {
  const sampleRate = 48000
  const on = listen(concat(silence(0.1, sampleRate), vowel(VOICES[0], 'a', 0.3, sampleRate)), sampleRate)
  const off = listen(concat(vowel(VOICES[0], 'a', 0.3, sampleRate), silence(0.4, sampleRate)), sampleRate)
  const frameOf = (seconds: number): number => Math.round(seconds * 60) - 1
  const opening = on.slice(frameOf(0.1)).findIndex(reading => reading.articulation.amount > 0.9)
  const closing = off.slice(frameOf(0.3)).findIndex(reading => reading.articulation.amount < 0.1)
  assert.ok(opening > 0 && closing >= 2 * opening + 1, `opened in ${opening} frames, closed in ${closing}`)
  const fading = off.slice(frameOf(0.3)).filter(reading => reading.articulation.amount > 0)
  assert.ok(fading.every(reading => reading.articulation.viseme === 'open'))
  // It closes nearly all the way in its shape before it rests.
  assert.ok(fading.some(reading => reading.articulation.amount < 0.05), `last ${fading.at(-1)?.articulation.amount}`)
  assert.deepEqual(off.at(-1)!.articulation, { energy: 0, viseme: 'rest', amount: 0 })
})

/** Syllables: an a swelling and fading four times a second, at `rms`. */
function syllables(rms: number, seconds: number, sampleRate: number): Float32Array {
  const sound = voice({ f0: 220, formants: VOWELS.female.a, rms: 1 }, seconds, sampleRate)
  for (let index = 0; index < sound.length; index += 1)
    sound[index]! *= 0.15 + 0.85 * Math.sin(2 * Math.PI * 4 * index / sampleRate) ** 2
  return scaleTo(sound, rms)
}

test('the auto gain opens a quiet and a loud recording of the same speech about as far', () => {
  const sampleRate = 48000
  const settled = (rms: number): number[] => listen(syllables(rms, 3, sampleRate), sampleRate).slice(-60).map(reading => reading.articulation.amount)
  const quiet = settled(0.01)
  const loud = settled(0.3)
  assert.ok(Math.abs(Math.max(...quiet) - Math.max(...loud)) < 0.1, `peaks ${Math.max(...quiet)} and ${Math.max(...loud)}`)
  const meanDifference = quiet.reduce((sum, amount, index) => sum + Math.abs(amount - loud[index]!), 0) / quiet.length
  assert.ok(meanDifference < 0.1, `differ by ${meanDifference} on average`)
  // The syllables still open and close: the gain follows the voice, not each syllable.
  assert.ok(Math.min(...loud) < 0.7 * Math.max(...loud))
})

test('a fixed gain is the site\'s energy, min(1, rms × gain)', () => {
  const sampleRate = 48000
  for (const rms of [0.05, 0.2]) {
    const last = listen(vowel(VOICES[0], 'a', 0.4, sampleRate, rms), sampleRate, { gain: 2.4 }).at(-1)!
    assert.ok(Math.abs(last.articulation.energy! - Math.min(1, last.features.rms * 2.4)) < 1e-12)
    assert.ok(Math.abs(last.features.rms - rms) < rms * 0.1)
  }
})

test('the state is plain data that carries a reading on', () => {
  const sampleRate = 48000
  const sound = vowel(VOICES[0], 'o', 0.2, sampleRate)
  const readings = listen(sound, sampleRate)
  const state = readings.at(-2)!.state
  // eslint-disable-next-line unicorn/prefer-structured-clone -- the point is that it survives JSON.
  const copied = JSON.parse(JSON.stringify(state))
  assert.deepEqual(copied, state)
  const hop = Math.round(sampleRate / 60)
  const end = readings.length * hop
  const frame = { samples: sound.subarray(end - 2048, end), sampleRate, seconds: hop / sampleRate }
  assert.deepEqual(analyzeVoiceFrame(frame, copied), readings.at(-1))
})

test('bad samples and odd frames do not break the reading', () => {
  const samples = new Float32Array(2048).fill(Number.NaN)
  assert.equal(analyzeVoiceFrame({ samples, sampleRate: 48000 }).articulation.viseme, 'rest')
  assert.equal(analyzeVoiceFrame({ samples: [], sampleRate: 48000 }).articulation.viseme, 'rest')
  const tiny = vowel(VOICES[0], 'a', 0.001, 48000)
  assert.equal(analyzeVoiceFrame({ samples: tiny, sampleRate: 48000 }, restingVoiceState()).articulation.viseme, 'rest')
  const plain = Array.from(vowel(VOICES[0], 'a', 0.05, 48000))
  assert.equal(analyzeVoiceFrame({ samples: plain, sampleRate: 48000, seconds: Number.NaN }).articulation.viseme, 'open')
})

/** Whether every number in the state, however deep, is finite. */
function allFinite(value: unknown): boolean {
  if (typeof value === 'number') return Number.isFinite(value)
  if (value && typeof value === 'object') return Object.values(value).every(allFinite)
  return true
}

test('samples far out of range are clipped: nothing overflows, and the voice after them opens the mouth again', () => {
  const sampleRate = 48000
  // Plain numbers, as a host's own buffer might hold: 1e200 squared is Infinity in double precision; 1e30 is not,
  // but would hold the gain's peak at 1e29 and the mouth shut for minutes after.
  let state: VoiceState | undefined
  for (const scale of [1e200, 1e30]) {
    const huge = Array.from(vowel(VOICES[1], 'a', 0.3, sampleRate), sample => sample * scale)
    state = undefined
    for (let end = 2048; end <= huge.length; end += sampleRate / 60) {
      const reading = analyzeVoiceFrame({ samples: huge.slice(end - 2048, end), sampleRate, seconds: 1 / 60 }, state)
      assert.ok(Number.isFinite(reading.features.rms) && reading.features.rms <= 1, `${scale}: rms ${reading.features.rms}`)
      state = reading.state
    }
    assert.ok(allFinite(state), JSON.stringify(state))
    assert.ok(state!.peak <= 1)
  }
  const voiceAfter = listen(concat(silence(1, sampleRate), vowel(VOICES[1], 'a', 8, sampleRate)), sampleRate, undefined, undefined, undefined, state)
  assert.ok(voiceAfter.every(reading => allFinite(reading.state)))
  assert.ok(voiceAfter.at(-1)!.articulation.amount > 0.7, `amount ${voiceAfter.at(-1)!.articulation.amount}`)
})

test('a broken state handed back (NaN, Infinity, missing parts) starts those parts afresh instead of keeping them', () => {
  const sampleRate = 48000
  const sound = vowel(VOICES[1], 'a', 0.3, sampleRate)
  const fresh = listen(sound, sampleRate)
  const good = listen(sound, sampleRate)[10]!.state
  const broken = [
    { ...good, peak: Number.NaN },
    { ...good, peak: Infinity },
    { ...good, amount: Number.NaN, openness: -Infinity, held: Number.NaN },
    { ...good, scores: { ...good.scores, open: Number.NaN } },
    { ...good, speaker: { ...good.speaker, f1: Number.NaN, f2Var: Infinity, seen: Number.NaN } },
    { ...good, speaker: undefined as unknown as VoiceState['speaker'] },
    { ...good, viseme: 'shout' as SpeechViseme },
  ]
  for (const state of broken) {
    const readings = listen(sound, sampleRate, undefined, undefined, undefined, state)
    assert.ok(readings.every(reading => allFinite(reading.state)), JSON.stringify(state))
    assert.equal(readings.at(-1)!.articulation.viseme, 'open')
    assert.ok(readings.at(-1)!.articulation.amount > 0.7)
  }
  // A NaN peak is the starting peak again, read on as if from silence.
  const fromNaN = listen(sound, sampleRate, undefined, undefined, undefined, { ...restingVoiceState(), peak: Number.NaN })
  assert.deepEqual(fromNaN.at(-1)!.articulation, fresh.at(-1)!.articulation)
})

test('a state out of range is caught as it comes in: a huge peak or variance, and the mouth is right at once', () => {
  const sampleRate = 48000
  // A man's vowels for 3 s: a learned spread, and the gain settled on his level.
  const names = ['a', 'i', 'u', 'e', 'o'] as const
  const speech = concat(...Array.from({ length: 12 }, (_, index) => concat(vowel(VOICES[1], names[index % 5]!, 0.2, sampleRate), silence(0.06, sampleRate))))
  const learned = listen(speech, sampleRate).at(-1)!.state
  assert.ok(learned.speaker.seen > 1)
  const a = vowel(VOICES[1], 'a', 0.3, sampleRate)
  const fresh = listen(a, sampleRate)
  // A peak of 1e29 would, held at its top (1), keep the mouth nearly shut for seconds: it starts afresh instead.
  const fromHugePeak = listen(a, sampleRate, undefined, undefined, undefined, { ...learned, peak: 1e29 })
  assert.ok(fromHugePeak[0]!.state.peak < 0.1, `peak ${fromHugePeak[0]!.state.peak}`)
  assert.ok(fromHugePeak[6]!.articulation.amount > 0.7, `amount at 0.1 s ${fromHugePeak[6]!.articulation.amount}`)
  // A variance of 1e300 breaks the speaker's spread, and the whole of it starts afresh, seconds heard and all: as if
  // from a cold start, not still trusting what was learned.
  const fromHugeVariance = listen(a, sampleRate, undefined, undefined, undefined, { ...learned, speaker: { ...learned.speaker, f1Var: 1e300 } })
  assert.ok(fromHugeVariance[0]!.state.speaker.seen < 0.05, `seen ${fromHugeVariance[0]!.state.speaker.seen}`)
  assert.ok(fromHugeVariance.every(reading => allFinite(reading.state)))
  const forgotten = listen(a, sampleRate, undefined, undefined, undefined, forgetSpeaker(learned))
  assert.deepEqual(fromHugeVariance.map(reading => reading.articulation), forgotten.map(reading => reading.articulation))
  assert.equal(fromHugeVariance.at(-1)!.articulation.viseme, fresh.at(-1)!.articulation.viseme)
  // One field broken is enough: the rest of the spread is not kept either.
  const oneBroken = listen(a, sampleRate, undefined, undefined, undefined, { ...learned, speaker: { ...learned.speaker, recentF2: Number.NaN } })
  assert.ok(oneBroken[0]!.state.speaker.seen < 0.05)
})

test('a state kept from before trial spreads keeps what it learned; one missing only some of their fields does not', () => {
  const sampleRate = 48000
  const names = ['a', 'i', 'u', 'e', 'o'] as const
  const speech = concat(...Array.from({ length: 12 }, (_, index) => concat(vowel(VOICES[1], names[index % 5]!, 0.2, sampleRate), silence(0.06, sampleRate))))
  const learned = listen(speech, sampleRate).at(-1)!.state
  const a = vowel(VOICES[1], 'a', 0.3, sampleRate)
  assert.equal(learned.speaker.trialAge, 0)
  const without = (drop: (field: string) => boolean): VoiceState['speaker'] =>
    Object.fromEntries(Object.entries(learned.speaker).filter(([field]) => !drop(field))) as VoiceState['speaker']
  const older = without(field => field.startsWith('trial'))
  const fromOlder = listen(a, sampleRate, undefined, undefined, undefined, { ...learned, speaker: older as VoiceState['speaker'] })
  const fromLearned = listen(a, sampleRate, undefined, undefined, undefined, learned)
  assert.deepEqual(fromOlder.map(reading => reading.articulation), fromLearned.map(reading => reading.articulation))
  assert.deepEqual(fromOlder.at(-1)!.state.speaker, fromLearned.at(-1)!.state.speaker)
  const fromPartly = listen(a, sampleRate, undefined, undefined, undefined, { ...learned, speaker: without(field => field === 'trialAge') })
  assert.ok(fromPartly[0]!.state.speaker.seen < 0.05, `seen ${fromPartly[0]!.state.speaker.seen}`)
})

test('after a burst, a quiet voice still opens the gate', () => {
  const sampleRate = 48000
  for (const pause of [2, 0.5]) {
    const sound = concat(
      vowel(VOICES[0], 'a', 0.1, sampleRate, pause === 2 ? 0.4 : 0.5),
      silence(pause, sampleRate),
      vowel(VOICES[0], 'a', 3, sampleRate, 0.012),
    )
    const quiet = listen(sound, sampleRate).slice(Math.round((pause + 0.2) * 60))
    const shut = quiet.filter(reading => reading.articulation.viseme === 'rest').length
    assert.equal(shut, 0, `${pause} s after: ${shut} of ${quiet.length} frames shut`)
    // And it opens further as the gain comes back down from the burst.
    assert.ok(quiet.at(-1)!.articulation.amount > 1.5 * quiet[0]!.articulation.amount)
  }
})

test('a click moves the gain only part of the way', () => {
  const sampleRate = 48000
  const sound = concat(silence(0.2, sampleRate), vowel(VOICES[0], 'a', 0.03, sampleRate, 0.5), vowel(VOICES[0], 'a', 1, sampleRate, 0.05))
  const after = listen(sound, sampleRate)[Math.round(0.4 * 60)]!.articulation.amount
  assert.ok(after > 0.28, `${after} just after the click`)
})

test('a back vowel whose F1 and F2 merge into one peak is not taken for a front one', () => {
  const sampleRate = 48000
  const formants = [{ hz: 400, bandwidth: 120 }, { hz: 600, bandwidth: 200 }, { hz: 2600, bandwidth: 250 }, { hz: 3500, bandwidth: 300 }]
  const readings = listen(voice({ f0: 200, formants, rms: 0.1 }, 0.4, sampleRate), sampleRate)
  assert.deepEqual(shownFrom(readings, sampleRate, 0.1), new Set(['round']))
})

test('a very deep voice\'s i, its F1 under 200 Hz, is still an i', () => {
  const sampleRate = 48000
  const formants = [{ hz: 180, bandwidth: 60 }, { hz: 1900, bandwidth: 120 }, { hz: 2500, bandwidth: 200 }, { hz: 3300, bandwidth: 250 }]
  const readings = listen(voice({ f0: 70, formants, rms: 0.1 }, 0.4, sampleRate), sampleRate)
  assert.deepEqual(shownFrom(readings, sampleRate, 0.1), new Set(['wide']))
})

test('a voice falling 18 dB stays open, its quieter part opening less until the gain catches up', () => {
  const sampleRate = 48000
  const readings = listen(concat(vowel(VOICES[0], 'a', 1, sampleRate, 0.06), vowel(VOICES[0], 'a', 6.5, sampleRate, 0.0075)), sampleRate)
  const at = (seconds: number): number => readings[Math.round(seconds * 60) - 1]!.articulation.amount
  assert.ok(readings.slice(60).every(reading => reading.articulation.viseme === 'open'))
  assert.ok(at(1.5) < 0.5 * at(0.9), `${at(1.5)} after the drop, ${at(0.9)} before`)
  assert.ok(at(7.4) > 0.75, `${at(7.4)} at the end`)
})

test('room noise between words stays under the gate', () => {
  const sampleRate = 48000
  const word = (): Float32Array => vowel(VOICES[0], 'a', 0.3, sampleRate, 0.2)
  const sound = concat(word(), silence(0.4, sampleRate), word(), silence(0.4, sampleRate), word(), silence(0.4, sampleRate))
  // Noise over the absolute gate (0.004), 30 dB under the words.
  const noise = whiteNoise(sound.length / sampleRate, sampleRate, 0.006)
  for (let index = 0; index < sound.length; index += 1) sound[index]! += noise[index]!
  const readings = listen(sound, sampleRate)
  // The middle of each pause after the first word.
  for (const pause of [0.3, 1.0, 1.7]) {
    const middle = readings.slice(Math.round((pause + 0.25) * 60), Math.round((pause + 0.4) * 60))
    assert.ok(middle.every(reading => reading.articulation.viseme === 'rest'), `pause at ${pause} s`)
  }
})

test('the gate closes a little under where it opens', () => {
  const sampleRate = 48000
  // Opened at 0.006, the voice falls to 0.0035: under the opening level (0.004), over the closing one (0.0028).
  const falling = listen(concat(vowel(VOICES[0], 'a', 0.3, sampleRate, 0.006), vowel(VOICES[0], 'a', 0.5, sampleRate, 0.0035)), sampleRate)
  assert.ok(falling.slice(30).every(reading => reading.articulation.viseme !== 'rest'))
  // The same level never opens it from silence.
  const low = listen(vowel(VOICES[0], 'a', 0.5, sampleRate, 0.0035), sampleRate)
  assert.ok(low.every(reading => reading.articulation.viseme === 'rest'))
})

test('a sound jittering either side of a boundary does not flip', () => {
  const sampleRate = 48000
  // An e drifting towards an o and back by 8% of F2 every 40 ms, about halfway between the two.
  const parts: Float32Array[] = []
  for (let index = 0; index < 50; index += 1) {
    const share = index % 2 ? 0.42 : 0.58
    const formants = VOWELS.female.e.map((formant, n) => ({
      hz: Math.exp(Math.log(formant.hz) * (1 - share) + Math.log(VOWELS.female.o[n]!.hz) * share),
      bandwidth: formant.bandwidth,
    }))
    parts.push(voice({ f0: 220, formants, rms: 0.1 }, 0.04, sampleRate))
  }
  const shown = listen(concat(...parts), sampleRate).slice(10).map(reading => reading.articulation.viseme)
  const flips = shown.filter((viseme, index) => index > 0 && viseme !== shown[index - 1]).length
  assert.equal(flips, 0, shown.join(' '))
})

test('a vowel with breath noise 14 dB under it is still the vowel, not a hiss', () => {
  const sampleRate = 48000
  for (const name of ['a', 'o'] as const) {
    const sound = vowel(VOICES[0], name, 0.5, sampleRate)
    const noise = whiteNoise(0.5, sampleRate, 0.02)
    for (let index = 0; index < sound.length; index += 1) sound[index]! += noise[index]!
    assert.deepEqual(shownFrom(listen(sound, sampleRate), sampleRate, 0.1), new Set([EXPECTED[name]]), name)
  }
})

test('a sound between two shapes reads as open, opening less on a low F1 than an a', () => {
  // F1 300 Hz, F2 1800 Hz: as near an i as a u, so no shape is sure, and the low F1 opens the mouth only so far.
  const between = voice({ f0: 140, formants: [{ hz: 300, bandwidth: 70 }, { hz: 1800, bandwidth: 100 }, { hz: 2700, bandwidth: 150 }], rms: 0.1 }, 0.5, 48000)
  const last = listen(between, 48000).at(-1)!.articulation
  assert.equal(last.viseme, 'open')
  assert.ok(last.openness! < 0.7, `openness ${last.openness}`)
  const a = listen(vowel(VOICES[1], 'a', 0.5, 48000), 48000).at(-1)!.articulation
  assert.equal(a.openness, 1)
})

test('a window too short for a spectrum reads the loudness alone, as an open mouth', () => {
  const sampleRate = 48000
  const sound = vowel(VOICES[0], 'i', 0.5, sampleRate)
  const readings = listen(sound, sampleRate, {}, 128, 128)
  assert.deepEqual(shownFrom(readings, sampleRate, 0.05), new Set(['open']))
})

test('after hearing a speaker\'s vowels, a voice far from the reference is read by its own spread', () => {
  const sampleRate = 48000
  // A large voice: every resonance a fifth lower than the reference man's, so its a lies where an o would.
  const small = (name: keyof typeof EXPECTED, seconds: number): Float32Array => voice({
    f0: 80,
    formants: VOWELS.male[name].map(formant => ({ hz: formant.hz * 0.8, bandwidth: formant.bandwidth })),
    rms: 0.1,
  }, seconds, sampleRate)
  const cold = listen(small('a', 0.4), sampleRate)
  assert.notEqual(cold.at(-1)!.articulation.viseme, 'open', 'unheard, its a reads as something else')
  let state = cold.at(-1)!.state
  for (const name of ['i', 'u', 'e', 'o', 'a', 'i', 'o', 'e', 'u'] as const) {
    for (const reading of listen(concat(small(name, 0.3), silence(0.1, sampleRate)), sampleRate, undefined, undefined, undefined, state))
      state = reading.state
  }
  for (const [name, shape] of Object.entries(EXPECTED) as [keyof typeof EXPECTED, SpeechViseme][]) {
    const readings = listen(small(name, 0.4), sampleRate, undefined, undefined, undefined, state)
    assert.equal(readings.at(-1)!.articulation.viseme, shape, name)
  }
  // One vowel held a long time is not taken for the speaker's whole spread, nor learned from past about a second.
  const held = listen(small('a', 3), sampleRate)
  assert.ok(held.at(-1)!.state.speaker.seen < 1.2)
  assert.deepEqual(new Set(held.slice(30).map(reading => reading.articulation.viseme)), new Set([cold.at(-1)!.articulation.viseme]))
})
