import assert from 'node:assert/strict'
import { Buffer } from 'node:buffer'
import { spawnSync } from 'node:child_process'
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import test from 'node:test'
import { checkCase, framesOf, mostDrawn, readPng, writePng } from './parity'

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

const live = { dir: 'live', pixels: { width: 100, height: 200 } }
const next = { dir: 'next', pixels: { width: 100, height: 100 } }
const shown = { name: 'shown', driver: {}, width: 100, height: 200 }

test('a case drawn at several seconds has a frame for each, the size of the package she then has', () => {
  assert.deepEqual(framesOf({ ...shown, seconds: 2 }, { live }), [{ name: 'shown', seconds: 2, size: [100, 200] }])
  // Asked at half a second, a swap is drawn from the frame after it.
  assert.deepEqual(framesOf({ ...shown, seconds: [0.5, 0.52], then: [{ at: 0.5, package: true }] }, { live, next }), [
    { name: 'shown-0.5', seconds: 0.5, size: [100, 200] },
    { name: 'shown-0.52', seconds: 0.52, size: [100, 100] },
  ])
})

test('a case that cannot be drawn as it is written is an error', () => {
  assert.throws(() => framesOf({ ...shown, seconds: [] }, { live }), /later frame/)
  // The same frame twice.
  assert.throws(() => framesOf({ ...shown, seconds: [0.5, 0.505] }, { live }), /later frame/)
  assert.throws(() => framesOf({ ...shown, seconds: 2, then: [{ at: 1, blink: true }, { at: 0.5, blink: true }] }, { live }), /in the order/)
  assert.throws(() => framesOf({ ...shown, seconds: 2, then: [{ at: 1, package: true }] }, { live }), /--next/)
})

test('a case no player would draw as it is written is an error, not two pictures alike', () => {
  const bad = (more: object, message: RegExp) => assert.throws(() => checkCase({ ...shown, seconds: 2, ...more }), message)
  checkCase({ ...shown, driver: { jaw: 1, idleSway: true }, seconds: [1, 2], then: [{ at: 1.9, spinner: 1, driver: { headYaw: 0.5 } }] })
  bad({ driver: { headYow: 1 } }, /no headYow/)
  bad({ driver: { idleSway: 1 } }, /idleSway is a boolean/)
  bad({ then: [{ at: 1, driver: { angleX: 1 } }] }, /no angleX/)
  bad({ then: [{ at: 1, spiner: 1 }] }, /no spiner/)
  bad({ then: [{ at: 2, blink: true }] }, /no frame is drawn after/)
  bad({ then: [{ blink: true }] }, /no frame is drawn after/)
  bad({ then: [{ at: -1, blink: true }] }, /no frame is drawn after/)
  bad({ random: [] }, /one chance/)
  bad({ them: [] }, /no them/)
  bad({ driver: { headYaw: 1.5 } }, /headYaw is -1 to 1/)
})

test('a native render is given what is asked on the way and the frames before the last as a script, and none for one frame of a driver set once', () => {
  const dir = mkdtempSync(join(tmpdir(), 'parity-test-'))
  try {
    for (const [name, height] of [['live', 10], ['next', 20]] as const) {
      mkdirSync(join(dir, name))
      writeFileSync(join(dir, name, 'manifest.json'), JSON.stringify({ anime25dPlayback: { pixelCanvas: { width: 10, height } } }))
    }
    writeFileSync(join(dir, 'pixel.png'), writePng({ width: 1, height: 1, rgba: Uint8Array.from([1, 0, 0, 255]) }))
    // Draws every frame it is asked for, and keeps what it was asked.
    const render = join(dir, 'render')
    writeFileSync(render, `#!${process.execPath}
const { appendFileSync, copyFileSync } = require('node:fs')
const args = process.argv.slice(2)
appendFileSync(${JSON.stringify(join(dir, 'asked'))}, JSON.stringify(args) + '\\n')
const script = args.find(a => a.startsWith('script='))
for (const { file } of [{ file: args[5] }, ...(script ? JSON.parse(script.slice(7)).shots : [])]) copyFileSync(${JSON.stringify(join(dir, 'pixel.png'))}, file)
`)
    chmodSync(render, 0o755)
    writeFileSync(join(dir, 'cases.json'), JSON.stringify([
      { name: 'once', driver: { jaw: 1 }, seconds: 1, width: 10, height: 10 },
      { name: 'way', driver: {}, seconds: [0.5, 1], width: 10, height: 20, light: null, random: [0.1, 0.9], then: [{ at: 0, pointer: null }, { at: 0.5, package: true, light: null }] },
    ]))
    const out = join(dir, 'out')
    const run = spawnSync(process.execPath, ['--import', 'tsx', join(import.meta.dirname, 'parity.ts'), 'run', join(dir, 'live'), out, join(dir, 'cases.json'), '--next', join(dir, 'next'), '--ports', 'rs', '--rust', render], { encoding: 'utf8' })
    assert.equal(run.status, 0, run.stdout + run.stderr)
    const asked = readFileSync(join(dir, 'asked'), 'utf8').trim().split('\n').map(line => JSON.parse(line) as string[])
    assert.equal(asked.length, 4)
    assert.deepEqual(asked[0], [join(dir, 'live'), '{"jaw":1}', '1', '10', '10', join(out, 'rs-once.png')])
    assert.deepEqual(asked[2]!.slice(0, -1), [join(dir, 'live'), '{}', '1', '10', '10', join(out, 'rs-way-1.png'), 'null'])
    assert.deepEqual(JSON.parse(asked[2]!.at(-1)!.slice('script='.length)), {
      random: [0.1, 0.9],
      shots: [{ frames: 30, file: join(out, 'rs-way-0.5.png') }],
      then: [{ pointer: null, frames: 0 }, { light: null, frames: 30, package: { dir: join(dir, 'next'), width: 10, height: 20 } }],
    })
    assert.match(run.stdout, /rs: 3 frames/)
  }
  finally {
    rmSync(dir, { recursive: true, force: true })
  }
})
