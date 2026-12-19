import type { Anime25DPlaybackLayer } from '../package/types'
import assert from 'node:assert/strict'
import test from 'node:test'
import { layerMount } from './layerMount'

const at = (role: string, name = role, side: 'L' | 'R' | null = null) => ({ name, role, side }) as Pick<Anime25DPlaybackLayer, 'name' | 'role' | 'side'>

test('a body part is the layers of its role, of its side or of none', () => {
  const ear = layerMount({ role: 'earwear', mount: 'ears@l' })!
  assert.deepEqual(ear.roles, ['ears'])
  assert.ok(ear.holds(at('ears', 'ears-l', 'L')) && ear.holds(at('ears')))
  assert.ok(!ear.holds(at('ears', 'ears-r', 'R')) && !ear.holds(at('face')))
  const waist = layerMount({ role: 'objects', mount: 'waist' })!
  assert.deepEqual(waist.roles, ['bottomwear', 'topwear'])
  assert.ok(layerMount({ role: 'neckwear', mount: 'torso' })!.holds(at('topwear')))
})

test('a piece is its layer, its sub-layers, or for a coarse class its role', () => {
  const bow = layerMount({ role: 'objects', mount: 'topwear:bow' })!
  assert.equal(bow.roles, null)
  assert.ok(bow.holds(at('topwear', 'topwear:bow')) && bow.holds(at('topwear', 'topwear:bow.knot')))
  assert.ok(!bow.holds(at('topwear', 'topwear:bowtie')) && !bow.holds(at('topwear')))
  assert.ok(layerMount({ role: 'objects', mount: 'topwear' })!.holds(at('topwear', 'shirt')))
})

test('a mount is read only on what the player carries rigid, and only as the format spells it', () => {
  assert.equal(layerMount({ role: 'headwear' }), null)
  assert.equal(layerMount({ role: 'topwear', mount: 'torso' }), null, 'a garment is drawn as part of the body')
  assert.equal(layerMount({ role: 'headwear', phys: 'hair', mount: 'front-hair' }), null)
  assert.equal(layerMount({ role: 'headwear', fade: 'eyeOpen', mount: 'front-hair' }), null)
  for (const mount of ['head', 'ears', 'ear-l', 'Front-hair', 'headwear:clip-2', 'face:x', 7, 'constructor', 'toString'])
    assert.equal(layerMount({ role: 'headwear', mount }), null, String(mount))
  assert.ok(layerMount({ role: 'headwear', mount: 'headwear:clip-b@l' }))
})

test('a piece of every class of version 9 may be mounted on: glasses, skin, a glove', () => {
  for (const mount of ['eyewear:glasses', 'eyewear', 'skin', 'skin:neckline', 'handwear', 'handwear:glove@l'])
    assert.ok(layerMount({ role: 'objects', mount }), mount)
  assert.ok(layerMount({ role: 'objects', mount: 'eyewear:glasses' })!.holds(at('eyewear', 'eyewear:glasses.lens')))
  assert.ok(layerMount({ role: 'objects', mount: 'skin' })!.holds(at('topwear', 'skin')))
  for (const mount of ['hair:lock', 'skin:neck-2', 'Eyewear:glasses'])
    assert.equal(layerMount({ role: 'objects', mount }), null, mount)
})
