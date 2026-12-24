import type { OwnFacePart } from '../face/ownFace'
import assert from 'node:assert/strict'
import test from 'node:test'
import { EYE_ANCHOR, ownFace, ownLayers } from '../face/ownFace.test-support'
import { bindOwnIris, bindOwnMouthStretch, bindOwnPart, bindOwnShutting, ownMouthStretch } from './ownTurn'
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

test('a turned iris stays upright, the near one near its size', () => {
  const plain = bindTurnKeyform(KEYS, iris, box)!
  assert.ok(Math.abs(placed(plain.plus, 0)[0] - placed(plain.plus, 2)[0]) > 5, 'its own key leans it')
  const bound = bindOwnIris(KEYS, iris, iris, EYE_ANCHOR.R, box)!
  for (const [offsets, least] of [[bound.plus, 0.5], [bound.minus, 0.92]] as const) {
    assert.ok(Math.abs(placed(offsets, 0)[0] - placed(offsets, 2)[0]) < 1e-3, 'upright')
    const width = (placed(offsets, 1)[0] - placed(offsets, 0)[0]) / iris.w
    assert.ok(width >= least - 1e-5 && width <= 1, `width ${width}`)
    const height = (placed(offsets, 2)[1] - placed(offsets, 0)[1]) / iris.h
    assert.ok(height > 0.96 && height < 1.04, `height ${height}`)
  }
})

/** The far iris and its white, turned: the iris's width to its own, the white's to its own, and the white left of and right of it. */
function farEye(irisWidth: number, whiteWidth: number) {
  const keys = { ...KEYS, 'eye:R': key(80, 20, whiteWidth, 0), 'iris:R': key(80, 24, irisWidth, 0) }
  const { x0, x1 } = EYE_ANCHOR.R
  const { plus } = bindOwnIris(keys, iris, iris, EYE_ANCHOR.R, box)!
  const white = bindTurnKeyform(keys, { ...iris, name: 'eyewhite-R', role: 'eyewhite' }, Float32Array.of(x0, 0, x1, 0))!.plus
  const [from, to] = [placed(plus, 0)[0], placed(plus, 1)[0]]
  return { iris: (to - from) / iris.w, white: 1 + (white[2]! - white[0]!) / (x1 - x0), left: from - x0 - white[0]!, right: x1 + white[2]! - to }
}

test('a far iris narrows with its white, which is seen on both sides of it as drawn', () => {
  const eye = farEye(0.5, 0.6)
  assert.ok(Math.abs(eye.iris - eye.white) < 0.01, `${eye.iris} to a white of ${eye.white}`)
  const [left, right] = [iris.x - EYE_ANCHOR.R.x0, EYE_ANCHOR.R.x1 - iris.x - iris.w]
  assert.ok(Math.abs(eye.left - left * eye.white) < 0.2 && Math.abs(eye.right - right * eye.white) < 0.2, `${eye.left}, ${eye.right}`)
})

test('a far iris is no narrower than its own key has it, and never wider than drawn', () => {
  assert.ok(Math.abs(farEye(0.7, 0.6).iris - 0.7) < 0.01)
  assert.ok(Math.abs(farEye(1.2, 0.9).iris - 1) < 0.01)
})

test('a far iris is never drawn to nothing, however thin its keys have it', () => {
  const { iris } = farEye(0.01, 0.01)
  assert.ok(Math.abs(iris - 0.05) < 1e-4, `${iris} of its width`)
})

test('a highlight goes with its iris and is never squeezed', () => {
  const highlight = { ...iris, name: 'irides-highlight-R', x: iris.x + 6, y: iris.y + 6, w: 8, h: 8 }
  const at = Float32Array.of(highlight.x, highlight.y, highlight.x + 8, highlight.y + 8)
  for (const offsets of [bindOwnIris(KEYS, highlight, iris, EYE_ANCHOR.R, at)!.plus, bindOwnIris(KEYS, highlight, iris, EYE_ANCHOR.R, at)!.minus]) {
    assert.ok(Math.abs(offsets[0]! - offsets[2]!) < 1e-6 && Math.abs(offsets[1]! - offsets[3]!) < 1e-6)
  }
})

test('the closed line lies with the lash it is changed for, on either side', () => {
  const own = ownFace()
  const eye = own.eyes!.R!
  const lash = ownLayers().find(layer => layer.name === 'eyelash-R')!
  const smile = ownLayers().find(layer => layer.name === 'eye-smile-R')!
  // The same places on both lines, on the line.
  const at = (curve: { x0: number, x1: number, y: number[] }) => new Float32Array([8, 16, 28].flatMap(i => [curve.x0 + (curve.x1 - curve.x0) * i / 32, curve.y[i]!]))
  const part = (name: 'lash' | 'smile'): OwnFacePart => ({ eye: 'R', part: name })
  const open = bindOwnPart(KEYS, lash, at(eye.open), part('lash'), own)!
  const shutting = bindOwnShutting(KEYS, lash, at(eye.open), part('lash'), own)!
  const line = bindOwnPart(KEYS, smile, at(eye.smileLine), part('smile'), own)!
  for (let i = 0; i < 6; i++) {
    assert.ok(Math.abs(open.plus[i]! + shutting.plus[i]! - line.plus[i]!) < 1e-3, 'the far one, shut')
    assert.equal(shutting.minus[i], 0)
    assert.ok(Math.abs(open.minus[i]! - line.minus[i]!) < 1e-3, 'the near one')
  }
})

