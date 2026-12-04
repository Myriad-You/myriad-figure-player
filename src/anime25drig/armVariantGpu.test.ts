import type { Modelled } from './armFigure.test-support'
import type { Anime25DArmSide } from './armVariantPresenter'
import type { Anime25DGpuLayer } from './layerGpuBinding'
import assert from 'node:assert/strict'
import test from 'node:test'
import { FIGURE_CANVAS, installPaintPage, modelledFigure } from './armFigure.test-support'
import { Anime25DArmVariants } from './armVariantPresenter'
import { fakeGl, newGlLedger } from './stage.test-support'
import { abortError, runSteps } from './steps'

// What a modelled arm leaves on the GPU, with its own working out and making run (Arm3DSide.bindSteps and what it
// returns, not a stand-in): on a figure of two modelled arms (armFigure.test-support), pictures drawn by a 2D
// canvas that draws, and a WebGL2 context that keeps every object it makes until its first delete.

/** What the arms' view makes as the first arm is worked out, and keeps until dispose: its programs and one vertex array. */
const VIEW_AT_FIRST = { Program: 8, VertexArray: 1 }
/** What it has made besides once an arm has been baked: the bake's mesh (four arrays and its indices, one vertex array). */
const VIEW_ONCE_BAKED = { ...VIEW_AT_FIRST, VertexArray: 2, Buffer: 5 }

const aborted = (error: Error) => error.name === 'AbortError'

function setUp() {
  const page = installPaintPage()
  const ledger = newGlLedger()
  // A bake reads its sleeve back written all over.
  ledger.read = into => (into as Uint8Array).fill(255)
  const gl = fakeGl(ledger, {})
  const presenter = new Anime25DArmVariants()
  const warned: unknown[][] = []
  const warn = console.warn
  console.warn = (...args: unknown[]) => { warned.push(args) }
  /** An outfit measured: its layers, and its arms not yet worked out. */
  const outfit = (modelled?: Modelled) => {
    const { atlas, layers } = modelledFigure(modelled)
    return { layers, binding: presenter.measure(layers, FIGURE_CANVAS.height, { gl, atlas, canvasWidth: FIGURE_CANVAS.width }) }
  }
  /** Of a kind of GL object, how many are live. */
  const live = (kind: string) => ledger.live[kind] ?? 0
  /** The live objects, kinds with none left out. */
  const held = () => Object.fromEntries(Object.entries(ledger.live).filter(([, count]) => count !== 0))
  const modelledSides = () => presenter.modelledArms().map(({ side }) => side)
  /** A few frames drawn, each side raising a gesture: the view's target and its meshes are made. */
  const draw = (frames = 3) => {
    for (const { side, arm } of presenter.modelledArms()) presenter.request(side, arm.gestures[0].gesture)
    for (let i = 0; i < frames; i++) {
      presenter.applyOpacity(i / 30)
      presenter.applyLift(i / 30)
      presenter.drawModelled(presenter.drawnArms(), FIGURE_CANVAS.width, FIGURE_CANVAS.height, () => {})
    }
  }
  const done = () => {
    console.warn = warn
    page.restore()
  }
  return { ledger, paint: page.paint, presenter, warned, outfit, live, held, modelledSides, draw, done }
}

/** Nothing of a modelled arm is left on the layers: none has a texture of its own or follows the arm. */
function assertLayersLetGo(layers: readonly Anime25DGpuLayer[], sides: readonly Anime25DArmSide[], at: string): void {
  for (const layer of layers) {
    if (!sides.includes(layer.source.side as Anime25DArmSide)) continue
    assert.equal(layer.ownTexture, null, `${at}: ${layer.source.name} keeps its own texture`)
    assert.equal(layer.follows, false, `${at}: ${layer.source.name} still follows`)
    assert.equal(layer.followers, undefined, `${at}: ${layer.source.name} still has followers`)
  }
}

