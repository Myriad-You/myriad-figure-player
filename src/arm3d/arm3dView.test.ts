import type { Anime25DArmModel } from '../package/types'
import type { Arm3DLayout } from './arm3dGpu'
import type { V3 } from './arm3dMath'
import type { Arm3DFrame, Arm3DPose } from './arm3dMotion'
import type { Arm3DBound } from './arm3dView'
import assert from 'node:assert/strict'
import test from 'node:test'
import { Arm3DGpuMesh, Arm3DProgram } from './arm3dGpu'
import { arm3DWristBare, arm3DWristMesh } from './arm3dMesh'
import { Arm3DMotion, arm3DShape } from './arm3dMotion'
import { Arm3DView, arm3DWristPic } from './arm3dView'

/**
 * A WebGL2 stand-in: it makes an object for every create call, keeps which are live, and records every call. A
 * delete of an object it did not make, or made and already deleted, is recorded as `stray`.
 */
function countingGl() {
  const live = new Set<{ kind: string }>()
  const calls: Array<{ name: string, args: unknown[], made?: object }> = []
  const stray: string[] = []
  const constants = new Map<string, number>()
  const attributes = new Map<object, Map<string, number>>()
  const constant = (name: string) => {
    if (!constants.has(name)) constants.set(name, constants.size + 1)
    return constants.get(name)!
  }
  const gl = new Proxy({} as Record<string, unknown>, {
    get(_, name) {
      if (typeof name !== 'string') return undefined
      if (/^[A-Z][A-Z0-9_]*$/.test(name)) return constant(name)
      return (...args: unknown[]) => {
        calls.push({ name, args })
        if (name.startsWith('create')) {
          const made = { kind: name.slice('create'.length) }
          live.add(made)
          calls[calls.length - 1]!.made = made
          return made
        }
        if (name.startsWith('delete')) {
          if (args[0] !== null && !live.delete(args[0] as { kind: string })) stray.push(name)
          return null
        }
        if (name === 'getShaderParameter' || name === 'getProgramParameter') return true
        if (name === 'checkFramebufferStatus') return constant('FRAMEBUFFER_COMPLETE')
        if (name === 'getParameter') return args[0] === constant('MAX_SAMPLES') ? 4 : null
        if (name === 'getUniformLocation') return { name: args[1] }
        if (name === 'getAttribLocation') {
          const of = attributes.get(args[0] as object) ?? new Map<string, number>()
          attributes.set(args[0] as object, of)
          if (!of.has(args[1] as string)) of.set(args[1] as string, of.size)
          return of.get(args[1] as string)
        }
        return null
      }
    },
  }) as unknown as WebGL2RenderingContext
  const count = () => {
    const by: Record<string, number> = {}
    for (const { kind } of live) by[kind] = (by[kind] ?? 0) + 1
    return by
  }
  const since = (from: number, name: string) => calls.slice(from).filter((call) => call.name === name)
  /** The buffers made from call `from` on. */
  const buffersSince = (from: number) => new Set(since(from, 'createBuffer').map((call) => call.made!))
  /** The buffer each bufferData from call `from` on was sent to: the one last bound to its target. */
  const sentTo = (from: number) => {
    const bound = new Map<unknown, object>()
    const to: object[] = []
    calls.forEach((call, at) => {
      if (call.name === 'bindBuffer') bound.set(call.args[0], call.args[1] as object)
      if (at >= from && (call.name === 'bufferData' || call.name === 'bufferSubData')) to.push(bound.get(call.args[0])!)
    })
    return to
  }
  return { gl, calls, stray, count, since, buffersSince, sentTo }
}

// The left arm raised beside the head (as arm3d.test.ts has it), on a canvas 1000 × 1400.
const hand: Array<[number, number]> = [[200, 420]]
for (const [dx, spread] of [[-40, -0.9], [-15, -0.3], [0, 0], [15, 0.3], [30, 0.6]] as const) {
  for (let j = 1; j <= 4; j += 1) hand.push([200 + dx + spread * 10 * j, 420 - (dx === -40 ? 15 : 40) - 22 * j])
}
const model: Anime25DArmModel = {
  upper: 230,
  fore: 280,
  radius: Array.from({ length: 24 }, (_, i) => 50 - i),
  cuff: 0.6,
  bare: 22,
  bareShift: 0,
  restEnd: 0.4,
  restReach: Array.from({ length: 24 }, () => [48, 48] as [number, number]),
  rest: { shoulder: [420, 620, 0], elbow: [400, 850, 0], wrist: [390, 1130, 0] },
  raised: { shoulder: [420, 620, 0], elbow: [200, 690, 40], wrist: [200, 420, 60] },
  hand,
  fingers: [9, 8, 8, 8, 7],
  fingerProfile: [],
  keyProfile: [],
  palmOutline: null,
  hiddenFingers: [],
  skin: [240, 210, 196],
  shade: [210, 170, 160],
  line: [90, 60, 60],
  handOutline: [],
  armOutline: [],
}
const shape = arm3DShape(model, 100, 50)
const VIEW = { width: 1000, height: 1400 }

