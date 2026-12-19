import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Steps } from '../bind/steps'
import type { Anime25DPlaybackLayer } from '../package/types'
import type { GlLedger } from '../stage/stage.test-support'
import assert from 'node:assert/strict'
import test, { before } from 'node:test'
import { Arm3DSide } from '../arm3d/arm3dArm'
import { loadArm3DRuntime, replaceArm3DRuntimeImport } from '../arm3d/arm3dLoad'
import { abortError, isAbort, runSteps, runStepsSliced } from '../bind/steps'
import { fakeGl } from '../stage/stage.test-support'
import { Anime25DArmVariants } from './armVariantPresenter'

// Readied straight through (runSteps), a modelled arm needs its code loaded first (arm3dLoad.ts).
before(() => loadArm3DRuntime())

// How a modelled arm is taken in: worked out from its pictures with nothing made on the GPU (the figure shown is
// drawn meanwhile), then made, once the arms shown are let go. Its own working out is stood in for here.

const CANVAS = 1000

function layer(source: Partial<Anime25DPlaybackLayer>, rest: number[]): Anime25DGpuLayer {
  const points = Float32Array.from(rest)
  return {
    source: { name: source.role ?? 'layer', fade: null, side: null, ...source } as Anime25DPlaybackLayer,
    rest: points,
    deformed: points,
    frameOpacity: 1,
    geometryDirty: false,
  } as unknown as Anime25DGpuLayer
}

function figure(both = false) {
  const left = [
    layer({ role: 'handwear', side: 'L' }, [290, 600, 310, 600, 300, 1000]),
    layer({ role: 'arm-variant', side: 'L', fade: 'armVariant', armVariant: { gesture: 'wave', lift: 'whole', model: {} } } as Partial<Anime25DPlaybackLayer>, [250, 300, 350, 300, 300, 800]),
  ]
  if (!both) return left
  return [
    ...left,
    layer({ role: 'handwear', side: 'R' }, [690, 600, 710, 600, 700, 1000]),
    layer({ role: 'arm-variant', side: 'R', fade: 'armVariant', armVariant: { gesture: 'wave', lift: 'whole', model: {} } } as Partial<Anime25DPlaybackLayer>, [650, 300, 750, 300, 700, 800]),
  ]
}

interface Stand { worked: number, fail?: 'working' | 'making' }

/** In place of Arm3DSide.bindSteps: works for two steps, then makes three textures a step at a time and takes the gesture. */
function standIn(stand: Stand) {
  return function* (this: Arm3DSide, layers: readonly Anime25DGpuLayer[]): Steps<() => Steps<void>> {
    const side = this as unknown as { view: { picture: (p: { pixels: Uint8ClampedArray, width: number, height: number }) => WebGLTexture }, gestures: unknown[] }
    yield
    stand.worked += 1
    if (stand.fail === 'working') throw new Error('no picture')
    yield
    return function* () {
      const made: WebGLTexture[] = []
      for (let i = 0; i < 3; i += 1) {
        made.push(side.view.picture({ pixels: new Uint8ClampedArray(4), width: 1, height: 1 }))
        if (stand.fail === 'making' && i === 1) throw new Error('no texture')
        yield
      }
      const drawn = layers.find(l => l.source.role === 'arm-variant')!
      side.gestures.push({ layer: drawn, gesture: 'wave', bound: { sleeve: made[0], hand: made[1], drawn: made[2], restArm: {} } })
    }
  }
}

function withStandIn(stand: Stand, run: () => void | Promise<void>) {
  const own = Arm3DSide.prototype.bindSteps
  Arm3DSide.prototype.bindSteps = standIn(stand) as typeof own
  const done = () => { Arm3DSide.prototype.bindSteps = own }
  try {
    const result = run()
    if (result) return result.finally(done)
  } catch (error) {
    done()
    throw error
  }
  done()
}

function setUp(both = false) {
  const ledger: GlLedger = { live: {}, draws: 0 }
  const gl = fakeGl(ledger, {})
  const presenter = new Anime25DArmVariants()
  const layers = figure(both)
  const binding = presenter.measure(layers, CANVAS, { gl, atlas: {} as HTMLImageElement, canvasWidth: CANVAS })
  return { ledger, presenter, layers, binding }
}

