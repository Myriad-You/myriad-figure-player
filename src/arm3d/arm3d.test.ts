import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Anime25DArmModel } from '../package/types'
import type { V3 } from './arm3dMath'
import type { Arm3DPose, Arm3DShape } from './arm3dMotion'
import type { Arm3DStance } from './arm3dReach'
import assert from 'node:assert/strict'
import test from 'node:test'
import { installPaintPage } from '../arms/armFigure.test-support'
import { deformLayers, settleDependentLayers } from '../stage/layerFrameDeformation'
import { affineFit, arm3DCutSide, arm3DFollow, arm3DFollowedAt, arm3DFollowedMoved, arm3DFootOf, arm3DLayerDrawn, arm3DOnBody, Arm3DSide, arm3DUnfollow, sleeveLineHeldOff } from './arm3dArm'
import { arm3DWornAt, arm3DWornHanging, arm3DWornNow, arm3DWornOn } from './arm3dCarry'
import { arm3DAway } from './arm3dGap'
import { arm3DBoneCarry, arm3DHungSleeve, arm3DUpperSide } from './arm3dHung'
import { arm3DBand, arm3DMixedWear, arm3DOneLook, arm3DPlainLifted, arm3DTurnWear, arm3DWearDrawn } from './arm3dLook'
import { handExactness, similarity2D } from './arm3dMath'
import { ARM3D_AROUND, ARM3D_CAP_V, ARM3D_ELBOW_CHART, ARM3D_ELBOW_U, ARM3D_RINGS, arm3DCapReach, arm3DHandMesh, arm3DKeepWhole, arm3DPalmAsModelled, arm3DShoulderIsBare, arm3DSleeveMesh, arm3DWristMesh } from './arm3dMesh'
import { Arm3DMotion, arm3DShape, forearmOver } from './arm3dMotion'
import { ARM3D_INK, arm3DBodyOver, arm3DCutEdge, arm3DGroundClip, arm3DHeldClipSteps, arm3DInk, arm3DUpperArmAlone, bareBelowSleeve, clothCuffMouth, ringFill, spreadFill } from './arm3dPrepare'
import { arm3DAimBones, arm3DAimHand, arm3DAimOf, arm3DBared, arm3DCarryHand, arm3DHeldOff, arm3DHeldStance, Arm3DTransit } from './arm3dReach'
import { arm3DOneSleeve } from './arm3dSleeveFit'

// A left arm hanging from (420, 620), raised with its hand up beside the head; in a layer at (100, 50).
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

/** Part of the way from `a` to `b` in the picture, and `off` beside it. */
function along(a: V3, b: V3, part: number, off = 0): [number, number] {
  const long = Math.hypot(b[0] - a[0], b[1] - a[1])
  return [a[0] + (b[0] - a[0]) * part - (b[1] - a[1]) / long * off, a[1] + (b[1] - a[1]) * part + (b[0] - a[0]) / long * off]
}

function run(motion: Arm3DMotion, from: number, seconds: number): number {
  let t = from
  for (let i = 0; i < seconds * 60; i += 1) motion.step((t += 1 / 60))
  return t
}

const near = (a: V3, b: V3, within: number) => Math.hypot(a[0] - b[0], a[1] - b[1]) <= within

test('a model is moved off its layer onto the canvas, its lengths kept', () => {
  assert.deepEqual(shape.rest.s, [520, 670, 0])
  assert.deepEqual(shape.raised.w, [300, 470, 60])
  assert.deepEqual(shape.hand[0], [300, 470])
  assert.equal(shape.upper, 230)
  assert.equal('handOutline' in shape, false)
})

test('the arm hangs as the portrait draws it, rises to the gesture, holds, and comes back down to rest', () => {
  const motion = new Arm3DMotion(shape, false)
  const anchor = shape.rest.s
  let t = run(motion, 0, 0.1)
  const hanging = motion.keyPose(0, anchor)
  assert.ok(near(motion.pose(anchor).w, hanging.w, 1))
  assert.ok(motion.resting)
  motion.wanted = true
  t = run(motion, t, 2)
  // Hung from the portrait's shoulder, the gesture's wrist lands where its bones put it.
  const raised = motion.restPose(anchor)
  assert.ok(near(motion.pose(anchor).w, raised.w, 12), `${motion.pose(anchor).w} against ${raised.w}`)
  assert.ok(near(raised.w, shape.raised.w, 40))
  assert.equal(motion.resting, false)
  motion.wanted = false
  run(motion, t, 2)
  assert.ok(near(motion.pose(anchor).w, hanging.w, 1))
  assert.ok(motion.resting)
})

test('let go, the forearm comes down ahead of the upper arm', () => {
  const motion = new Arm3DMotion(shape, false)
  const anchor = shape.rest.s
  motion.wanted = true
  let t = run(motion, 0, 2)
  const hanging = motion.keyPose(0, anchor)
  const raised = motion.restPose(anchor)
  const dir = (a: V3, b: V3) => {
    const d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]]
    const l = Math.hypot(d[0], d[1], d[2])
    return d.map((x) => x / l)
  }
  const angle = (a: number[], b: number[]) => Math.acos(Math.max(-1, Math.min(1, a[0] * b[0] + a[1] * b[1] + a[2] * b[2])))
  // How far down each part has come from the gesture, 0 to 1.
  const down = (p: { s: V3; e: V3; w: V3 }) => [
    1 - angle(dir(p.s, p.e), dir(hanging.s, hanging.e)) / angle(dir(raised.s, raised.e), dir(hanging.s, hanging.e)),
    1 - angle(dir(p.e, p.w), dir(hanging.e, hanging.w)) / angle(dir(raised.e, raised.w), dir(hanging.e, hanging.w)),
  ]
  motion.wanted = false
  let checked = false
  for (let i = 0; i < 120 && !checked; i += 1) {
    motion.step((t += 1 / 60))
    const [upper, fore] = down(motion.pose(anchor))
    if (upper < 0.5) continue
    assert.ok(fore > upper + 0.1, `forearm ${fore.toFixed(2)} down where the upper arm is ${upper.toFixed(2)}`)
    checked = true
  }
  assert.ok(checked)
})

test('the hand keeps its drawn shape on the way, bone lengths and all', () => {
  const motion = new Arm3DMotion(shape, true)
  motion.wanted = true
  const t = run(motion, 0, 0.25)
  const pose = motion.pose(shape.rest.s)
  const drawn = motion.restPose(shape.rest.s)
  const bone = (h: V3[], a: number, b: number) => Math.hypot(h[b][0] - h[a][0], h[b][1] - h[a][1], h[b][2] - h[a][2])
  for (const [a, b] of [[5, 6], [9, 10], [0, 17]]) assert.ok(Math.abs(bone(pose.hand, a, b) - bone(drawn.hand, a, b)) < 0.5)
  run(motion, t, 1)
})

test('meshes keep their vertices pose to pose, so pictures laid on them once stay on', () => {
  const motion = new Arm3DMotion(shape, false)
  const hanging = motion.keyPose(0, shape.rest.s)
  const raised = motion.restPose(shape.rest.s)
  const px = 2
  const a = arm3DSleeveMesh(shape, hanging, 1, px)
  const b = arm3DSleeveMesh(shape, raised, 0, px)
  // Bent, the sleeve only gains vertices (past the elbow) after those it shares with hanging.
  assert.ok(b.pos.length >= a.pos.length)
  assert.ok(a.uv.every((v, i) => i % 2 === 0 || (v >= 0 && v <= 1.05)))
  // What it gains wears the upper sleeve's rows back from the elbow, not the elbow's one row all along.
  const gained = b.uv.slice(a.uv.length).filter((_, i) => i % 2 === 1)
  // (A bust's only those at the elbow; a standing figure's further back.)
  assert.ok(gained.length > 0 && Math.max(...gained) < 0.52 && Math.min(...gained) < 0.5 && Math.min(...gained) >= 0.45)
  const standing = arm3DSleeveMesh({ ...shape, restFore: shape.fore }, raised, 0, px)
  assert.ok(Math.min(...standing.uv.slice(a.uv.length).filter((_, i) => i % 2 === 1)) < 0.4)
  // Its round end goes on from its tube with no step in the rows where the two meet (the end's own equator is
  // turned from the tube's last ring; the rows follow the upper arm on both).
  const du = [raised.e[0] - raised.s[0], raised.e[1] - raised.s[1], raised.e[2] - raised.s[2]]
  const dl = Math.hypot(du[0], du[1], du[2])
  const alongUpper = (m: typeof b, i: number) => ((m.pos[i * 3] - raised.e[0]) * du[0] + (m.pos[i * 3 + 1] - raised.e[1]) * du[1] + (m.pos[i * 3 + 2] - raised.e[2]) * du[2]) / dl
  const from = a.pos.length / 3
  const rows = Array.from({ length: b.pos.length / 3 - from }, (_, k) => [alongUpper(b, from + k), b.uv[(from + k) * 2 + 1]])
  const slope = 0.5 / dl
  assert.ok(rows.every(([x, v]) => Math.abs(v - Math.max(0.45, 0.5 - x * slope)) < 1e-6))
  // The picture's upper arm is told from its elbow by the sleeve's rows: what it gains is marked as its own.
  assert.equal(a.gained, undefined)
  assert.ok(b.gained! > 0 && b.gained! < b.idx.length && b.idx.slice(b.gained).every((i) => i >= from))
  // Hanging bent, what it gains keeps the rows it had: the elbow's one row along the tube, the end's own round it.
  const bentHanging = arm3DSleeveMesh(shape, raised, 1, px)
  const kept = bentHanging.uv.slice(a.uv.length).filter((_, i) => i % 2 === 1)
  assert.ok(kept.slice(0, 3 * 37).every((v) => v === 0.5) && Math.max(...kept) > 0.5)
  const palm = arm3DPalmAsModelled(raised.hand, null)
  const h1 = arm3DHandMesh(shape, raised, palm)
  const h2 = arm3DHandMesh(shape, hanging, palm)
  assert.equal(h1.pos.length, h2.pos.length)
  assert.equal(h1.along!.length, h1.pos.length / 3)
  assert.ok(h1.part!.includes(5))
  assert.ok(arm3DWristMesh(shape, raised).uv.every((v, i) => i % 2 === 0 || v <= -2))
})

test('the elbow keeps its rings in step where the forearm folds toward the viewer', () => {
  const shape = arm3DShape(model, 100, 50)
  const motion = new Arm3DMotion(shape, false)
  const raised = motion.restPose(shape.rest.s)
  const s = raised.s
  const e: [number, number, number] = [s[0], s[1] + 230, s[2]]
  const elbowFrom = arm3DSleeveMesh(shape, motion.keyPose(0, shape.rest.s), 1, 2).pos.length / 3 - 13 * 37
  // Upper arm straight down, the forearm folded up toward the viewer: straight at them, and a little to one side.
  for (const tilt of [-8, 8]) {
    const t = (tilt * Math.PI) / 180
    const fold = (150 * Math.PI) / 180
    const w: [number, number, number] = [e[0] + 280 * Math.sin(fold) * Math.sin(t), e[1] + 280 * Math.cos(fold), e[2] + 280 * Math.sin(fold) * Math.cos(t)]
    const m = arm3DSleeveMesh(shape, { ...raised, e, w }, 0, 2)
    // Across both arms: the upper arm runs down y, so the hinge lies in x and z.
    const hx = w[2] - e[2]
    const hz = -(w[0] - e[0])
    const hinge = [hx / Math.hypot(hx, hz), 0, hz / Math.hypot(hx, hz)]
    for (let i = 0; i < 12; i += 1) {
      for (let j = 0; j <= 36; j += 1) {
        const a = (elbowFrom + i * 37 + j) * 3
        const b = a + 37 * 3
        const along = m.nrm[a] * m.nrm[b] + m.nrm[a + 1] * m.nrm[b + 1] + m.nrm[a + 2] * m.nrm[b + 2]
        // Not the half drawn in to the hinge's ends (each of its points goes to the end on its own side).
        const atEnd = (k: number) => Math.abs(m.nrm[k] * hinge[0] + m.nrm[k + 1] * hinge[1] + m.nrm[k + 2] * hinge[2]) > 0.999
        if (atEnd(a) || atEnd(b)) continue
        assert.ok(along > 0, `ring ${i} to ${i + 1} at ${j}, tilt ${tilt}: ${along}`)
      }
    }
  }
})

test('a forearm bare from the elbow ends there round, back past the elbow, its end turned away along the arm', () => {
  const bareFromElbow = arm3DShape({ ...model, cuff: 0.1 }, 100, 50)
  const raised = new Arm3DMotion(bareFromElbow, false).restPose(bareFromElbow.rest.s)
  const fore = [raised.w[0] - raised.e[0], raised.w[1] - raised.e[1], raised.w[2] - raised.e[2]]
  const along = (q: number[]) => (q[0] - raised.e[0]) * fore[0] + (q[1] - raised.e[1]) * fore[1] + (q[2] - raised.e[2]) * fore[2]
  const m = arm3DWristMesh(bareFromElbow, raised)
  const first = [m.pos[0], m.pos[1], m.pos[2]]
  assert.ok(along(first) < 0)
  assert.ok(along([m.nrm[0], m.nrm[1], m.nrm[2]].map((n, i) => n + raised.e[i])) < 0)
  // Sleeved to the cuff, it starts inside the sleeve with no end of its own.
  const sleeved = arm3DWristMesh(shape, new Arm3DMotion(shape, false).restPose(shape.rest.s))
  assert.ok(sleeved.pos.length < m.pos.length)
})

test('the arm leans with the body as the figure\'s shader leans every layer: about its pivot, bending into it', () => {
  const lean = 0.05
  const body = { bodyPivotX: 300, bodyPivotY: 800, bodyRotationCosine: Math.cos(lean), bodyRotationSine: Math.sin(lean), bodyBendHeight: 0 }
  assert.deepEqual(arm3DOnBody([300, 800, 7], body), [300, 800, 7])
  const up = arm3DOnBody([300, 400, 7], body)
  assert.ok(Math.abs(up[0] - (300 + 400 * Math.sin(lean))) < 1e-9 && up[2] === 7)
  // Bending into it over 800 above the pivot, halfway up takes half the lean.
  const bent = arm3DOnBody([300, 400, 0], { ...body, bodyBendHeight: 800 })
  assert.ok(Math.abs(bent[0] - (300 + 400 * Math.sin(lean / 2))) < 1e-9)
})

