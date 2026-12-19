import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { HairChain } from '../hair/hairChain'
import type { Anime25DBodyDriving } from '../motion/driving'
import type { Anime25DMotionEnvelopeProfile } from '../motion/motionEnvelope'
import type { Anime25DPlayback } from '../package/types'
import type { Anime25DRenderFrame } from '../render/renderer'
import assert from 'node:assert/strict'
import test from 'node:test'
import { EarwearPhysics } from '../clothes/earwearPhysics'
import { createHairChain } from '../hair/hairChain'
import { IDENTITY_DRIVER } from '../motion/driver'
import { Anime25DBodyFrames } from './bodyFrames'

// A package taken in place of another (`bind`): what goes on moving does so from where the new one's shoulders, chest
// and chin are and at its size, whatever the last one's were.

const OPEN = { startsAt: 1, limit: 1 }
const ENVELOPE: Anime25DMotionEnvelopeProfile = { highCollar: false, armMotion: true, pitch: OPEN, torso: OPEN, rigidArm: OPEN, headTurn: OPEN, headTilt: OPEN }
const DRIVING: Anime25DBodyDriving = { directedBodyWeight: () => 0, jawBoost: 0, stickerFaceMotion: null, stickerFaceHeadShare: 0 }
const DT = 1 / 60

interface Outfit { playback: Anime25DPlayback, layers: Anime25DGpuLayer[] }

/** A figure, a bust unless `standing`, `size` times as large as one with a face 120 px high, its chest shown, its sleeves at its shoulders. */
function bust(size: number, { chest = true, sleeves = true, standing = false } = {}): Outfit {
  const playback = {
    layers: [],
    pixelCanvas: { width: 1000 * size, height: 1000 * size },
    anchors: {
      face: { x0: 450 * size, y0: 100 * size, x1: 550 * size, y1: 220 * size, cx: 500 * size, cy: 160 * size },
      neckPivot: { x: 500 * size, y: 240 * size },
      neckTop: 220 * size,
      neckBottom: 270 * size,
      bodyPivot: { x: 500 * size, y: 600 * size },
      mouth: { x0: 480 * size, y0: 190 * size, x1: 520 * size, y1: 205 * size, cx: 500 * size, cy: 198 * size },
      faceScale: size,
      ...(standing ? { groundY: 990 * size } : {}),
    },
    chestProfile: {
      version: 2, source: 'ai-vision', enabled: chest, confidence: 1, centerX: 500 * size, centerY: 360 * size, radiusX: 80 * size, radiusY: 60 * size,
      visibleScale: 0.75, motionScale: 1, frequencyScale: 1, supportScale: 0.5, garmentMotionScale: 0.5,
    },
    shellProfile: { enabled: false, blend: 0, torso: { enabled: false, blend: 0, centerX: 500 * size, radiusX: 120 * size, radiusZ: 90 * size, neckDepth: 0.25 } },
    mouthProfile: { version: 1, source: 'bounds-fallback', silhouettes: [], bridges: [] },
  } as unknown as Anime25DPlayback
  const sleeve = (side: 'L' | 'R', x: number) => ({
    rest: new Float32Array([x * size, 300 * size]),
    secondaryDeformation: {
      source: { role: 'handwear', group: 'body', x: (x - 30) * size, y: 290 * size, w: 60 * size, h: 260 * size, depth: 1 },
      handwear: true,
      arm: { pivotX: x * size, pivotY: 300 * size, reach: 250 * size, length: 250 * size, scale: 1, cutY: null, drape: false },
      armMesh: { jointVertex: 0, weights: [0] },
      handwearSide: side,
      // On a standing figure, carried by her chest as she leans.
      figureSkin: { kind: 'chest' },
    },
  }) as unknown as Anime25DGpuLayer
  return { playback, layers: sleeves ? [sleeve('L', 580), sleeve('R', 420)] : [] }
}

type Pose = Partial<typeof IDENTITY_DRIVER>

