// A page and its workers for the atlas reader, in Node: images, bitmaps and canvases whose pixels are a function of
// where they are in the atlas, so a crop read anywhere (on the page, in the worker) can be checked against the
// atlas; a Worker that runs the worker's own source; fetch, Blob URLs. It counts what is made and let go.

/** An atlas pixel's RGBA. */
export function atlasPixel(x: number, y: number): [number, number, number, number] {
  return [(x * 7 + y) & 255, (y * 5) & 255, (x ^ y) & 255, (x + y * 3) % 256]
}

export class FakeBitmap {
  closed = false
  constructor(readonly width: number, readonly height: number, private readonly ledger: Ledger) {
    ledger.bitmaps.add(this)
  }

  close(): void {
    this.closed = true
    this.ledger.bitmaps.delete(this)
  }
}

export interface Ledger {
  /** Bitmaps made and not closed. */
  bitmaps: Set<FakeBitmap>
  /** Canvases read back on the page. */
  pageReads: number
  workersStarted: number
  workersEnded: number
  urlsMade: number
  urlsRevoked: number
  fetches: number
  /** Workers a page tried to start and was refused. */
  workersRefused: number
  /** The cache mode each fetch asked for. */
  fetchCaches: (string | undefined)[]
  /** Loaded images emptied (src set to ''). */
  imagesEmptied: number
  /** What each 2D canvas was asked for with, on the page and in its workers. */
  canvasSettings: { page: unknown[]; worker: unknown[] }
}

export function newLedger(): Ledger {
  return { bitmaps: new Set(), pageReads: 0, workersStarted: 0, workersEnded: 0, urlsMade: 0, urlsRevoked: 0, fetches: 0, workersRefused: 0, fetchCaches: [], imagesEmptied: 0, canvasSettings: { page: [], worker: [] } }
}

interface Source { width: number; height: number }

/**
 * A 2D canvas: draws a source 1:1 and reads back the atlas's pixels where it was drawn from; with `gpu`, a plain one
 * (asked for without willReadFrequently) gives the colours of semi-transparent pixels a level off, as Chromium's does.
 */
function canvas2d(width: number, height: number, gpu: boolean, pixel: typeof atlasPixel, settings: unknown[], onRead: () => void) {
  let off = 0
  const canvas = {
    width,
    height,
    getContext: (_kind: string, asked?: { willReadFrequently?: boolean }) => {
      settings.push(asked)
      off = gpu && !asked?.willReadFrequently ? 1 : 0
      return context
    },
  }
  let drawn: { source: Source; sx: number; sy: number } | null = null
  const context = {
    drawImage(source: Source, sx = 0, sy = 0) {
      if ((source as FakeBitmap).closed) throw new Error('drew a closed bitmap')
      drawn = { source, sx, sy }
    },
    getImageData(_x: number, _y: number, w: number, h: number) {
      onRead()
      const data = new Uint8ClampedArray(w * h * 4)
      for (let y = 0; y < h; y++) {
        for (let x = 0; x < w; x++) {
          const ax = (drawn?.sx ?? 0) + x
          const ay = (drawn?.sy ?? 0) + y
          if (!drawn || ax >= drawn.source.width || ay >= drawn.source.height) continue
          const [r, g, b, a] = pixel(ax, ay)
          const by = a > 0 && a < 255 ? off : 0
          data.set([r ^ by, g ^ by, b ^ by, a], (y * w + x) * 4)
        }
      }
      return { data, width: w, height: h }
    },
  }
  return canvas
}

export interface FakePage {
  scope: typeof globalThis
  image: HTMLImageElement
  ledger: Ledger
  /** Puts the page's own document and navigator in place for reads on the page; returns what puts them back. */
  install: () => () => void
}

export interface FakePageOptions {
  width?: number
  height?: number
  /** The worker has no OffscreenCanvas. */
  workerWithoutCanvas?: boolean
  /** Starting a worker throws, as a Content Security Policy without blob: makes it. */
  workerRefused?: boolean
  /** No Worker at all. */
  noWorker?: boolean
  fetchStatus?: number
  /** While `on`, holds each worker message until released, so a test can act while the worker is busy. */
  hold?: { on: boolean; release: (() => void)[] }
  /** The page's own bitmaps are made only once this settles (the worker's at once). */
  pageBitmapsAfter?: Promise<void>
  /** The browser's user agent; a Chromium one unless given. */
  userAgent?: string
  /** The atlas as fetched again decodes to this size, not the image's (another file under the same URL). */
  fetchedSize?: { width: number; height: number }
  /** The image's decode(): at once unless given. */
  decode?: () => Promise<void>
  /** The page is hidden. */
  hidden?: boolean
  /** The atlas's pixels; `atlasPixel`'s unless given. */
  pixel?: typeof atlasPixel
}

