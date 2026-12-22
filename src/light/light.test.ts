import type { FigureLight, FigureLightSample, ResolvedFigureLight } from './light'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import process from 'node:process'
import test from 'node:test'
import {
  easeFigureLight,
  FIGURE_ARM_HEIGHT,
  FIGURE_BOKEH_COUNT,
  FIGURE_DUST_COUNT,
  FIGURE_HAND_HEIGHT,
  FIGURE_LIGHT_PRESETS,
  figureAtmosphere,
  figureAtmosphereBehind,
  figureLightIsOff,
  figureLightPixel,
  figureLightRandom,
  resolveFigureLight,
} from './light'
import { makeFigureLightAtlas } from './lightAtlas'
import { FigureLighting, lodFor } from './lightPass'

function close(actual: number, expected: number, epsilon = 1e-9) {
  return assert.ok(Math.abs(actual - expected) <= epsilon, `${actual} is not ${expected}`)
}

test('no light asked for resolves to all off, from the upper left', () => {
  for (const asked of [null, undefined, {}, { rim: { strength: 0 } }]) {
    const light = resolveFigureLight(asked as FigureLight | null)
    assert.ok(figureLightIsOff(light))
    close(light.towardX, -Math.SQRT1_2, 1e-12)
    close(light.towardY, -Math.SQRT1_2, 1e-12)
  }
})

test('a light is held to its ranges and its colours to 0…1, and never throws', () => {
  const light = resolveFigureLight({
    angle: 90,
    rim: { strength: 4, width: 1, wrap: -1, color: [2, -1, Number.NaN] },
    glow: { strength: -1, radius: 0 },
    grade: { amount: 0.5, color: [1, 1] as unknown as [number, number, number] },
    atmosphere: { bokeh: Infinity, dust: 0.25, seed: 7.9 },
  })
  assert.equal(light.towardX, 0)
  assert.equal(light.towardY, -1)
  assert.equal(light.rimStrength, 1)
  assert.equal(light.rimWidth, 0.02)
  assert.equal(light.rimWrap, 0)
  assert.deepEqual(light.rimColor, [1, 0, 0.9])
  assert.equal(light.glowStrength, 0)
  assert.equal(light.glowRadius, 0.002)
  assert.deepEqual(light.gradeColor, [1, 1, 1])
  assert.equal(light.bokeh, 0)
  assert.equal(light.dust, 0.25)
  assert.equal(light.seed, 7)
  assert.doesNotThrow(() => resolveFigureLight('dusk' as unknown as FigureLight))
})

test('every preset is on, plain to see, and short of washing the figure out', () => {
  for (const [name, preset] of Object.entries(FIGURE_LIGHT_PRESETS)) {
    const light = resolveFigureLight(preset)
    assert.ok(!figureLightIsOff(light), name)
    assert.ok(light.rimStrength >= 0.5 && light.glowStrength >= 0.2, name)
    assert.ok(light.rimStrength <= 0.85 && light.glowStrength <= 0.35 && light.gradeAmount <= 0.35, name)
    assert.ok(light.keyStrength <= 0.5 && light.keyShadow <= 0.65, name)
  }
})

test('the presets the Rust and Swift ports are held to are these (rust/scripts/light-presets.ts)', () => {
  const url = new URL('../../rust/fixtures/light-presets.json', import.meta.url)
  assert.deepEqual(JSON.parse(fs.readFileSync(url, 'utf8')), FIGURE_LIGHT_PRESETS)
})

test('a light eases in and all the way out, taking the shorter way round', () => {
  const current = resolveFigureLight(null)
  const target = resolveFigureLight(FIGURE_LIGHT_PRESETS.warm)
  easeFigureLight(current, target, 0.1)
  assert.ok(current.rimStrength > 0 && current.rimStrength < target.rimStrength)
  // Switched on from off, its colour starts at the one it is going to.
  assert.deepEqual(current.rimColor, target.rimColor)
  for (let i = 0; i < 200; i += 1) easeFigureLight(current, target, 0.1)
  close(current.rimStrength, target.rimStrength, 1e-6)
  const off = resolveFigureLight(null)
  for (let i = 0; i < 200; i += 1) easeFigureLight(current, off, 0.1)
  assert.ok(figureLightIsOff(current))

  const from = resolveFigureLight({ angle: 170, rim: { strength: 0.3 } })
  easeFigureLight(from, resolveFigureLight({ angle: -170, rim: { strength: 0.3 } }), 0.1)
  const degrees = Math.atan2(-from.towardY, from.towardX) * 180 / Math.PI
  assert.ok(degrees > 170 || degrees < -170, `went the long way: ${degrees}`)
})

