import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Anime25DEditPreview } from '../edit/editPreview'
import type { DrawnFrame } from './drawnFrame'
import type { GlLedger } from './stage.test-support'
import assert from 'node:assert/strict'
import test from 'node:test'
import { Anime25DArmVariants } from '../arms/armVariantPresenter'
import { fakePage } from '../bind/atlasReads.test-support'
import { bendHanging } from '../clothes/earwearPhysics'
import { IDENTITY_DRIVER } from '../motion/driver'
import { writeAnime25DPlayback } from '../package/packageFormat'
import { FigurePlayer } from '../player/player'
import { onGpu } from '../pose/poseFrame'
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

const aborted = (error: Error) => error.name === 'AbortError'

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

test('turned away, an earring goes behind the face with its ear, every layer of it, but stays on a long ear', async () => {
  const page = fakePage({ width: 200, height: 240 })
  const restore = installStagePage(page, true)
  const document = structuredClone(conformancePackage())
  const [face] = document.layers
  const { x0, x1, y0, y1 } = document.anchors.face
  const [w, h] = [x1 - x0, y1 - y0]
  const add = (name: string, role: string, x: number, y: number, wide: number, high: number) => document.layers.push({ ...face!, name, role, x: x0 + x * w, y: y0 + y * h, w: wide * w, h: high * h })
  add('long-ear', 'ears', -0.4, 0.4, 0.45, 0.2)
  add('ear', 'ears', 0.95, 0.4, 0.2, 0.2)
  add('drop', 'earwear', -0.02, 0.55, 0.06, 0.2)
  add('drop-end', 'earwear', -0.01, 0.74, 0.04, 0.2)
  add('drop-2', 'earwear', 1.1, 0.55, 0.06, 0.3)
  add('chain', 'earwear', 1.12, 0.8, 0.12, 0.04)
  document.layers.forEach((layer, z) => { layer.z = z })
  const player = new FigurePlayer(fakeCanvas({ live: {}, draws: 0 }), document, undefined, () => 0.5)
  try {
    await player.loadAtlas(ATLAS)
    const { layers } = (player as unknown as { stage: { layers: Anime25DGpuLayer[] } }).stage
    const sides = Object.fromEntries(layers.filter(layer => layer.source.role === 'earwear').map(layer => [layer.source.name, layer.earSide]))
    assert.deepEqual(sides, { 'drop': 0, 'drop-end': 0, 'drop-2': 1, 'chain': 1 })
    // Turned either way and back: only the far one, from a little way out until it is back.
    player.resize(300, 400, 1)
    const behind = (headYaw: number, ticks = 90) => {
      player.set({ ...IDENTITY_DRIVER, idleSway: false, breathing: false, torsoBreath: false, followPointer: false, headYaw })
      for (let i = 0; i < ticks; i++) player.tick(1 / 60)
      return layers.filter(layer => layer.behindFace).map(layer => layer.source.name)
    }
    const far = [-0.5, 0.5].map(yaw => behind(yaw))
    assert.deepEqual(far.toSorted((a, b) => a.length - b.length), [[], ['drop-2', 'chain']])
    const away = far[0]!.length ? -1 : 1
    assert.deepEqual([behind(0), behind(0.12 * away), behind(0.3 * away), behind(0.12 * away), behind(0)].map(names => names.length), [0, 0, 2, 2, 0])
  }
  finally {
    player.dispose()
    restore()
  }
})

test('an earring one of whose layers lies over the face stays in front of it, all of it', async () => {
  const page = fakePage({ width: 200, height: 240 })
  const restore = installStagePage(page, true)
  const document = structuredClone(conformancePackage())
  const [face] = document.layers
  const { x0, x1, y0, y1 } = document.anchors.face
  const [w, h] = [x1 - x0, y1 - y0]
  const add = (name: string, x: number, y: number, wide: number, high: number) => document.layers.push({ ...face!, name, role: 'earwear', x: x0 + x * w, y: y0 + y * h, w: wide * w, h: high * h })
  add('drop', 1.1, 0.55, 0.06, 0.3)
  add('chain', 0.1, 0.8, 1.01, 0.04)
  document.layers.forEach((layer, z) => { layer.z = z })
  const player = new FigurePlayer(fakeCanvas({ live: {}, draws: 0 }), document, undefined, () => 0.5)
  try {
    await player.loadAtlas(ATLAS)
    const { layers } = (player as unknown as { stage: { layers: Anime25DGpuLayer[] } }).stage
    assert.deepEqual(layers.filter(layer => layer.source.role === 'earwear').map(layer => layer.earSide), [0, 0])
  }
  finally {
    player.dispose()
    restore()
  }
})

