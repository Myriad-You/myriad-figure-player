import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { FigureError } from '../errors'
import { readAnime25DPlayback, writeAnime25DPlayback } from './packageFormat'
import { pieceClass, pieceSide } from './pieces'
import { isAnime25DPlayback } from './types'

/** A version 9 package: the shared cases' version 8 package with its version raised. */
function packageV9(): Record<string, any> {
  const vectors = JSON.parse(readFileSync(new URL('../../contracts/figure_package_conformance.json', import.meta.url), 'utf8'))
  return { ...structuredClone(vectors.packages.v8), version: 9 }
}

function withLayer(playback: Record<string, any>, fields: Record<string, unknown>): Record<string, any> {
  return { ...playback, layers: [{ ...playback.layers[0], ...fields }] }
}

const bow = {
  id: 'topwear:bow', label: '领结', kind: 'accessory', side: null, host: 'topwear:sailor-collar',
  over: ['topwear:shirt', 'topwear:sailor-collar'], hiddenComplete: true, follow: 'host',
  motion: { motion: 'flutter', anchor: [50, 90], bone: 'chest', material: 'ribbon', stiffness: 0.2, weight: 0.25 },
  source: 'ai-vision', humanFields: ['label'], mergedFrom: [],
  accents: [{ label: '星形结', layer: 'topwear:bow', mask: { x: 0.5, y: 0, w: 0.1, h: 0.1 } }],
}

test('piece ids: a class, a slug the role resolution keeps whole, a side of the picture', () => {
  for (const id of ['topwear', 'skin', 'topwear:bow', 'earwear:birdcage@l', 'headwear:clip-star@r', 'eyewear:glasses', 'topwear:bow-b', 'skin:chest', 'neckwear:x2a']) {
    assert.notEqual(pieceClass(id), null, id)
  }
  for (const id of [
    'hat', 'Topwear:bow', 'topwear:', 'topwear:Bow', 'topwear:bow-2', 'topwear:bow-left', 'topwear:cardigan-lining', 'topwear:l',
    'topwear:bow@L', 'topwear:bow@x', 'topwear:bow.front', 'topwear:bow--b', 'topwear:-bow', 'front-hair:3', `topwear:${'a'.repeat(33)}`, 7,
  ]) {
    assert.equal(pieceClass(id), null, String(id))
  }
  assert.equal(pieceClass(`topwear:${'a'.repeat(32)}`), 'topwear')
  assert.equal(pieceClass('earwear:birdcage@l'), 'earwear')
  assert.equal(pieceSide('earwear:birdcage@l'), 'L')
  assert.equal(pieceSide('earwear:birdcage@r'), 'R')
  assert.equal(pieceSide('topwear:bow'), null)
})

test('a version 9 package holds a table of its pieces, and its layers name theirs', () => {
  const v9 = withLayer({ ...packageV9(), pieces: { version: 1, pieces: [bow] } }, {
    name: 'topwear:bow', role: 'topwear', group: 'body', piece: 'topwear:bow',
    pieces: ['topwear:cardigan'], pieceRegions: [{ piece: 'topwear:cardigan', mask: { x: 0.6, y: 0, w: 0.1, h: 0.1 } }],
  })
  assert.equal(isAnime25DPlayback(v9), true)
  assert.equal(isAnime25DPlayback({ ...v9, pieces: { version: 1, pieces: [] } }), true, 'an empty table')
  assert.equal(isAnime25DPlayback({ ...packageV9(), pieces: undefined }), true, 'no table')
  const minimal = { id: 'headwear:clip-star', label: '星星发夹', kind: 'accessory', source: 'human' }
  assert.equal(isAnime25DPlayback({ ...v9, pieces: { version: 1, pieces: [minimal] } }), true, 'the fields a piece needs')
  assert.equal(isAnime25DPlayback(withLayer(packageV9(), { piece: 'topwear:not-in-the-table' })), true, 'a piece the table does not list')
})