test('a light fading out only dims: its direction, colour and width stay', () => {
  const current = resolveFigureLight({ angle: 45, rim: { strength: 0.5, width: 0.01, color: [0.2, 0.4, 1] } })
  const off = resolveFigureLight(null)
  for (let i = 0; i < 10; i += 1) easeFigureLight(current, off, 0.1)
  assert.ok(current.rimStrength > 0 && current.rimStrength < 0.5)
  close(current.towardX, Math.SQRT1_2, 1e-12)
  close(current.towardY, -Math.SQRT1_2, 1e-12)
  assert.deepEqual(current.rimColor, [0.2, 0.4, 1])
  assert.equal(current.rimWidth, 0.01)
  // Another part switched off while the rim stays keeps its own colour too.
  const both = resolveFigureLight({ rim: { strength: 0.5 }, glow: { strength: 0.2, color: [0, 1, 0] } })
  for (let i = 0; i < 10; i += 1) easeFigureLight(both, resolveFigureLight({ rim: { strength: 0.5 } }), 0.1)
  assert.deepEqual(both.glowColor, [0, 1, 0])
})

test('an atmosphere fading out keeps its layout', () => {
  const current = resolveFigureLight({ atmosphere: { bokeh: 0.6, seed: 5 } })
  easeFigureLight(current, resolveFigureLight(null), 0.1)
  assert.ok(current.bokeh > 0)
  assert.equal(current.seed, 5)
  easeFigureLight(current, resolveFigureLight({ atmosphere: { bokeh: 0.6, seed: 9 } }), 0.1)
  assert.equal(current.seed, 9)
})

test('a spot leaves wholly past an edge before it comes back at the other', () => {
  let last = figureAtmosphere(1, 0)
  for (let t = 0.5; t < 400; t += 0.5) {
    const now = figureAtmosphere(1, t)
    now.bokeh.forEach((spot, i) => {
      const before = last.bokeh[i]!
      // Drifting up, it went off the top with its whole disc (centre a radius above the edge) and comes in below.
      if (Math.abs(spot.y - before.y) > 0.5) assert.ok(before.y + spot.radius < 0.005 && spot.y - spot.radius > 0.995, `jumped from ${before.y} to ${spot.y}`)
    })
    last = now
  }
})

test('the atmosphere keeps its distance from the outline', () => {
  const light = resolveFigureLight({ atmosphere: { bokeh: 1 } })
  const behind = [0.2, 0.2, 0.2, 0.2] as const
  const away = figureLightPixel(light, { figure: [0, 0, 0, 0], toward: 0, near: 0, far: 0, wide: 0, behind })
  const beside = figureLightPixel(light, { figure: [0, 0, 0, 0], toward: 0, near: 0, far: 0, wide: 0.5, behind })
  assert.deepEqual(away, [0.2, 0.2, 0.2, 0.2])
  assert.deepEqual(beside, [0, 0, 0, 0])
})

test('a frame with no light is drawn as it was', () => {
  const light = resolveFigureLight(null)
  const figure = [0.2, 0.3, 0.1, 0.5] as const
  assert.deepEqual(figureLightPixel(light, { figure, toward: 0, near: 0.3, far: 0.8, wide: 0, behind: [0, 0, 0, 0] }), [0.2, 0.3, 0.1, 0.5])
})

test('the rim lights the outline toward the light only, never darkens, and stays inside the figure', () => {
  const light = resolveFigureLight({ rim: { strength: 0.4, wrap: 0, color: [1, 1, 1] } })
  const figure = [0.1, 0.1, 0.1, 1] as const
  const lit = figureLightPixel(light, { figure, toward: 0, near: 0.6, far: 1, wide: 0, behind: [0, 0, 0, 0] })
  const shaded = figureLightPixel(light, { figure, toward: 1, near: 0.6, far: 1, wide: 0, behind: [0, 0, 0, 0] })
  close(lit[0], 1 - 0.9 * 0.6)
  for (const [i, value] of [0.1, 0.1, 0.1, 1].entries()) close(shaded[i]!, value, 1e-12)
  const outside = figureLightPixel(light, { figure: [0, 0, 0, 0], toward: 0, near: 0, far: 0.5, wide: 0, behind: [0, 0, 0, 0] })
  assert.deepEqual(outside, [0, 0, 0, 0])
})