test('the layer picked at a point is what lies uppermost there of those asked for: what is on a modelled arm, then the arm, then the rest without it', async () => {
  const page = fakePage({ width: 200, height: 240 })
  const restore = installStagePage(page, true)
  const document = structuredClone(conformancePackage())
  const [first] = document.layers
  // Three on one another, `top` the uppermost, the atlas opaque all over.
  document.layers.push(...['low', 'arm', 'top'].map((name) => ({ ...first!, name, role: 'objects' })))
  document.layers.forEach((layer, z) => { layer.z = z })
  const player = new FigurePlayer(fakeCanvas({ live: {}, draws: 0 }), document, undefined, () => 0.5)
  try {
    await player.loadAtlas(ATLAS)
    player.resize(300, 400, 1)
    player.tick(1 / 60)
    const { stage } = player as unknown as { stage: {
      layers: Anime25DGpuLayer[]
      touchAtlas: { alpha: Uint8Array }
      armVariants: Pick<Anime25DArmVariants, 'modelledAt' | 'modelledLayers'>
      gl: { canvas: { getBoundingClientRect?: () => object } }
      renderFrame: { viewWidth: number, viewHeight: number }
      pickPackageLayer: (x: number, y: number, accept?: (layer: { name: string }) => boolean) => { name: string } | null
    } }
    stage.touchAtlas.alpha.fill(255)
    const { viewWidth: width, viewHeight: height } = stage.renderFrame
    stage.gl.canvas.getBoundingClientRect = () => ({ left: 0, top: 0, width, height })
    const named = (name: string) => stage.layers.find(({ source }) => source.name === name)!
    const { deformed } = named('top')
    const mean = (from: number) => deformed.reduce((sum, v, i) => (i % 2 === from ? sum + v : sum), 0) / (deformed.length / 2)
    const pick = (...not: string[]) => stage.pickPackageLayer(mean(0), mean(1), ({ name }) => !not.includes(name))?.name
    assert.deepEqual([pick(), pick('top'), pick('top', 'arm')], ['top', 'arm', 'low'])
    const arm = named('arm')
    let at: ReturnType<Anime25DArmVariants['modelledAt']> = []
    Object.assign(stage.armVariants, { modelledLayers: () => new Set([arm]), modelledAt: () => at })
    // Where the arm is not drawn, its gesture's layer is not picked either, though it is there.
    assert.deepEqual([pick(), pick('top')], ['top', 'low'])
    // Drawn, it is over all but what lies on it, and that is picked beside it as well.
    at = [{ layer: arm, over: [] }]
    assert.deepEqual([pick(), pick('arm')], ['arm', 'top'])
    at = [{ layer: arm, over: [[named('low')], [named('top')]] }]
    assert.deepEqual([pick(), pick('low'), pick('low', 'top')], ['low', 'top', 'arm'])
    at = [{ layer: null, over: [[named('low')]] }]
    assert.deepEqual([pick(), pick('low')], ['low', 'top'])
    named('low').editLook = { hidden: true } as Anime25DGpuLayer['editLook']
    assert.equal(pick(), 'top')
  }
  finally {
    player.dispose()
    restore()
  }
})

