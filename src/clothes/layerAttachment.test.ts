import type {
  Anime25DChestProfile,
  Anime25DPlayback,
  Anime25DPlaybackAnchors,
  Anime25DPlaybackLayer,
  Anime25DShellProfile,
} from '../package/types'
import type { Anime25DSecondaryDeformationFrame } from '../stage/secondaryDeformation'
import type { Anime25DAttachmentPixels } from './layerAttachment'
import assert from 'node:assert/strict'
import test from 'node:test'
import { resolveAnime25DLayerDeformationPolicy } from '../bind/layerDeformationPolicy'
import {
  compileAnime25DGpuLayers,
  disposeAnime25DGpuLayers,
} from '../bind/layerGpuBinding'
import { resolveChestSpatialField } from '../body/chestPhysics'
import {
  anime25DTorsoShellModeForLayer,
  stepAnime25DTorsoShellRotation,
} from '../body/torsoDeformation'
import { drawnFor } from '../edit/editPreview'
import { createHeadTurn, headSilhouetteFromFace, headTurnOffset, PLAIN_HEAD_TURN_RADIANS, updateHeadTurn } from '../head/headTurn'
import {
  anime25DShellModeForLayer,
  writeAnime25DShellRotation,
} from '../head/shellDeformation'
import { bindAttachmentTurn, bindTurnKeyform, deformAttachmentTurn, turnKeyformOffset } from '../head/turnKeyforms'
import { IDENTITY_DRIVER } from '../motion/driver'
import {
  createAnime25DSecondaryDeformationBinding,
  deformAnime25DSecondaryPoint,
} from '../stage/secondaryDeformation'
import {
  bindAnime25DLayerAttachment,
  bindNeckwearBridge,
  carryWithCoiffure,
  deformNeckwearBridge,
  writeAnime25DAttachmentTransform,
} from './layerAttachment'
import { splitHangingParts } from './partSplit'

const anchors: Anime25DPlaybackAnchors = {
  face: { x0: 313, y0: 173, x1: 699, y1: 636, cx: 511, cy: 386 },
  neckPivot: { x: 524, y: 693 },
  neckTop: 545,
  neckBottom: 719,
  bodyPivot: { x: 524, y: 1340 },
  faceScale: 1.159,
  mouth: { x0: 490, x1: 542, y0: 558, y1: 571, cx: 516, cy: 566 },
}
const face = layer('face', 'head', 313, 173, 386, 463)
const neck = layer('neck', 'body', 449, 543, 150, 179)
const topwear = layer('topwear', 'body', 208, 639, 739, 671)
const necklace = layer('neckwear', 'body', 444, 681, 160, 155)
const hosts = [face, neck, topwear].map(host)
const source = {
  anchors,
  layers: [face, neck, topwear],
  pixelCanvas: { width: 1024, height: 1365 },
}
/** The shell profile a package of `source`'s layers carries. */
const shell: Anime25DShellProfile = {
  version: 1,
  source: 'anchor-derived',
  enabled: true,
  blend: 0.5,
  head: {
    centerX: 511,
    centerY: 381.35,
    radiusX: 239.32,
    radiusY: 333.36,
    radiusZ: 173.70000000000002,
  },
  faceProfile: {
    enabled: true,
    startY: 173,
    endY: 691.56,
    points: [
      {
        v: 0.06,
        z: 0.1,
      },
      {
        v: 0.375,
        z: 0.02,
      },
      {
        v: 0.5855773680962666,
        z: 0.3,
      },
      {
        v: 0.74244060475162,
        z: 0.06,
      },
      {
        v: 0.8928571428571429,
        z: 0.14,
      },
    ],
  },
  hair: {
    centerX: 511,
    centerY: 361.3484,
    radiusX: 263.252,
    radiusY: 366.696,
    radiusZ: 182.38500000000002,
    frontGap: 0.18,
    frontBulge: 1,
    backDepth: 0.35,
    crownRound: 0,
    hairlinePin: {
      enabled: false,
      mode: 'strand-roots',
      centerX: 0,
      centerY: -0.45,
      halfWidth: 1.1,
      halfHeight: 0.32,
      feather: 0.06,
    },
  },
  torso: {
    enabled: true,
    blend: 0.5,
    centerX: 524,
    radiusX: 366.7,
    radiusZ: 212.3,
    yawFollowScale: 1,
  },
}
/** The chest profile a package of `source`'s layers carries. */
const chest: Anime25DChestProfile = {
  version: 2,
  enabled: true,
  source: 'geometry-fallback',
  centerX: 524,
  centerY: 950.5,
  radiusX: 231.6,
  radiusY: 148.16,
  visibleScale: 0.5,
  motionScale: 1,
  frequencyScale: 1,
  supportScale: 0.45,
  garmentMotionScale: 0.65,
  confidence: 0,
}

test('headwear chooses supported back hair over unsupported front hair', () => {
  const art = layer('headwear', 'head', 10, 10, 10, 10)
  const front = layer('front-hair', 'head', 0, 0, 30, 30)
  const back = layer('back-hair', 'head', 0, 0, 30, 30)
  const attachment = bindAnime25DLayerAttachment(
    art,
    [host(front), host(back)],
    anchors,
    null,
    1024,
    (l) => pixels(30, 30, () => l !== front),
  )
  assert.equal(attachment?.hostName, back.name)
})

