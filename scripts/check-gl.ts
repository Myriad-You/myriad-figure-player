// Draws the test figure with this player on a real WebGL2 (Chromium, Firefox or WebKit), unlit and in every light, and
// a figure with modelled arms, and fails when a shader does not compile, a program does not link, the context reports
// an error, a light leaves the frame as it was, a modelled hand's skin is on the light's surface at its sleeve's height, a pick
// finds a modelled arm where it is not drawn, or not where it is, a frame
// is drawn without the figure whole, or the atlas is read other
// than a canvas on the CPU reads it (only Chromium with a GPU can: with --software it cannot show). The player's unit
// tests run on a stand-in WebGL that compiles nothing: a shader the GPU refuses (a GLSL reserved word for a name, say)
// only shows on a real one, and the player then draws on without that pass, silently.
//
//   pnpm check-gl [--software] [--headed] [--engine chromium|firefox|webkit]
//
// --software draws Chromium with SwiftShader (no GPU, as on CI), in Playwright's headless shell. Without it Chromium
// is the full browser in its new headless mode, which draws with the machine's GPU (ANGLE on Metal, D3D or Vulkan;
// the renderer is printed). Firefox and WebKit draw with what the machine has. Browsers come from
// `pnpm exec playwright install <engine>`. --headed opens a window (on a Linux runner, under xvfb-run): Firefox
// headless there has no WebGL.

import type { GlReport } from './check-gl.page'
import { readFileSync } from 'node:fs'
import process from 'node:process'
import { fileURLToPath } from 'node:url'
import { build } from 'esbuild'
import { chromium, firefox, webkit } from 'playwright'

const FIGURE = new URL('../src/fixtures/test-figure/', import.meta.url)
/** The canvas: a site card's size in CSS pixels. Its buffer is the package's own pixels, at most (runtimePolicy.ts). */
const WIDTH = 470
const HEIGHT = 627
/**
 * The programs the frames must have linked, by what they draw (check-gl.page.ts programName), the layers' at least
 * twice (first, and back from the other variants), and the modelled arms' eight (arm3dView.ts). One missing is a path
 * of the player's this check no longer takes: a threshold moved, say, so that a size no longer takes its variant.
 */
const PROGRAMS = ['layers', 'light', 'bust fade', 'spinner', 'layers (LOD bias)', 'layers (Catmull-Rom)', 'layers', 'layers (Catmull-Rom, by level)']
const ARM_PROGRAMS = 8