/** A body stepped through `frames` frames posed as `pose(frame)` has it, taking `next` before frame `at`. */
function play(outfits: [number, Outfit][], pose: (frame: number) => Pose, frames: number) {
  const current = { ...IDENTITY_DRIVER, breathing: false, torsoBreath: false, hairWind: false, idleSway: false, talking: false, singing: false }
  const body = new Anime25DBodyFrames(current, { viewWidth: 1000, viewHeight: 1000 } as Anime25DRenderFrame, DRIVING)
  const own = body as unknown as { chest: { offsetX: number, offsetY: number }, shoulders: Record<'L' | 'R', { y: number }>, bodyLiftResponse: { value: number }, bodyPitchResponse: { value: number }, jellyParts: Map<unknown, { volume: { stretch: number, sway: number } }> }
  let layers: Anime25DGpuLayer[] = []
  let size = 1
  const out = []
  for (let frame = 0; frame < frames; frame += 1) {
    for (const [at, outfit] of outfits) {
      if (at !== frame) continue
      const binding = body.measure(outfit.playback, ENVELOPE)
      body.measureLayers(binding, outfit.layers, null)
      body.bind(binding)
      layers = outfit.layers
      size = outfit.playback.anchors.faceScale
    }
    Object.assign(current, pose(frame))
    const time = (frame + 1) * DT
    body.stepPosture(DT, time)
    body.updateSprings(DT, layers, time)
    body.prepareHeadFrame(time)
    const { armAngleL, armAngleR } = body.secondaryDeformationFrame
    out.push({
      armL: armAngleL,
      armR: armAngleR,
      head: body.headStretch(),
      // The chest's lag by her size: a figure three times as large lags three times as far for the same motion.
      chestX: own.chest.offsetX / size,
      chestY: own.chest.offsetY / size,
      lift: own.bodyLiftResponse.value,
      pitch: own.bodyPitchResponse.value,
      chin: body.headPointNow(outfits[0]![1].playback.anchors.face.cx, outfits[0]![1].playback.anchors.face.y1).y,
      shoulder: own.shoulders.L.y,
      // How far her sleeves' cloth gives, the most of either's stretch and sway.
      sleeve: Math.max(0, ...[...own.jellyParts.values()].flatMap(part => [Math.abs(part.volume.stretch), Math.abs(part.volume.sway)])),
      // How a standing figure's skirt swings and her knees bend.
      skirt: body.secondaryDeformationFrame.standing?.skirtSwing ?? 0,
      kneeL: body.secondaryDeformationFrame.standing?.bendL ?? 0,
      kneeR: body.secondaryDeformationFrame.standing?.bendR ?? 0,
      // How many steps her parts' sway has yet to hang where her bones hold them.
      swaysHeld: Number(Reflect.get(Reflect.get(body, 'figure')?.sways ?? {}, 'settling') ?? -1),
    })
  }
  return out
}

type Frame = ReturnType<typeof play>[number]
/** What moves of itself: the arms' angles, the head's stretch, the chest's lag, the body's rise and lean. */
const MOVING = ['armL', 'armR', 'head', 'chestX', 'chestY', 'lift', 'pitch'] as const
const most = (frames: Frame[], key: keyof Frame) => Math.max(...frames.map(f => Math.abs(f[key])))
const spread = (values: number[]) => Math.max(...values) - Math.min(...values)
const SIZES: [number, number][] = [[1, 3.3], [3.3, 1]]

