import type { SpeechArticulation } from './articulation'
import assert from 'node:assert/strict'
import test from 'node:test'
import { articulationDriverPatch, RESTING_MOUTH, VISEME_JAW } from './articulation'

// The mapping must stay the figure mechanism layer's (src/anime25drig/speechDriver.ts there,
// speechArticulationDriverPatch): the values below are what that function gives for the same articulations.

test('each shape opens the jaw as far as the mechanism layer has it', () => {
  assert.deepEqual(VISEME_JAW, { rest: 0, closed: 0, wide: 0.54, round: 0.64, narrow: 0.34, open: 0.78 })
})

test('an articulation becomes the same driver values as in the mechanism layer', () => {
  const cases: [SpeechArticulation, ReturnType<typeof articulationDriverPatch>][] = [
    [{ energy: 0.5, viseme: 'open', amount: 0.5 }, { jaw: 0.39, mouthWide: 0, mouthRound: 0, mouthNarrow: 0, mouthSeal: 0, talking: false }],
    [{ energy: 1, viseme: 'wide', amount: 1, openness: 0.72 }, { jaw: 0.54 * 0.72, mouthWide: 1, mouthRound: 0, mouthNarrow: 0, mouthSeal: 0, talking: false }],
    [{ energy: 0.8, viseme: 'round', amount: 0.8, openness: 0.65 }, { jaw: 0.64 * 0.8 * 0.65, mouthWide: 0, mouthRound: 0.8, mouthNarrow: 0, mouthSeal: 0, talking: false }],
    [{ energy: 0.3, viseme: 'narrow', amount: 0.3 }, { jaw: 0.34 * 0.3, mouthWide: 0, mouthRound: 0, mouthNarrow: 0.3, mouthSeal: 0, talking: false }],
    [{ energy: 0.6, viseme: 'closed', amount: 0.6 }, { jaw: 0, mouthWide: 0, mouthRound: 0, mouthNarrow: 0, mouthSeal: 0.6, talking: false }],
    [{ energy: 0, viseme: 'rest', amount: 0.4 }, { jaw: 0, mouthWide: 0, mouthRound: 0, mouthNarrow: 0, mouthSeal: 0, talking: false }],
    // Amount is held to 0…1, openness to 0…1.2; a non-finite openness counts as 1, a non-finite amount as 0.
    [{ energy: 1, viseme: 'open', amount: 3, openness: 2 }, { jaw: 0.78 * 1.2, mouthWide: 0, mouthRound: 0, mouthNarrow: 0, mouthSeal: 0, talking: false }],
    [{ energy: 1, viseme: 'round', amount: -1, openness: -1 }, { jaw: 0, mouthWide: 0, mouthRound: 0, mouthNarrow: 0, mouthSeal: 0, talking: false }],
    [{ energy: 1, viseme: 'wide', amount: 0.5, openness: Number.NaN }, { jaw: 0.27, mouthWide: 0.5, mouthRound: 0, mouthNarrow: 0, mouthSeal: 0, talking: false }],
    [{ energy: null, viseme: 'open', amount: Number.NaN }, { jaw: 0, mouthWide: 0, mouthRound: 0, mouthNarrow: 0, mouthSeal: 0, talking: false }],
  ]
  for (const [articulation, expected] of cases) {
    const patch = articulationDriverPatch(articulation)
    assert.deepEqual(Object.keys(patch).toSorted(), Object.keys(expected).toSorted())
    for (const key of Object.keys(expected) as (keyof typeof expected)[]) {
      if (typeof expected[key] === 'number')
        assert.ok(Math.abs((patch[key] as number) - (expected[key] as number)) < 1e-12, `${articulation.viseme} ${key}: ${patch[key]}`)
      else assert.equal(patch[key], expected[key])
    }
  }
})

test('a resting mouth is every mouth value at rest, talking off', () => {
  assert.deepEqual(articulationDriverPatch({ energy: 0, viseme: 'rest', amount: 0 }), RESTING_MOUTH)
})