test('a piece that follows what it is worn on rides that, whatever its role would guess', () => {
  // Supported by the back hair, which a head ornament's guess prefers; mounted on the front hair, it rides that.
  const art = { ...layer('headwear', 'head', 10, 10, 10, 10), mount: 'front-hair' }
  const front = layer('front-hair', 'head', 0, 0, 30, 30)
  const back = layer('back-hair', 'head', 0, 0, 30, 30)
  const read = (l: Anime25DPlaybackLayer) => pixels(30, 30, () => l !== front)
  assert.equal(bindAnime25DLayerAttachment(art, [host(front), host(back)], anchors, null, 1024, read)?.hostName, front.name)
  // On a sided ear, the ear of that side; on a piece, that piece's layer.
  const ears = (['L', 'R'] as const).map((side, index) => ({ ...layer('ears', 'head', index * 40, 0, 20, 20), name: `ears-${side}`, side }))
  const clip = { ...layer('earwear', 'head', 2, 2, 6, 6), mount: 'ears@r' }
  assert.equal(bindAnime25DLayerAttachment(clip, ears.map(host), anchors, null, 1024)?.hostName, 'ears-R')
  const bow = { ...layer('topwear', 'body', 300, 700, 40, 40), name: 'topwear:bow' }
  const charm = { ...layer('objects', 'body', 210, 650, 8, 8), mount: 'topwear:bow' }
  assert.equal(bindAnime25DLayerAttachment(charm, [host(topwear), host(bow)], anchors, null, 1024)?.hostName, 'topwear:bow')
  // A mount the package does not have: its host is guessed by its role.
  const lost = { ...layer('headwear', 'head', 10, 10, 10, 10), mount: 'topwear:sash' }
  assert.equal(bindAnime25DLayerAttachment(lost, [host(front), host(back)], anchors, null, 1024, read)?.hostName, back.name)
  // And no bridge between the neck and the body.
  const pendant = { ...necklace, mount: 'neck' }
  assert.equal(bindNeckwearBridge(pendant, hosts, anchors, null, 1024, new Float32Array(2), () => pixels(1, 1, () => true)), null)
})

test('a piece cut out of a mounted layer hangs from it, and a mount holds a layer the player draws in halves', () => {
  // A pendant the inventory places in a choker worn on the neck: cut out, it hangs from the choker, not the neck.
  const choker = { ...layer('neckwear', 'body', 100, 100, 60, 40), name: 'neckwear:choker', atlas: { x: 0, y: 0, w: 0.1, h: 0.1 }, mount: 'neck' }
  const throat = { ...layer('neck', 'body', 90, 60, 80, 120), name: 'neck' }
  const art = new Uint8ClampedArray(60 * 40 * 4)
  for (let y = 0; y < 40; y++) {
    for (let x = 0; x < 60; x++) {
      const gold = x >= 16 && x < 24 && y >= 14 && y < 30
      art.set([...(gold ? [210, 160, 40] : [240, 170, 190]), gold || y < 16 ? 255 : 0], (y * 60 + x) * 4)
    }
  }
  const profile = { version: 1 as const, source: 'ai-vision' as const, parts: [{
    name: 'pendant', layer: 'neckwear:choker', separate: false, box: [114, 112, 126, 132] as [number, number, number, number],
    anchor: [120, 112] as [number, number], bone: 'neck', motion: 'dangle' as const, material: 'metal', stiffness: 0.6, weight: 0.5,
  }] }
  const [cut] = splitHangingParts([throat, choker], profile, { width: 1000, height: 1000 }, l => l === choker ? { pixels: art, width: 60, height: 40 } : null)
  assert.equal(cut.source.mount, 'neck')
  assert.equal(bindAnime25DLayerAttachment(cut.source, [host(throat), host(choker)], anchors, null, 1024)?.hostName, 'neckwear:choker')
  // A hat the player draws as two halves is still the piece a mount names.
  const hat = { ...layer('headwear', 'head', 0, 0, 30, 30), name: 'headwear:ribbons' }
  const half = { ...hat, name: 'headwear:ribbons-L', side: 'L' as const, w: 15 }
  drawnFor(half, hat)
  const star = { ...layer('objects', 'head', 4, 4, 6, 6), mount: 'headwear:ribbons' }
  assert.equal(bindAnime25DLayerAttachment(star, [host(layer('face', 'head', 0, 0, 30, 30)), host(half)], anchors, null, 1024)?.hostName, half.name)
})

test('a head ornament on the back hair sits on the head side only when drawn over the front hair', () => {
  const art = layer('headwear', 'head', 10, 10, 10, 10)
  const front = layer('front-hair', 'head', 0, 0, 30, 30)
  const back = layer('back-hair', 'head', 0, 0, 30, 30)
  // The front hair covers the left half of the ornament; the back hair all of it.
  const read = (l: Anime25DPlaybackLayer) => pixels(30, 30, (x) => l !== front || x < 15)
  const over = bindAnime25DLayerAttachment(art, [host(back), host(front), host(art)], anchors, null, 1024, read)
  assert.equal(over?.hostName, back.name)
  assert.equal(over?.coiffure, true)
  // Drawn behind the front hair it is in the back hair, on a braid or a bun.
  const behind = bindAnime25DLayerAttachment(art, [host(back), host(art), host(front)], anchors, null, 1024, read)
  assert.equal(behind?.hostName, back.name)
  assert.equal(behind?.coiffure, undefined)
})

