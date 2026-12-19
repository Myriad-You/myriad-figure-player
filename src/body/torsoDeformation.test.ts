import type { Anime25DChestProfile, Anime25DTorsoShellProfile } from '../package/types'
import assert from 'node:assert/strict'
import test from 'node:test'
import {
  anime25DSleeveAnchorX,
  anime25DTorsoNeckOffsetX,
  anime25DTorsoShellModeForLayer,
  anime25DTorsoShellOffsetX,
  anime25DTorsoYawFollow,
  deformAnime25DTorsoShellPoint,
  figureFrontDepth,
  figureShellProfile,
  figureSleeveOffsetX,
  resolveAnime25DTorsoChestShape,
  stepAnime25DTorsoShellRotation,
} from './torsoDeformation'

const profile: Anime25DTorsoShellProfile = {
  enabled: true,
  blend: 0.5,
  centerX: 384,
  radiusX: 292.6,
  radiusZ: 169.4,
}

test('a directed torso does not repeat authority or response filtering; automatic follow stays alive underneath', () => {
  const state = { value: 0, velocity: 0 }
  const rotation = { active: false, yawCosine: 1, yawSine: 0 }
  for (let i = 0; i < 120; i++) stepAnime25DTorsoShellRotation(state, -1, 0, 1 / 120, rotation, 1, 0.8, 1)
  assert.ok(Math.abs(state.value + 0.45) < 0.0001, 'the spring belongs only to natural following')
  assert.equal(rotation.yawSine, Math.sin(0.8 * 0.45))
  const natural = state.value
  const authority = 0.5
  stepAnime25DTorsoShellRotation(state, -1, 0, 0, rotation, 1, 0.8 * authority, authority)
  assert.equal(state.value, natural)
  assert.equal(rotation.yawSine, Math.sin(natural * (1 - authority) + 0.8 * authority * 0.45))
  stepAnime25DTorsoShellRotation(state, -1, 0, 0, rotation, 1, 0, 0)
  assert.equal(rotation.yawSine, Math.sin(natural))
  // Already-filtered explicit turns reach geometry without another ~400ms follow.
  stepAnime25DTorsoShellRotation(state, -1, 0, 0, rotation, 1, -0.7, 1)
  assert.equal(rotation.yawSine, Math.sin(-0.7 * 0.45))
})

test('short turns retain more motion than the fork filter without exceeding the authored target', () => {
  const state = { value: 0, velocity: 0 }
  const rotation = { active: false, yawCosine: 1, yawSine: 0 }
  let previousFilter = 0
  let reached = 0
  for (let i = 1; i <= 120; i++) {
    previousFilter += (0.45 - previousFilter) * (2.5 / 120)
    stepAnime25DTorsoShellRotation(state, 1, 0, 1 / 120, rotation)
    assert.ok(state.value >= 0 && state.value <= 0.45 + 1e-12)
    if (i === 24) assert.ok(state.value > previousFilter * 1.6)
    if (!reached && state.value >= 0.45 * 0.95) reached = i / 120
  }
  assert.ok(reached > 0 && reached <= 0.4)
})

test('torso reversals preserve velocity and constant-target integration agrees across rates', () => {
  const run = (fps: number) => {
    const state = { value: 0, velocity: 0 }
    const rotation = { active: false, yawCosine: 1, yawSine: 0 }
    for (const goal of [1, -1, 0.5, 0]) {
      for (let i = 0; i < fps / 5; i++) stepAnime25DTorsoShellRotation(state, goal, 0, 1 / fps, rotation)
    }
    return state
  }
  const reference = run(120)
  for (const fps of [30, 60]) {
    const state = run(fps)
    assert.ok(Math.abs(state.value - reference.value) < 1e-12)
    assert.ok(Math.abs(state.velocity - reference.velocity) < 1e-12)
  }
  const state = { value: 0, velocity: 0 }
  const rotation = { active: false, yawCosine: 1, yawSine: 0 }
  stepAnime25DTorsoShellRotation(state, 1, 0, 0.1, rotation)
  const before = { ...state }
  stepAnime25DTorsoShellRotation(state, -1, 0, 1e-7, rotation)
  assert.ok(state.value > before.value, 'existing velocity is not discarded at reversal')
  assert.ok(Math.abs(state.velocity - before.velocity) < 0.0001)
  const retained = { ...state }
  for (const dt of [0, -1, Number.NaN, Number.POSITIVE_INFINITY]) stepAnime25DTorsoShellRotation(state, 1, 0, dt, rotation)
  assert.deepEqual(state, retained)
})

