import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DPlaybackLayer } from '../package/types'
import type { SpeechMouthMaterial } from './mouthTransition'
import assert from 'node:assert/strict'
import test from 'node:test'
import {
  DEFAULT_FRONT_HAIR_SWAY,
  DEFAULT_REAR_HAIR_SWAY,
  IDENTITY_DRIVER,
  sanitizeDriverPatch,
  WORKBENCH_DRIVER,
} from '../motion/driver'
import {
  compileAnime25DMouthMorphSources,
  createAnime25DOpacityFrame,
  fadeOpacityFromFrame,
  resolveMouthMorph,
  shouldDeformLayer,
  writeAnime25DOpacityFrame,
} from './mouthRuntime'

test('uses restrained front and rear hair sway defaults', () => {
  assert.equal(DEFAULT_FRONT_HAIR_SWAY, 1)
  assert.equal(DEFAULT_REAR_HAIR_SWAY, 0.5)
  assert.equal(IDENTITY_DRIVER.fhAmp, 1)
  assert.equal(IDENTITY_DRIVER.rearHairSway, 0.5)
})

test('skips invisible expression uploads while preserving authored eye-white state', () => {
  assert.equal(shouldDeformLayer({ name: 'eye-dizzy-left' }, 0), false)
  assert.equal(shouldDeformLayer({ name: 'mouth-maniac' }, 0.003), false)
  assert.equal(shouldDeformLayer({ name: 'eye-dizzy-left' }, 0.004), true)
  assert.equal(shouldDeformLayer({ name: 'eyewhite-left' }, 0), true)
})

test('a portrait comes around with its head fully until told otherwise', () => {
  assert.equal(IDENTITY_DRIVER.torsoFollow, 1)
  assert.equal(WORKBENCH_DRIVER.torsoFollow, 1)
  assert.equal(sanitizeDriverPatch({ torsoFollow: 4 }).torsoFollow, 1)
  assert.equal(sanitizeDriverPatch({ torsoFollow: -1 }).torsoFollow, 0)
  assert.equal(sanitizeDriverPatch({ torsoFollow: 0.4 }).torsoFollow, 0.4)
})

test('clamps all external driver writes at the runtime boundary', () => {
  const patch = sanitizeDriverPatch({
    headYaw: 99,
    jaw: -2,
    armPos: 8,
    bust: Number.NaN,
    talking: true,
  })
  assert.equal(patch.headYaw, 1)
  assert.equal(patch.jaw, 0)
  assert.equal(patch.armPos, 1)
  assert.equal(patch.bust, undefined)
  assert.equal(patch.talking, true)
})

test('precompiled mouth sources retain the first authored variant', () => {
  const closed = {
    fade: 'mouthClose',
    name: 'closed-first',
  } as Anime25DPlaybackLayer
  const duplicate = {
    fade: 'mouthClose',
    name: 'closed-second',
  } as Anime25DPlaybackLayer
  const ordinary = {
    fade: 'mouthOpen',
    name: 'ordinary',
  } as Anime25DPlaybackLayer
  const sources = compileAnime25DMouthMorphSources([
    closed,
    duplicate,
    ordinary,
  ])

  assert.equal(sources.closed, closed)
  assert.equal(sources.ordinary, ordinary)
  assert.equal(sources.wide, undefined)
})