test('held, the gesture layer laid under the arm is where the figure draws it, its own transform taken, then on her leaning body', () => {
  const roll = 0.004
  const layerTransform = new Float32Array([Math.cos(roll), Math.sin(roll), 0, -Math.sin(roll), Math.cos(roll), 0, 1.25, -0.75, 1])
  const rest = new Float32Array([300, 400, 340, 400, 300, 460])
  const deformed = new Float32Array([312.5, 401.25, 352.5, 401.25, 312.5, 461.25])
  const layer = { rest, deformed, layerTransform, indices: [0, 1, 2], source: { x: 280, y: 380, w: 100, h: 100 } }
  type HeldOf = (g: unknown) => { pos: Float32Array, near: number } | undefined
  const heldMesh = (Arm3DSide.prototype as unknown as { heldMesh: HeldOf }).heldMesh
  const drawn = arm3DLayerDrawn(deformed, layerTransform)
  const still = heldMesh.call({ body: null, heldPicture: Arm3DSide.prototype.heldPicture }, { near: 1, exact: 1, layer }) as { pos: Float32Array, toDrawn: number[] }
  assert.deepEqual(Array.from(still.pos), Array.from(drawn))
  // What lies there is mapped back to the layer's picture (the ground's cut and the upper arm's mark are taken through it).
  const t = still.toDrawn
  for (let i = 0; i < rest.length; i += 2) {
    assert.ok(Math.abs(t[0] * drawn[i] + t[1] * drawn[i + 1] + t[2] - rest[i]) < 1e-3)
    assert.ok(Math.abs(t[3] * drawn[i] + t[4] * drawn[i + 1] + t[5] - rest[i + 1]) < 1e-3)
  }
  const body = { bodyPivotX: 300, bodyPivotY: 800, bodyRotationCosine: Math.cos(0.05), bodyRotationSine: Math.sin(0.05), bodyBendHeight: 0, bodyLift: 2 }
  const leaning = heldMesh.call({ body, heldPicture: Arm3DSide.prototype.heldPicture }, { near: 1, exact: 1, layer })!
  for (let i = 0; i < rest.length; i += 2) {
    const q = arm3DOnBody([drawn[i], drawn[i + 1], 0], body)
    assert.equal(leaning.pos[i], Math.fround(q[0]))
    assert.equal(leaning.pos[i + 1], Math.fround(q[1]))
  }
  // Leaning, it is still mapped back from where it lies (on her body) to its picture.
  const lt = (leaning as unknown as { toDrawn: number[] }).toDrawn
  for (let i = 0; i < rest.length; i += 2) {
    assert.ok(Math.abs(lt[0] * leaning.pos[i] + lt[1] * leaning.pos[i + 1] + lt[2] - rest[i]) < 1e-3)
    assert.ok(Math.abs(lt[3] * leaning.pos[i] + lt[4] * leaning.pos[i + 1] + lt[5] - rest[i + 1]) < 1e-3)
  }
})

test('held, the gesture\'s drawing lies where the figure draws its layer: through the layer\'s own transform, in single precision', () => {
  // A rigid layer's transform as the renderer takes it (column-major): turned a little with her head, carried up by her breath.
  const roll = 0.004
  const m = new Float32Array([Math.cos(roll), Math.sin(roll), 0, -Math.sin(roll), Math.cos(roll), 0, 1.25, -0.75, 1])
  // (The third: where rounding each step to a float, as the shader is written, comes out otherwise than rounding once.)
  const deformed = new Float32Array([312.5, 401.25, 280.125, 655.5, 250.1, 550.43, 0, 0])
  const drawn = arm3DLayerDrawn(deformed, m)
  assert.equal(drawn.length, deformed.length)
  for (let i = 0; i < deformed.length; i += 2) {
    const x = deformed[i]
    const y = deformed[i + 1]
    // As the vertex shader (u_layer_transform * vec3(a_pos, 1)), each step rounded to a float.
    assert.equal(drawn[i], Math.fround(Math.fround(Math.fround(m[0] * x) + Math.fround(m[3] * y)) + m[6]))
    assert.equal(drawn[i + 1], Math.fround(Math.fround(Math.fround(m[1] * x) + Math.fround(m[4] * y)) + m[7]))
    // Not where it was deformed to before the transform: the roll and the breath move it.
    assert.ok(Math.abs(drawn[i] - (x * Math.cos(roll) - y * Math.sin(roll) + 1.25)) < 1e-3)
    assert.ok(Math.abs(drawn[i + 1] - (x * Math.sin(roll) + y * Math.cos(roll) - 0.75)) < 1e-3)
  }
  assert.ok(Math.max(...drawn.map((v, i) => Math.abs(v - deformed[i]))) > 1)
  assert.notEqual(drawn[5], Math.fround(m[1] * deformed[4] + m[4] * deformed[5] + m[7]))
  // The identity leaves it where it was deformed to.
  assert.deepEqual(arm3DLayerDrawn(deformed, new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1])), deformed)
})

test('held, the drawing laid over the arm is its upper arm and elbow: not the forearm, nor what lies in front', () => {
  // On a 400 × 400 layer, a model unit to a pixel: the upper arm straight down, the forearm out to the side; hair
  // drawn in front across the top.
  const small = { ...model, radius: Array.from({ length: 24 }, () => 20), raised: { shoulder: [100, 50, 0], elbow: [100, 250, 0], wrist: [300, 250, 0] } } as Anime25DArmModel
  const W = 400
  const H = 400
  const gesture = new Uint8ClampedArray(W * H * 4).fill(255)
  const portrait = new Uint8ClampedArray(W * H * 4)
  const front = new Uint8ClampedArray(W * H * 4)
  for (let y = 0; y < 20; y += 1) {
    for (let x = 0; x < W; x += 1) front[(y * W + x) * 4 + 3] = 255
  }
  // The body keeps the portrait's arm everywhere under the drawn one.
  const { over, beside } = arm3DUpperArmAlone(gesture, portrait, front, W, H, small, 1, new Float32Array(W * H).fill(1))
  const a = (x: number, y: number) => over[(y * W + x) * 4 + 3]
  assert.equal(a(100, 150), 255)
  assert.equal(a(110, 250), 255)
  assert.equal(a(250, 250), 0)
  assert.equal(a(300, 100), 0)
  assert.equal(a(100, 10), 0)
  // Beside the sleeve too, past the upper arm's width, but not along the forearm, however far out.
  const b = (x: number, y: number) => beside[(y * W + x) * 4 + 3]
  assert.equal(b(60, 290), 255)
  assert.equal(b(250, 250), 0)
  assert.equal(b(250, 350), 0)
  // A wave's forearm swings, so none of it is laid on; held still, it is, on into the heel of the hand (the
  // modelled hand is kept clear of it as it is drawn).
  assert.equal(arm3DUpperArmAlone(gesture, portrait, front, W, H, small, 1, new Float32Array(W * H)).fore, null)
  const fore = arm3DUpperArmAlone(gesture, portrait, front, W, H, small, 1, new Float32Array(W * H), true).fore!
  const f = (x: number, y: number) => fore[(y * W + x) * 4 + 3]
  assert.equal(f(200, 250), 255)
  assert.equal(f(300, 250), 255)
  assert.equal(f(100, 150), 0)
  assert.equal(b(100, 10), 0)
})

test('held still, the forearm laid on beside and over what lies in front comes to the drawing\'s own cover', () => {
  // As above, the forearm out to the side; in front of it, a soft-edged layer (half there, a quarter there) and a
  // gesture drawn half there over one of them.
  const small = { ...model, radius: Array.from({ length: 24 }, () => 20), raised: { shoulder: [100, 50, 0], elbow: [100, 250, 0], wrist: [300, 250, 0] } } as Anime25DArmModel
  const W = 400
  const H = 400
  const gesture = new Uint8ClampedArray(W * H * 4).fill(255)
  const front = new Uint8ClampedArray(W * H * 4)
  for (let y = 240; y < 260; y += 1) {
    for (let x = 0; x < W; x += 1) front[(y * W + x) * 4 + 3] = x < 220 ? 128 : x < 260 ? 64 : 0
  }
  for (let x = 240; x < 260; x += 1) gesture[(250 * W + x) * 4 + 3] = 128
  const { fore, foreFront } = arm3DUpperArmAlone(gesture, new Uint8ClampedArray(W * H * 4), front, W, H, small, 1, new Float32Array(W * H), true)
  // Laid one over the other (as drawn, all but held): together, the gesture's own alpha there, wherever the front is.
  const together = (x: number, y: number) => {
    const a = fore![(y * W + x) * 4 + 3] / 255
    return a + foreFront![(y * W + x) * 4 + 3] / 255 * (1 - a)
  }
  for (const [x, k] of [[200, 1], [230, 1], [250, 128 / 255], [280, 1]] as const) assert.ok(Math.abs(together(x, 250) - k) < 0.01, `${x}: ${together(x, 250)}`)
  // Clear of the front, `fore` alone.
  assert.equal(foreFront![(250 * W + 280) * 4 + 3], 0)
})

test('an arm counts as cut where its own drawing runs solid down its outer edge, not by its box or where it only comes to it', () => {
  // A left arm's box, x 40–140, y 300–700, and its drawing: solid at the edge over the rows given.
  const box = { rest: [40, 300, 40, 700, 140, 300, 140, 700] }
  const drawn = (from: number, to: number, inset = 0) => {
    const pixels = new Uint8ClampedArray(100 * 400 * 4)
    for (let y = 0; y < 400; y += 1) {
      for (let x = y >= from && y < to ? inset : 20; x < 80; x += 1) pixels[(y * 100 + x) * 4 + 3] = 255
    }
    return { pixels, width: 100, height: 400 }
  }
  const cut = (arm: ReturnType<typeof drawn>, out = -1, body = 40) => arm3DCutEdge([box], arm, [box, { rest: [body, 300, 700, 1000] }], out, 1000)
  assert.deepEqual(cut(drawn(0, 400)), [[0, 0], [0, 1]])
  assert.deepEqual(cut(drawn(200, 301, 2)), [[0, 0], [0, 1]])
  assert.deepEqual(cut(drawn(200, 300)), [])
  assert.deepEqual(cut(drawn(0, 400, 3)), [])
  // Straight as a cut one, but her body goes on past it: it ends inside the picture. (A layer's box is a few pixels wider.)
  assert.deepEqual(cut(drawn(0, 400), -1, 37), [[0, 0], [0, 1]])
  assert.deepEqual(cut(drawn(0, 400), -1, 36), [])
  // Its inner edge is never asked for: drawn to x 80 of 100, it is clear of the other side.
  assert.deepEqual(arm3DCutEdge([box], drawn(0, 400), [box], 1, 1000), [])
})

test('what the arm follows is where the figure draws it: a rigid layer through its own transform, the picture cut where that is drawn', () => {
  // A layer at the picture's right edge, rigid: turned a little and carried 1.25 right, 0.75 up with her head.
  const roll = 0.02
  const layerTransform = new Float32Array([Math.cos(roll), Math.sin(roll), 0, -Math.sin(roll), Math.cos(roll), 0, 1.25, -0.75, 1])
  const rest = new Float32Array([600, 300, 600, 900])
  const deformed = new Float32Array([600.5, 301, 600.5, 901])
  const edge = { rest, deformed, layerTransform }
  const drawn = arm3DLayerDrawn(deformed, layerTransform)
  assert.deepEqual(arm3DFollowedAt({ layer: edge, i: 1 }), [drawn[2], drawn[3]])
  // Gone from its rest to there (as the shoulder and a hand on the face follow theirs).
  assert.deepEqual(arm3DFollowedMoved({ layer: edge, i: 1 }), [drawn[2] - rest[2], drawn[3] - rest[3]])
  // The edge where its vertices are drawn, the farther out of the two (to the right; to the left, the farther left).
  assert.equal(arm3DCutSide([{ layer: edge, i: 0 }, { layer: edge, i: 1 }], 1), Math.max(drawn[0], drawn[2]))
  assert.equal(arm3DCutSide([{ layer: edge, i: 0 }, { layer: edge, i: 1 }], -1), Math.min(drawn[0], drawn[2]))
  // Not where it was deformed to: turned about the canvas's corner, far from it, it is drawn some pixels in.
  assert.ok(Math.abs(arm3DCutSide([{ layer: edge, i: 1 }], 1) - deformed[2]) > 10)
  // A layer that moves with the others (its transform the identity) is followed where it was deformed to, exactly.
  const coupled = { rest, deformed, layerTransform: new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1]) }
  assert.deepEqual(arm3DFollowedAt({ layer: coupled, i: 1 }), [deformed[2], deformed[3]])
  assert.deepEqual(arm3DFollowedMoved({ layer: coupled, i: 1 }), [0.5, 1])
  assert.equal(arm3DCutSide([{ layer: coupled, i: 0 }, { layer: coupled, i: 1 }], 1), 600.5)
  // In single precision step by step, as the layer is drawn (here where that comes out otherwise than rounding once).
  const breath = new Float32Array([Math.cos(0.004), Math.sin(0.004), 0, -Math.sin(0.004), Math.cos(0.004), 0, 1.25, -0.75, 1])
  const fine = { rest: new Float32Array([250, 550]), deformed: new Float32Array([250.1, 550.43]), layerTransform: breath }
  const once = arm3DLayerDrawn(fine.deformed, breath)
  assert.deepEqual(arm3DFollowedAt({ layer: fine, i: 0 }), [once[0], once[1]])
  assert.notEqual(once[1], Math.fround(breath[1] * fine.deformed[0] + breath[4] * fine.deformed[1] + breath[7]))
  // No side cut: none.
  assert.equal(arm3DCutSide([], 1), Infinity)
  assert.equal(arm3DCutSide([], -1), -Infinity)
})

