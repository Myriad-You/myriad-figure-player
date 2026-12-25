import type { GlLedger } from '../stage/stage.test-support'
import assert from 'node:assert/strict'
import test from 'node:test'
import { fakePage } from '../bind/atlasReads.test-support'
import { FigurePlayer } from '../player/player'
import { conformancePackage, fakeCanvas, installStagePage } from '../stage/stage.test-support'
import { ATLAS_MAX_ANISOTROPY, atlasFinerLevel, atlasLayerFiner, atlasLodBias, atlasTexelsPerUnit, FINER_FULL_FROM, fragmentShaderVariant, MAGNIFY_THRESHOLD, planAtlasSampling } from './atlasSampling'
import { __layerShaderSourcesForTests, ANIME25D_ATLAS_MIP_GUTTER_PX, anime25DAtlasMaxLod, createFinerAtlasSampler } from './webglRuntime'

const { fragment } = __layerShaderSourcesForTests

test('LOD bias: none until the atlas is drawn smaller than 2^−0.4, then at most half a level', () => {
  const close = (actual: number, expected: number) => assert.ok(Math.abs(actual - expected) < 1e-9, `${actual} ≠ ${expected}`)
  assert.equal(atlasLodBias(1), 0)
  assert.equal(atlasLodBias(0.8), 0)
  assert.ok(Object.is(atlasLodBias(2 ** -0.4), 0))
  close(atlasLodBias(0.65), -(Math.log2(1 / 0.65) - 0.4))
  assert.ok(Math.abs(atlasLodBias(0.65) + 0.2215) < 1e-4)
  assert.equal(atlasLodBias(0.53), -0.5)
  assert.equal(atlasLodBias(0.31), -0.5)
  for (const nonsense of [0, -1, Number.NaN, Number.POSITIVE_INFINITY]) assert.equal(atlasLodBias(nonsense), 0)
})

test('Catmull-Rom only drawn larger, the LOD bias only drawn smaller, the shader as it was in between', () => {
  assert.deepEqual(planAtlasSampling(2), { variant: 'catmullRom', lodBias: 0 })
  assert.deepEqual(planAtlasSampling(1.2), { variant: 'catmullRom', lodBias: 0 })
  for (const m of [MAGNIFY_THRESHOLD, 1, 0.8, 2 ** -0.4]) assert.deepEqual(planAtlasSampling(m), { variant: 'default', lodBias: 0 }, `m ${m}`)
  assert.equal(planAtlasSampling(0.65).variant, 'lodBias')
  assert.deepEqual(planAtlasSampling(0.31), { variant: 'lodBias', lodBias: -0.5 })
})

test('the default variant is the layer shader to the byte', () => {
  assert.equal(fragmentShaderVariant(fragment, 'default'), fragment)
})

