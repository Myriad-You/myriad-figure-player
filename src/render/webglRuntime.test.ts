import assert from 'node:assert/strict'
import test from 'node:test'
import { fakeGl, newGlLedger } from '../stage/stage.test-support'
import {
  ANIME25D_ATLAS_MIP_GUTTER_PX,
  anime25DAtlasMaxLod,
  anime25DAtlasMaxMipLevel,
  atlasUrlNeedsCors,
  createAtlasTexture,
  createIndexedDeformableMesh,
  linkProgram,
  loadImage,
  resetCachedAtlasImagesForTests,
} from './webglRuntime'

test('mip lod clamp tracks the packed atlas gutter', () => {
  assert.equal(anime25DAtlasMaxMipLevel(ANIME25D_ATLAS_MIP_GUTTER_PX), 2)
  assert.equal(anime25DAtlasMaxLod(ANIME25D_ATLAS_MIP_GUTTER_PX), 1.5)
  assert.equal(anime25DAtlasMaxMipLevel(16), 3)
  assert.equal(anime25DAtlasMaxLod(16), 2.5)
  assert.equal(anime25DAtlasMaxMipLevel(4), 1)
  assert.equal(anime25DAtlasMaxLod(4), 0.5)
  assert.equal(anime25DAtlasMaxMipLevel(2), 0)
  assert.equal(anime25DAtlasMaxLod(2), 0)
  assert.equal(anime25DAtlasMaxMipLevel(1), 0)
  assert.equal(anime25DAtlasMaxMipLevel(0), 0)
  assert.equal(anime25DAtlasMaxMipLevel(Number.NaN), 0)
})

test('the layer program links again in another sampling variant where a deleted shader is no longer listed as attached', () => {
  // As Firefox: getAttachedShaders leaves out a shader once deleted, though it is still on the program; and a program
  // that has two of a kind attached (a duplicate definition) does not link.
  const ledger = { ...newGlLedger(), links: (sources: string) => sources.split('#version').length - 1 === 2 }
  const inner = fakeGl(ledger, {})
  const gl = new Proxy(inner as unknown as Record<string, unknown>, {
    get(target, name) {
      if (name === 'getAttachedShaders') {
        return (program: { shaders?: Array<{ deleted?: boolean }> }) => (program.shaders ?? []).filter(shader => !shader.deleted)
      }
      return target[name as string]
    },
  }) as unknown as WebGL2RenderingContext
  const program = gl.createProgram()!
  for (const variant of ['default', 'catmullRom', 'lodBias', 'default'] as const) {
    assert.doesNotThrow(() => linkProgram(gl, program, variant), variant)
    assert.equal((program as { shaders?: unknown[] }).shaders?.length, 0, `${variant}: shaders left on the program`)
  }
  assert.equal(ledger.live.Shader ?? 0, 0)
})

test('uploads a packed character atlas through one WebGL texture allocation', () => {
  const { gl, calls, texture } = stubAtlasGl()
  assert.equal(createAtlasTexture(gl, {} as HTMLImageElement), texture)
  assert.equal(calls.create, 1)
  assert.equal(calls.image, 1)
  assert.equal(calls.mipmaps, 1)
  assert.equal(
    parameter(calls, gl.TEXTURE_MIN_FILTER),
    gl.LINEAR_MIPMAP_LINEAR,
  )
  assert.equal(parameter(calls, gl.TEXTURE_MAX_LEVEL), 2)
  assert.equal(parameter(calls, gl.TEXTURE_MAX_LOD), 1.5)
  assert.equal(parameter(calls, gl.TEXTURE_MAG_FILTER), gl.LINEAR)
})

test('the atlas asks for 4× anisotropic filtering where the browser has it', () => {
  const MAX_TEXTURE_MAX_ANISOTROPY_EXT = 0x84FF
  const TEXTURE_MAX_ANISOTROPY_EXT = 0x84FE
  const atMost = (most: number) => stubAtlasGl({
    getExtension: (name: string) => name === 'EXT_texture_filter_anisotropic'
      ? { MAX_TEXTURE_MAX_ANISOTROPY_EXT, TEXTURE_MAX_ANISOTROPY_EXT }
      : null,
    getParameter: (pname: number) => pname === MAX_TEXTURE_MAX_ANISOTROPY_EXT ? most : null,
  })
  for (const [most, asked] of [[16, 4], [2, 2], [1, undefined]] as const) {
    const { gl, calls } = atMost(most)
    createAtlasTexture(gl, {} as HTMLImageElement)
    assert.equal(parameter(calls, TEXTURE_MAX_ANISOTROPY_EXT), asked, `at most ${most}`)
  }
})

