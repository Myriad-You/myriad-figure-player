// Checks the built package (after `pnpm build`) for what its entries load up front: following each entry's static
// imports through dist/, none of the files reached may hold the modelled arm's classes (they belong in
// arm3dRuntime.js, loaded on demand by arm3dLoad.ts), and every dynamic import must name a file that is there. A
// static import of anything in arm3dArm.ts or arm3dView.ts from the rest of the player pulls that code back into a
// chunk the entry loads, while arm3dRuntime.js stays where it was: this looks for the code, not the chunk's name.
//
//   pnpm check-entry-split

import { existsSync, readFileSync } from 'node:fs'
import { dirname, join, relative } from 'node:path'
import process from 'node:process'
import { fileURLToPath } from 'node:url'
import { gzipSync } from 'node:zlib'

const DIST = fileURLToPath(new URL('../dist/', import.meta.url))
const ENTRIES = ['index.js', 'contract.js', 'workbench.js', 'internals.js']
const LAZY = 'arm3dRuntime.js'
/** The modelled arm's classes, as the bundler declares them (`var Arm3DView = class {`, maybe renamed `Arm3DView$1`). */
const ARM_CODE = /\b(Arm3D(?:Side|View|Motion|ClothSim))\$?\d*\s*=\s*class\b/

// `import … from './x'`, `export … from './x'` and `import './x'`; not `import('./x')`.
const STATIC = /\b(?:from|import)\s*["'](\.{1,2}\/[^"']+)["']/g
const DYNAMIC = /import\(\s*["'](\.{1,2}\/[^"']+)["']\s*\)/g

function specifiers(file: string, pattern: RegExp): string[] {
  const text = readFileSync(file, 'utf8')
  return [...text.matchAll(pattern)].map(match => join(dirname(file), match[1]!))
}

let failed = false
function fail(message: string): void {
  console.error(`check-entry-split: ${message}`)
  failed = true
}

const lazy = join(DIST, 'chunks', LAZY)
if (!existsSync(lazy)) fail(`dist/chunks/${LAZY} is not there: is the modelled arm still loaded on demand?`)
else if (!ARM_CODE.test(readFileSync(lazy, 'utf8'))) fail(`dist/chunks/${LAZY} does not hold the modelled arm's classes: is ARM_CODE still how the bundler writes them?`)

for (const entry of ENTRIES) {
  const seen = new Set<string>()
  const queue = [join(DIST, entry)]
  while (queue.length > 0) {
    const file = queue.pop()!
    if (seen.has(file)) continue
    if (!existsSync(file)) {
      fail(`${relative(DIST, file)}, imported from ${entry}'s graph, is not there`)
      continue
    }
    seen.add(file)
    queue.push(...specifiers(file, STATIC))
    for (const target of specifiers(file, DYNAMIC)) {
      if (!existsSync(target)) fail(`${relative(DIST, file)} imports ${relative(DIST, target)} on demand, which is not there`)
    }
  }
  const files = [...seen]
  for (const file of files) {
    const found = ARM_CODE.exec(readFileSync(file, 'utf8'))
    if (found) fail(`${entry} loads the modelled arm's code up front: ${relative(DIST, file)} declares ${found[1]}`)
  }
  const bytes = files.reduce((sum, file) => sum + gzipSync(readFileSync(file)).length, 0)
  console.log(`${entry}: ${files.length} files up front, ${(bytes / 1024).toFixed(1)} KiB gzipped (unminified)`)
}

if (failed) process.exit(1)
