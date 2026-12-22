import type { OwnFacePart } from '../face/ownFace'
import assert from 'node:assert/strict'
import test from 'node:test'
import { EYE_ANCHOR, ownFace, ownLayers } from '../face/ownFace.test-support'
import { bindOwnIris, bindOwnPart } from './ownTurn'
import { bindTurnKeyform } from './turnKeyforms'

/** A key that moves a part by `move`, squeezes it to `width` about `cx` and leans it by `lean`, both ways alike. */
function key(cx: number, move: number, width: number, lean: number) {
  const box: [number, number, number, number] = [-250, -150, 250, 250]
  const grid = 21
  const lattice = (sign: number) => {
    const back: number[] = []
    for (let j = 0; j < grid; j++) {
      for (let i = 0; i < grid; i++) {
        const x = box[0] + 500 * i / (grid - 1)
        const y = box[1] + 400 * j / (grid - 1)
        back.push(cx + (x - cx - sign * move - lean * y) / width - x, 0)
      }
    }
    return { box, grid, back }
  }
  return { plus: lattice(1), minus: lattice(-1) }
}

const KEYS = { 'eye:R': key(80, 20, 0.75, 0.2), 'iris:R': key(80, 24, 0.5, 0.35), 'eye:L': key(-80, 20, 0.75, 0.2), 'iris:L': key(-80, 24, 0.5, 0.35), 'mouth': key(0, 25, 0.85, 0.1) }
const iris = ownLayers().find(layer => layer.name === 'irides-R')!
const box = Float32Array.of(iris.x, iris.y, iris.x + iris.w, iris.y, iris.x, iris.y + iris.h, iris.x + iris.w, iris.y + iris.h)
const placed = (offsets: Float32Array, i: number) => [box[i * 2]! + offsets[i * 2]!, box[i * 2 + 1]! + offsets[i * 2 + 1]!] as const

test('a far iris stays upright and near its width, close by the inner corner; the near one near its size', () => {
  const plain = bindTurnKeyform(KEYS, iris, box)!
  assert.ok(Math.abs(placed(plain.plus, 0)[0] - placed(plain.plus, 2)[0]) > 5, 'its own key leans it')
  const bound = bindOwnIris(KEYS, iris, iris, EYE_ANCHOR.R, box)!
  const corner = bindTurnKeyform(KEYS, { ...iris, name: 'eyewhite-R', role: 'eyewhite' }, Float32Array.of(EYE_ANCHOR.R.x0, 0))!
  for (const [offsets, least] of [[bound.plus, 0.8], [bound.minus, 0.92]] as const) {
    assert.ok(Math.abs(placed(offsets, 0)[0] - placed(offsets, 2)[0]) < 1e-3, 'upright')
    const width = (placed(offsets, 1)[0] - placed(offsets, 0)[0]) / iris.w
    assert.ok(width >= least - 1e-5 && width <= 1, `width ${width}`)
    const height = (placed(offsets, 2)[1] - placed(offsets, 0)[1]) / iris.h
    assert.ok(height > 0.96 && height < 1.04, `height ${height}`)
  }
  const gap = placed(bound.plus, 0)[0] - (EYE_ANCHOR.R.x0 + corner.plus[0]!)
  assert.ok(gap > 0 && gap < 0.5 * (iris.x - EYE_ANCHOR.R.x0), `${gap} from the inner corner`)
})

test('a highlight goes with its iris and is never squeezed', () => {
  const highlight = { ...iris, name: 'irides-highlight-R', x: iris.x + 6, y: iris.y + 6, w: 8, h: 8 }
  const at = Float32Array.of(highlight.x, highlight.y, highlight.x + 8, highlight.y + 8)
  for (const offsets of [bindOwnIris(KEYS, highlight, iris, EYE_ANCHOR.R, at)!.plus, bindOwnIris(KEYS, highlight, iris, EYE_ANCHOR.R, at)!.minus]) {
    assert.ok(Math.abs(offsets[0]! - offsets[2]!) < 1e-6 && Math.abs(offsets[1]! - offsets[3]!) < 1e-6)
  }
})

test('the closed line takes the turn of the lash it is changed for', () => {
  const own = ownFace()
  const eye = own.eyes!.R!
  const lash = ownLayers().find(layer => layer.name === 'eyelash-R')!
  const smile = ownLayers().find(layer => layer.name === 'eye-smile-R')!
  // The same place on both lines: a quarter along, on the line.
  const at = (curve: { x0: number, x1: number, y: number[] }) => Float32Array.of(curve.x0 + (curve.x1 - curve.x0) / 4, curve.y[8]!)
  const part = (name: 'lash' | 'smile'): OwnFacePart => ({ eye: 'R', part: name })
  const a = bindOwnPart(KEYS, lash, at(eye.open), part('lash'), own)!
  const b = bindOwnPart(KEYS, smile, at(eye.smileLine), part('smile'), own)!
  for (const i of [0, 1]) assert.ok(Math.abs(a.plus[i]! - b.plus[i]!) < 1e-3 && Math.abs(a.minus[i]! - b.minus[i]!) < 1e-3)
})

test('the far lash is heavier at its outer end alone', () => {
  const own = ownFace()
  const eye = own.eyes!.R!
  const lash = ownLayers().find(layer => layer.name === 'eyelash-R')!
  // Along the lash's under edge and its upper one: inner, middle, outer.
  const at = new Float32Array([4, 16, 30].flatMap(i => [eye.open.x0 + i / 32 * 100, eye.open.y[i]!, eye.open.x0 + i / 32 * 100, eye.open.y[i]! - eye.lashWidth]))
  const plain = bindTurnKeyform(KEYS, lash, at)!
  const bound = bindOwnPart(KEYS, lash, at, { eye: 'R', part: 'lash' }, own)!
  const thicker = (offsets: Float32Array, base: Float32Array, i: number) => (offsets[i * 4 + 1]! - offsets[i * 4 + 3]!) - (base[i * 4 + 1]! - base[i * 4 + 3]!)
  assert.ok(Math.abs(thicker(bound.plus, plain.plus, 0)) < 1e-3)
  assert.ok(thicker(bound.plus, plain.plus, 2) > 2)
  assert.deepEqual(bound.minus, plain.minus, 'the near one as its key has it')
})

test('the four flats of a mouth turn as one drawing', () => {
  const own = ownFace()
  const at = Float32Array.of(-10, 100, 12, 118)
  const turned = (['fill', 'line', 'tongue', 'teeth'] as const).map((part) => {
    const layer = ownLayers().find(l => l.name === `mouth-own-${part}`)!
    // (Each with points of its own beside the two asked about.)
    const rest = Float32Array.of(...at, layer.x, layer.y - part.length * 3)
    return bindOwnPart(KEYS, layer, rest, { mouth: part }, own)!.plus.slice(0, 4)
  })
  for (const offsets of turned) assert.deepEqual(offsets, turned[0])
})