test('what a modelled arm follows is worked out every frame, hidden or not, as a bust\'s drawn arm is while a gesture\'s is up', () => {
  // Her drawn arm (handwear) and her top both reach the picture's foot; each arm follows both, and nothing of a layer
  // up on her head.
  const layer = (role: string, frameOpacity: number) => {
    const source = { name: role, role, group: 'arm', x: 0, y: 0, w: 100, h: 100, depth: 1 }
    return {
      source, frameOpacity, shaderGlobalTransform: false, attachment: null, vertexBuffer: {}, localDynamic: true,
      deformationPlan: { cacheable: false }, secondaryDeformation: { source },
      rest: new Float32Array([10, 100]), deformed: new Float32Array([10, 100]), layerTransform: new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1]),
    }
  }
  const top = layer('topwear', 1)
  const arm = layer('handwear', 0)
  const unfollowed = layer('handwear', 0)
  const head = layer('headwear', 1)
  const all = [top, arm, unfollowed, head]
  type Layers = Parameters<typeof arm3DFollow>[0]
  const count = () => all.map((l) => (l as { followedByArms?: number }).followedByArms ?? 0)
  // Both arms follow them; one let go, the other still does.
  const left = arm3DFollow(all as unknown as Layers, [{ layer: top, i: 0 }, null, { layer: arm, i: 0 }])
  const right = arm3DFollow(all as unknown as Layers, [{ layer: arm, i: 0 }, { layer: top, i: 0 }])
  assert.deepEqual(count(), [2, 2, 0, 0])
  arm3DUnfollow(left)
  assert.deepEqual(count(), [1, 1, 0, 0])
  // Both hidden ones were last drawn 5 lower than they rest now: the followed one is worked out afresh each frame,
  // the other stays as it was.
  arm.deformed[1] = unfollowed.deformed[1] = 105
  const context = {
    anchors: { faceScale: 1 }, current: {}, time: 0, deformationPoint: { x: 0, y: 0 }, headJellyElement: null, headStretch: 0, jellyShift: { x: 0, y: 0 },
    secondaryDeformationFrame: { neckBottom: 30, neckFollowSpan: 10, shellActivation: 0, expression: {}, faceScale: 1, headRollAngle: 0, headRotationCosine: 1, headRotationSine: 0, bodyBendHeight: 0, bodyBreathOffset: 0, headBreathOffset: 0, specialHeadOffset: 0, torsoNeckOffsetX: 0 },
  }
  const work = { shaderOnlyLayers: 0, skippedVertices: 0, savedUploadBytes: 0, deformedLayers: 0, deformedVertices: 0 }
  type Args = Parameters<typeof deformLayers>
  deformLayers([top, arm, unfollowed] as unknown as Args[0], context as unknown as Args[1], 0, () => undefined, work as Args[4])
  assert.deepEqual([Array.from(arm.deformed), unfollowed.deformed[1], work.deformedLayers], [[10, 100], 105, 2])
  assert.equal((arm as { geometryDirty?: boolean }).geometryDirty, true)
  // What a followed layer is held on (its crop's host, kept fresh for it) is worked out with it, hidden or not.
  const host = { ...layer('topwear', 0), deformed: new Float32Array([10, 105]), attachmentDependents: [arm] }
  deformLayers([host] as unknown as Args[0], context as unknown as Args[1], 0, () => undefined, work as Args[4])
  assert.equal(host.deformed[1], 100)
  // Laid on what it rests on (`surfaceContact`), hidden or not: the followed one takes where that has it, the other not.
  type Settle = Parameters<typeof settleDependentLayers>
  const laid = (l: typeof arm) => ({ ...l, deformed: new Float32Array([10, 100]), surfaceContact: { samples: [null], weights: new Float32Array(1), point: { x: 0, y: 0 }, unconstrained: new Float32Array([10, 98]) } })
  const [laidArm, laidOther] = [laid(arm), laid(unfollowed)]
  settleDependentLayers([laidArm, laidOther] as unknown as Settle[0], {} as Settle[1], 0, {} as Settle[3])
  assert.deepEqual([laidArm.deformed[1], laidOther.deformed[1]], [98, 100])
  // Its foot cut by the picture's bottom along her top's (`cropBoundary`), hidden or not: her top lifted 3 there, the
  // followed arm's foot goes with it, the other's stays.
  const lifted = { deformed: new Float32Array([0, 97, 100, 97]) }
  const cropped = (l: typeof arm) => Object.assign(l, { cropBoundary: { host: lifted, edge: [0, 2], weights: new Float32Array([1]), ownEdge: [0], columns: new Uint16Array([0]), deltas: new Float32Array(1) } })
  arm.deformed[1] = unfollowed.deformed[1] = 100
  settleDependentLayers([cropped(arm), cropped(unfollowed)] as unknown as Settle[0], {} as Settle[1], 0, {} as Settle[3])
  assert.deepEqual([arm.deformed[1], unfollowed.deformed[1]], [97, 100])
  // One arm disposed of (twice over) counts itself out of what it followed, and only itself.
  const again = arm3DFollow(all as unknown as Layers, [{ layer: top, i: 0 }, { layer: arm, i: 0 }])
  const side = { following: right, given: [], gestures: [], bases: [], cloths: [], pieceBones: [], view: {} }
  Arm3DSide.prototype.dispose.call(side as unknown as Arm3DSide)
  assert.deepEqual([count(), side.following], [[1, 1, 0, 0], []])
  Arm3DSide.prototype.dispose.call(side as unknown as Arm3DSide)
  assert.deepEqual(count(), [1, 1, 0, 0])
  // No arm following it any more, a hidden layer is passed by again.
  arm3DUnfollow(again)
  assert.deepEqual(count(), [0, 0, 0, 0])
  arm.deformed[1] = 105
  deformLayers([arm] as unknown as Args[0], context as unknown as Args[1], 0, () => undefined, work as Args[4])
  assert.equal(arm.deformed[1], 105)
})

test('a rigid layer hidden this frame is carried all the same, so what follows it reads where it would be drawn now', () => {
  // Two rigid gesture layers alike, one shown and one hidden (as the gesture not in hand), under her head turned and
  // rolled, breathing: both carried alike, not the hidden one left where it was last drawn.
  const layer = (frameOpacity: number) => ({
    source: { name: 'arm-variant-wave-right', group: 'body', x: 500, y: 300, w: 100, h: 600, depth: 1 },
    frameOpacity, shaderGlobalTransform: true, attachment: null, vertexBuffer: null, deformationPlan: { cacheable: false },
    secondaryDeformation: {}, rest: new Float32Array(2), deformed: new Float32Array(2),
    layerTransform: new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1]),
  })
  const shown = layer(1)
  const hidden = layer(0)
  const context = {
    anchors: { neckPivot: { x: 300, y: 250 }, bodyPivot: { x: 300, y: 900 }, faceScale: 1, face: { cy: 150 } },
    current: { headYaw: 0.8, headPitch: 0.3 },
    secondaryDeformationFrame: { headRollAngle: 0.1, headRotationCosine: Math.cos(0.1), headRotationSine: Math.sin(0.1), bodyBendHeight: 0, bodyBreathOffset: 2, headBreathOffset: 1, specialHeadOffset: 0, torsoNeckOffsetX: 0 },
    headJellyElement: null, headStretch: 0, jellyShift: { x: 0, y: 0 },
  }
  type Args = Parameters<typeof deformLayers>
  deformLayers([shown, hidden] as unknown as Args[0], context as unknown as Args[1], 0, () => undefined, undefined)
  assert.notDeepEqual(Array.from(shown.layerTransform), [1, 0, 0, 0, 1, 0, 0, 0, 1])
  assert.deepEqual(Array.from(hidden.layerTransform), Array.from(shown.layerTransform))
})

test('ring fill gives each unwritten texel the nearest written one round its row, and empty rows the nearest row', () => {
  const w = 6
  const h = 3
  const px = new Uint8Array(w * h * 4)
  const put = (x: number, y: number, v: number) => px.set([v, v, v, 255], (y * w + x) * 4)
  put(0, 0, 10)
  put(3, 0, 200)
  put(5, 2, 50)
  ringFill(px, w, h)
  const at = (x: number, y: number) => px[(y * w + x) * 4]
  // Row 0: 5 is beside 0 across the seam.
  assert.deepEqual([0, 1, 2, 3, 4, 5].map((x) => at(x, 0)), [10, 10, 200, 200, 200, 10])
  // Row 1 has nothing: it takes the nearest row (0 before 2).
  assert.deepEqual([0, 1, 2, 3, 4, 5].map((x) => at(x, 1)), [10, 10, 200, 200, 200, 10])
  assert.ok([0, 1, 2, 3, 4, 5].every((x) => at(x, 2) === 50 && px[(2 * w + x) * 4 + 3] === 255))
})

test('ring fill with an inset takes its colour from inside the written run, past the outline at its edge', () => {
  const w = 12
  const px = new Uint8Array(w * 4)
  const put = (x: number, v: number) => px.set([v, v, v, 255], x * 4)
  // A run 2..7, outlined (20) at both ends with cloth (200) between, and a lone texel (10) with nothing further in.
  for (const [i, v] of [20, 200, 200, 200, 200, 20].entries()) put(2 + i, v)
  put(10, 10)
  ringFill(px, w, 1, 2)
  const at = (x: number) => px[x * 4]
  assert.deepEqual([1, 8, 9, 11].map(at), [200, 200, 10, 10])
  // Written texels stay as they were.
  assert.deepEqual([2, 3, 7, 10].map(at), [20, 200, 20, 10])
  // A run of three steps in by one at an inset of one.
  const three = new Uint8Array(5 * 4)
  for (const [i, v] of [20, 200, 200].entries()) three.set([v, v, v, 255], i * 4)
  ringFill(three, 5, 1, 1)
  assert.deepEqual([3, 4].map((x) => three[x * 4]), [200, 200])
})

test('the hand as it is now is carried back onto the drawn one by one turn, scale and shift', () => {
  const drawn: V3[] = [[100, 200, 0], [130, 190, 3], [120, 160, -2], [90, 170, 1]]
  // Turned 30°, half again as large, moved: as a swaying body carries the held hand.
  const c = Math.cos(Math.PI / 6)
  const s = Math.sin(Math.PI / 6)
  const now = drawn.map(([x, y, z]): V3 => [1.5 * (c * x - s * y) + 40, 1.5 * (s * x + c * y) - 25, z])
  const fit = similarity2D(now, drawn)
  assert.ok(fit)
  const [r0, r1] = fit
  now.forEach(([x, y], i) => {
    assert.ok(Math.abs(r0[0] * x + r0[1] * y + r0[2] - drawn[i][0]) < 1e-9)
    assert.ok(Math.abs(r1[0] * x + r1[1] * y + r1[2] - drawn[i][1]) < 1e-9)
  })
  assert.equal(similarity2D([[1, 1, 0], [1, 1, 0]], drawn), null)
})

test('an affine fit carries a mesh as the figure draws it back to where it was drawn', () => {
  // Drawn at these points; this frame scaled, sheared a little and moved, as a breathing, leaning body does.
  const drawn = [100, 200, 300, 220, 140, 500, 320, 480, 210, 350]
  const now = drawn.map((v, i) => (i % 2 === 0 ? 1.02 * v + 0.03 * drawn[i + 1] + 7 : 0.98 * v - 0.01 * drawn[i - 1] - 4))
  const fit = affineFit(now, drawn)
  assert.ok(fit)
  for (let i = 0; i < drawn.length; i += 2) {
    assert.ok(Math.abs(fit[0] * now[i] + fit[1] * now[i + 1] + fit[2] - drawn[i]) < 1e-6)
    assert.ok(Math.abs(fit[3] * now[i] + fit[4] * now[i + 1] + fit[5] - drawn[i + 1]) < 1e-6)
  }
  // All on one line: no fit.
  assert.equal(affineFit([0, 0, 1, 1, 2, 2], [0, 0, 1, 1, 2, 2]), null)
})

test('the sleeve\'s line is let go over a moment as the hand lifts, however fast, and back only at hanging', () => {
  // Hanging: held off.
  assert.equal(sleeveLineHeldOff(1, 1, 1 / 60), 1)
  // The hand gone at once: still mostly held off a frame later, gone within a fifth of a second.
  let held = 1
  held = sleeveLineHeldOff(held, 0, 1 / 60)
  assert.ok(held > 0.9)
  for (let i = 0; i < 12; i += 1) held = sleeveLineHeldOff(held, 0, 1 / 60)
  assert.equal(held, 0)
  // Coming back down: none until the hand is all but at hanging.
  assert.equal(sleeveLineHeldOff(0, 0.6, 1 / 60), 0)
  assert.ok(sleeveLineHeldOff(0, 0.95, 1 / 60) > 0.5)
})

const stanceOf = (du: V3, df: V3, hanging = 0): Arm3DStance => ({ du, df, upper: 300, fore: 280, hand: hand.map(([x, y]) => [x - hand[0]![0], y - hand[0]![1], 0] as V3), handRest: hanging, hanging })
function unit(v: V3): V3 {
  const l = Math.hypot(v[0], v[1], v[2])
  return [v[0] / l, v[1] / l, v[2] / l]
}
const angle = (a: V3, b: V3) => Math.acos(Math.max(-1, Math.min(1, a[0] * b[0] + a[1] * b[1] + a[2] * b[2])))

test('an aim gives the two bones that reach it, and the bones give the aim back', () => {
  for (const side of [-1, 1]) {
    for (const aim of [{ out: 0.5, up: 0.4, forward: 0.2, swivel: 0 }, { out: 0.1, up: -0.6, forward: 0.5, swivel: 0.7 }, { out: -0.2, up: 0.3, forward: 0.6, swivel: -0.4 }]) {
      const { du, df } = arm3DAimBones(aim, side, 230, 280)
      const wrist: V3 = [du[0] * 230 + df[0] * 280, du[1] * 230 + df[1] * 280, du[2] * 230 + df[2] * 280]
      assert.ok(Math.hypot(wrist[0] - aim.out * side * 510, wrist[1] + aim.up * 510, wrist[2] - aim.forward * 510) < 1e-6)
      const back = arm3DAimOf(du, df, side, 230, 280)
      for (const k of ['out', 'up', 'forward', 'swivel'] as const) assert.ok(Math.abs(back[k] - aim[k]) < 1e-6, `${k}: ${back[k]} against ${aim[k]}`)
    }
  }
  // Past the arm's reach it goes straight toward the aim, as far as it reaches.
  const far = arm3DAimBones({ out: 2, up: 0, forward: 0 }, 1, 230, 280)
  assert.ok(angle(far.du, [1, 0, 0]) < 0.1 && angle(far.df, [1, 0, 0]) < 0.1)
  // At ease the elbow falls down and a little back, not toward the viewer.
  const eased = arm3DAimBones({ out: 0.5, up: 0, forward: 0.3 }, 1, 230, 280)
  assert.ok(eased.du[1] > 0 && eased.du[2] < eased.df[2])
})

test('a hand reached toward the viewer grows, and turns in the picture as its forearm is seen to turn', () => {
  const drawn = hand.map(([x, y]) => [x - hand[0]![0], y - hand[0]![1], 0] as V3)
  const size = (h: V3[]) => Math.hypot(h[1]![0], h[1]![1])
  const same = arm3DAimHand(drawn, [0, -1, 0], [0, -1, 0], 0, 0)
  assert.ok(Math.abs(size(same.hand) - size(drawn)) < 1e-9 && same.turned === 0)
  const nearer = arm3DAimHand(drawn, [0, -1, 0], [0, -1, 0], 0.6, 0)
  assert.ok(size(nearer.hand) > size(drawn) * 1.15)
  const side = arm3DAimHand(drawn, [0, -1, 0], [1, 0, 0], 0, 0)
  assert.ok(Math.abs(Math.abs(side.turned) - Math.PI / 2) < 1e-9)
  // Pointed at the viewer the forearm shows no turn to follow: the hand stays as drawn.
  const at = arm3DAimHand(drawn, [0, -1, 0], unit([0.05, 0, 1]), 0, 0)
  assert.ok(Math.hypot(at.hand[1]![0] - drawn[1]![0], at.hand[1]![1] - drawn[1]![1]) < 1e-9)
})

