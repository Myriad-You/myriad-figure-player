import type { Anime25DArmAim } from '../arm3d/arm3dReach'
import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Anime25DArmVariant } from '../package/types'
import type { PoseFigure } from '../pose/poseFrame'
import type { Modelled } from './armFigure.test-support'
import type { Anime25DArmSide } from './armVariantPresenter'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import test, { before } from 'node:test'
import { arm3DOnBody } from '../arm3d/arm3dArm'
import { arm3DFolded } from '../arm3d/arm3dCarry'
import { loadArm3DRuntime } from '../arm3d/arm3dLoad'
import { arm3DWristMesh } from '../arm3d/arm3dMesh'
import { arm3DWristPic } from '../arm3d/arm3dView'
import { abortError, runSteps } from '../bind/steps'
import { armPatches, EditMarks, paintSources } from '../edit/editMarks'
import { IDENTITY_DRIVER } from '../motion/driver'
import { capturePose, poseFits, poseFrame } from '../pose/poseFrame'
import { layerCropRect, readLayerPixels } from '../render/webglRuntime'
import { fakeGl, newGlLedger } from '../stage/stage.test-support'
import { carriedPieces } from './armCarried'
import { FIGURE_CANVAS, installPaintPage, modelledFigure } from './armFigure.test-support'
import { Anime25DArmVariants } from './armVariantPresenter'

// Readied straight through (runSteps), a modelled arm needs its code loaded first (arm3dLoad.ts).
before(() => loadArm3DRuntime())

// What a modelled arm leaves on the GPU, with its own working out and making run (Arm3DSide.bindSteps and what it
// returns, not a stand-in): on a figure of two modelled arms (armFigure.test-support), pictures drawn by a 2D
// canvas that draws, and a WebGL2 context that keeps every object it makes until its first delete.

/** What the arms' view makes as the first arm is worked out, and keeps until dispose: its programs and one vertex array. */
const VIEW_AT_FIRST = { Program: 8, VertexArray: 1 }
/** What it has made besides once an arm has been baked: the bake's mesh (four arrays and its indices, one vertex array). */
const VIEW_ONCE_BAKED = { ...VIEW_AT_FIRST, VertexArray: 2, Buffer: 5 }

/** What its target holds once an arm has been drawn, kept until dispose: four framebuffers, two renderbuffers, three textures. */
const VIEW_TARGET = { Framebuffer: 4, Renderbuffer: 2, Texture: 3 }

const aborted = (error: Error) => error.name === 'AbortError'

