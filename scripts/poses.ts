// This player's poses of a package taken, and any player's drawn (docs/format.md §9), for setting the three players'
// poses side by side: a pose one of them wrote is drawn by the others as the one that took it drew it.
//
//   pnpm exec tsx scripts/poses.ts <package dir> <requests.json>
//
// requests.json is an array of { driver, seconds, width, height, pose?, to?, share?, takes?, png? }: the driver by the
// TypeScript driver's names, held still otherwise; `pose` a file holding a pose's JSON to draw in place of the frame
// stepped to (with `to`, another's, blended `share` of the way to it); `takes` the file the frame's own pose is written
// to, `png` the picture's. The Rust player does the same with `POSE_OUT` and `POSE_IN` (rust/examples/render.rs), the
// Swift one with the same names (RenderForComparison.swift).

import type { PoseAnswer, PoseRequest } from './poses.page'
import { Buffer } from 'node:buffer'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import process from 'node:process'
import { fileURLToPath } from 'node:url'
import { build } from 'esbuild'
import { chromium } from 'playwright'

interface Asked extends PoseRequest { takes?: string, png?: string }

async function main([dir, file]: string[]): Promise<void> {
  if (!dir || !file) throw new Error('usage: poses.ts <package dir> <requests.json>')
  const asked = JSON.parse(readFileSync(file, 'utf8')) as Asked[]
  const text = (path: string | undefined) => path === undefined ? undefined : readFileSync(path, 'utf8')
  const requests = asked.map(({ takes: _takes, png: _png, ...request }): PoseRequest => ({ ...request, pose: text(request.pose), to: text(request.to) }))
  const bundled = await build({ entryPoints: [fileURLToPath(new URL('poses.page.ts', import.meta.url))], bundle: true, format: 'iife', globalName: 'MyriadPoses', platform: 'browser', target: 'es2022', write: false })
  const browser = await chromium.launch({ headless: true, args: process.platform === 'darwin' ? ['--use-angle=metal'] : ['--enable-unsafe-swiftshader'] })
  try {
    const page = await browser.newPage()
    page.on('pageerror', error => console.error(`page: ${error.message}`))
    await page.route('http://figure.test/**', (route) => {
      const path = new URL(route.request().url()).pathname
      if (path === '/') return route.fulfill({ contentType: 'text/html', body: '<!doctype html><meta charset="utf-8"><body></body>' })
      if (path === '/atlas.png') return route.fulfill({ contentType: 'image/png', body: readFileSync(join(dir!, 'atlas.png')) })
      return route.fulfill({ status: 404 })
    })
    await page.goto('http://figure.test/')
    await page.addScriptTag({ content: bundled.outputFiles[0]!.text })
    const answers = await page.evaluate(`MyriadPoses.run(${readFileSync(join(dir, 'manifest.json'), 'utf8')}, ${JSON.stringify(requests)})`) as PoseAnswer[]
    answers.forEach((answer, i) => {
      const { takes, png, pose } = asked[i]!
      if (takes && answer.taken !== null) writeFileSync(takes, answer.taken)
      if (png) writeFileSync(png, Buffer.from(answer.png, 'base64'))
      console.log(JSON.stringify({ request: i, taken: answer.taken !== null, ...(pose ? { drawn: answer.drawn } : {}) }))
    })
  }
  finally {
    await browser.close()
  }
}

main(process.argv.slice(2)).catch((error: unknown) => {
  console.error(error)
  process.exit(1)
})
