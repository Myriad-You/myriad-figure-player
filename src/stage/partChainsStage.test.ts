import type { Anime25DStage } from './stage'
import assert from 'node:assert/strict'
import test from 'node:test'
import { variant } from '../../scripts/variants'
import { fakePage } from '../bind/atlasReads.test-support'
import { IDENTITY_DRIVER } from '../motion/driver'
import { FigurePlayer } from '../player/player'
import { fakeCanvas, installStagePage, newGlLedger } from './stage.test-support'

// A live stage's partChains, through what a figure goes through (partChains.test.ts has what it gives of each layer).

test('a live figure\'s chains: at rest till a frame is drawn, then going with her, the live figure\'s under a pose too', async () => {
  const restore = installStagePage(fakePage({ width: 300, height: 680 }), true)
  const player = new FigurePlayer(fakeCanvas(newGlLedger()), variant('pieces'), undefined, () => 0.5)
  const stage = (player as unknown as { stage: Anime25DStage }).stage
  try {
    assert.equal(stage.partChains('bottomwear'), null, 'nothing loaded')
    await player.loadAtlas('atlas.png')
    const names = variant('pieces').layers.map(({ name }) => name)
    const swinging = names.filter(name => stage.partChains(name))
    assert.ok(swinging.length > 0, 'some of it swings')
    for (const name of swinging) {
      const { rest, now } = stage.partChains(name)!
      assert.deepEqual(now, rest, `${name}: no frame yet`)
    }
    player.resize(300, 680, 1)
    const chains = () => JSON.stringify(swinging.map(name => stage.partChains(name)!.now))
    const lean = (to: number) => {
      player.set({ ...IDENTITY_DRIVER, headYaw: 0.6 * to, headRoll: 0.4 * to, torsoTurn: 0.8 * to, bodyLean: 0.8 * to })
      for (let i = 0; i < 40; i++) player.tick(1 / 30)
    }
    lean(1)
    for (const name of swinging) {
      const { rest, now } = stage.partChains(name)!
      assert.ok(Math.hypot(now[0]![0]![0] - rest[0]![0]![0], now[0]![0]![1] - rest[0]![0]![1]) > 1, `${name}'s root goes with her`)
      now[0]![0]![0] = Number.NaN
      assert.ok(Number.isFinite(stage.partChains(name)!.now[0]![0]![0]), 'what is given is the caller\'s own')
    }
    // Hidden by an editor, they go on with her.
    const leaned = chains()
    const pose = stage.getPose()!
    stage.previewEdits({ hidden: swinging })
    assert.equal(chains(), leaned)
    lean(-1)
    assert.notEqual(chains(), leaned)
    const live = chains()
    assert.ok(stage.renderPose(pose), 'she is shown leaned the other way')
    assert.equal(chains(), live, 'under a pose, the live figure\'s')
    const swapping = stage as unknown as { making: boolean }
    swapping.making = true
    assert.equal(stage.partChains(swinging[0]!), null, 'an outfit is being taken')
    swapping.making = false
  }
  finally {
    player.dispose()
    restore()
  }
  assert.equal(stage.partChains('bottomwear'), null, 'disposed')
})