test('a far shut line is one arc, however its open eye folds round the ball', () => {
  // The outer half of the eye is squeezed to a fifth and dragged down.
  const box: [number, number, number, number] = [-250, -150, 250, 250]
  const lattice = () => {
    const back: number[] = []
    for (let j = 0; j < 41; j++) {
      for (let i = 0; i < 41; i++) {
        const x = box[0] + 500 * i / 40
        const past = Math.max(0, x - 80)
        back.push(past * 4, -past * 1.5)
      }
    }
    return { box, grid: 41, back }
  }
  const keys = { 'eye:R': { plus: lattice(), minus: lattice() } }
  const own = ownFace()
  const { smileLine } = own.eyes!.R!
  const smile = ownLayers().find(layer => layer.name === 'eye-smile-R')!
  const rest = new Float32Array([0, 8, 16, 24, 32].flatMap(i => [smileLine.x0 + (smileLine.x1 - smileLine.x0) * i / 32, smileLine.y[i]!]))
  const { plus } = bindOwnPart(keys, smile, rest, { eye: 'R', part: 'smile' }, own)!
  const x = [0, 1, 2, 3, 4].map(i => rest[i * 2]! + plus[i * 2]!)
  const y = [0, 1, 2, 3, 4].map(i => plus[i * 2 + 1]!)
  for (let i = 1; i < 4; i++) {
    assert.ok(Math.abs(x[i + 1]! - 2 * x[i]! + x[i - 1]!) < 0.01, 'evenly narrowed')
    assert.ok(Math.abs(y[i + 1]! - 2 * y[i]! + y[i - 1]!) < 0.01, 'its own bend kept')
  }
})

test('a far shut line is as wide to its turned eye as it is drawn, and reaches past the inner corner', () => {
  // The eye goes narrower toward its outer end, as one does going round the head: its outer half to a third.
  const box: [number, number, number, number] = [-250, -150, 250, 250]
  const back: number[] = []
  for (let j = 0; j < 41; j++) {
    for (let i = 0; i < 41; i++) back.push(Math.max(0, box[0] + 500 * i / 40 - 80) * 2, 0)
  }
  const keys = { 'eye:R': { plus: { box, grid: 41, back }, minus: { box, grid: 41, back } } }
  const own = ownFace()
  const { smileLine, shutLine, lower } = own.eyes!.R!
  const smile = ownLayers().find(layer => layer.name === 'eye-smile-R')!
  const white = bindTurnKeyform(keys, { group: 'head', role: 'eyewhite', side: 'R' }, Float32Array.of(lower.x0, lower.y[0]!, lower.x1, lower.y.at(-1)!))!.plus
  const narrowed = 1 + (white[2]! - white[0]!) / (lower.x1 - lower.x0)
  assert.ok(narrowed < 0.8)
  const { plus } = bindOwnPart(keys, smile, Float32Array.of(smileLine.x0, smileLine.y[0]!, smileLine.x1, smileLine.y.at(-1)!), { eye: 'R', part: 'smile' }, own)!
  const drawn = (smileLine.x1 - smileLine.x0 + shutLine.x1 - shutLine.x0) / 2
  assert.ok(Math.abs(plus[2]! - plus[0]! - (narrowed - 1) * drawn) < 0.01, 'as wide to the eye')
  const past = lower.x0 - (smileLine.x0 + shutLine.x0) / 2
  assert.ok(Math.abs(plus[0]! - white[0]! - (1 - narrowed) * past) < 0.01, 'as far past the corner')
})

test('a turned mouth narrows by one share at every size it speaks at', () => {
  const own = ownFace()
  const layer = ownLayers().find(l => l.name === 'mouth-own-line')!
  const { x0, x1 } = own.mouth!.ah
  const key = bindOwnPart(KEYS, layer, Float32Array.of(x0, 100, x1, 100), { mouth: 'line' }, own)!.plus
  const drawn = (x1 + key[2]! - x0 - key[0]!) / (x1 - x0)
  const stretch = { x: 0, y: 0 }
  ownMouthStretch(bindOwnMouthStretch(KEYS, layer, Float32Array.of(x0, 100, x1, 100), { mouth: 'line' }, own)!, 1, 0, stretch)
  // Lips drawn in to 40 px: each end by its key at rest, and the stretch over what it has moved since.
  const [left, right] = [x0 + 10, x0 + 50]
  const at = (from: number, offset: number, x: number) => x + offset + (x - from) * stretch.x
  const spoken = (at(x1, key[2]!, right) - at(x0, key[0]!, left)) / (right - left)
  assert.ok(drawn < 0.95 && Math.abs(spoken - drawn) < 1e-3, `${spoken} and ${drawn}`)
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
