import type { Put, Request } from '../rust/scripts/pose-oracle.page'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { put, run } from '../rust/scripts/pose-oracle.page'
import { fakePage } from '../src/bind/atlasReads.test-support'
import { poseFromJSON } from '../src/pose/pose'
import { fakeCanvas, installStagePage, newGlLedger } from '../src/stage/stage.test-support'
import { readPng } from './parity'

// The poses the Rust and Swift players are held to (rust/fixtures/pose-oracle.json) are the ones this player makes now:
// a change to it that leaves the file as it was fails here, not in what the ports are next compared with. The file is
// recorded in Chromium (rust/scripts/pose-oracle.ts); here the same run is played in Node, on a WebGL that draws nothing
// and the figures' own atlases.

interface Case { name: string, figure: string, changes: Put[], stretches: Request['stretches'], poses: string[] }

const ROOT = new URL('../', import.meta.url)
const { cases } = JSON.parse(readFileSync(new URL('rust/fixtures/pose-oracle.json', ROOT), 'utf8')) as { cases: Case[] }
/** Chromium's own arithmetic (`Math.exp` and the like) may be another V8's: a last digit off. */
const LAST_DIGITS = 1e-9
/** A modelled gesture arm's picture is made by the browser's canvas, which Node has none of: those are Chromium's to check. */
const modelled = (one: Case) => one.poses.some(pose => (JSON.parse(pose) as { arms: unknown[] }).arms.length > 0)

function assertSame(now: unknown, recorded: unknown, at: string): void {
  if (typeof now === 'number' && typeof recorded === 'number') {
    assert.ok(Object.is(now, recorded) || Math.abs(now - recorded) <= LAST_DIGITS, `${at}: ${now}, recorded as ${recorded}`)
  } else if (typeof now === 'object' && now && typeof recorded === 'object' && recorded) {
    assert.deepEqual(Object.keys(now), Object.keys(recorded), at)
    for (const [key, value] of Object.entries(now)) assertSame(value, (recorded as Record<string, unknown>)[key], `${at}.${key}`)
  } else {
    assert.equal(now, recorded, at)
  }
}

async function played({ figure, changes, stretches }: Case): Promise<string[]> {
  const { width, height, rgba } = readPng(readFileSync(new URL(`${figure}/atlas.png`, ROOT)))
  const pixel = (x: number, y: number) => [...rgba.subarray((y * width + x) * 4, (y * width + x) * 4 + 4)] as [number, number, number, number]
  // (Not Chromium's user agent: its canvas gives some colours a level off.)
  const restore = installStagePage(fakePage({ width, height, pixel, userAgent: 'Node' }), true)
  try {
    // The first canvas made is the one she is drawn on; the others are read back from.
    const page = document as unknown as { createElement: () => unknown }
    const reading = page.createElement
    page.createElement = () => {
      page.createElement = reading
      return fakeCanvas(newGlLedger())
    }
    const manifest = JSON.parse(readFileSync(new URL(`${figure}/manifest.json`, ROOT), 'utf8')) as { anime25dPlayback: Record<string, unknown> }
    const { poses } = await run({ playback: put(manifest.anime25dPlayback, changes) as unknown as Request['playback'], atlas: 'atlas.png', stretches, refusals: false })
    return poses
  } finally {
    restore()
  }
}

for (const one of cases.filter(one => one.poses.length > 0 && !modelled(one))) {
  test(`the poses the ports are held to are this player's: ${one.name}`, async () => {
    const poses = await played(one)
    assert.equal(poses.length, one.poses.length)
    poses.forEach((pose, i) => assertSame(poseFromJSON(pose), poseFromJSON(one.poses[i]!), `pose ${i}`))
  })
}