interface Made { kind?: string, deleted?: boolean }

/** A bound arm's textures by name, as the context made them. */
function boundTextures(bound: object): Array<[string, Made]> {
  return Object.entries(bound).flatMap(([name, value]): Array<[string, Made]> => {
    const made = ((value as { texture?: Made } | null)?.texture ?? value) as Made | null
    return made?.kind === 'Texture' ? [[name, made]] : []
  })
}

/** Every texture the arms shown draw with: their bound ones and their gesture layers' own. */
function texturesShown(presenter: Anime25DArmVariants): Set<Made> {
  const shown = new Set<Made>()
  for (const { arm } of presenter.modelledArms()) {
    for (const g of arm.gestures) {
      for (const [, texture] of boundTextures(g.bound)) shown.add(texture)
      if (g.layer.ownTexture) shown.add(g.layer.ownTexture.texture as Made)
    }
  }
  return shown
}

/** The live textures are the ones the arms shown draw with, each of them live: none left over, none of theirs gone. */
function assertOnlyShownTextures(presenter: Anime25DArmVariants, live: number, at: string, besides = 0): void {
  const shown = texturesShown(presenter)
  for (const texture of shown) assert.equal(texture.deleted, false, `${at}: an arm shown draws with a deleted texture`)
  assert.equal(live, shown.size + besides, `${at}: live textures`)
}

/** Only a texture is ever deleted a second time (which a browser ignores): see the note at the foot. */
function assertOnlyTexturesTwice(twice: readonly string[], at: string): void {
  assert.deepEqual(twice.filter(kind => kind !== 'Texture'), [], `${at}: deleted twice`)
}

test('working modelled arms out of their pictures makes no texture, framebuffer or buffer: only their view\'s programs and vertex array', () => {
  const { ledger, paint, presenter, warned, outfit, held, done } = setUp()
  try {
    const { binding } = outfit()
    assert.deepEqual(Object.keys(binding.modelled), ['L', 'R'])
    assert.deepEqual(ledger.made, {})
    const working = presenter.readySteps(binding)
    let steps = 0
    while (!working.next().done) {
      steps++
      // (Of everything ever made, so one made and deleted again would show.)
      assert.equal(ledger.made.Texture ?? 0, 0, `a texture made by step ${steps}`)
    }
    assert.ok(steps > 20, `${steps} steps`)
    // Known and meant: the arms' view is made as the first arm is worked out, its eight programs and the vertex
    // array of its full-screen passes with it. Nothing else, ever: no texture, framebuffer, renderbuffer or buffer.
    assert.deepEqual(ledger.made, { Program: 8, Shader: 16, VertexArray: 1 })
    assert.deepEqual(held(), VIEW_AT_FIRST)
    assert.deepEqual(ledger.twice, [])
    // Both arms were worked out (neither is to be raised flat), from pictures really drawn, their canvases let go.
    assert.ok(binding.ready.L && binding.ready.R)
    assert.deepEqual(warned, [])
    assert.ok(paint.made > 20, `${paint.made} canvases`)
    assert.equal(paint.held, 0)
    // Not taken in after all, there is nothing of it to let go; the view goes with the presenter.
    presenter.dispose()
    assert.deepEqual(held(), {})
  }
  finally {
    done()
  }
})