test('a gesture held off where it is drawn is where the aim that far off puts it, and hangs where it hung', () => {
  const [upper, fore] = [300, 280]
  const bones = arm3DAimBones({ out: 0.25, up: 0.3, forward: 0.35 }, -1, upper, fore)
  const drawn = stanceOf(bones.du, bones.df)
  const at = arm3DAimOf(bones.du, bones.df, -1, upper, fore)
  const off = { out: 0.1, up: -0.08, forward: 0.05, swivel: 0.2 }
  const held = arm3DHeldOff(off, bones, -1, upper, fore)!
  for (const k of ['out', 'up', 'forward', 'swivel'] as const) assert.ok(Math.abs(held.aim[k] - at[k] - off[k]) < 1e-12, k)
  const wanted = arm3DAimBones(held.aim, -1, upper, fore)
  for (const modelled of [false, true]) {
    const now = arm3DHeldStance(drawn, held, modelled)
    assert.ok(angle(now.du, wanted.du) < 1e-6 && angle(now.df, wanted.df) < 1e-6)
    const depth = ((wanted.du[2] - bones.du[2]) * upper + (wanted.df[2] - bones.df[2]) * fore) / (upper + fore)
    const aimed = modelled ? arm3DCarryHand(drawn.hand, bones.df, wanted.df, depth) : arm3DAimHand(drawn.hand, bones.df, wanted.df, depth, 0).hand
    for (const [i, q] of now.hand.entries()) assert.ok(Math.hypot(q[0] - aimed[i]![0], q[1] - aimed[i]![1], q[2] - aimed[i]![2]) < 1e-6)
    // Hanging it is not moved at all; on its way up, by so much and no jump.
    const hung = stanceOf(unit([-0.1, 1, 0]), unit([-0.05, 1, 0]), 1)
    assert.equal(arm3DHeldStance(hung, held, modelled), hung)
    let last = arm3DHeldStance({ ...drawn, hanging: 1 }, held, modelled)
    for (let i = 1; i <= 60; i += 1) {
      const next = arm3DHeldStance({ ...drawn, hanging: 1 - i / 60 }, held, modelled)
      assert.ok(angle(last.du, next.du) < 0.02 && angle(last.df, next.df) < 0.02)
      last = next
    }
  }
})

test('what a gesture draws under its arm fades as the arm is put off it, a little each frame, and only back in for one left to its gestures', () => {
  // [before, the elbow, put, dt] → after; hanging at (0, 100), drawn at (50, 100), of an upper arm of 100.
  const cases = [
    [0, [25, 100, 40], true, 0.01, 0],
    [0, [25, 105, 40], true, 0.01, 0],
    [0, [25, 107, 40], true, 0.01, 0.1],
    [0.45, [25, 105, 0], true, 0.01, 0.55],
    [0.45, [25, 103, 0], true, 0.01, 0.35],
    [0.95, [-30, 100, 0], true, 0.02, 1],
    [0.45, [60, 140, 0], false, 0.01, 0.45],
    [0.45, [40, 100, 0], false, 0.01, 0.35],
    [0.05, [0, 100, 0], false, 0.01, 0],
    [0, [60, 140, 0], false, 0.01, 0],
  ] as const
  for (const [before, e, put, dt, after] of cases) assert.ok(Math.abs(arm3DBared(before, [...e], [0, 100, 9], [50, 100, -9], 100, put, dt) - after) < 1e-9, `${before} ${e} ${put}`)
})

test('what a gesture keeps of the hanging sleeve hangs with the arm, sewn to the shoulder, and lies as drawn once that is raised', () => {
  // The body leans: a turn and a shift. [share] → where each point is drawn.
  const placed = (x: number, y: number) => [x * Math.cos(0.1) - y * Math.sin(0.1) + 30, x * Math.sin(0.1) + y * Math.cos(0.1) - 5] as const
  const rest = [100, 90, 100, 120, 110, 160, 90, 200, 105, 215, 100, 280]
  const cases: Array<[number, number[][]]> = [
    [1, [[120.515, 94.534], [113.829, 123.861], [113.941, 165.663], [85.188, 201.107], [97.674, 218.54], [82.906, 281.818]]],
    [0.4, [[120.515, 94.534], [116.044, 124.175], [119.663, 165.375], [93.825, 202.234], [106.876, 219.061], [94.091, 282.878]]],
    [0, [[120.515, 94.534], [117.52, 124.384], [123.477, 165.182], [99.584, 202.986], [113.011, 219.408], [101.547, 283.585]]],
  ]
  for (const [share, at] of cases) {
    const to = new Float32Array(rest.length)
    arm3DHungSleeve(rest, to, { s: [100, 100, 0], e: [100, 200, 5], w: [90, 300, 9] }, { s: [118, 104, 0], e: [95, 203, 5], w: [70, 300, 9] }, share, placed)
    at.forEach(([x, y], i) => {
      const q = placed(to[i * 2], to[i * 2 + 1])
      assert.ok(Math.abs(q[0] - x) < 2e-3 && Math.abs(q[1] - y) < 2e-3, `${share} ${i}: ${q}`)
    })
  }
})

test('a held forearm\'s cut goes with its own bone, and knows which side of the elbow is the upper arm\'s', () => {
  const near = (got: readonly number[], want: readonly number[]) => want.forEach((x, i) => assert.ok(Math.abs(got[i] - x) < 1e-9, `${got}`))
  near(arm3DBoneCarry([95, 203, 5], [70, 300, 9], [100, 200, 5], [180, 110, 9]), [-1.069364161849711, -0.5491329479768786, 90.11560693641617, 469.2485549132948])
  const [x, y, c] = arm3DUpperSide({ s: [60, 90, 0], e: [100, 200, 5], w: [180, 110, 9] })
  near([x, y, c], [-0.9822046873332094, -0.18781361021148693, 135.78319077561835])
  // Over 0 along the upper arm, under along the forearm; folded onto itself, neither.
  assert.ok(x * 80 + y * 145 + c > 8 && x * 140 + y * 155 + c < -8)
  near(arm3DUpperSide({ s: [100, 100, 0], e: [100, 200, 5], w: [100, 150, 9] }), [0, 0, 0])
})

test('a bust\'s cuff ends point on point with its sleeve, a standing figure\'s as its hand is turned', () => {
  const ends = (d: Arm3DShape, pose: Arm3DPose) => {
    const { pos, uv } = arm3DSleeveMesh(d, pose, 0, 1)
    const at = (v: number) => {
      const row: number[][] = []
      for (let i = 0; i < uv.length / 2; i += 1) {
        if (Math.abs(uv[i * 2 + 1] - v) < 1e-6 && uv[i * 2] <= 1) row[Math.round(uv[i * 2] * ARM3D_AROUND)] = [pos[i * 3], pos[i * 3 + 1], pos[i * 3 + 2]]
      }
      assert.equal(row.length, ARM3D_AROUND + 1)
      return row
    }
    const [sleeve, face] = [at(1), at(1.02)]
    return Math.max(...sleeve.map((p, j) => Math.hypot(p[0] - face[j][0], p[1] - face[j][1], p[2] - face[j][2])))
  }
  const bust = arm3DShape(model, 100, 50)
  const raised = new Arm3DMotion(bust, false).keyPose(1, bust.rest.s)
  for (const [x, y, z] of [[0, 0, 0], [60, 30, 0], [-40, 90, 80], [10, 150, -60]]) {
    const pose: Arm3DPose = { ...raised, w: [raised.w[0] + x, raised.w[1] + y, raised.w[2] + z] }
    assert.ok(ends(bust, pose) < 1e-6, `${ends(bust, pose)}`)
    assert.ok(ends({ ...bust, restFore: bust.fore }, pose) > 1)
  }
})

test('how far a bust\'s arm is from its drawing: the hand by how it is held, the forearm by its angle to the hand', () => {
  const shape = arm3DShape(model, 100, 50)
  const raised = new Arm3DMotion(shape, false).keyPose(1, shape.rest.s)
  const about = (th: number) => ([x, y, z]: V3): V3 => [Math.cos(th) * x - Math.sin(th) * y, Math.sin(th) * x + Math.cos(th) * y, z]
  const away = (pose: Arm3DPose, exact: number, hanging = 0) => arm3DAway(shape, raised.hand, pose, exact, hanging).map(x => Math.round(x * 1e9) / 1e9)
  assert.deepEqual(away(raised, 1), [0, 0])
  assert.deepEqual(away(raised, 0), [1, 0], 'as drawn, though not where it was')
  // Turned whole on the picture it is still as drawn; its forearm turned by itself, not.
  const whole = about(1.2)
  assert.deepEqual(away({ s: whole(raised.s), e: whole(raised.e), w: whole(raised.w), hand: raised.hand.map(whole) }, 0), [1, 0])
  const fore = about(1.2)([raised.w[0] - raised.e[0], raised.w[1] - raised.e[1], raised.w[2] - raised.e[2]])
  assert.deepEqual(away({ ...raised, w: [raised.e[0] + fore[0], raised.e[1] + fore[1], raised.e[2] + fore[2]] }, 0), [1, 1])
  assert.deepEqual(arm3DAway({ ...shape, restFore: shape.fore }, raised.hand, raised, 0, 0), [0, 0], 'a standing figure\'s')
  assert.deepEqual(away(raised, 0, 0.5), [1, 1], 'on its way down, its forearm at the drawn angle by chance')
  assert.deepEqual(away(raised, 0, 1), [0, 0], 'hanging, it wears its picture as ever')
})

test('a bust\'s held arm is cut where its gesture draws none and what is under it shows the same, and past the drawing as at its edge', () => {
  const picture = (f: (x: number, y: number) => number[]) => new Uint8ClampedArray(Array.from({ length: 100 }, (_, i) => f(i % 10, Math.floor(i / 10))).flat())
  // Ten pixels a side over a box of twenty at (100, 200): the gesture's left half drawn, no body top right, the portrait another colour low down.
  const gesture = picture((x) => [90, 90, 90, x < 5 ? 255 : x === 5 ? 60 : 0])
  const body = picture((x, y) => [200, 180, 160, y < 3 && x > 7 ? 0 : 255])
  const portrait = picture((_, y) => [y > 7 ? 170 : 200, 180, 160, 255])
  // Two pixels wide, twenty high: down its left side its line runs down, on the right it comes in halfway.
  const ground = { pixels: new Uint8ClampedArray(Array.from({ length: 20 }, (_, y) => [10, 20, 0, 255, 30, y < 10 ? 5 : 40, 0, 255]).flat()), rect: { x: 104, y: 203, w: 2, h: 20 } }
  const cut = (forearm: { e: number[]; w: number[] } | null) => {
    const steps = arm3DHeldClipSteps(ground, { pixels: gesture, width: 10, height: 10 }, { x: 100, y: 200, w: 20, h: 20 }, body, new Uint8ClampedArray(400), portrait, forearm)
    let at = steps.next()
    while (!at.done) at = steps.next()
    return at.value!
  }
  const held = cut({ e: [110, 200], w: [110, 220] })
  assert.deepEqual(held.rect, { x: 20, y: 120, w: 180, h: 180 })
  const at = ({ pixels, rect }: typeof held, x: number, y: number) => [...pixels.slice(((y - rect.y) * rect.w + x - rect.x) * 4, ((y - rect.y) * rect.w + x - rect.x) * 4 + 3)]
  const places = [[104, 203], [105, 203], [90, 260], [20, 203], [116, 210], [111, 210], [102, 210], [118, 202], [116, 217], [116, 200], [130, 210], [105, 222], [105, 223], [104, 215]]
  const cuts = [[10, 20, 0], [30, 5, 0], [10, 20, 0], [0, 0, 0], [30, 5, 255], [30, 5, 168], [10, 20, 0], [30, 5, 0], [30, 40, 244], [30, 5, 0], [30, 5, 255], [30, 40, 0], [65, 5, 0], [10, 20, 0]]
  places.forEach(([x, y], i) => assert.deepEqual(at(held, x, y), cuts[i], `${x} ${y}`))
  // A forearm that swings off its drawing is not.
  const swung = cut(null)
  places.forEach(([x, y], i) => assert.deepEqual(at(swung, x, y), [cuts[i][0], cuts[i][1], 0], `${x} ${y}`))
  // The body's picture, in the coverage of what is under the arm.
  const on = new Uint8ClampedArray(64)
  on[3] = 200
  arm3DBodyOver(on, { x: 0, y: 0, w: 4, h: 4 }, new Uint8ClampedArray([0, 0, 0, 90, 0, 0, 0, 180, 0, 0, 0, 0, 0, 0, 0, 0]), { width: 2, height: 2 }, { x: 1, y: 0, w: 2, h: 4 })
  assert.deepEqual([...on].filter((_, i) => i % 4 === 3), [200, 90, 180, 0, 0, 90, 180, 0, 0, 0, 0, 0, 0, 0, 0, 0])
})

test('a held arm is cut away under an elbow drawn a few pixels off the picture\'s foot, and has no outline along that foot', () => {
  const page = installPaintPage()
  try {
    const cut = (...rings: Array<Array<[number, number]>>) => arm3DGroundClip(rings, [30, 20], [30, 60], [30, 20], 40, 6, rect => new Uint8ClampedArray(rect.w * rect.h * 4))!
    const clip = (elbow: number) => cut([[0, 0], [20, 0], [20, elbow], [40, elbow], [40, 0], [60, 0], [60, 80], [0, 80]])
    const { pixels, rect } = clip(73)
    const at = (x: number, y: number) => [...pixels.slice((y * rect.w + x) * 4, (y * rect.w + x) * 4 + 2)]
    assert.deepEqual(rect, { x: 0, y: 0, w: 60, h: 80 })
    assert.ok(at(30, 79)[0] > 200, `${at(30, 79)}`)
    assert.deepEqual(at(30, 60), [0, 0], 'the arm itself')
    for (let y = 60; y < 80; y += 1) assert.deepEqual(at(6, y), [255, 0], `beside it, ${y}`)
    // Down to the foot, the elbow has no ground under it.
    const whole = clip(80).pixels
    for (let y = 60; y < 80; y += 1) assert.equal(whole[(y * 60 + 30) * 4], 0, `${y}`)
    // What comes to the foot aslant keeps its slant, coming in as going out.
    const slant: Array<[number, number]> = [[0, 0], [10, 0], [50, 80], [0, 80]]
    const out = cut(slant)
    assert.ok(out.pixels[(60 * out.rect.w + 33) * 4] > 200)
    assert.deepEqual(cut(slant.toReversed()).pixels, out.pixels, 'whichever way round it is drawn')
    const into = cut([[0, 0], [50, 0], [10, 80], [0, 80]])
    assert.deepEqual([...into.pixels.slice((75 * into.rect.w + 17) * 4, (75 * into.rect.w + 17) * 4 + 2)], [0, 0])
    // A nick at the foot, its outline as wide as it, is no dark speck.
    const nicked = cut([[0, 0], [20, 0], [20, 80], [0, 80]], [[34, 70], [42, 80], [34, 80]], [[70, 0], [80, 0], [80, 80], [70, 80]]).pixels
    for (let y = 60; y < 80; y += 1) {
      for (let x = 32; x < 46; x += 1) assert.deepEqual([...nicked.slice((y * 80 + x) * 4, (y * 80 + x) * 4 + 2)], [0, 0], `${x} ${y}`)
    }
  } finally {
    page.restore()
  }
})