function bound(gl: WebGL2RenderingContext, drawnHand: V3[]): Arm3DBound {
  const texture = () => gl.createTexture()
  const none = new Float32Array(0)
  return {
    shape,
    px: 1,
    sleeve: texture(),
    hand: texture(),
    drawn: texture(),
    full: null,
    fullMap: [0, 0, 1, 1],
    drawnPic: [0, 0, 1, 1],
    armMask: texture(),
    maskRect: [0, 0, 1, 1],
    handPic: none,
    handWt: none,
    wristPic: none,
    wristWt: none,
    wristHangPic: none,
    wristHangWt: none,
    hangPic: none,
    palm: null,
    wristTone: [0.9, 0.8, 0.75],
    drawnHand,
    drawnFore: [[0, 0, 0], [100, 0, 0]],
    drawnCuff: 1,
    held: null,
    heldBeside: null,
    heldFore: null,
    heldForeFront: null,
    groundClip: null,
    restArm: { texture: texture(), rect: [0, 0, 10, 10], at: [520, 670, 500, 900] },
  }
}

function frame(pose: Arm3DPose, hanging: number): Arm3DFrame {
  return { pose, presence: 1, handRest: 0, hanging, restNear: 0, unlined: 0, view: VIEW, foot: [[0, 1400], [1000, 1400]], sides: [-Infinity, Infinity], rest: null }
}

/** The arm rising to its gesture, a frame at a time. */
function* rising(frames: number): Generator<Arm3DFrame> {
  const motion = new Arm3DMotion(shape, false)
  motion.wanted = true
  let t = 0
  for (let i = 0; i < frames; i += 1) {
    motion.step((t += 1 / 60))
    yield frame(motion.pose(shape.rest.s), motion.resting ? 1 : 0)
  }
}

function drawFrame(view: Arm3DView, arm: Arm3DBound, f: Arm3DFrame): void {
  view.draw(arm, f, 300, 400)
  view.markUpperArm(arm, f)
  view.endUpperArm()
}

test('a modelled arm\'s buffers and vertex arrays are made on its first frame only, and all go with dispose', () => {
  const { gl, count, stray } = countingGl()
  const before = count()
  const view = new Arm3DView(gl)
  const arm = bound(gl, new Arm3DMotion(shape, false).keyPose(1, shape.rest.s).hand)
  const frames = [...rising(40)]
  drawFrame(view, arm, frames[0]!)
  const first = count()
  for (const f of frames.slice(1)) drawFrame(view, arm, f)
  assert.deepEqual(count(), first)
  assert.ok(first.Buffer! > 0 && first.VertexArray! > 1)
  view.release(arm)
  view.dispose()
  assert.deepEqual(count(), before)
  assert.deepEqual(stray, [])
})

test('a bust\'s sleeve closes in on the drawn upper arm and its drawn hand grows from the palm; a standing figure\'s are faded in', () => {
  const pose = new Arm3DMotion(shape, false).keyPose(1, shape.rest.s)
  const set = (of: Arm3DShape) => {
    const { gl, calls } = countingGl()
    const view = new Arm3DView(gl)
    const texture = () => gl.createTexture()
    const arm = { ...bound(gl, pose.hand), shape: of, full: texture(), groundClip: texture() }
    const held = { near: 0.5, exact: 0.4, toDrawn: [1, 0, 0, 0, 1, 0, 0, 0, 1] } as unknown as Arm3DFrame['held']
    view.draw(arm, { ...frame(pose, 0), held }, 300, 400)
    const last = (name: string) => calls.filter((call) => call.name.startsWith('uniform') && (call.args[0] as { name: string } | null)?.name === name).map((call) => call.args.slice(1))
    return { reach: last('uGroundReach'), away: last('uAway') }
  }
  const bust = set(shape)
  assert.deepEqual(bust.reach, [[1.2 * Math.max(...shape.radius)]])
  assert.ok(bust.away.some(([, grows]) => grows === 1), JSON.stringify(bust.away))
  const standing = set({ ...shape, restFore: shape.fore })
  assert.ok(standing.reach.every(([reach]) => reach === 0), JSON.stringify(standing.reach))
  assert.ok(standing.away.every(([at, second]) => at === 0 && second === 0), JSON.stringify(standing.away))
})

test('an outfit changed: the next arm is baked and drawn with the buffers the view has, and nothing of either is left', () => {
  const { gl, count, stray } = countingGl()
  const view = new Arm3DView(gl)
  const pose = new Arm3DMotion(shape, false).keyPose(1, shape.rest.s)
  const pass = (src: WebGLTexture) => [{ src, rect: [0, 0, 1000, 1400] as [number, number, number, number], pose, rest: 0, minFace: -2, maskFrom: 0, vmax: 2 }]
  const baked = (arm: Arm3DBound) => {
    gl.deleteTexture(arm.sleeve)
    arm.sleeve = view.making(() => view.bakeSleeve(shape, 1, VIEW, pass(arm.drawn)))
    return arm
  }
  const first = baked(bound(gl, pose.hand))
  for (const f of rising(10)) drawFrame(view, first, f)
  const shown = count()
  // Swapped as the presenter swaps: the last outfit's arm released, the next one's made, both by the one view.
  view.release(first)
  const next = baked(bound(gl, pose.hand))
  for (const f of rising(10)) drawFrame(view, next, f)
  assert.deepEqual(count(), shown)
  view.release(next)
  view.dispose()
  assert.deepEqual(count(), {})
  assert.deepEqual(stray, [])
})