for (const [from, to] of SIZES) {
  test(`a still figure's arms, head and chest stay still through a swap to one ${to / from > 1 ? 'larger' : 'smaller'}, her shoulders elsewhere`, () => {
    const frames = play([[0, bust(from)], [60, bust(to)]], () => ({}), 180)
    for (const key of MOVING)
      assert.ok(most(frames, key) < 1e-9, `${key} ${most(frames, key)}`)
  })

  test(`held turned, nodded and leant, nothing of her is flung by a swap from ${from} to ${to} times the size`, () => {
    const frames = play([[0, bust(from)], [240, bust(to)]], () => ({ headYaw: 0.9, headPitch: 0.6, headRoll: -0.5, bodyLean: 0.5, armY: 0.4 }), 420)
    const after = frames.slice(240)
    for (const key of MOVING) {
      const held = frames[239]![key]
      const off = Math.max(...after.map(f => Math.abs(f[key] - held)))
      assert.ok(off < 1e-6, `${key} ${off} from ${held}`)
    }
    // Nor does her chin or a shoulder start anywhere but where the next one holds them.
    for (const key of ['chin', 'shoulder'] as const)
      assert.ok(Math.abs(after[0]![key] - after.at(-1)![key]) < 1e-5 * to, `${key} ${after[0]![key]} to ${after.at(-1)![key]}`)
  })

  test(`mid-swing, a swap from ${from} to ${to} times the size goes on as it was moving`, () => {
    const pose = (frame: number) => {
      const f = Math.min(frame, 99)
      return { headYaw: Math.sin(f / 6), headPitch: 0.8 * Math.sin(f / 9), headRoll: 0.5 * Math.sin(f / 5), bodyLean: 0.6 * Math.sin(f / 7), armY: 0.6 * Math.sin(f / 8) }
    }
    const swapped = play([[0, bust(from)], [60, bust(to)]], pose, 180)
    const kept = play([[0, bust(from)]], pose, 180)
    for (const key of MOVING) {
      assert.ok(Math.abs(kept[59]![key]) > 1e-4, `${key} is moving as she is replaced: ${kept[59]![key]}`)
      const swing = most(kept.slice(60), key)
      // As the same figure not replaced, but for what pushes her arms and head at the three steps in which the next
      // one's shoulders and chin are not yet known to move.
      const share = key === 'head' || key === 'armL' || key === 'armR' ? 0.3 : 1e-9
      for (let i = 60; i < 180; i += 1)
        assert.ok(Math.abs(swapped[i]![key] - kept[i]![key]) < share * swing, `${key} frame ${i}: ${swapped[i]![key]} for ${kept[i]![key]}, of ${swing}`)
    }
  })
}

test('a chest that starts moving on a package after one without any starts at rest', () => {
  const turned = () => ({ headYaw: 0.9 })
  const swing = (frame: number) => ({ headYaw: frame < 60 ? Math.sin(frame / 6) : 0.9 })
  const frames = play([[0, bust(1)], [60, bust(1, { chest: false })], [120, bust(2)]], swing, 240)
  assert.ok(most(frames.slice(0, 60), 'chestX') > 0.1)
  const alone = play([[0, bust(2)]], turned, 120)
  assert.deepEqual(frames.slice(120).map(f => f.chestX), alone.map(f => f.chestX))
})

test('a sleeve after a package without any hangs from its own shoulder, not from where one was', () => {
  const frames = play([[0, bust(1, { sleeves: false })], [60, bust(3)]], () => ({}), 180)
  assert.ok(most(frames, 'armL') < 1e-12 && most(frames, 'armR') < 1e-12, `${most(frames, 'armL')} ${most(frames, 'armR')}`)
})

test('held nodded and replaced by herself, her chin and shoulders do not move', () => {
  const frames = play([[0, bust(1)], [240, bust(1)]], () => ({ headPitch: 0.6 }), 360)
  for (const key of ['chin', 'shoulder'] as const) {
    const held = frames[239]![key]
    assert.ok(Math.max(...frames.slice(240).map(f => Math.abs(f[key] - held))) < 1e-6, key)
  }
})

