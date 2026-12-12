// Reference mip levels from Chromium for rust/src/arm3d/view.rs (`upload`): a picture of noise, odd across at every
// level, uploaded straight as `arm3DTexture` uploads it (pixelTexture.ts), `generateMipmap`ped and each level read back.
// The levels are the browser's own (ANGLE on Metal where the parity runs draw), so when a Chromium makes them another
// way, the test that reads them says so. Run from the repository root, with Chromium from
// `pnpm exec playwright install chromium`:
//
//   pnpm exec tsx rust/scripts/arm-picture-levels.ts > rust/fixtures/arm-picture-levels.json

import process from 'node:process'
import { chromium } from 'playwright'

const WIDTH = 21
const HEIGHT = 11

let seed = 20261212
const random = () => {
  seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
  return seed / 2 ** 32
}
const pixels = Array.from({ length: WIDTH * HEIGHT * 4 }, () => Math.floor(random() * 256))

const browser = await chromium.launch({ headless: true, args: ['--enable-gpu', '--ignore-gpu-blocklist'] })
try {
  const page = await browser.newPage()
  await page.setContent('<canvas></canvas>')
  const got = await page.evaluate(([width, height, pixels]) => {
    const gl = document.querySelector('canvas')!.getContext('webgl2')!
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, 0)
    const texture = gl.createTexture()
    gl.bindTexture(gl.TEXTURE_2D, texture)
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(pixels))
    gl.generateMipmap(gl.TEXTURE_2D)
    gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer())
    const levels: number[][] = []
    for (let level = 1, w = width, h = height; w > 1 || h > 1; level++) {
      w = Math.max(1, w >> 1)
      h = Math.max(1, h >> 1)
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, level)
      const out = new Uint8Array(w * h * 4)
      gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, out)
      levels.push([...out])
    }
    const info = gl.getExtension('WEBGL_debug_renderer_info')
    return { levels, renderer: info ? String(gl.getParameter(info.UNMASKED_RENDERER_WEBGL)) : 'unknown' }
  }, [WIDTH, HEIGHT, pixels] as const)
  console.error(`levels from ${got.renderer}`)
  const row = (bytes: number[]) => JSON.stringify(bytes)
  process.stdout.write(`{\n "width": ${WIDTH},\n "height": ${HEIGHT},\n "pixels": ${row(pixels)},\n "levels": [\n  ${got.levels.map(row).join(',\n  ')}\n ]\n}\n`)
}
finally {
  await browser.close()
}
