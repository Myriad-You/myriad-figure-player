import assert from 'node:assert/strict'
import { test } from 'node:test'
import { ATLAS_SAMPLING_DEFAULT, fragmentShaderVariant, MAGNIFY_THRESHOLD, planAtlasSampling, vertexShaderVariant } from './atlasSampling'
import { __shaderSourcesForTests } from './webglRuntime'

const { vertex, fragment } = __shaderSourcesForTests

test('默认变体原样返回着色器源码', () => {
  const v = { kernel: 'bilinear', lodBias: 0, taa: false } as const
  assert.equal(fragmentShaderVariant(fragment, v), fragment)
  assert.equal(vertexShaderVariant(vertex, v), vertex)
})

test('放大显示才换取样核，缩小显示只用 LOD bias 与 TAA', () => {
  const o = { ...ATLAS_SAMPLING_DEFAULT, magnify: 'catmullRomSharpen' as const, lodBias: -0.5, taa: true }
  const big = planAtlasSampling(o, 2)
  assert.deepEqual(big.variant, { kernel: 'catmullRom', lodBias: 0, taa: false })
  assert.equal(big.pass, 'sharpen')
  const small = planAtlasSampling(o, 0.5)
  assert.deepEqual(small.variant, { kernel: 'bilinear', lodBias: -0.5, taa: true })
  assert.equal(small.pass, 'taa')
  assert.equal(planAtlasSampling(o, MAGNIFY_THRESHOLD).pass, 'taa')
})

test('离屏放大在图集 1:1 的分辨率上画', () => {
  const plan = planAtlasSampling({ ...ATLAS_SAMPLING_DEFAULT, magnify: 'easuRcas' }, 2)
  assert.equal(plan.pass, 'easuRcas')
  assert.equal(plan.renderScale, 0.5)
})

test('变体把每一处图集取样都换成 atlasSample，取样段是 highp', () => {
  for (const kernel of ['catmullRom', 'easu', 'bilinear'] as const) {
    const s = fragmentShaderVariant(fragment, { kernel, lodBias: kernel === 'bilinear' ? -0.5 : 0, taa: false })
    const calls = s.split('atlasSample(').length - 1
    assert.equal(calls, 1 + (fragment.split('texture(u_texture, ').length - 1), kernel)
    assert.match(s, /in highp vec2 v_uv;/)
    assert.match(s, /vec4 atlasSample\(highp vec2 uv\)/)
  }
  const taa = fragmentShaderVariant(fragment, { kernel: 'bilinear', lodBias: -0.5, taa: true })
  assert.match(taa, /out_velocity = vec4\(v_motion \* out_color\.a, 0\.0, out_color\.a\);\n\}$/)
  assert.match(vertexShaderVariant(vertex, { kernel: 'bilinear', lodBias: 0, taa: true }), /v_motion = /)
})