function setUp() {
  const page = installPaintPage()
  const ledger = { ...newGlLedger(), sent: 0 }
  // A bake reads its sleeve back written all over.
  ledger.read = into => (into as Uint8Array).fill(255)
  const gl = fakeGl(ledger, {})
  const presenter = new Anime25DArmVariants()
  const warned: unknown[][] = []
  const warn = console.warn
  console.warn = (...args: unknown[]) => { warned.push(args) }
  /** An outfit measured: its layers, and its arms not yet worked out. */
  const outfit = (modelled?: Modelled, change?: (layers: readonly Anime25DGpuLayer[]) => void) => {
    const { atlas, layers } = modelledFigure(modelled)
    change?.(layers)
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
  /** One frame at `time` as the stage draws it; returns how many times it sent buffer data and how many arms it drew. */
  const frame = (time: number) => {
    const sent = ledger.sent
    presenter.applyOpacity(time)
    presenter.applyLift(time)
    const arms = presenter.drawnArms()
    presenter.drawModelled(arms, FIGURE_CANVAS.width, FIGURE_CANVAS.height, () => {})
    return { sent: ledger.sent - sent, drawn: arms.filter(arm => arm.now).length }
  }
  const done = () => {
    console.warn = warn
    page.restore()
  }
  return { ledger, gl, paint: page.paint, presenter, warned, outfit, live, held, modelledSides, draw, frame, done }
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

test('a bust\'s modelled arm is cut at the side where the picture\'s edge cuts its drawn arm, and only there', () => {
  const { presenter, outfit, done } = setUp()
  try {
    /** Her layers named cut off `at` an x: what of the atlas they show, and where, starts there. */
    const cropped = (at: Readonly<Record<string, number>>) => (layers: readonly Anime25DGpuLayer[]) => {
      for (const layer of layers) {
        const s = layer.source
        const x = at[s.name]
        if (x === undefined || s.x >= x) continue
        const k = s.atlas.w / s.w
        Object.assign(s, { atlas: { ...s.atlas, x: s.atlas.x + (x - s.x) * k, w: s.atlas.w - (x - s.x) * k }, w: s.x + s.w - x, x })
        for (let i = 0; i < layer.rest.length; i += 2) layer.rest[i] = Math.max(x, layer.rest[i])
        layer.deformed = layer.rest.slice()
      }
    }
    const sides = (change?: (layers: readonly Anime25DGpuLayer[]) => void) => {
      const { binding } = outfit({ L: ['wave', 'point'], R: [] }, change)
      runSteps(presenter.readySteps(binding))
      runSteps(presenter.adoptSteps(binding))
      presenter.applyOpacity(0)
      presenter.applyLift(0)
      return presenter.drawnArms().find(arm => arm.now)!.now!.frame.sides
    }
    // Her drawn arm whole, ending inside the picture.
    assert.deepEqual(sides(), [-Infinity, Infinity])
    // Cut at x 85, down through her sleeve, her body no farther out.
    assert.deepEqual(sides(cropped({ 'handwear-L': 85, 'body': 86 })), [85, Infinity])
    // As straight, but her body goes on past it.
    assert.deepEqual(sides(cropped({ 'handwear-L': 85 })), [-Infinity, Infinity])
  } finally {
    done()
  }
})

test('two gestures share their portrait\'s pictures only where their arm hangs alike, and each has the textures it has alone', () => {
  /**
   * The pictures uploaded as the left arm's `gestures` are made, each as its size and bytes, and the canvases that took.
   * `apart`: the gestures are of no one look (each measures its hanging forearm, none draws its hanging hand), so
   * each hangs its own arm, the pointing one's further out.
   */
  const uploaded = (gestures: readonly string[], apart = false) => {
    const { paint, presenter, warned, outfit, gl, done } = setUp()
    try {
      const pictures: string[] = []
      const { texImage2D } = gl
      gl.texImage2D = ((...args: unknown[]) => {
        const pixels = args.at(-1)
        if (ArrayBuffer.isView(pixels)) pictures.push(`${args[3]}x${args[4]} ${createHash('sha256').update(new Uint8Array(pixels.buffer, pixels.byteOffset, pixels.byteLength)).digest('hex')}`)
        return (texImage2D as (...rest: unknown[]) => void).apply(gl, args)
      }) as typeof gl.texImage2D
      const { binding } = outfit({ L: gestures, R: [] }, (layers) => {
        for (const { source } of apart ? layers : []) {
          const model = source.side === 'L' ? source.armVariant?.model : undefined
          if (!model) continue
          model.restFore = model.fore
          if (source.armVariant!.gesture !== 'point') continue
          const { shoulder, elbow, wrist } = model.rest
          model.rest = { shoulder, elbow: [elbow[0] - 12, elbow[1], elbow[2]], wrist: [wrist[0] - 24, wrist[1], wrist[2]] }
        }
      })
      const before = paint.made
      runSteps(presenter.readySteps(binding))
      const canvases = paint.made - before
      runSteps(presenter.adoptSteps(binding))
      assert.deepEqual(warned, [])
      presenter.dispose()
      return { pictures: pictures.sort(), canvases }
    }
    finally {
      done()
    }
  }
  const wave = uploaded(['wave'])
  const point = uploaded(['point'])
  const both = uploaded(['wave', 'point'])
  assert.ok(wave.pictures.length > 5, `${wave.pictures.length} pictures`)
  assert.notDeepEqual(wave.pictures, point.pictures)
  assert.deepEqual(both.pictures, [...wave.pictures, ...point.pictures].sort())
  // The whole portrait about the arm and the arm by itself: composed for the first gesture only. And the arm once more
  // for them all, to see whether the picture's edge cuts it.
  assert.equal(both.canvases, wave.canvases + point.canvases - 3)
  // Hung each its own way, each has pictures of its own.
  const alone = [uploaded(['wave'], true), uploaded(['point'], true)]
  const unlike = uploaded(['wave', 'point'], true)
  assert.deepEqual(unlike.pictures, alone.flatMap(({ pictures }) => pictures).sort())
  assert.equal(unlike.canvases, alone[0].canvases + alone[1].canvases)
})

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

test('two modelled arms standing still send no buffer data, and one moving sends just what it sends alone', () => {
  /** Frames of a figure whose left arm is raised after a while: what each sent, and how many arms each drew. */
  const run = (modelled?: Modelled) => {
    const { presenter, warned, outfit, frame, held, done } = setUp()
    try {
      presenter.adopt(outfit(modelled).binding)
      const frames: Array<{ sent: number, drawn: number }> = []
      for (let i = 0; i < 90; i++) {
        if (i === 50) presenter.request('L', 'wave')
        frames.push(frame(i / 30))
      }
      assert.deepEqual(warned, [])
      presenter.dispose()
      assert.deepEqual(held(), {})
      return frames
    }
    finally {
      done()
    }
  }
  const both = run()
  // Both arms are drawn every frame, hanging: once each has been sent (and settled: the two frames after the first
  // send one buffer more each), a frame sends nothing at all.
  assert.ok(both.every(f => f.drawn === 2))
  assert.ok(both[0].sent > 0)
  assert.deepEqual(both.slice(3, 50).map(f => f.sent), Array.from({ length: 47 }, () => 0))
  // The left arm rising, the right still hanging: every frame sends exactly what the left arm sends with no right
  // arm there, none of it the right arm's.
  const alone = run({ R: [] })
  assert.ok(alone.every(f => f.drawn === 1))
  assert.deepEqual(both.slice(50).map(f => f.sent), alone.slice(50).map(f => f.sent))
  assert.ok(both.slice(50).filter(f => f.sent > 0).length > 20)
})

test('a gesture that holds its hand off its drawing brings it there, a bust\'s whole drawn hand with it, and says so', () => {
  const run = (kept?: Anime25DArmVariant['held']) => {
    const { ledger, gl, presenter, outfit, frame, done } = setUp()
    ledger.floats = []
    const rows: string[] = []
    Object.assign(gl, { uniform3fv: (at: { name: string }) => rows.push(at.name) })
    try {
      presenter.adopt(outfit({ L: ['wave'], R: [] }, (layers) => {
        const variant = layers.find(layer => layer.source.name === 'arm-variant-wave-L')!.source.armVariant!
        if (kept) variant.held = kept
      }).binding)
      presenter.request('L', 'wave')
      for (let i = 0; i < 120; i++) frame(i / 30)
      rows.length = 0
      frame(4)
      const { bound, frame: { pose, hanging } } = presenter.drawnArms()[0].now!
      // (Set only as they change: the last each was set to is what the last frame drew with: the hand's
      // `uExact`, then the wrist's, 0. The whole hand's pass places it by `uRow0`, a new place each frame of the wave.)
      const flat = ledger.floats!.findLast(([name]) => name === 'uFlatHand')?.[1]
      return { wrist: pose.w, hanging, flat, whole: rows.includes('uRow0'), exact: ledger.floats!.filter(([name]) => name === 'uExact').slice(-2), aim: presenter.aimOf('L', 'wave')!, shape: bound.shape }
    }
    finally {
      done()
    }
  }
  const drawn = run()
  const off = run({ out: 0.2, up: 0.1, forward: 0.1 })
  const length = drawn.shape.upper + drawn.shape.fore
  // (Out is to the left for her left arm, up is up the canvas; the wave goes on about it, the same in both.)
  assert.ok(Math.abs((drawn.wrist[0] - off.wrist[0]) / length - 0.2) < 0.03, `${drawn.wrist} ${off.wrist}`)
  assert.ok(Math.abs((drawn.wrist[1] - off.wrist[1]) / length - 0.1) < 0.03, `${drawn.wrist} ${off.wrist}`)
  for (const [key, by] of [['out', 0.2], ['up', 0.1], ['forward', 0.1]] as const) assert.ok(Math.abs(off.aim[key]! - drawn.aim[key]! - by) < 1e-6, key)
  for (const one of [drawn, off]) {
    assert.ok(one.whole && one.exact.some(([, exact]) => exact > 0.99), JSON.stringify(one.exact))
    assert.deepEqual([one.hanging, one.flat], [0, 1])
  }
})

test('asked for a loop, a waved hand on either side comes round whole in it, and not without one', () => {
  const apart = (loop?: number) => {
    const { presenter, outfit, done } = setUp()
    try {
      presenter.adopt(outfit({ L: ['wave'], R: ['wave'] }).binding)
      for (const side of ['L', 'R'] as const) presenter.request(side, 'wave')
      const seen: Array<ReadonlyArray<readonly number[]>> = []
      for (let i = 0; i <= 60 * 9.4; i++) {
        presenter.applyOpacity(i / 60, loop)
        presenter.applyLift(i / 60)
        if (i === 60 * 6 || i === Math.round(60 * 9.4)) seen.push(presenter.drawnArms().map(arm => [...arm.now!.frame.pose.w]))
      }
      return seen[0]!.map((wrist, side) => Math.hypot(...wrist.map((v, k) => v - seen[1]![side]![k]!)))
    }
    finally {
      done()
    }
  }
  const [looped, own] = [apart(3.4), apart()]
  assert.equal(looped.length, 2)
  assert.ok(looped.every(off => off < 1e-3), `${looped} px off after a loop`)
  assert.ok(own.every(off => off > 0.1), `${own} px off without one`)
})

test('a bust\'s gesture layer is gone from under an arm put off its drawing, and whole under one left to its gestures', () => {
  const { presenter, outfit, frame, done } = setUp()
  try {
    presenter.adopt(outfit({ L: ['wave', 'point'], R: [] }).binding)
    const drawn = () => Math.max(...presenter.modelledArms()[0].arm.gestures.map(({ layer }) => layer.frameOpacity))
    let t = 0
    const seen = (frames: number) => Array.from({ length: frames }, () => {
      frame(t += 1 / 60)
      return drawn()
    })
    presenter.request('L', 'wave')
    assert.ok(seen(120).every(it => it === 1))
    presenter.request('L', 'point')
    assert.ok(seen(120).every(it => it === 1), 'between two gestures')
    presenter.request('L', 'wave')
    seen(120)
    const at = presenter.aimOf('L', 'wave')!
    presenter.aim('L', { ...at, up: at.up + 0.25 })
    const out = seen(90)
    assert.equal(out.at(-1), 0)
    presenter.aim('L', null)
    const back = seen(180)
    assert.equal(back.at(-1), 1)
    // Never at once, either way.
    for (const run of [out, [0, ...back]]) assert.ok(run.every((it, i) => i === 0 || Math.abs(it - run[i - 1]) < 0.2), `${run}`)
  }
  finally {
    done()
  }
})

test('what a bust\'s gestures keep of the hanging sleeve goes with the arm, shown or not, and a pose of her says so from the first', () => {
  const { presenter, outfit, frame, done } = setUp()
  try {
    const { layers, binding } = outfit({ L: ['wave', 'point'], R: [] })
    presenter.adopt(binding)
    const pictures = () => presenter.modelledArms()[0].arm.gestures.map(({ layer }) => layer)
    const figure = { layers, collarClip: null, mouth: null, armVariants: presenter } as unknown as PoseFigure
    // Before any was drawn: their vertices are said, and an older pose, which has none of them, is hers too.
    const drawn = { renderFrame: { viewWidth: 1, viewHeight: 1, bodyPivotX: 0, bodyPivotY: 0, bodyRotationCosine: 1, bodyRotationSine: 0, bodyBendHeight: 0, time: 0, eyeCry: 0 }, layers, arms: [], sticker: null }
    const taken = capturePose(figure, drawn as unknown as Parameters<typeof capturePose>[1], { key: 'hers', time: 0, driver: IDENTITY_DRIVER, mouth: null })
    const at = pictures().map(layer => layers.indexOf(layer))
    for (const i of at) assert.deepEqual(taken.layers[i]!.vertices, layers[i]!.rest)
    let t = 0
    const run = (frames: number) => {
      for (let i = 0; i < frames; i++) frame(t += 1 / 60)
    }
    run(60)
    for (const layer of pictures()) assert.ok(layer.deformed.every((it, i) => Math.abs(it - layer.rest[i]) < 1e-3), 'the arm hanging as it was drawn')
    // The pictures carried aside, the arm not: down the sleeve they stay with the arm, at the shoulder they go.
    for (const layer of pictures()) Object.assign(layer, { geometryDirty: false }).layerTransform[6] = 6
    run(1)
    assert.ok(pictures().every(layer => layer.geometryDirty), 'sent again where they moved')
    assert.ok(pictures().some(layer => layer.frameOpacity === 0) && pictures().some(layer => layer.frameOpacity > 0))
    for (const layer of pictures()) {
      const by = Array.from({ length: layer.rest.length / 2 }, (_, i) => layer.deformed[i * 2] - layer.rest[i * 2])
      assert.ok(Math.abs(Math.min(...by) + 6) < 0.05 && Math.max(...by) < 1e-3, `${layer.source.name} ${Math.min(...by)} ${Math.max(...by)}`)
    }
    for (const layer of pictures()) layer.layerTransform[6] = 0
    run(1)
    for (const layer of pictures()) assert.ok(layer.deformed.every((it, i) => Math.abs(it - layer.rest[i]) < 1e-3), `${layer.source.name} back with the arm`)
    // Raised, they lie as drawn, wherever they are carried.
    presenter.request('L', 'wave')
    for (const layer of pictures()) layer.layerTransform[6] = 6
    run(120)
    for (const layer of pictures()) assert.ok(layer.deformed.every((it, i) => Math.abs(it - layer.rest[i]) < 1e-3))
    // A pose from before, with none of their vertices, and one of now both fit; another layer's without its own does not.
    const own = { ...taken, arms: capturePose(figure, drawn as unknown as Parameters<typeof capturePose>[1], { key: 'hers', time: 0, driver: IDENTITY_DRIVER, mouth: null }).arms }
    const without = (these: readonly number[]) => ({ ...own, layers: own.layers.map((it, i) => these.includes(i) ? { ...it, vertices: null } : it) })
    assert.equal(poseFits(figure, 'hers', own), true)
    assert.equal(poseFits(figure, 'hers', without(at)), true)
    const moving = layers.findIndex((layer, i) => !at.includes(i) && own.layers[i]!.vertices !== null)
    if (moving >= 0) assert.equal(poseFits(figure, 'hers', without([moving])), false)
  }
  finally {
    done()
  }
})

test('a bust\'s gesture layer held off where it was drawn goes as its arm rises and is back as it hangs; a standing figure\'s stays', () => {
  const { presenter, outfit, frame, done } = setUp()
  try {
    const { binding } = outfit({ L: ['wave', 'point'], R: ['chin'] }, (layers) => {
      for (const { source: { armVariant } } of layers) { if (armVariant) armVariant.held = { out: 0.05, up: 0.25 }
}
    })
    presenter.adopt(binding)
    const [bust, figure] = presenter.modelledArms().map(({ arm }) => () => Math.max(...arm.gestures.map(({ layer }) => layer.frameOpacity)))
    let t = 0
    const run = (frames: number, each?: () => void) => {
      for (let i = 0; i < frames; i++) {
        frame(t += 1 / 60)
        each?.()
      }
    }
    presenter.request('L', 'wave')
    presenter.request('R', 'chin')
    run(150)
    assert.deepEqual([bust(), figure()], [0, 1])
    presenter.request('L', 'point')
    run(150)
    assert.equal(bust(), 0, 'held in the other gesture too')
    assert.equal((Reflect.get(presenter.modelledArms()[0].arm, 'shown') as { gesture: string }).gesture, 'point')
    presenter.request('L', null)
    presenter.request('R', null)
    run(200)
    presenter.request('L', 'wave')
    run(1)
    assert.equal(bust(), 1, 'whole again before it goes up once more')
  }
  finally {
    done()
  }
})

test('a standing figure\'s fingers are not cut to its drawn hand, its hanging hand found or not', () => {
  for (const found of [true, false]) {
    const { ledger, presenter, outfit, frame, done } = setUp()
    ledger.floats = []
    try {
      presenter.adopt(outfit({ L: [], R: ['wave'] }, (layers) => {
        const variant = layers.find(layer => layer.source.name === 'arm-variant-wave-R')!.source.armVariant!
        if (!found) variant.model = { ...variant.model!, restHand: undefined }
      }).binding)
      presenter.request('R', 'wave')
      for (let i = 0; i < 120; i++) frame(i / 30)
      const flat = ledger.floats.filter(([name]) => name === 'uFlatHand')
      assert.ok(flat.length > 0 && flat.every(([, value]) => value === 0), `${found}: ${JSON.stringify(flat)}`)
    }
    finally {
      done()
    }
  }
})

// With the arms shown drawn (their own meshes live), as an outfit is swapped in a running figure.
for (const [whose, side, modelled] of [['a bust\'s arm', 'L', { L: ['wave'], R: [] }], ['a standing figure\'s arm of two gestures', 'R', { L: [] }]] as const) {
  test(`stopped at any step of taking in the next outfit, ${whose} drawn before it leaves none of its meshes`, () => {
    const { ledger, presenter, outfit, live, held, modelledSides, draw, done } = setUp()
    try {
      const first = outfit(modelled)
      runSteps(presenter.readySteps(first.binding))
      const taking = presenter.adoptSteps(first.binding)
      let total = 0
      while (!taking.next().done) total++
      draw()
      const meshes = live('Buffer') - VIEW_ONCE_BAKED.Buffer
      assert.ok(meshes > 0 && live('VertexArray') > VIEW_ONCE_BAKED.VertexArray)
      for (let at = 1; at <= total; at++) {
        const where = `stopped at step ${at} of ${total}`
        const { binding } = outfit(modelled)
        runSteps(presenter.readySteps(binding))
        const stopped = presenter.adoptSteps(binding)
        for (let i = 0; i < at; i++) assert.equal(stopped.next().done, false, where)
        assert.throws(() => stopped.throw(abortError()), aborted, where)
        // The arm shown was let go as the next began to be made: its meshes with it, the view's target kept.
        assert.deepEqual(held(), { ...VIEW_ONCE_BAKED, ...VIEW_TARGET }, where)
        assert.deepEqual(modelledSides(), [], where)
        assertOnlyTexturesTwice(ledger.twice, where)
        // The next taken in whole and drawn, for the next stop: it holds as many meshes as the first, no more.
        presenter.adopt(outfit(modelled).binding)
        assert.deepEqual(modelledSides(), [side], where)
        draw()
        assert.equal(live('Buffer') - VIEW_ONCE_BAKED.Buffer, meshes, where)
      }
      presenter.dispose()
      assert.deepEqual(held(), {})
      for (const kind of Object.keys(ledger.made)) assert.equal(live(kind), 0, kind)
    }
    finally {
      done()
    }
  })
}

test('outfits swapped three times with every gesture of both arms drawn hold no more meshes than the first, and none once let go', () => {
  const { ledger, presenter, warned, outfit, live, held, frame, done } = setUp()
  try {
    /** Every gesture raised in turn on both sides, long enough for each to be the arm drawn. */
    const play = () => {
      let time = 0
      for (const which of [0, 1, 0]) {
        for (const { side, arm } of presenter.modelledArms()) presenter.request(side, arm.gestures[which].gesture)
        for (let i = 0; i < 80; i++) frame(time += 1 / 30)
      }
    }
    presenter.adopt(outfit().binding)
    const made = held()
    play()
    const first = held()
    // (More than one gesture's meshes on a side: each gesture's arm has its own.)
    assert.ok(first.Buffer > made.Buffer + 40, `${first.Buffer} buffers`)
    for (let swap = 1; swap <= 3; swap++) {
      const where = `swap ${swap}`
      runSteps(presenter.adoptSteps(outfit().binding))
      // The arms let go took every mesh of theirs: what is held is what was before any arm was drawn, and the target.
      assert.deepEqual(held(), { ...made, Framebuffer: VIEW_TARGET.Framebuffer, Renderbuffer: VIEW_TARGET.Renderbuffer, Texture: made.Texture + VIEW_TARGET.Texture }, where)
      play()
      assert.deepEqual(held(), first, where)
      assertOnlyTexturesTwice(ledger.twice, where)
    }
    assert.deepEqual(warned, [])
    presenter.dispose()
    assert.deepEqual(held(), {})
    for (const kind of Object.keys(ledger.made)) assert.equal(live(kind), 0, kind)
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

test('an arm made again from other pixels takes the place of the one shown, posed as it is, with nothing left of either', () => {
  const { ledger, gl, presenter, outfit, live, draw, done } = setUp()
  try {
    const { layers, binding } = outfit()
    presenter.adopt(binding)
    draw()
    const { atlas } = modelledFigure()
    const [left, right] = presenter.modelledArms()
    const bounds = left.arm.gestures.map(g => g.bound)
    const before = { textures: live('Texture'), left: new Set(left.arm.gestures.flatMap(g => boundTextures(g.bound).map(([, texture]) => texture))), right: right.arm.gestures.map(g => boundTextures(g.bound)) }
    const pose = JSON.stringify(left.arm.frame()?.frame.pose)
    const followed = layers.map(layer => [layer.followedByArms, layer.followers])
    // A pose shown meanwhile, drawn from the pictures there are now.
    const figure = { layers, collarClip: null, mouth: null, armVariants: presenter }
    const posed = poseFrame(figure, capturePose(figure, { layers, collarClip: null, renderFrame: {} as never, sticker: null, arms: presenter.drawnArms() }, { key: '', time: 0, driver: IDENTITY_DRIVER, mouth: null }))
    const posedWith = () => [...posed.arms.flatMap(({ now }) => boundTextures(now!.bound).map(([, texture]) => texture)), ...posed.layers.flatMap(layer => layer.ownTexture ? [layer.ownTexture.texture as Made] : [])]
    const again = () => presenter.repaintSteps('L', layers, FIGURE_CANVAS.height, { gl, atlas, canvasWidth: FIGURE_CANVAS.width }, { read: source => readLayerPixels(atlas, source), from: atlas })

    // Stopped at any step, the arm shown is as it was.
    let steps = 0
    for (const counted = again(); !counted.next().done;) steps++
    assert.ok(posedWith().some(texture => texture.deleted))
    posed.retake()
    assert.ok(posedWith().length > 10 && posedWith().every(texture => !texture.deleted), 'the pose draws from the new pictures')
    assertOnlyShownTextures(presenter, live('Texture'), 'made again', VIEW_TARGET.Texture)
    assert.equal(live('Texture'), before.textures)
    assert.ok(steps > 20, `${steps} steps`)
    const shown = texturesShown(presenter)
    for (let stop = 1; stop <= steps; stop += 3) {
      const making = again()
      for (let i = 0; i < stop; i++) {
        making.next()
        assert.deepEqual(texturesShown(presenter), shown, `step ${i}: what is drawn between steps`)
      }
      assert.throws(() => making.throw(abortError()), aborted)
      assertOnlyShownTextures(presenter, live('Texture'), `stopped at ${stop}`, VIEW_TARGET.Texture)
      assert.deepEqual(texturesShown(presenter), shown)
      assert.deepEqual(layers.map(layer => [layer.followedByArms, layer.followers]), followed)
    }

    // The same arm, its gestures and its pose; every texture of its own another; the other side's untouched.
    const now = presenter.modelledArms()
    assert.equal(now[0].arm, left.arm)
    assert.deepEqual(left.arm.gestures.map(g => g.bound), bounds)
    left.arm.gestures.forEach((g, i) => assert.equal(g.bound, bounds[i]))
    assert.equal(JSON.stringify(left.arm.frame()?.frame.pose), pose)
    for (const g of left.arm.gestures) {
      for (const [name, texture] of boundTextures(g.bound)) assert.ok(!before.left.has(texture), `${g.gesture}: ${name} is the one before`)
    }
    assert.deepEqual(right.arm.gestures.map(g => boundTextures(g.bound)), before.right)
    draw()
    assertOnlyTexturesTwice(ledger.twice, 'made again')
    presenter.dispose()
    assert.deepEqual(Object.values(ledger.live).filter(count => count !== 0), [])
  } finally {
    done()
  }
})

test('a colour previewed on a sleeve is laid on the atlas where its drawn arm is ever shown, over what binding laid there, and taken off again', async () => {
  for (const oneLook of [true, false]) {
    const { gl, presenter, outfit, done } = setUp()
    const laid: Array<{ x: number, y: number, pixels: Uint8Array }> = []
    const lay = (...[, , x, y, , , , , pixels]: unknown[]) => laid.push({ x, y, pixels } as never)
    const marks = new EditMarks(presenter, () => {})
    try {
      // (Without the hand its portrait hangs, a standing figure's gesture has no one look with the others.)
      const { layers, binding } = outfit({ L: [], R: ['wave', 'chin'] }, (layers) => {
        const variant = layers.find(layer => layer.source.name === 'arm-variant-chin-R')!.source.armVariant!
        if (!oneLook) variant.model = { ...variant.model!, restHand: undefined }
      })
      presenter.adopt(binding)
      const { atlas } = modelledFigure()
      const sources = paintSources(layers)
      const { source } = layers.find(layer => layer.source.name === 'handwear-R')!
      const [x, y, width, height] = layerCropRect(atlas, source)
      // A charm was cut out of the sleeve as it was bound: its first drawn pixel is bare.
      const pixels = readLayerPixels(atlas, source)!.pixels.slice()
      const bare = pixels.findIndex((value, i) => i % 4 === 3 && value === 255) - 3
      pixels.fill(0, bare, bare + 4)
      const patch = { x, y, width, height, pixels }
      const patches = armPatches(atlas, sources, [patch, { ...patch, x: x + 1 }])
      assert.deepEqual(patches, [patch])
      const mask = { width: FIGURE_CANVAS.width, height: FIGURE_CANVAS.height, pixels: new Uint8ClampedArray(FIGURE_CANVAS.width * FIGURE_CANVAS.height * 4).fill(255) }
      const on = { gl, layers, sources, patches, atlas, texture: {} as WebGLTexture, canvasHeight: FIGURE_CANVAS.height, arm: { gl, atlas, canvasWidth: FIGURE_CANVAS.width } }
      const colour = { layers: [], hue: 120, saturation: 0, lightness: 0, piece: 'topwear', marks: ['handwear-L', 'handwear-R'].map(layer => ({ layer, mask, x: 0, y: 0 })) }
      // One that could not be laid is not taken for laid: given again, it is.
      Object.assign(gl, { texSubImage2D: () => { throw new Error('not laid') } })
      assert.throws(() => marks.show(on, [colour]), /not laid/)
      Object.assign(gl, { texSubImage2D: lay })
      marks.show(on, [colour])
      const right = laid.filter(it => it.x === x && it.y === y)
      // The left arm is flat, its sleeve drawn from the atlas; a modelled one of one look never is.
      assert.deepEqual([laid.length, right.length], oneLook ? [1, 0] : [2, 1])
      if (!oneLook) {
        assert.deepEqual([...right[0].pixels.subarray(bare, bare + 4)], [0, 0, 0, 0])
        assert.notDeepEqual([...right[0].pixels], [...pixels])
      }
      laid.length = 0
      marks.show(on, [])
      if (!oneLook) assert.deepEqual([...laid.find(it => it.x === x && it.y === y)!.pixels], [...pixels])
      assert.equal(laid.length, oneLook ? 1 : 2)
    }
    finally {
      await marks.stop()
      done()
    }
  }
})

test('a point of what an arm wears goes by the lean she is drawn with, and by the modelled arm only while that is drawn', () => {
  const lean = { bodyPivotX: 100, bodyPivotY: 400, bodyRotationCosine: Math.cos(0.05), bodyRotationSine: Math.sin(0.05), bodyBendHeight: 300 }
  for (const handsBack of [false, true]) {
    const { presenter, outfit, done } = setUp()
    try {
      const { layers, binding } = outfit({ L: [], R: ['wave'] }, (all) => {
        const variant = all.find(layer => layer.source.name === 'arm-variant-wave-R')!.source.armVariant!
        if (handsBack) variant.model = { ...variant.model!, restHand: undefined }
      })
      presenter.adopt(binding)
      const { source } = layers.find(layer => layer.source.name === 'handwear-R')!
      const at = [source.x + source.w / 2, source.y + source.h * 0.7] as const
      const step = (from: number, frames: number, body?: typeof lean) => {
        for (let i = 0; i < frames; i++) {
          presenter.applyOpacity(from + i / 30)
          presenter.applyLift(from + i / 30, undefined, body as never)
        }
      }
      assert.equal(presenter.wornPoint('R', 'now', ...at), null, 'before its first frame')
      step(0, 3)
      assert.equal(presenter.wornPoint('R', 'now', ...at) === null, handsBack)
      presenter.request('R', 'wave')
      step(0.1, 90)
      const upright = presenter.wornPoint('R', 'now', ...at)!
      step(3.1, 1, lean)
      const leaning = presenter.wornPoint('R', 'now', ...at)!
      step(3.1, 1)
      const [x, y] = arm3DOnBody([upright.x, upright.y, 0], lean as never)
      assert.ok(Math.hypot(x - upright.x, y - upright.y) > 3)
      // (The wave goes on by next to nothing in the one step's time.)
      assert.ok(Math.hypot(leaning.x - x, leaning.y - y) < 1.5, `${leaning.x},${leaning.y} for ${x},${y}`)
      step(3.1, 1, lean)
      const back = presenter.wornPoint('R', 'hanging', leaning.x, leaning.y, leaning.bone)!
      assert.ok(Math.hypot(back.x - at[0], back.y - at[1]) < 2, `${back.x},${back.y}`)
      presenter.request('R', null)
      step(3.2, 200)
      assert.equal(presenter.wornPoint('R', 'now', ...at) === null, handsBack)
    }
    finally {
      done()
    }
  }
})

test('an arm\'s bones are told as drawn, and where an aim would have them before it is asked of the arm', () => {
  // Her chest turned and leaning, as a standing figure's carries her arm; the lean every arm gets after.
  const sway = {
    ...Object.fromEntries(['armAngle', 'armDrape', 'forearm', 'hand'].flatMap(name => [[`${name}L`, 0.05], [`${name}R`, -0.04]])),
    figure: { pose: { chest: { a: Math.cos(0.12), b: Math.sin(0.12) } }, pitch: { active: true, hung: { scale: 1.03 } } },
  }
  const lean = { bodyPivotX: 100, bodyPivotY: 400, bodyRotationCosine: Math.cos(0.05), bodyRotationSine: Math.sin(0.05), bodyBendHeight: 300 }
  type Bones = NonNullable<ReturnType<Anime25DArmVariants['bones']>>
  const far = (a: readonly number[], b: readonly number[]) => Math.hypot(a[0] - b[0], a[1] - b[1])
  const apart = (a: Bones, b: Bones) => Math.max(far(a.shoulder, b.shoulder), far(a.elbow, b.elbow), far(a.wrist, b.wrist), ...a.hand.map((q, i) => far(q, b.hand[i])))
  // `ask`: every frame, for several aims. The arms go through the same either way.
  const play = (ask: boolean, body = true) => {
    const swayed = body ? sway : { ...sway, figure: undefined }
    const { presenter, outfit, done } = setUp()
    try {
      const { layers, binding } = outfit(undefined, (all) => {
        // Each side's second gesture has its shoulder found elsewhere.
        for (const name of ['arm-variant-point-L', 'arm-variant-chin-R']) {
          const variant = all.find(layer => layer.source.name === name)!.source.armVariant!
          const { rest } = variant.model!
          variant.model = { ...variant.model!, rest: { ...rest, shoulder: rest.shoulder.map((v, i) => v + [6, -3, 0][i]) as typeof rest.shoulder } }
        }
      })
      presenter.adopt(binding)
      const told: Bones[] = []
      let time = 0
      const step = (frames: number, aims: Partial<Record<'L' | 'R', Anime25DArmAim>> = {}) => {
        for (let i = 0; i < frames; i++, time += 1 / 30) {
          presenter.applyOpacity(time)
          // (Her layers moved, her shoulders with them.)
          for (const { deformed, rest } of layers) deformed.set(rest.map((v, k) => v + (k % 2 ? -4 : 7)))
          presenter.applyLift(time, swayed as never, lean as never)
          for (const side of ['L', 'R'] as const) {
            for (const hand of ask ? ['wave', 'point', 'chin'] : []) {
              presenter.bones(side, { out: -0.4, up: 0.6 - i / 20, forward: 0.2, swivel: 2, hand })
            }
            told.push(presenter.bones(side)!)
            const aim = aims[side]
            if (aim && i === frames - 1) assert.ok(apart(told.at(-1)!, presenter.bones(side, aim)!) < 1e-6, `${side} ${aim.hand}: ${apart(told.at(-1)!, presenter.bones(side, aim)!)}`)
          }
        }
      }
      const start = presenter.aimOf('L', 'wave')!
      assert.equal(presenter.bones('L', start), null, 'before the first frame')
      step(3)
      assert.equal(presenter.bones('L', { ...start, up: Number.NaN }), null)
      for (const [left, right] of [['wave', 'wave'], ['point', 'chin']]) {
        const aims = { L: { ...presenter.aimOf('L', left)!, out: 0.5, up: -0.2, swivel: 0.3 }, R: { ...presenter.aimOf('R', right)!, out: 0.1, up: 0.1 } }
        const before = { L: presenter.bones('L', aims.L)!, R: presenter.bones('R', aims.R)! }
        assert.deepEqual([before.L.gesture, before.R.gesture, before.L.hand.length], [left, right, 21])
        presenter.aim('L', aims.L)
        presenter.aim('R', aims.R)
        step(150, aims)
        // As told before it was asked for, her body the same since.
        assert.ok(apart(presenter.bones('L')!, before.L) < 1e-6 && apart(presenter.bones('R')!, before.R) < 1e-6)
        assert.deepEqual([presenter.bones('L')!.gesture, presenter.bones('R')!.gesture], [left, right])
      }
      // Its hand gone round past a half turn, then sent on toward the viewer: the way round it has come counts.
      const round = (turn: number) => ({ out: 0.6 * Math.sin(turn), up: 0.6 * Math.cos(turn), forward: 0, swivel: 0, hand: 'wave' })
      for (let turn = 0; turn < 9; turn += 0.1) {
        presenter.aim('L', round(turn))
        step(2)
      }
      for (const out of [0.1, 0.2, 0.3]) {
        const toward = { ...round(0), out, up: 0, forward: 0.9 }
        presenter.aim('L', toward)
        step(120, { L: toward })
      }
      presenter.aim('L', null)
      presenter.aim('R', null)
      step(60)
      // Let go of and aimed anew, it has come round no way.
      const anew = { ...round(0), out: 0.2, up: 0, forward: 0.9 }
      const before = presenter.bones('L', anew)!
      presenter.aim('L', anew)
      step(150)
      assert.ok(apart(presenter.bones('L')!, before) < 1e-6)
      presenter.aim('L', null)
      // Down from its wave, a standing figure's arm wears the hand it hangs in.
      for (const gesture of ['wave', null]) {
        presenter.request('R', gesture)
        step(150)
      }
      assert.equal(presenter.bones('R')!.gesture, 'chin')
      return told
    }
    finally {
      done()
    }
  }
  for (const body of [true, false]) assert.deepEqual(play(true, body), play(false, body), 'asking leaves the arm as it was')
})

test('a hand drawn on her face goes with it wherever it is put, as far as it is still where it was drawn on it', () => {
  type V = readonly [number, number, number]
  const measured = setUp()
  let tip!: V
  let shoulders: V[] = []
  try {
    measured.presenter.adopt(measured.outfit().binding)
    const { gestures } = measured.presenter.modelledArms().find(({ side }) => side === 'R')!.arm
    tip = gestures.find(g => g.gesture === 'chin')!.bound.shape.hand[8]
    shoulders = gestures.map(g => g.bound.shape.rest.s)
  }
  finally {
    measured.done()
  }
  interface Off { out: number, up: number, forward?: number, swivel?: number }
  /**
   * How much her right hand goes with her face gone by (12, -7), each frame through `scenes`: what is asked of her arm, and
   * for how many frames. `held`: where her package holds the hand off its drawing. A bust's arms are as a standing figure's
   * but for the hand they hang in.
   */
  const shares = (scenes: ReadonlyArray<{ gesture?: string | null, aim?: Off & { hand?: string } | null, frames: number }>, { held, bust }: { held?: Off, bust?: boolean } = {}) => {
    const wrists = [false, true].map((gone) => {
      const { presenter, outfit, done } = setUp()
      try {
        let face!: Anime25DGpuLayer
        const { binding } = outfit(undefined, (layers) => {
          // Her face where the hand is drawn on it, and her body where the arm hangs, which stays.
          const pinned = (role: string, at: readonly V[]) => {
            const rest = Float32Array.from(at.flatMap(([x, y]) => [x, y]))
            return { ...layers[0], source: { ...layers[0].source, name: role, role, side: undefined }, rest, deformed: rest.slice(), layerTransform: Float32Array.from([1, 0, 0, 0, 1, 0, 0, 0, 1]), follows: false } as unknown as Anime25DGpuLayer
          }
          for (const { source } of layers) {
            if (bust && source.armVariant?.model) source.armVariant.model = { ...source.armVariant.model, restFore: undefined, restHand: undefined }
          }
          face = pinned('face', [tip])
          ;(layers as Anime25DGpuLayer[]).push(face, pinned('body', shoulders))
          if (held) layers.find(layer => layer.source.name === 'arm-variant-chin-R')!.source.armVariant!.held = { ...held, forward: 0, swivel: 0 } as never
        })
        presenter.adopt(binding)
        if (gone) face.deformed.set(face.rest.map((v, i) => v + (i % 2 ? -7 : 12)))
        const chin = presenter.aimOf('R', 'chin')!
        const at: number[] = []
        let time = 0
        for (const { gesture, aim, frames } of scenes) {
          const to = aim && { ...chin, ...aim, out: chin.out + aim.out, up: chin.up + aim.up, forward: chin.forward + (aim.forward ?? 0), swivel: (chin.swivel ?? 0) + (aim.swivel ?? 0) }
          if (gesture !== undefined) presenter.request('R', gesture)
          if (to !== undefined) presenter.aim('R', to)
          for (let i = 0; i < frames; i += 1, time += 1 / 30) {
            presenter.applyOpacity(time)
            presenter.applyLift(time)
            at.push(presenter.bones('R')?.wrist[0] ?? Number.NaN)
          }
          if (to && frames > 90) assert.ok(Math.abs(presenter.bones('R', to)!.wrist[0] - at.at(-1)!) < 1e-6, 'and is told so before')
        }
        return at
      }
      finally {
        done()
      }
    })
    return wrists[1].map((x, i) => (x - wrists[0][i]) / 12)
  }
  const near = { out: 0.02, up: 0.01 }
  const off = { out: 0.5, up: -0.5 }
  const rested = 150
  for (const bust of [false, true]) {
    const last = (at: number[]) => at.at(-1)!
    const close = (share: number, to: number, what: string) => assert.ok(Math.abs(share - to) < 0.02, `${what}${bust ? ', a bust' : ''}: ${share}`)
    const up = { gesture: 'chin', frames: rested }
    close(last(shares([up], { bust })), 1, 'as drawn')
    close(last(shares([up, { aim: near, frames: rested }], { bust })), 1, 'moved a little')
    close(last(shares([up, { aim: off, frames: rested }], { bust })), 0, 'moved away')
    close(last(shares([up], { bust, held: near })), 1, 'kept a little off')
    close(last(shares([up, { aim: { out: 0, up: 0, forward: 0.4 }, frames: rested }], { bust })), 0, 'moved off toward the viewer')
    // Half way off the face, its elbow swung round about it: the hand, where it was, goes with the face as it did.
    const half = { out: 0.08, up: 0.08 }
    const swung = [0, 0.8, -0.8].map(swivel => last(shares([up, { aim: { ...half, swivel }, frames: rested }], { bust })))
    assert.ok(swung[0] > 0.02 && swung[0] < 0.98 && swung.every(share => Math.abs(share - swung[0]) < 1e-3), `its elbow swung: ${swung}`)
    // Kept off as far as a package may, half way off the face: as much with it all the while, whatever its arm does there.
    const kept = shares([up], { bust, held: { out: 0.08, up: 0.08 } }).slice(-60)
    assert.ok(kept[0] > 0.02 && kept[0] < 0.98 && Math.max(...kept) - Math.min(...kept) < 1e-3, `kept half off: ${Math.min(...kept)} to ${Math.max(...kept)}`)
    // From there to a gesture or a hand that is not on the face, away and back, let go: it leaves the face with the arm.
    for (const [what, ...then] of [
      ['another gesture', { gesture: 'wave', frames: 40 }],
      ['moved, then another gesture', { aim: near, frames: 60 }, { gesture: 'wave', aim: null, frames: 40 }],
      ['moved, then another hand', { aim: near, frames: 60 }, { aim: { ...near, hand: 'wave' }, frames: 40 }],
      ['moved away and back', { aim: off, frames: 60 }, { aim: null, frames: 40 }],
      ['moved, then let go', { aim: near, frames: 60 }, { gesture: null, aim: null, frames: 10 }],
    ] as Array<[string, ...Parameters<typeof shares>[0]]>) {
      const at = shares([up, ...then], { bust }).slice(rested - 1)
      const most = Math.max(...at.slice(1).map((share, i) => Math.abs(share - at[i])))
      assert.ok(most < 0.4, `${what}${bust ? ', a bust' : ''}: ${most} in a frame`)
    }
  }
})

test('an arm handed back to its drawing has no bones drawn, and is told where an aim would have them all the same', () => {
  const { presenter, outfit, done } = setUp()
  try {
    const { binding } = outfit(undefined, (layers) => {
      const variant = layers.find(layer => layer.source.name === 'arm-variant-chin-R')!.source.armVariant!
      variant.model = { ...variant.model!, restHand: undefined }
    })
    presenter.adopt(binding)
    presenter.applyOpacity(0)
    presenter.applyLift(0)
    assert.equal(presenter.bones('R'), null)
    assert.equal(presenter.bones('R', presenter.aimOf('R', 'wave')!)!.gesture, 'wave')
  }
  finally {
    done()
  }
})

test('a band on the forearm goes up with the modelled arm and comes back to where it was, drawn over the arm; on a flat one it goes as the drawn arm does', () => {
  for (const modelled of [true, false]) {
    const { presenter, outfit, done } = setUp()
    try {
      const { layers, binding } = outfit(modelled ? undefined : { L: [], R: [] })
      const { source, rest } = layers.find(layer => layer.source.name === 'handwear-R')!
      const box = { x: source.x + source.w / 2 - 8, y: source.y + source.h * 0.7, w: 16, h: 10 }
      const corners = Float32Array.from([box.x, box.y, box.x + box.w, box.y, box.x + box.w, box.y + box.h, box.x, box.y + box.h])
      assert.equal(rest.length, corners.length)
      const band = { ...layers[0], source: { ...layers[0].source, ...box, name: 'objects:band', role: 'objects', mount: 'handwear@r' }, rest: corners, deformed: corners.slice(), layerTransform: Float32Array.from([1, 0, 0, 0, 1, 0, 0, 0, 1]), frameOpacity: 1, follows: false } as Anime25DGpuLayer
      presenter.adopt(binding)
      presenter.carry(carriedPieces([...layers, band]))
      const redrawn: unknown[] = []
      const step = (from: number, frames: number) => {
        for (let i = 0; i < frames; i++) {
          band.frameOpacity = 1
          redrawn.length = 0
          presenter.applyOpacity(from + i / 30)
          presenter.applyLift(from + i / 30)
          presenter.drawModelled(presenter.drawnArms(), FIGURE_CANVAS.width, FIGURE_CANVAS.height, layers => redrawn.push(...layers))
        }
        const m = band.layerTransform
        const [cx, cy] = [box.x + box.w / 2, box.y + box.h / 2]
        return [m[0] * cx + m[3] * cy + m[6] - cx, m[1] * cx + m[4] * cy + m[7] - cy]
      }
      const near = (a: number[], b: number[], by: number) => a.every((value, i) => Math.abs(value - b[i]) < by)
      assert.ok(near(step(0, 3), [0, 0], 0.5))
      assert.equal(band.frameOpacity, 1)
      presenter.request('R', 'wave')
      const up = step(0.1, 90)
      if (modelled) {
        assert.ok(up[1] < -40, `${up}`)
        assert.deepEqual([band.follows, redrawn.includes(band)], [true, true])
        const { e, w } = presenter.drawnArms().find(({ side }) => side === 'R')!.now!.frame.pose
        const at = [box.x + box.w / 2 + up[0], box.y + box.h / 2 + up[1]]
        const along = ((at[0] - e[0]) * (w[0] - e[0]) + (at[1] - e[1]) * (w[1] - e[1])) / ((w[0] - e[0]) ** 2 + (w[1] - e[1]) ** 2)
        assert.ok(along > 0 && along < 1, `on the forearm: ${along}`)
        // An editor finds it there, and where it hangs from there.
        const [cx, cy] = [box.x + box.w / 2, box.y + box.h / 2]
        const now = presenter.wornPoint('R', 'now', cx, cy)!
        assert.ok(near([now.x, now.y], at, 0.01), `${now.x} ${now.y} ${at}`)
        const back = presenter.wornPoint('R', 'hanging', now.x, now.y, now.bone)!
        assert.ok(near([back.x, back.y], [cx, cy], 0.01) && back.bone === now.bone, `${back.x} ${back.y}`)
        const m = band.layerTransform
        assert.ok(Math.abs(Math.hypot(m[0] * m[4] - m[3] * m[1]) - now.stretch) < 1e-4)
        assert.equal(presenter.wornPoint('R', 'now', Number.NaN, 0), null)
      }
      else {
        assert.deepEqual([up, band.follows, band.frameOpacity], [[0, 0], false, 0])
        assert.equal(presenter.wornPoint('R', 'now', box.x, box.y), null)
      }
      presenter.request('R', null)
      assert.ok(near(step(3.1, 150), [0, 0], 0.5))
      assert.equal(band.frameOpacity, 1)
    }
    finally {
      done()
    }
  }
})

test('what a modelled arm wears goes with it as its chains have swung it; with none, as it rests', () => {
  const { presenter, outfit, done } = setUp()
  try {
    const { layers, binding } = outfit()
    const { source } = layers.find(layer => layer.source.name === 'handwear-R')!
    const box = { x: source.x + source.w / 2 - 8, y: source.y + source.h * 0.7, w: 16, h: 10 }
    const worn = [{ given: true }, undefined].map((piecePhysics, i) => {
      const rest = Float32Array.from([box.x, box.y, box.x + box.w, box.y, box.x + box.w, box.y + box.h, box.x, box.y + box.h])
      return { ...layers[0], source: { ...layers[0].source, ...box, name: `objects:band-${i}`, role: 'objects', mount: 'handwear@r' }, rest, deformed: rest.slice(), piecePhysics, layerTransform: Float32Array.from([1, 0, 0, 0, 1, 0, 0, 0, 1]), frameOpacity: 1, follows: false } as unknown as Anime25DGpuLayer
    })
    presenter.adopt(binding)
    presenter.carry(carriedPieces([...layers, ...worn]))
    presenter.request('R', 'wave')
    for (let i = 0; i < 60; i++) {
      for (const layer of worn) layer.deformed.set(layer.rest.map(value => value + 7))
      presenter.applyOpacity(i / 30)
      presenter.applyLift(i / 30)
    }
    assert.deepEqual(worn.map(layer => [layer.follows, layer.deformed[0]! - layer.rest[0]!]), [[true, 7], [true, 0]])
  }
  finally {
    done()
  }
})

test('what a bust wears stays where it is given while her arm hangs, its hand out of the picture, and goes with the hand raised', () => {
  const { presenter, outfit, done } = setUp()
  try {
    const { layers, binding } = outfit({ L: ['wave'], R: [] })
    presenter.adopt(binding)
    const { arm } = presenter.modelledArms()[0]
    const { rest, fore } = arm.gestures[0].bound.shape
    const [ex, ey] = rest.e
    const [wx, wy] = rest.w
    const down = [(wx - ex) / fore, (wy - ey) / fore]
    // About the sleeve's end; and past the wrist, on the palm.
    const cuff = [wx - down[0] * fore * 0.4, wy - down[1] * fore * 0.4]
    const palm = [wx + down[0] * fore * 0.12, wy + down[1] * fore * 0.12]
    const worn = [cuff, palm].map(([x, y], i) => {
      const corners = Float32Array.from([x - 2, y - 2, x + 2, y - 2, x + 2, y + 2, x - 2, y + 2])
      return { ...layers[0], source: { ...layers[0].source, x: x - 2, y: y - 2, w: 4, h: 4, name: `objects:piece-${'ab'[i]}`, role: 'objects', mount: 'handwear@l' }, rest: corners, deformed: corners.slice(), layerTransform: Float32Array.from([1, 0, 0, 0, 1, 0, 0, 0, 1]), frameOpacity: 1, follows: false } as Anime25DGpuLayer
    })
    let t = 0
    const step = (frames: number) => {
      for (let i = 0; i < frames; i++) {
        presenter.applyOpacity(t += 1 / 30)
        presenter.applyLift(t)
      }
    }
    const at = () => worn.map(({ layerTransform: m }, i) => {
      const [x, y] = [cuff, palm][i]
      return [m[0] * x + m[3] * y + m[6], m[1] * x + m[4] * y + m[7]]
    })
    const off = (a: number[], b: readonly number[]) => Math.hypot(a[0] - b[0], a[1] - b[1])
    step(5)
    // With nothing worn yet: where an editor finds its first piece's place.
    for (const [x, y] of [cuff, palm]) {
      const { x: hx, y: hy } = presenter.wornPoint('L', 'hanging', x, y)!
      assert.ok(off([hx, hy], [x, y]) < 0.01, `${hx} ${hy} for ${x} ${y}`)
    }
    presenter.carry(carriedPieces([...layers, ...worn]))
    step(1)
    const resting = at()
    assert.ok(off(resting[0], cuff) < 0.01 && off(resting[1], palm) < 0.01, `${resting}`)
    assert.deepEqual([cuff, palm].map(([x, y]) => presenter.wornPoint('L', 'now', x, y)!.bone), [1, 2])
    presenter.request('L', 'wave')
    step(90)
    const { w, hand } = presenter.drawnArms()[0].now!.frame.pose
    const root = hand[9]
    const raised = at()[1]
    // On the palm, between the wrist and the middle finger's root.
    const long = off([...w], root)
    assert.ok(off(raised, w) < long && off(raised, root) < long, `${raised} between ${w} and ${root}`)
    presenter.request('L', null)
    step(150)
    assert.ok(off(at()[1], palm) < 0.01, `${at()[1]}`)
  }
  finally {
    done()
  }
})

test('a modelled arm is picked where it is drawn: as its gesture raised or aimed, as the portrait\'s arm hanging, under what it wears', () => {
  const { ledger, presenter, outfit, frame, done } = setUp()
  try {
    const { layers, binding } = outfit({ L: ['wave', 'point'], R: [] })
    presenter.adopt(binding)
    const { width, height } = FIGURE_CANVAS
    // What is read back of a pixel: the arm itself, then within its upper arm's mark, then where neither its forearm
    // nor its hand is.
    let pixel = [255, 0, 0]
    let reads = 0
    ledger.read = (into) => { (into as Uint8Array).fill((into as Uint8Array).length === 4 ? pixel[reads++] : 255) }
    let t = 0
    const run = (frames: number) => { for (let i = 0; i < frames; i++) frame(t += 1 / 60) }
    const pick = (x: number, y: number) => {
      reads = 0
      return presenter.modelledAt(x, y, { x: 1, y: 1 }, width, height)
    }
    const at = (x: number, y: number) => pick(x, y).flatMap(({ layer }) => layer?.source.name ?? [])
    run(30)
    assert.deepEqual(at(60, 200), ['handwear-L'])
    presenter.request('L', 'wave')
    run(150)
    assert.deepEqual(at(60, 200), ['arm-variant-wave-L'])
    presenter.aim('L', { out: 0.5, up: -0.2, forward: 0.4, hand: 'wave' })
    run(120)
    assert.deepEqual(at(60, 200), ['arm-variant-wave-L'])
    // Past the canvas nothing is asked, and where the arm is not drawn it is not there.
    assert.deepEqual([at(-1, 200), at(60, height)], [[], []])
    pixel = [20, 0, 0]
    assert.deepEqual(at(60, 200), [])
    // Its gestures' own pictures are never what is picked: the flat arm on the other side is.
    assert.deepEqual([...presenter.modelledLayers()].map(({ source }) => source.name), ['arm-variant-wave-L', 'arm-variant-point-L'])
    // What it wears lies on it, beside it too, but for what its upper arm wears where the forearm is folded up over it;
    // what the portrait draws in front of it only where that is drawn over it again.
    const { arm } = presenter.modelledArms()[0]
    const [band, ring] = layers.filter(({ source }) => source.name === 'face' || source.name === 'front-hair')
    arm.carried = { upper: [band], lower: [ring] }
    assert.ok(arm3DFolded(presenter.drawnArms()[0].now!.frame.pose))
    const { front } = arm
    for (const [read, over] of [
      [[255, 0, 0], [[ring]]],
      [[255, 0, 255], [[ring], [band]]],
      [[255, 255, 255], [front, [ring], [band]]],
      [[0], [[ring], [band]]],
    ] as const) {
      pixel = [...read]
      assert.deepEqual(pick(60, 200)[0].over, over, `${read}`)
    }
    pixel = [255, 0, 0]
    presenter.dispose()
    // A standing figure's as well.
    presenter.adopt(outfit({ L: [], R: ['wave', 'chin'] }).binding)
    presenter.aim('L', null)
    presenter.request('L', null)
    run(30)
    assert.deepEqual(at(200, 200), ['handwear-R'])
    presenter.request('R', 'chin')
    run(150)
    assert.deepEqual(at(200, 200), ['arm-variant-chin-R'])
  }
  finally {
    done()
  }
})

for (const [whose, side, model, flat] of [['a bust', 'L', 'wave', 'point'], ['a standing figure', 'R', 'chin', 'wave']] as const) {
  test(`${whose}'s gesture with no model comes up flat once the modelled arm is down and out, and that is back once it is down`, () => {
    const { presenter, warned, outfit, frame, done } = setUp()
    try {
      const { layers, binding } = outfit({ L: [], R: [], [side]: [model] })
      presenter.adopt(binding)
      assert.deepEqual(warned, [])
      assert.deepEqual([...presenter.gestures()[side]].sort(), [model, flat].sort())
      assert.deepEqual(presenter.flatLayers(side).map(({ source }) => source.armVariant!.gesture), [flat])
      const drawing = presenter.flatLayers(side)[0]
      const portrait = layers.find(({ source }) => source.role === 'handwear' && source.side === side)!
      let t = 0
      const seen = (frames: number) => Array.from({ length: frames }, () => {
        for (const layer of layers) { if (layer.source.role === 'handwear') layer.frameOpacity = 1
}
        frame(t += 1 / 60)
        const now = presenter.drawnArms().find((it) => it.side === side)?.now
        return { modelled: now?.frame.presence ?? 0, hanging: now?.frame.hanging ?? 1, flat: drawing.frameOpacity, portrait: portrait.frameOpacity, raised: presenter.raised()[side] }
      })
      presenter.request(side, model)
      assert.deepEqual([seen(150).at(-1)!].map((it) => [it.modelled, it.flat, it.portrait, it.raised]), [[1, 0, 0, model]])
      // From the modelled one to the drawn one, and back: never both, and always one of the three arms whole.
      const never = (run: ReturnType<typeof seen>) => {
        for (const it of run) {
          assert.ok(it.flat === 0 || it.modelled === 0, JSON.stringify(it))
          assert.ok(it.modelled === 1 || it.hanging > 0.999, `it goes where it hangs: ${JSON.stringify(it)}`)
          assert.ok(Math.max(it.modelled, it.flat, it.portrait) === 1, JSON.stringify(it))
        }
      }
      presenter.request(side, flat)
      const over = seen(180)
      never(over)
      assert.deepEqual([over.at(-1)!.flat, over.at(-1)!.portrait, over.at(-1)!.raised], [1, 0, flat])
      assert.ok(over.findIndex((it) => it.flat === 1) < 90, `up after ${over.findIndex((it) => it.flat === 1)} frames`)
      presenter.request(side, model)
      const back = seen(180)
      never(back)
      assert.deepEqual([back.at(-1)!.modelled, back.at(-1)!.flat, back.at(-1)!.portrait, back.at(-1)!.raised], [1, 0, 0, model])
      // A hand asked to be somewhere is the modelled arm's: the drawn gesture goes down for it, and comes up again after.
      presenter.request(side, flat)
      seen(180)
      presenter.aim(side, presenter.aimOf(side, model))
      const aimed = seen(120)
      never(aimed)
      assert.deepEqual([aimed.at(-1)!.modelled, aimed.at(-1)!.flat], [1, 0])
      presenter.aim(side, null)
      const after = seen(180)
      never(after)
      assert.equal(after.at(-1)!.flat, 1)
      // Nothing asked: down, and as it hangs without.
      presenter.request(side, null)
      const rest = seen(180)
      never(rest)
      assert.deepEqual([rest.at(-1)!.flat, rest.at(-1)!.raised, rest.at(-1)!.modelled + rest.at(-1)!.portrait], [0, null, 1])
    }
    finally {
      done()
    }
  })
}

test('a wrist\'s place in its gesture\'s picture found anew is where it was bound', () => {
  const { presenter, outfit, done } = setUp()
  try {
    presenter.adopt(outfit({ L: ['wave', 'point'], R: ['wave'] }).binding)
    for (const { side, arm } of presenter.modelledArms()) {
      for (const { gesture, bound, motion, cuff } of arm.gestures) {
        const raised = motion.keyPose(1, bound.shape.rest.s)
        const [pic, wt] = arm3DWristPic({ ...bound, wristPic: new Float32Array(0) }, arm3DWristMesh(bound.shape, raised), raised, 0)
        assert.equal(bound.drawnCuff, cuff)
        assert.equal(pic.length, bound.wristPic.length, `${side} ${gesture}`)
        pic.forEach((q, i) => assert.ok(Math.abs(q - bound.wristPic[i]!) < 1e-5, `${side} ${gesture}: ${q} for ${bound.wristPic[i]}`))
        assert.deepEqual(wt.length, bound.wristWt.length)
      }
    }
  }
  finally {
    done()
  }
})

test('a bust\'s sleeve off its bone goes over into the next gesture\'s smoothly, and hangs as the leading one has it', () => {
  const { presenter, outfit, frame, done } = setUp()
  try {
    const shifts: Record<string, number[]> = { wave: Array.from({ length: 12 }, (_, i) => i * 0.2), point: Array.from({ length: 12 }, (_, i) => 0 - i) }
    const { binding } = outfit({ L: ['wave', 'point'], R: ['wave'] }, (layers) => {
      for (const { source } of layers) {
        const model = source.side === 'L' ? source.armVariant?.model : undefined
        if (model) model.foreShift = shifts[source.armVariant!.gesture]
      }
    })
    presenter.adopt(binding)
    let t = 0
    const worn = (side: 'L' | 'R') => presenter.drawnArms().find(it => it.side === side)!.now!.bound.shape.foreShift
    const run = (frames: number, each: () => void = () => {}) => {
      for (let i = 0; i < frames; i++) {
        frame(t += 1 / 60)
        each()
      }
    }
    presenter.request('L', 'point')
    presenter.request('R', 'wave')
    run(150)
    assert.deepEqual(worn('L'), shifts.point)
    // A model that says nothing of it, on the other side, is given nothing.
    assert.equal(worn('R'), undefined)
    let was = worn('L')![11]
    const seen: number[] = []
    presenter.request('L', 'wave')
    run(150, () => {
      const now = worn('L')![11]
      assert.ok(now >= was - 1e-9 && now - was < 1, `${was} to ${now} in a frame`)
      if (now !== was) seen.push(now)
      was = now
    })
    assert.ok(seen.length > 10, `it turned over ${seen.length} frames`)
    assert.ok(Math.abs(was - shifts.wave[11]) < 1e-9)
  }
  finally {
    done()
  }
})

test('a modelled arm is touched where it is: hanging as the portrait\'s own arm, up on its bones, under what lies on it', () => {
  const { presenter, outfit, frame, done } = setUp()
  try {
    const { layers, binding } = outfit({ L: ['wave', 'point'], R: ['wave'] })
    presenter.adopt(binding)
    let t = 0
    const run = (frames: number) => { for (let i = 0; i < frames; i++) frame(t += 1 / 60) }
    const [left] = presenter.modelledArms()
    const { arm } = left
    const gestures = arm.gestures.map(({ layer }) => layer)
    const names = (map: ReadonlyMap<unknown, number>, at: number) => [...map].filter(([, opacity]) => opacity === at).map(([layer]) => (layer as Anime25DGpuLayer).source.name).sort()
    const own = [...arm.bases, ...arm.pieces]
    // What the hanging one is touched by is worked out every frame, though it is not drawn as a layer.
    for (const layer of own) assert.ok((layer.followedByArms ?? 0) > 0, layer.source.name)
    run(30)
    const hanging = presenter.touchedAt(60, 200)
    assert.deepEqual(hanging.arms, [])
    assert.deepEqual(names(hanging.opacity, 0), ['arm-variant-point-L', 'arm-variant-wave-L', 'arm-variant-wave-R'])
    for (const layer of own) assert.equal(hanging.opacity.get(layer), 1, layer.source.name)

    presenter.request('L', 'wave')
    run(150)
    const { s, e, w } = presenter.drawnArms()[0].now!.frame.pose
    const between = (a: readonly number[], b: readonly number[]): [number, number] => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2]
    const [band, ring] = layers.filter(({ source }) => source.name === 'face' || source.name === 'front-hair')
    arm.carried = { upper: [band], lower: [ring] }
    const up = presenter.touchedAt(...between(e, w))
    for (const layer of own) assert.ok(!up.opacity.has(layer))
    for (const layer of gestures) assert.equal(up.opacity.get(layer), 0)
    // The other arm hangs, and is no arm that is up.
    assert.equal(up.arms.length, 1)
    assert.equal(up.arms[0].on, gestures.find(({ source }) => source.name === 'arm-variant-wave-L'))
    // The forearm is folded up over its upper arm, and over what that wears.
    assert.ok(arm3DFolded(presenter.drawnArms()[0].now!.frame.pose))
    assert.deepEqual(up.arms[0].over, [[ring]])
    // Beside it, what it wears is there still.
    assert.deepEqual(presenter.touchedAt(2000, 2000).arms, [{ on: null, over: [[ring], [band]] }])
    // On its upper arm alone, under what the portrait draws in front of that.
    const front = layers.filter(({ source }) => source.name === 'body')
    assert.equal(front.length, 1)
    arm.front = front
    const onUpper = [0.1, 0.2, 0.3, 0.4, 0.5].map((k) => presenter.touchedAt(s[0] + (e[0] - s[0]) * k, s[1] + (e[1] - s[1]) * k).arms[0])
    assert.ok(onUpper.some(({ on, over }) => on && over[0] === front && over.length === 3), 'its upper arm')

    // Two up: the one drawn last is the uppermost.
    presenter.request('R', 'wave')
    run(150)
    assert.equal(presenter.touchedAt(...between(e, w)).arms.length, 2)
    assert.equal(presenter.touchedAt(...between(e, w)).arms[1].over.length, 1)
  }
  finally {
    done()
  }
})

test('asked for another modelled gesture as it makes way for a flat one, the arm stays where it hangs till it is wholly in; and its cloths are back in their layers before it goes', () => {
  for (const [side, one, other] of [['L', 'wave', 'point'], ['R', 'chin', 'wave']] as const) {
    const { presenter, outfit, frame, done } = setUp()
    try {
      const { layers, binding } = outfit({ L: [], R: [], [side]: [one, other] }, (layers) => {
        // A third gesture, drawn alone.
        const like = layers.find(({ source }) => source.role === 'arm-variant' && source.side === side)!
        layers.push({ ...like, rest: like.rest.slice(), deformed: like.deformed.slice(), layerTransform: like.layerTransform.slice(), source: { ...like.source, name: 'arm-variant-chest', armVariant: { gesture: 'chest', lift: 'whole' } } })
      })
      presenter.adopt(binding)
      const { arm } = presenter.modelledArms().find((it) => it.side === side)!
      // A cloth over it, still out of its layer.
      const cloth = { awake: false, step() {}, fold: () => null, drawn: () => ({ under: { indexCount: 0 }, front: null }), over: [], dispose() {} }
      let t = 0
      const run = (frames: number, asked: string | null) => {
        presenter.request(side, asked)
        for (let i = 0; i < frames; i++) {
          for (const layer of layers) { if (layer.source.role === 'handwear') layer.frameOpacity = 1
}
          frame(t += 1 / 60)
          const now = presenter.drawnArms().find((it) => it.side === side)?.now
          if (now && now.frame.presence < 1) assert.ok(now.frame.hanging > 0.999, `${side} ${asked}, frame ${i}: half in at ${now.frame.hanging}`)
        }
      }
      for (let gap = 60; gap <= 80; gap += 2) {
        run(120, one)
        run(gap, 'chest')
        run(150, other)
        assert.equal(presenter.raised()[side], other)
        run(150, null)
      }
      arm.cloths = [cloth as never]
      cloth.awake = true
      run(150, 'chest')
      assert.deepEqual([presenter.drawnArms().find((it) => it.side === side)?.cloths.length, presenter.raised()[side]], [1, null])
      cloth.awake = false
      run(60, 'chest')
      assert.deepEqual([presenter.drawnArms().find((it) => it.side === side)?.now, presenter.raised()[side]], [null, 'chest'])
    }
    finally {
      done()
    }
  }
})

test('a colour previewed on a part of a gesture with no model is laid on its drawing, beside one that has a model', async () => {
  const { gl, presenter, outfit, done } = setUp()
  const { atlas } = modelledFigure()
  const laid: string[] = []
  const marks = new EditMarks(presenter, () => {})
  try {
    const { layers, binding } = outfit({ L: ['wave'], R: [] })
    presenter.adopt(binding)
    const sources = paintSources(layers)
    Object.assign(gl, { texSubImage2D: (...[, , x, y]: unknown[]) => laid.push(sources.find((source) => {
      const rect = layerCropRect(atlas, source)
      return rect[0] === x && rect[1] === y
    })?.name ?? '') })
    const mask = { width: FIGURE_CANVAS.width, height: FIGURE_CANVAS.height, pixels: new Uint8ClampedArray(FIGURE_CANVAS.width * FIGURE_CANVAS.height * 4).fill(255) }
    const on = { gl, layers, sources, patches: [], atlas, texture: {} as WebGLTexture, canvasHeight: FIGURE_CANVAS.height, arm: { gl, atlas, canvasWidth: FIGURE_CANVAS.width } }
    marks.show(on, [{ layers: [], hue: 120, saturation: 0, lightness: 0, piece: 'topwear', marks: ['handwear-L', 'arm-variant-wave-L', 'arm-variant-point-L'].map(layer => ({ layer, mask, x: 0, y: 0 })) }])
    assert.deepEqual(laid.sort(), ['arm-variant-point-L', 'handwear-L'])
  }
  finally {
    await marks.stop()
    done()
  }
})

test('a gesture\'s whole drawn hand is worn with what is missing of it within its outline made good', () => {
  const { gl, presenter, outfit, done } = setUp()
  const sent: Array<{ width: number, height: number, pixels: Uint8Array }> = []
  Object.assign(gl, { texImage2D: (...[, , , width, height, , , , pixels]: unknown[]) => { sent.push({ width, height, pixels } as never) } })
  try {
    const { layers, binding } = outfit({ L: ['wave'], R: [] })
    presenter.adopt(binding)
    const layer = (name: string) => layers.find(({ source }) => source.name === name)!.source
    const [own, gesture] = [layer('arm-variant-hand-wave-L'), layer('arm-variant-wave-L')]
    const { atlas } = modelledFigure()
    const cut = readLayerPixels(atlas, own)!
    const model = gesture.armVariant!.model!
    const xs = model.handOutline[0].map(([x]) => x + gesture.x)
    const ys = model.handOutline[0].map(([, y]) => y + gesture.y)
    // A corner of the outline, on the canvas, where the drawn hand (a disc) does not reach; and one as far outside it.
    const alpha = (pixels: ArrayLike<number>, x: number, y: number) => pixels[(Math.floor((y - own.y) * cut.height / own.h) * cut.width + Math.floor((x - own.x) * cut.width / own.w)) * 4 + 3]
    const [x, y] = [Math.min(...xs), Math.min(...ys)]
    assert.equal(alpha(cut.pixels, x + 2, y + 2), 0, 'nothing is drawn there')
    // (Of the cut's size, as it is; its disc is on it.)
    const whole = sent.filter(it => it.pixels && it.width === cut.width && it.height === cut.height && alpha(it.pixels, 45, 102) === 255)
    assert.equal(whole.length, 1)
    assert.equal(alpha(whole[0].pixels, x + 2, y + 2), 255)
    assert.equal(alpha(whole[0].pixels, x - 2, y - 2), 0)
  }
  finally {
    done()
  }
})

test('a gesture\'s hand is worn with the hole its outline left in it given back', () => {
  const { gl, presenter, outfit, done } = setUp()
  const sent: Array<{ width: number, height: number, pixels: Uint8Array }> = []
  Object.assign(gl, { texImage2D: (...[, , , width, height, , , , pixels]: unknown[]) => { sent.push({ width, height, pixels } as never) } })
  try {
    // Three units square, in the palm (the drawn hand is a disc about it).
    const at = [45, 98]
    const { layers, binding } = outfit({ L: ['wave'], R: [] }, (all) => {
      const { x, y, armVariant } = all.find(({ source }) => source.name === 'arm-variant-wave-L')!.source
      const [u, v] = [at[0] - x, at[1] - y]
      armVariant!.model!.handOutline.push([[u - 1.5, v - 1.5], [u + 1.5, v - 1.5], [u + 1.5, v + 1.5], [u - 1.5, v + 1.5]])
    })
    presenter.adopt(binding)
    const gesture = layers.find(({ source }) => source.name === 'arm-variant-wave-L')!.source
    const cut = readLayerPixels(modelledFigure().atlas, gesture)!
    const i = (Math.floor((at[1] - gesture.y) * cut.height / gesture.h) * cut.width + Math.floor((at[0] - gesture.x) * cut.width / gesture.w)) * 4
    const there = sent.filter(it => it.pixels && it.width === cut.width && it.height === cut.height).map(it => [...it.pixels.slice(i, i + 4)])
    // The sleeve's picture, the hand's, the whole drawing's and what the portrait's own arm wears.
    assert.deepEqual(there, [[0, 0, 0, 0], [240, 210, 196, 255], [240, 210, 196, 255], [0, 0, 0, 0]])
  }
  finally {
    done()
  }
})
