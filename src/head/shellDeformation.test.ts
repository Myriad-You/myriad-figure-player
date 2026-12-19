import type { Anime25DShellProfile } from '../package/types'
import type { HeadTurnFeature } from './headTurn'
import type { Anime25DShellMode, Anime25DShellRotation } from './shellDeformation'
import assert from 'node:assert/strict'
import test from 'node:test'
import { createHeadTurn, headSilhouetteFromFace, updateHeadTurn } from './headTurn'
import { deformAnime25DShellPoint, writeAnime25DShellRotation } from './shellDeformation'

const face = { x: 100, y: 200, w: 200, h: 240 }

function silhouette() {
  const width = 100
  const height = 120
  const pixels = new Uint8ClampedArray(width * height * 4)
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const nx = (x + 0.5 - width / 2) / (width / 2)
      const ny = (y + 0.5 - height / 3) / (y < height / 3 ? height / 3 : (height * 2) / 3)
      if (nx * nx + ny * ny <= 1) pixels[(y * width + x) * 4 + 3] = 255
    }
  }
  return headSilhouetteFromFace(face, { pixels, width, height })!
}

/** A shell whose face profile counts each time its curve is read: how often the face's depth is worked out. */
function countedProfile(): { profile: Anime25DShellProfile; read: () => number } {
  let reads = 0
  const points = [0.06, 0.42, 0.62, 0.78, 0.97].map((v, i) => ({ v, z: 0.05 + 0.1 * (i % 3) }))
  const faceProfile = {
    enabled: true,
    startY: 200,
    endY: 440,
    get points() {
      reads += 1
      return points
    },
  }
  const profile: Anime25DShellProfile = {
    version: 1,
    source: 'authored',
    enabled: true,
    blend: 0.5,
    head: { centerX: 200, centerY: 300, radiusX: 100, radiusY: 130, radiusZ: 90 },
    faceProfile,
    hair: {
      centerX: 200,
      centerY: 290,
      radiusX: 115,
      radiusY: 140,
      radiusZ: 100,
      frontGap: 0.08,
      frontBulge: 1,
      backDepth: 0.9,
      crownRound: 0.4,
      hairlinePin: { enabled: false, mode: 'rectangle', centerX: 0, centerY: 0, halfWidth: 0, halfHeight: 0, feather: 0 },
    },
    torso: { enabled: false, blend: 0, centerX: 200, radiusX: 100, radiusZ: 80 },
  }
  return { profile, read: () => reads }
}

function rotation(headYaw: number, headPitch: number): Anime25DShellRotation {
  const made = { active: false, yawCosine: 1, yawSine: 0, pitchCosine: 1, pitchSine: 0 }
  writeAnime25DShellRotation(headYaw, headPitch, made)
  return made
}

const eye: HeadTurnFeature = { centerX: 160, centerY: 290, halfWidth: 30, halfHeight: 14, kind: 'eye' }
const MODES: Anime25DShellMode[] = ['head', 'front-hair', 'back-hair']
const POINTS = [[150, 260], [200, 300], [255, 371.5], [120.25, 410], [200, 180]] as const

test('a head held still on its outline moves no point, and the face\'s depth is not worked out for it', () => {
  const turn = createHeadTurn(silhouette())
  // The head itself turns and nods; `still` is the same head for a part whose turn and nod are both keyed.
  updateHeadTurn(turn, 0.7, -0.4)
  const still = turn.still!
  assert.equal(still.active, false)
  assert.ok(still.silhouette)
  const { profile, read } = countedProfile()
  const turned = rotation(0.7, -0.4)
  for (const mode of MODES) {
    for (const feature of [null, eye]) {
      for (const onSide of [false, true]) {
        for (const [x, y] of POINTS) {
          const point = { x, y }
          deformAnime25DShellPoint(point, y, mode, profile, turned, 0.9, still, feature, onSide)
          assert.deepEqual(point, { x, y }, `${mode}${feature ? ' feature' : ''} at ${x}, ${y}`)
        }
      }
    }
  }
  assert.equal(read(), 0, 'the face profile was read for a move of none')
})

test('held still, a point other than a feature\'s has a zero added to it, as it always had', () => {
  const still = createHeadTurn(silhouette()).still!
  const { profile } = countedProfile()
  const plain = { x: -0, y: -0 }
  deformAnime25DShellPoint(plain, 0, 'head', profile, rotation(0.5, 0), 1, still, null)
  assert.ok(Object.is(plain.x, 0) && Object.is(plain.y, 0))
  // A feature's point is not touched at all.
  const feature = { x: -0, y: -0 }
  deformAnime25DShellPoint(feature, 0, 'head', profile, rotation(0.5, 0), 1, still, eye)
  assert.ok(Object.is(feature.x, -0) && Object.is(feature.y, -0))
  // Nor a hair's feature: only the head's parts are moved as features.
  const hair = { x: -0, y: -0 }
  deformAnime25DShellPoint(hair, 0, 'front-hair', profile, rotation(0.5, 0), 1, still, eye)
  assert.ok(Object.is(hair.x, 0) && Object.is(hair.y, 0))
})

test('the same head turning or nodding still moves its points, by the face\'s depth', () => {
  const turn = createHeadTurn(silhouette())
  updateHeadTurn(turn, 0.7, -0.4)
  const { profile, read } = countedProfile()
  const turned = rotation(0.7, -0.4)
  for (const [which, head] of [['turning', turn], ['nodding only', turn.nodOnly!]] as const) {
    assert.equal(head.active, true)
    for (const mode of MODES) {
      const point = { x: 150, y: 260 }
      deformAnime25DShellPoint(point, 260, mode, profile, turned, 0.9, head, null)
      assert.ok(point.x !== 150 || point.y !== 260, `${which}, ${mode}`)
    }
    const before = read()
    const point = { x: 150, y: 290 }
    deformAnime25DShellPoint(point, 290, 'head', profile, turned, 0.9, head, eye)
    assert.ok(point.x !== 150 || point.y !== 290, `${which}, a feature`)
    assert.ok(read() > before, 'a feature stands off the face by its depth')
  }
  // A head with no outline to turn on is the ellipsoid, as ever, whether or not anything says it is active.
  const plain = createHeadTurn(null)
  const point = { x: 150, y: 260 }
  deformAnime25DShellPoint(point, 260, 'head', profile, turned, 0.9, plain, null)
  assert.ok(point.x !== 150 || point.y !== 260)
  // And a head not rotated at all moves nothing by its shell.
  const rested = { x: 150, y: 260 }
  deformAnime25DShellPoint(rested, 260, 'head', profile, rotation(0, 0), 0.9, turn, null)
  assert.deepEqual(rested, { x: 150, y: 260 })
})
