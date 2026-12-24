import type { V3 } from './arm3dMath'
import type { Arm3DPose } from './arm3dMotion'
import assert from 'node:assert/strict'
import test from 'node:test'
import { arm3DInPicture, arm3DTouched } from './arm3dTouch'

// An upper arm straight down, a forearm straight up beside it, an open hand above it (its palm 40 long).
const hand: V3[] = [[100, 100, 0], [90, 90, 0], [80, 80, 0], [74, 72, 0], [68, 64, 0], ...[88, 100, 108, 116].flatMap((x): V3[] => [[x, 60, 0], [x, 45, 0], [x, 32, 0], [x, 20, 0]])]
const pose: Arm3DPose = { s: [40, 100, 0], e: [40, 220, 0], w: [100, 100, 0], hand }
const shape = { radius: [20, 20, 20, 12], cuff: 0.8 }
const at = (x: number, y: number) => arm3DTouched(shape, pose, x, y)

test('a raised arm is touched along its bones, as thick as it is there', () => {
  assert.equal(at(40, 130), 'upper')
  assert.equal(at(22, 130), 'upper')
  assert.equal(at(18, 130), null)
  // Halfway along the forearm, and beside it by more than its sleeve.
  assert.equal(at(70, 160), 'fore')
  assert.equal(at(100, 175), null)
  // The elbow is both's: the forearm's, drawn in front.
  assert.equal(at(40, 215), 'fore')
})

test('a forearm whose sleeve lies off its bone is touched where the sleeve is, less as it hangs', () => {
  // The forearm goes up to the right: its positive side is down and to the right of it.
  const off = (x: number, y: number, rest?: number) => arm3DTouched({ ...shape, foreShift: [0, 30] }, pose, x, y, rest)
  assert.equal(at(100, 150), null)
  assert.equal(off(100, 150), 'fore')
  assert.equal(at(64, 150), 'fore')
  assert.equal(off(64, 150), null)
  assert.equal(off(100, 150, 1), null)
  assert.equal(off(64, 150, 1), 'fore')
})

test('a raised hand is touched on its palm and its fingers, not between them', () => {
  assert.equal(at(100, 80), 'fore')
  assert.equal(at(88, 25), 'fore')
  assert.equal(at(94, 25), null)
  assert.equal(at(100, 10), null)
  assert.equal(at(70, 66), 'fore')
})

test('an arm cut by the picture\'s edge is not touched past it', () => {
  const foot = [[0, 200], [100, 220]] as const
  const inside = (x: number, y: number) => arm3DInPicture(foot, [10, Infinity], x, y)
  assert.equal(inside(50, 209), true)
  assert.equal(inside(50, 211), false)
  assert.equal(inside(9, 100), false)
  assert.equal(inside(300, 219), true)
  assert.equal(inside(300, 221), false)
  assert.equal(arm3DInPicture([], [-Infinity, Infinity], 50, 9999), true)
  assert.equal(arm3DInPicture([[20, 200], [100, 220]], [-Infinity, Infinity], 5, 201), false)
})
