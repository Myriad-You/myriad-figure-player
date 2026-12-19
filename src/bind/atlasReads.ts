import type { Anime25DPlaybackLayer } from '../package/types'
import type { TouchAtlas } from '../player/touchVisibility'
import type { AtlasSource, CroppedLayerPixels } from '../render/webglRuntime'
import { readTouchAtlas } from '../player/touchVisibility'
import { layerCropRect, readLayerPixels } from '../render/webglRuntime'
import { ATLAS_READ_WORKER_SOURCE } from './atlasReadWorker'
import { abortError } from './steps'

/** What loading a package reads of its atlas. */
export interface AtlasReads {
  /** A layer's pixels as readLayerPixels reads them: a copy of its own each call, null where they cannot be read. */
  layer: (source: Anime25DPlaybackLayer) => CroppedLayerPixels | null
  /** The whole atlas's alpha, as readTouchAtlas reads it. */
  touch: () => TouchAtlas | null
  /** Reads `sources` that were not read ahead, off the page: what to wait for first, or nothing. */
  ahead: (sources: readonly Anime25DPlaybackLayer[]) => PromiseLike<void> | undefined
  /** What the atlas texture is uploaded from: the same pixels as the image, decoded off the page where they could be. */
  upload: AtlasSource
  /** Lets go of what the reads hold. */
  release: () => void
}

/** The atlas read on the page, a call at a time. */
export function readAtlasOnPage(image: HTMLImageElement): AtlasReads {
  return {
    layer: source => readLayerPixels(image, source),
    touch: () => readTouchAtlas(image),
    ahead: () => undefined,
    upload: image,
    release: () => {},
  }
}

/** Whether this page can read an atlas in a worker: workers, ImageBitmaps and OffscreenCanvas, Blob URLs to start one, fetch. */
export function canReadAtlasInWorker(scope: typeof globalThis = globalThis): boolean {
  return typeof scope.Worker === 'function'
    && typeof scope.createImageBitmap === 'function'
    && typeof scope.OffscreenCanvas === 'function'
    && typeof scope.Blob === 'function'
    && typeof scope.URL?.createObjectURL === 'function'
    && typeof scope.fetch === 'function'
}

/**
 * Whether the atlas is decoded ahead of its upload: the image decode()d first, and the texture uploaded from the atlas
 * decoded as a premultiplied ImageBitmap. Only where both were measured to give the very texture uploading the image
 * gives, byte for byte: Chromium. In WebKit a decode()d image uploads other bytes, and in WebKit and Firefox a bitmap
 * does, so there the image is uploaded as it always was, decoded where it is drawn.
 */
export function decodesAtlasAhead(scope: typeof globalThis = globalThis): boolean {
  const browser = scope.navigator as (Navigator & { userAgentData?: { brands?: readonly { brand: string }[] } }) | undefined
  const brands = browser?.userAgentData?.brands
  if (brands) return brands.some(({ brand }) => brand === 'Chromium')
  return /\bChrom(?:e|ium)\/\d/.test(browser?.userAgent ?? '')
}

/** How long a read waits for the image to finish decoding before it goes on (a hidden page may not decode it at all). */
export const DECODE_WAIT_MS = 1000

/**
 * Scopes where no atlas can be read in a worker (a Content Security Policy refused one, or a worker could not read
 * one): every reader there reads on the page, and none tries a worker again.
 */
const brokenScopes = new WeakSet<object>()

interface WorkerReply {
  seq: number
  crops?: (ArrayBuffer | null)[]
  touch?: { alpha: ArrayBuffer; width: number; height: number } | null
  error?: string
  unable?: boolean
}

interface Pending {
  resolve: (reply: WorkerReply | null) => void
  reject: (error: unknown) => void
}

type WorkerConstructor = new (url: string) => Worker

/**
 * Reads a package's atlas off the page's thread, in a worker of the stage's own: every layer's crop and the touch
 * alpha at once, and the pixels the texture is uploaded from, decoded from the atlas's bytes (fetched again by its
 * URL, which an atlas served to be cached answers from the cache). Loading then looks at pixels without drawing or
 * reading back a canvas on the page, or decoding there.
 *
 * Where the page has no worker that can (see canReadAtlasInWorker; a Content Security Policy that refuses Blob
 * workers; a worker that fails; an atlas that cannot be fetched), the atlas is read on the page instead, as it always
 * was. Aborting a read ends the worker it was in (the next read starts another); dispose() ends the worker for good.
 */