test('the key light brightens the side toward the light and shades the far side, keeping lines and hue', () => {
  const light = resolveFigureLight(FIGURE_LIGHT_PRESETS.dramatic)
  const at = (figure: readonly [number, number, number, number], place: readonly [number, number], slope: readonly [number, number] = [0, 0]) =>
    figureLightPixel(light, { figure, place, slope, toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] })
  const skin = [0.6, 0.5, 0.45, 1] as const
  // Upper left (toward the light) brighter, lower right darker, the very centre with a flat outline as it was.
  const lit = at(skin, [0.2, 0.2])
  const shaded = at(skin, [0.8, 0.8])
  const centre = at(skin, [0.5, 0.5])
  for (let i = 0; i < 3; i += 1) {
    assert.ok(lit[i]! > skin[i]! && shaded[i]! < skin[i]!, `channel ${i}`)
    close(centre[i]!, skin[i]!, 1e-12)
  }
  // At the centre, an outline facing the light lights it; one facing away shades it.
  assert.ok(at(skin, [0.5, 0.5], [0.4, 0.4])[0] > skin[0])
  assert.ok(at(skin, [0.5, 0.5], [-0.4, -0.4])[0] < skin[0])
  // Line work stays dark, and a pale colour lit never comes out darker than it was nor past 1.
  assert.deepEqual(at([0, 0, 0, 1], [0.1, 0.1]).slice(0, 3), [0, 0, 0])
  const pale = at([0.97, 0.8, 0.9, 1], [0, 0], [0.5, 0.5])
  for (const [i, value] of [0.97, 0.8, 0.9].entries()) assert.ok(pale[i]! >= value && pale[i]! <= 1, `pale ${i}`)
  // Nothing outside the figure (beyond the glow, here none).
  const outside = figureLightPixel(light, { figure: [0, 0, 0, 0], place: [0.2, 0.2], slope: [0.4, 0.4], toward: 0, near: 0, far: 0, wide: 0, behind: [0, 0, 0, 0] })
  assert.deepEqual(outside, [0, 0, 0, 0])
})

test('a modelled arm\'s hand stands clear of the light\'s fall across the canvas; its sleeve does not', () => {
  const light = resolveFigureLight({ key: { strength: 0.5, shadow: 0.6, round: 1 }, cast: { strength: 0.5, hair: 1 } })
  const skin = [0.6, 0.5, 0.45, 1] as const
  // Far over on the side away from the light, hair all the way toward the light.
  const at = (height: number) => figureLightPixel(light, { figure: skin, place: [0.9, 0.5], surface: { normal: [0, 0], height, ahead: Array.from({ length: 12 }, () => 0.88), hairAhead: [0.88, 0.88] }, toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] })
  // The hand: as it was drawn, whatever lies behind it. The sleeve: shaded as the body there is, with no shadow cast on it.
  for (const [i, value] of skin.slice(0, 3).entries()) close(at(FIGURE_HAND_HEIGHT)[i]!, value, 1e-12)
  // A line that reads as high, a pixel or two wide in hair: no hand, shaded as the rest.
  const line = figureLightPixel(light, { figure: skin, place: [0.9, 0.5], surface: { normal: [0, 0], height: 1, ahead: [], about: 0.86 }, toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] })
  assert.ok(line[0] < skin[0] - 0.02)
  const sleeve = at(FIGURE_ARM_HEIGHT)
  assert.ok(sleeve[0] < skin[0] - 0.02)
  const plain = resolveFigureLight({ key: { strength: 0.5, shadow: 0.6, round: 1 } })
  const unshadowed = figureLightPixel(plain, { figure: skin, place: [0.9, 0.5], surface: { normal: [0, 0], height: 0.5, ahead: [] }, toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] })
  for (let i = 0; i < 3; i += 1) close(sleeve[i]!, unshadowed[i]!, 1e-12)
})

