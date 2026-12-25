import type { TestContext } from 'node:test'
import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DPlaybackDocument } from '../package/types'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { fakePage } from '../bind/atlasReads.test-support'
import { IDENTITY_DRIVER } from '../motion/driver'
import { FigurePlayer } from '../player/player'
import { fakeCanvas, installStagePage, newGlLedger } from '../stage/stage.test-support'

interface Play { loop?: number, dt: number, switches: Partial<Anime25DDriver>, frames: Partial<Anime25DDriver>[] }
interface Run extends Partial<Play> {
  playback: Anime25DPlaybackDocument
  samples: { frame: number, layers: { name: string, placed: number[] }[] }[]
}

const read = (name: string) => JSON.parse(readFileSync(new URL(`../../rust/fixtures/hair-${name}-oracle.json`, import.meta.url), 'utf8')) as Partial<Play> & { runs: Run[] }

/** Plays a run and hands each sampled lock over, as this player places it and as recorded. */
async function replay(t: TestContext, play: Play, run: Run, each: (at: string, name: string, own: Float32Array, recorded: number[]) => void): Promise<void> {
  const player = new FigurePlayer(fakeCanvas(newGlLedger()), run.playback, undefined, () => 0.5)
  t.after(() => player.dispose())
  player.resize(300, 400, 1)
  await player.loadAtlas('https://figure.test/atlas.png')
  if (play.loop !== undefined) player.setLoop(play.loop)
  let next = 0
  play.frames.forEach((asked, frame) => {
    player.set({ ...IDENTITY_DRIVER, ...play.switches, ...asked })
    player.tick(play.dt)
    if (run.samples[next]?.frame !== frame) return
    const layers = player.inspect().layers.filter(layer => layer.role.endsWith('hair'))
    const recorded = run.samples[next++].layers
    assert.deepEqual(layers.map(layer => layer.name), recorded.map(layer => layer.name))
    layers.forEach((layer, i) => each(`frame ${frame} ${layer.name}`, layer.name, Float32Array.from(layer.placed), recorded[i].placed))
  })
  assert.equal(next, run.samples.length)
}

// The native ports are held to these files, so they have to say what this player does now: a change to how hair swings,
// its files not written again, would pass here and on both ports.
for (const name of ['motion', 'wind', 'loop', 'tails']) {
  test(`the swinging the native ports are held to is this player's, to the bit (hair-${name}-oracle.json)`, async (t) => {
    t.after(installStagePage(fakePage({ width: 64, height: 64 })))
    const oracle = read(name)
    assert.equal(oracle.runs.length, { motion: 2, wind: 2, loop: 1, tails: 4 }[name])
    for (const [i, run] of oracle.runs.entries()) {
      const play = { loop: oracle.loop, dt: run.dt ?? oracle.dt!, switches: run.switches ?? oracle.switches!, frames: run.frames ?? oracle.frames! }
      await replay(t, play, run, (at, _, own, recorded) => {
        assert.equal(own.length, recorded.length)
        const off = recorded.findIndex((value, n) => Math.fround(value) !== own[n])
        assert.equal(off, -1, `run ${i} ${at}: [${off}] is ${own[off]}, the file has ${recorded[off]}: write it again (rust/scripts/hair-motion-oracle.ts)`)
      })
    }
  })
}

test('only the tails the package names are bent, and only with her physics on', async (t) => {
  t.after(installStagePage(fakePage({ width: 64, height: 64 })))
  const { runs } = read('tails')
  for (const run of runs) {
    // The same layers, the package saying nothing of their tails.
    const bare = { ...run, playback: { ...run.playback, layers: run.playback.layers.map(({ tails: _, ...layer }) => layer) } }
    const furthest: Record<string, number> = {}
    await replay(t, run as Play, bare, (_, name, own, recorded) => {
      for (let n = 0; n < own.length; n++) furthest[name] = Math.max(furthest[name] ?? 0, Math.abs(own[n] - Math.fround(recorded[n])))
    })
    const { 'back-hair-loose': loose, ...tied } = furthest
    if (loose === undefined) assert.deepEqual(Object.keys(tied), ['back-hair-waist'])
    else assert.deepEqual([loose, Object.keys(tied).length], [0, 3])
    for (const [name, most] of Object.entries(tied)) assert.ok(run.switches!.physics ? most > 15 : most === 0, `${name}: ${most}`)
  }
})
