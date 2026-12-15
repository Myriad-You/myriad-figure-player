// Reference coverages from Chromium for `coverage` in rust/src/arm3d/prepare.rs: outlines filled even-odd and softened
// under `filter = blur()` on a canvas, as `coverage` in arm3dPrepare.ts fills them. The outlines lie on whole pixels,
// so that the fill is the same in any rasterizer and only the blur is tested: inside the grid and past its edges (what
// lies just past an edge bleeds in), with a hole, scaled, the box filters' widths odd and even, a blur too small to run,
// and none. Run from the repository root, with Chromium from `pnpm exec playwright install chromium`:
//
//   pnpm exec tsx rust/scripts/coverage-oracle.ts > rust/fixtures/coverage-oracle.json

import process from 'node:process'
import { chromium } from 'playwright'

type Ring = Array<[number, number]>
const rect = (x0: number, y0: number, x1: number, y1: number): Ring => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]

const cases: Array<{ w: number; h: number; scale: number; blur: number; rings: Ring[] }> = [
  // Well inside.
  { w: 24, h: 20, scale: 1, blur: 2, rings: [rect(6, 5, 15, 13)] },
  // Past the left and top edges.
  { w: 24, h: 20, scale: 1, blur: 2, rings: [rect(-4, -3, 9, 8)] },
  // Scaled, past the right and bottom edges.
  { w: 24, h: 20, scale: 2, blur: 3, rings: [rect(5, 4, 14, 12)] },
  // A hole, the deviation a last bit under 2 (as `2 * scale` may be).
  { w: 24, h: 20, scale: 1, blur: 1.9999999999999996, rings: [rect(2, 2, 20, 17), rect(8, 6, 14, 12)] },
  // A column a pixel wide reaching a pixel past the left edge, under an even box.
  { w: 30, h: 24, scale: 1, blur: 4.7, rings: [rect(-1, 3, 1, 20)] },
  // An L reaching past the bottom, scaled by a quarter-step.
  { w: 28, h: 24, scale: 1.25, blur: 2.5, rings: [[[4, 4], [12, 4], [12, 12], [20, 12], [20, 24], [4, 24]]] },
  // Too small a blur to run: as unblurred.
  { w: 20, h: 16, scale: 1, blur: 0.5, rings: [rect(-2, 3, 9, 20)] },
  // None.
  { w: 20, h: 16, scale: 1, blur: 0, rings: [rect(-2, 3, 9, 20)] },
]

const browser = await chromium.launch({ headless: true })
try {
  const page = await browser.newPage({ deviceScaleFactor: 1 })
  page.on('pageerror', error => console.error(`page: ${error.message}`))
  // As `coverage` (src/anime25drig/arm3dPrepare.ts) draws: a canvas read often, so drawn on the CPU.
  const alphas = await page.evaluate(`(${String((all: typeof cases) => all.map(({ w, h, scale, blur, rings }) => {
    const canvas = document.createElement('canvas')
    canvas.width = w
    canvas.height = h
    const context = canvas.getContext('2d', { willReadFrequently: true })!
    if (blur > 0) context.filter = `blur(${blur}px)`
    context.fillStyle = '#fff'
    context.beginPath()
    for (const ring of rings) {
      ring.forEach(([x, y], i) => (i === 0 ? context.moveTo(x * scale, y * scale) : context.lineTo(x * scale, y * scale)))
      context.closePath()
    }
    context.fill('evenodd')
    const data = context.getImageData(0, 0, w, h).data
    return Array.from({ length: w * h }, (_, i) => data[i * 4 + 3]!)
  }))})(${JSON.stringify(cases)})`) as number[][]
  // (Unblurred, the fill is whole pixels: 0 or 255, or the outlines are not on whole pixels.)
  for (const [i, c] of cases.entries()) {
    if (c.blur < 1 && alphas[i]!.some(a => a !== 0 && a !== 255)) throw new Error(`case ${i}: a fill off whole pixels`)
  }
  process.stdout.write(`${JSON.stringify({
    browser: browser.version(),
    platform: `${process.platform}-${process.arch}`,
    cases: cases.map((c, i) => ({ ...c, alpha: alphas[i] })),
  })}\n`)
} finally {
  await browser.close()
}