test('a gesture held nowhere else is as drawn, and one written wrong or too far is none or as far as it may be', () => {
  const bones = arm3DAimBones({ out: 0.25, up: 0.3, forward: 0.35 }, 1, 300, 280)
  const of = (off: unknown) => arm3DHeldOff(off as Parameters<typeof arm3DHeldOff>[0], bones, 1, 300, 280)
  for (const off of [undefined, null, 'x', {}, { out: 0, up: 0 }, { out: 0, up: 0, forward: 0, swivel: 0 }, { out: 0.1 }, { out: 0.1, up: '0' }, { out: 0.1, up: 0, forward: null }]) assert.equal(of(off), null, JSON.stringify(off))
  const at = arm3DAimOf(bones.du, bones.df, 1, 300, 280)
  const far = of({ out: 3, up: -3, swivel: 9 })!.aim
  assert.ok(Math.abs(far.out - at.out - 0.25) < 1e-12 && Math.abs(far.up - at.up + 0.25) < 1e-12 && far.forward === at.forward && Math.abs(far.swivel - at.swivel - 0.5) < 1e-12)
})

test('wanted elsewhere, the arm goes from where it is without a jump, and arrived is exactly what is wanted', () => {
  const transit = new Arm3DTransit()
  const a = stanceOf(unit([-0.9, -0.3, 0.2]), unit([0, -1, 0.2]))
  const b = stanceOf(unit([-0.4, 0.6, 0.5]), unit([0.7, -0.5, 0.5]))
  assert.equal(transit.pose(a, 1 / 60), a)
  assert.ok(transit.idle)
  transit.retarget(b)
  let last = a
  let most = 0
  let arrived = -1
  for (let i = 0; i < 240; i += 1) {
    const now = transit.pose(b, 1 / 60)
    most = Math.max(most, angle(last.du, now.du), angle(last.df, now.df), Math.hypot(now.hand[1]![0] - last.hand[1]![0], now.hand[1]![1] - last.hand[1]![1]) / 100)
    last = now
    if (now === b && arrived < 0) arrived = i
  }
  // No frame turns a bone more than a fast arm would (a jump would be the whole way at once: over a radian).
  assert.ok(most < 0.2, `${most}`)
  assert.ok(arrived > 12 && arrived < 150, `${arrived}`)
  assert.ok(transit.idle)
})

test('caught on the way to one gesture and wanted at another, it turns there from mid-air, never back through hanging', () => {
  const transit = new Arm3DTransit()
  const down = stanceOf(unit([-0.1, 1, 0]), unit([-0.05, 1, 0]), 1)
  const a = stanceOf(unit([-0.9, -0.3, 0.2]), unit([-0.2, -1, 0.2]))
  const b = stanceOf(unit([-0.8, 0.2, 0.3]), unit([0.6, -0.7, 0.4]))
  transit.pose(down, 1 / 60)
  transit.retarget(a)
  for (let i = 0; i < 12; i += 1) transit.pose(a, 1 / 60)
  const caught = transit.pose(a, 1 / 60)
  transit.retarget(b)
  const first = transit.pose(b, 1 / 60)
  assert.ok(angle(caught.du, first.du) < 0.25 && angle(caught.df, first.df) < 0.35)
  let lowest = 0
  for (let i = 0; i < 200; i += 1) lowest = Math.max(lowest, transit.pose(b, 1 / 60).df[1])
  assert.ok(lowest < Math.max(caught.df[1], b.df[1]) + 0.15, `${lowest}`)
  assert.equal(transit.pose(b, 1 / 60), b)
})

test('from raised straight up to hanging the arm comes down in front of the body, not through it', () => {
  const transit = new Arm3DTransit()
  const up = stanceOf([0, -1, 0], [0, -1, 0])
  const down = stanceOf([0, 1, 0], [0, 1, 0], 1)
  transit.pose(up, 1 / 60)
  transit.retarget(down)
  let back = 0
  let front = 0
  for (let i = 0; i < 200; i += 1) {
    const now = transit.pose(down, 1 / 60)
    // Until it is nearly down; there it may swing a little past hanging before it settles.
    if (now.du[1] < 0.9) back = Math.min(back, now.du[2])
    if (now.df[1] < 0.9) back = Math.min(back, now.df[2])
    front = Math.max(front, now.df[2])
  }
  assert.ok(back >= 0 && front > 0.3, `${back} ${front}`)
})

test('a change between gestures of unlike upper arms takes the length across too, no step in it', () => {
  const transit = new Arm3DTransit()
  const a = { ...stanceOf(unit([0.2, 1, 0]), unit([0.9, -0.3, 0.2])), upper: 300 }
  const b = { ...stanceOf(unit([0.6, 0.7, 0.1]), unit([0.1, -1, 0.3])), upper: 340 }
  transit.pose(a, 1 / 60)
  transit.retarget(b)
  let last = 300
  for (let i = 0; i < 240; i += 1) {
    const now = transit.pose(b, 1 / 60).upper
    assert.ok(Math.abs(now - last) < 6, `frame ${i}: ${last} to ${now}`)
    last = now
  }
  assert.equal(last, 340)
})

test('a rise slows into the gesture: the hand is nearly still as it arrives, not stopped from speed', () => {
  const motion = new Arm3DMotion(shape, false)
  const anchor = shape.rest.s
  let t = run(motion, 0, 0.1)
  motion.wanted = true
  let before = motion.pose(anchor).w
  let fastest = 0
  let last = -1
  for (let i = 0; i < 600 && motion.progress < 1; i += 1) {
    motion.step((t += 1 / 60))
    const w = motion.pose(anchor).w
    const moved = Math.hypot(w[0] - before[0], w[1] - before[1])
    fastest = Math.max(fastest, moved)
    if (last < 0 && motion.progress > 0.98) last = moved
    before = w
  }
  assert.ok(fastest > 5, `${fastest}`)
  assert.ok(last >= 0 && last < 0.12 * fastest, `${last} of ${fastest}`)
})

test('a cuff measured where it hangs is closed in to the wrist by rows of its own; another keeps its end as it was', () => {
  const motion = new Arm3DMotion(shape, false)
  const raised = motion.restPose(shape.rest.s)
  const vs = (d: typeof shape) => arm3DSleeveMesh(d, raised, 0, 2).uv.filter((_, i) => i % 2 === 1)
  const plain = vs(shape)
  assert.ok(Math.max(...plain) <= 1.05 + 1e-6)
  const lined = vs({ ...shape, restCuff: 1.1, cuffFrom: 0.8, restFore: 280 })
  assert.ok(Math.abs(Math.max(...lined) - 1.1) < 1e-6)
  assert.ok(lined.some((v) => Math.abs(v - 1.06) < 1e-6))
})

test('an arm of one look has the next gesture\'s hand soon after it leaves, long before its bones are there', () => {
  const far = (s: Arm3DStance) => Math.hypot(...s.hand[1]!)
  const at = (inTime: boolean) => {
    const transit = new Arm3DTransit()
    transit.handInTime = inTime
    const a = stanceOf(unit([-0.1, 1, 0]), unit([-0.05, 1, 0]))
    const b = { ...stanceOf(unit([-0.4, 0.6, 0.5]), unit([0.7, -0.5, 0.5])), hand: a.hand.map((q) => [q[0] * 2, q[1] * 2, 0] as V3) }
    transit.pose(a, 1 / 60)
    transit.retarget(b)
    let now = a
    for (let i = 0; i < 20; i += 1) now = transit.pose(b, 1 / 60)
    assert.ok(!transit.idle)
    return far(now) / far(a)
  }
  assert.ok(Math.abs(at(true) - 2) < 0.02, `${at(true)}`)
  assert.ok(at(false) < 1.95, `${at(false)}`)
})

test('a cuff\'s last rows lose the drawn mouth and keep its trim', () => {
  const w = 2
  const h = 50
  const px = new Uint8Array(w * h * 4)
  for (let y = 0; y < h; y += 1) { for (let x = 0; x < w; x += 1) px.set([248, 231, 224, 255], (y * w + x) * 4)
}
  // The mouth's shadow and a gold trim in the last rows of column 0; column 1 all cloth.
  px.set([214, 198, 199, 255], (46 * w) * 4)
  px.set([200, 160, 90, 255], (48 * w) * 4)
  clothCuffMouth(px, w, h)
  assert.deepEqual([...px.slice(46 * w * 4, 46 * w * 4 + 3)], [248, 231, 224])
  assert.deepEqual([...px.slice(48 * w * 4, 48 * w * 4 + 3)], [200, 160, 90])
  assert.deepEqual([...px.slice((46 * w + 1) * 4, (46 * w + 1) * 4 + 3)], [248, 231, 224])
})

test('under a short sleeve the raised arm\'s elbow wears the rows past the sleeve\'s end; hanging, and any other arm, the rows it had', () => {
  const motion = new Arm3DMotion(shape, false)
  const raised = motion.restPose(shape.rest.s)
  const vs = (d: typeof shape, rest: number) => arm3DSleeveMesh(d, raised, rest, 2).uv.filter((_, i) => i % 2 === 1)
  const short = { ...shape, shortSleeve: 0.58 }
  // Raised: nothing of the arm from the elbow's rows back to the sleeve's end but the upper arm's own tube.
  const plain = vs(shape, 0)
  const bare = vs(short, 0)
  assert.equal(bare.length, plain.length)
  const upper = (ARM3D_RINGS / 2 + 1) * (ARM3D_AROUND + 1)
  assert.deepEqual(bare.slice(0, upper), plain.slice(0, upper))
  assert.ok(plain.slice(upper).some((v) => v < 0.62))
  assert.ok(bare.slice(upper).every((v) => v >= 0.63 - 1e-9), `${Math.min(...bare.slice(upper))}`)
  // Hanging it is the same arm as with no short sleeve.
  assert.deepEqual(vs(short, 1), vs(shape, 1))
})

test('under a short sleeve a bent elbow part raised stays in the bare rows; straight, its rows come back with the arm', () => {
  const motion = new Arm3DMotion(shape, false)
  const raised = motion.restPose(shape.rest.s)
  const short = { ...shape, shortSleeve: 0.58 }
  const { s, e, w } = raised
  const fore = Math.hypot(w[0] - e[0], w[1] - e[1], w[2] - e[2])
  const up = [e[0] - s[0], e[1] - s[1], e[2] - s[2]]
  const l = Math.hypot(...up)
  const straight = { ...raised, w: [e[0] + up[0] / l * fore, e[1] + up[1] / l * fore, e[2] + up[2] / l * fore] as V3 }
  const bent = { ...raised, w: [e[0] - up[1] / l * fore, e[1] + up[0] / l * fore, e[2]] as V3 }
  // The forearm tube's first ring: its row where the hem hangs over it.
  const first = (pose: typeof raised, rest: number) => arm3DSleeveMesh(short, pose, rest, 2).uv[2 * (ARM3D_RINGS / 2 + 1) * (ARM3D_AROUND + 1) + 1]
  assert.ok(Math.abs(first(straight, 0.5) - (0.63 + (0.5 - 0.63) * 0.5)) < 1e-9, `${first(straight, 0.5)}`)
  assert.ok(Math.abs(first(bent, 0.5) - (0.63 + (0.5 - 0.63) * 0.5 ** 4)) < 1e-9, `${first(bent, 0.5)}`)
  // Hanging, bent or not, the rows it had.
  assert.equal(first(bent, 1), 0.5)
  assert.equal(first(straight, 1), 0.5)
})

test('a short sleeve drawn wider than the arm is that much wider round the raised upper arm, closed on the arm at the elbow; hanging it is the arm', () => {
  const motion = new Arm3DMotion(shape, false)
  const pose = motion.restPose(shape.rest.s)
  const wide = { ...shape, shortSleeve: 0.58, drawnRadius: shape.radius.map((r) => r * 2) }
  const narrow = { ...shape, shortSleeve: 0.58 }
  const upper = (ARM3D_RINGS / 2 + 1) * (ARM3D_AROUND + 1) * 3
  const ring = (ARM3D_AROUND + 1) * 3
  const a = arm3DSleeveMesh(wide, pose, 0, 2).pos
  const b = arm3DSleeveMesh(narrow, pose, 0, 2).pos
  assert.equal(a.length, b.length)
  assert.notDeepEqual([...a.slice(0, upper - ring)], [...b.slice(0, upper - ring)])
  assert.deepEqual([...a.slice(upper - ring)], [...b.slice(upper - ring)])
  assert.deepEqual([...arm3DSleeveMesh(wide, pose, 1, 2).pos], [...arm3DSleeveMesh(narrow, pose, 1, 2).pos])
  // No short sleeve, what was drawn wider changes nothing of the arm.
  assert.deepEqual([...arm3DSleeveMesh({ ...shape, drawnRadius: wide.drawnRadius }, pose, 0, 2).pos], [...arm3DSleeveMesh(shape, pose, 0, 2).pos])
})

test('what hangs off a short sleeve over the skin is taken out of the baked rows past its end, the arm\'s outline left', () => {
  const w = 3
  const h = 100
  const skin = [250, 225, 215]
  const px = new Uint8Array(w * h * 4)
  for (let y = 0; y < h; y += 1) {
    px.set(y < 58 ? [40, 44, 60, 255] : [...skin, 255], (y * w) * 4)
    px.set(y < 70 ? [40, 44, 60, 255] : [...skin, 255], (y * w + 1) * 4)
    px.set([30, 20, 20, 255], (y * w + 2) * 4)
  }
  bareBelowSleeve(px, w, h, 0.585, 0.63, skin, [230, 190, 185])
  const at = (x: number, y: number) => [...px.slice((y * w + x) * 4, (y * w + x) * 4 + 3)]
  // The strap in column 1 from the sleeve's end on is skin; the sleeve itself above its end stays.
  assert.deepEqual(at(1, 60), skin)
  assert.deepEqual(at(1, 69), skin)
  assert.deepEqual(at(1, 57), [40, 44, 60])
  assert.deepEqual(at(0, 57), [40, 44, 60])
  // A column with no skin (the outline) is left as it is.
  assert.deepEqual(at(2, 65), [30, 20, 20])
})