test('without anisotropic filtering the atlas is filtered as before', () => {
  const { gl, calls } = stubAtlasGl()
  createAtlasTexture(gl, {} as HTMLImageElement)
  assert.deepEqual(calls.parameters.map((entry) => entry.pname), [
    gl.TEXTURE_MAG_FILTER,
    gl.TEXTURE_WRAP_S,
    gl.TEXTURE_WRAP_T,
    gl.TEXTURE_MIN_FILTER,
    gl.TEXTURE_MAX_LEVEL,
    gl.TEXTURE_MAX_LOD,
  ])
})

test('releases an atlas texture when its upload fails', () => {
  const texture = {} as WebGLTexture
  let deleted = false
  const { gl, calls } = stubAtlasGl({
    createTexture: () => texture,
    texImage2D() {
      throw new Error('upload failed')
    },
    deleteTexture(candidate: WebGLTexture) {
      deleted = candidate === texture
    },
  })

  assert.throws(() => createAtlasTexture(gl, {} as HTMLImageElement))
  assert.equal(deleted, true)
  assert.equal(calls.mipmaps, 0)
})

test('accessory alpha patch reaches the same GPU atlas with premultiplied pixels', () => {
  const order: string[] = []
  const subCalls: unknown[][] = []
  const pixels = new Uint8ClampedArray([200, 100, 50, 128, 90, 80, 70, 0])
  const { gl } = stubAtlasGl({
    texImage2D() {
      order.push('image')
    },
    texSubImage2D(...args: unknown[]) {
      order.push('sub')
      subCalls.push(args)
    },
    generateMipmap() {
      order.push('mip')
    },
  })
  createAtlasTexture(gl, {} as HTMLImageElement, [
    { x: 12, y: 24, width: 2, height: 1, pixels },
  ])
  assert.deepEqual(order, ['image', 'sub', 'mip'])
  assert.equal(subCalls.length, 1)
  assert.deepEqual(subCalls[0].slice(2, 6), [12, 24, 2, 1])
  assert.deepEqual(
    Iterator.from(subCalls[0][8] as Uint8Array).toArray(),
    [100, 50, 25, 128, 0, 0, 0, 0],
  )
  assert.deepEqual(Iterator.from(pixels).toArray(), [200, 100, 50, 128, 90, 80, 70, 0])
})

test('keeps positions dynamic while uploading UVs and indices only once', () => {
  const uploads: Array<{ usage: number; bytes: number }> = []
  let nextBuffer = 0
  const gl = {
    ARRAY_BUFFER: 1,
    ELEMENT_ARRAY_BUFFER: 2,
    DYNAMIC_DRAW: 3,
    STATIC_DRAW: 4,
    FLOAT: 5,
    createVertexArray: () => ({ vao: true }),
    createBuffer: () => ({ id: (nextBuffer += 1) }),
    getAttribLocation: (_program: unknown, name: string) =>
      name === 'a_pos' ? 0 : 1,
    bindVertexArray() {},
    bindBuffer() {},
    bufferData(_target: number, data: ArrayBufferView, usage: number) {
      uploads.push({ usage, bytes: data.byteLength })
    },
    enableVertexAttribArray() {},
    vertexAttribPointer() {},
  } as unknown as WebGL2RenderingContext

  const mesh = createIndexedDeformableMesh(
    gl,
    {} as WebGLProgram,
    new Float32Array([0, 0, 1, 1]),
    new Float32Array([0, 0, 1, 1]),
    new Uint16Array([0, 1, 0]),
  )

  assert.ok(mesh.positionBuffer)
  assert.ok(mesh.uvBuffer)
  assert.deepEqual(uploads, [
    { usage: 3, bytes: 16 },
    { usage: 4, bytes: 16 },
    { usage: 4, bytes: 6 },
  ])
})

test('releases partial mesh allocations when WebGL runs out of buffers', () => {
  const deleted: string[] = []
  const buffers = [
    { id: 'position' },
    null,
    { id: 'index' },
  ] as Array<WebGLBuffer | null>
  const gl = {
    createVertexArray: () => ({ id: 'vao' }),
    createBuffer: () => buffers.shift() ?? null,
    deleteBuffer: (buffer: { id: string }) => deleted.push(buffer.id),
    deleteVertexArray: () => deleted.push('vao'),
  } as unknown as WebGL2RenderingContext

  assert.throws(() =>
    createIndexedDeformableMesh(
      gl,
      {} as WebGLProgram,
      new Float32Array([0, 0]),
      new Float32Array([0, 0]),
      new Uint16Array([0]),
    ),
  )
  assert.deepEqual(deleted, ['position', 'index', 'vao'])
})

test('same-origin atlas URLs skip CORS so guest origins can load the live face', () => {
  const page = 'https://kiseki.blog/home'
  assert.equal(atlasUrlNeedsCors('/api/merope/rig/assets/abc', page), false)
  assert.equal(
    atlasUrlNeedsCors('https://kiseki.blog/api/merope/rig/assets/abc', page),
    false,
  )
  assert.equal(atlasUrlNeedsCors('https://cdn.example/atlas.png', page), true)
})

