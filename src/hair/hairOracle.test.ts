import type { Anime25DPlaybackLayer, Anime25DShellProfile } from '../package/types'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { sampleAnime25DHairlinePinWeights } from '../head/shellDeformation'
import { buildAnime25DLayerBinding } from '../mesh/layerBinding'
import { bindHairSurface, constrainHairSurface } from './hairSurface'

interface Case {
  layer: Anime25DPlaybackLayer
  rest: number[]
  weights: number[]
  along: number[]
  pins: number[] | null
  mobility: number[]
  swung: number[]
  settled: number[]
}

// The native ports are held to rust/fixtures/hair-oracle.json, so it has to say what this player does now: a change to
// how hair is bound or put back into shape, its file not written again, would pass here and on both ports.
test('the reference the native ports are held to is what this player computes', () => {
  const { face, shells } = JSON.parse(readFileSync(new URL('../../rust/fixtures/hair-oracle.json', import.meta.url), 'utf8')) as {
    face: Parameters<typeof buildAnime25DLayerBinding>[0]['face']
    shells: { shellProfile: Anime25DShellProfile, layers: Case[] }[]
  }
  let turned = 0
  for (const { shellProfile, layers } of shells) {
    for (const recorded of layers) {
      const source = recorded.layer
      const same = (values: ArrayLike<number>, key: 'rest' | 'weights' | 'along' | 'mobility' | 'settled') => {
        const stored = recorded[key]
        assert.equal(values.length, stored.length, `${source.name}: ${key}`)
        const at = stored.findIndex((value, i) => value !== values[i])
        assert.equal(at, -1, `${source.name}: ${key}[${at}] is ${values[at]}, the file has ${stored[at]}: write it again (rust/scripts/hair-oracle.ts)`)
      }
      const binding = buildAnime25DLayerBinding({ source, canvasWidth: 300, face, layerZ: 0 })
      same(binding.rest, 'rest')
      same(binding.strandWeights!, 'weights')
      same(binding.alongStrand!, 'along')
      const pins = source.role === 'front-hair' ? sampleAnime25DHairlinePinWeights(binding.rest, source, binding.rows, shellProfile) : null
      assert.deepEqual(pins && Array.from(pins, pin => pin + 0), recorded.pins, `${source.name}: pins`)
      const surface = bindHairSurface(binding.rest, binding.indices, binding.alongStrand!, pins)
      same(surface.mobility, 'mobility')
      surface.candidate.set(recorded.swung)
      constrainHairSurface(surface)
      same(surface.candidate, 'settled')
      if (recorded.settled.some((value, i) => value !== recorded.swung[i])) turned++
    }
  }
  assert.ok(turned > 5, `${turned} layers put back into shape`)
})
