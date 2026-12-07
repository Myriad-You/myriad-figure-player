import type { Anime25DGpuLayer } from './layerGpuBinding'
import type { GlLedger } from './stage.test-support'
import type { Steps } from './steps'
import type { Anime25DPlaybackLayer } from './types'
import assert from 'node:assert/strict'
import test from 'node:test'
import { Arm3DSide } from './arm3dArm'
import { Anime25DArmVariants } from './armVariantPresenter'
import { fakeGl } from './stage.test-support'
import { abortError, runSteps } from './steps'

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

function figure() {
  return [
  layer({ role: 'handwear', side: 'L' }, [290, 600, 310, 600, 300, 1000]),
  layer({ role: 'arm-variant', side: 'L', fade: 'armVariant', armVariant: { gesture: 'wave', lift: 'whole', model: {} } } as Partial<Anime25DPlaybackLayer>, [250, 300, 350, 300, 300, 800]),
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

function setUp() {
  const ledger: GlLedger = { live: {}, draws: 0 }
  const gl = fakeGl(ledger, {})
  const presenter = new Anime25DArmVariants()
  const layers = figure()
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