test('a modelled arm is worked out with nothing made on the GPU, and made only as it is taken in', () => {
  const stand: Stand = { worked: 0 }
  withStandIn(stand, () => {
    const { ledger, presenter, binding } = setUp()
    runSteps(presenter.readySteps(binding))
    assert.equal(stand.worked, 1)
    assert.equal(ledger.live.Texture ?? 0, 0)
    // Taking it in does not work it out again; it makes its textures a step at a time.
    const taking = presenter.adoptSteps(binding)
    let steps = 0
    while (!taking.next().done) steps += 1
    assert.equal(stand.worked, 1)
    assert.ok(steps >= 3, `${steps} steps`)
    assert.equal(ledger.live.Texture, 3)
    assert.deepEqual(presenter.gestures(), { L: ['wave'], R: [] })
    presenter.dispose()
    assert.equal(ledger.live.Texture, 0)
  })
})

test('adopt alone works it out and makes it at once, as it always did', () => {
  const stand: Stand = { worked: 0 }
  withStandIn(stand, () => {
    const { ledger, presenter, binding } = setUp()
    presenter.adopt(binding)
    assert.equal(stand.worked, 1)
    assert.equal(ledger.live.Texture, 3)
    assert.deepEqual(presenter.gestures(), { L: ['wave'], R: [] })
  })
})

test('stopped while it is made, what it made is deleted and the stop goes on to the caller', () => {
  const stand: Stand = { worked: 0 }
  withStandIn(stand, () => {
    const { ledger, presenter, binding } = setUp()
    runSteps(presenter.readySteps(binding))
    const taking = presenter.adoptSteps(binding)
    taking.next()
    taking.next()
    assert.ok((ledger.live.Texture ?? 0) > 0)
    assert.throws(() => taking.throw(abortError()), (error: Error) => error.name === 'AbortError')
    assert.equal(ledger.live.Texture ?? 0, 0)
    assert.deepEqual(presenter.gestures(), { L: [], R: [] })
  })
})

test('an arm that cannot be worked out or made is raised flat, with nothing left on the GPU', () => {
  for (const fail of ['working', 'making'] as const) {
    const stand: Stand = { worked: 0, fail }
    withStandIn(stand, () => {
      const { ledger, presenter, binding } = setUp()
      const warn = console.warn
      console.warn = () => {}
      try {
        runSteps(presenter.readySteps(binding))
        runSteps(presenter.adoptSteps(binding))
      } finally {
        console.warn = warn
      }
      assert.equal(ledger.live.Texture ?? 0, 0, fail)
      // Raised flat: the drawn gesture is the one shown.
      assert.deepEqual(presenter.gestures(), { L: ['wave'], R: [] }, fail)
    })
  }
})

test('the programs an arm is worked out with go when nothing shown draws with them, and stay while one does', () => {
  const stand: Stand = { worked: 0 }
  withStandIn(stand, () => {
    // Worked out for a swap that then failed: nothing shown is modelled, so what working it out made goes.
    const idle = setUp()
    runSteps(idle.presenter.readySteps(idle.binding))
    assert.ok((idle.ledger.live.Program ?? 0) > 0)
    idle.presenter.releaseIdle()
    assert.equal(idle.ledger.live.Program ?? 0, 0)
    assert.equal(idle.ledger.live.VertexArray ?? 0, 0)
    // Shown, its arm draws with them: they stay, and it is drawn as before.
    const shown = setUp()
    shown.presenter.adopt(shown.binding)
    const programs = shown.ledger.live.Program
    assert.ok((programs ?? 0) > 0)
    shown.presenter.releaseIdle()
    assert.equal(shown.ledger.live.Program, programs)
    assert.deepEqual(shown.presenter.gestures(), { L: ['wave'], R: [] })
  })
})

test('an outfit taken in with no modelled arm lets go of what readying another made', () => {
  const stand: Stand = { worked: 0 }
  withStandIn(stand, () => {
    // Readied for a swap that another overtook; the outfit then taken has its arms raised flat.
    const { ledger, presenter, binding } = setUp()
    runSteps(presenter.readySteps(binding))
    assert.ok((ledger.live.Program ?? 0) > 0)
    const flat = presenter.measure([figure()[0]], CANVAS)
    presenter.adopt(flat)
    assert.equal(ledger.live.Program ?? 0, 0)
    assert.equal(ledger.live.VertexArray ?? 0, 0)
  })
})

