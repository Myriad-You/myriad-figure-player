import type { FakePage } from '../bind/atlasReads.test-support'
import type { Anime25DPlaybackDocument } from '../package/types'
import { readFileSync } from 'node:fs'
import { resetCachedAtlasImagesForTests } from '../render/webglRuntime'

// A stage in Node: a WebGL2 context that keeps count of what is made, deleted and drawn; images that load at once;
// and the conformance cases' package. Pixels are the fake page's (atlasReads.test-support).

export interface GlLedger {
  /** Of each kind of GL object (Buffer, Texture, …), how many are made and not deleted. */
  live: Record<string, number>
  draws: number
  /** Of each kind, how many were ever made (one made and deleted again is not in `live`, and is here). */
  made?: Record<string, number>
  /**
   * Deletes of an object already deleted, by kind. A browser ignores one, and so does `live` (an object is one of
   * the live ones until its first delete, as in a browser); it is kept here for a test to hold code to.
   */
  twice?: string[]
  /** How many times buffer data was sent (bufferData, bufferSubData), where a test counts them. */
  sent?: number
  /** Asked before each object is made: true, and the context makes none (null), as a lost one does. */
  refuse?: (kind: string) => boolean
  /** What readPixels reads: it fills the array handed to it. Without, the array is left as it is. */
  read?: (into: ArrayBufferView) => void
  /** Each shader's source as it is given (shaderSource), where a test reads them. */
  sources?: string[]
  /** Whether a shader of this source compiles; without, every one does. */
  compiles?: (source: string) => boolean
  /** Whether a program of these shaders' sources (joined) links; without, every one does. */
  links?: (sources: string) => boolean
  /** Floats set on uniforms (uniform1f), by the uniform's name, where a test reads them. */
  floats?: Array<[string, number]>
  /** The floats in each buffer, as last sent (bufferData, bufferSubData of a whole one), where a test reads them. */
  held?: Map<unknown, Float32Array>
  /** The sampler bound (bindSampler), and the one each draw was made with, where a test reads them. */
  sampler?: { bound: unknown, draws: unknown[] }
}

/** A ledger that also keeps what was ever made and what was deleted twice. */
export function newGlLedger(): Required<Pick<GlLedger, 'live' | 'draws' | 'made' | 'twice'>> & GlLedger {
  return { live: {}, draws: 0, made: {}, twice: [] }
}

const SIZES = new Set(['MAX_TEXTURE_SIZE', 'MAX_RENDERBUFFER_SIZE', 'MAX_SAMPLES', 'MAX_VERTEX_ATTRIBS', 'MAX_TEXTURE_IMAGE_UNITS'])

export function fakeGl(ledger: GlLedger, canvas: unknown): WebGL2RenderingContext {
  const constants = new Map<string, number>()
  const constant = (name: string) => {
    if (!constants.has(name)) constants.set(name, constants.size + 1)
    return constants.get(name)!
  }
  const nameOf = (value: unknown) => [...constants].find(([, v]) => v === value)?.[0] ?? ''
  const methods = new Map<string, (...args: unknown[]) => unknown>()
  let bound: unknown = null
  const call = (name: string) => (...args: unknown[]): unknown => {
    if (name.startsWith('create')) {
      const kind = name.slice('create'.length)
      if (ledger.refuse?.(kind)) return null
      ledger.live[kind] = (ledger.live[kind] ?? 0) + 1
      if (ledger.made) ledger.made[kind] = (ledger.made[kind] ?? 0) + 1
      return { kind, deleted: false }
    }
    if (name.startsWith('delete')) {
      const object = args[0] as { kind?: string, deleted?: boolean } | null
      if (!object?.kind) return undefined
      if (object.deleted) {
        ledger.twice?.push(object.kind)
        return undefined
      }
      object.deleted = true
      ledger.live[object.kind] = (ledger.live[object.kind] ?? 0) - 1
      return undefined
    }
    if (name === 'readPixels') {
      ledger.read?.(args[6] as ArrayBufferView)
      return undefined
    }
    // Pixels given as an array (the nine-argument call) are all of the picture, as a browser insists.
    if (name === 'texImage2D' && args.length === 9 && ArrayBuffer.isView(args[8])) {
      const [, , , width, height] = args as number[]
      if (args[8].byteLength < width * height * 4) throw new Error(`texImage2D: ${args[8].byteLength} bytes for ${width} × ${height}`)
      return undefined
    }
    if (name === 'drawElements' || name === 'drawArrays') {
      ledger.draws++
      ledger.sampler?.draws.push(ledger.sampler.bound)
    }
    if (name === 'bindSampler' && ledger.sampler) ledger.sampler.bound = args[1]
    if ((name === 'bufferData' || name === 'bufferSubData') && ledger.sent !== undefined) ledger.sent++
    if (name === 'bindBuffer' && args[0] === constant('ARRAY_BUFFER')) bound = args[1]
    if (name === 'bufferData' && args[1] instanceof Float32Array) ledger.held?.set(bound, args[1].slice())
    if (name === 'bufferSubData' && args[2] instanceof Float32Array) ledger.held?.get(bound)?.set(args[2])
    if (name === 'shaderSource') {
      const [shader, source] = args as [{ source?: string }, string]
      shader.source = source
      ledger.sources?.push(source)
      return undefined
    }
    if (name === 'getShaderParameter') return ledger.compiles?.((args[0] as { source?: string }).source ?? '') ?? true
    if (name === 'attachShader' || name === 'detachShader') {
      const [program, shader] = args as [{ shaders?: { source?: string }[] }, { source?: string }]
      program.shaders = (program.shaders ?? []).filter(attached => attached !== shader)
      if (name === 'attachShader') program.shaders.push(shader)
      return undefined
    }
    if (name === 'getAttachedShaders') return (args[0] as { shaders?: unknown[] }).shaders ?? []
    if (name === 'getProgramParameter') {
      const shaders = (args[0] as { shaders?: { source?: string }[] }).shaders ?? []
      return ledger.links?.(shaders.map(shader => shader.source ?? '').join('\n')) ?? true
    }
    if (name === 'uniform1f') {
      ledger.floats?.push([(args[0] as { name?: string } | null)?.name ?? '', args[1] as number])
      return undefined
    }
    if (name === 'checkFramebufferStatus') return constant('FRAMEBUFFER_COMPLETE')
    if (name === 'getParameter') {
      if (args[0] === constant('VIEWPORT')) return new Int32Array([0, 0, 300, 400])
      return SIZES.has(nameOf(args[0])) ? 4096 : null
    }
    if (name === 'getUniformLocation') return { name: args[1] }
    if (name === 'getAttribLocation' || name === 'getError') return 0
    if (name === 'isContextLost') return false
    return null
  }
  // The drawing buffer is as wide as the canvas is made (stage.resize()).
  const target = { canvas, get drawingBufferWidth() { return (canvas as { width?: number }).width ?? 300 }, drawingBufferHeight: 400 }
  return new Proxy(target as Record<string, unknown>, {
    get(target, name) {
      if (typeof name !== 'string' || name in target) return target[name as string]
      if (/^[A-Z][A-Z0-9_]*$/.test(name)) return constant(name)
      if (!methods.has(name)) methods.set(name, call(name))
      return methods.get(name)
    },
  }) as unknown as WebGL2RenderingContext
}