test('an ornament on the head side turns with the coiffure, not left behind with the back hair', () => {
  const width = 100
  const height = 120
  const art = new Uint8ClampedArray(width * height * 4)
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const nx = (x + 0.5 - width / 2) / (width / 2)
      const ny = (y + 0.5 - height / 3) / (y < height / 3 ? height / 3 : (height * 2) / 3)
      if (nx * nx + ny * ny <= 1) art[(y * width + x) * 4 + 3] = 255
    }
  }
  const silhouette = headSilhouetteFromFace({ x: 100, y: 200, w: 200, h: 240 }, { pixels: art, width, height })!
  const turn = createHeadTurn(silhouette, PLAIN_HEAD_TURN_RADIANS)
  updateHeadTurn(turn, -1, 0)
  // Beside the head, below the skull's widest row.
  const x = silhouette.centerAtWidest + silhouette.radius * 0.85
  const y = silhouette.widestY + 40
  const rear = headTurnOffset(turn, x, y, 'back-hair', 0, 1, { x: 0, y: 0 })
  assert.ok(Math.abs(rear.x) < 1e-9, 'the back hair there stays behind the head')
  const carry = () => Float32Array.from([1, 0, 0, 0, 1, 0, 0, 0, 1])
  const attachment = { hostName: 'back-hair', x, y, binding: {} as never, origin: { x, y }, tangent: { x: x + 1, y } }
  const pinned = carry()
  carryWithCoiffure({ ...attachment, coiffure: true }, turn, pinned)
  assert.ok(pinned[6] < -1, `ornament goes with the turn: ${pinned[6]}`)
  const loose = carry()
  carryWithCoiffure(attachment, turn, loose)
  assert.equal(loose[6], 0, 'anything else rides its host as it is')
  updateHeadTurn(turn, 0, 0)
  const still = carry()
  carryWithCoiffure({ ...attachment, coiffure: true }, turn, still)
  assert.equal(still[6], 0)
})

/** Back hair 100 square on a grid 10 apart, turned 20° about its middle, the lock at x = 60 fallen 12 below the rest. */
function tiltedHair() {
  const rest: number[] = []
  const indices: number[] = []
  for (let y = 0; y <= 10; y++) {
    for (let x = 0; x <= 10; x++) {
      rest.push(x * 10, y * 10)
      const at = y * 11 + x
      if (x < 10 && y < 10) indices.push(at, at + 1, at + 11, at + 1, at + 12, at + 11)
    }
  }
  const angle = (20 * Math.PI) / 180
  const move = (x: number, y: number): [number, number] => [
    50 + (x - 50) * Math.cos(angle) - (y - 50) * Math.sin(angle),
    50 + (x - 50) * Math.sin(angle) + (y - 50) * Math.cos(angle) + (x === 60 ? 12 : 0),
  ]
  const deformed = Float32Array.from({ length: rest.length }, (_, i) => move(rest[i & ~1], rest[i | 1])[i & 1])
  return { rest: Float32Array.from(rest), deformed, indices: Uint16Array.from(indices) }
}

const degrees = (m: Float32Array) => (Math.atan2(m[1], m[0]) * 180) / Math.PI

test('an ornament takes the turn of the back hair under it, not of the gap between two of its locks', () => {
  const art = layer('headwear', 'head', 35, 35, 40, 40)
  const read = () => pixels(40, 40, () => true)
  const { rest, deformed, indices } = tiltedHair()
  const turned = (role: string) => {
    const attachment = bindAnime25DLayerAttachment(art, [{ ...host(layer(role, 'head', 0, 0, 100, 100)), rest, deformed, indices }], anchors, null, 1024, read)!
    const m = new Float32Array(9)
    writeAnime25DAttachmentTransform(attachment, frame(0), m)
    return degrees(m)
  }
  assert.ok(Math.abs(turned('back-hair') - 20) < 5, `${turned('back-hair')}`)
  // A pixel across its middle lies in that gap: any other host's turn is still read there.
  assert.ok(turned('face') > 45, `${turned('face')}`)
})

test('a piece cut out of the back hair turns with its cut, as it did', () => {
  const braid = layer('back-hair', 'head', 0, 0, 100, 100)
  // A tie across the hair, a gold drop hanging under it.
  const art = new Uint8ClampedArray(100 * 100 * 4)
  for (let y = 0; y < 100; y++) {
    for (let x = 0; x < 100; x++) {
      const gold = x >= 40 && x < 60 && y >= 40 && y < 80
      art.set([...(gold ? [210, 160, 40] : [240, 170, 190]), gold || y < 50 ? 255 : 0], (y * 100 + x) * 4)
    }
  }
  const profile = { version: 1 as const, source: 'ai-vision' as const, parts: [{
    name: 'pendant', layer: 'back-hair', separate: false, box: [38, 38, 62, 82] as [number, number, number, number],
    anchor: [50, 40] as [number, number], bone: 'head', motion: 'dangle' as const, material: 'metal', stiffness: 0.6, weight: 0.5,
  }] }
  const read = () => ({ pixels: art, width: 100, height: 100 })
  const [cut] = splitHangingParts([braid], profile, { width: 1000, height: 1000 }, read)
  const { rest, deformed, indices } = tiltedHair()
  const attachment = bindAnime25DLayerAttachment(cut.source, [{ ...host(braid), rest, deformed, indices }], anchors, null, 1024, read)
  assert.equal(attachment?.hostName, 'back-hair')
  assert.ok(attachment.meshSamples)
  assert.equal(attachment.patch, undefined)
})