test('what a standing figure wears on a short sleeve\'s shoulder is carried flat with the upper arm', () => {
  const motion = new Arm3DMotion(shape, false)
  const hung = motion.keyPose(0, shape.rest.s)
  const worn = { ...shape, restFore: 280, shortSleeve: 0.4, worn: true }
  const piece = (pose: typeof hung) => {
    const m = arm3DSleeveMesh(worn, pose, 1, 2)
    assert.equal(m.tubes, 6)
    return { m, at: [0, 1, 2, 3].map((i) => [m.pos[i * 3]!, m.pos[i * 3 + 1]!] as const) }
  }
  const rest = piece(hung)
  for (let i = 0; i < 4; i += 1) assert.deepEqual([rest.m.uv[i * 2], rest.m.uv[i * 2 + 1]], [1, ARM3D_CAP_V])
  // The tubes after it are a plain sleeve's, and without the mark neither it nor a long sleeve has one.
  assert.equal(rest.m.pos.length - 12, arm3DSleeveMesh({ ...worn, worn: false, restFore: undefined }, hung, 1, 2).pos.length)
  assert.equal(arm3DSleeveMesh({ ...worn, shortSleeve: undefined }, hung, 1, 2).tubes, 0)
  // Hanging it lies along the drawn upper arm, from above the joint to just short of the sleeve's end.
  const axis = [hung.e[0] - hung.s[0], hung.e[1] - hung.s[1]]
  const l = Math.hypot(shape.rest.e[0] - shape.rest.s[0], shape.rest.e[1] - shape.rest.s[1])
  const along = (q: readonly [number, number], s: readonly number[], a: number[]) => ((q[0] - s[0]) * a[0] + (q[1] - s[1]) * a[1]) / Math.hypot(a[0], a[1])
  assert.ok(along(rest.at[0], hung.s, axis) < 0)
  assert.ok(Math.abs(along(rest.at[2], hung.s, axis) - (2 * 0.4 - 0.03) * l) < 1e-6 * l + 0.5)
  // The upper arm turned in the picture's plane, the piece turns with it about the joint, its shape kept.
  const turned = { ...hung, e: [hung.s[0] + axis[1], hung.s[1] - axis[0], hung.e[2]] as [number, number, number] }
  const now = piece(turned)
  const side = (q: readonly [number, number], r: readonly [number, number]) => Math.hypot(q[0] - r[0], q[1] - r[1])
  for (const [i, j] of [[0, 1], [0, 2], [1, 3], [0, 3]]) assert.ok(Math.abs(side(now.at[i], now.at[j]) - side(rest.at[i], rest.at[j])) < 1e-6)
  assert.ok(Math.abs(along(now.at[2], turned.s, [axis[1], -axis[0]]) - along(rest.at[2], hung.s, axis)) < 1e-6)
})

test('a worn piece\'s picture keeps its large pieces and drops the specks about them', () => {
  const w = 40
  const px = new Uint8ClampedArray(w * w * 4)
  const draw = (x0: number, y0: number, x1: number, y1: number) => {
    for (let y = y0; y < y1; y += 1) {
      for (let x = x0; x < x1; x += 1) px.set([9, 9, 9, 255], (y * w + x) * 4)
    }
  }
  draw(0, 0, 30, 30)
  draw(32, 0, 40, 20)
  draw(35, 35, 37, 37)
  arm3DKeepWhole(px, w, w, 0.02)
  const at = (x: number, y: number) => px[(y * w + x) * 4 + 3]
  assert.equal(at(5, 5), 255)
  assert.equal(at(35, 10), 255)
  // (Dropped, its colour left as it was.)
  assert.equal(at(35, 35), 0)
  assert.equal(px[(35 * w + 35) * 4], 9)
})

test('a worn piece stays in front of the upper sleeve under it, and steps back at its hem as the arm is raised', () => {
  const hung = new Arm3DMotion(shape, false).keyPose(0, shape.rest.s)
  const span = Math.hypot(hung.e[0] - hung.s[0], hung.e[1] - hung.s[1])
  const axis = [(hung.e[0] - hung.s[0]) / span, (hung.e[1] - hung.s[1]) / span]
  const down = (x: number, y: number) => (x - hung.s[0]) * axis[0] + (y - hung.s[1]) * axis[1]
  const ring = ARM3D_AROUND + 1
  for (const shortSleeve of [0.3, 0.4, 0.48]) {
    const worn = { ...shape, restFore: 280, shortSleeve, worn: true }
    let hemWas = Infinity
    for (const rest of [1, 0.9, 0.6, 0.3, 0]) {
      const m = arm3DSleeveMesh(worn, hung, rest, 2)
      const z = (i: number) => m.pos[i * 3 + 2]! - hung.s[2]
      // Vertices 0, 1 above the joint, 2, 3 at the hem; between them it is flat across, straight along.
      const [a0, a2] = [down(m.pos[0]!, m.pos[1]!), down(m.pos[6]!, m.pos[7]!)]
      const quad = (a: number) => z(0) + (z(2) - z(0)) * (a - a0) / (a2 - a0)
      assert.ok(Math.abs(z(0) - z(1)) < 1e-9 && Math.abs(z(2) - z(3)) < 1e-9)
      if (rest === 1) assert.ok(Math.abs(z(2) - z(0)) < 1e-9)
      assert.ok(z(2) < hemWas + 1e-9)
      hemWas = z(2)
      // Every ring of the upper sleeve the piece reaches over is behind it.
      for (let r = 0; r <= ARM3D_RINGS / 2; r += 1) {
        const at = Array.from({ length: ring }, (_, k) => 4 + r * ring + k)
        const a = at.reduce((sum, i) => sum + down(m.pos[i * 3]!, m.pos[i * 3 + 1]!), 0) / ring
        if (a > a2) continue
        for (const i of at) assert.ok(z(i) < quad(a), `rest ${rest}, sleeve ${shortSleeve}, ring ${r}`)
      }
    }
    assert.ok(hemWas < 0.5 * arm3DSleeveMesh(worn, hung, 1, 2).pos[2]!)
    // Past its hem the bare arm is its own width again, as without one.
    const raised = arm3DSleeveMesh(worn, hung, 0, 2)
    const plain = arm3DSleeveMesh({ ...worn, worn: false, restFore: undefined }, hung, 0, 2)
    const width = (mesh: typeof raised, base: number, r: number) => Math.max(...Array.from({ length: ring }, (_, k) => mesh.pos[(base + r * ring + k) * 3 + 2]!)) - hung.s[2]
    for (let r = Math.ceil((shortSleeve - 0.015 + 0.03) / 0.5 * (ARM3D_RINGS / 2)); r <= ARM3D_RINGS / 2; r += 1) {
      assert.ok(Math.abs(width(raised, 4, r) - width(plain, 0, r)) < 1e-6, `sleeve ${shortSleeve}, ring ${r}`)
    }
  }
})

test('a standing figure\'s sleeve begins with a cap about its shoulder, and only a bare shoulder is capped', () => {
  const pose = new Arm3DMotion(shape, false).keyPose(0, shape.rest.s)
  const [sx, sy] = pose.s
  const plain = arm3DSleeveMesh(shape, pose, 1, 2)
  const standing = { ...shape, restFore: 280 }
  const capped = arm3DSleeveMesh(standing, pose, 1, 2)
  // A bust's sleeve has no cap: its tubes from the first triangle.
  assert.equal(plain.tubes ?? 0, 0)
  assert.ok(plain.uv.every((v, i) => i % 2 === 0 || v >= 0))
  // The cap comes first, marked by its v, flat about the joint; the tubes after it are joined as a bust's are.
  const tubes = capped.tubes ?? 0
  assert.ok(tubes > 0)
  const capPoints = Math.max(...capped.idx.slice(0, tubes)) + 1
  const reach = arm3DCapReach(standing)
  for (let i = 0; i < capPoints; i += 1) {
    assert.equal(capped.uv[i * 2 + 1], ARM3D_CAP_V)
    assert.ok(Math.hypot(capped.pos[i * 3]! - sx, capped.pos[i * 3 + 1]! - sy) <= reach + 1e-6)
    // Straight below the joint it is a ball as wide as the arm: whole inside, nothing past it.
    const below = capped.pos[i * 3 + 1]! - sy
    if (Math.abs(capped.pos[i * 3]! - sx) < 1e-6 && below > 0) {
      if (below >= reach / 1.6 - 1e-6) assert.equal(capped.uv[i * 2], 0)
      if (below <= 0.8 * reach / 1.6 + 1e-6) assert.equal(capped.uv[i * 2], 1)
    }
  }
  assert.ok(capped.uv.slice(capPoints * 2).every((v, i) => i % 2 === 0 || v >= 0))
  assert.equal(capped.pos.length - capPoints * 3, plain.pos.length)
  assert.deepEqual([...capped.idx.slice(tubes)].map((i) => i - capPoints), [...plain.idx])

  // A round shoulder ends inside the cap; a pauldron drawn into the arm's layer runs on past its rim.
  const picture = (radius: number) => {
    const px = new Uint8ClampedArray(100 * 100 * 4)
    for (let y = 0; y < 100; y += 1) { for (let x = 0; x < 100; x += 1) { if (Math.hypot(x - 50, y - 50) < radius) px[(y * 100 + x) * 4 + 3] = 255
}
}
    return px
  }
  assert.equal(arm3DShoulderIsBare(picture(20), 100, 100, 50, 50, 30), true)
  assert.equal(arm3DShoulderIsBare(picture(45), 100, 100, 50, 50, 30), false)
})

test('an elbow folded toward the viewer keeps turning the way it did last frame', () => {
  const shape = arm3DShape(model, 100, 50)
  const motion = new Arm3DMotion(shape, false)
  const raised = motion.restPose(shape.rest.s)
  const s = raised.s
  const e: [number, number, number] = [s[0], s[1] + 230, s[2]]
  // Upper arm straight down, the forearm folded back up in front of it, a little to either side of straight at the viewer.
  const at = (tilt: number) => {
    const t = (tilt * Math.PI) / 180
    const fold = (160 * Math.PI) / 180
    const w: [number, number, number] = [e[0] + 280 * Math.sin(fold) * Math.cos(t), e[1] + 280 * Math.cos(fold), e[2] + 280 * Math.sin(fold) * Math.sin(t)]
    return { ...raised, e, w }
  }
  const before = arm3DSleeveMesh(shape, at(88), 0, 2)
  const afresh = arm3DSleeveMesh(shape, at(92), 0, 2)
  const after = arm3DSleeveMesh(shape, at(92), 0, 2, before.twist)
  // Found afresh the two go round opposite ways (near half a turn each); told the last frame's, the same way.
  assert.ok(Math.abs(before.twist!) > 2.5 && before.twist! * afresh.twist! < 0)
  assert.ok(Math.abs(after.twist! - before.twist!) < 0.5)
  assert.ok(Math.abs(Math.abs(after.twist! - afresh.twist!) - 2 * Math.PI) < 1e-9)
  // Not past a sixth of a turn beyond the half, nor from a last frame's that is no number: found afresh.
  const side = arm3DSleeveMesh(shape, at(20), 0, 2)
  assert.equal(arm3DSleeveMesh(shape, at(20), 0, 2, side.twist! - 2 * Math.PI).twist, side.twist)
  assert.equal(arm3DSleeveMesh(shape, at(92), 0, 2, Number.NaN).twist, afresh.twist)
})

test('a bust\'s gestures are one arm led by the wave, or the one folded least', () => {
  const chin: Anime25DArmModel = { ...model, radius: model.radius.map((r) => r + 9), cuff: 0.9, hiddenFingers: [3] }
  const wave: Anime25DArmModel = { ...model, cuff: 1, bare: undefined, fingers: [9, 8, 0, 8, 7], hiddenFingers: [] }
  delete wave.bare
  const one = arm3DOneLook([{ gesture: 'chin', model: chin }, { gesture: 'wave', model: wave }])
  assert.ok(one)
  assert.equal(one.bust, true)
  assert.equal(one.lead, 1)
  assert.deepEqual(one.look.radius, wave.radius)
  assert.equal(one.look.cuff, 1)
  // A finger the leading picture has no width for takes the first picture's that shows it.
  assert.equal(one.look.fingers[2], 8)
  assert.deepEqual(one.look.hiddenFingers, [])
  // Without a wave a bust is led by the gesture folded least.
  assert.equal(arm3DOneLook([{ gesture: 'chin', model: chin }, { gesture: 'point', model: chin }, { gesture: 'chest', model: chin }])?.lead, 2)
  // A band found on the portrait is kept as found.
  assert.deepEqual(arm3DOneLook([{ gesture: 'wave', model: { ...wave, restBand: [0.4, 0.5] } }])?.look.restBand, [0.4, 0.5])
})

test('a standing figure\'s look is its own kind; a figure with no hand found for a gesture keeps each gesture\'s own', () => {
  const stood: Anime25DArmModel = { ...model, restFore: 270, restHand: model.hand }
  const one = arm3DOneLook([{ gesture: 'chin', model: stood }, { gesture: 'wave', model: stood }])
  assert.equal(one?.bust, false)
  assert.equal(one?.look.restBand, undefined)
  assert.equal(arm3DOneLook([{ gesture: 'chin', model: stood }, { gesture: 'wave', model: { ...model, restFore: 270 } }]), null)
  assert.equal(arm3DOneLook([{ gesture: 'chin', model: stood }, { gesture: 'wave', model }]), null)
  assert.equal(arm3DOneLook([]), null)
})

test('a bust\'s sleeve is its gestures\' by their shares, the leading one\'s hanging', () => {
  const chin = { radius: [10, 20, 30], restEnd: 0.8, ink: 0.4 }
  const chest = { radius: [20, 20, 10], restEnd: 0.6, ink: 0.8 }
  const wave = { radius: [40, 40, 40], restEnd: 1, ink: 0.6 }
  const all = [chin, chest, wave]
  // Held: the very gesture's own.
  assert.deepEqual(arm3DMixedWear(all, [1, 0, 0], 0, 2, 0), chin)
  // Half way between two, half each.
  const half = arm3DMixedWear(all, [0.5, 0.5, 0], 0, 2, 0)
  assert.deepEqual(half.radius, [15, 20, 20])
  assert.ok(Math.abs(half.restEnd - 0.7) < 1e-9 && Math.abs(half.ink - 0.6) < 1e-9)
  // Hanging, the leading one's whatever it was on the way to.
  assert.deepEqual(arm3DMixedWear(all, [0.3, 0.7, 0], 0, 2, 1), wave)
  assert.deepEqual(arm3DMixedWear(all, [1, 0, 0], 0, 2, 0.5).radius, [25, 30, 35])
  // Widths measured at other places are not mixed in.
  assert.deepEqual(arm3DMixedWear([chin, { radius: [1, 2], restEnd: 0, ink: 0 }], [0.5, 0.5], 0, 1, 1), chin)
})

test('a bust\'s sleeve off its bone turns onto another gesture\'s as its widths do, one that has none lying on it', () => {
  const chest = { radius: [20, 20, 10, 10], foreShift: [0, -8], restEnd: 0.6, ink: 0.8 }
  const wave = { radius: [40, 40, 40, 40], restEnd: 1, ink: 0.6 }
  assert.deepEqual(arm3DMixedWear([chest, wave], [1, 0], 0, 1, 0).foreShift, [0, -8])
  assert.deepEqual(arm3DMixedWear([chest, wave], [0.25, 0.75], 1, 1, 0).foreShift, [0, -2])
  assert.deepEqual(arm3DMixedWear([chest, wave], [1, 0], 0, 1, 0.5).foreShift, [0, -4])
  assert.deepEqual(arm3DMixedWear([chest, wave], [0, 1], 1, 0, 1).foreShift, [0, -8])
  // None of them off its bone, nothing is said of it.
  assert.ok(!('foreShift' in arm3DMixedWear([wave, { ...wave, ink: 0 }], [0.5, 0.5], 0, 1, 0.5)))
})