const chestProfile: Anime25DChestProfile = {
  version: 2,
  enabled: true,
  source: 'ai-vision',
  centerX: 384,
  centerY: 612.5,
  radiusX: 140,
  radiusY: 90,
  visibleScale: 0.8,
  motionScale: 1.1,
  frequencyScale: 0.94,
  supportScale: 0.2,
  garmentMotionScale: 1,
  confidence: 0.9,
}

test('binds body garments fully and both split-collar layers through one field', () => {
  for (const role of ['topwear', 'bottomwear'] as const) {
    const source = { group: 'body' as const, role }
    assert.equal(anime25DTorsoShellModeForLayer(source), 'full')
  }
  for (const role of ['collar-front', 'collar-back'] as const) {
    const source = { group: 'body' as const, role }
    assert.equal(anime25DTorsoShellModeForLayer(source), 'collar')
  }
  const sleeve = { group: 'body' as const, role: 'handwear' }
  assert.equal(anime25DTorsoShellModeForLayer(sleeve), 'sleeve')
  assert.equal(
    anime25DTorsoShellModeForLayer({ group: 'body', role: 'neck' }),
    'neck',
  )
  for (const source of [
    { group: 'body', role: 'neckwear' },
    { group: 'head', role: 'topwear' },
  ] as const) {
    assert.equal(anime25DTorsoShellModeForLayer(source), null)
  }
})

test('retains the fork target while giving torso follow a continuous exact response', () => {
  const state = { value: 0, velocity: 0 }
  const rotation = { active: false, yawCosine: 1, yawSine: 0 }
  stepAnime25DTorsoShellRotation(state, 1, 0, 0.05, rotation)
  const expectedYaw = 0.45 * (1 - (1 + 12 * 0.05) * Math.exp(-12 * 0.05))
  assert.ok(Math.abs(state.value - expectedYaw) < 1e-12)
  assert.equal(rotation.active, true)
  assert.equal(rotation.yawCosine, Math.cos(state.value))
  assert.equal(rotation.yawSine, Math.sin(state.value))

  stepAnime25DTorsoShellRotation(state, 1, -0.5, 0, rotation)
  assert.ok(Math.abs(state.value - expectedYaw) < 1e-12)
})

test('the per-model follow scales the head share and leaves the body alone', () => {
  const stepped = (
    headYaw: number,
    body: number,
    yawFollowScale?: number,
  ): number => {
    const state = { value: 0, velocity: 0 }
    const rotation = { active: false, yawCosine: 1, yawSine: 0 }
    stepAnime25DTorsoShellRotation(
      state,
      headYaw,
      body,
      0.05,
      rotation,
      yawFollowScale,
    )
    return state.value
  }
  assert.ok(Math.abs(stepped(1, 0, 0.5) - stepped(1, 0) * 0.5) < 1e-12)
  assert.equal(stepped(1, 0, 0), 0)
  assert.equal(stepped(0, 1, 0), stepped(0, 1))
  assert.equal(stepped(0, 1, 0.25), stepped(0, 1))
})

test('a manifest with no authored follow, or a bad one, turns fully', () => {
  const full = (() => {
    const state = { value: 0, velocity: 0 }
    stepAnime25DTorsoShellRotation(state, 1, 0, 0.05, {
      active: false,
      yawCosine: 1,
      yawSine: 0,
    })
    return state.value
  })()
  for (const scale of [undefined, Number.NaN, Number.POSITIVE_INFINITY, 4, 1]) {
    const state = { value: 0, velocity: 0 }
    stepAnime25DTorsoShellRotation(
      state,
      1,
      0,
      0.05,
      { active: false, yawCosine: 1, yawSine: 0 },
      scale,
    )
    assert.equal(state.value, full, `${scale}`)
  }
  const negative = { value: 0, velocity: 0 }
  stepAnime25DTorsoShellRotation(
    negative,
    1,
    0,
    0.05,
    { active: false, yawCosine: 1, yawSine: 0 },
    -2,
  )
  assert.equal(negative.value, 0)
})