test('the key of the hair under an ornament is taken off as the ornament takes it', () => {
  // The hair's key is all that moves it, and the ornament's own holds it still: carried, it is where it was.
  const art = layer('headwear', 'head', 30, 30, 40, 40)
  const hair = layer('back-hair', 'head', 0, 0, 100, 100)
  const { rest, indices } = tiltedHair()
  const lattice = (back: (x: number, y: number) => [number, number]) => ({
    box: [-50, -50, 150, 150] as [number, number, number, number],
    grid: 21,
    back: Array.from({ length: 441 }, (_, i) => back((i % 21) * 10 - 50, Math.floor(i / 21) * 10 - 50)).flat(),
  })
  // More the further right: a turn of its own at every point.
  const bend = lattice((x) => [0, -((x - 20) ** 2) / 200])
  const still = lattice(() => [0, 0])
  const keyforms = { 'back-hair': { plus: bend, minus: still }, headwear: { plus: still, minus: still } }
  const key = bindTurnKeyform(keyforms, hair, rest)!
  const out = { x: 0, y: 0 }
  const deformed = rest.slice()
  for (let i = 0; i < rest.length; i += 2) {
    turnKeyformOffset(key, i / 2, 1, out)
    deformed[i] += out.x
    deformed[i + 1] += out.y
  }
  const attachment = bindAnime25DLayerAttachment(art, [{ ...host(hair), rest, deformed, indices }], anchors, null, 1024, () => pixels(40, 40, () => true))!
  const m = new Float32Array(9)
  writeAnime25DAttachmentTransform(attachment, frame(0), m)
  assert.ok(Math.abs(degrees(m)) > 5, `the hair turns under it: ${degrees(m)}`)
  const corners = Float32Array.of(30, 30, 70, 30, 30, 70, 70, 70)
  const turn = bindAttachmentTurn(keyforms, art, corners, hair, attachment)!
  const own = new Float32Array(8)
  deformAttachmentTurn(turn, 1, 0, corners, own)
  for (let i = 0; i < 8; i += 2) {
    const at = transform(m, own[i], own[i + 1])
    assert.ok(Math.hypot(at.x - corners[i], at.y - corners[i + 1]) < 0.3, `${corners[i]}, ${corners[i + 1]} → ${at.x}, ${at.y}`)
  }
})

test('cross-surface neckwear follows both ends without mutating rest geometry', () => {
  const rest = new Float32Array([520, 690, 520, 800])
  const bridge = bindNeckwearBridge(
    necklace,
    hosts,
    anchors,
    null,
    1024,
    rest,
    (l) => pixels(Math.round(l.w), Math.round(l.h), () => true),
  )
  assert.ok(bridge)
  assert.equal(bridge.weights[0], 0)
  assert.equal(bridge.weights[1], 1)
  const output = rest.slice()
  assert.equal(deformNeckwearBridge(bridge, frame(0.7), rest, output), true)
  assert.equal(deformNeckwearBridge(bridge, frame(0.7), rest, output), false)
  const a = transform(bridge.upperMatrix, rest[0], rest[1])
  const b = transform(bridge.lowerMatrix, rest[2], rest[3])
  assert.ok(Math.hypot(output[0] - a.x, output[1] - a.y) < 1e-3)
  assert.ok(Math.hypot(output[2] - b.x, output[3] - b.y) < 1e-3)
  assert.deepEqual(Iterator.from(rest).toArray(), [520, 690, 520, 800])
  assert.equal(
    bindNeckwearBridge(necklace, hosts, anchors, null, 1024, rest, () => null),
    null,
  )
})

test('neckwear and unknown body ornaments ride the garment, not a separate projection', () => {
  for (const decoration of [
    necklace,
    { ...necklace, name: 'brooch', role: 'unknown' },
  ]) {
    const attachment = bindAnime25DLayerAttachment(
      decoration,
      hosts,
      anchors,
      null,
      1024,
    )
    assert.ok(attachment)
    assert.equal(attachment.hostName, 'topwear')
    const matrix = new Float32Array(9)
    for (const yaw of [-1, -0.5, 0, 0.5, 1]) {
      const pose = frame(yaw)
      writeAnime25DAttachmentTransform(attachment, pose, matrix)
      const expected = { x: attachment.x, y: attachment.y }
      deformAnime25DSecondaryPoint(
        expected,
        expected.x,
        expected.y,
        0,
        hosts[2].secondaryDeformation,
        pose,
      )
      const actual = transform(matrix, attachment.x, attachment.y)
      assert.ok(
        Math.hypot(actual.x - expected.x, actual.y - expected.y) < 0.0001,
      )
      if (Math.abs(yaw) === 1) assert.ok(Math.abs(actual.x - attachment.x) > 10)
    }
  }
})

