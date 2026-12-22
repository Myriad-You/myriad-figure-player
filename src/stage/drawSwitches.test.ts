import type { Anime25DDrawSwitch } from '../package/drawing'
import assert from 'node:assert/strict'
import test from 'node:test'
import { DrawSwitches, switchedStack } from './drawSwitches'

const head = (headYaw: number, headPitch = 0) => ({ headYaw, headPitch })
const layer = (name: string, frameOpacity = 1) => ({ source: { name }, frameOpacity })
const told = (stack: readonly { source: { name: string }, frameOpacity: number }[]) => stack.map(it => it.frameOpacity === 1 ? it.source.name : `${it.source.name}*${Number(it.frameOpacity.toFixed(3))}`)
const BOW: Anime25DDrawSwitch = { layers: ['bow', 'tail'], axis: 'headYaw', past: 0.4, back: 0.3, under: 'hair', seconds: 0.1 }

test('a switch moves past its angle, back short of the other, and stays put between', () => {
  const switches = [BOW]
  const s = new DrawSwitches()
  const at = (yaw: number, dt = 1) => {
    s.step(switches, head(yaw), dt)
    return s.now()![0]
  }
  assert.equal(at(0.35), 0, 'first seen between the two, in its own place')
  assert.equal(at(0.4), 1)
  assert.equal(at(0.31), 1)
  assert.equal(at(0.399), 1)
  assert.equal(at(0.3), 0)
  assert.equal(at(0.39), 0)
  // A head swaying about either angle by less than the margin moves it once at most.
  let changes = 0
  let last = at(0.39)
  for (let i = 0; i < 200; i++) {
    const now = at(0.4 + 0.045 * Math.sin(i / 3))
    if (now !== last) changes++
    last = now
  }
  assert.equal(changes, 1)
})

test('a switch turned the other way is past its angle on the other side', () => {
  const switches = [{ ...BOW, past: -0.4, back: -0.3 }]
  const s = new DrawSwitches()
  const at = (yaw: number) => {
    s.step(switches, head(yaw), 1)
    return s.now()![0]
  }
  assert.deepEqual([at(0.9), at(-0.35), at(-0.4), at(-0.35), at(-0.3)], [0, 0, 1, 1, 0])
})

test('a move takes its seconds and turns round where it is; the first pose and another package are there at once', () => {
  const switches = [BOW]
  const s = new DrawSwitches()
  s.step(switches, head(1), 1 / 60)
  assert.deepEqual(s.now(), [1])
  s.step(switches, head(0), 0.05)
  assert.ok(Math.abs(s.now()![0]! - 0.5) < 1e-9)
  s.step(switches, head(1), 0.025)
  assert.ok(Math.abs(s.now()![0]! - 0.75) < 1e-9)
  s.step([{ ...BOW }], head(0), 1 / 60)
  assert.deepEqual(s.now(), [0])
  s.step(switches, head(0), 0)
  s.step(switches, head(1), Infinity)
  assert.deepEqual(s.now(), [1], 'before anything is drawn, at once')
  s.step(undefined, head(0), 1 / 60)
  assert.equal(s.now(), undefined)
  const abrupt = [{ ...BOW, seconds: 0 }]
  s.step(abrupt, head(0), 0)
  s.step(abrupt, head(1), 0)
  assert.deepEqual(s.now(), [1])
})

test('the stack: untouched at rest, the moved layers under the lowest or over the uppermost of their place', () => {
  const layers = ['back', 'hair', 'face', 'hair', 'bow', 'top', 'tail'].map(name => layer(name))
  assert.equal(switchedStack(layers, [BOW], [0]), layers)
  assert.equal(switchedStack(layers, undefined, undefined), layers)
  const moved = switchedStack(layers, [BOW], [1])
  assert.deepEqual(told(moved), ['back', 'bow', 'tail', 'hair', 'face', 'hair', 'top'])
  assert.equal(moved[1], layers[4], 'the layer itself, drawn once')
  assert.deepEqual(told(switchedStack(layers, [{ ...BOW, layers: ['back'], under: undefined, over: 'hair' }], [1])), ['hair', 'face', 'hair', 'back', 'bow', 'top', 'tail'])
  assert.deepEqual(told(switchedStack(layers, [{ ...BOW, under: 'gone' }], [1])), told(layers), 'no such layer drawn')
})

test('part way, one of the two places is always whole, and both run without a jump', () => {
  const layers = [layer('hair'), layer('bow', 0.8)]
  const at = (share: number) => {
    const stack = switchedStack(layers, [BOW], [share])
    const back = stack.findIndex(it => it.source.name === 'bow') < stack.findIndex(it => it.source.name === 'hair') ? stack[0]!.frameOpacity : 0
    const front = stack.at(-1)!.source.name === 'bow' ? stack.at(-1)!.frameOpacity : 0
    return [back, front] as const
  }
  let [back, front] = at(0)
  assert.deepEqual([back, front], [0, 0.8])
  for (let share = 0.01; share < 1.005; share += 0.01) {
    const [b, f] = at(Math.min(1, share))
    assert.ok(Math.max(b, f) > 0.8 - 1e-9, `whole somewhere at ${share}`)
    assert.ok(Math.abs(b - back) < 0.017 && Math.abs(f - front) < 0.017, `no jump at ${share}`)
    ;[back, front] = [b, f]
  }
  assert.deepEqual([back, front], [0.8, 0])
  assert.equal(layers[1]!.frameOpacity, 0.8, 'the live layer is not touched')
})

test('what follows a layer, and a piece cut out of it, go with it', () => {
  const glint = layer('glint')
  const bow = { ...layer('bow'), followers: [glint] }
  const charm = { ...layer('part:0:charm'), packageName: 'bow' }
  const layers = [layer('hair'), bow, charm]
  assert.deepEqual(told(switchedStack(layers, [BOW], [1])), ['bow', 'part:0:charm', 'hair'])
  const half = switchedStack(layers, [BOW], [0.75]) as (typeof bow)[]
  assert.deepEqual(told(half), ['bow', 'part:0:charm', 'hair', 'bow*0.5', 'part:0:charm*0.5'])
  assert.deepEqual(half.filter(it => it.source.name === 'bow').map(it => it.followers[0]!.frameOpacity), [1, 0.5])
})

test('what is drawn again over a raised arm keeps to where the switches have its layers', () => {
  const layers = ['back', 'top', 'hair', 'bow'].map(name => layer(name))
  const [back, , hair, bow] = layers as [typeof layers[0], typeof layers[0], typeof layers[0], typeof layers[0]]
  const over = [hair, bow]
  assert.equal(switchedStack(layers, [BOW], [0], over), over)
  assert.deepEqual(told(switchedStack(layers, [BOW], [1], over)), ['bow', 'hair'])
  assert.deepEqual(told(switchedStack(layers, [{ ...BOW, under: 'back' }], [1], over)), ['hair'], 'gone behind the arm')
  assert.deepEqual(told(switchedStack(layers, [{ ...BOW, layers: ['back'], under: undefined, over: 'hair' }], [1], over)), ['hair', 'back', 'bow'], 'come in front of it')
  const cloth = [layer('cloth')]
  assert.equal(switchedStack(layers, [BOW], [1], cloth), cloth, 'a drawing of the arm\'s own')
  assert.equal(back.frameOpacity, 1)
})