test('with a surface, the key light goes by its normals and what stands toward the light casts a shadow', () => {
  const light = resolveFigureLight({ key: { strength: 0.5, shadow: 0.6, round: 1 }, cast: { strength: 0.5 } })
  const skin = [0.6, 0.5, 0.45, 1] as const
  const at = (normal: readonly [number, number], ahead: readonly number[] = [], height = 0.5, with_ = light) =>
    figureLightPixel(with_, { figure: skin, place: [0.5, 0.5], surface: { normal, height, ahead }, toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] })
  // Flat and unshadowed at the centre: as it was. Turned toward the light (upper left): lit; away: shaded.
  for (const [i, value] of skin.slice(0, 3).entries()) close(at([0, 0])[i]!, value, 1e-12)
  assert.ok(at([-0.5, -0.5])[0] > skin[0] && at([0.5, 0.5])[0] < skin[0])
  // Something well above it on the way to the light shades it; something level with it, or too far up the ray, not.
  const hair = Array.from({ length: 12 }, (_, i) => i >= 1 ? 0.57 : 0.45)
  assert.ok(at([0, 0], hair)[0] < skin[0])
  close(at([0, 0], Array.from({ length: 12 }, () => 0.5))[0], skin[0], 1e-12)
  close(at([0, 0], hair, 0.64)[0], skin[0], 1e-12)
  // Hair's soft edge over a garment reads as some height between the two, though nothing stands there: it casts none for
  // the hair beside it. The same height with nothing higher about it (a pendant, however thin) casts in full.
  const beside = (most: number, height = 0.45, ahead = 0.55) => figureLightPixel(light, { figure: skin, place: [0.5, 0.5], surface: { normal: [0, 0], height, ahead: hair.map(() => ahead), aheadMost: hair.map(() => most) }, toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] })[0]
  close(beside(0.88), skin[0], 1e-12)
  assert.ok(beside(0.55) < skin[0] - 0.02)
  close(beside(0.55), at([0, 0], hair.map(() => 0.55), 0.45)[0], 1e-12)
  // Off skin (hair on hair) what is about it does not matter.
  close(beside(1, 0.8, 0.95), at([0, 0], hair.map(() => 0.95), 0.8)[0], 1e-12)
  // Hair over skin is the hair's own shadow: its shape moved from the light, one flat warm tone; not on the hair.
  const hairLight = resolveFigureLight({ key: { strength: 0.5, shadow: 0.6, round: 1 }, cast: { strength: 0.5, hair: 1, hairColor: [0.9, 0.7, 0.7] } })
  const locks = Array.from({ length: 12 }, () => 0.9)
  const under = (height: number, hairAhead: readonly [number, number], hairAheadMost?: readonly [number, number]) =>
    figureLightPixel(hairLight, { figure: skin, place: [0.5, 0.5], surface: { normal: [0, 0], height, ahead: locks, hairAhead, hairAheadMost }, toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] })
  for (const [i, value] of [0.9, 0.7, 0.7].entries()) close(under(0.55, [0.88, 0.88])[i]!, skin[i]! * value, 1e-12)
  // Thinning out toward its far edge: half as deep where only one of the two is hair.
  close(under(0.55, [0.55, 0.88])[0], skin[0] * 0.95, 1e-12)
  for (const [i, value] of skin.slice(0, 3).entries()) close(under(0.55, [0.55, 0.55])[i]!, value, 1e-12)
  close(under(0.9, [0.88, 0.88])[0], skin[0], 1e-12)
  // What stands above hair (a modelled arm's sleeve, its hand) is no hair: it casts none of hair's shadow.
  for (const arm of [0.9, 1]) { for (const [i, value] of skin.slice(0, 3).entries()) close(under(0.55, [arm, arm])[i]!, value, 1e-12)
}
  // Nor its blurred edge, which goes down through hair's height; a lock with nothing higher about it casts in full.
  close(under(0.55, [0.8, 0.86], [1, 0.9])[0], skin[0], 1e-12)
  close(under(0.55, [0.88, 0.88], [1, 0.88])[0], skin[0] * 0.95, 1e-12)
  close(under(0.55, [0.8, 0.86], [0.88, 0.88])[0], under(0.55, [0.8, 0.86])[0], 1e-12)
  // No cast strength: no shadow. Cel: the shading falls into bands, a slight turn as flat as none.
  close(at([0, 0], hair, 0.5, resolveFigureLight({ key: { strength: 0.5, shadow: 0.6 } }))[0], skin[0], 1e-12)
  const cel = resolveFigureLight({ key: { strength: 0.5, shadow: 0.6, round: 1, cel: 1 } })
  close(at([-0.1, -0.1], [], 0.5, cel)[0], skin[0], 1e-12)
  assert.ok(at([-0.1, -0.1])[0] > skin[0])
})

test('a light atlas rounds each layer from its outline, sets it at its depth, and lets features through', () => {
  const size = 96
  const pixels = new Uint8ClampedArray(size * size * 4)
  // A disc of radius 30 in the left 64 texels; an opaque square in the right 32, which is a mouth.
  for (let y = 0; y < size; y += 1) {
    for (let x = 0; x < size; x += 1) {
      if (x < 64 ? Math.hypot(x - 32, y - 32) < 30 : y < 32) pixels[(y * size + x) * 4 + 3] = 255
    }
  }
  const layers = [{ atlas: { x: 0, y: 0, w: 64 / size, h: 64 / size }, role: 'front-hair', depth: 1.28 }, { atlas: { x: 64 / size, y: 0, w: 32 / size, h: 32 / size }, role: 'mouth-open', depth: 1.08 }]
  const atlas = makeFigureLightAtlas(pixels, size, size, layers)
  const at = (x: number, y: number) => [...atlas.slice((y * size + x) * 4, (y * size + x) * 4 + 4)]
  // The centre faces the viewer; the left edge leans left, the top edge up (y down); alpha is the layer's own.
  const [cx, cy, , ca] = at(32, 32)
  assert.ok(Math.abs(cx! - 127.5) <= 2 && Math.abs(cy! - 127.5) <= 2 && ca === 255)
  assert.ok(at(5, 32)[0]! < 100 && Math.abs(at(5, 32)[1]! - 127.5) <= 6)
  assert.ok(at(32, 5)[1]! < 100 && at(59, 32)[0]! > 155)
  // Front hair stands near the front, higher at its middle than at its edge.
  assert.ok(at(32, 32)[2]! > 200 && at(32, 32)[2]! > at(5, 32)[2]!)
  // The mouth, and everything outside a layer, is clear; the same input makes the same atlas.
  assert.deepEqual(at(80, 16), [0, 0, 0, 0])
  assert.deepEqual(at(70, 80), [0, 0, 0, 0])
  assert.deepEqual(makeFigureLightAtlas(pixels, size, size, layers), atlas)
})