test('rigid attachment preserves distances, orientation and area at all bounded poses', () => {
  for (const decoration of [
    necklace,
    layer('eyewear', 'head', 360, 430, 300, 80),
    layer('earwear', 'head', 320, 470, 35, 200),
  ]) {
    const attachment = bindAnime25DLayerAttachment(
      decoration,
      hosts,
      anchors,
      null,
      1024,
    )
    assert.ok(attachment)
    const matrix = new Float32Array(9)
    for (let i = 0; i <= 40; i++) {
      const pose = frame(i / 20 - 1, Math.sin(i) * 0.2, 0.6)
      writeAnime25DAttachmentTransform(attachment, pose, matrix)
      assert.ok(Iterator.from(matrix).every(Number.isFinite))
      assert.ok(Math.abs(Math.hypot(matrix[0], matrix[1]) - 1) < 1e-6)
      assert.ok(Math.abs(Math.hypot(matrix[3], matrix[4]) - 1) < 1e-6)
      assert.ok(
        Math.abs(matrix[0] * matrix[4] - matrix[1] * matrix[3] - 1) < 1e-6,
      )
      const a = transform(matrix, decoration.x, decoration.y)
      const b = transform(
        matrix,
        decoration.x + decoration.w,
        decoration.y + decoration.h,
      )
      assert.ok(
        Math.abs(
          Math.hypot(a.x - b.x, a.y - b.y) -
            Math.hypot(decoration.w, decoration.h),
        ) < 0.0001,
      )
    }
  }
})

test('neutral pose is identity; a neck-local item attaches to neck, never a fabricated collar', () => {
  const choker = layer('neckwear', 'body', 470, 665, 100, 20)
  const attachment = bindAnime25DLayerAttachment(
    choker,
    hosts,
    anchors,
    null,
    1024,
  )
  assert.ok(attachment)
  assert.equal(attachment.hostName, 'neck')
  const matrix = new Float32Array(9)
  writeAnime25DAttachmentTransform(attachment, frame(0), matrix)
  for (const [i, expected] of [1, 0, 0, 0, 1, 0, 0, 0, 1].entries())
    assert.ok(Math.abs(matrix[i] - expected) < 1e-6)
  assert.equal(
    bindAnime25DLayerAttachment(necklace, [], anchors, null, 1024),
    null,
  )
  assert.equal(
    bindAnime25DLayerAttachment(topwear, hosts, anchors, null, 1024),
    null,
  )
  assert.equal(
    bindAnime25DLayerAttachment(
      { ...necklace, fade: 'eyeCry' },
      hosts,
      anchors,
      null,
      1024,
    ),
    null,
  )
})

test('decorations use a static mesh even when the parent uses nonlinear geometry', () => {
  const policy = resolveAnime25DLayerDeformationPolicy({
    baseRole: 'neckwear',
    fade: null,
    hairPhysics: false,
    hasBangWeights: false,
    hasFrontHairParallax: false,
    hasCollarContact: false,
    shellDeformation: true,
    rigidAttachment: true,
  })
  assert.equal(policy.shaderGlobalTransform, true)
  assert.equal(policy.localDynamic, false)
  assert.deepEqual(policy.deformationExtensions, ['rigid-surface-attachment'])
})

test('transparent padding cannot move an ornament or its visible ear root', () => {
  for (const role of ['neckwear', 'earwear']) {
    const tight = layer(
      role,
      role === 'earwear' ? 'head' : 'body',
      490,
      740,
      20,
      40,
    )
    const padded = { ...tight, x: 450, y: 710, w: 100, h: 100 }
    const read = (source: Anime25DPlaybackLayer) =>
      source === padded
        ? pixels(100, 100, (x, y) => x >= 40 && x < 60 && y >= 30 && y < 70)
        : pixels(20, 40, () => true)
    const a = bindAnime25DLayerAttachment(
      tight,
      hosts,
      anchors,
      null,
      1024,
      read,
    )!
    const b = bindAnime25DLayerAttachment(
      padded,
      hosts,
      anchors,
      null,
      1024,
      read,
    )!
    assert.equal(a.x, b.x)
    assert.equal(a.y, b.y)
    if (role === 'earwear') assert.ok(a.y < tight.y + tight.h * 0.15)
    const ma = new Float32Array(9)
    const mb = new Float32Array(9)
    for (const yaw of [-1, 0, 1]) {
      writeAnime25DAttachmentTransform(a, frame(yaw), ma)
      writeAnime25DAttachmentTransform(b, frame(yaw), mb)
      assert.deepEqual(ma, mb)
    }
  }
})

test('host selection uses real alpha support and respects explicit sides', () => {
  const empty = { ...topwear, name: 'empty-garment' }
  const solid = { ...topwear, name: 'supported-garment', side: 'L' as const }
  const wrongSide = { ...topwear, name: 'other-side', side: 'R' as const }
  const ornament = { ...necklace, side: 'L' as const }
  const read = (source: Anime25DPlaybackLayer) =>
    pixels(20, 20, () => source !== empty)
  const attachment = bindAnime25DLayerAttachment(
    ornament,
    [host(empty), host(wrongSide), host(solid)],
    anchors,
    null,
    1024,
    read,
  )
  assert.equal(attachment?.hostName, 'supported-garment')
  const detached = bindAnime25DLayerAttachment(
    ornament,
    [host(empty)],
    anchors,
    null,
    1024,
    read,
  )
  assert.equal(
    detached?.hostName,
    'empty-garment',
    'no-contact hanging art retains its semantic mount',
  )
})

