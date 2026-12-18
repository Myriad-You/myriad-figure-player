import type { VoiceAnalysis } from './analysis'
import type { SpeechViseme } from './articulation'
import assert from 'node:assert/strict'
import test from 'node:test'
import { analyzeVoiceFrame, restingVoiceState } from './analysis'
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
    assert.deepEqual(shownFrom(readings, sampleRate, 0), new Set(['narrow']))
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
  assert.ok(opening > 0 && closing > opening, `opened in ${opening} frames, closed in ${closing}`)
  const fading = off.slice(frameOf(0.3)).filter(reading => reading.articulation.amount > 0)
  assert.ok(fading.every(reading => reading.articulation.viseme === 'open'))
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