test('the grade keeps lightness and the glow shows only outside the figure', () => {
  const light = resolveFigureLight({ grade: { amount: 1, color: [1, 0.8, 0.6] }, glow: { strength: 0.5, color: [1, 1, 1] } })
  const [r, g, b, a] = figureLightPixel(light, { figure: [0.5, 0.5, 0.5, 1], toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] })
  close(0.2126 * r + 0.7152 * g + 0.0722 * b, 0.5, 1e-9)
  assert.ok(r > g && g > b)
  assert.equal(a, 1)
  const halo = figureLightPixel(light, { figure: [0, 0, 0, 0], toward: 1, near: 0.4, far: 0.4, wide: 0, behind: [0, 0, 0, 0] })
  close(halo[3], 0.2)
})

test('the atmosphere is laid out the same for a seed, drifts, and lies behind the figure', () => {
  assert.equal(figureLightRandom(1)(), figureLightRandom(1)())
  const a = figureAtmosphere(3, 10)
  assert.deepEqual(a, figureAtmosphere(3, 10))
  assert.notDeepEqual(a, figureAtmosphere(4, 10))
  assert.notDeepEqual(a, figureAtmosphere(3, 20))
  assert.equal(a.bokeh.length, FIGURE_BOKEH_COUNT)
  assert.equal(a.dust.length, FIGURE_DUST_COUNT)
  for (const spot of [...a.bokeh, ...a.dust]) {
    const inside = (v: number) => v >= -spot.radius && v < 1 + spot.radius
    assert.ok(inside(spot.x) && inside(spot.y) && spot.alpha >= 0 && spot.hue >= 0 && spot.hue < 1)
  }
  for (const spot of a.bokeh) assert.ok(spot.x < 0.35 || spot.x > 0.65, 'a light in the middle, behind her face')
  const light = resolveFigureLight({ atmosphere: { bokeh: 1, dust: 1 } })
  const spot = a.bokeh[0]!
  const behind = figureAtmosphereBehind(light, a, spot.x * 300, spot.y * 400, 300, 400)
  assert.ok(behind[3] > 0)
  const covered = figureLightPixel(light, { figure: [0.4, 0.4, 0.4, 1], toward: 1, near: 1, far: 1, wide: 0, behind })
  assert.deepEqual(covered, [0.4, 0.4, 0.4, 1])
})

test('the blur reaches about as far as asked', () => {
  assert.equal(lodFor(0.5), 0)
  close(lodFor(8), 2)
  assert.equal(lodFor(1e6), 6)
})

test('with no light asked for, lighting sends nothing to the GPU', () => {
  const calls: string[] = []
  const gl = recordingGl(calls)
  const lighting = new FigureLighting()
  for (let i = 0; i < 5; i += 1) {
    lighting.advance(1 / 60)
    lighting.paint(gl, i / 60)
  }
  lighting.set(null)
  lighting.paint(gl, 1)
  lighting.dispose(gl)
  assert.deepEqual(calls, [])
})

test('a light compiles once, draws over the frame each paint, and lets go of its copy once eased out', () => {
  const calls: string[] = []
  const gl = recordingGl(calls)
  const lighting = new FigureLighting()
  lighting.set(FIGURE_LIGHT_PRESETS.atmosphere, true)
  lighting.paint(gl, 0)
  lighting.paint(gl, 1 / 60)
  assert.equal(calls.filter(call => call === 'linkProgram').length, 1)
  assert.equal(calls.filter(call => call === 'texStorage2D').length, 1)
  assert.equal(calls.filter(call => call === 'blitFramebuffer').length, 2)
  assert.equal(calls.filter(call => call === 'drawArrays').length, 2)
  // Left as the figure's own drawing expects: blending on, premultiplied over.
  const last = calls.lastIndexOf('drawArrays')
  assert.deepEqual(calls.slice(last).filter(call => call === 'enable' || call === 'blendFunc'), ['enable', 'blendFunc'])
  lighting.set(null)
  let time = 2
  while (!figureLightIsOff(lighting.now())) {
    lighting.advance(0.1)
    lighting.paint(gl, time += 0.1)
  }
  assert.equal(calls.filter(call => call === 'deleteTexture').length, 1)
  const before = calls.length
  lighting.paint(gl, time + 0.1)
  assert.equal(calls.length, before)
  lighting.dispose(gl)
  assert.equal(calls.filter(call => call === 'deleteProgram').length, 1)
})