test('with the figure\'s surface for the light, the arm is laid on it too: once more from the same target, flat', () => {
  const { gl, calls } = countingGl()
  const view = new Arm3DView(gl)
  const f = [...rising(20)][19]!
  const arm = bound(gl, f.pose.hand)
  const flat = (from: number) => calls.slice(from).filter((call) => call.name === 'uniform1f' && (call.args[0] as { name: string }).name === 'uFlat').map((call) => call.args[1])
  const named = (from: number, name: string) => calls.slice(from).filter((call) => call.name === name)
  // Without one, laid on the figure alone, as its colours.
  let from = calls.length
  view.draw(arm, f, 300, 400)
  assert.deepEqual(flat(from), [0])
  const plain = { clears: named(from, 'clear').length, laid: named(from, 'drawArrays').length }
  // With one: the figure first, then the surface, at its height. The arm itself is drawn once, and the figure's
  // buffer is bound again after.
  const surface = { framebuffer: {} as WebGLFramebuffer, height: 0.9, hand: 1 }
  from = calls.length
  view.draw(arm, f, 300, 400, surface)
  // All of it at the sleeve's height, then its hand and wrist again at theirs, within a stencil marked for them.
  assert.deepEqual(flat(from), [0.9, 1])
  assert.equal(named(from, 'clear').length, plain.clears + 1)
  assert.equal(named(from, 'drawArrays').length, plain.laid + 2)
  const drawn = calls.slice(from)
  const at = drawn.findIndex((call) => call.name === 'uniform1f' && (call.args[0] as { name: string }).name === 'uFlat')
  assert.deepEqual([drawn[at - 1]!.name, drawn[at - 1]!.args[1]], ['bindFramebuffer', surface.framebuffer])
  const after = drawn.slice(at + 1).filter((call) => ['drawArrays', 'drawElements', 'bindFramebuffer', 'colorMask'].includes(call.name)).map((call) => call.name === 'bindFramebuffer' ? `bindFramebuffer:${call.args[1]}` : call.name === 'colorMask' ? `colorMask:${call.args[0]}` : call.name)
  assert.deepEqual(after, ['drawArrays', 'colorMask:false', 'drawElements', 'drawElements', 'colorMask:true', 'drawArrays', 'bindFramebuffer:null'])
  // And as its colours again, the next time it is laid on the figure.
  from = calls.length
  view.draw(arm, f, 300, 400)
  assert.deepEqual(flat(from), [0])
  view.dispose()
})

test('what a frame draws again unchanged is not sent again: a second draw of the frame, or a second mark', () => {
  const { gl, calls, since } = countingGl()
  const view = new Arm3DView(gl)
  const frames = [...rising(20)]
  const arm = bound(gl, frames[19]!.pose.hand)
  for (const f of frames) drawFrame(view, arm, f)
  const f = frames[19]!
  let from = calls.length
  view.draw(arm, f, 300, 400)
  assert.equal(since(from, 'bufferData').length, 0)
  assert.equal(since(from, 'bufferSubData').length, 0)
  // A mark after the draw takes the draw's own sleeve, wrist and hand; a second mark (a cloth's) sends nothing.
  view.markUpperArm(arm, f)
  view.endUpperArm()
  from = calls.length
  view.markUpperArm(arm, f)
  view.endUpperArm()
  assert.equal(since(from, 'bufferData').length, 0)
  // Nor a vertex array set up again, nor a uniform set to what it holds: only the push the upper arm's mark sets
  // and takes off again.
  assert.equal(since(from, 'vertexAttribPointer').length, 0)
  assert.deepEqual(calls.slice(from).filter((call) => call.name.startsWith('uniform')).map((call) => (call.args[0] as { name: string }).name), ['uPush', 'uPush'])
  view.release(arm)
  view.dispose()
})

test('what stands in front of the upper arm makes way for the hand\'s drawing where the modelled hand falls short of it, too', () => {
  const { gl, calls } = countingGl()
  const view = new Arm3DView(gl)
  const pose = new Arm3DMotion(shape, false).keyPose(1, shape.rest.s)
  const arm = bound(gl, pose.hand)
  const marked = (f: Arm3DFrame) => {
    view.draw(arm, f, 300, 400)
    const from = calls.length
    view.markUpperArm(arm, f)
    view.endUpperArm()
    const after = calls.slice(from)
    const at = after.findIndex((call) => call.name === 'drawArrays')
    if (at < 0) return null
    // (The mark it leaves, and only whether the drawing lies there.)
    const mark = after.slice(0, at).filter((call) => call.name === 'stencilFunc').at(-1)?.args[1]
    const solid = calls.filter((call) => call.name === 'uniform1f' && (call.args[0] as { name: string }).name === 'uSolid').at(-1)?.args[1]
    return [mark, solid]
  }
  assert.equal(marked(frame(pose, 0)), null, 'a hand with no whole drawing')
  arm.full = arm.hand
  assert.deepEqual(marked(frame(pose, 0)), [0, 1])
  assert.equal(marked(frame(pose, 1)), null, 'hanging, none is drawn')
  view.dispose()
})