export class AtlasReader {
  private worker: Worker | null = null
  private workerUrl: string | null = null
  private disposed = false
  private seq = 0
  private atlasCount = 0
  private readonly pending = new Map<number, Pending>()

  constructor(
    private readonly scope: typeof globalThis = globalThis,
    private readonly decodeWaitMs = DECODE_WAIT_MS,
  ) {}

  /** Whether reads go to a worker now. */
  get offPage(): boolean {
    return !this.disposed && !brokenScopes.has(this.scope) && canReadAtlasInWorker(this.scope)
  }

  /** No atlas can be read in a worker in this scope: here and in every reader after, reads are on the page. */
  private markBroken(): void {
    brokenScopes.add(this.scope)
  }

  /** The atlas of `image`, loaded from `url`, read ahead for `layers`. Rejects with the abort if `signal` aborts first. */
  async read(image: HTMLImageElement, url: string, layers: readonly Anime25DPlaybackLayer[], signal?: AbortSignal): Promise<AtlasReads> {
    const check = () => {
      if (signal?.aborted || this.disposed) throw abortError(signal)
    }
    check()
    // Where it is decoded ahead (decodesAtlasAhead), decoded off the page's thread now, not on it by whatever first
    // draws the image: waited for a while at most, and not on a hidden page, which may hold decoding back until it is
    // shown (then it decodes where it is drawn).
    const ahead = decodesAtlasAhead(this.scope)
    const decoding = !ahead || this.scope.document?.hidden ? undefined : image.decode?.()
    if (decoding) {
      let waited: ReturnType<typeof setTimeout> | undefined
      await Promise.race([
        decoding.catch(() => {}),
        new Promise<void>((resolve) => { waited = setTimeout(resolve, this.decodeWaitMs) }),
      ])
      clearTimeout(waited)
    }
    check()
    const onPage = readAtlasOnPage(image)
    if (!this.offPage) return onPage
    let blob: Blob
    try {
      blob = await this.fetchAtlas(url, signal)
    } catch {
      check()
      return onPage
    }
    check()
    const uploading = ahead
      ? this.scope.createImageBitmap(blob, { premultiplyAlpha: 'premultiply' }).catch(() => null)
      : Promise.resolve(null)
    const atlas = ++this.atlasCount
    const crops = new Map<string, Uint8ClampedArray | null>()
    const keyed = (sources: readonly Anime25DPlaybackLayer[]) => {
      const keys: string[] = []
      const rects: number[] = []
      for (const source of sources) {
        const rect = layerCropRect(image, source)
        const key = rect.join(',')
        if (crops.has(key) || keys.includes(key)) continue
        keys.push(key)
        rects.push(...rect)
      }
      return { keys, rects: new Int32Array(rects) }
    }
    const take = (keys: readonly string[], reply: WorkerReply) => keys.forEach((key, index) => {
      const bytes = reply.crops?.[index]
      crops.set(key, bytes ? new Uint8ClampedArray(bytes) : null)
    })
    const first = keyed(layers)
    let reply: WorkerReply | null
    let upload: ImageBitmap | null
    try {
      reply = await this.request({ kind: 'open', atlas, blob, rects: first.rects, touch: true }, [first.rects.buffer], signal)
      upload = await uploading
      check()
    } catch (error) {
      void uploading.then(bitmap => bitmap?.close())
      // Stopped after the worker opened it (or as it did): what it holds of this atlas goes too.
      this.post({ kind: 'close', atlas })
      throw error
    }
    // The bytes fetched again must be the image's own: a server that answered the fetch with another file (another
    // format for another Accept, another size) is read on the page instead.
    const width = image.naturalWidth || image.width
    const height = image.naturalHeight || image.height
    const sameSize = (bitmap: { width: number; height: number } | null | undefined) => bitmap?.width === width && bitmap.height === height
    if (!reply || !sameSize(reply.touch) || (ahead && !sameSize(upload))) {
      upload?.close()
      this.post({ kind: 'close', atlas })
      return onPage
    }
    take(first.keys, reply)
    const touch = reply.touch ? { alpha: new Uint8Array(reply.touch.alpha), width: reply.touch.width, height: reply.touch.height } : null
    let released = false
    return {
      layer: (source) => {
        const rect = layerCropRect(image, source)
        const key = rect.join(',')
        if (!crops.has(key)) return onPage.layer(source)
        const pixels = crops.get(key)
        return pixels ? { pixels: pixels.slice(), width: rect[2], height: rect[3] } : null
      },
      touch: () => touch && { alpha: touch.alpha.slice(), width: touch.width, height: touch.height },
      ahead: (sources) => {
        const more = keyed(sources)
        if (released || more.keys.length === 0 || !this.worker) return undefined
        return this.request({ kind: 'read', atlas, rects: more.rects }, [more.rects.buffer], signal).then((answer) => {
          if (answer) take(more.keys, answer)
        })
      },
      upload: upload ?? image,
      release: () => {
        if (released) return
        released = true
        upload?.close()
        this.post({ kind: 'close', atlas })
      },
    }
  }