test('a touch goes by a modelled arm where it is: never by its gesture\'s layer, by the portrait\'s as it hangs, over all but what lies on it when up', async () => {
  const page = fakePage({ width: 200, height: 240 })
  const restore = installStagePage(page, true)
  const document = structuredClone(conformancePackage())
  const [first] = document.layers
  // On one another, the gesture's the uppermost, the atlas opaque all over.
  document.layers.push(...(['handwear', 'topwear', 'handwear'] as const).map((role, i) => ({ ...first!, name: ['own', 'coat', 'gesture'][i], role })))
  document.layers.forEach((layer, z) => { layer.z = z })
  const player = new FigurePlayer(fakeCanvas({ live: {}, draws: 0 }), document, undefined, () => 0.5)
  try {
    await player.loadAtlas(ATLAS)
    player.resize(300, 400, 1)
    player.tick(1 / 60)
    const { stage } = player as unknown as { stage: {
      layers: Anime25DGpuLayer[]
      touchLayers: { paint: Anime25DGpuLayer }[]
      touchAtlas: { alpha: Uint8Array }
      armVariants: Pick<Anime25DArmVariants, 'touchedAt'>
      gl: { canvas: { getBoundingClientRect?: () => object } }
      renderFrame: { viewWidth: number, viewHeight: number }
      hitTestTouch: (x: number, y: number) => { layerIndex: number, triangle: number, u: number, v: number } | null
    } }
    stage.touchAtlas.alpha.fill(255)
    const { viewWidth: width, viewHeight: height } = stage.renderFrame
    stage.gl.canvas.getBoundingClientRect = () => ({ left: 0, top: 0, width, height })
    const named = (name: string) => stage.layers.find(({ source }) => source.name === name)!
    const [own, coat, gesture] = [named('own'), named('coat'), named('gesture')]
    const { deformed } = coat
    const mean = (from: number) => deformed.reduce((sum, v, i) => (i % 2 === from ? sum + v : sum), 0) / (deformed.length / 2)
    const touched = (x = mean(0), y = mean(1)) => {
      const hit = stage.hitTestTouch(x, y)
      return hit && stage.touchLayers[hit.layerIndex].paint.source.name
    }
    assert.equal(touched(), 'gesture')
    let at: ReturnType<Anime25DArmVariants['touchedAt']> = { opacity: new Map([[gesture, 0]]), arms: [] }
    Object.assign(stage.armVariants, { touchedAt: () => at })
    assert.equal(touched(), 'coat')
    // Hanging, the portrait's own is there though it is not drawn as a layer.
    own.frameOpacity = 0
    coat.frameOpacity = 0
    assert.notEqual(touched(), 'own')
    at = { ...at, opacity: new Map([[gesture, 0], [own, 1]]) }
    assert.equal(touched(), 'own')
    own.frameOpacity = 1
    coat.frameOpacity = 1
    // Up, the arm is over the coat, and is touched beside every layer of her.
    const opacity = new Map([[gesture, 0]])
    at = { opacity, arms: [{ on: gesture, over: [] }] }
    assert.equal(touched(), 'gesture')
    const { triangle, u, v } = stage.hitTestTouch(mean(0), mean(1))!
    assert.deepEqual([triangle, u, v], [0, 0, 0])
    assert.equal(touched(1, 1), 'gesture')
    // What lies on it is over it as it is drawn there, whatever it is stacked under as a layer; also beside the arm.
    at = { opacity, arms: [{ on: gesture, over: [[own], [coat]] }] }
    assert.equal(touched(), 'own')
    at = { opacity, arms: [{ on: null, over: [[own]] }] }
    assert.equal(touched(), 'own')
    assert.equal(touched(1, 1), null)
    // The uppermost arm first, with only what lies on that.
    at = { opacity, arms: [{ on: gesture, over: [] }, { on: gesture, over: [[own]] }] }
    assert.equal(touched(), 'gesture')
  }
  finally {
    player.dispose()
    restore()
  }
})

