import type { GlLedger } from './stage.test-support'
import assert from 'node:assert/strict'
import test from 'node:test'
import { FigurePlayer } from '../player'
import { fakePage } from './atlasReads.test-support'
import { conformancePackage, fakeCanvas, installStagePage } from './stage.test-support'

const ATLAS = 'atlas.png'

/** A clock that runs on by `stepMs` each time it is read: every slice of loading is past its time at once. */
function hurriedClock(stepMs: number): () => void {
  const descriptor = Object.getOwnPropertyDescriptor(performance, 'now')
  let now = 0
  Object.defineProperty(performance, 'now', { value: () => (now += stepMs), configurable: true, writable: true })
  return () => {
    delete (performance as { now?: unknown }).now
    if (descriptor && performance.now !== descriptor.value) Object.defineProperty(performance, 'now', descriptor)
  }
}

const turn = () => new Promise(resolve => setImmediate(resolve))

/** Ticks the player every turn of the event loop until `done` settles; returns the ticks and draws made meanwhile. */
async function tickWhile(player: FigurePlayer, ledger: GlLedger, done: Promise<unknown>): Promise<{ ticks: number; draws: number }> {
  const swap = { settled: false }
  void done.then(() => { swap.settled = true }, () => { swap.settled = true })
  const draws = ledger.draws
  let ticks = 0
  while (!swap.settled) {
    player.tick(1 / 60)
    ticks++
    await turn()
  }
  return { ticks, draws: ledger.draws - draws }
}

async function loaded(onPageOnly: boolean) {
  const page = fakePage({ width: 200, height: 240 })
  const restore = installStagePage(page, onPageOnly)
  const ledger: GlLedger = { live: {}, draws: 0 }
  const player = new FigurePlayer(fakeCanvas(ledger), conformancePackage(), undefined, () => 0.5)
  await player.loadAtlas(ATLAS)
  player.resize(300, 400, 1)
  player.tick(1 / 60)
  return { page, restore, ledger, player, live: { ...ledger.live } }
}

for (const onPageOnly of [false, true]) {
  const where = onPageOnly ? 'read on the page' : 'read in a worker'
  test(`the live outfit goes on being drawn while the next is made (${where})`, async () => {
    const { page, restore, ledger, player, live } = await loaded(onPageOnly)
    const restoreClock = hurriedClock(50)
    try {
      assert.ok(ledger.draws > 0)
      const swap = player.replaceLivePackage(conformancePackage(), undefined, ATLAS)
      const { ticks, draws } = await tickWhile(player, ledger, swap)
      await swap
      // Every slice gave the page back: it drew a frame between each.
      assert.ok(ticks >= 5, `${ticks} ticks`)
      assert.ok(draws >= ticks, `${draws} draws in ${ticks} ticks`)
      // The next outfit took the last one's place: as much is made on the GPU as before.
      assert.deepEqual(ledger.live, live)
      // One worker for the stage, for the load and the swap alike.
      assert.equal(page.ledger.workersStarted, onPageOnly ? 0 : 1)
    } finally {
      restoreClock()
      player.dispose()
      restore()
    }
  })

  test(`a swap overtaken by another lets go of what it made, and the other is taken (${where})`, async () => {
    const { restore, ledger, player, live } = await loaded(onPageOnly)
    const restoreClock = hurriedClock(50)
    try {
      const first = player.replaceLivePackage(conformancePackage(), undefined, ATLAS)
      for (let i = 0; i < 6; i++) await turn()
      const second = player.replaceLivePackage(conformancePackage(), undefined, ATLAS)
      await tickWhile(player, ledger, Promise.all([first, second]))
      await first
      await second
      assert.deepEqual(ledger.live, live)
    } finally {
      restoreClock()
      player.dispose()
      restore()
    }
  })

  test(`dispose in the middle of a swap ends it, its worker with it, and leaves nothing made (${where})`, async () => {
    const { page, restore, ledger, player } = await loaded(onPageOnly)
    const restoreClock = hurriedClock(50)
    try {
      const swap = player.replaceLivePackage(conformancePackage(), undefined, ATLAS)
      for (let i = 0; i < 6; i++) await turn()
      player.dispose()
      await swap
      for (let i = 0; i < 4; i++) await turn()
      for (const [kind, count] of Object.entries(ledger.live)) assert.equal(count, 0, kind)
      assert.equal(page.ledger.workersStarted, page.ledger.workersEnded)
      assert.equal(page.ledger.bitmaps.size, 0)
      assert.equal(page.ledger.urlsRevoked, page.ledger.urlsMade)
    } finally {
      restoreClock()
      restore()
    }
  })
}

test('an abort in the middle of making an outfit is thrown into it, so what it had made is deleted', async () => {
  const { restore, ledger, player, live } = await loaded(false)
  const restoreClock = hurriedClock(50)
  try {
    // Overtaken at every point of the making in turn: whenever it stops, the GPU is as it was.
    for (let at = 0; at < 40; at += 3) {
      const swap = player.replaceLivePackage(conformancePackage(), undefined, ATLAS)
      for (let i = 0; i < at; i++) await turn()
      const settle = player.replaceLivePackage(conformancePackage(), undefined, ATLAS)
      await swap
      await settle
      assert.deepEqual(ledger.live, live, `overtaken after ${at} turns`)
    }
  } finally {
    restoreClock()
    player.dispose()
    restore()
  }
})
