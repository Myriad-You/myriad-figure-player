// Reference values from the TypeScript player's own runtime for the Rust port of the modelled
// gesture arm (`rust/src/arm3d`) and her body's answer to it (`rust/src/arms/gesture_carry.rs`), recorded with
// this repository's runtime, from its root:
// `cp rust/scripts/arm3d-oracle.ts src/ && pnpm exec tsx src/arm3d-oracle.ts > rust/fixtures/arm3d-oracle.json; rm src/arm3d-oracle.ts`.
import type { Anime25DArmModel } from './package/types'
import { Arm3DMotion, arm3DShape, blendHands, forearmOver, liftForearm } from './arm3d/arm3dMotion'
import { arm3DAimBones, arm3DAimHand, arm3DAimOf, arm3DCarryHand, arm3DHeldOff, arm3DHeldStance, Arm3DTransit } from './arm3d/arm3dReach'
import { arm3DInLook, arm3DMixedWear, arm3DOneLook, arm3DTurnWear, arm3DWearDrawn } from './arm3d/arm3dLook'
import { arm3DOneSleeve } from './arm3d/arm3dSleeveFit'
import { draped, swung } from './arm3d/arm3dSwing'
import { arm3DWornOn } from './arm3d/arm3dCarry'
import { arm3DTouched } from './arm3d/arm3dTouch'
import { arm3DAway } from './arm3d/arm3dGap'
import { Arm3DClothSim, arm3DClothMesh, arm3DClothOver, arm3DClothPin, cutArm3DCloth } from './arm3d/arm3dCloth'
import { runSteps } from './bind/steps'
import { arm3DCutEdge, arm3DForeAside, arm3DGroundClipSteps, arm3DInk, arm3DProject, arm3DUpperArmAlone, arm3DWristTone, bareBelowSleeve, clothCuffMouth, clothFill, ringFill, splitArm3DLayer, spreadFill } from './arm3d/arm3dPrepare'
import { arm3DCapReach, arm3DHandMesh, arm3DKeepWhole, arm3DPalmAsModelled, arm3DSameFace, arm3DShoulderIsBare, arm3DSleeveMesh, arm3DWristMesh } from './arm3d/arm3dMesh'
import { IDENTITY_DRIVER } from './motion/driver'
import { installPaintPage } from './arms/armFigure.test-support'
import { Anime25DGestureCarry } from './arms/gestureCarry'

const out: Record<string, unknown> = {}
// How far the cloth is from `to` at most (`Arm3DClothSim.off`, since dropped from the runtime).
const clothOff = (s: any, to: Float32Array) => {
  let m = 0
  for (let i = 0; i < s.pin.length; i += 1) m = Math.max(m, Math.hypot(s.x[i * 3] - to[i * 3], s.x[i * 3 + 1] - to[i * 3 + 1], s.x[i * 3 + 2] - to[i * 3 + 2]))
  return m
}