test('aborts an in-flight atlas image without leaving live handlers', async () => {
  resetCachedAtlasImagesForTests()
  let image: FakeImage | null = null
  const NativeImage = globalThis.Image
  const TestImage = function () {
    const created = new FakeImage()
    image = created
    return created
  }
  globalThis.Image = TestImage as unknown as typeof Image
  try {
    const controller = new AbortController()
    const pending = loadImage('/atlas.png', controller.signal)
    controller.abort()
    await assert.rejects(pending, { name: 'AbortError' })
    assert.equal(image?.src, '')
    assert.equal(image?.onload, null)
    assert.equal(image?.onerror, null)
  } finally {
    globalThis.Image = NativeImage
    resetCachedAtlasImagesForTests()
  }
})

test('reuses a decoded atlas image when the live player remounts', async () => {
  resetCachedAtlasImagesForTests()
  let created = 0
  let image: FakeImage | null = null
  const NativeImage = globalThis.Image
  const TestImage = function () {
    created += 1
    const createdImage = new FakeImage()
    image = createdImage
    return createdImage
  }
  globalThis.Image = TestImage as unknown as typeof Image
  try {
    const pending = loadImage('/atlas-reuse.png')
    assert.ok(image)
    image.complete = true
    image.naturalWidth = 8
    image.onload?.(new Event('load'))
    await pending
    const reused = await loadImage('/atlas-reuse.png')
    assert.equal(created, 1)
    assert.equal(reused, image)
  } finally {
    globalThis.Image = NativeImage
    resetCachedAtlasImagesForTests()
  }
})

test('decoded atlas cache keeps only the latest image, and leaves the one it forgets as it was', async () => {
  resetCachedAtlasImagesForTests()
  const images: FakeImage[] = []
  const NativeImage = globalThis.Image
  const TestImage = function () {
    const createdImage = new FakeImage()
    images.push(createdImage)
    return createdImage
  }
  globalThis.Image = TestImage as unknown as typeof Image
  const finish = (image: FakeImage) => {
    image.complete = true
    image.naturalWidth = 8
    image.onload?.(new Event('load'))
  }
  try {
    const firstPending = loadImage('/atlas-a.png')
    finish(images[0])
    await firstPending
    const secondPending = loadImage('/atlas-b.png')
    finish(images[1])
    await secondPending
    // Forgotten, not emptied: a stage may still be making an outfit from it.
    assert.notEqual(images[0].src, '')
    const firstAgain = loadImage('/atlas-a.png')
    finish(images[2])
    await firstAgain
    assert.equal(images.length, 3)
    assert.notEqual(images[1].src, '')
  } finally {
    globalThis.Image = NativeImage
    resetCachedAtlasImagesForTests()
  }
})

function parameter(
  calls: { parameters: Array<{ pname: number; param: number }> },
  pname: number,
): number | undefined {
  return calls.parameters.find((entry) => entry.pname === pname)?.param
}

function stubAtlasGl(
  overrides: Record<string, unknown> = {},
): {
  gl: WebGL2RenderingContext
  calls: {
    create: number
    image: number
    mipmaps: number
    parameters: Array<{ pname: number; param: number }>
  }
  texture: WebGLTexture
} {
  const calls = {
    create: 0,
    image: 0,
    mipmaps: 0,
    parameters: [] as Array<{ pname: number; param: number }>,
  }
  const texture = {} as WebGLTexture
  const gl = {
    TEXTURE_2D: 1,
    UNPACK_PREMULTIPLY_ALPHA_WEBGL: 2,
    TEXTURE_MIN_FILTER: 3,
    TEXTURE_MAG_FILTER: 4,
    TEXTURE_WRAP_S: 5,
    TEXTURE_WRAP_T: 6,
    LINEAR: 7,
    CLAMP_TO_EDGE: 8,
    RGBA: 9,
    UNSIGNED_BYTE: 10,
    LINEAR_MIPMAP_LINEAR: 11,
    TEXTURE_MAX_LEVEL: 12,
    TEXTURE_MAX_LOD: 13,
    createTexture() {
      calls.create += 1
      return texture
    },
    bindTexture() {},
    pixelStorei() {},
    texParameteri(_target: number, pname: number, param: number) {
      calls.parameters.push({ pname, param })
    },
    texParameterf(_target: number, pname: number, param: number) {
      calls.parameters.push({ pname, param })
    },
    // No anisotropic filtering unless a test gives it.
    getExtension: () => null,
    getParameter: () => null,
    texImage2D() {
      calls.image += 1
    },
    texSubImage2D() {},
    generateMipmap() {
      calls.mipmaps += 1
    },
    deleteTexture() {},
    ...overrides,
  } as unknown as WebGL2RenderingContext
  return { gl, calls, texture }
}

class FakeImage {
  complete = false
  naturalWidth = 0
  crossOrigin: string | null = null
  onload: ((event: Event) => void) | null = null
  onerror: OnErrorEventHandler = null
  src = ''
}