export function fakePage(options: FakePageOptions = {}): FakePage {
  const width = options.width ?? 64
  const height = options.height ?? 48
  const pixel = options.pixel ?? atlasPixel
  const ledger = newLedger()
  const blobs = new Map<string, Blob>()
  const atlasBlob = new Blob(['atlas'], { type: 'image/png' })
  const userAgent = options.userAgent ?? 'Mozilla/5.0 (Macintosh) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36'
  const gpu = userAgent.includes('Chrome/')
  const image = { width, height, naturalWidth: width, naturalHeight: height, decode: options.decode ?? (async () => {}) } as unknown as HTMLImageElement
  const decode = async (_source: unknown) => new FakeBitmap(options.fetchedSize?.width ?? width, options.fetchedSize?.height ?? height, ledger)
  const createImageBitmap = async (source: unknown) => {
    await options.pageBitmapsAfter
    return decode(source)
  }
  // What a worker decodes is its own: ending the worker lets it go.
  const workerBitmaps = new Set<FakeBitmap>()
  const workerCreateImageBitmap = async (source: unknown) => {
    const bitmap = await decode(source)
    workerBitmaps.add(bitmap)
    return bitmap
  }
  class OffscreenCanvas {
    constructor(w: number, h: number) {
      return canvas2d(w, h, gpu, pixel, ledger.canvasSettings.worker, () => {})
    }
  }
  class FakeWorker {
    private readonly ready: Promise<(event: { data: unknown }) => Promise<void> | void>
    private ended = false
    onmessage: ((event: { data: unknown }) => void) | null = null
    onerror: ((event: { preventDefault: () => void }) => void) | null = null
    constructor(url: string) {
      if (options.workerRefused) {
        ledger.workersRefused++
        throw new Error('refused by policy')
      }
      const blob = blobs.get(url)
      if (!blob) throw new Error('no such blob')
      ledger.workersStarted++
      const self = {
        onmessage: null as ((event: { data: unknown }) => Promise<void> | void) | null,
        postMessage: (data: unknown) => {
          setImmediate(() => {
            if (!this.ended) this.onmessage?.({ data })
          })
        },
      }
      this.ready = blob.text().then((text) => {
        // eslint-disable-next-line no-new-func
        new Function('self', 'OffscreenCanvas', 'createImageBitmap', text)(self, options.workerWithoutCanvas ? undefined : OffscreenCanvas, workerCreateImageBitmap)
        return self.onmessage!
      })
    }

    postMessage(data: unknown): void {
      void this.ready.then(async (receive) => {
        if (options.hold?.on) await new Promise<void>(release => options.hold!.release.push(release))
        if (!this.ended) await receive({ data })
      })
    }

    terminate(): void {
      if (this.ended) return
      this.ended = true
      ledger.workersEnded++
      for (const bitmap of workerBitmaps) bitmap.close()
      workerBitmaps.clear()
    }
  }
  const scope = {
    Blob,
    URL: {
      createObjectURL: (blob: Blob) => {
        ledger.urlsMade++
        const url = `blob:fake/${ledger.urlsMade}`
        blobs.set(url, blob)
        return url
      },
      revokeObjectURL: (url: string) => {
        if (blobs.delete(url)) ledger.urlsRevoked++
      },
    },
    Worker: options.noWorker ? undefined : FakeWorker,
    OffscreenCanvas,
    createImageBitmap,
    fetch: async (_url: string, init?: { signal?: AbortSignal; cache?: string }) => {
      ledger.fetches++
      ledger.fetchCaches.push(init?.cache)
      if (init?.signal?.aborted) throw init.signal.reason
      const status = options.fetchStatus ?? 200
      return { ok: status >= 200 && status < 300, status, blob: async () => atlasBlob }
    },
    location: { href: 'https://figure.test/page' },
    navigator: { userAgent },
    document: { hidden: options.hidden ?? false },
  } as unknown as typeof globalThis
  const install = () => {
    const page = {
      document: { createElement: () => canvas2d(0, 0, gpu, pixel, ledger.canvasSettings.page, () => ledger.pageReads++) },
      navigator: { userAgent },
    }
    const previous = Object.entries(page).map(([name, value]) => {
      const was = Object.getOwnPropertyDescriptor(globalThis, name)
      Object.defineProperty(globalThis, name, { value, configurable: true, writable: true })
      return [name, was] as const
    })
    return () => {
      for (const [name, was] of previous) {
        if (was) Object.defineProperty(globalThis, name, was)
        else Reflect.deleteProperty(globalThis, name)
      }
    }
  }
  return { scope, image, ledger, install }
}