// The arm test suite's left arm (arm3d.test.ts): hanging from (420, 620), raised beside the head; its layer at (100, 50).
const hand: Array<[number, number]> = [[200, 420]]
for (const [dx, spread] of [[-40, -0.9], [-15, -0.3], [0, 0], [15, 0.3], [30, 0.6]] as const) {
  for (let j = 1; j <= 4; j += 1) hand.push([200 + dx + spread * 10 * j, 420 - (dx === -40 ? 15 : 40) - 22 * j])
}
const bust: Anime25DArmModel = {
  upper: 230, fore: 280, radius: Array.from({ length: 24 }, (_, i) => 50 - i), cuff: 0.6, bare: 22, bareShift: 0, restEnd: 0.4,
  restReach: Array.from({ length: 24 }, () => [48, 48] as [number, number]),
  rest: { shoulder: [420, 620, 0], elbow: [400, 850, 0], wrist: [390, 1130, 0] },
  raised: { shoulder: [420, 620, 0], elbow: [200, 690, 40], wrist: [200, 420, 60] },
  hand, fingers: [9, 8, 8, 8, 7], fingerProfile: [], keyProfile: [], palmOutline: null, hiddenFingers: [1],
  skin: [240, 210, 196], shade: [210, 170, 160], line: [90, 60, 60], handOutline: [], armOutline: [],
}
// The same arm as a standing figure's: its hand drawn hanging, its forearm drawn shorter there.
const figure: Anime25DArmModel = {
  ...bust,
  restHand: hand.map(([x, y]) => [x + 190, y + 720] as [number, number]),
  restFore: 260,
  hiddenFingers: [],
}
out.models = { bust, figure }
const v = (p: number[]) => p.map((x) => +x)
const poseOf = (p: { s: number[]; e: number[]; w: number[]; hand: number[][] }) => ({ s: v(p.s), e: v(p.e), w: v(p.w), hand: p.hand.map(v) })
// (A bust's arms pass in across her body by `away`: the left's to the picture's right, the right's to its left.)
for (const [name, model, wave, side, keep, hang, away] of [
  ['bustWave', bust, true, 0, false, false, 0],
  ['figureChin', figure, false, -1, false, false, -1],
  ['figureKept', figure, true, 1, true, false, 1],
  ['bustHung', bust, false, 0, false, true, 0],
  ['bustHeld', bust, false, 0, false, false, 1],
  ['bustWaveAway', bust, true, 0, false, true, -1],
  ['bustCaught', bust, false, 0, false, false, -1],
  // The held sway and wave to come round whole in 3.4 s (`loop`).
  ['bustHeldLoop', bust, false, 0, false, false, 1],
  ['bustWaveLoop', bust, true, 0, false, false, 0],
  ['figureWaveLoop', figure, true, 1, true, false, 1],
] as const) {
  const shape = arm3DShape(model, 100, 50)
  const hung = hang ? { rest: { s: shape.rest.s, e: [shape.rest.e[0] + 20, shape.rest.e[1] - 10, 5], w: [shape.rest.w[0] + 30, shape.rest.w[1] - 30, 10] }, upper: 220, fore: 270 } as any : undefined
  const motion = new Arm3DMotion(shape, wave, side, keep, hung, away)
  if (name.endsWith('Loop')) motion.loop = 3.4
  const anchor = shape.rest.s
  const frames: unknown[] = []
  let t = 0
  for (let i = 0; i < 150; i += 1) {
    // (Caught: let go early on its way up, raised again on its way down, let go again from near the top.)
    motion.wanted = name === 'bustCaught' ? i < 4 || (i >= 20 && i < 50) : i < 90
    t += 1 / 60
    motion.step(t)
    const pose = motion.pose(anchor)
    if (i % 5 === 4) frames.push({ pose: poseOf(pose), progress: motion.progress, handRest: motion.handRest, handTurned: motion.handTurned, hanging: motion.hanging, resting: motion.resting, upper: motion.upper,
      lifted: poseOf(liftForearm(shape, pose)), over: forearmOver(shape, pose) })
  }
  out[name] = { key0: poseOf(motion.keyPose(0, anchor)), key1: poseOf(motion.keyPose(1, anchor)), hang: motion.hangHand.map(v), worn: poseOf(arm3DWornOn(motion, shape)), frames }
}
// Put at hanging or held at once while it is being lowered, then let go again: the lowering starts afresh.
{
  const shape = arm3DShape(bust, 100, 50)
  const motion = new Arm3DMotion(shape, false, 0, false, undefined, 1)
  const progress: number[] = []
  let t = 0
  for (let i = 0; i < 90; i += 1) {
    motion.wanted = i < 30
    if (i === 40) motion.snap(false)
    if (i === 55) motion.snap(true)
    if (i === 56) motion.wanted = false
    t += 1 / 60
    motion.step(t)
    progress.push(motion.progress)
  }
  out.snapped = progress
}
const a = arm3DShape(bust, 0, 0)
out.blend = blendHands(new Arm3DMotion(a, false).keyPose(0, a.rest.s).hand, new Arm3DMotion(a, false).keyPose(1, a.rest.s).hand, 0.37).map(v)
// Aims: bones for an aim and the aim back, hands carried and turned.
const aims = [{ out: 0.3, up: 0.4, forward: 0.2 }, { out: -0.2, up: -0.9, forward: 0.1, swivel: 0.6 }, { out: 0, up: 0, forward: 0 }, { out: 0.9, up: 0.5, forward: 0.6, swivel: -1.2 }]
out.aims = aims.map((aim) => [1, -1].map((side) => {
  const { du, df } = arm3DAimBones(aim, side, 230, 280)
  return { du, df, back: arm3DAimOf(du, df, side, 230, 280) }
}))
const someHand = new Arm3DMotion(a, false).keyPose(1, a.rest.s).hand.map((q) => [q[0] - 300, q[1] - 470, q[2]] as [number, number, number])
out.aimHand = [arm3DAimHand(someHand, [0.2, -0.9, 0.1], [0.7, 0.1, 0.3], 0.4, 0), arm3DAimHand(someHand, [0.2, -0.9, 0.1], [-0.3, 0.8, -0.2], -0.3, 5.9), arm3DAimHand(someHand, [0, 0, 1], [0, 0, 1], 0.2, 0.3)]
out.carryHand = arm3DCarryHand(someHand, [0.2, -0.9, 0.1], [-0.6, 0.5, 0.4], 0.5)
// A transit: wanted at one stance, then caught on its way and wanted at another, then hanging.
const stance = (du: number[], df: number[], hanging: number, handRest: number) => ({ du: du as any, df: df as any, upper: 230 + hanging * 10, fore: 280 - hanging * 20, hand: someHand.map((q) => [q[0] * (1 + hanging), q[1], q[2]] as any), handRest, hanging })
const norm3 = (p: number[]) => { const l = Math.hypot(p[0], p[1], p[2]); return p.map((x) => x / l) }
const stances = [stance(norm3([0.1, 1, 0.05]), norm3([0, 1, 0.1]), 1, 1), stance(norm3([-0.6, -0.2, 0.5]), norm3([0.1, -0.9, 0.3]), 0, 0), stance(norm3([0.7, 0.3, -0.2]), norm3([-0.2, -0.7, 0.6]), 0, 0.2)]
out.transit = [false, true].map((handInTime) => {
  const transit = new Arm3DTransit()
  transit.handInTime = handInTime
  const frames: unknown[] = []
  let wanted = stances[0]
  for (let i = 0; i < 120; i += 1) {
    if (i === 10) { wanted = stances[1]; transit.retarget(wanted) }
    if (i === 30) { wanted = stances[2]; transit.retarget(wanted) }
    if (i === 70) { wanted = stances[0]; transit.retarget(wanted) }
    const now = transit.pose(wanted, 1 / 60)
    if (i % 3 === 0) frames.push({ du: now.du, df: now.df, upper: now.upper, fore: now.fore, hand: now.hand, handRest: now.handRest, hanging: now.hanging, idle: transit.idle, left: transit.left })
  }
  return frames
})
// A gesture held off where it is drawn: the aim that holds it, and its motion there hanging, on its way up and up.
const heldOffs = [{ out: 0.1, up: -0.08, forward: 0.05, swivel: 0.2 }, { out: -0.2, up: 0.4 }]
out.held = heldOffs.map((off) => [1, -1].map((side) => {
  const held = arm3DHeldOff(off, { du: stances[1].du, df: stances[1].df }, side, 230, 280)!
  return {
    aim: held.aim,
    stances: [false, true].map((modelled) => [1, 0.6, 0].map((hanging) => {
      const now = arm3DHeldStance({ ...stances[1], hanging }, held, modelled)
      return { du: now.du, df: now.df, hand: now.hand }
    })),
  }
}))
// One look for several gestures, wears turned and mixed.
const third = { ...bust, radius: bust.radius.map((r) => r + 3), fingers: [0, 9, 7, 8, 6], hiddenFingers: [0, 2], fingerProfile: [[1], [2], [3], [4], [5]], keyProfile: [[6], [7]], restEnd: 0.5, cuff: 0.7 }
const looks = [arm3DOneLook([{ gesture: 'chin', model: third }, { gesture: 'chest', model: bust }, { gesture: 'point', model: { ...bust, hiddenFingers: [0] } }]), arm3DOneLook([{ gesture: 'chin', model: figure }, { gesture: 'wave', model: { ...figure, cuff: 0.3, keyProfile: [[1, 2]] } }]), arm3DOneLook([{ gesture: 'chin', model: figure }, { gesture: 'wave', model: bust }])]
out.looks = looks
out.inLook = arm3DInLook(arm3DShape({ ...bust, drawnRadius: bust.radius, shortSleeve: 0.3, restBand: [0.1, 0.2] }, 5, 7), looks[0]!.look)
out.turnWear = [arm3DTurnWear([0.2, 0.5, 0.3], 0, 0.3), arm3DTurnWear([1, 0, 0], 2, 0.5), arm3DTurnWear([0.2, 0.8], 1, 0.9)]
const wears = [{ radius: [10, 9, 8, 7], restEnd: 0.4, ink: 0.2 }, { radius: [12, 11, 9, 8], restEnd: 0.5, ink: 0.4 }, { radius: [8, 7], restEnd: 0.6, ink: 0.1 }]
out.mixedWear = [arm3DMixedWear(wears, [0.3, 0.7, 0.4], 0, 1, 0.25), arm3DMixedWear(wears, [0, 0, 1], 0, 1, 0), arm3DMixedWear(wears, [0.6, 0.4, 0], 1, 0, 1)]
// Their sleeves off their bones (`foreShift`), one of them not.
const aside = [{ ...wears[0], foreShift: [0, -6] }, wears[1], { radius: [13, 12, 9, 7], foreShift: [0, 4], restEnd: 0.3, ink: 0.3 }]
out.mixedAside = [arm3DMixedWear(aside, [0.3, 0.5, 0.4], 0, 1, 0.25), arm3DMixedWear(aside, [0, 1, 0], 1, 0, 0.6), arm3DMixedWear(aside, [0, 0, 1], 2, 1, 0), arm3DMixedWear(aside, [0, 0, 0], 1, 2, 0.5)]
out.wearDrawn = [[[0.5, 0.5, 0], 0, 1, 0.3], [[0.45, 0.55, 0], 1, 0, 0], [[0.1, 0.3, 0.6], 2, 0, 0.5], [[0, 1, 0], 0, -1, 1], [[1, 0, 0], 0, 0, 0.4], [[0.2, 0.2, 0.6], 1, 2, 0]].map(([shares, drawn, lead, hung]) => arm3DWearDrawn(shares as number[], drawn as number, lead as number, hung as number))
out.oneSleeve = arm3DOneSleeve([bust, third, { ...bust, radius: bust.radius.map((r, i) => r - (i % 3)) }]).map((m) => m.radius)
const posed = new Arm3DMotion(a, false).keyPose(1, a.rest.s)
out.swung = poseOf(swung(posed, 0.2, -0.4, 0.3))
out.draped = poseOf(draped(posed, 0.1, -0.25))
// Meshes: counts, weighted sums and every 211th vertex, for arms of each kind posed hanging, raised and between.
const summary = (m: any) => {
  const sum = (a: ArrayLike<number> | undefined) => a ? Array.from(a).reduce((acc, x, i) => acc + x * (1 + (i % 7)), 0) : null
  const pick = (a: ArrayLike<number>, k: number) => Array.from({ length: Math.ceil(a.length / k / 211) }, (_, i) => Array.from({ length: k }, (_, j) => a[i * 211 * k + j]))
  return { n: m.pos.length / 3, idx: m.idx.length, idxSum: sum(m.idx), pos: sum(m.pos), nrm: sum(m.nrm), uv: sum(m.uv), along: sum(m.along), tip: sum(m.tip), part: sum(m.part), face: sum(m.face), own: sum(m.own),
    gained: m.gained ?? null, twist: m.twist ?? null, tubes: m.tubes ?? null, elbow: m.elbow ?? null, pick: pick(m.pos, 3), pickUv: pick(m.uv, 2) }
}
const SHIFT = [0, -4, -13, -20, -22, -24, -25, -26, -28, -29, -30, -14]
const palm: Array<[number, number]> = [[0, -0.3], [0.4, -0.45], [0.9, -0.35], [1.05, 0], [0.95, 0.4], [0.5, 0.5], [0.05, 0.35], [-0.1, 0]]
const kinds = {
  bust,
  figure,
  short: { ...figure, shortSleeve: 0.3, drawnRadius: bust.radius.map((r) => r * 1.4) },
  worn: { ...figure, shortSleeve: 0.35, drawnRadius: bust.radius.map((r) => r * 1.6) },
  bare: { ...bust, cuff: 0.1, bare: 18, bareShift: 3 },
  lined: { ...figure, restCuff: 1.08, cuffFrom: 0.85, restBand: [0.2, 0.25] as [number, number] },
  // Their forearms' sleeves drawn off their bones.
  shifted: { ...bust, foreShift: SHIFT },
  shiftedBare: { ...bust, cuff: 0.35, bare: 18, bareShift: 3, foreShift: SHIFT },
  shiftedFigure: { ...figure, restCuff: 1.08, cuffFrom: 0.85, foreShift: SHIFT.map(s => -s) },
  palmed: { ...bust, palmOutline: palm, hiddenFingers: [2], keyProfile: [[], [5, 6, 5, 4]], fingerProfile: [[5, 5, 4], [], [6, 6, 5, 4, 3]] },
}
out.meshModels = kinds
const meshes: Record<string, unknown> = {}
// A hand's knuckles drawn in toward its middle finger's, as a hand turning from palm to back draws them.
const squeezed = (hand: Array<[number, number, number]>) => {
  const h = hand.map((q) => [...q] as [number, number, number])
  for (const j of [5, 13, 17]) for (let k = 0; k < 4; k += 1) h[j + k] = h[j + k].map((c, x) => c + (h[9 + k][x] - c) * 0.6) as [number, number, number]
  return h
}
for (const [name, model] of Object.entries(kinds)) {
  const shape = arm3DShape(model as any, 100, 50)
  if (name === 'worn') (shape as any).worn = true
  const motion = new Arm3DMotion(shape, false, shape.restFore === undefined ? 0 : -1)
  const poses = [motion.keyPose(0, shape.rest.s), motion.keyPose(1, shape.rest.s)]
  for (let i = 0; i < 40; i += 1) { motion.wanted = true; motion.step(i / 60) }
  poses.push(motion.pose(shape.rest.s))
  meshes[name] = poses.map((pose, k) => ({
    sleeve: [1, 0.4, 0].map((rest) => summary(arm3DSleeveMesh(shape, pose, rest, 1.3, k === 2 ? 0.4 : undefined))),
    wrist: [1, 0].map((rest) => summary(arm3DWristMesh(shape, pose, rest))),
    hand: summary(arm3DHandMesh(shape, pose, arm3DPalmAsModelled(pose.hand, (model as any).palmOutline))),
    palm: arm3DPalmAsModelled(pose.hand, (model as any).palmOutline),
    // Between gestures, the palm drawn on the raised hand: part and all of the way, and on a hand whose knuckles drew in.
    between: [0.4, 1].map((amount) => summary(arm3DHandMesh(shape, pose, arm3DPalmAsModelled(poses[1].hand, (model as any).palmOutline), poses[1].hand, amount))),
    squeezed: summary(arm3DHandMesh(shape, { ...pose, hand: squeezed(pose.hand) }, arm3DPalmAsModelled(poses[1].hand, (model as any).palmOutline), poses[1].hand, 0.7)),
  }))
  meshes[name + 'Cap'] = arm3DCapReach(shape)
}
out.meshes = meshes
// What of an arm is touched over its forearm's box, its sleeve on its bone and off it, up and a little hung.
{
  const say = { fore: 'f', upper: 'u' }
  out.touched = [bust, kinds.shifted, kinds.shiftedBare].map((model) => {
    const shape = arm3DShape(model, 100, 50)
    const pose = new Arm3DMotion(shape, false, 0).keyPose(1, shape.rest.s)
    return [0, 0.4].map(rest => Array.from({ length: 27 * 23 }, (_, i) => { const at = arm3DTouched(shape, pose, 220 + (i % 27) * 12, 480 + Math.floor(i / 27) * 14, rest); return at ? say[at] : '-' }).join(''))
  })
}
// A bust's arm on its way up, by how much of the way it has come, how exactly it is held, how far it hangs and how its hand is
// turned by itself; a figure's, never.
out.away = [bust, figure].map((model) => {
  const shape = arm3DShape(model, 100, 50)
  const motion = new Arm3DMotion(shape, false, 0)
  const [hung, raised] = [motion.keyPose(0, shape.rest.s), motion.keyPose(1, shape.rest.s)]
  const between = (k: number) => (a: number[], i: number) => a.map((x, j) => x + (raised.hand[i][j] - x) * k)
  return ([[0, 0, 1, 0], [0.1, 0, 0.95, 0], [0.6, 0, 0, 0], [0.8, 0.1, 0.05, 0.6], [0.8, 0.1, 0, -0.65], [0.9, 0.3, 0, 0.7], [1, 1, 0, 0]] as const).map(([k, exact, hanging, turn]) => {
    const on = (a: number[], b: number[]) => a.map((x, i) => x + (b[i] - x) * k)
    const pose: any = { s: on(hung.s, raised.s), e: on(hung.e, raised.e), w: on(hung.w, raised.w), hand: hung.hand.map(between(k)) }
    const [cos, sin, at] = [Math.cos(turn), Math.sin(turn), pose.hand[0]]
    pose.hand = pose.hand.map(([x, y, z]: number[]) => [at[0] + cos * (x - at[0]) - sin * (y - at[1]), at[1] + sin * (x - at[0]) + cos * (y - at[1]), z])
    return arm3DAway(shape, raised.hand, pose, exact, hanging)
  })
})
// Which hands show the same face: one, it mirrored, it squeezed, it turned over.
{
  const sh = arm3DShape(bust, 100, 50)
  const h = new Arm3DMotion(sh, false).keyPose(1, sh.rest.s).hand
  const hands = [h, h.map((q) => [2 * h[0][0] - q[0], q[1], q[2]]), squeezed(h as any), h.map((q) => [q[0], 2 * h[0][1] - q[1], -q[2]])] as Array<Array<[number, number, number]>>
  out.sameFace = hands.map((a) => hands.map((b) => arm3DSameFace(a, b)))
}
// Her body's answer to raised hands: a right wave, then a left chin rest too, then both let go; steps of uneven length.
{
  const carry = new Anime25DGestureCarry()
  const pose = { ...IDENTITY_DRIVER, headRoll: 0.1, headPitch: -0.05, bodyLean: 0.2 }
  const frames: unknown[] = []
  for (let i = 0; i < 150; i += 1) {
    const raised = { L: i >= 40 && i < 80 ? 'chin' : null, R: i < 60 ? 'wave' : i < 70 ? 'point' : null }
    carry.release(pose)
    carry.step(pose, i % 3 === 0 ? 1 / 30 : 1 / 60, raised)
    frames.push([pose.headRoll, pose.headPitch, pose.bodyLean])
  }
  out.carry = { from: [0.1, -0.05, 0.2], frames }
}
// Pixels kept whole, a shoulder bare or worn.
const w = 40
const pixels = new Uint8ClampedArray(w * w * 4)
for (let y = 0; y < w; y += 1) for (let x = 0; x < w; x += 1) if ((x > 5 && x < 25 && y > 5 && y < 30) || (x === 35 && y === 35) || (x > 30 && x < 34 && y < 3)) pixels[(y * w + x) * 4 + 3] = 255
arm3DKeepWhole(pixels, w, w, 0.05)
out.keepWhole = Array.from({ length: w * w }, (_, i) => pixels[i * 4 + 3]).join('')
out.shoulders = [[15, 20, 8], [15, 6, 4], [3, 3, 2], [30, 38, 12]].map(([cx, cy, r]) => arm3DShoulderIsBare(pixels, w, w, cx, cy, r))
// The picture work that needs no canvas, on pictures made up here.
let seed2 = 7
const rnd = () => { seed2 = (seed2 * 1103515245 + 12345) % 2147483648; return seed2 / 2147483648 }
const picture = (w: number, h: number, alpha: (x: number, y: number) => number) => {
  const px = new Uint8Array(w * h * 4)
  for (let y = 0; y < h; y += 1) for (let x = 0; x < w; x += 1) {
    const i = (y * w + x) * 4
    px[i] = Math.floor(rnd() * 256); px[i + 1] = Math.floor(rnd() * 256); px[i + 2] = Math.floor(rnd() * 256); px[i + 3] = alpha(x, y)
  }
  return px
}
const hex = (a: ArrayLike<number>) => Array.from(a, (v) => v.toString(16).padStart(2, '0')).join('')
const ring = picture(32, 64, (x, y) => ((x * 7 + y * 3) % 11 < 4 && y % 9 !== 0) ? 255 : 0)
out.ringIn = hex(ring)
const ring2 = ring.slice(); ringFill(ring2, 32, 64); out.ringFill = hex(ring2)
const ring3 = ring.slice(); ringFill(ring3, 32, 64, 3); out.ringInset = hex(ring3)
const spread = ring.slice(); spreadFill(spread, 32, 64); out.spreadFill = hex(spread)
const sleeveRows = picture(24, 50, () => 255)
for (let y = 20; y < 30; y += 1) for (let x = 0; x < 24; x += 1) if ((x + y) % 3 === 0) sleeveRows.set([238, 205, 190], (y * 24 + x) * 4)
out.bareIn = hex(sleeveRows)
const bare2 = sleeveRows.slice(); bareBelowSleeve(bare2, 24, 50, 0.3, 0.5, [240, 210, 196], [210, 170, 160]); out.bareBelow = hex(bare2)
const cuff = picture(20, 50, (x, y) => (y > 2 ? 255 : 0))
for (let y = 38; y < 44; y += 1) for (let x = 0; x < 20; x += 1) cuff.set([120, 118, 116], (y * 20 + x) * 4)
out.cuffIn = hex(cuff)
const cuff2 = cuff.slice(); clothCuffMouth(cuff2, 20, 50); out.cuffMouth = hex(cuff2)
const aw = 60
const ah = 80
const gesture = new Uint8ClampedArray(picture(aw, ah, (x, y) => ((x - 30) ** 2 + (y - 40) ** 2 < 600 ? 255 : (x + y) % 5 === 0 ? 120 : 0)))
const portraitPx = new Uint8ClampedArray(picture(aw, ah, (x, y) => (x < 45 && y > 10 ? 255 : 0)))
const front = new Uint8ClampedArray(picture(aw, ah, (x, y) => (y < 15 && x > 20 ? 200 : 0)))
const portraitArm = Float32Array.from({ length: aw * ah }, (_, i) => ((i % aw) > 10 && (i % aw) < 30 ? 0.7 : 0))
const small = { ...bust, raised: { shoulder: [30, 10, 0], elbow: [20, 40, 10], wrist: [35, 70, 20] }, radius: bust.radius.map((r) => r / 6) } as any
for (const still of [false, true]) {
  const u = arm3DUpperArmAlone(gesture, portraitPx, front, aw, ah, small, 1.3, portraitArm, still)
  out[still ? 'upperStill' : 'upper'] = { over: hex(u.over), beside: hex(u.beside), fore: u.fore ? hex(u.fore) : null, foreFront: u.foreFront ? hex(u.foreFront) : null }
}
// The sleeve drawn off its bone; and the layer split so, its sleeve on its bone and off it.
// (Its forearm toward the viewer, seen at two thirds of its length: its sleeve is drawn off by as much less.)
const off = { ...small, raised: { ...small.raised, wrist: [35, 70, 48] }, foreShift: SHIFT.map(s => s / 6) }
for (const still of [false, true]) {
  const u = arm3DUpperArmAlone(gesture, portraitPx, front, aw, ah, off, 1.3, portraitArm, still)
  out[still ? 'upperAsideStill' : 'upperAside'] = { over: hex(u.over), beside: hex(u.beside), fore: u.fore ? hex(u.fore) : null, foreFront: u.foreFront ? hex(u.foreFront) : null }
}
// What lies over the upper sleeve, and where the held arm is cut away, a sleeve on its bone and off it.
out.overAside = [kinds.shifted, kinds.shiftedFigure].map((model) => {
  const shape = arm3DShape(model as any, 100, 50)
  return forearmOver(shape, new Arm3DMotion(shape, false).keyPose(1, shape.rest.s))
})
const page = installPaintPage()
out.groundAside = [small, off].map(model => hex(runSteps(arm3DGroundClipSteps([[[0, 0], [aw, 0], [aw, ah], [0, ah]]], model.raised.shoulder, model.raised.elbow, model.raised.wrist, 40, 6, function* (rect) {
  return new Uint8ClampedArray(rect.w * rect.h * 4)
}, false, arm3DForeAside(model)))!.pixels))
out.split = [small, off].map(model => hex(splitArm3DLayer({ pixels: gesture, width: aw, height: ah }, { ...model, hand: model.hand.map(([x, y]: number[]) => [x / 6, y / 6]) }, 1.3, { whole: portraitPx, arm: new Uint8ClampedArray(portraitPx.length), near: front }).arm))
page.restore()
out.upperIn = { gesture: hex(gesture), portrait: hex(portraitPx), front: hex(front), arm: Array.from(portraitArm) }
const disk = new Uint8ClampedArray(picture(200, 200, (x, y) => ((x - 100) ** 2 + (y - 100) ** 2 < 80 ** 2 ? 255 : 0)))
for (let y = 0; y < 200; y += 1) for (let x = 0; x < 200; x += 1) { const i = (y * 200 + x) * 4; const r = Math.hypot(x - 100, y - 100); if (r < 80) disk.set(r > 74 ? [120, 110, 105] : [200, 180, 170], i) }
out.ink = arm3DInk(disk, 200, 200)
const sh = arm3DShape(bust, 100, 50)
const handPx = new Uint8ClampedArray(picture(aw, ah, (x, y) => (x > 5 && y > 5 ? 255 : 0)))
out.handIn = hex(handPx)
out.wristTone = [arm3DWristTone(handPx, aw, ah, sh, (x, y) => [(x - 270) / 2, (y - 400) / 2]), arm3DWristTone(handPx, aw, ah, { ...sh, restFore: 200 } as any, (x, y) => [(x - 270) / 2, (y - 400) / 2])]
// An arm solid within three pixels of its box's edge over eleven rows of twenty on the left, ten on the right.
const cutPx = new Uint8ClampedArray(12 * 20 * 4)
for (let y = 0; y < 20; y += 1) for (let x = 0; x < 12; x += 1) cutPx[(y * 12 + x) * 4 + 3] = x >= (y < 11 ? 2 : 3) && x <= (y < 10 ? 9 : 8) ? 201 : 200
const cutLayers = [{ rest: [0, 10, 0, 90, 50, 50, 99.8, 40] }, { rest: [100, 0, 100, 100, 3, 3] }]
out.cutEdge = { alpha: hex(cutPx), at: [[-1, 100, 0], [1, 100, 0], [1, 99, 0], [-1, 100, -3], [-1, 100, -4]].map(([to, height, body]) => arm3DCutEdge(cutLayers, { pixels: cutPx, width: 12, height: 20 }, [{ rest: [body, 50] }], to, height)) }
const handM = arm3DHandMesh(sh, new Arm3DMotion(sh, false).keyPose(1, sh.rest.s), null)
const [puv, pwt] = arm3DProject(handM, (x, y) => [x / 300, y / 500])
out.project = { uv: Array.from(puv).filter((_, i) => i % 37 === 0), wt: Array.from(pwt).filter((_, i) => i % 19 === 0) }
// A cape drawn over an upper arm hanging from (60, 30) to (70, 110): cut, meshed, and moved as the arm lifts.
const cw = 140
const chh = 180
const cape = new Uint8Array(cw * chh * 4)
for (let y = 0; y < chh; y += 1) for (let x = 0; x < cw; x += 1) {
  const inCape = y > 20 && y < 120 && x > 40 + y * 0.1 && x < 100 + y * 0.2
  const inBody = x < 45 && y > 30
  if (inCape || inBody) cape[(y * cw + x) * 4 + 3] = inCape ? 255 : 200
}
const clothCut = cutArm3DCloth(cape, cw, chh, [60, 30], [70, 110], 14, 1)!
out.clothCut = { piece: hex(clothCut.piece), seam: hex(clothCut.seam), box: [clothCut.x0, clothCut.y0, clothCut.x1, clothCut.y1] }
const clothMesh = arm3DClothMesh(clothCut, cw, 6)!
out.clothMesh = { pos: Array.from(clothMesh.pos), idx: Array.from(clothMesh.idx), fromSeam: Array.from(clothMesh.fromSeam), links: Array.from(clothMesh.links), near: clothMesh.near }
out.clothOver = [[0, 10], [5, 10], [19, 10], [25, 10]].map(([d, r]) => arm3DClothOver(d, r))
const n = clothMesh.pos.length / 2
const restCloth = new Float32Array(n * 3)
const pins = new Float32Array(n)
for (let i = 0; i < n; i += 1) {
  restCloth[i * 3] = clothMesh.pos[i * 2]; restCloth[i * 3 + 1] = clothMesh.pos[i * 2 + 1]; restCloth[i * 3 + 2] = arm3DClothOver(Math.abs(clothMesh.pos[i * 2] - 65), 14)
  const t = (clothMesh.pos[i * 2 + 1] - 30) / 80
  pins[i] = arm3DClothPin(t, clothMesh.fromSeam[i])
}
out.clothPins = Array.from(pins)
const sim = new Arm3DClothSim(restCloth, pins, clothMesh.links, clothMesh.near, 80, clothMesh.idx)
const clothFrames: unknown[] = []
for (let i = 0; i < 60; i += 1) {
  const lift = Math.min(1, i / 20) * (i < 40 ? 1 : Math.max(0, 1 - (i - 40) / 15))
  const elbow: [number, number, number] = [70 + 40 * lift, 110 - 60 * lift, 10 * lift]
  const to = new Float32Array(restCloth)
  for (let k = 0; k < n; k += 1) if (pins[k] >= 1) { to[k * 3] += 3 * lift; to[k * 3 + 1] -= 2 * lift }
  sim.step(to, [{ a: [60, 30, 0], b: elbow, r: 14, worn: true }, { a: elbow, b: [elbow[0] + 50 * lift, elbow[1] + 60, 0], r: 11 }], lift, i === 30 ? 0.05 : 1 / 60)
  if (i % 6 === 5) clothFrames.push({ x: Array.from(sim.x), off: clothOff(sim, restCloth) })
}
sim.settle(restCloth, 0.5)
out.cloth = { frames: clothFrames, settled: Array.from(sim.x) }
// (Drawn in one patch across the seam, its cloth with gaps of its own.)
const patch = picture(32, 64, (x, y) => (x < 9 || x > 27) && y > 11 && y < 30 ? 255 : 0)
const cloth = picture(32, 64, (x, y) => (x * 5 + y) % 7 < 5 ? 255 : 0).map((v, i) => i % 4 === 3 ? v : 255 - v)
out.patchIn = hex(patch); out.patchCloth = hex(cloth)
clothFill(patch, cloth.slice(), 32, 64, 5); out.clothFill = hex(patch)
console.log(JSON.stringify(out))