test('a speaking mouth opens from a parted slit instead of popping to full height', () => {
  // A smiling closed line whose drawn curve is 26px tall, and a 34px open mouth.
  const closed = { fade: 'mouthClose', x: 500, y: 564, w: 74, h: 26 } as Anime25DPlaybackLayer
  const open = { fade: 'mouthOpen', x: 515, y: 561, w: 44, h: 34 } as Anime25DPlaybackLayer
  const sources = compileAnime25DMouthMorphSources([closed, open])
  const mouth = { x0: 502, y0: 566, x1: 571, y1: 587, cx: 537, cy: 578 }
  const face = { x0: 347, y0: 225, x1: 688, y1: 646, cx: 521, cy: 416 }
  const morph = {
    centerX: 0, centerY: 0, width: 1, height: 1, openMix: 0, wide: 0, round: 0, narrow: 0,
    openCenterY: 0, openHeight: 1,
  }
  const sample = (jaw: number) => {
    resolveMouthMorph(sources, { ...IDENTITY_DRIVER, jaw }, mouth, face, morph)
    return { ...morph }
  }
  const rest = sample(0)
  assert.equal(rest.height, closed.h, 'the closed line keeps its drawn size')
  assert.equal(rest.centerY, closed.y + closed.h / 2)
  // Where speech first swaps the closed line for open art.
  const parted = sample(0.12)
  assert.ok(parted.openHeight < open.h * 0.3, `${parted.openHeight}`)
  assert.ok(parted.height > closed.h * 0.9, 'the drawn closed line is not squashed')
  const closedCenterY = closed.y + closed.h / 2
  let previous = parted.openHeight
  for (let step = 13; step <= 100; step++) {
    const next = sample(step / 100)
    assert.ok(next.openHeight >= previous - 1e-9, 'opening never shrinks as the mouth opens')
    assert.ok(next.openHeight - previous < 1.2, 'no single step pops the opening')
    // The upper lip stays by the closed line; the jaw carries the opening down.
    const upperLip = next.openCenterY - next.openHeight / 2
    assert.ok(upperLip >= closed.y - 2 && upperLip <= closedCenterY, `${upperLip}`)
    previous = next.openHeight
  }
  // Fully open, the speaking art is exactly where it is drawn.
  const full = sample(1)
  assert.ok(Math.abs(full.openHeight - full.height) < 1e-9)
  assert.ok(Math.abs(full.openCenterY - full.centerY) < 1e-9)
})

test('a shape is as wide as it is drawn from the moment the lips part, not from a wide-open jaw', () => {
  const layer = (fade: string, x: number, w: number, h: number) => ({ fade, x, y: 564, w, h }) as Anime25DPlaybackLayer
  const closed = layer('mouthClose', 500, 70, 24)
  const drawn = { mouthWide: layer('mouthWide', 496, 80, 19), mouthRound: layer('mouthRound', 522, 29, 39), mouthNarrow: layer('mouthNarrow', 512, 46, 16) }
  const sources = compileAnime25DMouthMorphSources([closed, layer('mouthOpen', 514, 42, 31), ...Object.values(drawn)])
  const mouth = { x0: 502, y0: 566, x1: 571, y1: 587, cx: 537, cy: 578 }
  const face = { x0: 347, y0: 225, x1: 688, y1: 646, cx: 521, cy: 416 }
  const morph = {
    centerX: 0, centerY: 0, width: 1, height: 1, openMix: 0, wide: 0, round: 0, narrow: 0,
    openCenterY: 0, openHeight: 1,
  }
  const sample = (change: Partial<typeof IDENTITY_DRIVER>) => {
    resolveMouthMorph(sources, { ...IDENTITY_DRIVER, ...change }, mouth, face, morph)
    return { ...morph }
  }
  for (const [shape, { x, w }] of Object.entries(drawn)) {
    assert.equal(sample({ [shape]: 1 }).width, closed.w, `${shape}: shut lips are as drawn`)
    let last = closed.w
    for (let step = 1; step <= 100; step++) {
      const { width, centerX } = sample({ [shape]: 1, jaw: step / 100 })
      // (Past the first parting it no longer goes with the jaw at all.)
      if (step >= 18) {
        assert.ok(Math.abs(width - w) < 0.05 && Math.abs(centerX - x - w / 2) < 0.05, `${shape} ${step}: ${width} at ${centerX}`)
      }
      assert.ok(w > closed.w ? width >= last - 1e-9 : width <= last + 1e-9, `${shape} ${step}: ${width} after ${last}`)
      last = width
    }
    // The jaw still says how high it is.
    assert.ok(sample({ [shape]: 1, jaw: 0.2 }).openHeight < sample({ [shape]: 1, jaw: 0.5 }).openHeight * 0.6)
  }
  // Half a shape is half as far from a plain mouth, which goes on widening with the opening.
  const [plain, half, round] = [0, 0.5, 1].map(mouthRound => sample({ mouthRound, jaw: 0.25 }).width) as [number, number, number]
  assert.ok(Math.abs(half - (plain + round) / 2) < 0.05, `${plain} ${half} ${round}`)
  // Without a drawing of its own a shape asks nothing of the width.
  const bare = compileAnime25DMouthMorphSources([closed, layer('mouthOpen', 514, 42, 31)])
  resolveMouthMorph(bare, { ...IDENTITY_DRIVER, mouthRound: 1, jaw: 0.2 }, mouth, face, morph)
  assert.equal(morph.width, closed.w)
})

