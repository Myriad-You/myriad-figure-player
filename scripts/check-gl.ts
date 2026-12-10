// Draws the test figure with this player on a real WebGL2 in headless Chromium, unlit and in every light, and fails
// when a shader does not compile, a program does not link, the context reports an error, or a light leaves the frame
// as it was. The player's unit tests run on a stand-in WebGL that compiles nothing: a shader the GPU refuses (a GLSL
// reserved word for a name, say) only shows on a real one, and the player then draws on without that pass, silently.
//
//   pnpm check-gl [--software] [--engine chromium|firefox|webkit]
//
// --software draws with SwiftShader (no GPU, as on CI). Browsers come from `pnpm exec playwright install <engine>`.

import type { GlReport } from './check-gl.page'
import { readFileSync } from 'node:fs'
import process from 'node:process'
import { build } from 'esbuild'
import { chromium, firefox, webkit } from 'playwright'

const FIGURE = new URL('../src/fixtures/test-figure/', import.meta.url)
/** The canvas: a site card's size in CSS pixels. Its buffer is the package's own pixels, at most (runtimePolicy.ts). */
const WIDTH = 470
const HEIGHT = 627

async function pageScript(): Promise<string> {
  const bundled = await build({
    entryPoints: [new URL('check-gl.page.ts', import.meta.url).pathname],
    bundle: true,
    format: 'iife',
    globalName: 'MyriadGl',
    platform: 'browser',
    target: 'es2022',
    write: false,
    logLevel: 'warning',
  })
  return bundled.outputFiles[0]!.text
}

async function main(): Promise<void> {
  const argv = process.argv.slice(2)
  const software = argv.includes('--software')
  const at = argv.indexOf('--engine')
  const engine = at >= 0 ? argv[at + 1] : 'chromium'
  const browserType = { chromium, firefox, webkit }[engine ?? '']
  if (!browserType) throw new Error(`no engine ${engine}: chromium, firefox or webkit`)
  const unknown = argv.filter((arg, i) => arg.startsWith('--') ? !['--software', '--engine'].includes(arg) : argv[i - 1] !== '--engine')
  if (unknown.length > 0) throw new Error(`unknown argument ${unknown[0]}\nusage: check-gl [--software] [--engine chromium|firefox|webkit]`)

  const manifest = JSON.parse(readFileSync(new URL('manifest.json', FIGURE), 'utf8'))
  const atlas = readFileSync(new URL('atlas.png', FIGURE))
  const browser = await browserType.launch({
    headless: true,
    args: engine !== 'chromium' ? [] : software ? ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] : ['--enable-unsafe-swiftshader'],
    // Firefox turns WebGL off on a machine without a GPU it trusts (a CI runner); asked to, it draws with Mesa's.
    ...(engine === 'firefox' ? { firefoxUserPrefs: { 'webgl.force-enabled': true } } : {}),
  })
  try {
    const page = await browser.newPage()
    const pageErrors: string[] = []
    page.on('pageerror', error => pageErrors.push(error.message))
    await page.route('http://figure.test/**', (route) => {
      const path = new URL(route.request().url()).pathname
      if (path === '/') return route.fulfill({ contentType: 'text/html', body: '<!doctype html><meta charset="utf-8"><body></body>' })
      if (path === '/atlas.png') return route.fulfill({ contentType: 'image/png', body: atlas })
      return route.fulfill({ status: 404 })
    })
    await page.goto('http://figure.test/')
    await page.addScriptTag({ content: await pageScript() })
    const request = JSON.stringify({ manifest, width: WIDTH, height: HEIGHT })
    const report = await page.evaluate(`MyriadGl.check(${request})`) as GlReport
    console.log(`${engine} on ${report.renderer}: ${report.compiled} shaders compiled (${report.sources} different), ${report.linked} programs linked`)
    for (const [name, changed] of Object.entries(report.lights)) console.log(`  ${name}: ${changed} pixels changed`)
    for (const [name, covered] of Object.entries(report.drawn)) console.log(`  ${name}: ${covered} pixels drawn`)
    const problems = [...report.failures, ...pageErrors.map(message => `page: ${message}`)]
    if (report.glError !== 0) problems.push(`gl.getError() is ${report.glError} after the frames`)
    if (report.linked === 0) problems.push('no program was linked')
    for (const [name, changed] of Object.entries(report.lights)) {
      if (changed === 0) problems.push(`the light ${name} left the frame as it was: its pass did not draw`)
    }
    for (const [name, covered] of Object.entries(report.drawn)) {
      if (covered === 0) problems.push(`nothing was drawn in the frame ${name}`)
    }
    if (problems.length > 0) throw new Error(`the player's GL does not hold up on ${report.renderer}:\n${problems.join('\n')}`)
  }
  finally {
    await browser.close()
  }
}

main().catch((error: unknown) => {
  console.error(error instanceof Error ? error.message : error)
  process.exit(1)
})
