import assert from 'node:assert/strict'
import { Buffer } from 'node:buffer'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { inflateSync } from 'node:zlib'
import { makeTestFigure } from '../../scripts/test-figure'
import { DRIVER_LIMITS } from '../motion/driver'
import { isAnime25DPlayback } from '../package/types'
import { encodeRgbaPng, sha256Hex, straightFromReadPixels } from './framePng'
import { checkFrameClips, FIGURE_FRAME_CLIPS, frameCount } from './frameRecorder'

/** A PNG's width, height and the rows as stored (each its filter byte, then the filtered bytes). */
function pngRows(png: Uint8Array): { width: number, height: number, header: number[], rows: Uint8Array } {
  const view = Buffer.from(png)
  assert.deepEqual([...view.subarray(0, 8)], [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A])
  const idat: Buffer[] = []
  let header: number[] = []
  for (let at = 8; at < view.length;) {
    const length = view.readUInt32BE(at)
    const kind = view.toString('ascii', at + 4, at + 8)
    if (kind === 'IHDR') header = [...view.subarray(at + 8, at + 8 + length)]
    if (kind === 'IDAT') idat.push(view.subarray(at + 8, at + 8 + length))
    at += 12 + length
  }
  return { width: view.readUInt32BE(16), height: view.readUInt32BE(20), header, rows: inflateSync(Buffer.concat(idat)) }
}

function unfilter(rows: Uint8Array, width: number, height: number): Uint8Array {
  const row = width * 4
  const out = new Uint8Array(row * height)
  for (let y = 0; y < height; y++) {
    const filter = rows[y * (row + 1)]
    assert.ok(filter === 0 || filter === 1, `row ${y} filter ${filter}`)
    for (let x = 0; x < row; x++) {
      const v = rows[y * (row + 1) + 1 + x]!
      out[y * row + x] = filter === 1 && x >= 4 ? (v + out[y * row + x - 4]!) & 0xFF : v
    }
  }
  return out
}

test('a frame read back is straight alpha, top row first, and its PNG holds those pixels', async () => {
  // readPixels' order: bottom row first, premultiplied. Two rows of two pixels.
  const read = new Uint8Array([
    // bottom row: half-opaque red, clear
    128, 0, 0, 128, 9, 9, 9, 0,
    // top row: opaque blue, quarter-opaque grey
    0, 0, 255, 255, 16, 16, 16, 64,
  ])
  const straight = straightFromReadPixels(read, 2, 2)
  assert.deepEqual([...straight], [0, 0, 255, 255, 64, 64, 64, 64, 255, 0, 0, 128, 0, 0, 0, 0])
  const png = await encodeRgbaPng(straight, 2, 2)
  const { width, height, header, rows } = pngRows(png)
  assert.deepEqual([width, height], [2, 2])
  assert.deepEqual(header.slice(8), [8, 6, 0, 0, 0], '8-bit RGBA, not interlaced')
  assert.deepEqual([...unfilter(rows, 2, 2)], [...straight])
})

test('every PNG chunk carries its CRC', async () => {
  const png = Buffer.from(await encodeRgbaPng(new Uint8Array(3 * 5 * 4).fill(200), 3, 5))
  const table = Array.from({ length: 256 }, (_, n) => {
    let c = n
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xEDB88320 ^ (c >>> 1) : c >>> 1
    return c >>> 0
  })
  for (let at = 8; at < png.length;) {
    const length = png.readUInt32BE(at)
    let crc = 0xFFFFFFFF
    for (const byte of png.subarray(at + 4, at + 8 + length)) crc = table[(crc ^ byte) & 0xFF]! ^ (crc >>> 8)
    assert.equal(png.readUInt32BE(at + 8 + length), (crc ^ 0xFFFFFFFF) >>> 0)
    at += 12 + length
  }
})

test('the clips are named as folders, once each, and drive only what the driver has, within its ranges', () => {
  checkFrameClips(FIGURE_FRAME_CLIPS, 30)
  const names = FIGURE_FRAME_CLIPS.map(c => c.name)
  for (const needed of ['idle', 'blink', 'mouth-a', 'mouth-i', 'mouth-u', 'mouth-e', 'mouth-o', 'smile', 'angry', 'sad', 'surprised']) assert.ok(names.includes(needed), needed)
  assert.equal(names.filter(n => n.startsWith('look-')).length, 8)
  for (const clip of FIGURE_FRAME_CLIPS) {
    for (const [field, value] of Object.entries(clip.set)) {
      const range = DRIVER_LIMITS[field as keyof typeof DRIVER_LIMITS]
      assert.ok(range && value >= range[0] && value <= range[1], `${clip.name} ${field} ${value}`)
    }
  }
  // The idle loop is whole breaths, a whole number of frames, so it comes round: one at 30 and 60 fps, five at 12 and 24.
  const idle = FIGURE_FRAME_CLIPS.find(c => c.name === 'idle')!
  for (const [fps, frames] of [[30, 102], [60, 204], [12, 204], [24, 408], [25, 85]]) assert.equal(frameCount(idle, fps), frames, `${fps} fps`)
  // A held clip is its seconds, rounded.
  assert.equal(frameCount({ name: 'a', loop: false, seconds: 3.4, set: {} }, 12), 41)
  assert.throws(() => checkFrameClips([{ name: 'Idle', loop: true, seconds: 1, set: {} }], 30), /lower-case/)
  assert.throws(() => checkFrameClips([{ name: 'a', loop: true, seconds: 1, set: {} }, { name: 'a', loop: true, seconds: 1, set: {} }], 30), /two clips/)
  assert.throws(() => checkFrameClips([{ name: 'a', loop: true, seconds: 0, set: {} }], 30), /runs 0 s/)
  assert.throws(() => checkFrameClips([], 0), /fps 0/)
  assert.throws(() => checkFrameClips([{ name: 'aux', loop: false, seconds: 1, set: {} }], 30), /device/)
  assert.throws(() => checkFrameClips(Array.from({ length: 40 }, (_, i) => ({ name: `c${i}`, loop: false, seconds: 60, set: {} })), 30), /more than a bundle carries/)
  assert.equal(frameCount({ name: 'a', loop: false, seconds: 0.001, set: {} }, 30), 1)
})

test('the test figure is the package scripts/test-figure.ts makes, and one this player reads', () => {
  const made = makeTestFigure()
  const manifest = readFileSync(new URL('../fixtures/test-figure/manifest.json', import.meta.url), 'utf8')
  assert.equal(manifest, made.manifest, 'run `pnpm exec tsx scripts/test-figure.ts` to write it again')
  assert.ok(isAnime25DPlayback(JSON.parse(manifest).anime25dPlayback))
  // The atlas by its pixels: another zlib may pack the same pixels into other bytes.
  const stored = pngRows(readFileSync(new URL('../fixtures/test-figure/atlas.png', import.meta.url)))
  const fresh = pngRows(made.atlas)
  assert.deepEqual([stored.width, stored.height, stored.header], [fresh.width, fresh.height, fresh.header])
  assert.ok(Buffer.from(stored.rows).equals(Buffer.from(fresh.rows)))
})

test('a frame is known again by its SHA-256', () => {
  for (const length of [0, 1, 55, 56, 63, 64, 65, 1000, 70_001]) {
    const bytes = Uint8Array.from({ length }, (_, i) => (i * 31 + 7) & 0xFF)
    assert.equal(sha256Hex(bytes), createHash('sha256').update(bytes).digest('hex'), `${length} bytes`)
  }
})
