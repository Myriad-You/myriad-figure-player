import type { Anime25DPlaybackLayer } from '../package/types'
import assert from 'node:assert/strict'
import test from 'node:test'
import { AtlasReader, canReadAtlasInWorker, readAtlasOnPage } from './atlasReads'
import { atlasPixel, fakePage } from './atlasReads.test-support'

function layer(name: string, x: number, y: number, w: number, h: number, atlasWidth = 64, atlasHeight = 48): Anime25DPlaybackLayer {
  return { name, atlas: { x: x / atlasWidth, y: y / atlasHeight, w: w / atlasWidth, h: h / atlasHeight } } as Anime25DPlaybackLayer
}

const LAYERS = [layer('a', 0, 0, 10, 8), layer('b', 20, 10, 16, 12), layer('edge', 56, 40, 12, 12)]

test('an atlas read in the worker gives each layer the bytes a read on the page gives it, and the same alpha', async () => {
  const page = fakePage()
  const restore = page.install()
  try {
    const reader = new AtlasReader(page.scope)
    const reads = await reader.read(page.image, 'atlas.png', LAYERS)
    const onPage = readAtlasOnPage(page.image)
    for (const source of LAYERS) assert.deepEqual(reads.layer(source), onPage.layer(source))
    assert.deepEqual(reads.touch(), onPage.touch())
    // Only the reads on the page just made read a canvas on the page.
    assert.equal(page.ledger.pageReads, LAYERS.length + 1)
    assert.notEqual(reads.upload, page.image)
    reads.release()
    reader.dispose()
    await new Promise(resolve => setImmediate(resolve))
    assert.equal(page.ledger.bitmaps.size, 0)
    assert.equal(page.ledger.workersEnded, 1)
    assert.equal(page.ledger.urlsRevoked, page.ledger.urlsMade)
  } finally {
    restore()
  }
})

test('each read of a layer is a copy of its own', async () => {
  const page = fakePage()
  const reader = new AtlasReader(page.scope)
  const reads = await reader.read(page.image, 'atlas.png', LAYERS)
  const first = reads.layer(LAYERS[1])!
  first.pixels.fill(0)
  const second = reads.layer(LAYERS[1])!
  assert.deepEqual([...second.pixels.slice(0, 4)], atlasPixel(20, 10))
  const touch = reads.touch()!
  touch.alpha.fill(0)
  assert.equal(reads.touch()!.alpha[47 * 64 + 63], atlasPixel(63, 47)[3])
  reads.release()
  reader.dispose()
})

test('what was not read ahead is read in the worker when asked, not on the page', async () => {
  const page = fakePage()
  const restore = page.install()
  try {
    const reader = new AtlasReader(page.scope)
    const reads = await reader.read(page.image, 'atlas.png', LAYERS.slice(0, 1))
    const half = layer('half', 2, 1, 5, 6)
    await reads.ahead([LAYERS[0], half])
    assert.equal(reads.ahead([LAYERS[0], half]), undefined)
    assert.deepEqual([...reads.layer(half)!.pixels.slice(0, 4)], atlasPixel(2, 1))
    assert.equal(page.ledger.pageReads, 0)
    // Past what was asked, a read is on the page.
    reads.layer(LAYERS[2])
    assert.equal(page.ledger.pageReads, 1)
    reads.release()
    reader.dispose()
  } finally {
    restore()
  }
})

test('an aborted read ends the worker it was in and lets go of every bitmap', async () => {
  const hold = { on: true, release: [] as (() => void)[] }
  const page = fakePage({ hold })
  const reader = new AtlasReader(page.scope)
  const controller = new AbortController()
  const reading = reader.read(page.image, 'atlas.png', LAYERS, controller.signal)
  while (hold.release.length === 0) await new Promise(resolve => setImmediate(resolve))
  controller.abort()
  await assert.rejects(reading, (error: Error) => error.name === 'AbortError')
  hold.on = false
  hold.release.forEach(release => release())
  await new Promise(resolve => setTimeout(resolve, 5))
  assert.equal(page.ledger.workersEnded, 1)
  assert.equal(page.ledger.bitmaps.size, 0)
  // The next read starts a worker of its own.
  const reads = await reader.read(page.image, 'atlas.png', LAYERS)
  assert.ok(reader.offPage)
  assert.equal(page.ledger.workersStarted, 2)
  reads.release()
  reader.dispose()
})