test('the surface is drawn from a light atlas only with a key light, and let go of with the light', () => {
  const calls: string[] = []
  const gl = recordingGl(calls)
  const lighting = new FigureLighting()
  const atlas = {} as WebGLTexture
  // No atlas: a key light asks for no surface. An atlas but no key light: none either.
  lighting.set(FIGURE_LIGHT_PRESETS.lit, true)
  assert.equal(lighting.surfaceFor(), null)
  lighting.setAtlas(gl, atlas)
  lighting.set(FIGURE_LIGHT_PRESETS.backlight, true)
  assert.equal(lighting.surfaceFor(), null)
  lighting.set(FIGURE_LIGHT_PRESETS.lit, true)
  assert.equal(lighting.surfaceFor(), atlas)
  // Kept once per size, the canvas's bindings left as they were found.
  calls.length = 0
  lighting.captureSurface(gl)
  lighting.captureSurface(gl)
  assert.equal(calls.filter(name => name === 'texStorage2D').length, 1)
  assert.equal(calls.filter(name => name === 'blitFramebuffer').length, 2)
  assert.equal(calls.at(-1), 'bindFramebuffer')
  // It has a stencil, for what is drawn onto it after the figure (a modelled arm); its levels are made only once
  // the frame is lit, with all of that on it.
  assert.equal(calls.filter(name => name === 'renderbufferStorage').length, 1)
  assert.ok(lighting.surfaceTarget())
  assert.equal(calls.filter(name => name === 'generateMipmap').length, 0)
  lighting.paint(gl, 0)
  assert.equal(calls.filter(name => name === 'generateMipmap').length, 2)
  // And not again for a surface not kept anew.
  lighting.paint(gl, 0)
  assert.equal(calls.filter(name => name === 'generateMipmap').length, 3)
  // A light eased off, and an atlas taken away, each let go of the surface; the atlas itself goes with the latter.
  lighting.set(null, true)
  calls.length = 0
  lighting.paint(gl, 0)
  assert.equal(calls.filter(name => name === 'deleteTexture').length, 2)
  lighting.set(FIGURE_LIGHT_PRESETS.lit, true)
  lighting.captureSurface(gl)
  calls.length = 0
  lighting.setAtlas(gl, null)
  assert.deepEqual(calls.filter(name => name.startsWith('delete')).sort(), ['deleteFramebuffer', 'deleteRenderbuffer', 'deleteTexture', 'deleteTexture'])
  assert.equal(lighting.surfaceFor(), null)
  assert.equal(lighting.surfaceTarget(), null)
})

test('a light whose shader does not link leaves the figure unlit', () => {
  const calls: string[] = []
  const gl = recordingGl(calls, false)
  const lighting = new FigureLighting()
  lighting.set(FIGURE_LIGHT_PRESETS.backlight, true)
  lighting.paint(gl, 0)
  lighting.paint(gl, 0.1)
  assert.equal(calls.filter(call => call === 'linkProgram').length, 1)
  assert.equal(calls.filter(call => call === 'drawArrays').length, 0)
})

// The conformance cases every port's light is held to (docs/light.md): what a light resolves to, how it eases, where
// the atmosphere is, and the lit pixel. LIGHT_CONFORMANCE_UPDATE=1 writes them from this implementation.
const CONFORMANCE = new URL('../fixtures/lightConformance.json', import.meta.url)