test('keeps the frontal pose exact and matches the fork cylinder projection', () => {
  const chestShape = resolveAnime25DTorsoChestShape(chestProfile)
  assert.ok(chestShape)
  const neutral = { x: 417.25, y: 612.5 }
  deformAnime25DTorsoShellPoint(
    neutral,
    profile,
    { active: true, yawCosine: 1, yawSine: 0 },
    0.25,
    chestShape,
  )
  assert.deepEqual(neutral, { x: 417.25, y: 612.5 })

  const yaw = 0.31
  const turned = { x: 521.4, y: 731.2 }
  const expectedX = forkTorsoProjectionX(turned.x, yaw, 0.25)
  deformAnime25DTorsoShellPoint(
    turned,
    profile,
    {
      active: true,
      yawCosine: Math.cos(yaw),
      yawSine: Math.sin(yaw),
    },
    0.25,
  )
  assert.equal(turned.x, expectedX)
  assert.equal(turned.y, 731.2)
})

test('adds bounded paired chest volume and near-side silhouette only while turning', () => {
  const softShape = resolveAnime25DTorsoChestShape(chestProfile)
  const structuredShape = resolveAnime25DTorsoChestShape({
    ...chestProfile,
    garmentMotionScale: 0,
  })
  assert.ok(softShape)
  assert.ok(structuredShape)
  const yaw = 0.31
  const rightX = chestProfile.centerX + chestProfile.radiusX * 0.58
  const leftX = chestProfile.centerX - chestProfile.radiusX * 0.58
  const baseRight = projectedX(rightX, chestProfile.centerY, yaw, null)
  const baseLeft = projectedX(leftX, chestProfile.centerY, yaw, null)
  const softRight = projectedX(rightX, chestProfile.centerY, yaw, softShape)
  const softLeft = projectedX(leftX, chestProfile.centerY, yaw, softShape)
  const structuredRight = projectedX(
    rightX,
    chestProfile.centerY,
    yaw,
    structuredShape,
  )
  const rightGain = softRight - baseRight
  const leftGain = softLeft - baseLeft

  assert.ok(rightGain > leftGain)
  assert.ok(leftGain > 0)
  assert.ok(softRight - baseRight > structuredRight - baseRight)
  assert.equal(
    projectedX(
      rightX,
      chestProfile.centerY + chestProfile.radiusY * 2,
      yaw,
      softShape,
    ),
    projectedX(
      rightX,
      chestProfile.centerY + chestProfile.radiusY * 2,
      yaw,
      null,
    ),
  )
  assert.equal(
    resolveAnime25DTorsoChestShape({ ...chestProfile, enabled: false }),
    null,
  )
})

test('stays finite outside the fitted torso silhouette', () => {
  const rotation = {
    active: true,
    yawCosine: Math.cos(-0.8),
    yawSine: Math.sin(-0.8),
  }
  for (const x of [-2_000, 0, 384, 768, 2_000]) {
    const point = { x, y: 820 }
    deformAnime25DTorsoShellPoint(point, profile, rotation, 0.25)
    assert.equal(Number.isFinite(point.x), true)
    assert.equal(point.y, 820)
  }
})

test('uses the same geometry weight to suppress dynamic and yaw chest volume', () => {
  const geometryShape = resolveAnime25DTorsoChestShape({
    ...chestProfile,
    source: 'geometry-fallback',
  })
  assert.ok(geometryShape)
  const yaw = 0.31
  const x = chestProfile.centerX + chestProfile.radiusX * 0.58
  const base = projectedX(x, chestProfile.centerY, yaw, null)
  const suppressed = { x, y: chestProfile.centerY }
  deformAnime25DTorsoShellPoint(
    suppressed,
    profile,
    {
      active: true,
      yawCosine: Math.cos(yaw),
      yawSine: Math.sin(yaw),
    },
    0.25,
    geometryShape,
    0,
  )
  assert.equal(suppressed.x, base)
})

