import assert from 'node:assert/strict'
import { Buffer } from 'node:buffer'
import { spawnSync } from 'node:child_process'
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { mostDrawn, readPng, writePng } from './parity'

const [a, b, c] = ['a', 'b', 'c'].map(s => Buffer.from(s))

test('a Rust frame is the picture drawn at least twice and more than any other', () => {
  assert.equal(mostDrawn([a, Buffer.from('a')]), a)
  assert.equal(mostDrawn([a, b, a]), a)
  assert.equal(mostDrawn([a, b, b, c]), b)
  assert.equal(mostDrawn([a, b]), undefined)
  assert.equal(mostDrawn([a, b, c]), undefined)
  assert.equal(mostDrawn([a, b, a, b]), undefined)
  assert.equal(mostDrawn([a]), undefined)
  assert.equal(mostDrawn([]), undefined)
})

// A stand-in for rust/examples/render.rs that draws, one draw after another, the pictures it is given in turn (none for
// a null, exiting as if it had).
function stand(pictures: Array<string | null>): { dir: string, run: (cases: string[]) => { status: number | null, out: string, kept: (name: string) => number, draws: number } } {
  const dir = mkdtempSync(join(tmpdir(), 'parity-test-'))
  pictures.forEach((tone, i) => tone !== null && writeFileSync(join(dir, `${i}.png`), writePng({ width: 1, height: 1, rgba: Uint8Array.from([Number(tone), 0, 0, 255]) })))
  writeFileSync(join(dir, 'next'), '0')
  const render = join(dir, 'render')
  writeFileSync(render, `#!/bin/sh\nn=$(cat "${dir}/next")\n[ -f "${dir}/$n.png" ] && cp "${dir}/$n.png" "$6"\necho $((n + 1)) > "${dir}/next"\n`)
  chmodSync(render, 0o755)
  writeFileSync(join(dir, 'manifest.json'), JSON.stringify({ anime25dPlayback: { pixelCanvas: { width: 10, height: 10 } } }))
  return {
    dir,
    run: (cases) => {
      writeFileSync(join(dir, 'cases.json'), JSON.stringify(cases.map(name => ({ name, driver: {}, seconds: 0, width: 10, height: 10 }))))
      const run = spawnSync(process.execPath, ['--import', 'tsx', join(import.meta.dirname, 'parity.ts'), 'run', dir, join(dir, 'out'), join(dir, 'cases.json'), '--ports', 'rs', '--rust', render], { encoding: 'utf8' })
      return {
        status: run.status,
        out: run.stdout + run.stderr,
        kept: name => readPng(readFileSync(join(dir, 'out', `rs-${name}.png`))).rgba[0]!,
        draws: Number(readFileSync(join(dir, 'next'), 'utf8')),
      }
    },
  }
}

test('each Rust frame is drawn twice, and again while the draws differ, keeping the one drawn most', () => {
  // Two the same; then two that differ, settled by the third; then four all different, settled by the fifth.
  const { dir, run } = stand(['10', '10', '20', '30', '30', '40', '50', '60', '70', '40'])
  try {
    const got = run(['same', 'third', 'fifth'])
    assert.equal(got.status, 0, got.out)
    assert.deepEqual([got.kept('same'), got.kept('third'), got.kept('fifth')], [10, 30, 40])
    assert.equal(got.draws, 10)
    assert.match(got.out, /rs: 3 frames in .* \(2 drawn more than twice: two draws differed\)/)
  }
  finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test('a Rust frame that five draws do not settle is an error', () => {
  const { dir, run } = stand(['10', '20', '30', '40', '50', '50'])
  try {
    const got = run(['unsettled'])
    assert.equal(got.status, 1)
    assert.equal(got.draws, 5)
    assert.match(got.out, /unsettled: the Rust render drew 5 times without one picture drawn more than any other/)
  }
  finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test('a draw that leaves no picture is an error, not the one before it again', () => {
  const { dir, run } = stand(['10', null, '10'])
  try {
    const got = run(['missing'])
    assert.equal(got.status, 1)
    assert.equal(got.draws, 2)
    assert.match(got.out, /no such file/)
  }
  finally {
    rmSync(dir, { recursive: true, force: true })
  }
})