test('single-pixel roots stay finite and collars never enter attachment sampling', () => {
  const decoration = layer('earwear', 'head', 320, 470, 1, 1)
  const attachment = bindAnime25DLayerAttachment(
    decoration,
    hosts,
    anchors,
    null,
    1024,
    () => pixels(1, 1, () => true),
  )!
  assert.ok(Number.isFinite(attachment.x) && Number.isFinite(attachment.y))
  for (const role of ['collar-front', 'collar-back', 'topwear', 'neck']) {
    assert.equal(
      bindAnime25DLayerAttachment(
        { ...necklace, role },
        hosts,
        anchors,
        null,
        1024,
        () => {
          throw new Error('must not sample garment topology')
        },
      ),
      null,
    )
  }
})

function pixels(
  width: number,
  height: number,
  opaque: (x: number, y: number) => boolean,
): Anime25DAttachmentPixels {
  const data = new Uint8ClampedArray(width * height * 4)
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++)
      data[(y * width + x) * 4 + 3] = opaque(x, y) ? 255 : 0
  }
  return { width, height, pixels: data }
}

function meshGl(): WebGL2RenderingContext {
  return {
    ARRAY_BUFFER: 1,
    ELEMENT_ARRAY_BUFFER: 2,
    DYNAMIC_DRAW: 3,
    STATIC_DRAW: 4,
    FLOAT: 5,
    createVertexArray: () => ({}),
    createBuffer: () => ({}),
    getAttribLocation: () => 0,
    bindVertexArray() {},
    bindBuffer() {},
    bufferData() {},
    enableVertexAttribArray() {},
    vertexAttribPointer() {},
    deleteBuffer() {},
    deleteVertexArray() {},
  } as unknown as WebGL2RenderingContext
}

test('GPU compilation actually binds independent accessories to their surfaces', () => {
  const eyewear = layer('eyewear', 'head', 360, 430, 300, 80)
  const playback = {
    ...source,
    layers: [...source.layers, necklace, eyewear],
  } as Anime25DPlayback
  const gl = meshGl()
  const previousDocument = globalThis.document
  let reads = 0
  Object.assign(globalThis, {
    document: {
      createElement: () => ({
        getContext: () => ({
          drawImage() {},
          getImageData(_x: number, _y: number, w: number, h: number) {
            reads++
            return { data: pixels(w, h, () => true).pixels }
          },
        }),
      }),
    },
  })
  let compiled: ReturnType<typeof compileAnime25DGpuLayers> | undefined
  try {
    compiled = compileAnime25DGpuLayers(
      gl,
      {} as WebGLProgram,
      playback,
      shell,
      { ...IDENTITY_DRIVER },
      null,
      { width: 8, height: 8 } as HTMLImageElement,
    )
    assert.equal(compiled.collarClip, null)
    for (const [role, parent] of [
      ['neckwear', 'topwear'],
      ['eyewear', 'face'],
    ]) {
      const drawing = compiled.layers.find((l) => l.source.role === role)
      assert.ok(drawing?.attachment)
      assert.equal(drawing.attachment.hostName, parent)
      assert.equal(drawing.localDynamic, false)
      if (drawing.neckwearBridge) {
        assert.notEqual(drawing.deformed, drawing.rest)
        assert.deepEqual(drawing.deformed, drawing.rest)
      } else { assert.equal(drawing.deformed, drawing.rest)
}
      writeAnime25DAttachmentTransform(
        drawing.attachment,
        frame(0.8),
        drawing.layerTransform,
      )
      assert.ok(Iterator.from(drawing.layerTransform).every(Number.isFinite))
    }
    assert.equal(
      reads,
      5,
      'neck seam, ornaments and shared hosts are sampled once at binding, never at frame time',
    )
  } finally {
    if (compiled) disposeAnime25DGpuLayers(gl, compiled)
    Object.assign(globalThis, { document: previousDocument })
  }
})

test('attachment includes shader-owned host motion when shell projection is disabled', () => {
  const shaderHost = host(face)
  shaderHost.secondaryDeformation.shaderGlobalTransform = true
  const decoration = layer('eyewear', 'head', 360, 430, 300, 80)
  const attachment = bindAnime25DLayerAttachment(
    decoration,
    [shaderHost],
    anchors,
    null,
    1024,
  )
  assert.ok(attachment)
  const pose = frame(0.8, 0.15)
  pose.shellProfile = { ...pose.shellProfile, enabled: false }
  pose.shellBlend = 0
  const matrix = new Float32Array(9)
  writeAnime25DAttachmentTransform(attachment, pose, matrix)
  const actual = transform(matrix, attachment.x, attachment.y)
  const expected = { x: attachment.x, y: attachment.y }
  deformAnime25DSecondaryPoint(
    expected,
    expected.x,
    expected.y,
    0,
    { ...shaderHost.secondaryDeformation, shaderGlobalTransform: false },
    pose,
  )
  assert.ok(Math.hypot(actual.x - expected.x, actual.y - expected.y) < 0.0001)
  assert.ok(Math.hypot(actual.x - attachment.x, actual.y - attachment.y) > 1)
})