// The modelled arm's code comes on demand (arm3dLoad.ts). Readying, run sliced as a swap runs it, waits for it.
const slice = { pause: async () => {} }

test('when the modelled arm\'s code cannot be fetched, its arm is raised flat, readying does not fail, and the next package asks again', async () => {
  const stand: Stand = { worked: 0 }
  const warn = console.warn
  const warned: string[] = []
  console.warn = (...args: unknown[]) => { warned.push(args.map(String).join(' ')) }
  // The chunk fails once (a 503), and comes the next time it is asked for.
  let asked = 0
  const restore = replaceArm3DRuntimeImport(() => {
    asked += 1
    return asked === 1 ? Promise.reject(new Error('the chunk came back 503')) : import('../arm3d/arm3dRuntime')
  })
  try {
    await withStandIn(stand, async () => {
      const { ledger, presenter, binding } = setUp()
      await runStepsSliced(presenter.readySteps(binding), slice)
      assert.equal(binding.ready.L, null)
      assert.equal(stand.worked, 0)
      assert.equal(warned.length, 1)
      assert.match(warned[0]!, /gesture arm drawn flat: its 3D code could not be fetched/)
      presenter.adopt(binding)
      assert.deepEqual(presenter.gestures(), { L: ['wave'], R: [] }, 'raised flat, its gesture is still there')
      assert.equal(ledger.live.Texture ?? 0, 0)
      presenter.dispose()
      // The failure is not kept: the next package fetches it again, and its arm is modelled.
      const next = setUp()
      await runStepsSliced(next.presenter.readySteps(next.binding), slice)
      assert.notEqual(next.binding.ready.L, null)
      assert.equal(stand.worked, 1)
      assert.equal(asked, 2)
      next.presenter.dispose()
    })
  } finally {
    console.warn = warn
    restore()
    await loadArm3DRuntime()
  }
})

test('while the modelled arm\'s code is on its way, the arms shown stay, and a swap stopped then leaves nothing behind', async () => {
  const stand: Stand = { worked: 0 }
  try {
    await withStandIn(stand, async () => {
      // An outfit shown with its modelled arm, made while the code was at hand.
      const shown = setUp()
      shown.presenter.adopt(shown.binding)
      const textures = shown.ledger.live.Texture
      assert.deepEqual(shown.presenter.gestures(), { L: ['wave'], R: [] })
      // The code is fetched again, slowly: readying the next outfit's arm waits for it.
      let arrive!: () => void
      const arrived = new Promise<void>((resolve) => { arrive = resolve })
      replaceArm3DRuntimeImport(async () => {
        await arrived
        return import('../arm3d/arm3dRuntime')
      })
      const next = shown.presenter.measure(figure(), CANVAS, { gl: fakeGl(shown.ledger, {}), atlas: {} as HTMLImageElement, canvasWidth: CANVAS })
      const stop = new AbortController()
      const readying = runStepsSliced(shown.presenter.readySteps(next), { ...slice, signal: stop.signal })
      for (let i = 0; i < 5; i += 1) await new Promise(resolve => setTimeout(resolve, 0))
      assert.equal(stand.worked, 1, 'only the shown arm has been worked out')
      assert.deepEqual(shown.presenter.gestures(), { L: ['wave'], R: [] })
      assert.equal(shown.ledger.live.Texture, textures)
      // Another swap stops this one before the code comes: it stops as the code comes, having worked out nothing.
      stop.abort()
      arrive()
      await assert.rejects(readying, error => isAbort(error))
      assert.equal(stand.worked, 1)
      assert.equal(next.ready.L, undefined)
      assert.deepEqual(shown.presenter.gestures(), { L: ['wave'], R: [] })
      assert.equal(shown.ledger.live.Texture, textures)
      // The code is at hand now: the swap after it readies at once.
      const after = shown.presenter.measure(figure(), CANVAS, { gl: fakeGl(shown.ledger, {}), atlas: {} as HTMLImageElement, canvasWidth: CANVAS })
      await runStepsSliced(shown.presenter.readySteps(after), slice)
      assert.notEqual(after.ready.L, null)
      assert.equal(stand.worked, 2)
      shown.presenter.dispose()
    })
  } finally {
    replaceArm3DRuntimeImport(() => import('../arm3d/arm3dRuntime'))
    await loadArm3DRuntime()
  }
})