test('two modelled arms are made as their pictures have them, and dispose lets go of all they and their view made', () => {
  const { ledger, presenter, warned, outfit, live, held, modelledSides, draw, done } = setUp()
  try {
    const { layers, binding } = outfit()
    runSteps(presenter.readySteps(binding))
    runSteps(presenter.adoptSteps(binding))
    // Neither fell back to its drawn arms, and each gesture has the textures its kind of arm draws with: a bust's
    // its sleeve lifted, its elbow and its ground's cut (and its whole drawn hand where one is kept); a standing
    // figure's its shoulder's cap and its drawing's upper arm (and forearm, held still).
    assert.deepEqual(warned, [])
    assert.deepEqual(modelledSides(), ['L', 'R'])
    const bust = ['armMask', 'drawn', 'elbow', 'groundClip', 'hand', 'lifted', 'restArm', 'sleeve']
    const standing = ['armMask', 'cap', 'drawn', 'hand', 'held', 'heldBeside', 'restArm', 'sleeve']
    const made = Object.fromEntries(presenter.modelledArms().flatMap(({ side, arm }) => arm.gestures.map(g => [`${side} ${g.gesture}`, boundTextures(g.bound).map(([name]) => name).sort()])))
    assert.deepEqual(made, {
      'L wave': [...bust, 'full'].sort(),
      'L point': bust,
      'R wave': standing,
      'R chin': [...standing, 'heldFore', 'heldForeFront'].sort(),
    })
    assert.ok(layers.filter(layer => layer.source.role === 'arm-variant').every(layer => layer.ownTexture && layer.follows))
    // Making deletes nothing twice, and leaves no texture but the ones the arms draw with (its framebuffers gone).
    assert.deepEqual(ledger.twice, [])
    assertOnlyShownTextures(presenter, live('Texture'), 'made')
    assert.deepEqual(held(), { ...VIEW_ONCE_BAKED, Texture: texturesShown(presenter).size })
    // Drawn, the view has its target and meshes besides.
    draw()
    assert.ok(ledger.draws > 0)
    assert.ok(live('Framebuffer') > 0 && live('Renderbuffer') > 0 && live('Buffer') > VIEW_ONCE_BAKED.Buffer)
    presenter.dispose()
    // As before any of it: every create has its delete.
    assert.deepEqual(held(), {})
    for (const kind of Object.keys(ledger.made)) assert.equal(live(kind), 0, kind)
    assertOnlyTexturesTwice(ledger.twice, 'dispose')
    assertLayersLetGo(layers, ['L', 'R'], 'dispose')
  }
  finally {
    done()
  }
})

// Stopped (an abort thrown in, as runStepsSliced throws one) at every step of the making in turn, an arm of each
// kind alone: a bust's, each gesture made whole before the next, and a standing figure's two, bound at the end.
for (const [whose, side, modelled] of [['a bust\'s arm', 'L', { L: ['wave'], R: [] }], ['a standing figure\'s arm of two gestures', 'R', { L: [] }]] as const) {
  test(`stopped at any step of its making, ${whose} leaves nothing it made, and the next is taken in whole`, () => {
    const { ledger, paint, presenter, warned, outfit, live, held, modelledSides, draw, done } = setUp()
    try {
      // Taken in once, whole: how many steps that is, and what it holds.
      const first = outfit(modelled)
      runSteps(presenter.readySteps(first.binding))
      const taking = presenter.adoptSteps(first.binding)
      let total = 0
      while (!taking.next().done) total++
      assert.deepEqual(modelledSides(), [side])
      const whole = held()
      assert.ok(total > 20, `${total} steps`)
      for (let at = 1; at <= total; at++) {
        const where = `stopped at step ${at} of ${total}`
        const { layers, binding } = outfit(modelled)
        runSteps(presenter.readySteps(binding))
        const stopped = presenter.adoptSteps(binding)
        for (let i = 0; i < at; i++) assert.equal(stopped.next().done, false, where)
        assert.throws(() => stopped.throw(abortError()), aborted, where)
        // Everything this run made is deleted: no texture or framebuffer is left, and what is left is the view's own
        // (its programs, and the bake's mesh, kept from one arm to the next: counted apart, VIEW_ONCE_BAKED).
        assert.deepEqual(held(), VIEW_ONCE_BAKED, where)
        assert.equal(live('Texture'), 0, where)
        assert.equal(live('Framebuffer'), 0, where)
        assertOnlyTexturesTwice(ledger.twice, where)
        assert.deepEqual(modelledSides(), [], where)
        assert.deepEqual(presenter.gestures()[side], [], where)
        assertLayersLetGo(layers, [side], where)
        assert.equal(paint.held, 0, where)
      }
      // Still of use: the next outfit's arm is taken in whole, holds what the first did, is drawn, and goes.
      const next = outfit(modelled)
      presenter.adopt(next.binding)
      assert.deepEqual(modelledSides(), [side])
      assert.deepEqual(held(), whole)
      assertOnlyShownTextures(presenter, live('Texture'), 'taken in after')
      draw()
      assert.deepEqual(warned, [])
      presenter.dispose()
      assert.deepEqual(held(), {})
    }
    finally {
      done()
    }
  })
}