function conformance() {
  const asked: Array<FigureLight | null> = [
    null,
    { angle: 90, rim: { strength: 4, width: 1, wrap: -1, color: [2, -1, 0.5] } },
    { angle: 200, key: { strength: 2, shadow: Number.NaN, spread: 9, round: -1, color: [0.5, 2, 0], shadowColor: [1, 1] } },
    { key: { strength: 0.4, shadow: 0.5, cel: 0.7 }, cast: { strength: 3, reach: 1, rise: -1 } },
    ...Object.values(FIGURE_LIGHT_PRESETS),
    { angle: -30, grade: { amount: 0.5, color: [0.2, 0.4, 1] }, atmosphere: { bokeh: 0.7, dust: 0.3, seed: -12 } },
  ]
  const resolved = asked.map(light => ({ light, resolved: resolveFigureLight(light) }))
  const eased: Array<{ from: FigureLight | null, to: FigureLight | null, seconds: number[], after: ResolvedFigureLight }> = []
  for (const [from, to] of [[null, FIGURE_LIGHT_PRESETS.warm], [FIGURE_LIGHT_PRESETS.warm, { angle: -170, ...FIGURE_LIGHT_PRESETS.cool }], [FIGURE_LIGHT_PRESETS.atmosphere, null], [{ atmosphere: { bokeh: 0.6, seed: 5 } }, { rim: { strength: 0.3 } }], [{ atmosphere: { bokeh: 0.6, seed: 5 } }, { atmosphere: { dust: 0.4, seed: 9 } }], [null, FIGURE_LIGHT_PRESETS.dramatic], [FIGURE_LIGHT_PRESETS.sunset, FIGURE_LIGHT_PRESETS.stage], [FIGURE_LIGHT_PRESETS.lit, null], [FIGURE_LIGHT_PRESETS.lit, { key: { shadow: 0.2 } }]] as const) {
    const seconds = [0.016, 0.1, 0.5, 0.05, 0.033]
    const current = resolveFigureLight(from)
    const target = resolveFigureLight(to)
    for (const dt of seconds) easeFigureLight(current, target, dt)
    eased.push({ from, to, seconds, after: current })
  }
  const atmosphere = [[1, 0], [1, 37.5], [-12, 600]].map(([seed, time]) => ({ seed, time, ...figureAtmosphere(seed!, time!) }))
  const samples: FigureLightSample[] = [
    { figure: [0.2, 0.3, 0.1, 0.5], place: [0.3, 0.2], slope: [0.3, 0.1], toward: 0, near: 0.3, far: 0.8, wide: 0, behind: [0, 0, 0, 0] },
    { figure: [0.1, 0.1, 0.1, 1], place: [0.7, 0.8], slope: [-0.2, -0.4], toward: 0, near: 0.6, far: 1, wide: 0, behind: [0, 0, 0, 0] },
    { figure: [0.6, 0.45, 0.4, 1], place: [0.45, 0.4], slope: [0, 0], toward: 0.7, near: 0.9, far: 1, wide: 0, behind: [0.1, 0.1, 0.1, 0.1] },
    { figure: [0.95, 0.85, 0.9, 1], place: [0.2, 0.15], slope: [0.5, 0.4], toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] },
    { figure: [0.9, 0.8, 0.85, 1], place: [0.8, 0.9], slope: [-0.5, -0.3], toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] },
    { figure: [0.6, 0.5, 0.45, 1], place: [0.4, 0.3], surface: { normal: [-0.4, -0.3], height: 0.5, ahead: [0.5, 0.5, 0.52, 0.6, 0.9, 0.9, 0.9, 0.9, 0.9, 0.9, 0, 0], hairAhead: [0.55, 0.88] }, toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] },
    { figure: [0.8, 0.7, 0.75, 1], place: [0.6, 0.7], surface: { normal: [0.5, 0.2], height: 0.62, ahead: [0.62, 0.62, 0.62, 0.62, 0.62, 0.62, 0.62, 0.62, 0.62, 0.62, 0.62, 0.62] }, toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] },
    { figure: [0.9, 0.78, 0.74, 1], place: [0.85, 0.45], surface: { normal: [0, 0], height: 1, ahead: [1, 1, 0.9, 0.9, 0.88, 0.88, 0.8, 0.8, 0.5, 0.5, 0, 0], hairAhead: [0.9, 0.88], about: 0.97 }, toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] },
    { figure: [0.45, 0.39, 0.37, 0.5], place: [0.85, 0.45], surface: { normal: [0, 0], height: 0.96, ahead: [], about: 0.91 }, toward: 0.6, near: 0.7, far: 1, wide: 0, behind: [0, 0, 0, 0] },
    { figure: [0.7, 0.6, 0.8, 1], place: [0.85, 0.7], surface: { normal: [0, 0], height: 0.9, ahead: [0.9, 0.9, 0.9, 0.88, 0.88, 0.5, 0.5, 0.5, 0.5, 0.5, 0, 0], hairAhead: [0.88, 0.5] }, toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] },
    { figure: [0.6, 0.5, 0.45, 1], place: [0.4, 0.3], surface: { normal: [0.1, 0], height: 0.45, ahead: [0.45, 0.6, 0.6, 0.62, 0.55, 0.6, 0.6, 0.45, 0.45, 0.7, 0.88, 0.88], aheadMost: [0.45, 0.88, 0.6, 0.62, 0.55, 0.88, 0.68, 0.45, 0.45, 0.88, 0.88, 0.88] }, toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] },
    { figure: [0.6, 0.5, 0.45, 1], place: [0.4, 0.3], surface: { normal: [0, 0.1], height: 0.69, ahead: [0.69, 0.75, 0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 0.8, 0.8], aheadMost: [0.69, 0.75, 0.88, 0.88, 0.88, 0.88, 0.88, 0.88, 0.88, 0.88, 0.88, 0.88] }, toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] },
    { figure: [0.9, 0.78, 0.74, 1], place: [0.4, 0.3], surface: { normal: [0, 0], height: 0.53, ahead: [], hairAhead: [0.8, 0.86], hairAheadMost: [0.89, 0.88] }, toward: 1, near: 1, far: 1, wide: 0, behind: [0, 0, 0, 0] },
    { figure: [0.05, 0.04, 0.03, 0.2], place: [0.9, 0.5], slope: [-0.6, 0], toward: 0.1, near: 0.15, far: 0.5, wide: 0.3, behind: [0.2, 0.19, 0.18, 0.2] },
    { figure: [0, 0, 0, 0], place: [0.1, 0.6], slope: [0.1, 0], toward: 0, near: 0.1, far: 0.35, wide: 0.2, behind: [0.3, 0.29, 0.27, 0.3] },
    { figure: [0, 0, 0, 0], place: [0.05, 0.05], slope: [0, 0], toward: 0, near: 0, far: 0.05, wide: 0.02, behind: [0.15, 0.12, 0.1, 0.16] },
  ]
  // A light with no atmosphere has nothing behind (a shader skips the atmosphere and its clearance).
  const quiet = (light: ResolvedFigureLight, sample: FigureLightSample): FigureLightSample => light.bokeh > 0 || light.dust > 0 ? sample : { ...sample, wide: 0, behind: [0, 0, 0, 0] }
  const pixels = resolved.slice(1).flatMap(({ light, resolved }) => samples.map((sample) => {
    const held = quiet(resolved, sample)
    return { light, sample: held, lit: figureLightPixel(resolved, held) }
  }))
  const behindLight = resolveFigureLight({ atmosphere: { bokeh: 0.8, dust: 0.6, color: [1, 0.9, 0.8] } })
  const layout = figureAtmosphere(1, 37.5)
  const behind = [[90, 300], [layout.bokeh[2]!.x * 1000, layout.bokeh[2]!.y * 1400], [layout.dust[5]!.x * 1000, layout.dust[5]!.y * 1400]].map(([x, y]) => ({
    light: { atmosphere: { bokeh: 0.8, dust: 0.6, color: [1, 0.9, 0.8] } },
    seed: 1,
    time: 37.5,
    x,
    y,
    width: 1000,
    height: 1400,
    behind: figureAtmosphereBehind(behindLight, layout, x!, y!, 1000, 1400),
  }))
  return {
    about: 'Conformance cases for the figure\'s light (docs/light.md), written by src/light/light.test.ts from the TypeScript player (LIGHT_CONFORMANCE_UPDATE=1). Every port resolves each `light` to `resolved`, eases `from` toward `to` by each of `seconds` in turn to `after`, lays out the atmosphere for each `seed` and `time`, and lights each `sample` to `lit` and each point to `behind`, to within 1e-6 (a shader to within 1/255).',
    resolved,
    eased,
    atmosphere,
    pixels,
    behind,
  }
}

