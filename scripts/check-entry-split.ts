// Checks the built package (after `pnpm build`) for what its entries load up front: following each entry's static
// imports through dist/, none of the files reached may hold the modelled arm's code (the arm3d*.ts modules, which
// belong in arm3dRuntime.js, loaded on demand by arm3dLoad.ts), and every dynamic import must name a file that is
// there. A static import of anything in them from the rest of the player pulls that code back into a chunk the entry
// loads, while arm3dRuntime.js stays where it was: this looks for the code, not the chunk's name. The bundler marks
// where each module's code starts (`// src/anime25drig/arm3dMath.ts`); the classes are looked for as well, in case
// it stops doing so.
//
//   pnpm check-entry-split

import { existsSync, readFileSync } from 'node:fs'
import { dirname, join, relative } from 'node:path'
import process from 'node:process'
import { fileURLToPath } from 'node:url'
import { gzipSync } from 'node:zlib'

const DIST = fileURLToPath(new URL('../dist/', import.meta.url))
const ENTRIES = ['index.js', 'contract.js', 'workbench.js', 'internals.js', 'voice.js']
const LAZY = 'arm3dRuntime.js'
/**
 * Where the bundler starts a module of the modelled arm's code: every arm3d*.ts but the loader. This goes by the
 * name: what only the modelled arm uses is named arm3d*, and what the rest of the player uses too is not.
 */
const ARM_MODULE = /^\/\/ (src\/anime25drig\/arm3d(?!Load\.ts)\w*\.ts)$/m
/** The modelled arm's classes, as the bundler declares them (`var Arm3DView = class {`, maybe `Arm3DView$1`, or `class Arm3DView {`). */
const ARM_CLASS = /\b(?:(Arm3D(?:Side|View|Motion|ClothSim))\$?\d*\s*=\s*class\b|class\s+(Arm3D(?:Side|View|Motion|ClothSim))\$?\d*\s*[{e])/

/** The first sign of the modelled arm's code in `text`: a module of it, or one of its classes. */
function armCode(text: string): string | undefined {
  const module = ARM_MODULE.exec(text)
  if (module) return module[1]
  const found = ARM_CLASS.exec(text)
  return found ? (found[1] ?? found[2]) : undefined
}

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
if (!existsSync(lazy)) {
  fail(`dist/chunks/${LAZY} is not there: is the modelled arm still loaded on demand?`)
}
else {
  const text = readFileSync(lazy, 'utf8')
  if (!ARM_MODULE.test(text)) fail(`dist/chunks/${LAZY} has no module marked as the modelled arm's: is ARM_MODULE still how the bundler marks them?`)
  if (!ARM_CLASS.test(text)) fail(`dist/chunks/${LAZY} does not hold the modelled arm's classes: is ARM_CLASS still how the bundler writes them?`)
}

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
    const found = armCode(readFileSync(file, 'utf8'))
    if (found) fail(`${entry} loads the modelled arm's code up front: ${relative(DIST, file)} holds ${found}`)
  }
  const bytes = files.reduce((sum, file) => sum + gzipSync(readFileSync(file)).length, 0)
  console.log(`${entry}: ${files.length} files up front, ${(bytes / 1024).toFixed(1)} KiB gzipped (unminified)`)
}

if (failed) process.exit(1)