test('stopped in a later gesture or in the other side\'s arm, what was being made goes and an arm already taken in stays whole', () => {
  const { ledger, paint, presenter, outfit, live, held, modelledSides, done } = setUp()
  try {
    // Both arms taken in once: the steps after which a texture had been made.
    const first = outfit()
    runSteps(presenter.readySteps(first.binding))
    const taking = presenter.adoptSteps(first.binding)
    const after: number[] = []
    let total = 0
    for (let textures = 0; !taking.next().done;) {
      total++
      if (ledger.made.Texture !== textures) after.push(total)
      textures = ledger.made.Texture
    }
    const whole = held()
    // Every third of them, through the left arm's two gestures and the right arm (each costs all the making before it).
    const stops = after.filter((_, i) => i % 3 === 1)
    const seen = new Set<string>()
    for (const at of stops) {
      const where = `stopped at step ${at} of ${total}`
      const { layers, binding } = outfit()
      runSteps(presenter.readySteps(binding))
      const stopped = presenter.adoptSteps(binding)
      for (let i = 0; i < at; i++) assert.equal(stopped.next().done, false, where)
      assert.throws(() => stopped.throw(abortError()), aborted, where)
      // The left arm, taken in before the stop, is the presenter's still, and whole; nothing else is left.
      const sides = modelledSides()
      seen.add(sides.join())
      assert.ok(sides.length === 0 || sides.join() === 'L', where)
      assertOnlyShownTextures(presenter, live('Texture'), where)
      assert.equal(live('Framebuffer'), 0, where)
      assert.deepEqual(held(), sides.length ? { ...VIEW_ONCE_BAKED, Texture: texturesShown(presenter).size } : VIEW_ONCE_BAKED, where)
      assertOnlyTexturesTwice(ledger.twice, where)
      assertLayersLetGo(layers, sides.length ? ['R'] : ['L', 'R'], where)
      assert.equal(paint.held, 0, where)
    }
    // Stopped both before the left arm was whole and after it.
    assert.deepEqual([...seen].sort(), ['', 'L'])
    assert.ok(stops.length >= 8, `${stops.length} stops`)
    presenter.adopt(outfit().binding)
    assert.deepEqual(modelledSides(), ['L', 'R'])
    assert.deepEqual(held(), whole)
    presenter.dispose()
    assert.deepEqual(held(), {})
  }
  finally {
    done()
  }
})

test('outfits swapped three times over hold no more on the GPU than the first, and the next is worked out with nothing made', () => {
  const { ledger, presenter, warned, outfit, live, held, modelledSides, draw, done } = setUp()
  try {
    let shown = outfit()
    presenter.adopt(shown.binding)
    draw()
    const first = held()
    const draws = ledger.draws
    for (let swap = 1; swap <= 3; swap++) {
      const where = `swap ${swap}`
      const next = outfit()
      const made = { ...ledger.made }
      // Worked out while the arms shown stay as they are: not one GL object is made, and they can still be drawn.
      runSteps(presenter.readySteps(next.binding))
      assert.deepEqual(ledger.made, made, where)
      assert.deepEqual(held(), first, where)
      draw()
      // Taken in, in the same view: the arms shown before are let go, their layers too.
      runSteps(presenter.adoptSteps(next.binding))
      assertLayersLetGo(shown.layers, ['L', 'R'], where)
      assert.deepEqual(modelledSides(), ['L', 'R'], where)
      draw()
      assert.deepEqual(held(), first, where)
      // (Besides the arms' own, the three textures of the view's target.)
      assertOnlyShownTextures(presenter, live('Texture'), where, 3)
      assertOnlyTexturesTwice(ledger.twice, where)
      shown = next
    }
    assert.ok(ledger.draws > draws)
    assert.deepEqual(warned, [])
    presenter.dispose()
    assert.deepEqual(held(), {})
  }
  finally {
    done()
  }
})