test('breathing modulates only projected depth and preserves frontal identity', () => {
  const shape = resolveAnime25DTorsoChestShape(chestProfile)
  assert.ok(shape)
  const x = chestProfile.centerX + chestProfile.radiusX * 0.58
  const yaw = 0.31
  const quiet = { x, y: chestProfile.centerY }
  const inhale = { ...quiet }
  const frontal = { ...quiet }
  const rotation = {
    active: true,
    yawCosine: Math.cos(yaw),
    yawSine: Math.sin(yaw),
  }
  deformAnime25DTorsoShellPoint(quiet, profile, rotation, 0.25, shape, 1, 1)
  deformAnime25DTorsoShellPoint(inhale, profile, rotation, 0.25, shape, 1, 1.04)
  deformAnime25DTorsoShellPoint(
    frontal,
    profile,
    { active: true, yawCosine: 1, yawSine: 0 },
    0.25,
    shape,
    1,
    1.04,
  )
  assert.notEqual(inhale.x, quiet.x)
  assert.equal(frontal.x, x)
})

function forkTorsoProjectionX(x: number, yaw: number, blend: number): number {
  const localX = x - profile.centerX
  const normalizedX = localX / profile.radiusX
  const z =
    Math.sqrt(Math.max(0, 1 - Math.min(1, normalizedX * normalizedX))) *
    profile.radiusZ
  const rotatedX = localX * Math.cos(yaw) + z * Math.sin(yaw)
  const rotatedZ = -localX * Math.sin(yaw) + z * Math.cos(yaw)
  const focalLength = profile.radiusZ * 6
  const rotatedScale = focalLength / Math.max(1, focalLength - rotatedZ * 0.5)
  const restScale = focalLength / Math.max(1, focalLength - z * 0.5)
  return x + (rotatedX * rotatedScale - localX * restScale) * blend
}

function projectedX(
  x: number,
  y: number,
  yaw: number,
  chestShape: ReturnType<typeof resolveAnime25DTorsoChestShape>,
): number {
  const point = { x, y }
  deformAnime25DTorsoShellPoint(
    point,
    profile,
    {
      active: true,
      yawCosine: Math.cos(yaw),
      yawSine: Math.sin(yaw),
    },
    0.25,
    chestShape,
  )
  return point.x
}

const SLEEVE_TORSO = {
  enabled: true,
  blend: 0.5,
  centerX: 117,
  radiusX: 92,
  radiusZ: 54,
}

function sleeveCarry(normalizedX: number, yawRadians: number): number {
  const anchorX = SLEEVE_TORSO.centerX + normalizedX * SLEEVE_TORSO.radiusX
  return anime25DTorsoShellOffsetX(
    anime25DSleeveAnchorX(anchorX, SLEEVE_TORSO),
    SLEEVE_TORSO,
    {
      active: yawRadians !== 0,
      yawCosine: Math.cos(yawRadians),
      yawSine: Math.sin(yawRadians),
    },
    0.5,
  )
}

test('a sleeve drawn past the body silhouette is not dragged against it', () => {
  for (const yaw of [0.2, 0.45, 0.6]) {
    const garment = anime25DTorsoShellOffsetX(
      SLEEVE_TORSO.centerX - 0.5 * SLEEVE_TORSO.radiusX,
      SLEEVE_TORSO,
      { active: true, yawCosine: Math.cos(yaw), yawSine: Math.sin(yaw) },
      0.5,
    )
    assert.ok(garment > 0)
    for (const normalizedX of [-1.5, -1.25, -0.9]) {
      assert.ok(sleeveCarry(normalizedX, yaw) > 0, `${normalizedX} @ ${yaw}`)
    }
    for (const normalizedX of [0.9, 1.25, 1.5]) {
      const carry = sleeveCarry(normalizedX, yaw)
      assert.ok(carry > -0.05 * garment, `${normalizedX} @ ${yaw}: ${carry}`)
    }
  }
})

test('how far out a sleeve is drawn stops mattering past the shoulder', () => {
  for (const side of [-1, 1]) {
    const shoulder = sleeveCarry(side * 0.8, 0.45)
    for (const normalizedX of [0.9, 1, 1.25, 1.5, 3]) {
      assert.ok(
        Math.abs(sleeveCarry(side * normalizedX, 0.45) - shoulder) < 1e-9,
        `${side * normalizedX}`,
      )
    }
  }
})

