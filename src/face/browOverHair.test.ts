import assert from 'node:assert/strict'
import test from 'node:test'
import { IDENTITY_DRIVER } from '../motion/driver'
import { browOverHair } from './faceFrames'

test('brows show through the bangs only as they move, so the portrait at rest stays as drawn', () => {
  assert.equal(browOverHair(IDENTITY_DRIVER), 0)
  // A small speaking accent barely shows; a raised, lowered or knit brow does.
  assert.equal(browOverHair({ ...IDENTITY_DRIVER, browLift: 0.1 }), 0)
  const slight = browOverHair({ ...IDENTITY_DRIVER, browLift: 0.25 })
  const raised = browOverHair({ ...IDENTITY_DRIVER, browLift: 1 })
  assert.ok(slight > 0 && slight < raised)
  assert.equal(browOverHair({ ...IDENTITY_DRIVER, browLift: -1 }), raised)
  assert.equal(browOverHair({ ...IDENTITY_DRIVER, browTilt: -1 }), raised)
  assert.equal(browOverHair({ ...IDENTITY_DRIVER, browTiltR: 0.6 }), raised)
  // Never more than about half: the hair stays in front.
  assert.ok(raised > 0.4 && raised < 0.6)
  assert.equal(browOverHair({ ...IDENTITY_DRIVER, browLift: Number.NaN }), 0)
})