test('a hanging piece\'s pose is what the GPU has of it, sent whenever it has moved, and a shown pose puts that back', async () => {
  const page = fakePage({ width: 200, height: 240 })
  const restore = installStagePage(page, true)
  const held = new Map<unknown, Float32Array>()
  const ledger: GlLedger = { live: {}, draws: 0, sent: 0, held }
  const player = new FigurePlayer(fakeCanvas(ledger), conformancePackage(), undefined, () => 0.5)
  try {
    await player.loadAtlas(ATLAS)
    player.resize(300, 400, 1)
    // Its one layer as a piece cut out of its host is bound (bindHangBend), and only its swing moving it.
    const stage = (player as unknown as { stage: { layers: Anime25DGpuLayer[], deform: () => void } }).stage
    const layer = stage.layers[0]!
    const whole = Float32Array.of(1, 0, 0, 0, 1, 0, 0, 0, 1)
    const { rest, vertexBuffer } = layer as { rest: Float32Array, vertexBuffer: WebGLBuffer }
    layer.hangBend = new Float32Array(rest.length / 2).fill(1)
    layer.deformed = rest.slice()
    held.set(vertexBuffer, rest.slice())
    let swing = 0
    stage.deform = () => {
      layer.geometryDirty = bendHanging(layer.hangBend!, whole, Float32Array.of(1, 0, 0, 0, 1, 0, swing, 0, 1), rest, layer.deformed!, onGpu(layer)) || layer.geometryDirty
    }
    const tick = (to: number) => {
      swing = to
      const before = ledger.sent!
      player.tick(1 / 60)
      return { sent: ledger.sent! - before, pose: player.getPose()! }
    }
    const x = () => held.get(vertexBuffer)![0]! - rest[0]!
    tick(0)
    assert.equal(x(), 0)
    const still = tick(0)
    assert.equal(still.sent, 0, 'still')
    assert.deepEqual(still.pose.layers[0]!.vertices, rest, 'never sent: as it lies at rest')
    const swung = tick(8)
    assert.equal(swung.sent, 1)
    const drawn = held.get(vertexBuffer)!.slice()
    assert.equal(Math.round(x()), 8)
    const after = tick(8)
    assert.equal(after.sent, 0)
    assert.deepEqual(after.pose.layers[0]!.vertices, drawn)
    assert.ok(player.renderPose(still.pose))
    assert.equal(x(), 0)
    tick(8)
    assert.deepEqual(held.get(vertexBuffer), drawn, 'as she was without the pose shown')
    const slow = tick(8.0005)
    assert.equal(slow.sent, 1, 'however little it moves')
    assert.deepEqual(held.get(vertexBuffer), layer.deformed)
    assert.deepEqual(slow.pose.layers[0]!.vertices, layer.deformed)
    // Sent on and back: each time by where it was last sent, not by where it was first.
    tick(16)
    assert.equal(Math.round(x()), 16)
    tick(8)
    assert.equal(Math.round(x()), 8)
  } finally {
    player.dispose()
    restore()
  }
})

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
      await tickWhile(player, ledger, Promise.allSettled([first, second]))
      await assert.rejects(first, aborted)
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
      await assert.rejects(swap, aborted)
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
      // Taken if it was done before the next came, else stopped.
      await swap.catch((error: Error) => assert.ok(aborted(error), String(error)))
      await settle
      assert.deepEqual(ledger.live, live, `overtaken after ${at} turns`)
    }
  } finally {
    restoreClock()
    player.dispose()
    restore()
  }
})

// Chromium uploads the texture from the atlas decoded again, the others from the image itself.
for (const [browser, userAgent] of [['Chromium', undefined], ['Safari', 'Mozilla/5.0 (Macintosh) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15']] as const) {
  test(`two stages loading at once each keep the image they make their outfit from (${browser})`, async () => {
    const page = fakePage({ width: 200, height: 240, userAgent })
    const restore = installStagePage(page)
    const restoreClock = hurriedClock(50)
    const lone: GlLedger = { live: {}, draws: 0 }
    const first: GlLedger = { live: {}, draws: 0 }
    const second: GlLedger = { live: {}, draws: 0 }
    const players: FigurePlayer[] = []
    try {
      const alone = new FigurePlayer(fakeCanvas(lone), conformancePackage(), undefined, () => 0.5)
      players.push(alone)
      await alone.loadAtlas('alone.png')
      // The second's atlas comes in, and takes the first's place in the image cache, while the first is still making.
      const one = new FigurePlayer(fakeCanvas(first), conformancePackage(), undefined, () => 0.5)
      const two = new FigurePlayer(fakeCanvas(second), conformancePackage(), undefined, () => 0.5)
      players.push(one, two)
      const loadingOne = one.loadAtlas('one.png')
      for (let i = 0; i < 3; i++) await turn()
      const loadingTwo = two.loadAtlas('two.png')
      await Promise.all([loadingOne, loadingTwo])
      assert.equal(page.ledger.imagesEmptied, 0)
      assert.deepEqual(first.live, lone.live)
      assert.deepEqual(second.live, lone.live)
    } finally {
      restoreClock()
      for (const player of players) player.dispose()
      restore()
    }
  })
}