test('the next frame of a moving arm sends what moved, each buffer as a whole and no larger than its numbers', () => {
  const { gl, calls, since } = countingGl()
  const view = new Arm3DView(gl)
  const frames = [...rising(20)]
  const arm = bound(gl, frames[19]!.pose.hand)
  drawFrame(view, arm, frames[0]!)
  const from = calls.length
  drawFrame(view, arm, frames[1]!)
  const sent = since(from, 'bufferData')
  assert.ok(sent.length > 0)
  for (const { args } of sent) {
    const [, data, , offset, length] = args as [number, Float32Array | Uint32Array, number, number, number]
    assert.equal(offset, 0)
    assert.ok(length > 0 && length <= data.length)
  }
  // Where the sleeve wears its rows and its triangles stay as they are while it rises: only places and facings go.
  assert.ok(sent.length < 12, `${sent.length} buffers sent`)
  view.release(arm)
  view.dispose()
})

test('two arms drawn in turn each keep their own meshes: a frame of both still sends nothing, one moving sends only its own', () => {
  const { gl, calls, count, since, buffersSince, sentTo, stray } = countingGl()
  const view = new Arm3DView(gl)
  const frames = [...rising(20)]
  const left = bound(gl, frames[19]!.pose.hand)
  const right = bound(gl, frames[19]!.pose.hand)
  // Each where the other is not: one arm's numbers written over the other's would be sent again every frame.
  let from = calls.length
  drawFrame(view, left, frames[12]!)
  const leftOwn = buffersSince(from)
  from = calls.length
  drawFrame(view, right, frames[4]!)
  const rightOwn = buffersSince(from)
  assert.ok(leftOwn.size > 0 && rightOwn.size === leftOwn.size)
  const made = count()
  // Both still, either first, the frames the same ones or made anew of the same numbers: nothing is sent, nothing made.
  from = calls.length
  for (let i = 0; i < 4; i += 1) {
    const still = (f: Arm3DFrame): Arm3DFrame => (i % 2 ? { ...f, pose: { ...f.pose, hand: f.pose.hand.map((q) => [...q] as V3) } } : f)
    const [first, second] = i < 2 ? [left, right] : [right, left]
    drawFrame(view, first, still(first === left ? frames[12]! : frames[4]!))
    drawFrame(view, second, still(second === left ? frames[12]! : frames[4]!))
  }
  assert.equal(since(from, 'bufferData').length, 0)
  assert.equal(since(from, 'bufferSubData').length, 0)
  assert.deepEqual(count(), made)
  // The left arm moves, the right stays: what is sent goes to the left arm's buffers alone.
  from = calls.length
  drawFrame(view, left, frames[13]!)
  drawFrame(view, right, frames[4]!)
  const sent = sentTo(from)
  assert.ok(sent.length > 0)
  assert.ok(sent.every((buffer) => leftOwn.has(buffer)), 'sent to a buffer not the moving arm\'s')
  assert.ok(!sent.some((buffer) => rightOwn.has(buffer)))
  // And the other way about.
  from = calls.length
  drawFrame(view, right, frames[5]!)
  drawFrame(view, left, frames[13]!)
  assert.ok(sentTo(from).length > 0 && sentTo(from).every((buffer) => rightOwn.has(buffer)))
  view.release(left)
  view.release(right)
  view.dispose()
  assert.deepEqual(count(), {})
  assert.deepEqual(stray, [])
})

