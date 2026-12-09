// A frame read back from the canvas, as the PNG a bundle's frames are (docs/engine-export.md §4): 8-bit RGBA,
// straight alpha, top row first, not interlaced. Written with the platform's own zlib (CompressionStream), so it runs
// alike in a page and in Node.

/**
 * Straight alpha, top row first, from what readPixels gives: premultiplied, bottom row first. A pixel with no alpha
 * is all zero.
 */
export function straightFromReadPixels(pixels: Uint8Array, width: number, height: number): Uint8Array {
  const out = new Uint8Array(width * height * 4)
  const row = width * 4
  for (let y = 0; y < height; y++) {
    const from = (height - 1 - y) * row
    const to = y * row
    for (let x = 0; x < row; x += 4) {
      const a = pixels[from + x + 3]!
      if (a === 0) continue
      for (let c = 0; c < 3; c++) out[to + x + c] = Math.min(255, Math.round((pixels[from + x + c]! * 255) / a))
      out[to + x + 3] = a
    }
  }
  return out
}

let crcTable: Uint32Array | undefined

function crc32(bytes: Uint8Array, crc = 0xFFFFFFFF): number {
  if (!crcTable) {
    crcTable = new Uint32Array(256)
    for (let n = 0; n < 256; n++) {
      let c = n
      for (let k = 0; k < 8; k++) c = c & 1 ? 0xEDB88320 ^ (c >>> 1) : c >>> 1
      crcTable[n] = c >>> 0
    }
  }
  for (const byte of bytes) crc = crcTable[(crc ^ byte) & 0xFF]! ^ (crc >>> 8)
  return crc
}

function chunk(kind: string, data: Uint8Array): Uint8Array {
  const out = new Uint8Array(12 + data.length)
  const view = new DataView(out.buffer)
  view.setUint32(0, data.length)
  for (let i = 0; i < 4; i++) out[4 + i] = kind.charCodeAt(i)
  out.set(data, 8)
  view.setUint32(8 + data.length, (crc32(out.subarray(4, 8 + data.length)) ^ 0xFFFFFFFF) >>> 0)
  return out
}

async function zlib(bytes: Uint8Array): Promise<Uint8Array> {
  const stream = new Blob([bytes as Uint8Array<ArrayBuffer>]).stream().pipeThrough(new CompressionStream('deflate'))
  return new Uint8Array(await new Response(stream).arrayBuffer())
}

/** A straight-alpha RGBA image, top row first, as a PNG. Each row is filtered by its left neighbour (Sub). */
export async function encodeRgbaPng(rgba: Uint8Array, width: number, height: number): Promise<Uint8Array> {
  const row = width * 4
  const filtered = new Uint8Array((row + 1) * height)
  for (let y = 0; y < height; y++) {
    const at = y * (row + 1)
    filtered[at] = 1
    for (let x = 0; x < row; x++) filtered[at + 1 + x] = (rgba[y * row + x]! - (x >= 4 ? rgba[y * row + x - 4]! : 0)) & 0xFF
  }
  const header = new Uint8Array(13)
  const view = new DataView(header.buffer)
  view.setUint32(0, width)
  view.setUint32(4, height)
  header.set([8, 6, 0, 0, 0], 8)
  const parts = [new Uint8Array([0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]), chunk('IHDR', header), chunk('IDAT', await zlib(filtered)), chunk('IEND', new Uint8Array())]
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0))
  let at = 0
  for (const part of parts) {
    out.set(part, at)
    at += part.length
  }
  return out
}
