import assert from 'node:assert/strict'
import test from 'node:test'
import { IDENTITY_DRIVER } from '../motion/driver'
import { Anime25DGestureCarry } from './gestureCarry'

const none = { L: null, R: null }

test('with no gesture ever raised the pose is left exactly as it was', () => {
  const carry = new Anime25DGestureCarry()
  const pose = { ...IDENTITY_DRIVER, headRoll: 0.1234, bodyLean: -0.25 }
  const before = { ...pose }
  for (let i = 0; i < 60; i += 1) {
    carry.release(pose)
    carry.step(pose, 1 / 30, none)
  }
  assert.deepEqual(pose, before)
})

test('a raised hand tips the head and leans the body toward its side, the left mirroring the right', () => {
  const right = { ...IDENTITY_DRIVER }
  const left = { ...IDENTITY_DRIVER }
  const r = new Anime25DGestureCarry()
  const l = new Anime25DGestureCarry()
  for (let i = 0; i < 60; i += 1) {
    r.release(right)
    r.step(right, 1 / 30, { L: null, R: 'wave' })
    l.release(left)
    l.step(left, 1 / 30, { L: 'wave', R: null })
  }
  assert.ok(right.headRoll > 0.05 && right.bodyLean > 0.03)
  assert.ok(Math.abs(left.headRoll + right.headRoll) < 1e-12)
  assert.ok(Math.abs(left.headPitch - right.headPitch) < 1e-12)
})

test('let go, the body settles back to exactly its own pose', () => {
  const carry = new Anime25DGestureCarry()
  const pose = { ...IDENTITY_DRIVER, headRoll: 0.2 }
  const before = { ...pose }
  for (let i = 0; i < 45; i += 1) {
    carry.release(pose)
    carry.step(pose, 1 / 30, { L: null, R: 'chin' })
  }
  assert.notDeepEqual(pose, before)
  for (let i = 0; i < 300; i += 1) {
    carry.release(pose)
    carry.step(pose, 1 / 30, none)
  }
  assert.deepEqual(pose, before)
})