test('an arm released takes its own meshes with it and leaves the other arm\'s; a copy of a bound draws with its arm\'s', () => {
  const { gl, calls, count, since, stray } = countingGl()
  const none = count()
  const view = new Arm3DView(gl)
  const frames = [...rising(20)]
  const viewOnly = count()
  const left = bound(gl, frames[19]!.pose.hand)
  const right = bound(gl, frames[19]!.pose.hand)
  const textures = count().Texture! / 2
  // Nothing is made for an arm until it is drawn.
  assert.deepEqual(count(), { ...viewOnly, Texture: textures * 2 })
  drawFrame(view, left, frames[12]!)
  const one = count()
  drawFrame(view, right, frames[4]!)
  const both = count()
  const each = { Buffer: both.Buffer! - one.Buffer!, VertexArray: both.VertexArray! - one.VertexArray! }
  assert.ok(each.Buffer > 0 && each.VertexArray > 0)
  // A pose drawn again has a copy of the bound (poseFrame.ts), a new one each time: it makes nothing and, the same
  // numbers, sends nothing.
  const from = calls.length
  for (let i = 0; i < 3; i += 1) drawFrame(view, { ...left, shape: { ...left.shape }, elbowTwist: left.elbowTwist }, frames[12]!)
  assert.deepEqual(count(), both)
  assert.equal(since(from, 'bufferData').length, 0)
  // Released (an outfit swapped), the left arm's buffers and vertex arrays go, each once; the right arm's stay,
  // and it is drawn on with nothing sent.
  view.release(left)
  assert.deepEqual(count(), { ...both, Buffer: both.Buffer! - each.Buffer, VertexArray: both.VertexArray! - each.VertexArray, Texture: both.Texture! - textures })
  const after = calls.length
  drawFrame(view, right, frames[4]!)
  assert.equal(since(after, 'bufferData').length, 0)
  assert.equal(since(after, 'createBuffer').length, 0)
  // Three more outfits on that side: no more is held than with the first.
  for (let swap = 0; swap < 3; swap += 1) {
    const next = bound(gl, frames[19]!.pose.hand)
    for (const f of frames) drawFrame(view, next, f)
    drawFrame(view, right, frames[4]!)
    drawFrame(view, next, frames[12]!)
    assert.deepEqual(count(), both, `swap ${swap + 1}`)
    view.release(next)
  }
  view.release(right)
  view.dispose()
  assert.deepEqual(count(), none)
  assert.deepEqual(stray, [])
})

test('marking the upper arm reads the sleeve the draw sent: a mark after a moving arm\'s draw sends no vertex array, one without a draw sends the sleeve', () => {
  const { gl, calls, since, count } = countingGl()
  const view = new Arm3DView(gl)
  const frames = [...rising(20)]
  const arm = bound(gl, frames[19]!.pose.hand)
  drawFrame(view, arm, frames[0]!)
  const made = count()
  const vertexArrays = (from: number) => since(from, 'bufferData').filter(({ args }) => args[0] === gl.ARRAY_BUFFER).length
  for (const f of frames.slice(1, 8)) {
    let from = calls.length
    view.draw(arm, f, 300, 400)
    // (The arm moved: its places and facings went with the draw.)
    assert.ok(vertexArrays(from) >= 2)
    from = calls.length
    view.markUpperArm(arm, f)
    view.endUpperArm()
    // Nothing of the sleeve a second time, nor of the wrist and hand: at most the marked stretches' indices.
    assert.equal(vertexArrays(from), 0)
    assert.ok(since(from, 'bufferData').length <= 1)
  }
  // The mark keeps no vertex arrays of its own.
  assert.deepEqual(count(), made)
  // A mark with no draw of its frame before it works the sleeve out itself and sends it (places and facings), and
  // the draw after it, of the frame before, sends that one's again: neither draws with what the other left.
  let from = calls.length
  view.markUpperArm(arm, frames[12]!)
  view.endUpperArm()
  assert.ok(vertexArrays(from) >= 2)
  from = calls.length
  view.draw(arm, frames[7]!, 300, 400)
  assert.ok(vertexArrays(from) >= 2)
  view.release(arm)
  view.dispose()
})

test('a view disposed of with its arms not released lets go of every arm\'s meshes: only the arms\' textures are left', () => {
  const { gl, count, stray } = countingGl()
  const view = new Arm3DView(gl)
  const frames = [...rising(20)]
  const arms = [bound(gl, frames[19]!.pose.hand), bound(gl, frames[19]!.pose.hand)]
  const textures = count().Texture!
  for (const arm of arms) drawFrame(view, arm, frames[8]!)
  assert.ok(count().Buffer! > 0)
  view.dispose()
  assert.deepEqual(count(), { Texture: textures })
  assert.deepEqual(stray, [])
})

const LAYOUT: Arm3DLayout = [['aPos', 'pos', 2], ['aUv', 'uv', 2]]

test('a mesh sends a vertex array only when its numbers change as float32 would hold them, and its indices at the next bind', () => {
  const { gl, calls, since } = countingGl()
  const program = new Arm3DProgram(gl, 'vs', 'fs')
  const mesh = new Arm3DGpuMesh(gl, () => assert.fail('nothing goes missing here'))
  const sends = (f: () => void) => {
    const from = calls.length
    f()
    return since(from, 'bufferData').map(({ args }) => [...(args[1] as Float32Array | Uint32Array).subarray(0, args[4] as number)])
  }
  assert.deepEqual(sends(() => mesh.send('pos', [1, 2, 3, 4])), [[1, 2, 3, 4]])
  assert.deepEqual(sends(() => mesh.send('pos', new Float32Array([1, 2, 3, 4]))), [])
  // Apart only past float32's precision: the same to the GPU.
  assert.deepEqual(sends(() => mesh.send('pos', [1 + 1e-12, 2, 3, 4])), [])
  // A negative zero is not a zero to the GPU's bits.
  assert.deepEqual(sends(() => mesh.send('pos', [-0, 2, 3, 4])).map((sent) => Object.is(sent[0], -0)), [true])
  // Fewer numbers: the buffer is made that much smaller, though they are the first ones it held.
  assert.deepEqual(sends(() => mesh.send('pos', [-0, 2])), [[-0, 2]])
  assert.deepEqual(sends(() => mesh.send('uv', null, 3)), [[0, 0, 0]])
  assert.deepEqual(sends(() => mesh.send('uv', null, 3)), [])
  assert.deepEqual(sends(() => mesh.indices([0, 1, 2])), [])
  assert.deepEqual(sends(() => mesh.bind(program, LAYOUT)), [[0, 1, 2]])
  assert.equal(mesh.count, 3)
  assert.deepEqual(sends(() => {
    mesh.indices([0, 1, 2, 9], 3)
    mesh.bind(program, LAYOUT)
  }), [])
  assert.equal(since(0, 'createVertexArray').length, 1)
  mesh.dispose()
  program.dispose()
})

