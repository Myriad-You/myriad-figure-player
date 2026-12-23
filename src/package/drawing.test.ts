import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { drawingOf, isDrawing } from './drawing'
import { FigureError } from './errors'
import { readAnime25DPlayback, writeAnime25DPlayback } from './packageFormat'
import { isAnime25DPlayback } from './types'

const { packages } = JSON.parse(readFileSync(new URL('../../contracts/figure_package_conformance.json', import.meta.url), 'utf8')) as { packages: Record<string, any> }

/** A version 10 package of a face, a bow and an iris, with `drawing`. */
function package10(drawing?: unknown): any {
  const v9 = structuredClone(packages.v9 ?? { ...packages.v8, version: 9 })
  const [face] = v9.layers
  v9.layers = [face, { ...structuredClone(face), name: 'bow', role: 'headwear' }, { ...structuredClone(face), name: 'irides-L', role: 'irides', side: 'L' }]
  return { ...v9, version: 10, ...(drawing === undefined ? {} : { drawing }) }
}
const FACE = package10().layers[0].name as string
const MOVE = { layers: ['bow'], axis: 'headYaw', past: 0.4, back: 0.3, under: FACE }

test('a version 10 package holds with a drawing or without, and is held as it is', () => {
  for (const drawing of [undefined, { version: 1 }, { version: 1, switches: [], clips: [] }, { version: 1, switches: [MOVE, { ...MOVE, past: -0.4, back: -0.3 }], clips: [{ layers: ['bow'], inside: [FACE] }] }]) {
    const made = package10(drawing)
    assert.equal(isAnime25DPlayback(made), true, JSON.stringify(drawing))
    assert.equal(readAnime25DPlayback(made), made)
    assert.equal(drawingOf(made), made.drawing)
  }
})

test('a drawing that names what is not there, or says a move or a cut that cannot be, is refused', () => {
  const { layers } = package10()
  const move = (change: object) => ({ version: 1, switches: [{ ...MOVE, ...change }] })
  const clip = (...clips: object[]) => ({ version: 1, clips })
  const bad: Record<string, unknown> = {
    'no version': { switches: [] },
    'another version': { version: 2 },
    'a layer it has not': move({ layers: ['hat'] }),
    'a place it has not': move({ under: 'hat' }),
    'no layer': move({ layers: [] }),
    'no place': move({ under: undefined }),
    'two places': move({ over: FACE }),
    'under itself': move({ under: 'bow' }),
    'another axis': move({ axis: 'headRoll' }),
    'no margin': move({ back: 0.4 }),
    'a margin too thin': move({ back: 0.39 }),
    'past the full turn': move({ past: 1.2 }),
    'not a number': move({ past: Number.NaN }),
    'too slow': move({ seconds: 3 }),
    'cut to nothing named': clip({ layers: ['bow'] }),
    'cut to an empty list': clip({ layers: ['bow'], inside: [] }),
    'cut to itself': clip({ layers: ['bow'], outside: ['bow'] }),
    'two masks': clip({ layers: ['bow'], inside: [FACE] }, { layers: ['bow'], outside: [FACE] }),
    'an iris': clip({ layers: ['irides-L'], inside: [FACE] }),
    'a field of its own no reader knows': { version: 1, unread: {} },
    'one in a switch': move({ ease: 'in' }),
    'one in a clip': clip({ layers: ['bow'], inside: [FACE], note: 1 }),
    'a list with a hole': { version: 1, clips: Array.from({ length: 1 }) },
  }
  assert.equal(isDrawing(move({ past: 0.3, back: 0.28 }), layers), true, 'just the least margin')
  for (const [what, drawing] of Object.entries(bad)) assert.equal(isDrawing(drawing, layers), false, what)
  assert.equal(isAnime25DPlayback(package10(move({ under: 'hat' }))), false)
})

test('the field means nothing in an earlier version', () => {
  const v9 = { ...package10({ version: 1, switches: [MOVE] }), version: 9 }
  assert.equal(isAnime25DPlayback(v9), true)
  assert.equal(isAnime25DPlayback({ ...v9, drawing: 'anything' }), true)
  assert.equal(drawingOf(v9), undefined)
})

test('version 9 and 10 convert into each other, field by field in place, and no drawing is lost', () => {
  const v9 = { ...package10(), version: 9 }
  const v10 = writeAnime25DPlayback(v9, 10)
  assert.equal(JSON.stringify(v10), JSON.stringify(package10()))
  assert.equal(JSON.stringify(writeAnime25DPlayback(v10, 9)), JSON.stringify(v9))
  assert.equal(JSON.stringify(writeAnime25DPlayback(v10, 8)), JSON.stringify(writeAnime25DPlayback(v9, 8)))
  const stray = { ...v9, drawing: 'mine' }
  const carried = writeAnime25DPlayback(stray, 10) as any
  assert.equal(carried['drawing@9'], 'mine')
  assert.equal(drawingOf(carried), undefined)
  assert.equal(JSON.stringify(writeAnime25DPlayback(carried, 9)), JSON.stringify(stray))
  const unconvertible = (version: number, field: string) => (error: unknown) =>
    error instanceof FigureError && error.code === 'anime25dPlaybackUnconvertible' && error.params.version === version && error.params.field === field
  assert.throws(() => writeAnime25DPlayback(carried === null ? v9 : { ...stray, 'drawing@9': 1 } as any, 10), unconvertible(10, 'drawing@9'))
  for (const version of [7, 8, 9] as const) assert.throws(() => writeAnime25DPlayback(package10({ version: 1 }), version), unconvertible(version, 'drawing'))
})