test('a side whose arm cannot be made is raised flat with nothing of it left on the GPU, and the other side\'s arm is whole', () => {
  // How many textures each side's arm makes (those it deletes again as it goes too): the left's first.
  const count = (modelled?: { R: [] }) => {
    const { ledger, presenter, outfit, done } = setUp()
    try {
      presenter.adopt(outfit(modelled).binding)
      return ledger.made.Texture
    }
    finally {
      done()
    }
  }
  const left = count({ R: [] })
  const both = count()
  assert.ok(left > 10 && both - left > 10, `${left} of ${both}`)
  // The context gives no texture, once: the first, a middle and the last of each side's; or no framebuffer to bake in.
  const refusals: Array<[kind: string, nth: number, flat: Anime25DArmSide]> = [
    ['Texture', 1, 'L'],
    ['Texture', left >> 1, 'L'],
    ['Texture', left, 'L'],
    ['Texture', left + 1, 'R'],
    ['Texture', (left + both) >> 1, 'R'],
    ['Texture', both, 'R'],
    ['Framebuffer', 1, 'L'],
  ]
  for (const [kind, nth, flat] of refusals) {
    const where = `no ${kind} at the ${nth}th asked for`
    const { ledger, paint, presenter, warned, outfit, live, held, modelledSides, draw, done } = setUp()
    try {
      let asked = 0
      ledger.refuse = of => of === kind && ++asked === nth
      const { layers, binding } = outfit()
      runSteps(presenter.readySteps(binding))
      runSteps(presenter.adoptSteps(binding))
      const other = flat === 'L' ? 'R' : 'L'
      // That side fell back to its drawn arms, said so once, and the other is modelled.
      assert.equal(warned.length, 1, where)
      assert.deepEqual(modelledSides(), [other], where)
      assert.deepEqual(presenter.gestures(), { L: ['wave', 'point'], R: ['wave', 'chin'] }, where)
      assert.equal(presenter.aimOf(flat, 'wave'), null, where)
      // Nothing of the side that failed is left: every live texture is one the other side's arm draws with.
      assertOnlyShownTextures(presenter, live('Texture'), where)
      assert.ok(live('Texture') > 0, where)
      assert.equal(live('Framebuffer'), 0, where)
      assertLayersLetGo(layers, [flat], where)
      assertOnlyTexturesTwice(ledger.twice, where)
      assert.equal(paint.held, 0, where)
      // The flat arm is raised and the modelled one drawn; then all of it goes.
      presenter.request(flat, 'wave')
      draw()
      assert.equal(presenter.raised()[flat], 'wave', where)
      presenter.dispose()
      assert.deepEqual(held(), {}, where)
    }
    finally {
      done()
    }
  }
})

// A texture deleted twice. The ledger keeps these apart (`twice`) and counts an object live until its first delete,
// as a browser does, where a second delete of the same object does nothing. The arm's code does delete some twice:
// the one sleeve a standing figure's gestures share, once for each of them as they are let go; and, stopped or
// failed once a gesture is whole, what both the view's `making` and the arm's own dispose let go. So the tests
// hold it to this: only ever a texture, and never one an arm shown still draws with.