test('a mesh\'s own arrays (doubles, and whole-number indices) are sent as float32 holds them, and not again unchanged', () => {
  const { gl, calls, since } = countingGl()
  const program = new Arm3DProgram(gl, 'vs', 'fs')
  const mesh = new Arm3DGpuMesh(gl, () => assert.fail('nothing goes missing here'))
  const sends = (f: () => void) => {
    const from = calls.length
    f()
    return since(from, 'bufferData').map(({ args }) => [...(args[1] as Float32Array | Uint32Array).subarray(0, args[4] as number)])
  }
  // Each double rounded once to the float32 the GPU holds: a third is not a float32.
  assert.deepEqual(sends(() => mesh.send('pos', new Float64Array([1 / 3, 2, -3, 4]))), [[Math.fround(1 / 3), 2, -3, 4]])
  // The same numbers from another array of another kind, or apart only past float32's precision: not sent.
  assert.deepEqual(sends(() => mesh.send('pos', [1 / 3, 2, -3, 4])), [])
  assert.deepEqual(sends(() => mesh.send('pos', new Float64Array([1 / 3 + 1e-12, 2, -3, 4]))), [])
  assert.deepEqual(sends(() => mesh.send('pos', new Float32Array([Math.fround(1 / 3), 2, -3, 4]))), [])
  // One number changed, and a negative zero for a zero: each sent, the buffer as a whole.
  assert.deepEqual(sends(() => mesh.send('pos', new Float64Array([1 / 3, 2, -3, 0]))), [[Math.fround(1 / 3), 2, -3, 0]])
  assert.deepEqual(sends(() => mesh.send('pos', new Float64Array([1 / 3, 2, -3, -0]))).map((sent) => Object.is(sent[3], -0)), [true])
  // Only the first `length` of them are the mesh's.
  assert.deepEqual(sends(() => mesh.send('pos', new Float64Array([5, 6, 7, 8]), 2)), [[5, 6]])
  // Indices: sent at the next bind when they changed, from either kind of array.
  assert.deepEqual(sends(() => {
    mesh.indices(new Uint32Array([0, 1, 2, 2, 1, 70000]))
    mesh.bind(program, LAYOUT)
  }), [[0, 1, 2, 2, 1, 70000]])
  assert.deepEqual(sends(() => {
    mesh.indices([0, 1, 2, 2, 1, 70000])
    mesh.indices(new Uint32Array([0, 1, 2, 2, 1, 70000]))
    mesh.bind(program, LAYOUT)
  }), [])
  assert.deepEqual(sends(() => {
    mesh.indices(new Uint32Array([0, 1, 2, 2, 1, 3]))
    mesh.bind(program, LAYOUT)
  }), [[0, 1, 2, 2, 1, 3]])
  assert.deepEqual(sends(() => {
    mesh.indices(new Uint32Array([0, 1, 2, 9, 9, 9]), 3)
    mesh.bind(program, LAYOUT)
  }), [[0, 1, 2]])
  assert.equal(mesh.count, 3)
  mesh.dispose()
  program.dispose()
})

