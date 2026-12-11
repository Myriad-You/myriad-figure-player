// Reference pictures from Chromium for rust/src/arm3d/canvas.rs: `composeArm3DPicture` (arm3dPrepare.ts) run in the
// browser on a small atlas of noise, opaque and translucent, over rectangles that land between pixels, draws scaled up
// and down, layers reaching past the picture's edges, draws that read past their own region into its neighbours, and
// layers under the `blur()` filter.
// The pictures are the browser's own (its legacy bitmap sampler, its blending, its getImageData), so when a Chromium
// draws them another way, the test that reads them says so. Run from the repository root, with Chromium from
// `pnpm exec playwright install chromium`:
//
//   pnpm exec tsx rust/scripts/canvas-oracle.ts > rust/fixtures/canvas-oracle.json

import { join } from 'node:path'
import process from 'node:process'
import { deflateSync } from 'node:zlib'
import { build } from 'esbuild'
import { chromium } from 'playwright'

const WIDTH = 40
const HEIGHT = 24

let seed = 20261211
const random = () => {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
  return seed / 2 ** 32
}

// The atlas, straight: its left half opaque, its right translucent, each pixel its own colour.
const atlas = new Uint8Array(WIDTH * HEIGHT * 4)
for (let i = 0; i < WIDTH * HEIGHT; i++) {
  const x = i % WIDTH
  for (let c = 0; c < 3; c++) atlas[i * 4 + c] = Math.floor(random() * 256)
  atlas[i * 4 + 3] = x < WIDTH / 2 ? 255 : Math.floor(random() * 256)
}

const crcTable = Array.from({ length: 256 }, (_, n) => {
  let c = n
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1
  return c >>> 0
})
const crc = (bytes: Uint8Array) => {
  let c = 0xffffffff
  for (const b of bytes) c = crcTable[(c ^ b) & 255]! ^ (c >>> 8)
  return (c ^ 0xffffffff) >>> 0
}
const chunk = (type: string, data: Uint8Array) => {
  const out = Buffer.alloc(12 + data.length)
  out.writeUInt32BE(data.length, 0)
  out.write(type, 4, 'latin1')
  Buffer.from(data).copy(out, 8)
  out.writeUInt32BE(crc(out.subarray(4, 8 + data.length)), 8 + data.length)
  return out
}
const png = () => {
  const header = Buffer.alloc(13)
  header.writeUInt32BE(WIDTH, 0)
  header.writeUInt32BE(HEIGHT, 4)
  header[8] = 8
  header[9] = 6
  const rows = Buffer.alloc(HEIGHT * (WIDTH * 4 + 1))
  for (let y = 0; y < HEIGHT; y++) Buffer.from(atlas.subarray(y * WIDTH * 4, (y + 1) * WIDTH * 4)).copy(rows, y * (WIDTH * 4 + 1) + 1)
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', header), chunk('IDAT', deflateSync(rows)), chunk('IEND', new Uint8Array())])
}

interface Layer { x: number; y: number; w: number; h: number; atlas: { x: number; y: number; w: number; h: number } }
const layer = (x: number, y: number, w: number, h: number, [ax, ay, aw, ah]: number[]): Layer =>
  ({ x, y, w, h, atlas: { x: ax! / WIDTH, y: ay! / HEIGHT, w: aw! / WIDTH, h: ah! / HEIGHT } })
// A region inside the atlas, so that reading past it reads its neighbours.
const region = (w: number, h: number) => {
  const x = 1 + Math.floor(random() * (WIDTH - w - 2)) + (random() < 0.3 ? 0.5 : 0)
  const y = 1 + Math.floor(random() * (HEIGHT - h - 2))
  return [x, y, w, h]
}

