import type { Anime25DPose } from './pose'
import type { PoseFigure } from './poseFrame'
import assert from 'node:assert/strict'
import test from 'node:test'
import { IDENTITY_DRIVER } from '../motion/driver'
import { POSE_VERSION } from './pose'
import { capturePose, onGpu, poseFits, poseFrame } from './poseFrame'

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

test('the brows show as the pose says, and as the figure\'s own do for a pose that does not', () => {
  const layer = (role: string) => ({ source: { name: role, role }, layerTransform: new Float32Array(9), frameOpacity: 1, ...(role === 'eyebrow' ? { overHair: 0.3 } : {}) })
  const withBrows = { ...figure, layers: [layer('eyebrow'), layer('front-hair')] } as unknown as PoseFigure
  const own = { transform: new Float32Array(9), opacity: 1, multiply: null, behindFace: 0, vertices: null }
  const shown = (browOverHair?: number) => {
    const asked = { ...pose(POSE_VERSION), order: Uint16Array.of(0, 1), layers: [own, own], ...(browOverHair === undefined ? {} : { browOverHair }) }
    return poseFrame(withBrows, asked).layers.map(it => it.overHair)
  }
  assert.deepEqual(shown(0.1), [0.1, undefined])
  assert.deepEqual(shown(0), [0, undefined])
  assert.deepEqual(shown(), [0.3, undefined])
  for (const said of [Number.NaN, null, 'x']) assert.equal(poseFits(figure, '0-key', { ...pose(POSE_VERSION), browOverHair: said } as unknown as Anime25DPose), false)
  assert.equal(poseFits(figure, '0-key', { ...pose(POSE_VERSION), browOverHair: 0.1 }), true)
})

test('a hanging piece is taken as it was last uploaded, whatever its vertices say since', () => {
  const layer = (over: object) => ({ source: { name: 'x', role: 'neckwear' }, vertexBuffer: {}, layerTransform: new Float32Array(9), frameOpacity: 1, rest: Float32Array.of(0, 0), deformed: Float32Array.of(1, 1), ...over })
  const layers = [layer({}), layer({ hangBend: Float32Array.of(1), uploaded: Float32Array.of(0.5, 0.5) }), layer({ hangBend: Float32Array.of(1) })]
  const hanging = { ...figure, layers } as unknown as PoseFigure
  const taken = capturePose(hanging, { layers, arms: [], renderFrame: {}, sticker: null } as never, { key: '3-key', time: 0, driver: IDENTITY_DRIVER, mouth: null })
  assert.deepEqual(taken.layers.map(it => it.vertices![0]), [1, 0.5, 0])
  taken.layers[1]!.vertices![0] = 9
  assert.equal(onGpu(hanging.layers[1]!)[0], 0.5)
  assert.equal(taken.browOverHair, 0)
})

test('how the brows show and how far an arm has to go are taken as they are drawn, and an arm drawn as it says', () => {
  const brow = { source: { name: 'brow', role: 'eyebrow' }, vertexBuffer: null, layerTransform: new Float32Array(9), frameOpacity: 1, overHair: 0.25 }
  const wave = { gesture: 'wave', layer: {}, own: { radius: [1] }, bound: { shape: { cuff: 1, radius: [1], restEnd: 1, hand: [] } } }
  const arm = { gestures: [wave], cloths: [], carried: { upper: [], lower: [] }, front: [] }
  const canvas = { width: 10, height: 10 }
  const raised = { ...figure, layers: [brow], armVariants: { modelledArms: () => [{ side: 'L', arm, canvas }] } } as unknown as PoseFigure
  const frame = { pose: { s: [0, 0, 0], e: [0, 0, 0], w: [0, 0, 0], hand: [] }, presence: 1, handRest: 0, hanging: 0, restNear: 0, unlined: 0, foot: [], sides: [0, 0] }
  const taken = (over: object) => capturePose(raised, {
    layers: [brow], renderFrame: pose(POSE_VERSION).frame, sticker: null, arms: [{ side: 'L', now: { bound: wave.bound, frame: { ...frame, ...over } }, leaving: null, cloths: [] }],
  } as never, { key: '1-key', time: 0, driver: IDENTITY_DRIVER, mouth: null })
  const [going, there] = [taken({ switching: 0.6 }), taken({})]
  assert.equal(going.browOverHair, 0.25)
  assert.deepEqual([going, there].map(it => it.arms[0]!.now!.switching), [0.6, 0])
  const drawn = (it: Anime25DPose) => poseFrame(raised, it).arms[0]!.now!.frame.switching
  assert.deepEqual([drawn(going), drawn(there)], [0.6, undefined])
  assert.equal(poseFits(raised, '1-key', going), true)
  // What the arm wears goes with it as the pose has it, however she stands now.
  const band = { ...brow, source: { name: 'band', role: 'objects' }, follows: false }
  const banded = { ...raised, layers: [band], armVariants: { modelledArms: () => [{ side: 'L', arm: { ...arm, carried: { upper: [], lower: [band] } }, canvas }] } } as unknown as PoseFigure
  const [up, down] = [there, { ...there, arms: [{ ...there.arms[0]!, now: null }] }].map(it => poseFrame(banded, it))
  assert.deepEqual([up, down].map(it => it.layers[0]!.follows), [true, false])
  assert.equal(up.arms[0]!.carried.lower[0], up.layers[0])
  assert.equal(band.follows, false)
  const said = (switching: unknown) => ({ ...going, arms: [{ ...going.arms[0]!, now: { ...going.arms[0]!.now!, switching } }] }) as unknown as Anime25DPose
  // (Not said in a pose written before it was.)
  assert.deepEqual([poseFits(raised, '1-key', said(undefined)), drawn(said(undefined))], [true, undefined])
  for (const other of [Number.NaN, null, 'x']) assert.equal(poseFits(raised, '1-key', said(other)), false)
})