test('a read stopped once the worker has opened the atlas has the worker let it go, the worker kept', async () => {
  const upload = { decode: () => {} }
  const page = fakePage({ pageBitmapsAfter: new Promise<void>(resolve => { upload.decode = resolve }) })
  const reader = new AtlasReader(page.scope)
  const stop = new AbortController()
  const reading = reader.read(page.image, 'atlas.png', LAYERS, stop.signal)
  // The worker's bitmap is made and its reply in; the page's upload is still being decoded.
  while (page.ledger.bitmaps.size === 0) await new Promise(resolve => setImmediate(resolve))
  for (let i = 0; i < 10; i++) await new Promise(resolve => setImmediate(resolve))
  stop.abort()
  upload.decode()
  await assert.rejects(reading, (error: Error) => error.name === 'AbortError')
  await new Promise(resolve => setTimeout(resolve, 5))
  assert.equal(page.ledger.workersEnded, 0)
  assert.equal(page.ledger.bitmaps.size, 0)
  reader.dispose()
})

test('dispose ends the worker in the middle of a read, which rejects, and nothing is read in a worker after', async () => {
  const hold = { on: true, release: [] as (() => void)[] }
  const page = fakePage({ hold })
  const reader = new AtlasReader(page.scope)
  const reading = reader.read(page.image, 'atlas.png', LAYERS)
  while (hold.release.length === 0) await new Promise(resolve => setImmediate(resolve))
  reader.dispose()
  await assert.rejects(reading, (error: Error) => error.name === 'AbortError')
  hold.on = false
  hold.release.forEach(release => release())
  await new Promise(resolve => setTimeout(resolve, 5))
  assert.equal(page.ledger.workersEnded, 1)
  assert.equal(page.ledger.bitmaps.size, 0)
  assert.equal(page.ledger.urlsRevoked, page.ledger.urlsMade)
  assert.equal(reader.offPage, false)
  await assert.rejects(reader.read(page.image, 'atlas.png', LAYERS), (error: Error) => error.name === 'AbortError')
})

test('where a worker cannot read the atlas, or none can be had, it is read on the page', async () => {
  for (const options of [{ workerWithoutCanvas: true }, { workerRefused: true }, { noWorker: true }, { fetchStatus: 404 }]) {
    const page = fakePage(options)
    const restore = page.install()
    try {
      const reader = new AtlasReader(page.scope)
      const reads = await reader.read(page.image, 'atlas.png', LAYERS)
      assert.equal(reads.upload, page.image, JSON.stringify(options))
      assert.deepEqual(reads.layer(LAYERS[1]), readAtlasOnPage(page.image).layer(LAYERS[1]))
      reads.release()
      reader.dispose()
      await new Promise(resolve => setTimeout(resolve, 5))
      assert.equal(page.ledger.bitmaps.size, 0, JSON.stringify(options))
      assert.equal(page.ledger.urlsRevoked, page.ledger.urlsMade, JSON.stringify(options))
    } finally {
      restore()
    }
  }
  assert.equal(canReadAtlasInWorker(fakePage({ noWorker: true }).scope), false)
  assert.equal(canReadAtlasInWorker(fakePage().scope), true)
})

test('a worker that cannot read here is not asked again', async () => {
  const page = fakePage({ workerWithoutCanvas: true })
  const reader = new AtlasReader(page.scope)
  const restore = page.install()
  try {
    ;(await reader.read(page.image, 'atlas.png', LAYERS)).release()
    assert.equal(reader.offPage, false)
    ;(await reader.read(page.image, 'atlas.png', LAYERS)).release()
    assert.equal(page.ledger.workersStarted, 1)
    assert.equal(page.ledger.fetches, 1)
  } finally {
    restore()
  }
})

test('outside Chromium the texture is uploaded from the image, the layers still read in the worker', async () => {
  const page = fakePage({ userAgent: 'Mozilla/5.0 (Macintosh) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15' })
  const restore = page.install()
  try {
    const reader = new AtlasReader(page.scope)
    const reads = await reader.read(page.image, 'atlas.png', LAYERS)
    assert.equal(reads.upload, page.image)
    assert.equal(page.ledger.pageReads, 0)
    assert.deepEqual(reads.layer(LAYERS[1]), readAtlasOnPage(page.image).layer(LAYERS[1]))
    reads.release()
    reader.dispose()
    assert.equal(page.ledger.bitmaps.size, 0)
  } finally {
    restore()
  }
})

/** The atlas's own bytes where `source` lies: what a canvas on the CPU gives. */
function own(source: Anime25DPlaybackLayer, atlasWidth = 64, atlasHeight = 48): number[] {
  const [x, y, w, h] = [source.atlas.x * atlasWidth, source.atlas.y * atlasHeight, source.atlas.w * atlasWidth, source.atlas.h * atlasHeight].map(Math.round)
  const inside = (ax: number, ay: number) => ax < atlasWidth && ay < atlasHeight
  return Array.from({ length: w * h }, (_, i) => [x + i % w, y + Math.floor(i / w)]).flatMap(([ax, ay]) => inside(ax, ay) ? atlasPixel(ax, ay) : [0, 0, 0, 0])
}