test('an array never changed once made is not gone through again while it is the one held, and is whenever another was sent since', () => {
  const { gl, calls, since } = countingGl()
  const program = new Arm3DProgram(gl, 'vs', 'fs')
  const mesh = new Arm3DGpuMesh(gl, () => assert.fail('nothing goes missing here'))
  /** An array that counts how many of its numbers are read. */
  const counted = (values: number[]) => {
    const read = { count: 0 }
    const array = new Proxy(values, {
      get(target, key, receiver) {
        if (typeof key === 'string' && /^\d+$/.test(key)) read.count += 1
        return Reflect.get(target, key, receiver)
      },
    })
    return { array, read }
  }
  const sent = (f: () => void) => {
    const from = calls.length
    f()
    return since(from, 'bufferData').length
  }
  const a = counted([1, 2, 3, 4])
  assert.equal(sent(() => mesh.sendKept('pos', a.array)), 1)
  assert.equal(a.read.count, 4)
  // The same array again: not sent, and not one number of it read.
  assert.equal(sent(() => mesh.sendKept('pos', a.array)), 0)
  assert.equal(a.read.count, 4)
  // Another array of the same numbers: gone through, not sent; then it is the one held.
  const b = counted([1, 2, 3, 4])
  assert.equal(sent(() => mesh.sendKept('pos', b.array)), 0)
  assert.equal(b.read.count, 4)
  assert.equal(sent(() => mesh.sendKept('pos', a.array)), 0)
  assert.equal(a.read.count, 8)
  // Anything else sent in between (an array written anew each frame, zeros): the kept one is gone through and sent again.
  const scratch = new Float32Array([1, 2, 3, 5])
  assert.equal(sent(() => mesh.send('pos', scratch)), 1)
  assert.equal(sent(() => mesh.sendKept('pos', a.array)), 1)
  assert.equal(sent(() => mesh.send('pos', null, 4)), 1)
  assert.equal(sent(() => mesh.sendKept('pos', a.array)), 1)
  assert.equal(sent(() => mesh.sendKept('pos', a.array)), 0)
  // An array `send` is given is looked through every time: written over in place, it is sent again.
  assert.equal(sent(() => mesh.send('uv', scratch)), 1)
  scratch[0] = 9
  assert.equal(sent(() => mesh.send('uv', scratch)), 1)
  // Indices likewise, sent with the next bind.
  const i = counted([0, 1, 2])
  const bound = (f: () => void) => sent(() => {
    f()
    mesh.bind(program, LAYOUT)
  })
  assert.equal(bound(() => mesh.indicesKept(i.array)), 1)
  assert.equal(bound(() => mesh.indicesKept(i.array)), 0)
  assert.equal(i.read.count, 3)
  assert.equal(bound(() => mesh.indices([0, 2, 1])), 1)
  assert.equal(bound(() => mesh.indicesKept(i.array)), 1)
  assert.equal(mesh.count, 3)
  mesh.dispose()
  program.dispose()
})

test('a mesh of another\'s vertex arrays makes and deletes only its own indices and vertex array', () => {
  const { gl, calls, since, count, stray } = countingGl()
  const program = new Arm3DProgram(gl, 'vs', 'fs')
  const missing = () => assert.fail('nothing goes missing here')
  const whole = new Arm3DGpuMesh(gl, missing)
  whole.send('pos', [0, 0, 1, 0, 1, 1, 0, 1])
  whole.send('uv', [0, 0, 1, 0, 1, 1, 0, 1])
  whole.indices([0, 1, 2, 0, 2, 3])
  whole.bind(program, LAYOUT)
  const wholeArrays = new Set(since(0, 'createBuffer').map((call) => call.made!))
  const held = count()
  const from = calls.length
  const part = new Arm3DGpuMesh(gl, missing, whole)
  part.indices([0, 2, 3])
  part.bind(program, LAYOUT)
  assert.equal(part.count, 3)
  assert.equal(whole.count, 6)
  // One buffer (its indices) and one vertex array; each attribute reads one of the whole mesh's buffers.
  assert.deepEqual(count(), { ...held, Buffer: held.Buffer! + 1, VertexArray: held.VertexArray! + 1 })
  const read = calls.slice(from).flatMap((call, at, list) => (call.name === 'vertexAttribPointer' ? [list.slice(0, at).reverse().find((before) => before.name === 'bindBuffer' && before.args[0] === gl.ARRAY_BUFFER)!.args[1] as object] : []))
  assert.equal(read.length, 2)
  assert.ok(read.every((buffer) => wholeArrays.has(buffer)))
  assert.deepEqual(since(from, 'bufferData').map(({ args }) => [args[0], [...(args[1] as Uint32Array).subarray(0, args[4] as number)]]), [[gl.ELEMENT_ARRAY_BUFFER, [0, 2, 3]]])
  part.dispose()
  assert.deepEqual(count(), held)
  whole.dispose()
  program.dispose()
  assert.deepEqual(count(), {})
  assert.deepEqual(stray, [])
})

test('a program sends a uniform only when it changes, an array\'s elements from its first', () => {
  const { gl, calls, since } = countingGl()
  const program = new Arm3DProgram(gl, 'vs', 'fs')
  const sent = (f: () => void) => {
    const from = calls.length
    f()
    return calls.slice(from).filter((call) => call.name.startsWith('uniform')).length
  }
  assert.equal(sent(() => program.set1f('uA', 0.5)), 1)
  assert.equal(sent(() => program.set1f('uA', 0.5)), 0)
  assert.equal(sent(() => program.set1f('uA', -0)), 1)
  assert.equal(sent(() => program.set1f('uA', 0)), 1)
  assert.equal(sent(() => program.set4f('uB', 1, 2, 3, 4)), 1)
  assert.equal(sent(() => program.set4f('uB', 1, 2, 3, 5)), 1)
  assert.equal(sent(() => program.setv('uFoot[0]', 2, [1, 2, 3, 4])), 1)
  assert.equal(sent(() => program.setv('uFoot[0]', 2, [1, 2])), 0)
  assert.equal(sent(() => program.setv('uFoot[0]', 2, new Float32Array([1, 2, 7, 7]), 2)), 0)
  assert.equal(sent(() => program.setv('uFoot[0]', 2, [3, 4, 3, 4], 2)), 1)
  assert.equal(sent(() => program.set1i('uTex', 3)), 1)
  assert.equal(sent(() => program.set1i('uTex', 3)), 0)
  assert.equal(since(0, 'getUniformLocation').length, 4)
  program.dispose()
})

