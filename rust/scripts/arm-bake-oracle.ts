// Reference bakes from Chromium for `lay` in rust/src/arm3d/bake.rs: the sleeve's bake program (BAKE_VS, BAKE_FS in
// arm3dShaders.ts) drawing small meshes at their own (u, v) from a small picture of noise, as `bakeInto` (arm3dBake.ts)
// draws and blends them. The picture is drawn larger and smaller than its pixels (read from its mipmaps where it has
// them, as the portrait's arm has), over edges that texels' middles lie on, one pass after another, and cut by what lies
// over it, by how far inside its outline a texel is, and by the way the mesh faces. The pixels are the GPU's own (ANGLE on
// Metal where the parity runs draw): its corners on a 256th of a texel, its weights of 8 bits, what it samples to a 16th of a
// byte, its choice of level. Run from the repository root, with Chromium from `pnpm exec playwright install chromium`:
//
//   pnpm exec tsx rust/scripts/arm-bake-oracle.ts > rust/fixtures/arm-bake-oracle.json

import type { Job } from './arm-bake-oracle.page'
import { join } from 'node:path'
import process from 'node:process'
import { build } from 'esbuild'
import { chromium } from 'playwright'

const WIDTH = 33
const HEIGHT = 21
const W = 40
const H = 30

let seed = 20261216
const random = () => {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
  return seed / 2 ** 32
}
// Opaque but for a hole in its middle (the arm's outline).
const picture = Array.from({ length: WIDTH * HEIGHT }, (_, i) => {
  const hole = Math.hypot(i % WIDTH - 16, Math.floor(i / WIDTH) - 10) < 4.3
  return [...Array.from({ length: 3 }, () => Math.floor(random() * 256)), hole ? 0 : 255]
}).flat()

/** A mesh of `across` × `down` cells, its corners moved about by `stray` of a cell. */
const grid = (across: number, down: number, stray: number) => {
  const uv: number[] = []
  const idx: number[] = []
  for (let j = 0; j <= down; j++) {
    for (let i = 0; i <= across; i++) {
      const inside = i > 0 && j > 0 && i < across && j < down
      uv.push((i + (inside ? (random() - 0.5) * stray : 0)) / across, (j + (inside ? (random() - 0.5) * stray : 0)) / down)
      if (i < across && j < down) {
        const k = j * (across + 1) + i
        // (Wound one way and the other, a cell after another: the sleeve's own tubes wind against the bake's rows.)
        if ((i + j) % 2) idx.push(k, k + 1, k + across + 1, k + 1, k + across + 2, k + across + 1)
        else idx.push(k, k + across + 1, k + 1, k + 1, k + across + 1, k + across + 2)
      }
    }
  }
  return { uv, idx }
}
/** The vertices' places in the picture: `x0` to `x1` and `y0` to `y1` of it over the mesh, bent a little. */
const places = (uv: number[], [x0, y0, x1, y1]: number[], bend: number) =>
  Array.from({ length: uv.length / 2 }, (_, i) => {
    const [u, v] = [uv[i * 2]!, uv[i * 2 + 1]!]
    return [x0! + (x1! - x0!) * u + bend * Math.sin(v * 3), y0! + (y1! - y0!) * v + bend * Math.sin(u * 4), Math.cos(u * 2.4)]
  }).flat()
const whole = { minFace: -2, maskFrom: 0, vmax: 2, over: null, inset: 0, rect: [0, 0, 1, 1] }

/** A mesh's (u, v) laid in the box from (`x`, `y`), `w` × `h` of the bake. */
const within = (uv: number[], x: number, y: number, w: number, h: number) => uv.map((v, i) => i % 2 ? y + v * h : x + v * w)

const jobs: Job[] = []
const view = [330, 210]
const rows = [-10, 10]
{
  // Larger than its pixels, every corner on a texel's middle, so that texels' middles lie on the edges two triangles share
  // and on the mesh's own. (Not smaller: in a sliver a GPU may choose one texel's level and the next's differently.)
  const m = grid(9, 7, 0)
  const on = m.uv.map((v, i) => {
    const size = i % 2 ? H : W
    return (Math.round(v * (size - 5) + random() * 2) + 1.5) / size
  })
  jobs.push({ uv: on, idx: m.idx, view, overRows: rows, passes: [{ ...whole, maskFrom: 2, mip: true, at: places(m.uv, [0.05, 0.1, 0.25, 0.3], 0.004) }] })
}
// Smaller than its pixels, a little and more, alike both ways and squeezed across or down; without mipmaps, the same.
for (const mip of [true, false]) {
  for (const [w, h] of [[0.55, 0.5], [0.3, 0.27], [0.25, 0.9], [0.95, 0.2]] as const) {
    const m = grid(3, 3, 0.4)
    jobs.push({ ...m, uv: within(m.uv, 0.03, 0.05, w, h), view, overRows: rows, passes: [{ ...whole, maskFrom: 2, mip, at: places(m.uv, [0.03, 0.04, 0.95, 0.96], 0.015) }] })
  }
}
{
  // One pass after another: what the first leaves (off its picture, seen aslant, past its last row, its hole), the next.
  const m = grid(8, 6, 0.3)
  jobs.push({
    ...m, view, overRows: [-10, 0.5], passes: [
      { ...whole, mip: true, minFace: 0.1, vmax: 0.8, rect: [0.1, 0.1, 0.7, 0.7], at: places(m.uv, [0.02, 0.12, 0.9, 0.75], 0.01) },
      { ...whole, mip: false, maskFrom: 0.3, over: [60, 40, 250, 120, 25], at: places(m.uv, [0.95, 0.9, 0.1, 0.05], 0.02) },
    ],
  })
  // Only so far inside its outline: from a picture laid past the canvas it was cut from (nothing off the canvas), and
  // farther than the hole is wide (found by the nearer ring of samples alone).
  jobs.push({ ...m, view, overRows: rows, passes: [{ ...whole, mip: false, rect: [-0.1, -0.15, 1.3, 1.2], inset: 24, at: places(m.uv, [-0.05, -0.05, 1.05, 1.02], 0.01) }] })
  jobs.push({ ...m, view, overRows: rows, passes: [{ ...whole, mip: false, rect: [0.1, 0.05, 0.8, 0.7], inset: 100, at: places(m.uv, [0.1, 0.05, 0.9, 0.75], 0.01) }] })
}

const bundled = await build({
  entryPoints: [join(import.meta.dirname, 'arm-bake-oracle.page.ts')],
  bundle: true, format: 'iife', globalName: 'ArmBakeOracle', platform: 'browser', target: 'es2022', write: false, logLevel: 'warning',
})
const browser = await chromium.launch({ headless: true, args: ['--enable-gpu', '--ignore-gpu-blocklist'] })
try {
  const page = await browser.newPage()
  await page.addScriptTag({ content: bundled.outputFiles[0]!.text })
  const got = await page.evaluate(`ArmBakeOracle.run(${JSON.stringify({ width: WIDTH, height: HEIGHT, pixels: picture })}, ${W}, ${H}, ${JSON.stringify(jobs)})`) as { baked: number[][], renderer: string }
  console.error(`bakes from ${got.renderer}`)
  const rowsOf = jobs.map((job, i) => `  ${JSON.stringify({ ...job, baked: got.baked[i] })}`)
  process.stdout.write(`{\n "width": ${W},\n "height": ${H},\n "picture": ${JSON.stringify({ width: WIDTH, height: HEIGHT, pixels: picture })},\n "jobs": [\n${rowsOf.join(',\n')}\n ]\n}\n`)
}
finally {
  await browser.close()
}