test('a sleeve off its bone is taken and drawn so, and a pose that does not say has it on its bone', () => {
  const shape = { cuff: 1, radius: [4, 3, 2, 1], foreShift: [0, -5], restEnd: 1, hand: [] }
  const wave = { gesture: 'wave', layer: {}, own: { radius: shape.radius }, bound: { shape } }
  const arm = { gestures: [wave], cloths: [], carried: { upper: [], lower: [] }, front: [] }
  const raised = { ...figure, armVariants: { modelledArms: () => [{ side: 'L', arm, canvas: { width: 10, height: 10 } }] } } as unknown as PoseFigure
  const frame = { pose: { s: [0, 0, 0], e: [0, 0, 0], w: [0, 0, 0], hand: [] }, presence: 1, handRest: 0, hanging: 0, restNear: 0, unlined: 0, foot: [], sides: [0, 0] }
  const taken = capturePose(raised, { layers: [], renderFrame: pose(POSE_VERSION).frame, sticker: null, arms: [{ side: 'L', now: { bound: wave.bound, frame }, leaving: null, cloths: [] }] } as never, { key: '0-key', time: 0, driver: IDENTITY_DRIVER, mouth: null })
  const said = (foreShift: unknown) => ({ ...taken, arms: [{ ...taken.arms[0]!, now: { ...taken.arms[0]!.now!, foreShift } }] }) as unknown as Anime25DPose
  const drawn = (it: Anime25DPose) => poseFrame(raised, it).arms[0]!.now!.bound.shape.foreShift
  assert.deepEqual(taken.arms[0]!.now!.foreShift, [0, -5])
  // As it was taken, whatever the live arm wears since.
  shape.foreShift = [0, 9]
  assert.deepEqual([poseFits(raised, '0-key', taken), drawn(taken)], [true, [0, -5]])
  assert.deepEqual([poseFits(raised, '0-key', said(undefined)), drawn(said(undefined))], [true, undefined])
  for (const other of [null, [0], [0, Number.NaN], [0, 1, 2], 'x']) assert.equal(poseFits(raised, '0-key', said(other)), false)
  // Nor by one width for the whole forearm: there is no way along it to go by.
  wave.own.radius = [4, 3]
  const one = said([0])
  assert.equal(poseFits(raised, '0-key', { ...one, arms: [{ ...one.arms[0]!, now: { ...one.arms[0]!.now!, radius: [4, 3] } }] } as unknown as Anime25DPose), false)
})

test('a pose keeps how far the figure\'s switches had moved, and none for a figure without', () => {
  const drawing = { version: 1 as const, switches: [{ layers: ['bow'], axis: 'headYaw' as const, past: 0.4, back: 0.3, under: 'hair' }] }
  const layer = (name: string) => ({ source: { name, role: name }, layerTransform: new Float32Array(9), frameOpacity: 1, deformed: null, rest: null, vertexBuffer: null })
  const layers = [layer('hair'), layer('bow')]
  const withSwitch = { ...figure, layers, drawing } as unknown as PoseFigure
  const { frame } = pose(POSE_VERSION)
  const take = (switched?: number[]) => capturePose(withSwitch, { layers, collarClip: null, renderFrame: frame, arms: [], sticker: null, drawing, switched } as never, { key: '0-key', time: 0, driver: IDENTITY_DRIVER, mouth: null })
  const taken = take([0.25])
  assert.deepEqual([...taken.order], [0, 1], 'the order before the move')
  assert.deepEqual(taken.switched, [0.25])
  assert.equal(poseFits(withSwitch, '0-key', taken), true)
  const drawn = poseFrame(withSwitch, taken)
  assert.equal(drawn.drawing, drawing)
  assert.deepEqual(drawn.switched, [0.25])
  assert.equal('switched' in take(), false)
  assert.equal(poseFits(withSwitch, '0-key', take()), true, 'a pose that does not say moves none')
  assert.equal(poseFits(withSwitch, '0-key', { ...taken, switched: [0.25, 1] }), false)
  assert.equal(poseFits(withSwitch, '0-key', { ...taken, switched: [Number.NaN] }), false)
})