test('leant and replaced by one that stands, its hips tilting only as the first step ends, her head, sleeves, skirt and knees are not flung', () => {
  const standing = bust(1, { standing: true })
  // (One whose face has no height has no head's volume.)
  const faceless = bust(1)
  faceless.playback.anchors.face.y1 = faceless.playback.anchors.face.y0
  for (const first of [standing, bust(1), bust(0.4, { standing: true }), faceless]) {
    for (const bodyLean of [0.12, 0.5, 1]) {
      const frames = play([[0, first], [240, standing]], () => ({ bodyLean }), 360)
      const chin = frames.slice(240).map(f => f.chin)
      assert.ok(spread(chin) < 1e-3, `her chin stays: ${spread(chin)}`)
      // A bust's arms hang otherwise than a standing figure's: hers go there. (Her sleeves' cloth is made anew, at rest.)
      // (A faceless one's head had nothing to go on from.)
      const keys = first === faceless ? ['sleeve'] as const : first.playback.anchors.groundY === undefined ? ['head', 'sleeve'] as const : ['head', 'armL', 'armR', 'sleeve'] as const
      for (const key of keys) {
        const off = Math.max(...frames.slice(240).map(f => Math.abs(f[key] - frames[239]![key])))
        assert.ok(off < 1e-4, `${key} ${off} at a lean of ${bodyLean}`)
      }
      // Her parts' sway hangs where her bones hold them for the first two steps (the first taken here)...
      assert.equal(frames[240]!.swaysHeld, 1)
      // ...and her skirt and knees start where that lean holds them, and stay.
      for (const key of ['skirt', 'kneeL', 'kneeR'] as const) {
        const off = spread(frames.slice(240).map(f => f[key]))
        assert.ok(off < 1e-4, `${key} ${off} at a lean of ${bodyLean}`)
      }
    }
  }
})

const swing = (frame: number) => ({ armY: Math.sin(frame / 9), armPos: 0.5 * Math.cos(frame / 7) })

test('a bust\'s sleeves, made anew, sense her arms moving from the first step after a swap: her bones are posed already', () => {
  const frames = play([[0, bust(1)], [240, bust(1)]], swing, 246)
  // The first step finds where her shoulders are, the second how fast they go, the third how that changes.
  assert.ok(frames[242]!.sleeve > 1e-4, `sleeve ${frames[242]!.sleeve}`)
})

test('a standing figure\'s sleeves, her package the first she has, sense her arms moving from her first step, as ever', () => {
  const frames = play([[0, bust(1, { standing: true })]], swing, 6)
  assert.ok(frames[2]!.sleeve > 1e-6, `sleeve ${frames[2]!.sleeve}`)
})

/** A bust with a lock of hair and an earring. */
function haired() {
  const outfit = bust(1)
  const lock = {
    frontHair: false,
    springs: [{ supportX: 0, supportY: 0, rootX: 500, rootY: 120, chain: createHairChain(500, 120, 500, 300, 5), phase: 0, lengthRatio: 1, amplitudeScale: 1, stiffnessScale: 1, dampingScale: 1 }],
    earwearPhysics: new EarwearPhysics(60, 120, 1),
    secondaryDeformation: { source: { role: 'back-hair', group: 'head', x: 450, y: 100, w: 100, h: 200, depth: 1 } },
  } as unknown as Anime25DGpuLayer
  return { outfit: { ...outfit, layers: [...outfit.layers, lock] }, lock: lock as unknown as { springs: { chain: HairChain }[], earwearPhysics: EarwearPhysics } }
}

test('her hair and what hangs from her, made anew, hang still where the next steps find them after a swap, not on her first package', () => {
  const first = haired()
  const next = haired()
  play([[0, first.outfit], [240, next.outfit]], () => ({ headRoll: 0.4 }), 241)
  // Her first package's lock hangs as drawn and swings as ever.
  assert.equal(first.lock.springs[0]!.chain.hanging, 0)
  assert.equal(Reflect.get(first.lock.earwearPhysics, 'hanging'), 0)
  // The next one's: of two steps hung still, one is taken; of the earring's two frames, none yet drawn.
  assert.equal(next.lock.springs[0]!.chain.hanging, 1)
  assert.equal(Reflect.get(next.lock.earwearPhysics, 'hanging'), 2)
})

test('swapped in with physics off, her hair and what hangs from her are not left to hang still once it is on', () => {
  const next = haired()
  play([[0, haired().outfit], [240, next.outfit]], () => ({ headRoll: 0.4, physics: false }), 243)
  assert.equal(next.lock.springs[0]!.chain.hanging, 0)
  assert.equal(Reflect.get(next.lock.earwearPhysics, 'hanging'), 0)
})
