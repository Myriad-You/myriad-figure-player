import type { Anime25DPose } from './pose'
import type { PoseFigure } from './poseFrame'
import assert from 'node:assert/strict'
import test from 'node:test'
import { IDENTITY_DRIVER } from './driver'
import { POSE_VERSION } from './pose'
import { poseFits, poseFrame } from './poseFrame'

/** A figure with nothing to draw but its frame, and a pose of it. */
const figure = { layers: [], collarClip: null, mouth: null, armVariants: { modelledArms: () => [] } } as unknown as PoseFigure
function pose(version: number): Anime25DPose {
  return ({
  version,
  figure: '0-key',
  time: 0,
  driver: IDENTITY_DRIVER,
  frame: { viewWidth: 1, viewHeight: 1, bodyPivotX: 0, bodyPivotY: 0, bodyRotationCosine: 1, bodyRotationSine: 0, bodyBendHeight: 0, time: 0, eyeCry: 0 },
  order: new Uint16Array(),
  layers: [],
  collar: null,
  mouth: null,
  sticker: null,
  arms: [],
}) as unknown as Anime25DPose
}

test('a pose held as version 1 or as the current version fits its figure; any other version does not', () => {
  assert.equal(poseFits(figure, '0-key', pose(POSE_VERSION)), true)
  assert.equal(poseFits(figure, '0-key', pose(1)), true)
  for (const version of [0, 3]) assert.equal(poseFits(figure, '0-key', pose(version)), false)
  assert.equal(poseFits(figure, 'other', pose(POSE_VERSION)), false)
})

test('a pose drawn while a glint shows on a piece is drawn without it, and its other followers are kept', () => {
  const layer = (name: string) => ({ source: { name }, layerTransform: new Float32Array(9), frameOpacity: 1 })
  const host = layer('earwear')
  const lining = layer('earwear-lining')
  const glint = layer('glint')
  Object.assign(host, { followers: [glint, lining] })
  const withLayers = { ...figure, layers: [host, lining] } as unknown as PoseFigure
  const own = { transform: new Float32Array(9), opacity: 1, multiply: null, behindFace: 0, vertices: null }
  const drawn = poseFrame(withLayers, { ...pose(POSE_VERSION), order: Uint16Array.of(0), layers: [own, own] })
  const followers = drawn.layers[0]!.followers!
  assert.equal(followers.length, 1)
  assert.equal(followers[0]!.source.name, 'earwear-lining')
  assert.notEqual(followers[0], lining)
})