/** Taking in an outfit's arms held open for `slices` slices first, so a test can act while it is under way. */
function holdTaking(slices: number) {
  const own = Anime25DArmVariants.prototype.adoptSteps
  const state = { taking: false, taken: 0 }
  Anime25DArmVariants.prototype.adoptSteps = function* (this: Anime25DArmVariants, binding) {
    state.taking = true
    try {
      for (let i = 0; i < slices; i++) yield
      yield* own.call(this, binding)
      state.taken++
    } finally {
      state.taking = false
    }
  }
  return { state, restore: () => { Anime25DArmVariants.prototype.adoptSteps = own } }
}

async function untilTaking(state: { taking: boolean }) {
  for (let i = 0; i < 200 && !state.taking; i++) await turn()
  assert.ok(state.taking, 'never taken in')
}

test('while an outfit is taken in nothing is drawn, and a swap asked for meanwhile is taken after it', async () => {
  const { restore, ledger, player, live } = await loaded(false)
  const restoreClock = hurriedClock(50)
  const hold = holdTaking(8)
  try {
    const pose = player.getPose()
    assert.ok(pose)
    const first = player.replaceLivePackage(conformancePackage(), undefined, ATLAS)
    await untilTaking(hold.state)
    const draws = ledger.draws
    player.tick(1 / 60)
    // A new buffer size clears the canvas, which is not drawn again until the outfit is in.
    player.resize(30, 40, 1)
    assert.equal(player.renderPose(pose), false)
    assert.equal(player.getPose(), null)
    assert.equal(ledger.draws, draws)
    const second = player.replaceLivePackage(conformancePackage(), undefined, ATLAS)
    await first
    assert.equal(hold.state.taken, 1)
    // The canvas the resize cleared is drawn once the outfit is in, with no frame asked for.
    assert.ok(ledger.draws > draws)
    await second
    assert.equal(hold.state.taken, 2)
    player.tick(1 / 60)
    assert.ok(ledger.draws > draws)
    assert.deepEqual(ledger.live, live)
  } finally {
    hold.restore()
    restoreClock()
    player.dispose()
    restore()
  }
})

test('a swap whose outfit is in does not fail for the frame it owed the canvas, which the page\'s next one tells of', async () => {
  const { restore, ledger, player, live } = await loaded(false)
  const restoreClock = hurriedClock(50)
  const hold = holdTaking(8)
  const stage = (player as unknown as { stage: { draw: () => void } }).stage
  const { warn } = console
  const warned: unknown[] = []
  console.warn = (...said) => { warned.push(said) }
  try {
    const swap = player.replaceLivePackage(conformancePackage(), undefined, ATLAS)
    await untilTaking(hold.state)
    player.resize(30, 40, 1)
    let asked = 0
    stage.draw = () => {
      asked++
      throw new Error('no frame')
    }
    await swap
    assert.equal(hold.state.taken, 1)
    assert.equal(asked, 1)
    assert.equal(warned.length, 1)
    assert.throws(() => player.tick(1 / 60), /no frame/)
    delete (stage as { draw?: unknown }).draw
    const draws = ledger.draws
    player.tick(1 / 60)
    assert.ok(ledger.draws > draws)
    assert.deepEqual(ledger.live, live)
  } finally {
    console.warn = warn
    hold.restore()
    restoreClock()
    player.dispose()
    restore()
  }
})