test('the conformance cases are this implementation\'s', () => {
  // As the file holds it: through JSON, as a port reads it.
  // eslint-disable-next-line unicorn/prefer-structured-clone
  const now = JSON.parse(JSON.stringify(conformance()))
  if (process.env.LIGHT_CONFORMANCE_UPDATE === '1') {
    fs.writeFileSync(CONFORMANCE, `${JSON.stringify(now, null, 2)}\n`)
    return
  }
  assert.deepEqual(JSON.parse(fs.readFileSync(CONFORMANCE, 'utf8')), now)
})

/** A WebGL2 stand-in that writes down the name of every call. */
function recordingGl(calls: string[], links = true): WebGL2RenderingContext {
  const constants: Record<string, number> = { FRAMEBUFFER_COMPLETE: 36053, LINK_STATUS: 35714 }
  return new Proxy({ drawingBufferWidth: 300, drawingBufferHeight: 400 } as Record<string | symbol, unknown>, {
    get(target, name) {
      if (name in target) return target[name]
      if (typeof name === 'string' && /^[A-Z_0-9]+$/.test(name)) return constants[name] ?? name.length
      return (...args: unknown[]) => {
        calls.push(String(name))
        if (name === 'getProgramParameter') return links
        if (name === 'checkFramebufferStatus') return constants.FRAMEBUFFER_COMPLETE
        if (name === 'getUniformLocation' || String(name).startsWith('create')) return { name: args[1] ?? name }
        return undefined
      }
    },
  }) as unknown as WebGL2RenderingContext
}