test('a piece table out of shape is refused', () => {
  const v9 = packageV9()
  const table = (...pieces: unknown[]) => ({ ...v9, pieces: { version: 1, pieces } })
  const cases: Array<[string, Record<string, unknown>]> = [
    ['a table of another version', { ...v9, pieces: { version: 2, pieces: [] } }],
    ['a table that is a list', { ...v9, pieces: [bow] }],
    ['two pieces of one id', table(bow, bow)],
    ['an id out of shape', table({ ...bow, id: 'topwear:Bow' })],
    ['no label', table({ ...bow, label: undefined })],
    ['a label of 65', table({ ...bow, label: 'x'.repeat(65) })],
    ['another kind', table({ ...bow, kind: 'hat' })],
    ['skin that is not the body', table({ ...bow, id: 'skin', kind: 'garment' })],
    ['the body that is not skin', table({ ...bow, kind: 'body' })],
    ['a side its id does not name', table({ ...bow, side: 'L' })],
    ['the other side than its id names', table({ ...bow, id: 'earwear:birdcage@l', side: 'R' })],
    ['no side where its id names one', table({ ...bow, id: 'earwear:birdcage@l', side: undefined })],
    ['side null where its id names one', table({ ...bow, id: 'earwear:birdcage@l', side: null })],
    ['a host not on the list', table({ ...bow, host: 'shoulder' })],
    ['hosted on itself', table({ ...bow, host: 'topwear:bow' })],
    ['over itself', table({ ...bow, over: ['topwear:bow'] })],
    ['over something not a piece', table({ ...bow, over: ['shirt'] })],
    ['hidden complete not a boolean', table({ ...bow, hiddenComplete: 1 })],
    ['another follow', table({ ...bow, follow: 'head' })],
    ['a motion out of shape', table({ ...bow, motion: { ...bow.motion, stiffness: 2 } })],
    ['another source', table({ ...bow, source: 'pipeline' })],
    ['a human field not a field', table({ ...bow, humanFields: ['id'] })],
    ['a human field twice', table({ ...bow, humanFields: ['label', 'label'] })],
    ['merged from something not a piece', table({ ...bow, mergedFrom: ['bow'] })],
    ['an accent with no layer', table({ ...bow, accents: [{ label: 'x', mask: bow.accents[0]!.mask }] })],
    ['an accent mask outside the atlas', table({ ...bow, accents: [{ ...bow.accents[0], mask: { x: 0.95, y: 0, w: 0.1, h: 0.1 } }] })],
  ]
  for (const [name, variant] of cases) assert.equal(isAnime25DPlayback(variant), false, name)
  assert.equal(isAnime25DPlayback(table({ ...bow, host: 'ears@r' })), true, 'a part of the body')
  assert.equal(isAnime25DPlayback(table({ ...bow, host: 'topwear' })), true, 'a coarse class')
  assert.equal(isAnime25DPlayback(table({ ...bow, motion: null, side: undefined, host: null })), true, 'null where none')
  assert.equal(isAnime25DPlayback(table({ ...bow, id: 'skin', kind: 'body' })), true, 'the skin')
})

test('a layer\'s piece fields out of shape are refused', () => {
  const v9 = packageV9()
  const region = { piece: 'topwear:cardigan', mask: { x: 0.6, y: 0, w: 0.1, h: 0.1 } }
  const cases: Array<[string, Record<string, unknown>]> = [
    ['a piece out of shape', { piece: 'Bow' }],
    ['pieces not a list', { pieces: 'topwear:cardigan' }],
    ['a region of a piece it does not hold', { pieceRegions: [region] }],
    ['a region with no mask', { pieces: ['topwear:cardigan'], pieceRegions: [{ piece: 'topwear:cardigan' }] }],
  ]
  for (const [name, fields] of cases) assert.equal(isAnime25DPlayback(withLayer(v9, fields)), false, name)
})

test('the masks are cut out of the atlas with the layers, within the same bound', () => {
  const v9 = withLayer(packageV9(), { atlas: { x: 0, y: 0, w: 1, h: 1 } })
  const whole = { x: 0, y: 0, w: 1, h: 1 }
  const accents = (count: number) => Array.from({ length: count }, (_, index) => ({ label: `a${index}`, layer: 'face', mask: whole }))
  const table = (count: number) => ({ ...v9, pieces: { version: 1, pieces: [{ ...bow, accents: accents(count) }] } })
  assert.equal(isAnime25DPlayback(table(3)), true)
  assert.equal(isAnime25DPlayback(table(4)), false)
  const regions = (count: number) => withLayer(v9, {
    pieces: ['topwear:cardigan'],
    pieceRegions: Array.from({ length: count }, () => ({ piece: 'topwear:cardigan', mask: whole })),
  })
  assert.equal(isAnime25DPlayback(regions(3)), true)
  assert.equal(isAnime25DPlayback(regions(4)), false)
})

test('a person\'s part profile, and the pieces, are version 9\'s alone', () => {
  const v9 = packageV9()
  const profile = { version: 1, source: 'human', parts: [] }
  assert.equal(isAnime25DPlayback({ ...v9, partProfile: profile }), true)
  assert.equal(isAnime25DPlayback({ ...v9, version: 8, partProfile: profile }), false)
  const loose = withLayer({ ...v9, version: 8, pieces: 'anything' }, { piece: 'Anything', pieces: 3, pieceRegions: {} })
  assert.equal(isAnime25DPlayback(loose), true, 'fields version 8 does not define are not read')
})