test('an outfit is wholly taken in under a preview whose colours cannot be laid on its arms, with the rest of the preview', async () => {
  const { restore, ledger, player, live } = await loaded(false)
  interface Insides { previewEdits: (preview: Anime25DEditPreview) => void; marks: { show: () => void }; layers: Anime25DGpuLayer[]; touchLayers: Array<{ paint: unknown }> }
  const stage = (player as unknown as { stage: Insides }).stage
  const { warn } = console
  const warned: unknown[] = []
  console.warn = (...said) => { warned.push(said) }
  try {
    const [first] = stage.layers
    const name = first.source.name
    stage.previewEdits({ hidden: [name], recolor: [{ layers: [name], hue: 90, saturation: 0, lightness: 0 }] })
    stage.marks.show = () => { throw new Error('no canvas') }
    await player.replaceLivePackage(conformancePackage(), undefined, ATLAS)
    assert.equal(warned.length, 1)
    const taken = stage.layers.find(({ source }) => source.name === name)
    assert.ok(taken && taken !== first)
    assert.equal(taken.editLook?.hidden, true)
    // What is taken after the preview is the new outfit's as well.
    assert.ok(stage.touchLayers.every(({ paint }) => (stage.layers as unknown[]).includes(paint)))
    player.tick(1 / 60)
    assert.deepEqual(ledger.live, live)
    // Asked for by the editor itself, it is told, and the rest of what it asked is shown.
    assert.throws(() => stage.previewEdits({ recolor: [{ layers: [name], hue: 45, saturation: 0, lightness: 0 }] }), /no canvas/)
    assert.equal(taken.editLook?.hidden, false)
  } finally {
    console.warn = warn
    player.dispose()
    restore()
  }
})

test('dispose while an outfit is taken in stops it with an AbortError, and leaves nothing made', async () => {
  const { restore, ledger, player } = await loaded(false)
  const restoreClock = hurriedClock(50)
  const hold = holdTaking(8)
  try {
    const swap = player.replaceLivePackage(conformancePackage(), undefined, ATLAS)
    const waiting = (async () => {
      await untilTaking(hold.state)
      return player.replaceLivePackage(conformancePackage(), undefined, ATLAS)
    })()
    await untilTaking(hold.state)
    await turn()
    player.dispose()
    await assert.rejects(swap, aborted)
    await assert.rejects(waiting, aborted)
    assert.equal(hold.state.taken, 0)
    for (let i = 0; i < 4; i++) await turn()
    for (const [kind, count] of Object.entries(ledger.live)) assert.equal(count, 0, kind)
  } finally {
    hold.restore()
    restoreClock()
    restore()
  }
})

test('a package\'s switches run with the figure\'s own time, and a package taken in place of another\'s starts with its own', async () => {
  const restore = installStagePage(fakePage({ width: 200, height: 240 }), true)
  const switching = (...pasts: number[]) => {
    const document = structuredClone(conformancePackage())
    const [first] = document.layers
    document.layers.push({ ...first!, name: 'bow', role: 'headwear', z: document.layers.length })
    const switches = pasts.map(past => ({ layers: ['bow'], axis: 'headYaw' as const, past, back: past - 0.1, under: first!.name, seconds: 0.5 }))
    return { ...writeAnime25DPlayback(document, 10), drawing: { version: 1 as const, switches } } as typeof document
  }
  const player = new FigurePlayer(fakeCanvas({ live: {}, draws: 0 }), switching(0.4), undefined, () => 0.5)
  const { stage } = player as unknown as { stage: { switches: { now: () => number[] | undefined }, current: { headYaw: number }, frameNow: () => DrawnFrame } }
  const share = () => stage.switches.now()
  try {
    await player.loadAtlas(ATLAS)
    player.resize(300, 400, 1)
    player.tick(1 / 60)
    assert.deepEqual(share(), [0])
    player.set({ headYaw: 1 })
    const seen: number[] = []
    for (let i = 0; i < 180; i += 1) {
      player.tick(1 / 60)
      seen.push(share()![0]!)
    }
    assert.equal(seen.at(-1), 1)
    assert.deepEqual(stage.frameNow().switched, [1], 'told to what draws the frame')
    const steps = seen.map((to, i) => to - (seen[i - 1] ?? 0)).filter(step => step > 0)
    assert.ok(steps.length > 25 && Math.max(...steps) < 0.04, `half a second of ticks, ${steps.length} of them, ${Math.max(...steps)} at most`)
    // Before a tick of it: a canvas may be drawn sooner.
    await player.replaceLivePackage(switching(0.9, 0.3, 0.2), undefined, ATLAS)
    const { headYaw } = stage.current
    assert.ok(headYaw > 0.3)
    assert.deepEqual(share(), [headYaw >= 0.9 ? 1 : 0, 1, 1])
  }
  finally {
    player.dispose()
    restore()
  }
})