test('a sleeve drawn on the body reads the turn where it is drawn', () => {
  for (const normalizedX of [-0.8, -0.62, -0.3, 0.3, 0.62, 0.8]) {
    const anchorX = SLEEVE_TORSO.centerX + normalizedX * SLEEVE_TORSO.radiusX
    assert.ok(Math.abs(anime25DSleeveAnchorX(anchorX, SLEEVE_TORSO) - anchorX) < 1e-9)
  }
  assert.ok(sleeveCarry(-0.3, 0.45) > sleeveCarry(-0.8, 0.45))
})

test('the compiled follow and the audition are one value, not two', () => {
  assert.equal(anime25DTorsoYawFollow({ yawFollowScale: 0.5 }, 0.5), 0.25)
  assert.equal(anime25DTorsoYawFollow({}, 1), 1)
  assert.equal(anime25DTorsoYawFollow({}, 0.4), 0.4)
  // With torsoFollow left at 1, the compiled value governs alone.
  assert.equal(anime25DTorsoYawFollow({ yawFollowScale: 0.6 }, 1), 0.6)
  for (const authored of [Number.NaN, undefined, 4, -1]) {
    for (const torsoFollow of [Number.NaN, Number.POSITIVE_INFINITY, 4, -1]) {
      const follow = anime25DTorsoYawFollow({ yawFollowScale: authored }, torsoFollow)
      assert.ok(follow >= 0 && follow <= 1, `${authored} ${torsoFollow}: ${follow}`)
    }
  }
})

test("a figure's trunk turns deep while its neck stays near the axis; its sleeve lies on it over the body and is the arm's column beyond", () => {
  const shell = { version: 1, source: 'anchor-derived', enabled: true, blend: 0.5, torso: profile } as never
  const figure = figureShellProfile(shell).torso
  assert.ok(figure.radiusZ > profile.radiusZ, 'deeper than the face-derived guess')
  const turned = { active: true, yawCosine: Math.cos(0.5), yawSine: Math.sin(0.5) }
  const front = anime25DTorsoShellOffsetX(figure.centerX, figure, turned, 1)
  const neck = anime25DTorsoNeckOffsetX(figure.centerX, figure, turned, 1)
  assert.ok(neck > 0 && neck < front * 0.5, `neck ${neck} of the chest's ${front}`)
  // A bust profile carries the neck as far as its front.
  assert.equal(anime25DTorsoNeckOffsetX(profile.centerX, profile, turned, 1), anime25DTorsoShellOffsetX(profile.centerX, profile, turned, 1))
  // What the arm's own column gives this point (figureColumns), here a made-up amount.
  const column = 7
  // Over the body the sleeve lies on the surface under it: their seam holds.
  const over = figure.centerX - figure.radiusX * 0.5
  assert.equal(figureSleeveOffsetX(over, column, figure, turned, 1), anime25DTorsoShellOffsetX(over, figure, turned, 1))
  // Clear of the body it is the column, nothing of the trunk's.
  const clear = figure.centerX - figure.radiusX * 1.4
  assert.equal(figureSleeveOffsetX(clear, column, figure, turned, 1), column)
  // And in between it lets go without a step.
  let previous = figureSleeveOffsetX(over, column, figure, turned, 1)
  for (let k = 0.5; k <= 1.4; k += 0.0005) {
    const offset = figureSleeveOffsetX(figure.centerX - figure.radiusX * k, column, figure, turned, 1)
    assert.ok(Math.abs(offset - previous) < front * 0.05, `step at ${k.toFixed(4)}`)
    previous = offset
  }
  // Drawn behind the body's clothing, it is held to the body only on the side turned toward the viewer (here
  // the picture's left, the body's front drawing away from it); on the far side the front comes over it.
  const nearArm = figure.centerX - figure.radiusX
  const farArm = figure.centerX + figure.radiusX
  assert.equal(figureSleeveOffsetX(over, column, figure, turned, 1, 1, nearArm), anime25DTorsoShellOffsetX(over, figure, turned, 1))
  const far = figure.centerX + figure.radiusX * 0.5
  assert.equal(figureSleeveOffsetX(far, column, figure, turned, 1, 1, farArm), column)
  assert.notEqual(figureSleeveOffsetX(far, column, figure, turned, 1), column)
  // The whole arm by the side it is on: where its sleeve reaches across the body's middle, nothing tears.
  for (const arm of [nearArm, farArm]) {
    const left = figureSleeveOffsetX(figure.centerX - 5, column, figure, turned, 1, 1, arm)
    const right = figureSleeveOffsetX(figure.centerX + 5, column, figure, turned, 1, 1, arm)
    assert.ok(Math.abs(right - left) < 5, `${left} ${right}`)
  }
  // And it comes in with the turn: turning through the front, a point of the far sleeve does not snap.
  let last = 0
  for (let yaw = -0.1; yaw <= 0.1; yaw += 0.002) {
    const rotation = { active: true, yawCosine: Math.cos(yaw), yawSine: Math.sin(yaw) }
    const own = (far - figure.centerX) * (Math.cos(yaw) - 1)
    const now = figureSleeveOffsetX(far, own, figure, rotation, 1, 1, farArm)
    if (yaw > -0.1) assert.ok(Math.abs(now - last) < figure.radiusX * 0.004, `at ${yaw.toFixed(3)}: ${now - last}`)
    last = now
  }
})