// Chromium's plain canvas is on the GPU, and gives some semi-transparent pixels a level off.
test('in Chromium every read is of a canvas kept on the CPU: in the worker, on the page, ahead and of the touch alpha', async () => {
  const page = fakePage()
  const restore = page.install()
  try {
    const reader = new AtlasReader(page.scope)
    const reads = await reader.read(page.image, 'atlas.png', LAYERS.slice(0, 2))
    await reads.ahead([LAYERS[2]])
    const onPage = readAtlasOnPage(page.image)
    for (const source of LAYERS) {
      assert.deepEqual([...reads.layer(source)!.pixels], own(source))
      assert.deepEqual([...onPage.layer(source)!.pixels], own(source))
    }
    assert.ok(own(LAYERS[1]).some((v, i) => i % 4 === 3 && v > 0 && v < 255), 'some of it is semi-transparent')
    assert.ok(onPage.touch())
    const cpu = { willReadFrequently: true }
    // Three layers and the alpha, each way.
    assert.deepEqual(page.ledger.canvasSettings, { page: [cpu, cpu, cpu, cpu], worker: [cpu, cpu, cpu, cpu] })
    reads.release()
    reader.dispose()
  } finally {
    restore()
  }
})

// WebKit and Firefox read the same bytes either way, and WebKit's worker is slower so asked.
test('outside Chromium the canvases read are plain ones', async () => {
  for (const userAgent of ['Mozilla/5.0 (Macintosh) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15', 'Mozilla/5.0 (Macintosh; rv:140.0) Gecko/20100101 Firefox/140.0']) {
    const page = fakePage({ userAgent })
    const restore = page.install()
    try {
      const reader = new AtlasReader(page.scope)
      const reads = await reader.read(page.image, 'atlas.png', LAYERS)
      const onPage = readAtlasOnPage(page.image)
      for (const source of LAYERS) assert.deepEqual(reads.layer(source), onPage.layer(source))
      assert.ok(onPage.touch())
      const plain = [undefined, undefined, undefined, undefined]
      assert.deepEqual(page.ledger.canvasSettings, { page: plain, worker: plain })
      reads.release()
      reader.dispose()
    } finally {
      restore()
    }
  }
})

test('an atlas fetched again as another file than the image is read on the page', async () => {
  const page = fakePage({ fetchedSize: { width: 32, height: 24 } })
  const restore = page.install()
  try {
    const reader = new AtlasReader(page.scope)
    const reads = await reader.read(page.image, 'atlas.png', LAYERS)
    assert.equal(reads.upload, page.image)
    assert.deepEqual(reads.layer(LAYERS[0]), readAtlasOnPage(page.image).layer(LAYERS[0]))
    assert.ok(page.ledger.pageReads > 0)
    await new Promise(resolve => setTimeout(resolve, 5))
    assert.equal(page.ledger.bitmaps.size, 0)
    reader.dispose()
  } finally {
    restore()
  }
})

test('the atlas is fetched again from the cache where it is there', async () => {
  const page = fakePage()
  const reader = new AtlasReader(page.scope)
  ;(await reader.read(page.image, 'atlas.png', LAYERS)).release()
  assert.deepEqual(page.ledger.fetchCaches, ['force-cache'])
  reader.dispose()
})

test('an image that does not finish decoding holds a read back for a while only, and not at all on a hidden page', async () => {
  const never = () => new Promise<void>(() => {})
  for (const hidden of [false, true]) {
    const page = fakePage({ decode: never, hidden })
    const reader = new AtlasReader(page.scope, 20)
    const started = Date.now()
    const reads = await reader.read(page.image, 'atlas.png', LAYERS)
    const waited = Date.now() - started
    assert.ok(reader.offPage)
    assert.ok(hidden ? waited < 20 : waited >= 15, `${hidden ? 'hidden' : 'shown'}: ${waited} ms`)
    reads.release()
    reader.dispose()
  }
})

test('a page that refuses a worker is asked once: every reader after reads on the page', async () => {
  const page = fakePage({ workerRefused: true })
  for (let i = 0; i < 3; i += 1) {
    const reader = new AtlasReader(page.scope)
    const reads = await reader.read(page.image, 'atlas.png', LAYERS)
    assert.equal(reads.upload, page.image)
    assert.equal(reader.offPage, false)
    reads.release()
    reader.dispose()
  }
  assert.equal(page.ledger.workersRefused, 1)
})