test('a wrist of other rings than its picture was bound for wears the drawing where it lies at the drawn pose, and none past what was drawn bare', () => {
  const { gl, calls } = countingGl()
  const view = new Arm3DView(gl)
  const raised = new Arm3DMotion(shape, false).keyPose(1, shape.rest.s)
  const at = [100, 200, 1 / 400, 1 / 500] as const
  const arm = { ...bound(gl, raised.hand), drawnFore: [raised.e, raised.w] as [V3, V3], drawnCuff: 0.15, drawnPic: [...at] as [number, number, number, number], shape: { ...shape } }
  /** The data sent to draw it at `pose`. */
  const sent = (pose: Arm3DPose, hanging = 0) => {
    const from = calls.length
    view.draw(arm, { ...frame(pose, 0), hanging }, 300, 400)
    return calls.slice(from).filter((call) => /^buffer(?:Sub)?Data$/.test(call.name)).flatMap((call) => call.args.filter((arg): arg is Float32Array => arg instanceof Float32Array))
  }
  const given = (all: Float32Array[], data: Float32Array) => all.some((one) => one.length >= data.length && data.every((q, i) => one[i] === q))
  const rings = new Set<number>()
  // On its way from a longer sleeve's cuff.
  for (const cuff of [1, 0.59, 0.15]) {
    arm.shape.cuff = cuff
    const wrist = arm3DWristMesh(arm.shape, raised)
    const [pic, wt] = arm3DWristPic(arm, wrist, raised, 0)
    rings.add(pic.length)
    assert.deepEqual([pic.length, wt.length], [wrist.pos.length / 3 * 2, wrist.pos.length / 3])
    pic.forEach((q, i) => assert.ok(Math.abs(q - (wrist.pos[(i >> 1) * 3 + (i & 1)]! - at[i & 1]!) * at[2 + (i & 1)]!) < 1e-6))
    assert.ok(wt.some((w) => w > 0.9))
    // Bound at none of them, it is what the arm is drawn with.
    const all = sent(raised)
    assert.ok(given(all, pic) && given(all, wt), `cuff ${cuff}`)
  }
  assert.equal(rings.size, 3)
  // Its cuff at the hand as drawn, and a little off it as it is now: a ring more, and no buffer short of it.
  arm.shape.cuff = arm.drawnCuff = 1
  const off = { ...raised, hand: raised.hand.map((q): V3 => [q[0] + 40, q[1], q[2]]) }
  assert.deepEqual([raised, off].map((pose) => arm3DWristBare(arm.shape, pose)), [false, true])
  const longer = arm3DWristMesh(arm.shape, off)
  ;[arm.wristPic, arm.wristWt] = arm3DWristPic(arm, arm3DWristMesh(arm.shape, raised), raised, 0)
  const [pic, wt] = arm3DWristPic(arm, longer, off, 0)
  assert.ok(arm.wristPic.length < pic.length)
  assert.deepEqual([pic.length, wt.length], [longer.pos.length / 3 * 2, longer.pos.length / 3])
  assert.ok(pic.every((q) => Math.abs(q) < 10) && wt.some((w) => w > 0.9))
  assert.ok(given(sent(off), pic))
  // More of it bare than was drawn, or hanging: no place in the picture, not its corner.
  arm.shape.cuff = 0.96
  const bare = arm3DWristMesh(arm.shape, off)
  assert.ok(arm3DWristPic(arm, bare, off, 0).every((data, i) => data.length === bare.pos.length / 3 * (2 - i) && data.every((q) => q === (i ? 0 : -1000))))
  arm.shape.cuff = 1
  assert.ok(arm3DWristPic(arm, longer, off, 1)[0].every((q) => q === -1000))
  // A sleeve whose cuff hangs elsewhere: bare or not as far as it hangs.
  const hung = { ...arm, shape: { ...arm.shape, cuff: 0.59, restCuff: 1.05 }, drawnCuff: 0.59, wristPic: new Float32Array(0) }
  assert.deepEqual([0, 0.99].map((hanging) => arm3DWristBare(hung.shape, raised, hanging)), [true, false])
  for (const hanging of [0, 0.4, 0.99]) {
    const wrist = arm3DWristMesh(hung.shape, raised, hanging)
    assert.equal(arm3DWristPic(hung, wrist, raised, hanging)[0].length, wrist.pos.length / 3 * 2, `hanging ${hanging}`)
  }
  // As bound, what was bound.
  assert.equal(arm3DWristPic(arm, arm3DWristMesh(arm.shape, raised), raised, 0)[0], arm.wristPic)
  view.dispose()
})