test('the closed line hands over to the parting slit instead of cutting to it', () => {
  const closed = { fade: 'mouthClose' } as Anime25DPlaybackLayer
  const open = { fade: 'mouthOpen' } as Anime25DPlaybackLayer
  const frame = createAnime25DOpacityFrame()
  const at = (jaw: number) => {
    const driver = { ...IDENTITY_DRIVER, jaw }
    writeAnime25DOpacityFrame(frame, driver, 'mouthOpen')
    return { closed: fadeOpacityFromFrame(closed, frame), open: fadeOpacityFromFrame(open, frame) }
  }
  let previous = at(0.1)
  // Just parted: the line is still there and the slit is only coming in.
  assert.ok(previous.closed > 0.9 && previous.open < 0.5, JSON.stringify(previous))
  for (let step = 11; step <= 100; step++) {
    const next = at(step / 100)
    assert.ok(next.closed <= previous.closed + 1e-12 && next.open >= previous.open - 1e-12)
    assert.ok(Math.abs(next.closed - previous.closed) < 0.12 && Math.abs(next.open - previous.open) < 0.25)
    previous = next
  }
  assert.deepEqual(at(1), { closed: 0, open: 1 })
  // Closed art is unaffected when the mouth is closed.
  writeAnime25DOpacityFrame(frame, IDENTITY_DRIVER, 'mouthClose')
  assert.equal(fadeOpacityFromFrame(closed, frame), 1)
  assert.equal(fadeOpacityFromFrame(open, frame), 0)
})

/** A layer's opacity for `driver`, as the stage's opacity frame gives it. */
function fadeOpacity(
  layer: Pick<Anime25DPlaybackLayer, 'fade' | 'side'>,
  driver: Anime25DDriver,
  material: SpeechMouthMaterial = 'mouthClose',
  share = 1,
): number {
  const frame = createAnime25DOpacityFrame()
  writeAnime25DOpacityFrame(frame, driver, material, share)
  return fadeOpacityFromFrame(layer, frame)
}