test('high-collar ornaments sample the rendered aperture instead of the unused neck grid', () => {
  const neck = layer('neck', 'body', 95, 180, 50, 60)
  const collar = layer('collar-front', 'body', 100, 200, 40, 40)
  collar.atlas = { x: 0.5, y: 0, w: 1 / 3, h: 1 / 3 }
  const ornament = layer('neckwear', 'body', 118, 184, 4, 4)
  const playback = {
    ...source,
    anchors: { ...anchors, neckPivot: { x: 120, y: 220 }, neckTop: 180, neckBottom: 240 },
    layers: [neck, collar, ornament],
  } as Anime25DPlayback
  const previousDocument = globalThis.document
  Object.assign(globalThis, {
    document: {
      createElement: () => {
        let collarCrop = false
        return { getContext: () => ({
          drawImage(_atlas: unknown, sx: number) { collarCrop = sx === 60 },
          getImageData(_x: number, _y: number, w: number, h: number) {
            return { data: pixels(w, h, (x, y) => {
              if (!collarCrop) return true
              const halfGap = y < 16 ? Math.max(2, 10 - Math.floor(y / 2)) : 0
              return x >= 2 && x < w - 2 && !(halfGap > 0 && x > 20 - halfGap && x < 20 + halfGap)
            }).pixels }
          },
        }) }
      },
    },
  })
  const gl = meshGl()
  let compiled: ReturnType<typeof compileAnime25DGpuLayers> | undefined
  try {
    compiled = compileAnime25DGpuLayers(gl, {} as WebGLProgram, playback, shell,
      { ...IDENTITY_DRIVER }, null, { width: 120, height: 120 } as HTMLImageElement)
    const clip = compiled.collarClip
    assert.ok(clip)
    const neckLayer = compiled.layers.find(l => l.source === neck)!
    assert.equal(neckLayer.vertexBuffer, null)
    const art = compiled.layers.find(l => l.source === ornament)!
    const attachment = art.attachment!
    assert.equal(attachment.hostSource, neck)
    assert.equal(attachment.meshSamples?.[0].mesh.deformed, clip.deformed)
    assert.notEqual(attachment.meshSamples?.[0].mesh.deformed, neckLayer.deformed)
    const original = clip.rest.slice()
    for (let step = 0; step <= 60; step++) {
      for (let i = 0; i < clip.rest.length; i += 2) {
        clip.deformed[i] = clip.rest[i] + step * 0.1
        clip.deformed[i + 1] = clip.rest[i + 1] - step * 0.2
      }
      writeAnime25DAttachmentTransform(attachment, frame(0.9), art.layerTransform)
      const point = transform(art.layerTransform, attachment.x, attachment.y)
      assert.ok(Math.abs(point.x - attachment.x - step * 0.1) < 0.0001)
      assert.ok(Math.abs(point.y - attachment.y + step * 0.2) < 0.0001)
    }
    assert.deepEqual(clip.rest, original, 'sampling cannot alter the high-collar aperture')
  } finally {
    if (compiled) disposeAnime25DGpuLayers(gl, compiled)
    Object.assign(globalThis, { document: previousDocument })
  }
})

test('a bound shader host supplies its actual local deformation and transform, not a replay of driver math', () => {
  const base = host(face)
  base.secondaryDeformation.shaderGlobalTransform = true
  const rest = new Float32Array([
    face.x, face.y, face.x + face.w, face.y,
    face.x, face.y + face.h, face.x + face.w, face.y + face.h,
  ])
  const surface = {
    ...base, rest, deformed: rest.slice(),
    indices: new Uint16Array([0, 1, 2, 1, 3, 2]),
    layerTransform: new Float32Array([0, 1, 0, -1, 0, 0, 800, -90, 1]),
  }
  const attachment = bindAnime25DLayerAttachment(
    layer('eyewear', 'head', 360, 430, 300, 80), [surface], anchors, null, 1024,
  )!
  assert.ok(attachment.meshSamples)
  const matrix = new Float32Array(9)
  for (let step = 0; step < 30; step++) {
    for (let i = 0; i < rest.length; i += 2) {
      surface.deformed[i] = rest[i] + step * 0.5
      surface.deformed[i + 1] = rest[i + 1] - step
    }
    // A deliberately unrelated driver proves that the final surface is authoritative.
    writeAnime25DAttachmentTransform(attachment, frame(-0.9), matrix)
    const actual = transform(matrix, attachment.x, attachment.y)
    assert.ok(Math.abs(actual.x - (800 - attachment.y + step)) < 1e-4)
    assert.ok(Math.abs(actual.y - (attachment.x + step * 0.5 - 90)) < 1e-4)
    assert.ok(Math.abs(Math.hypot(matrix[0], matrix[1]) - 1) < 1e-6)
  }
})

test('ordinary neck root takes torso yaw while the head end remains free', () => {
  const binding = hosts[1].secondaryDeformation
  assert.equal(binding.torsoShellMode, 'neck')
  const on = frame(1)
  const off = { ...on, torsoShellBlend: 0 }
  for (const y of [on.neckFollowTop, anchors.neckBottom]) {
    const a = { x: anchors.neckPivot.x, y }
    const b = { ...a }
    deformAnime25DSecondaryPoint(a, a.x, y, 0, binding, on)
    deformAnime25DSecondaryPoint(b, b.x, y, 0, binding, off)
    if (y === anchors.neckBottom) assert.ok(a.x - b.x > 10)
    else assert.ok(Math.abs(a.x - b.x) < 1e-8)
  }
})