test('a bust\'s sleeve turns to another gesture\'s step by step, with no jump when turned again on the way', () => {
  let shares = [1, 0, 0]
  shares = arm3DTurnWear(shares, 1, 0.25)
  assert.deepEqual(shares, [0.75, 0.25, 0])
  // Turned to a third on the way: the two it was give way in the shares they had.
  shares = arm3DTurnWear(shares, 2, 0.2)
  assert.ok(Math.abs(shares[0] - 0.6) < 1e-9 && Math.abs(shares[1] - 0.2) < 1e-9 && Math.abs(shares[2] - 0.2) < 1e-9)
  // Back to the first: on from where it is.
  shares = arm3DTurnWear(shares, 0, 0.1)
  assert.ok(Math.abs(shares[0] - 0.7) < 1e-9 && Math.abs(shares.reduce((a, b) => a + b, 0) - 1) < 1e-9)
  assert.deepEqual(arm3DTurnWear([0, 1], 1, 0.5), [0, 1])
  assert.deepEqual(arm3DTurnWear([0.5, 0.5], 0, 2), [1, 0])
  assert.deepEqual(arm3DTurnWear([0.5, 0.5], -1, 0.1), [0.5, 0.5])
})

test('a bust\'s sleeve wears the drawing of the gesture with the most share, changed over where two are even', () => {
  // All one gesture's, drawn in its own: nothing else.
  assert.deepEqual(arm3DWearDrawn([1, 0, 0], 0, 2, 0), { other: null, lead: 0 })
  // Mostly the one it is drawn in: still that one's alone; even: half the other's, from either side.
  assert.deepEqual(arm3DWearDrawn([0.7, 0.3, 0], 0, 2, 0), { other: null, lead: 0 })
  const even = [arm3DWearDrawn([0.5, 0.5, 0], 0, 2, 0).other, arm3DWearDrawn([0.5, 0.5, 0], 1, 2, 0).other]
  assert.deepEqual(even.map((o) => o?.[0]), [1, 0])
  assert.ok(even.every((o) => o !== null && Math.abs(o[1] - 0.5) < 1e-9))
  // Mostly another's than it is drawn in: that one's.
  assert.deepEqual(arm3DWearDrawn([0.2, 0.8, 0], 0, 2, 0), { other: [1, 1], lead: 0 })
  assert.deepEqual(arm3DWearDrawn([0, 1, 0], 0, 2, 0), { other: [1, 1], lead: 0 })
  // Drawn in a third gesture's: the one of the two with the most.
  assert.deepEqual(arm3DWearDrawn([0, 0.3, 0.7], 0, -1, 0), { other: [2, 1], lead: 0 })
  // Hanging: the leading one's over it, but not drawn in the leading one's own.
  assert.deepEqual(arm3DWearDrawn([1, 0, 0], 0, 2, 0.8), { other: null, lead: 0.8 })
  assert.deepEqual(arm3DWearDrawn([0, 0, 1], 2, 2, 1), { other: null, lead: 0 })
  // Come to rest after another gesture, drawn in the leading one's again: still the leading one's alone.
  assert.deepEqual(arm3DWearDrawn([0.05, 0.95], 0, 0, 1), { other: null, lead: 0 })
  assert.deepEqual(arm3DWearDrawn([0.05, 0.95], 0, 0, 0.75), { other: [1, 0.25], lead: 0 })
})

test('a gesture hung as another arm hangs exactly as that one, and is held exactly as its own picture', () => {
  const lead = arm3DShape({ ...model, upper: 240, fore: 300, rest: { ...model.rest, elbow: [400, 850, 30], wrist: [385, 1149, 30] } }, 100, 50)
  const alone = new Arm3DMotion(shape, false)
  const hung = new Arm3DMotion(shape, false, 0, false, lead)
  const as = new Arm3DMotion(lead, false).keyPose(0, lead.rest.s)
  const hangs = hung.keyPose(0, lead.rest.s)
  for (const k of ['s', 'e', 'w'] as const) assert.ok(Math.hypot(...sub3(hangs[k], as[k])) < 1e-9, k)
  const held = hung.keyPose(1, shape.rest.s)
  const drawn = alone.keyPose(1, shape.rest.s)
  for (const k of ['s', 'e', 'w'] as const) assert.deepEqual(held[k], drawn[k])
  assert.deepEqual(held.hand, drawn.hand)
  // Its bones turn from the one's lengths into its own on the way up.
  assert.equal(hung.upper, 240)
  hung.snap(true)
  assert.equal(hung.upper, 230)
  assert.equal(alone.upper, 230)
  // Up, it is posed as alone.
  alone.snap(true)
  assert.deepEqual(hung.pose(shape.rest.s), alone.pose(shape.rest.s))
})

