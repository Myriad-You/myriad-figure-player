import type { Anime25DStickerFaceMotion } from '../face/stickerFaceMotion'
import assert from 'node:assert/strict'
import test from 'node:test'
import { IDENTITY_DRIVER } from '../motion/driver'
import {
  ANIME25D_DEFORMATION_EYE,
  ANIME25D_DEFORMATION_JAW,
  ANIME25D_DEFORMATION_MOUTH,
  ANIME25D_DEFORMATION_STICKER_FACE,
  ANIME25D_DEFORMATION_TIME,
  ANIME25D_DEFORMATION_TURN,
  captureAnime25DDeformationChanges,
  createAnime25DDeformationChangeState,
  createAnime25DLayerDeformationPlan,
  markAnime25DLayerGeometryUpdated,
  resolveAnime25DDeformationDependencies,
  shouldUpdateAnime25DLayerGeometry,
} from './deformationDependencies'

const ALL =
  ANIME25D_DEFORMATION_EYE |
  ANIME25D_DEFORMATION_MOUTH |
  ANIME25D_DEFORMATION_JAW |
  ANIME25D_DEFORMATION_STICKER_FACE |
  ANIME25D_DEFORMATION_TIME |
  ANIME25D_DEFORMATION_TURN

const MORPH = {
  centerX: 10,
  centerY: 20,
  width: 30,
  height: 12,
  openMix: 0,
  wide: 0,
  round: 0,
  narrow: 0,
  openCenterY: 20,
  openHeight: 12,
}

test('change capture reports only geometry inputs that actually moved', () => {
  const state = createAnime25DDeformationChangeState()
  assert.equal(
    captureAnime25DDeformationChanges(
      state,
      IDENTITY_DRIVER,
      MORPH,
      0,
      0,
      null,
    ),
    ALL,
  )
  assert.equal(
    captureAnime25DDeformationChanges(
      state,
      IDENTITY_DRIVER,
      MORPH,
      0,
      0,
      null,
    ),
    ANIME25D_DEFORMATION_TIME,
  )
  assert.equal(
    captureAnime25DDeformationChanges(
      state,
      { ...IDENTITY_DRIVER, gazeX: 0.25 },
      MORPH,
      0,
      0,
      null,
    ),
    ANIME25D_DEFORMATION_EYE | ANIME25D_DEFORMATION_TIME,
  )
  assert.equal(
    captureAnime25DDeformationChanges(
      state,
      { ...IDENTITY_DRIVER, gazeX: 0.25 },
      { ...MORPH, openMix: 0.4 },
      2,
      0.5,
      { sillyEyeScale: 0.7 } as Anime25DStickerFaceMotion,
    ),
    ANIME25D_DEFORMATION_MOUTH |
      ANIME25D_DEFORMATION_JAW |
      ANIME25D_DEFORMATION_STICKER_FACE |
      ANIME25D_DEFORMATION_TIME,
  )
})

test('a head turned or nodded is a change, of its turn alone', () => {
  const state = createAnime25DDeformationChangeState()
  const capture = (headTurn: { amount: number, nodAmount: number } | null) =>
    captureAnime25DDeformationChanges(state, IDENTITY_DRIVER, MORPH, 0, 0, null, undefined, headTurn)
  assert.equal(capture(null), ALL)
  assert.equal(capture({ amount: 0, nodAmount: 0 }), ANIME25D_DEFORMATION_TIME, 'no turn is as none')
  assert.equal(capture({ amount: 0.4, nodAmount: 0 }), ANIME25D_DEFORMATION_TURN | ANIME25D_DEFORMATION_TIME)
  assert.equal(capture({ amount: 0.4, nodAmount: 0 }), ANIME25D_DEFORMATION_TIME)
  assert.equal(capture({ amount: 0.4, nodAmount: -0.2 }), ANIME25D_DEFORMATION_TURN | ANIME25D_DEFORMATION_TIME)
  assert.equal(capture(null), ANIME25D_DEFORMATION_TURN | ANIME25D_DEFORMATION_TIME)
})