test('two swaps waiting for the modelled arm\'s code ask for it once; the one stopped stops, the other readies', async () => {
  const stand: Stand = { worked: 0 }
  let asked = 0
  let arrive!: () => void
  const arrived = new Promise<void>((resolve) => { arrive = resolve })
  replaceArm3DRuntimeImport(async () => {
    asked += 1
    await arrived
    return import('../arm3d/arm3dRuntime')
  })
  try {
    await withStandIn(stand, async () => {
      const first = setUp()
      const second = setUp()
      const stop = new AbortController()
      const stopped = runStepsSliced(first.presenter.readySteps(first.binding), { ...slice, signal: stop.signal })
      const readying = runStepsSliced(second.presenter.readySteps(second.binding), slice)
      for (let i = 0; i < 5; i += 1) await new Promise(resolve => setTimeout(resolve, 0))
      stop.abort()
      arrive()
      await assert.rejects(stopped, error => isAbort(error))
      await readying
      assert.equal(asked, 1)
      assert.equal(first.binding.ready.L, undefined)
      assert.notEqual(second.binding.ready.L, null)
      assert.equal(stand.worked, 1)
      first.presenter.dispose()
      second.presenter.dispose()
    })
  } finally {
    replaceArm3DRuntimeImport(() => import('../arm3d/arm3dRuntime'))
    await loadArm3DRuntime()
  }
})

test('a swap stopped while the modelled arm\'s code fails to come stops: no flat arm, no warning, nothing asked again', async () => {
  const stand: Stand = { worked: 0 }
  const warn = console.warn
  const warned: string[] = []
  console.warn = (...args: unknown[]) => { warned.push(args.map(String).join(' ')) }
  let asked = 0
  let refuse!: () => void
  const refused = new Promise<void>((resolve) => { refuse = resolve })
  replaceArm3DRuntimeImport(async () => {
    asked += 1
    await refused
    throw new Error('the chunk came back 503')
  })
  try {
    await withStandIn(stand, async () => {
      const { presenter, binding } = setUp()
      const stop = new AbortController()
      const readying = runStepsSliced(presenter.readySteps(binding), { ...slice, signal: stop.signal })
      for (let i = 0; i < 5; i += 1) await new Promise(resolve => setTimeout(resolve, 0))
      stop.abort()
      refuse()
      await assert.rejects(readying, error => isAbort(error))
      assert.equal(binding.ready.L, undefined)
      assert.deepEqual(warned, [])
      assert.equal(asked, 1)
      presenter.dispose()
    })
  } finally {
    console.warn = warn
    replaceArm3DRuntimeImport(() => import('../arm3d/arm3dRuntime'))
    await loadArm3DRuntime()
  }
})

test('readied straight through before the modelled arm\'s code is loaded, readying fails: it is not raised flat unnoticed', async () => {
  replaceArm3DRuntimeImport(() => new Promise(() => {}))
  try {
    withStandIn({ worked: 0 }, () => {
      const { presenter, binding } = setUp()
      assert.throws(() => runSteps(presenter.readySteps(binding)), /modelled arm's code is not loaded/)
      presenter.dispose()
    })
  } finally {
    replaceArm3DRuntimeImport(() => import('../arm3d/arm3dRuntime'))
    await loadArm3DRuntime()
  }
})

test('a package with two modelled arms whose code cannot be fetched asks for it once and warns once', async () => {
  const stand: Stand = { worked: 0 }
  const warn = console.warn
  const warned: string[] = []
  console.warn = (...args: unknown[]) => { warned.push(args.map(String).join(' ')) }
  let asked = 0
  replaceArm3DRuntimeImport(() => {
    asked += 1
    return Promise.reject(new Error('the chunk came back 503'))
  })
  try {
    await withStandIn(stand, async () => {
      const { presenter, binding } = setUp(true)
      assert.ok(binding.modelled.L && binding.modelled.R, 'both arms are modelled')
      await runStepsSliced(presenter.readySteps(binding), slice)
      assert.deepEqual(binding.ready, { L: null, R: null })
      assert.equal(asked, 1)
      assert.equal(warned.length, 1)
      assert.equal(stand.worked, 0)
      presenter.dispose()
    })
  } finally {
    console.warn = warn
    replaceArm3DRuntimeImport(() => import('../arm3d/arm3dRuntime'))
    await loadArm3DRuntime()
  }
})