test("a figure's cylinder does not fold the clothing at its far edge; a bust's is the circle it was", () => {
  const shell = { version: 1, source: 'anchor-derived', enabled: true, blend: 0.5, torso: profile } as never
  const figure = figureShellProfile(shell).torso
  // The most a figure's torso is turned.
  const turned = { active: true, yawCosine: Math.cos(0.45), yawSine: Math.sin(0.45) }
  let last = -Infinity
  for (let k = -1.3; k <= 1.3; k += 0.002) {
    const x = figure.centerX + figure.radiusX * k
    const placed = x + anime25DTorsoShellOffsetX(x, figure, turned, 1)
    assert.ok(placed > last, `folded at ${k.toFixed(3)}`)
    last = placed
  }
  // Away from its edges it is the same round front.
  const middle = figure.centerX + figure.radiusX * 0.3
  const round = Math.sqrt(1 - 0.09) * figure.radiusZ
  const expected = figure.radiusX * 0.3 * turned.yawCosine + round * turned.yawSine
  assert.ok(Math.abs(middle + anime25DTorsoShellOffsetX(middle, figure, turned, 1) - figure.centerX - expected) < figure.radiusX * 0.05)
  // A bust's profile (no neck depth of its own) keeps its circle to the edge: nothing past it has any depth,
  // where the same profile as a figure's still stands a little out there.
  const edge = profile.centerX + profile.radiusX * 1.05
  assert.ok(anime25DTorsoShellOffsetX(edge, profile, turned, 1) < anime25DTorsoShellOffsetX(edge, { ...profile, neckDepth: 0.25 }, turned, 1))
})

test("a figure's front comes out from the neck's depth at the neck's foot to the whole trunk's at the chest", () => {
  const shell = { version: 1, source: 'anchor-derived', enabled: true, blend: 0.5, torso: profile } as never
  const figure = figureShellProfile(shell).torso
  const neckBottom = 700
  const chest = 900
  const turned = { active: true, yawCosine: Math.cos(0.45), yawSine: Math.sin(0.45) }
  const at = (y: number) => figureFrontDepth(figure, y, neckBottom, chest)
  assert.equal(at(600), figure.neckDepth)
  assert.equal(at(neckBottom), figure.neckDepth)
  assert.equal(at(chest), 1)
  assert.equal(at(1400), 1)
  assert.ok(at(750) > at(neckBottom) && at(750) < at(850) && at(850) < 1)
  // At its foot the collar round the neck goes with the neck, and the head on it.
  const point = { x: figure.centerX, y: neckBottom }
  deformAnime25DTorsoShellPoint(point, figure, turned, 1, null, 1, 1, at(neckBottom))
  const neck = anime25DTorsoNeckOffsetX(figure.centerX, figure, turned, 1)
  assert.ok(Math.abs(point.x - figure.centerX - neck) < 1e-6, `${point.x - figure.centerX} vs ${neck}`)
  // A bust's front is the same depth all the way down.
  assert.equal(figureFrontDepth(profile, neckBottom, neckBottom, chest), 1)
})