  private async fetchAtlas(url: string, signal?: AbortSignal): Promise<Blob> {
    const base = this.scope.document?.baseURI ?? this.scope.location?.href
    // The copy the image was loaded from, wherever the cache has it: an atlas URL is to name one file for good.
    const response = await this.scope.fetch(base ? new URL(url, base).href : url, { signal, cache: 'force-cache' })
    if (!response.ok) throw new Error(`atlas ${response.status}`)
    return response.blob()
  }

  /** The worker's reply, null where it could not read the atlas (the page reads it then). */
  private request(message: Record<string, unknown>, transfer: Transferable[], signal?: AbortSignal): Promise<WorkerReply | null> {
    const worker = this.start()
    if (!worker) return Promise.resolve(null)
    const seq = ++this.seq
    return new Promise<WorkerReply | null>((resolve, reject) => {
      // The worker may be deep in the atlas: it is ended, and the next read starts another.
      const abort = () => this.stop(abortError(signal))
      const settle = () => {
        signal?.removeEventListener('abort', abort)
        this.pending.delete(seq)
      }
      this.pending.set(seq, {
        resolve: (reply) => {
          settle()
          resolve(reply)
        },
        reject: (error) => {
          settle()
          reject(error)
        },
      })
      signal?.addEventListener('abort', abort, { once: true })
      try {
        worker.postMessage({ ...message, seq }, transfer)
      } catch {
        this.pending.get(seq)?.resolve(null)
      }
    })
  }

  private post(message: Record<string, unknown>): void {
    try {
      this.worker?.postMessage(message)
    } catch {
      // A worker that cannot be told to let an atlas go is ended with what it holds.
      this.stop(null)
    }
  }

  private start(): Worker | null {
    if (this.worker) return this.worker
    let url: string | null = null
    try {
      url = this.scope.URL.createObjectURL(new this.scope.Blob([ATLAS_READ_WORKER_SOURCE], { type: 'text/javascript' }))
      const worker = new (this.scope.Worker as unknown as WorkerConstructor)(url)
      worker.onmessage = (event: MessageEvent<WorkerReply>) => {
        const reply = event.data
        const pending = this.pending.get(reply?.seq)
        if (!pending) return
        if (reply.error === undefined) {
          pending.resolve(reply)
          return
        }
        if (reply.unable) {
          this.markBroken()
          this.stop(null)
        }
        pending.resolve(null)
      }
      worker.onerror = (event) => {
        event.preventDefault?.()
        this.markBroken()
        this.stop(null)
      }
      // A reply that cannot be read back would leave its read waiting: the page reads instead.
      worker.onmessageerror = () => {
        this.markBroken()
        this.stop(null)
      }
      this.worker = worker
      this.workerUrl = url
      return worker
    } catch {
      // A Content Security Policy without blob: in worker-src, or no Blob workers at all.
      if (url) this.scope.URL.revokeObjectURL(url)
      this.markBroken()
      return null
    }
  }

  /** Ends the worker and what it holds; what was asked of it rejects with `error`, or comes back null to read on the page. */
  private stop(error: unknown): void {
    this.worker?.terminate()
    this.worker = null
    if (this.workerUrl) this.scope.URL.revokeObjectURL(this.workerUrl)
    this.workerUrl = null
    for (const pending of [...this.pending.values()]) {
      if (error === null) pending.resolve(null)
      else pending.reject(error)
    }
  }

  /** Ends the worker; a read in it rejects as aborted, and reads after this are on the page. */
  dispose(): void {
    this.disposed = true
    this.stop(abortError())
  }
}