async function pageScript(): Promise<string> {
  const bundled = await build({
    entryPoints: [fileURLToPath(new URL('check-gl.page.ts', import.meta.url))],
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
  const headed = argv.includes('--headed')
  const at = argv.indexOf('--engine')
  const engine = at >= 0 ? argv[at + 1] : 'chromium'
  const browserType = { chromium, firefox, webkit }[engine ?? '']
  if (!browserType) throw new Error(`no engine ${engine}: chromium, firefox or webkit`)
  const unknown = argv.filter((arg, i) => arg.startsWith('--') ? !['--software', '--headed', '--engine'].includes(arg) : argv[i - 1] !== '--engine')
  if (unknown.length > 0) throw new Error(`unknown argument ${unknown[0]}\nusage: check-gl [--software] [--headed] [--engine chromium|firefox|webkit]`)

  const manifest = JSON.parse(readFileSync(new URL('manifest.json', FIGURE), 'utf8'))
  const atlas = readFileSync(new URL('atlas.png', FIGURE))
  const browser = await browserType.launch({
    headless: !headed,
    args: engine === 'chromium' && software ? ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'] : [],
    // The headless shell has no GPU: the full browser, headless, has.
    ...(engine === 'chromium' && !software ? { channel: 'chromium' } : {}),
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
    const refused = await page.evaluate('MyriadGl.webgl2()') as string | null
    if (refused) throw new Error(`${engine}: ${refused}`)
    const request = JSON.stringify({ manifest, width: WIDTH, height: HEIGHT })
    const report = await page.evaluate(`MyriadGl.check(${request})`) as GlReport
    console.log(`${engine} on ${report.renderer}: ${report.compiled} shaders compiled (${report.sources} different), ${report.linked} programs linked`)
    console.log(`  programs: ${report.programs.join(', ')}`)
    for (const [name, changed] of Object.entries(report.lights)) console.log(`  ${name}: ${changed} pixels changed`)
    console.log(`  spinner: ${report.spinner} pixels changed`)
    console.log(`  cast on a garment: ${report.cast.collar} pixels by a collar, ${report.cast.cord} by a cord, ${report.cast.hair} by locks' soft edges; hair's shadow on skin: ${report.cast.lock} by a lock, ${report.cast.arm} by modelled arms, ${report.cast.sharpened} otherwise by a sharpened lock`)
    console.log(`  tint: ${report.tint.changed} pixels changed, ${report.tint.exact} to the lightness times the tint's`)
    for (const [name, covered] of Object.entries(report.drawn)) console.log(`  ${name}: ${covered} pixels drawn`)
    const { finer: [down, mixed, whole] } = report
    console.log(`  a head packed finer, pixels otherwise than packed evenly by over 2 (over 10; at most): ${[down, mixed, whole].map(([some, much, most], i) => `${some} (${much}; ${most}) at ${[1.3, 1.5, 2][i]} times the atlas's size`).join(', ')}`)
    const { page: pageRead, worker: workerRead, plain, translucent, inWorker } = report.reads
    console.log(`  atlas read: ${pageRead} bytes off a CPU canvas's on the page, ${workerRead} in the worker; a plain canvas is ${plain} off (${translucent} semi-transparent pixels)`)
    console.log(`  modelled arms: ${report.arms.modelled.join(', ') || 'none'}; the left's skin ${report.arms.skin} pixels, ${report.arms.low} of them at a sleeve's height on the surface`)
    const { picks } = report.arms
    console.log(`  picking them: ${picks.drawn} points on them (${picks.front} under what is drawn in front), ${picks.clear} off them, ${picks.wrong.length} wrong`)
    const problems = [...report.failures, ...pageErrors.map(message => `page: ${message}`)]
    if (pageRead + workerRead > 0) problems.push(`the atlas is not read as a canvas on the CPU reads it: ${pageRead} bytes off on the page, ${workerRead} in the worker`)
    if (!inWorker) problems.push('the atlas was not read in a worker')
    if (translucent === 0) problems.push('the atlas has no semi-transparent pixel: its reads show nothing')
    if (report.glError !== 0) problems.push(`gl.getError() is ${report.glError} after the frames`)
    const linked = [...report.programs]
    for (const name of PROGRAMS) {
      const at = linked.indexOf(name)
      if (at < 0) problems.push(`no ${name} program was linked`)
      else linked.splice(at, 1)
    }
    const armPrograms = report.programs.filter(name => name.startsWith('arm ')).length
    if (armPrograms !== ARM_PROGRAMS) problems.push(`${armPrograms} programs of the modelled arms linked, not ${ARM_PROGRAMS}`)
    if (report.arms.modelled.join() !== 'L,R') problems.push(`the modelled arms taken in are ${report.arms.modelled.join() || 'none'}, not L and R`)
    for (const warning of report.arms.warned) problems.push(`arms: ${warning}`)
    if (report.arms.skin < 100) problems.push(`the left modelled arm draws next to no skin: ${report.arms.skin} pixels`)
    if (picks.drawn < 40 || picks.front < 10 || picks.clear < 100) problems.push(`too few points of the modelled arms were picked at: ${picks.drawn} on them, ${picks.front} under what is in front, ${picks.clear} off them`)
    if (picks.wrong.length > 0) problems.push(`a pick of the modelled arms is not what is drawn at ${picks.wrong.length} points: ${picks.wrong.slice(0, 6).join('; ')}`)
    if (report.arms.low > 0) problems.push(`the figure's surface for the light has ${report.arms.low} pixels of a modelled arm's hand at its sleeve's height`)
    if (report.cast.collar < 10) problems.push(`a collar casts next to no shadow on the garment by it: on ${report.cast.collar} pixels of a row`)
    if (report.cast.cord < 10) problems.push(`a thin cord casts next to no shadow on the garment by it: on ${report.cast.cord} pixels of a row`)
    if (report.cast.hair > 0) problems.push(`the soft edges of locks cast a collar's shadow on the garment by it, on ${report.cast.hair} pixels of a row`)
    if (report.cast.lock < 10) problems.push(`a lock of hair casts next to none of hair's shadow on the skin by it: on ${report.cast.lock} pixels of a row`)
    if (report.cast.sharpened > 2) problems.push(`a lock of hair with sharpened edges casts another hair's shadow than one without, on ${report.cast.sharpened} pixels of a row`)
    if (report.cast.arm > 0) problems.push(`modelled arms' edges cast hair's shadow on the skin by them, on ${report.cast.arm} pixels of a row`)
    // What averages out a level down shows where it is read whole: at rest, up close, over most of the head.
    // Rounding alone parts a few pixels here and there by 3 to 5, some hundreds of them in Firefox on a software GL. Level
    // 0 read parts them by up to its check, and a small share of it a great many by a little: so both are held to.
    if (down[0] > 500 || down[2] > 10) problems.push(`a head packed finer is not read a level down where it is drawn smaller than it is: ${down[0]} pixels show its finer detail, by up to ${down[2]}`)
    if (mixed[0] < 10_000 || mixed[1] > 1000) problems.push(`a head packed finer is not read mostly a level down at 1.5 times: ${mixed[0]} pixels show its finer detail, ${mixed[1]} of them much of it`)
    if (whole[1] < 10_000) problems.push(`a head packed finer is not read whole up close: only ${whole[1]} pixels show its finer detail`)
    if (report.spinner === 0) problems.push('the spinner sticker left the frame as it was')
    // The rest is where something is drawn half over the top (hair ends, soft edges).
    if (report.tint.changed === 0 || report.tint.exact < report.tint.changed * 0.8) problems.push(`the tint is not drawn as the shifted colour multiplied: ${report.tint.exact} of ${report.tint.changed} pixels`)
    for (const [name, changed] of Object.entries(report.lights)) {
      if (changed === 0) problems.push(`the light ${name} left the frame as it was: its pass did not draw`)
    }
    for (const [name, covered] of Object.entries(report.drawn)) {
      if (covered === 0) problems.push(`nothing was drawn in the frame ${name}`)
      // Half of what the figure covers whole: the frames differ in how the atlas is sampled and how the figure
      // breathes, not in whether it is there.
      const whole = report.whole[name]
      if (whole !== undefined && covered < whole / 2) problems.push(`the frame ${name} has ${covered} pixels of the figure's ${whole}: it was not drawn whole`)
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
