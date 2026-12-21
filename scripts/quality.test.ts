import type { RecordingStamp } from './quality-rules'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import process from 'node:process'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { CLIPS, untilStill } from './quality-record'
import { largestMove, seenMask, staleReason, STILL_PX, STILL_SECONDS } from './quality-rules'
import still from './quality-still.json'
import { pythonProblem } from './quality-sweep'

const px = (...rgba: number[]): Uint8Array => new Uint8Array(rgba)

/**
 * By colour the covered half of an ear under a cheek of its own skin colour "shows" (the picture there is the ear's
 * colour to the last bit); what shows of a layer is where the picture is another picture without it.
 */
test('a layer is seen where the picture changes without it, not where the picture has its colour', () => {
  const skin = [250, 220, 200, 255]
  const hair = [200, 120, 140, 255]
  // Four pixels: the ear in the open; the ear under the cheek; no ear, and its glint gone with it; the ear's soft rim.
  const alone = px(...skin, ...skin, 0, 0, 0, 0, 250, 220, 200, 90)
  const whole = px(...skin, ...skin, ...skin, 232, 185, 178, 255)
  const without = px(...hair, ...skin, ...hair, ...hair)
  const byColour = [0, 1, 2, 3].map(p => alone[p * 4 + 3]! >= 200 && [0, 1, 2].every(c => Math.abs(whole[p * 4 + c]! - alone[p * 4 + c]!) <= 16))
  assert.deepEqual(byColour, [true, true, false, false], 'the rule before: the covered pixel is called shown')
  assert.deepEqual([...seenMask(whole, without, alone)], [255, 0, 0, 255])
})

test('the figure is still when no vertex has strayed over the last frames, whatever it did before', () => {
  const at = (x: number): Float32Array => new Float32Array([10, 20, x, 300, Number.NaN, 0])
  assert.equal(largestMove([]), 0)
  assert.equal(largestMove([at(5)]), 0)
  assert.ok(Math.abs(largestMove([at(5), at(5.2), at(4.9), at(5.1)]) - 0.3) < 1e-6)
  // An earring at the end of its swing moves 0.02 px between two frames and 3 px within the half second.
  const swing = Array.from({ length: 16 }, (_, i) => at(100 + 1.5 * Math.cos(2 * Math.PI * i / 20)))
  assert.ok(Math.abs(swing[1]![2]! - swing[0]![2]!) < STILL_PX)
  assert.ok(largestMove(swing) > 2.9)
})

test('the recorder\'s still is the measuring\'s rule over the same 1.3 s, and stricter', () => {
  assert.equal(STILL_SECONDS, still.seconds)
  assert.equal(STILL_PX, still.recordPx)
  assert.ok(still.recordPx <= still.settledPx)
  const span = Math.round(STILL_SECONDS * 30) + 1
  assert.equal(span, 40)
  // A tip creeping 0.03 px a frame, then 0.015 over the last half second: the half second the recorder looked at
  // before calls it still; the measuring does not, and nor does the recorder now.
  const positions: number[] = []
  let x = 0
  for (let i = 0; i < 100; i++) positions.push(x -= i < 85 ? 0.03 : 0.015)
  const history = positions.map(p => new Float32Array([p, 0]))
  assert.ok(largestMove(history.slice(-16)) <= 0.25)
  assert.ok(largestMove(history.slice(-span)) > STILL_PX)
})

test('a hold that names a key frame waits for the figure to be still, and the sudden stops hold 4 s at the least', () => {
  for (const name of ['stop', 'stop-roll']) {
    const clip = untilStill(CLIPS.find(c => c.name === name)!, 16)
    const after = clip.segments.filter(s => s.linear)
    assert.equal(after.length, 2)
    for (const segment of after) assert.deepEqual([segment.hold, segment.untilStill], [4, 16])
  }
  const diag = CLIPS.find(c => c.name === 'diag')!
  assert.deepEqual(untilStill(diag, 16).segments.map(s => s.untilStill), diag.segments.map(s => s.key ? 16 : undefined))
  assert.deepEqual(untilStill(diag, 0), diag)
})

test('a recording is kept only if it is this clip of this package drawn by this committed player', () => {
  const stamp: RecordingStamp = {
    player: { commit: 'a'.repeat(40), dirty: false },
    package: { manifest: 'm1', atlas: 'a1' },
    options: { size: 1080, head: 0.62, frame: 'head', fps: 30, solo: true, software: false, keysOnly: false },
  }
  const clip = { name: 'stop', segments: [{ to: {}, ease: 0, hold: 0.5, key: 'front' }] }
  const recording = { package: '/somewhere', recorded: stamp, clip, frames: [] }
  assert.equal(staleReason(recording, structuredClone(stamp), structuredClone(clip)), null)
  // What the recorder did before: any clip.json at all was "already recorded".
  assert.match(staleReason({ package: '/somewhere', clip, frames: [] }, stamp, clip)!, /does not say what recorded it/)
  assert.match(staleReason(recording, { ...stamp, player: { commit: 'b'.repeat(40), dirty: false } }, clip)!, /player was at aaaaaaa, and is at bbbbbbb/)
  assert.match(staleReason(recording, { ...stamp, player: { ...stamp.player, dirty: true } }, clip)!, /not committed/)
  assert.match(staleReason(recording, { ...stamp, player: { commit: null, dirty: false } }, clip)!, /not known/)
  assert.match(staleReason(recording, { ...stamp, package: { manifest: 'm1', atlas: 'a2' } }, clip)!, /package has changed/)
  assert.match(staleReason(recording, { ...stamp, options: { ...stamp.options, size: 720 } }, clip)!, /framed or saved otherwise/)
  assert.match(staleReason(recording, stamp, { ...clip, segments: [{ ...clip.segments[0]!, hold: 4 }] })!, /clip has changed/)
})

test('a python that cannot run the sweep\'s analysis is found out before anything is recorded', () => {
  assert.match(pythonProblem('/nonexistent/python3')!, /cannot be run/)
  // Node stands in for a python without numpy: it runs, and fails on `-c "import numpy, cv2"`.
  assert.match(pythonProblem(process.execPath)!, /lacks what scripts\/quality-sweep\.py needs/)
})

const python = process.env.QUALITY_PYTHON ?? 'python3'

/** The measuring itself (scripts/quality-measure.py, quality-sweep.py) on made-up recordings: scripts/quality-selftest.py. */
test('the measuring gives the known answers on made-up recordings', { skip: pythonProblem(python) ?? false }, () => {
  const done = spawnSync(python, [fileURLToPath(new URL('quality-selftest.py', import.meta.url))], { encoding: 'utf8' })
  assert.equal(done.status, 0, done.stderr)
  assert.equal(done.stdout.trim().split('\n').filter(line => line.startsWith('ok  ')).length, 7, done.stdout)
})
