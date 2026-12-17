import assert from 'node:assert/strict'
import test from 'node:test'
import { isAnime25DPlayback } from '../src/anime25drig/types'
import { variant, VARIANTS } from './variants'

test('every variant is a package by the format, and none is the one before it', () => {
  const seen = new Set<string>()
  for (const name of Object.keys(VARIANTS)) {
    const playback = variant(name)
    assert.ok(isAnime25DPlayback(playback), name)
    seen.add(JSON.stringify(playback))
  }
  assert.equal(seen.size, Object.keys(VARIANTS).length)
})