test('a variant reads every atlas sample through its sampler, the coordinate in highp', () => {
  const reads = fragment.split('texture(u_texture, ').length - 1
  assert.ok(reads >= 3)
  for (const variant of ['catmullRom', 'lodBias'] as const) {
    const source = fragmentShaderVariant(fragment, variant)
    // One definition and every read; the sampler's own reads are the only ones of the texture left.
    assert.equal(source.split('atlasSample(').length - 1, 1 + reads, variant)
    assert.match(source, /\nin highp vec2 v_uv;\n/)
    assert.doesNotMatch(source, /\nin vec2 v_uv;/)
    assert.match(source, /vec4 atlasSample\(highp vec2 uv\) \{/)
    // The tears' and a live-painted layer's coordinates too, from the layer's own and its rectangle.
    assert.match(source, /\nuniform highp vec4 u_atlas_rect;\n/)
    assert.match(source, /\nuniform highp vec4 u_own_uv;\n/)
    assert.match(source, /\nhighp vec2 atlas_uv\(highp vec2 local_uv\) \{\n/)
    assert.match(source, /\n {2}highp vec2 local_uv = \(v_uv/)
    assert.ok(source.indexOf('vec4 atlasSample(') < source.indexOf('void main()'), variant)
  }
  const catmullRom = fragmentShaderVariant(fragment, 'catmullRom')
  assert.equal(catmullRom.split('textureLod(u_texture, ').length - 1, 9)
  assert.equal(catmullRom.split('texture(u_texture, ').length - 1, 0)
  // Back to premultiplied colour after the kernel's overshoot.
  assert.match(catmullRom, /result\.a = clamp\(result\.a, 0\.0, 1\.0\);\n {2}result\.rgb = clamp\(result\.rgb, vec3\(0\.0\), vec3\(result\.a\)\);/)
  const lodBias = fragmentShaderVariant(fragment, 'lodBias')
  assert.match(lodBias, /uniform float u_lod_bias;/)
  assert.equal(lodBias.split('texture(u_texture, ').length - 1, 1)
  assert.match(lodBias, /return texture\(u_texture, uv, u_lod_bias\);/)
})

test('with finer layers in the atlas, Catmull-Rom reads each layer at its own level; nothing else is read otherwise', () => {
  assert.deepEqual(planAtlasSampling(1.2, true), { variant: 'catmullRomLevels', lodBias: 0 })
  for (const m of [1, 0.65, 0.31]) assert.deepEqual(planAtlasSampling(m, true), planAtlasSampling(m), `m ${m}`)
  const levels = fragmentShaderVariant(fragment, 'catmullRomLevels')
  assert.equal(levels.split(', level) * w').length - 1, 9)
  assert.match(levels, /textureSize\(u_texture, int\(level\)\)/)
  // Level 1 as much as `u_atlas_level` says, not the other way about.
  assert.ok(levels.includes('mix(catmullRom(uv, 0.0), catmullRom(uv, 1.0), u_atlas_level)'))
  // But for the level, each read is Catmull-Rom as it is.
  const read = (source: string, from: string) => source.slice(source.indexOf(from) + from.length).split('\n}')[0]!
  assert.equal(
    read(levels, 'vec4 catmullRom(highp vec2 uv, float level) {').replace('int(level)', '0').replaceAll(', level) * w', ', 0.0) * w'),
    read(fragmentShaderVariant(fragment, 'catmullRom'), 'vec4 atlasSample(highp vec2 uv) {'),
  )
})

test('a layer is finer from 1.9 times the atlas’s own density, both ways; it is read a level down, and little by little finer as it is drawn larger', () => {
  const atlas = { width: 1000, height: 500, texelsPerUnit: 1 }
  const layer = (across: number, down: number) => ({ w: 100, h: 50, atlas: { w: across * 100 / 1000, h: down * 50 / 500 } })
  assert.equal(atlasLayerFiner(layer(1, 1), atlas), false)
  assert.equal(atlasLayerFiner(layer(1.7, 1.7), atlas), false)
  assert.equal(atlasLayerFiner(layer(1.89, 1.89), atlas), false)
  assert.equal(atlasLayerFiner(layer(1.91, 1.91), atlas), true)
  assert.equal(atlasLayerFiner(layer(1.89, 1.91), atlas), false)
  assert.equal(atlasLayerFiner(layer(2, 1), atlas), false)
  assert.equal(atlasLayerFiner(layer(1, 2), atlas), false)
  assert.equal(atlasLayerFiner(layer(2, 2), atlas), true)
  assert.equal(atlasLayerFiner(layer(2, 2), { ...atlas, texelsPerUnit: 2 }), false)
  assert.equal(atlasLayerFiner({ w: 0, h: 0, atlas: { w: 0, h: 0 } }, atlas), false)
  assert.equal(atlasFinerLevel(1.2), 1)
  assert.equal(atlasFinerLevel(1.4), 1)
  assert.ok(atlasFinerLevel(1.41) < 0.99 && atlasFinerLevel(1.41) > 0.95)
  // Even by the logarithm of the size: at 1.65, half way between 1.4 and 1.95 so, near half of each.
  assert.ok(Math.abs(atlasFinerLevel(1.65) - 0.50415) < 1e-5)
  assert.equal(atlasFinerLevel(FINER_FULL_FROM), 0)
  assert.equal(atlasFinerLevel(2), 0)
  assert.equal(atlasFinerLevel(8), 0)
  for (let m = 1; m < 4; m *= 1.01) {
    const step = atlasFinerLevel(m) - atlasFinerLevel(m * 1.01)
    assert.ok(step >= 0 && step < 0.05, `no jump as she grows: ${step} at ${m}`)
  }
})

test('a shader without the reads a variant replaces is refused, not half changed', () => {
  assert.throws(() => fragmentShaderVariant('#version 300 es\nvoid main() {}', 'catmullRom'))
})

test('atlas pixels per canvas unit come from the widest drawing', () => {
  const layers = [{ w: 0, atlas: { w: 0 } }, { w: 10, atlas: { w: 0.0101 } }, { w: 400, atlas: { w: 0.4 } }]
  assert.equal(atlasTexelsPerUnit(layers, 2000), 2)
  assert.equal(atlasTexelsPerUnit(layers, 1000), 1)
  assert.equal(atlasTexelsPerUnit([], 1000), 1)
  assert.equal(atlasTexelsPerUnit(layers, 0), 1)
})

/**
 * The conformance package: a 100 px wide canvas whose widest drawing (60 units) takes half the atlas. An atlas
 * 120 px wide is packed 1:1, so a drawing buffer `n` px wide draws an atlas pixel n/100 buffer pixels wide.
 */
async function stage(ledger: GlLedger, figure = conformancePackage()) {
  const page = fakePage({ width: 120, height: 144 })
  const restore = installStagePage(page, true)
  const player = new FigurePlayer(fakeCanvas(ledger), figure, undefined, () => 0.5)
  await player.loadAtlas('atlas.png')
  return { player, restore }
}

const layerFragments = (ledger: GlLedger) => (ledger.sources ?? []).filter((source) => source.includes('u_eye_mask_channel'))

test('the stage links the layer shader for how large the atlas is drawn, and again only when that changes', async () => {
  const ledger: GlLedger = { live: {}, draws: 0, sources: [], floats: [] }
  const { player, restore } = await stage(ledger)
  try {
    // Loaded before its first resize(): nothing drawn yet, and no other shader made for a size it does not have.
    assert.deepEqual(layerFragments(ledger), [fragment])
    const last = () => layerFragments(ledger).at(-1)
    // Drawn 1:1, 100 px: as it always was.
    player.resize(100, 120, 1)
    assert.equal(last(), fragment)
    const linked = () => layerFragments(ledger).length
    // 200 px (a 2× screen): Catmull-Rom.
    player.resize(100, 120, 2)
    assert.equal(last(), fragmentShaderVariant(fragment, 'catmullRom'))
    const atCatmullRom = linked()
    player.resize(200, 240, 2)
    assert.equal(linked(), atCatmullRom, 'still drawn larger: not linked again')
    player.tick(1 / 60)
    const draws = ledger.draws
    player.tick(1 / 60)
    assert.ok(ledger.draws > draws)
    // Half size, 55 px: the LOD bias, as its uniform.
    player.resize(50, 60, 1)
    assert.equal(last(), fragmentShaderVariant(fragment, 'lodBias'))
    const bias = ledger.floats!.filter(([name]) => name === 'u_lod_bias').at(-1)
    assert.ok(bias)
    assert.ok(Math.abs(bias[1] - atlasLodBias(55 / 100)) < 1e-9, `${bias[1]}`)
    // A little smaller than 1:1 (83 px, m 0.83): as it always was again.
    player.resize(80, 96, 1)
    assert.equal(last(), fragment)
  } finally {
    player.dispose()
    restore()
  }
})

test('a sampling variant that does not compile leaves the shader as it always was', async () => {
  const ledger: GlLedger = { live: {}, draws: 0, sources: [], compiles: (source) => !source.includes('atlasSample(') }
  const { player, restore } = await stage(ledger)
  try {
    player.resize(100, 120, 2)
    assert.equal(layerFragments(ledger).at(-1), fragment)
    const draws = ledger.draws
    player.tick(1 / 60)
    assert.ok(ledger.draws > draws)
    // Tried once: Catmull-Rom is not asked for again.
    const linked = layerFragments(ledger).length
    player.resize(100, 120, 2)
    player.resize(200, 240, 2)
    assert.equal(layerFragments(ledger).length, linked)
  } finally {
    player.dispose()
    restore()
  }
})

test('a variant that does not link is not asked for again; the other still is', async () => {
  const ledger: GlLedger = { live: {}, draws: 0, sources: [], links: (sources) => !sources.includes('textureLod(') }
  const { player, restore } = await stage(ledger)
  try {
    player.resize(100, 120, 2)
    assert.equal(layerFragments(ledger).at(-1), fragment)
    const draws = ledger.draws
    player.tick(1 / 60)
    assert.ok(ledger.draws > draws)
    player.resize(50, 60, 1)
    assert.equal(layerFragments(ledger).at(-1), fragmentShaderVariant(fragment, 'lodBias'))
    const linked = layerFragments(ledger).length
    player.resize(100, 120, 2)
    // Back to the shader as it was, not to Catmull-Rom again.
    assert.equal(layerFragments(ledger).length, linked + 1)
    assert.equal(layerFragments(ledger).at(-1), fragment)
  } finally {
    player.dispose()
    restore()
  }
})

/** The conformance package with a nose 20 × 23 units of 40 × 46 atlas pixels, beside a face packed 1:1. */
function withFinerNose() {
  const figure = structuredClone(conformancePackage())
  const face = figure.layers[0]!
  figure.layers.push({ ...structuredClone(face), name: 'nose', role: 'nose', x: face.x + 20, y: face.y + 30, w: 20, h: 23, atlas: { x: 0.5, y: 0.5, w: 40 / 120, h: 46 / 144 } })
  return figure
}

test('the stage reads a finer layer a level down at a desktop size, mixed with its own as she grows and whole up close, the others whole', async () => {
  const ledger: GlLedger = { live: {}, draws: 0, sources: [], floats: [] }
  const { player, restore } = await stage(ledger, withFinerNose())
  try {
    const levels = (dpr: number) => {
      player.resize(100, 120, dpr)
      ledger.floats!.length = 0
      player.tick(1 / 60)
      return new Set(ledger.floats!.filter(([name]) => name === 'u_atlas_level').map(([, level]) => level))
    }
    assert.deepEqual([...levels(1.3)].sort(), [0, 1])
    assert.equal(layerFragments(ledger).at(-1), fragmentShaderVariant(fragment, 'catmullRomLevels'))
    const [whole, mixed, ...more] = [...levels(1.65)].sort()
    assert.equal(whole, 0)
    assert.ok(mixed! > 0.4 && mixed! < 0.6 && more.length === 0, `${mixed}`)
    assert.deepEqual([...levels(2)], [0])
    // Drawn 1:1 the shader is the one it always was, with no level to set.
    assert.equal(levels(1).size, 0)
    assert.equal(layerFragments(ledger).at(-1), fragment)
    // There a sampler keeps the finer layer from its level 0: one, however often she is resized.
    assert.equal(ledger.live.Sampler, 1)
  } finally {
    player.dispose()
    assert.equal(ledger.live.Sampler, 0)
    restore()
  }
})

test('a sampler is bound for a finer layer alone, and none when the frame is drawn', async () => {
  const sampler = { bound: null as unknown, draws: [] as unknown[] }
  const ledger: GlLedger = { live: {}, draws: 0, sources: [], floats: [], sampler }
  const { player, restore } = await stage(ledger, withFinerNose())
  try {
    const drawn = (dpr: number) => {
      player.resize(100, 120, dpr)
      sampler.draws.length = 0
      player.tick(1 / 60)
      assert.equal(sampler.bound, null, `left bound at ${dpr}`)
      return { with: sampler.draws.filter(Boolean).length, without: sampler.draws.filter(bound => !bound).length }
    }
    for (const dpr of [1, 1.3]) {
      const { with: finer, without } = drawn(dpr)
      assert.ok(finer > 0 && without > 0, `${finer} and ${without} at ${dpr}`)
    }
    // With her own level 0 mixed in it would keep that from being read.
    for (const dpr of [1.65, 2]) assert.equal(drawn(dpr).with, 0)
    // The next outfit is packed evenly: read as if there had been none, at once and at any size.
    await player.replaceLivePackage(conformancePackage(), undefined, 'atlas.png')
    ledger.floats!.length = 0
    assert.equal(drawn(1).with, 0)
    assert.equal(drawn(1.3).with, 0)
    assert.equal(layerFragments(ledger).at(-1), fragmentShaderVariant(fragment, 'catmullRom'))
    assert.ok(ledger.floats!.every(([name]) => name !== 'u_atlas_level'))
  } finally {
    player.dispose()
    restore()
  }
})

test('where the shader that reads by level does not link, the sampler still keeps a finer layer a level down', async () => {
  const sampler = { bound: null as unknown, draws: [] as unknown[] }
  const ledger: GlLedger = { live: {}, draws: 0, sources: [], links: sources => !sources.includes('u_atlas_level'), sampler }
  const { player, restore } = await stage(ledger, withFinerNose())
  try {
    player.resize(100, 120, 1.3)
    assert.equal(layerFragments(ledger).at(-1), fragment)
    player.tick(1 / 60)
    assert.ok(sampler.draws.some(Boolean))
  } finally {
    player.dispose()
    restore()
  }
})

test('the finer layers\' sampler reads no finer than level 1, and the rest as the atlas is read', () => {
  const set: Record<string, unknown> = {}
  const made = {}
  const gl = new Proxy({}, {
    get: (_, name: string) => {
      if (name === 'createSampler') return () => made
      if (name === 'getExtension') return () => ({ MAX_TEXTURE_MAX_ANISOTROPY_EXT: 'most', TEXTURE_MAX_ANISOTROPY_EXT: 'anisotropy' })
      if (name === 'getParameter') return () => 16
      if (name.startsWith('samplerParameter')) return (_sampler: unknown, parameter: string, value: unknown) => { set[parameter] = value }
      return name
    },
  }) as unknown as WebGL2RenderingContext
  assert.equal(createFinerAtlasSampler(gl), made)
  assert.deepEqual(set, {
    TEXTURE_MAG_FILTER: 'LINEAR',
    TEXTURE_MIN_FILTER: 'LINEAR_MIPMAP_LINEAR',
    TEXTURE_WRAP_S: 'CLAMP_TO_EDGE',
    TEXTURE_WRAP_T: 'CLAMP_TO_EDGE',
    TEXTURE_MIN_LOD: 1,
    TEXTURE_MAX_LOD: anime25DAtlasMaxLod(ANIME25D_ATLAS_MIP_GUTTER_PX),
    anisotropy: ATLAS_MAX_ANISOTROPY,
  })
})