/** A canvas with a counting WebGL2 context; installStagePage first, for its HTMLCanvasElement. */
export function fakeCanvas(ledger: GlLedger): HTMLCanvasElement {
  const canvas = new (globalThis.HTMLCanvasElement as unknown as new () => Record<string, unknown>)()
  Object.assign(canvas, { width: 300, height: 150, style: {}, getContext: (kind: string) => (kind === 'webgl2' ? gl : null) })
  const gl = fakeGl(ledger, canvas)
  return canvas as unknown as HTMLCanvasElement
}

/** The conformance cases' smallest legal package. */
export function conformancePackage(): Anime25DPlaybackDocument {
  const cases = JSON.parse(readFileSync(new URL('../../contracts/figure_package_conformance.json', import.meta.url), 'utf8'))
  return cases.packages.v7
}

/**
 * Puts the fake page in place as the stage's globals: its document for reads on the page, Image, and (unless
 * `onPageOnly`) its worker, bitmaps and fetch, so the stage reads its atlas in a worker. Returns what puts them back.
 */
export function installStagePage(page: FakePage, onPageOnly = false): () => void {
  const restoreDocument = page.install()
  const saved = new Map<string, PropertyDescriptor | undefined>()
  const set = (name: string, value: unknown) => {
    saved.set(name, Object.getOwnPropertyDescriptor(globalThis, name))
    Object.defineProperty(globalThis, name, { value, configurable: true, writable: true })
  }
  const { width, height } = page.image
  class FakeImage {
    width = width
    height = height
    naturalWidth = width
    naturalHeight = height
    complete = false
    crossOrigin = ''
    onload: (() => void) | null = null
    onerror: (() => void) | null = null
    get src() { return '' }
    set src(url: string) {
      if (!url) {
        // As a browser empties it: no picture left to read.
        if (this.complete) page.ledger.imagesEmptied++
        this.width = this.height = this.naturalWidth = this.naturalHeight = 0
        this.complete = false
        return
      }
      this.complete = true
      queueMicrotask(() => this.onload?.())
    }

    async decode() {}
  }
  set('Image', FakeImage)
  set('HTMLCanvasElement', class {})
  const scope = page.scope as unknown as Record<string, unknown>
  for (const name of ['Worker', 'OffscreenCanvas', 'createImageBitmap', 'fetch']) set(name, onPageOnly ? undefined : scope[name])
  const url = URL as unknown as Record<string, unknown>
  const savedUrl = { create: url.createObjectURL, revoke: url.revokeObjectURL }
  const scopeUrl = scope.URL as Record<string, unknown>
  url.createObjectURL = scopeUrl.createObjectURL
  url.revokeObjectURL = scopeUrl.revokeObjectURL
  resetCachedAtlasImagesForTests()
  return () => {
    resetCachedAtlasImagesForTests()
    url.createObjectURL = savedUrl.create
    url.revokeObjectURL = savedUrl.revoke
    for (const [name, descriptor] of saved) {
      if (descriptor) Object.defineProperty(globalThis, name, descriptor)
      else delete (globalThis as Record<string, unknown>)[name]
    }
    restoreDocument()
  }
}