test('symbol artwork replaces both open and closed eyes without stacking', () => {
  const layer = (
    fade: 'eyeOpen' | 'eyeClose' | 'eyeDizzy' | 'eyeSqueeze' | 'eyeCry',
  ) => ({ fade, side: 'L' }) as never
  // Swapped in while her eye is shut: her open eye and the drawn one are
  // never seen together; the closed lid gives way to the drawn eye.
  for (const fade of ['eyeDizzy', 'eyeSqueeze', 'eyeCry'] as const) {
    for (let step = 0; step <= 20; step++) {
      const partway = { ...IDENTITY_DRIVER, [fade]: step / 20 }
      assert.equal(
        fadeOpacity(layer(fade), partway) * fadeOpacity(layer('eyeOpen'), partway),
        0,
        `${fade} at ${step / 20}`,
      )
    }
  }
  const shutting = { ...IDENTITY_DRIVER, eyeDizzy: 0.3 }
  assert.equal(fadeOpacity(layer('eyeDizzy'), shutting), 0)
  assert.ok(fadeOpacity(layer('eyeOpen'), shutting) < 1)
  const half = { ...IDENTITY_DRIVER, eyeDizzy: 0.5 }
  assert.equal(fadeOpacity(layer('eyeOpen'), half), 0)
  assert.ok(fadeOpacity(layer('eyeDizzy'), half) > 0)
  assert.ok(fadeOpacity(layer('eyeClose'), half) > 0)

  const dizzy = { ...IDENTITY_DRIVER, eyeDizzy: 1 }
  assert.equal(fadeOpacity(layer('eyeDizzy'), dizzy), 1)
  assert.equal(fadeOpacity(layer('eyeOpen'), dizzy), 0)
  assert.equal(fadeOpacity(layer('eyeClose'), dizzy), 0)

  const squeeze = { ...IDENTITY_DRIVER, eyeSqueeze: 1 }
  assert.equal(fadeOpacity(layer('eyeSqueeze'), squeeze), 1)
  assert.equal(fadeOpacity(layer('eyeOpen'), squeeze), 0)
  assert.equal(fadeOpacity(layer('eyeClose'), squeeze), 0)

  const cry = { ...IDENTITY_DRIVER, eyeCry: 1 }
  assert.equal(fadeOpacity(layer('eyeCry'), cry), 1)
  assert.equal(fadeOpacity(layer('eyeSqueeze'), cry), 0)
  assert.equal(fadeOpacity(layer('eyeOpen'), cry), 0)
  assert.equal(fadeOpacity(layer('eyeClose'), cry), 0)

  const cryAndSqueeze = {
    ...IDENTITY_DRIVER,
    eyeCry: 1,
    eyeSqueeze: 1,
  }
  assert.equal(fadeOpacity(layer('eyeCry'), cryAndSqueeze), 1)
  assert.equal(fadeOpacity(layer('eyeSqueeze'), cryAndSqueeze), 0)

  const both = { ...IDENTITY_DRIVER, eyeDizzy: 1, eyeSqueeze: 1 }
  assert.equal(fadeOpacity(layer('eyeDizzy'), both), 1)
  assert.equal(fadeOpacity(layer('eyeSqueeze'), both), 0)
  assert.equal(fadeOpacity(layer('eyeCry'), { ...both, eyeCry: 1 }), 0)
})

test('lovestruck accents preserve authored eyes and yield to replacement eyes', () => {
  const layer = (
    fade: 'eyeOpen' | 'lovestruckHeart' | 'lovestruckFace' | 'lovestruckDrool',
  ) => ({ fade, side: 'L' }) as never
  const lovestruck = { ...IDENTITY_DRIVER, lovestruck: 1 }
  assert.equal(fadeOpacity(layer('eyeOpen'), lovestruck), 1)
  assert.equal(fadeOpacity(layer('lovestruckHeart'), lovestruck), 1)
  assert.equal(fadeOpacity(layer('lovestruckFace'), lovestruck), 1)
  assert.equal(fadeOpacity(layer('lovestruckDrool'), lovestruck), 1)

  const blinking = { ...lovestruck, lidL: 0 }
  assert.equal(fadeOpacity(layer('lovestruckHeart'), blinking), 0)
  assert.equal(fadeOpacity(layer('lovestruckFace'), blinking), 1)

  const crying = { ...lovestruck, eyeCry: 1 }
  assert.equal(fadeOpacity(layer('lovestruckHeart'), crying), 0)
  assert.equal(fadeOpacity(layer('lovestruckFace'), crying), 0)
})

test('shows semantic accents only when replacement-eye expressions are clear', () => {
  const layer = (fade: 'angerMark' | 'speechlessSweat') =>
    ({ fade, side: null }) as never
  assert.equal(
    fadeOpacity(layer('angerMark'), { ...IDENTITY_DRIVER, anger: 1 }),
    1,
  )
  assert.equal(
    fadeOpacity(layer('speechlessSweat'), {
      ...IDENTITY_DRIVER,
      speechless: 1,
    }),
    1,
  )
  assert.equal(
    fadeOpacity(layer('speechlessSweat'), {
      ...IDENTITY_DRIVER,
      anger: 1,
      speechless: 1,
    }),
    0,
  )
  assert.equal(
    fadeOpacity(layer('angerMark'), {
      ...IDENTITY_DRIVER,
      anger: 1,
      eyeCry: 1,
    }),
    0,
  )
  assert.equal(
    fadeOpacity(layer('angerMark'), {
      ...IDENTITY_DRIVER,
      anger: 1,
      maniac: 1,
    }),
    0,
  )
})