function sub3(a: V3, b: V3): V3 {
  return [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

test('a sleeve is lined as dark as its picture lines its arm, never darker than the usual', () => {
  const w = 120
  const h = 120
  const picture = (line: number, cloth: number) => {
    const px = new Uint8ClampedArray(w * h * 4)
    for (let y = 20; y < 100; y += 1) {
      for (let x = 20; x < 100; x += 1) {
        const edge = x < 23 || x >= 97 || y < 23 || y >= 97
        px.set([edge ? line : cloth, edge ? line : cloth, edge ? line : cloth, 255], (y * w + x) * 4)
      }
    }
    return px
  }
  // Lined pale: about as pale as drawn.
  const pale = arm3DInk(picture(150, 220), w, h)
  assert.ok(pale > 0.6 && pale < 0.75, String(pale))
  // Lined near black: as ever.
  assert.equal(arm3DInk(picture(20, 220), w, h), ARM3D_INK)
  // Too little to measure: as ever.
  assert.equal(arm3DInk(new Uint8ClampedArray(w * h * 4), w, h), ARM3D_INK)
})

test('the end of a sleeve off its bone goes on from the sleeve\'s last ring, no crack between', () => {
  const off = { ...shape, foreShift: shape.radius.slice(shape.radius.length >> 1).map((_, k) => k * 5) }
  const m = arm3DSleeveMesh(off, new Arm3DMotion(off, false).keyPose(1, off.rest.s), 0, 2)
  const ring = (v: number) => Array.from({ length: m.pos.length / 3 }, (_, i) => i).filter(i => Math.abs(m.uv[i * 2 + 1] - v) < 1e-4).map(i => [m.pos[i * 3], m.pos[i * 3 + 1], m.pos[i * 3 + 2]] as V3)
  // (1.02: its rim, 1.01 the outline's just outside that.)
  const [last, first] = [ring(1), ring(1.02)]
  assert.ok(last.length > 8 && first.length > 8, `${last.length} ${first.length}`)
  for (const p of first) assert.ok(Math.min(...last.map(q => Math.hypot(...sub3(p, q)))) < 1e-3)
})

test('a sleeve off its bone lies over the upper one where it is drawn', () => {
  const hand: V3[] = Array.from({ length: 21 }, () => [0, 0, 0] as V3)
  hand[9] = [0, 0, 0]
  // The forearm straight up; its sleeve, all of it 40 wide, 60 off it to the right (+, along (-dy, dx)) further down.
  const pose = { s: [0, 0, 0] as V3, e: [0, 300, 0] as V3, w: [0, 100, 0] as V3, hand }
  const over = forearmOver({ radius: [40, 40, 40, 40, 40, 40], foreShift: [0, 60, 60] }, pose)
  // From 42 left of the bone, where the hand is, to 102 right of it.
  assert.ok(Math.abs(over.r - 72) < 1e-9 && Math.abs(over.from[0] - 30) < 1e-9 && Math.abs(over.to[0] - 30) < 1e-9, JSON.stringify(over))
  assert.equal(over.from[1], forearmOver({ radius: [40, 40, 40, 40, 40, 40] }, pose).from[1])
  // The other way, the other side.
  assert.ok(Math.abs(forearmOver({ radius: [40, 40, 40, 40, 40, 40], foreShift: [0, -60, -60] }, pose).to[0] + 30) < 1e-9)
})

test('a forearm folded back up its upper sleeve lies over it from a sleeve past the elbow to the knuckle', () => {
  const hand: V3[] = Array.from({ length: 21 }, () => [0, 0, 0] as V3)
  hand[9] = [110, 40, 0]
  // Upper arm down from (100, 100) to (100, 300); the forearm back up beside it to (110, 100).
  const pose = { s: [100, 100, 0] as V3, e: [100, 300, 0] as V3, w: [110, 100, 0] as V3, hand }
  const over = forearmOver({ radius: [30, 30, 30, 40, 40, 40] }, pose)
  assert.equal(over.r, 42)
  // It starts its own width up the forearm (the elbow is the upper sleeve's own end) and ends at the knuckle.
  assert.ok(Math.abs(Math.hypot(over.from[0] - 100, over.from[1] - 300) - 42) < 1e-6)
  assert.ok(over.from[1] < 300 && over.from[0] > 100)
  assert.deepEqual(over.to, [110, 40])
  // A forearm shorter than its sleeve is wide: no further than its wrist.
  const short = forearmOver({ radius: [30, 30, 30, 40, 40, 40] }, { ...pose, w: [100, 320, 0] })
  assert.deepEqual(short.from, [100, 320])
})

test('the elbow\'s own pieces are marked and set back behind the tubes, lifted; hanging they are where they were', () => {
  const motion = new Arm3DMotion(shape, false)
  const raised = motion.keyPose(1, shape.rest.s)
  const hanging = motion.keyPose(0, shape.rest.s)
  const tubes = 2 * (ARM3D_RINGS / 2 + 1) * (ARM3D_AROUND + 1)
  for (const [pose, rest] of [[raised, 0], [hanging, 1]] as const) {
    const m = arm3DSleeveMesh(shape, pose, rest, 2)
    const n = m.pos.length / 3
    // The two tubes keep their own u (0 to 1); every point of the elbow's sweep and what the sleeve gains past it is a turn on.
    for (let i = 0; i < tubes; i += 1) assert.ok(m.uv[i * 2] <= 1 + 1e-9)
    const elbowFrom = n - (m.gained === undefined ? 0 : 3 * (ARM3D_AROUND + 1) + 13 * (ARM3D_AROUND + 1)) - 13 * (ARM3D_AROUND + 1)
    for (let i = elbowFrom; i < n; i += 1) assert.ok(m.uv[i * 2] >= ARM3D_ELBOW_U - 1e-9 && m.uv[i * 2] <= ARM3D_ELBOW_U + 1 + 1e-9)
  }
  // Lifted, the sweep's outer points lie on a ball about the elbow as wide as the sleeve there, set back from it by a share of that width.
  const m = arm3DSleeveMesh(shape, raised, 0, 2)
  const R = shape.radius
  const x = 0.5 * (R.length - 1)
  const r = R[Math.floor(x)] + (R[Math.min(R.length - 1, Math.floor(x) + 1)] - R[Math.floor(x)]) * (x - Math.floor(x))
  const from = m.pos.length / 3 - (m.gained === undefined ? 0 : 16 * (ARM3D_AROUND + 1)) - 13 * (ARM3D_AROUND + 1)
  let onBall = 0
  for (let i = from; i < from + 13 * (ARM3D_AROUND + 1); i += 1) {
    if (Math.abs(Math.hypot(m.pos[i * 3] - raised.e[0], m.pos[i * 3 + 1] - raised.e[1], m.pos[i * 3 + 2] + 0.08 * r - raised.e[2]) - r) < 1e-6) onBall += 1
  }
  assert.ok(onBall > 4 * (ARM3D_AROUND + 1))
})

test('slightly bent, neither tube reaches past the plane half way between them', () => {
  const s: V3 = [300, 100, 0]
  const e: V3 = [300, 300, 0]
  // The forearm turned 40 degrees from the upper arm's line, in the picture.
  const a = 40 * Math.PI / 180
  const w: V3 = [300 + 180 * Math.sin(a), 300 + 180 * Math.cos(a), 0]
  const hand: V3[] = Array.from({ length: 21 }, (_, i) => [w[0], w[1] + i, 0] as V3)
  const m = arm3DSleeveMesh(shape, { s, e, w, hand }, 0, 2)
  const n: V3 = [Math.sin(a / 2), Math.cos(a / 2), 0]
  const ring = (ARM3D_RINGS / 2 + 1) * (ARM3D_AROUND + 1)
  let cut = 0
  for (let i = 0; i < 2 * ring; i += 1) {
    const past = (m.pos[i * 3] - e[0]) * n[0] + (m.pos[i * 3 + 1] - e[1]) * n[1] + (m.pos[i * 3 + 2] - e[2]) * n[2]
    // The upper tube (first) on the shoulder's side of the plane, the forearm's on the wrist's.
    assert.ok(i < ring ? past < 1e-6 : past > -1e-6)
    if (Math.abs(past) < 1e-6) cut += 1
  }
  // (Some of each would reach past it uncut, and lie on it.)
  assert.ok(cut > ARM3D_AROUND)
  // Hanging (the portrait's sleeve, point for point) nothing is cut, however it is bent: the upper tube's last ring is square across the arm.
  const hung = arm3DSleeveMesh(shape, { s, e, w, hand }, 1, 2)
  for (let j = 0; j <= ARM3D_AROUND; j += 1) assert.ok(Math.abs(hung.pos[((ARM3D_RINGS / 2) * (ARM3D_AROUND + 1) + j) * 3 + 1] - e[1]) < 1e-6)
  // Folded right back, the tubes are left whole: the upper tube's last ring is square across the arm again.
  const folded = arm3DSleeveMesh(shape, { s, e, w: [310, 120, 0], hand }, 0, 2)
  for (let j = 0; j <= ARM3D_AROUND; j += 1) assert.ok(Math.abs(folded.pos[((ARM3D_RINGS / 2) * (ARM3D_AROUND + 1) + j) * 3 + 1] - e[1]) < 1e-6)
})

test('the elbow\'s own pieces have each a place in a texture of their own, apart from one another', () => {
  const shape = arm3DShape(model, 100, 50)
  const motion = new Arm3DMotion(shape, false)
  const m = arm3DSleeveMesh(shape, motion.keyPose(1, shape.rest.s), 0, 2)
  assert.ok(m.own && m.elbow !== undefined)
  const n = m.pos.length / 3
  assert.equal(m.own.length, n * 2)
  const ring = ARM3D_AROUND + 1
  const sweepFrom = n - (m.gained === undefined ? 0 : 16 * ring) - 13 * ring
  // Off them, nothing; on them, u round the ring as the mesh has it and v in its piece's rows.
  for (let i = 0; i < sweepFrom; i += 1) assert.equal(m.own[i * 2 + 1], 0)
  const rowsOf = (from: number, count: number) => {
    let lo = Infinity
    let hi = -Infinity
    for (let i = from; i < from + count * ring; i += 1) {
      assert.ok(Math.abs(m.own![i * 2] - (m.uv[i * 2] - ARM3D_ELBOW_U)) < 1e-9)
      lo = Math.min(lo, m.own![i * 2 + 1])
      hi = Math.max(hi, m.own![i * 2 + 1])
    }
    return [lo, hi]
  }
  assert.deepEqual(rowsOf(sweepFrom, 13), [...ARM3D_ELBOW_CHART.sweep])
  assert.ok(m.gained !== undefined)
  assert.deepEqual(rowsOf(sweepFrom + 13 * ring, 3), [...ARM3D_ELBOW_CHART.past])
  assert.deepEqual(rowsOf(sweepFrom + 16 * ring, 13), [...ARM3D_ELBOW_CHART.end])
  // Every triangle from `elbow` on is of these pieces, none before it.
  for (let i = 0; i < m.idx.length; i += 1) assert.equal(m.idx[i] >= sweepFrom, i >= m.elbow)
})

test('what no picture shows of a texture takes the colours written near it, smoothly, and what is written stays', () => {
  const w = 32
  const h = 32
  const px = new Uint8Array(w * h * 4)
  const set = (x: number, y: number, c: number[]) => px.set([...c, 255], (y * w + x) * 4)
  for (let y = 8; y < 12; y += 1) { for (let x = 2; x < 6; x += 1) set(x, y, [200, 40, 40])
}
  for (let y = 20; y < 24; y += 1) { for (let x = 24; x < 28; x += 1) set(x, y, [40, 40, 200])
}
  spreadFill(px, w, h)
  for (let i = 3; i < px.length; i += 4) assert.equal(px[i], 255)
  assert.deepEqual([...px.subarray((9 * w + 3) * 4, (9 * w + 3) * 4 + 3)], [200, 40, 40])
  assert.deepEqual([...px.subarray((21 * w + 25) * 4, (21 * w + 25) * 4 + 3)], [40, 40, 200])
  // Beside each patch more its colour than the other's; between them neither's own, and no step from one texel to the next.
  assert.ok(px[(9 * w + 7) * 4] > px[(9 * w + 7) * 4 + 2] + 40 && px[(21 * w + 23) * 4 + 2] > px[(21 * w + 23) * 4] + 40)
  const mid = (15 * w + 15) * 4
  assert.ok(px[mid] > 60 && px[mid] < 180 && px[mid + 2] > 60 && px[mid + 2] < 180)
  for (let y = 0; y < h; y += 1) {
    for (let x = 6; x < 23; x += 1) assert.ok(Math.abs(px[(y * w + x) * 4] - px[(y * w + x + 1) * 4]) < 40)
  }
  // Round the ring: the red patch by the left edge reaches the right edge across the seam.
  assert.ok(px[(9 * w + 31) * 4] > px[(9 * w + 20) * 4])
})

test('a texture with nothing written stays so (its user tells by that), and one not a power of two each way is refused', () => {
  const px = new Uint8Array(16 * 16 * 4)
  spreadFill(px, 16, 16)
  assert.ok(px.every((v) => v === 0))
  assert.throws(() => spreadFill(new Uint8Array(12 * 20 * 4), 12, 20))
})

test('a bust\'s gestures of one side are no wider in the forearm than the sleeve they mostly measure', () => {
  const of = (fore: number[]) => ({ ...model, radius: [10, 10, 10, ...fore] })
  const [a, b, c] = arm3DOneSleeve([of([10, 11, 12]), of([12, 10, 30]), of([20, 25, 13])])
  // The second narrowest at each place is the sleeve; none wider, the narrower as they are, the upper arm untouched.
  assert.deepEqual(a.radius, [10, 10, 10, 10, 11, 12])
  assert.deepEqual(b.radius, [10, 10, 10, 12, 10, 13])
  assert.deepEqual(c.radius, [10, 10, 10, 12, 11, 13])
  // One gesture alone has only its own measure; of two, each its own too (the wider of two is the second narrowest).
  assert.deepEqual(arm3DOneSleeve([of([20, 25, 13])])[0].radius, [10, 10, 10, 20, 25, 13])
  assert.deepEqual(arm3DOneSleeve([of([20, 25, 13]), of([10, 10, 10])]).map((m) => m.radius.slice(3)), [[20, 25, 13], [10, 10, 10]])
})

test('let go, a bust\'s hand is set down over about a second, not dropped', () => {
  const motion = new Arm3DMotion(shape, false)
  motion.wanted = true
  let t = run(motion, 0, 2)
  motion.wanted = false
  t = run(motion, t, 0.3)
  assert.ok(motion.progress > 0.5, `${motion.progress.toFixed(2)} of the way up 0.3 s after letting go`)
  run(motion, t, 0.8)
  assert.ok(motion.progress < 0.01)
})

test('let go, a bust\'s hand keeps the side the picture drew toward the viewer, only leaning in its plane', () => {
  // (Turned over with the forearm, which passes pointing at the viewer, the hand's picture was torn into splinters.)
  const motion = new Arm3DMotion(shape, false, 0, false, undefined, 1)
  const anchor = shape.rest.s
  const raised = motion.keyPose(1, anchor)
  motion.wanted = true
  let t = run(motion, 0, 2)
  motion.wanted = false
  let leaned = 0
  for (let i = 0; i < 60; i += 1) {
    t = run(motion, t, 1 / 60)
    const { w, hand } = motion.pose(anchor)
    for (let j = 0; j < 21; j += 1) {
      const [x, y, z] = [0, 1, 2].map((k) => hand[j][k] - w[k])
      const [x1, y1, z1] = [0, 1, 2].map((k) => raised.hand[j][k] - raised.w[k])
      assert.ok(Math.abs(z - z1) < 1e-6, `joint ${j}: ${z.toFixed(2)} toward the viewer, drawn ${z1.toFixed(2)}`)
      assert.ok(Math.abs(Math.hypot(x, y) - Math.hypot(x1, y1)) < 1e-6)
      if (j === 9) leaned = Math.max(leaned, Math.abs(Math.atan2(x1 * y - y1 * x, x1 * x + y1 * y)))
    }
  }
  assert.ok(leaned > 0.2 && leaned < 0.9, `${leaned.toFixed(2)} rad`)
})

test('let go on its way up, a bust\'s hand carries on up a moment before it turns down', () => {
  const motion = new Arm3DMotion(shape, false)
  motion.wanted = true
  let t = run(motion, 0, 0.1)
  const at = motion.progress
  motion.wanted = false
  t = run(motion, t, 1 / 30)
  assert.ok(motion.progress > at, `${motion.progress.toFixed(3)} after letting go at ${at.toFixed(3)}`)
  run(motion, t, 1.2)
  assert.ok(motion.progress < 0.01)
})

test('a bust\'s hand comes up before the body, not swung out past where it is raised to and back', () => {
  // (Out is the picture's right here, where a bust's portrait is cut off: a hand swung out there came in from its edge.)
  const motion = new Arm3DMotion(shape, false, 0, false, undefined, 1)
  const anchor = shape.rest.s
  const hanging = motion.keyPose(0, anchor).w
  const raised = motion.keyPose(1, anchor).w
  motion.wanted = true
  let t = 0
  let inside = false
  let out = -Infinity
  let past = -Infinity
  let front = 0
  // Up to where it arrives (held, it drifts a little about there).
  for (let i = 0; i < 120 && motion.progress < 0.99; i += 1) {
    t = run(motion, t, 1 / 60)
    const w = motion.pose(anchor).w
    // Never out past either end; once in from where it is raised to, not out past it again.
    past = Math.max(past, w[0] - Math.max(hanging[0], raised[0]))
    if (inside) out = Math.max(out, w[0] - raised[0])
    inside ||= w[0] < raised[0]
    front = Math.max(front, w[2] - anchor[2])
  }
  assert.ok(past <= 1, `${past.toFixed(1)} px out past where it hangs`)
  assert.ok(inside && out < 8, `${out.toFixed(1)} px out past where it is raised to`)
  assert.ok(front > 50, `${front.toFixed(1)} toward the viewer`)
})

void test('a bust\'s drawn hand is as drawn turned, moved, and larger or smaller; not in another shape', () => {
  const drawn: V3[] = [[0, 0, 0], [30, 0, 0], [0, 40, 5], [22, 31, 0]]
  const laid = (size: number): V3[] => drawn.map(([x, y, z]) => [80 - size * y, 7 + size * x, z])
  assert.ok(handExactness(drawn, laid(1), 1, 1, 4) > 1 - 1e-9)
  assert.equal(handExactness(drawn, laid(1.4), 1, 1, 4), 0, 'one modelled whole is not grown')
  assert.ok(handExactness(drawn, laid(1.4), 1, 1, 4, true) > 1 - 1e-9)
  assert.equal(handExactness(drawn, laid(2.2), 1, 1, 4, true), 0, 'past what an aimed hand grows')
  const bent = laid(1.4)
  bent[2] = [bent[2][0] + 9, bent[2][1] - 9, 0]
  assert.equal(handExactness(drawn, bent, 1, 1, 4, true), 0)
})

test('what a bust wears about its forearm goes with the forearm, not with a hand held up over it out of the picture', () => {
  for (const wave of [false, true]) {
    const motion = new Arm3DMotion(shape, wave)
    const hanging = arm3DWornOn(motion, shape)
    run(motion, 0, 0.1)
    motion.wanted = true
    run(motion, 0.1, 3)
    const pose = motion.pose(shape.rest.s)
    const wearing = { hanging, pose, lean: (x: number, y: number) => [x, y] as const }
    // About the sleeve, as far as it is wide and past it.
    for (const part of [0.15, 0.4, 0.6, 0.8]) {
      for (const off of [-60, -30, 0, 30, 60]) assert.equal(arm3DWornNow(...along(hanging.e, hanging.w, part, off), wearing).bone, 1, `${part} ${off}`)
    }
    // Up the raised forearm, over the wrist and the palm to the middle finger's tip: nothing turns over on the way, and
    // each goes back to where it is.
    const [e, w, root, tip] = [pose.e, pose.w, pose.hand[9], pose.hand[12]]
    const path = [along(e, w, 0.6), along(e, w, 0.95), along(w, root, 0.15), along(w, root, 0.8), along(root, tip, 0.5)]
    let last: number | undefined
    for (const [x, y] of path) {
      const at = arm3DWornHanging(x, y, wearing)
      if (last !== undefined) assert.ok(Math.abs(Math.atan2(Math.sin(at.turn - last), Math.cos(at.turn - last))) < 0.5, `${at.turn} after ${last}`)
      last = at.turn
      const back = arm3DWornNow(at.x, at.y, wearing)
      assert.ok(Math.hypot(back.x - x, back.y - y) < 0.01 && back.bone === at.bone, `${back.x} ${back.y} for ${x} ${y}`)
    }
  }
})

test('a bust\'s arm come to rest leaves what it wears where it is given, however far it has swung with her', () => {
  const motion = new Arm3DMotion(shape, true)
  const hanging = arm3DWornOn(motion, shape)
  const lean = (x: number, y: number) => [x, y] as const
  const up = motion.keyPose(0, shape.rest.s)
  const wearing = { hanging, pose: arm3DWornAt(up, hanging, shape, true), lean }
  for (const [x, y] of [along(hanging.e, hanging.w, 0.5, 20), along(hanging.w, hanging.hand[9], 0.6), along(hanging.hand[10], hanging.hand[12], 0.5)]) {
    const at = arm3DWornNow(x, y, wearing)
    assert.ok(Math.hypot(at.x - x, at.y - y) < 1e-6 && Math.abs(at.turn) < 1e-9, `${at.x} ${at.y} for ${x} ${y}`)
  }
  // On the sleeve an editor finds the sleeve: nothing of the hand comes up to it.
  assert.equal(arm3DWornHanging(...along(hanging.e, hanging.w, 0.6, -40), wearing).bone, 1)
  // Raised, the hand is where it is.
  assert.equal(arm3DWornAt(up, hanging, shape, false), up)
})

test('what a standing figure wears goes by the hand its motion hangs, drawn hanging or not', () => {
  for (const more of [{ restHand: hand.map(([x, y]) => [x + 190, y + 720] as [number, number]) }, { restFore: 260 }]) {
    const standing = arm3DShape({ ...model, ...more }, 100, 50)
    const motion = new Arm3DMotion(standing, false)
    const hung = motion.keyPose(0, standing.rest.s)
    assert.deepEqual(arm3DWornOn(motion, standing), hung)
    assert.equal(arm3DWornAt(hung, hung, standing, true), hung)
  }
})

test('a bust\'s plain sleeve goes over into its gesture\'s along the arm; trimmed there, or a band found, it is changed over at its edge', () => {
  assert.deepEqual([0.49, 0.4, 0.34, 0.33, 0.3].map(arm3DPlainLifted), [true, true, true, false, false])
  assert.deepEqual(arm3DBand({}), [0, 0, 0])
  assert.deepEqual(arm3DBand({ restBand: [0.3, 0.62], restOver: true }), [0.3, 0.62, 2])
  assert.deepEqual(arm3DBand({ restBand: [0.3, 0.62], restOver: false }), [0.3, 0.62, 1])
  assert.deepEqual(arm3DBand({ restBand: [0.24, 0.62] }), [0.24, 0.62, 1])
})

test('a bust\'s foot is her body\'s with her arms outermost beyond it, while a piece swinging on its own rests on it', () => {
  // A bust cut at y = 100: the cardigan's body and a sleeve either side rest on it, and so does a front panel split off
  // the cardigan that swings as it will, and a ribbon hanging from its knot.
  const layer = (role: string, rest: number[], moves: Partial<Anime25DGpuLayer> = {}) => ({ source: { role }, rest: Float32Array.from(rest), deformed: Float32Array.from(rest), layerTransform: Float32Array.of(1, 0, 0, 0, 1, 0, 0, 0, 1), ...moves }) as unknown as Anime25DGpuLayer
  const sleeve = layer('handwear', [0, 0, 40, 0, 0, 100, 20, 100, 40, 100])
  const body = layer('topwear', [30, 0, 120, 0, 30, 100, 120, 100])
  const front = layer('topwear', [35, 0, 70, 0, 35, 100, 70, 100], { piecePhysics: {} as Anime25DGpuLayer['piecePhysics'] })
  const ribbon = layer('topwear', [80, 60, 90, 60, 80, 100, 90, 100], { earwearPhysics: {} as Anime25DGpuLayer['earwearPhysics'] })
  const other = layer('handwear', [110, 0, 150, 0, 110, 100, 130, 100, 150, 100])
  const all = [sleeve, body, front, ribbon, other]
  const at = (layers: Anime25DGpuLayer[]) => arm3DFootOf(layers, 100).map((f) => [all.indexOf(f.layer as Anime25DGpuLayer), f.i])
  assert.deepEqual(at(all), [[1, 2], [1, 3], [0, 2], [4, 4]])
  // The panel swung up 30 px at its hem, the ribbon's end down: the foot stays at the picture's edge.
  front.deformed[5] = 70
  front.deformed[7] = 70
  ribbon.deformed[5] = 130
  assert.ok(arm3DFootOf(all, 100).map(arm3DFollowedAt).every(([, y]) => y === 100))
  // None swinging on it, or no body of hers there: all that rests on it.
  assert.deepEqual(at([sleeve, body, other]), [[0, 2], [0, 3], [0, 4], [1, 2], [1, 3], [4, 2], [4, 3], [4, 4]])
  assert.deepEqual(at([sleeve, front]), [[0, 2], [0, 3], [0, 4], [2, 2], [2, 3]])
  // An arm within her body's width gives it nothing.
  assert.deepEqual(at([layer('handwear', [50, 0, 60, 0, 50, 100, 60, 100]), body, front]), [[1, 2], [1, 3]])
})