function unconvertible(version: number, field: string) {
  return (error: unknown) => error instanceof FigureError && error.code === 'anime25dPlaybackUnconvertible' &&
    error.params.version === version && error.params.field === field
}

test('what an older document holds under the names version 9 defines is carried, and is its own again written back', () => {
  for (const older of [8, 7]) {
    const v8 = withLayer({ ...packageV9(), version: 8, pieces: 'stray' }, { piece: 'stray', pieces: 1, pieceRegions: 2 })
    const document = older === 8 ? v8 : writeAnime25DPlayback(readAnime25DPlayback(v8 as never), 7)
    const held = readAnime25DPlayback(document as never) as unknown as Record<string, any>
    assert.equal(held.version, 9)
    assert.equal(held.pieces, undefined)
    assert.equal(held['pieces@8'], 'stray')
    assert.deepEqual(Object.keys(held.layers[0]).slice(-3), ['piece@8', 'pieces@8', 'pieceRegions@8'])
    assert.equal(isAnime25DPlayback(held), true)
    assert.equal(JSON.stringify(writeAnime25DPlayback(held as never, older as 7 | 8)), JSON.stringify(document), `version ${older}`)
    const taken = { ...document, 'pieces@8': 0 }
    assert.throws(() => readAnime25DPlayback(taken as never), unconvertible(9, 'pieces@8'))
    const takenLayer = withLayer(document as never, { 'piece@8': 0 })
    assert.throws(() => readAnime25DPlayback(takenLayer as never), unconvertible(9, 'layers.0.piece@8'))
  }
})

test('a package with pieces cannot be written in a version without them', () => {
  const v9 = packageV9()
  const cases: Array<[string, Record<string, unknown>]> = [
    ['pieces', { ...v9, pieces: { version: 1, pieces: [] } }],
    ['layers.0.piece', withLayer(v9, { piece: 'topwear' })],
    ['layers.0.pieces', withLayer(v9, { pieces: [] })],
    ['layers.0.pieceRegions', withLayer(v9, { pieceRegions: [] })],
    ['partProfile.source', { ...v9, partProfile: { version: 1, source: 'human', parts: [] } }],
  ]
  for (const version of [8, 7] as const) {
    for (const [field, variant] of cases) {
      assert.throws(() => writeAnime25DPlayback(variant as never, version), unconvertible(version, field), `${version} ${field}`)
    }
  }
  assert.equal(writeAnime25DPlayback(v9 as never, 8).version, 8, 'one without them can')
  assert.equal(writeAnime25DPlayback(withLayer(v9, { piece: undefined }) as never, 8).version, 8, 'a field left undefined is none')
  const both = { ...v9, 'pieces@8': 'X', pieces: undefined }
  assert.equal((writeAnime25DPlayback(both as never, 8) as unknown as Record<string, unknown>).pieces, 'X', 'never in place of a value')
  const read = readAnime25DPlayback({ ...v9, version: 8, pieces: 'X', 'pieces@8': undefined } as never) as unknown as Record<string, unknown>
  assert.equal(read['pieces@8'], 'X')
  const layer = writeAnime25DPlayback(withLayer(v9, { 'piece@8': 'X', piece: undefined }) as never, 8).layers[0] as unknown as Record<string, unknown>
  assert.equal(layer.piece, 'X')
  const otherCredits = { ...v9, credits: [{ name: 'Painter' }], pieces: { version: 1, pieces: [] } }
  assert.throws(() => writeAnime25DPlayback(otherCredits as never, 7), unconvertible(7, 'pieces'), 'the pieces are checked first')
})

/** `value` with every object's keys in sorted order, as a server keeps a package. */
function sortedKeys(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(sortedKeys)
  if (value === null || typeof value !== 'object') return value
  return Object.fromEntries(Object.keys(value).toSorted().map(key => [key, sortedKeys((value as Record<string, unknown>)[key])]))
}

test('version 8 and 9 differ by the version alone, which keeps its place', () => {
  const stored = sortedKeys(withLayer({ ...packageV9(), version: 8, pieces: 'stray', zeta: 1 }, { piece: 'stray' }))
  const held = readAnime25DPlayback(stored as never) as unknown as Record<string, any>
  assert.deepEqual(Object.keys(held), Object.keys(stored as object).map(key => key === 'pieces' ? 'pieces@8' : key))
  assert.equal(JSON.stringify(writeAnime25DPlayback(held as never, 8)), JSON.stringify(stored), 'byte for byte')
})