const jobs: Array<{ rect: number[]; size?: number[]; blur?: number; layers: Layer[] }> = [
  // One canvas pixel a pixel, landing between pixels (as an arm picture lands).
  { rect: [3.625, 1.25, 20.75, 14], layers: [layer(5.3, 2.7, 9, 8, [4, 3, 9, 8]), layer(9.875, 6.1, 12, 7, [22, 10, 12, 7])] },
  // A rectangle a little narrower than its pixels: every column a little scaled.
  { rect: [812.4, 913, 16.25, 12], layers: [layer(813.0, 912.5, 15, 10, [2, 2, 15, 10]), layer(818.625, 915.2, 9, 9, [25, 6, 9, 9])] },
  // Layers reaching past the picture's edges.
  { rect: [10.2, 10.7, 14.5, 9.3], layers: [layer(6.4, 8.9, 12, 9, [3, 5, 12, 9]), layer(17.3, 13.1, 11, 10, [21, 8, 11, 10])] },
]
// Regions at the atlas's own edges, where the sampler is held.
jobs.push({ rect: [0.3, 0.4, 12.5, 10.25], layers: [layer(0.7, 0.9, 7.5, 6.25, [0, 0, 6, 5]), layer(5.2, 4.6, 8.4, 6.6, [WIDTH - 7, HEIGHT - 6, 7, 6])] })
jobs.push({ rect: [2.1, 3.3, 15.4, 12.9], size: [11, 17], layers: [layer(1.6, 2.4, 9.3, 11.7, [0, HEIGHT - 9, 8, 9]), layer(8.1, 3.9, 9.9, 8.3, [WIDTH - 9, 0, 9, 7])] })
for (let n = 0; n < 45; n++) {
  const rect = [random() * 20 - 5, random() * 20 - 5, 8 + random() * 12, 6 + random() * 10]
  const sized = n % 3 !== 0
  const size = sized ? [Math.max(4, Math.round(rect[2]! * (0.6 + random() * 0.9))), Math.max(4, Math.round(rect[3]! * (0.6 + random() * 0.9)))] : undefined
  const layers = Array.from({ length: 1 + (n % 3) }, () => {
    const [ax, ay, aw, ah] = region(4 + Math.floor(random() * 10), 4 + Math.floor(random() * 8))
    const scale = random() < 0.4 ? 1 : 0.7 + random() * 0.8
    return layer(rect[0]! - 3 + random() * rect[2]!, rect[1]! - 3 + random() * rect[3]!, aw! * scale + random() * 0.6, ah! * scale + random() * 0.6, [ax!, ay!, aw!, ah!])
  })
  jobs.push({ rect, size, layers })
}

// Blurred (`filter = blur()`), the layers well inside the picture: the box filters' widths odd and even, and none.
for (const [n, blur] of [0.8, 1.3, 2, 3, 4.7, 1.7, 3.5].entries()) {
  const rect = [-8.3 + n, -7.7, 44.5, 40.25]
  const size = n % 2 ? [Math.round(rect[2]! * 1.1), Math.round(rect[3]! * 0.9)] : undefined
  jobs.push({ rect, size, blur, layers: [layer(9.4 + n, 8.6, 9.5, 8.25, [3, 4, 9, 8]), layer(13.1, 11.7 - n / 2, 6.6, 7.3, [24, 9, 6, 7])] })
}
// One whose layer's reach past the picture shows: drawn as the canvas would, a column lands a pixel over.
jobs.push({ rect: [-8.3, -7.7, 44.5, 40.25], blur: 5.5, layers: [layer(9.4, 8.6, 9.5, 8.25, [3, 4, 9, 8]), layer(13.1, 11.7, 6.6, 7.3, [24, 9, 6, 7])] })

const bundled = await build({
  entryPoints: [join(import.meta.dirname, 'canvas-oracle.page.ts')],
  bundle: true, format: 'iife', globalName: 'CanvasOracle', platform: 'browser', target: 'es2022', write: false, logLevel: 'warning',
})
const browser = await chromium.launch({ headless: true, args: ['--enable-gpu', '--ignore-gpu-blocklist'] })
try {
  const page = await browser.newPage({ deviceScaleFactor: 1 })
  page.on('pageerror', error => console.error(`page: ${error.message}`))
  await page.route('http://figure.test/**', route => {
    const path = new URL(route.request().url()).pathname
    if (path === '/') return route.fulfill({ contentType: 'text/html', body: '<!doctype html><meta charset="utf-8"><body></body>' })
    if (path === '/atlas.png') return route.fulfill({ contentType: 'image/png', body: png() })
    return route.fulfill({ status: 404 })
  })
  await page.goto('http://figure.test/')
  await page.addScriptTag({ content: bundled.outputFiles[0]!.text })
  const pictures = await page.evaluate(`CanvasOracle.run(${JSON.stringify(jobs)})`) as number[][]
  process.stdout.write(`${JSON.stringify({
    browser: browser.version(),
    // Skia blends on the CPU in each machine's own vector code, so where it was drawn is part of the picture.
    platform: `${process.platform}-${process.arch}`,
    atlas: { width: WIDTH, height: HEIGHT, rgba: [...atlas] },
    jobs: jobs.map((job, i) => ({ ...job, pixels: pictures[i] })),
  })}\n`)
} finally {
  await browser.close()
}