test('all a drawn eye takes hers by moves her eyes', () => {
  // eyeTakeover: a maniac face lets the silly eyes take hers only so far.
  for (const key of ['eyeDizzy', 'eyeCry', 'eyeSqueeze', 'silly', 'maniac'] as const) {
    const state = createAnime25DDeformationChangeState()
    captureAnime25DDeformationChanges(state, { ...IDENTITY_DRIVER, silly: 0.6 }, MORPH, 0, 0, null)
    const changes = captureAnime25DDeformationChanges(state, { ...IDENTITY_DRIVER, silly: 0.6, [key]: 0.8 }, MORPH, 0, 0, null)
    assert.ok(changes & ANIME25D_DEFORMATION_EYE, key)
  }
})

test('dependency plans classify static, eye, mouth, and timed geometry', () => {
  const base = {
    baseRole: 'decoration',
    fade: null,
    shaderGlobalTransform: true,
    localDynamic: true,
    eyeFeatureKind: null,
    expressionDeformationKind: null,
    mouthDeformationKind: null,
  } as const
  assert.equal(resolveAnime25DDeformationDependencies(base), 0)
  assert.equal(
    resolveAnime25DDeformationDependencies({
      ...base,
      eyeFeatureKind: 'eye-open-iris',
    }),
    ANIME25D_DEFORMATION_EYE,
  )
  assert.equal(
    resolveAnime25DDeformationDependencies({
      ...base,
      eyeFeatureKind: 'eye-open-iris',
      keyedGaze: true,
    }),
    ANIME25D_DEFORMATION_EYE | ANIME25D_DEFORMATION_TURN,
    'a keyed iris looks within its turned white',
  )
  assert.equal(
    resolveAnime25DDeformationDependencies({
      ...base,
      fade: 'mouthManiac',
      mouthDeformationKind: 'continuous',
    }),
    ANIME25D_DEFORMATION_MOUTH |
      ANIME25D_DEFORMATION_JAW |
      ANIME25D_DEFORMATION_STICKER_FACE,
  )
  assert.equal(
    resolveAnime25DDeformationDependencies({
      ...base,
      fade: 'mouthCry',
      mouthDeformationKind: 'cry',
    }),
    ANIME25D_DEFORMATION_MOUTH |
      ANIME25D_DEFORMATION_JAW |
      ANIME25D_DEFORMATION_TIME,
  )
  assert.equal(
    resolveAnime25DDeformationDependencies({
      ...base,
      expressionDeformationKind: 'lovestruck-heart',
    }),
    ANIME25D_DEFORMATION_EYE | ANIME25D_DEFORMATION_STICKER_FACE,
  )
  assert.equal(
    resolveAnime25DDeformationDependencies({ ...base, baseRole: 'face' }),
    ANIME25D_DEFORMATION_JAW,
  )
})

test('hidden layers retain changes until their next visible update', () => {
  const plan = createAnime25DLayerDeformationPlan(
    true,
    ANIME25D_DEFORMATION_EYE,
  )
  assert.equal(
    shouldUpdateAnime25DLayerGeometry(
      plan,
      ANIME25D_DEFORMATION_EYE,
      false,
    ),
    false,
  )
  assert.equal(
    shouldUpdateAnime25DLayerGeometry(plan, ANIME25D_DEFORMATION_TIME, true),
    true,
  )
  markAnime25DLayerGeometryUpdated(plan)
  assert.equal(
    shouldUpdateAnime25DLayerGeometry(plan, ANIME25D_DEFORMATION_TIME, true),
    false,
  )
  assert.equal(
    shouldUpdateAnime25DLayerGeometry(plan, ANIME25D_DEFORMATION_EYE, true),
    true,
  )
})

test('uncacheable layers continue to update every visible frame', () => {
  const plan = createAnime25DLayerDeformationPlan(false, 0)
  assert.equal(shouldUpdateAnime25DLayerGeometry(plan, 0, true), true)
  markAnime25DLayerGeometryUpdated(plan)
  assert.equal(shouldUpdateAnime25DLayerGeometry(plan, 0, true), true)
})
