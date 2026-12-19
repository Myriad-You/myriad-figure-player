import type { Anime25DEyeAnchor } from '../package/types'
import type { Anime25DEyeFeatureExpression, Anime25DEyeFeatureInput } from './layerDeformation'
import assert from 'node:assert/strict'
import test from 'node:test'
import { IDENTITY_DRIVER } from '../motion/driver'
import { eyeTakeover, eyeTakeoverOpenLimit, eyeTakeoverShown } from './eyeTakeover'
import { deformAnime25DEyeFeaturePoint } from './layerDeformation'

const EYE: Anime25DEyeAnchor = {
  x0: 100,
  x1: 200,
  y0: 100,
  y1: 180,
  icx: 150,
  icy: 140,
  closeY: 150,
} as Anime25DEyeAnchor

function lid(expression: Partial<Anime25DEyeFeatureExpression>): Anime25DEyeFeatureInput {
  return {
    kind: 'eye-open-lid',
    side: 'L',
    eye: EYE,
    centerX: 150,
    centerY: 140,
    faceScale: 1,
    expression: { ...IDENTITY_DRIVER, ...expression },
  }
}

/** Where the drawn lower lid (the bottom of the white's ellipse) goes at `x`. */
function lowerLidAt(x: number, expression: Partial<Anime25DEyeFeatureExpression>): number {
  const half = (EYE.x1 - EYE.x0) / 2
  const side = (x - (EYE.x0 + EYE.x1) / 2) / half
  const middle = EYE.y0 + (EYE.y1 - EYE.y0) * 0.45
  const point = { x, y: middle + (EYE.y1 - middle) * Math.sqrt(1 - side * side) }
  deformAnime25DEyeFeaturePoint(point, lid(expression))
  return point.y
}

test('a smile bows the lower lid up into a crescent, highest in the middle', () => {
  const smiling = { eyeSmile: 1 }
  const middle = lowerLidAt(150, smiling)
  const off = lowerLidAt(175, smiling)
  const far = lowerLidAt(190, smiling)
  // Screen y grows downward: the middle sits highest, the lid falls toward the corners.
  assert.ok(middle < off, `${middle} < ${off}`)
  assert.ok(off < far, `${off} < ${far}`)
  assert.ok(middle < lowerLidAt(150, {}) - 20)
  // A partial smile goes part of the way, and none leaves the lid as drawn.
  const partial = lowerLidAt(150, { eyeSmile: 0.3 })
  assert.ok(partial > middle && partial < lowerLidAt(150, {}))
  assert.equal(lowerLidAt(150, { eyeSmile: 0 }), lowerLidAt(150, {}))
})

test('the lid stays in order from the middle line down: nothing folds over', () => {
  for (const x of [110, 130, 150, 170, 190]) {
    let previous = -Infinity
    for (let y = 136; y <= 200; y += 4) {
      const point = { x, y }
      deformAnime25DEyeFeaturePoint(point, lid({ eyeSmile: 1 }))
      assert.ok(point.y >= previous, `x ${x} y ${y}`)
      previous = point.y
    }
  }
})

test('a drawn eye shuts hers before it shows, and lets it open again after', () => {
  assert.equal(eyeTakeover({}), 0)
  assert.equal(eyeTakeover({ eyeDizzy: 0.2, eyeCry: 0.6, eyeSqueeze: 0.1, silly: 0.3 }), 0.6)
  assert.equal(eyeTakeoverOpenLimit(0), 1)
  assert.equal(eyeTakeoverOpenLimit(0.4), 0)
  assert.equal(eyeTakeoverShown(0.4), 0)
  assert.equal(eyeTakeoverShown(1), 1)
  // Silly eyes give way to a maniac face, which keeps her own: she is not left shut.
  assert.equal(eyeTakeover({ silly: 1, maniac: 1 }), 0)
  assert.equal(eyeTakeoverOpenLimit(eyeTakeover({ silly: 1, maniac: 1 })), 1)
  // Her lid follows the drawn eye's coming in: a shut eye deforms to its closing line.
  const open = { x: 150, y: 110 }
  deformAnime25DEyeFeaturePoint(open, lid({}))
  const shut = { x: 150, y: 110 }
  deformAnime25DEyeFeaturePoint(shut, lid({ eyeSqueeze: 0.5 }))
  assert.ok(shut.y > open.y + 20)
})