function layer(
  role: string,
  group: 'head' | 'body',
  x: number,
  y: number,
  w: number,
  h: number,
): Anime25DPlaybackLayer {
  return {
    name: role,
    role,
    group,
    x,
    y,
    w,
    h,
    depth: 1,
    phys: null,
    fade: null,
    side: null,
    strands: [],
    atlas: { x: 0, y: 0, w: 1, h: 1 },
  }
}
function host(source: Anime25DPlaybackLayer) {
  return {
    source,
    secondaryDeformation: createAnime25DSecondaryDeformationBinding({
      source,
      baseRole: source.role,
      shaderGlobalTransform: false,
      collarContact: false,
      frontHair: false,
      frontHairParallaxScale: null,
      chestWeights: null,
      bangWeights: null,
      strandWeights: null,
      alongStrand: null,
      springs: null,
      shellMode: anime25DShellModeForLayer(source),
      torsoShellMode: anime25DTorsoShellModeForLayer(source),
    }),
  }
}
function transform(m: Float32Array, x: number, y: number) {
  return { x: m[0] * x + m[3] * y + m[6], y: m[1] * x + m[4] * y + m[7] }
}
function frame(
  yaw: number,
  roll = 0,
  breath = 0,
  pitch = 0,
): Anime25DSecondaryDeformationFrame {
  const rotation = { active: false, yawCosine: 1, yawSine: 0 }
  stepAnime25DTorsoShellRotation({ value: yaw * 0.45, velocity: 0 }, yaw, 0, 0, rotation)
  const headRotation = { ...rotation, pitchCosine: 1, pitchSine: 0 }
  writeAnime25DShellRotation(yaw, pitch, headRotation)
  const top = anchors.face.y1 + anchors.faceScale * 5
  return {
    expression: { ...IDENTITY_DRIVER, headYaw: yaw, headPitch: pitch },
    faceScale: anchors.faceScale,
    headAngleY: pitch,
    headRotationCosine: Math.cos(roll),
    headRotationSine: Math.sin(roll),
    neckPivotX: anchors.neckPivot.x,
    neckPivotY: anchors.neckPivot.y,
    neckBottom: anchors.neckBottom,
    neckFollowTop: top,
    neckFollowSpan: anchors.neckBottom - top,
    faceCenterY: anchors.face.cy,
    bodyBreathOffset: breath * 2,
    headBreathOffset: breath,
    specialHeadOffset: 0,
    highCollar: false,
    breath,
    armAngleL: 0,
    armAngleR: 0,
    armDrapeL: 0,
    armDrapeR: 0,
    chestCenterX: chest.centerX,
    chestRegionCenterY: chest.centerY,
    chestMotionCenterY: chest.centerY,
    chestRadiusY: chest.radiusY,
    inverseChestRadiusX: 1 / chest.radiusX,
    inverseChestRadiusY: 1 / chest.radiusY,
    chestOffsetX: 0,
    chestOffsetY: 0,
    chestField: resolveChestSpatialField(chest),
    chestVolumeScale: 1,
    shellProfile: shell,
    shellBlend: shell.blend,
    shellActivation: 1,
    shellRotation: headRotation,
    torsoProfile: shell.torso,
    torsoChestShape: null,
    torsoShellBlend: shell.blend * shell.torso.blend,
    torsoNeckOffsetX: 0,
    bodyRotationCosine: 1,
    bodyRotationSine: 0,
    torsoShellRotation: rotation,
  }
}

test('125 combined poses keep the neck mesh unfolded and its lower join near the garment', () => {
  const neckBinding = hosts[1].secondaryDeformation
  const bodyBinding = hosts[2].secondaryDeformation
  const at = (
    x: number,
    y: number,
    binding: typeof neckBinding,
    pose: Anime25DSecondaryDeformationFrame,
  ) => {
    const point = { x, y }
    deformAnime25DSecondaryPoint(point, x, y, 0, binding, pose)
    assert.ok(Number.isFinite(point.x) && Number.isFinite(point.y))
    return point
  }
  for (const yaw of [-1, -0.5, 0, 0.5, 1]) {
    for (const pitch of [-1, -0.5, 0, 0.5, 1]) {
      for (const roll of [-0.35, -0.175, 0, 0.175, 0.35]) {
        const pose = frame(yaw, roll, 0.5, pitch)
        for (let row = 0; row < 10; row++) {
          for (let column = 0; column < 6; column++) {
            const x = neck.x + (column * neck.w) / 6
            const y = neck.y + (row * neck.h) / 10
            const a = at(x, y, neckBinding, pose)
            const b = at(x + neck.w / 6, y, neckBinding, pose)
            const c = at(x, y + neck.h / 10, neckBinding, pose)
            const area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
            assert.ok(area > 0, `folded neck at ${yaw},${pitch},${roll}`)
          }
        }
        for (const x of [
          neck.x + neck.w * 0.25,
          anchors.neckPivot.x,
          neck.x + neck.w * 0.75,
        ]) {
          const y = anchors.neckBottom - 10
          const a = at(x, y, neckBinding, pose)
          const b = at(x, y, bodyBinding, pose)
          assert.ok(
            Math.hypot(a.x - b.x, a.y - b.y) < neck.w * 0.04,
            `join drift at ${yaw},${pitch},${roll}: ${Math.hypot(a.x - b.x, a.y - b.y)}`,
          )
        }
      }
    }
  }
})
