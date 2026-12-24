// The modelled arm's passes over its own target after it is drawn (arm3dView.ts): the whole drawn hand laid where the
// modelled one falls short, and the shadow in the gaps between fingers and the skin in small holes.
import type { Arm3DGpuMesh, Arm3DLayout, Arm3DProgram } from './arm3dGpu'
import type { V3 } from './arm3dMath'
import type { Arm3DMesh } from './arm3dMesh'
import type { Arm3DFrame, Arm3DPose, Arm3DShape } from './arm3dMotion'
import type { Arm3DTarget } from './arm3dTarget'
import type { Arm3DBound } from './arm3dView'
import { handExactness, len, norm, similarity2D, smoothstep, sub } from './arm3dMath'
import { arm3DFlatHand } from './arm3dMotion'

/** The hand and wrist only where they are: the program's other attributes read as nothing. */
export const ARM3D_SOLID_LAYOUT: Arm3DLayout = [['aPos', 'pos', 3], ['aNrm', 'nrm', 3]]

/** What these passes draw with: the view's context, its programs, and the hand and wrist as drawHand sent them. */
export interface Arm3DPassKit {
  gl: WebGL2RenderingContext
  /** No arrays: the full-screen passes make their triangle from the vertex's number. */
  vao: WebGLVertexArrayObject
  handProgram: Arm3DProgram
  gapProgram: Arm3DProgram
  gap2Program: Arm3DProgram
  wholeProgram: Arm3DProgram
  wrist: Arm3DGpuMesh
  hand: Arm3DGpuMesh
}

/** Where the sleeve's and the hand's programs put a vertex: on the canvas, in depth's range, nothing set back. */
export function setArm3DPlacing(p: Arm3DProgram, frame: Arm3DFrame, px: number): void {
  p.set2f('uSize', frame.view.width, frame.view.height)
  p.set1f('uDepth', 6000 * px)
  p.set1f('uBack', 0)
}

/**
 * How far a bust's arm at `pose` is from its gesture's drawing: its hand from where that is (there it is laid on with all
 * the drawing has about it, elsewhere alone); and its forearm from the way it goes from the hand there, whatever way the
 * hand is turned in the picture (as drawn, the wrist is the drawn one). `exact`: how near the drawing it is held
 * (Arm3DHeld); `hanging`: how far it hangs, where it is neither. None of a figure's.
 */
export function arm3DAway(shape: Arm3DShape, drawnHand: readonly V3[], pose: Arm3DPose, exact: number, hanging: number): [number, number] {
  if (!arm3DFlatHand(shape)) return [0, 0]
  // (Let down, a forearm's angle to its hand passes the drawn one by chance: its picture stays off, once off.)
  const up = smoothstep(0, 0.1, 1 - hanging)
  const a = sub(drawnHand[9], drawnHand[0])
  const b = sub(pose.hand[9], pose.hand[0])
  const turn = Math.atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1])
  const c = Math.cos(turn)
  const s = Math.sin(turn)
  const [x, y, z] = norm(sub(shape.raised.w, shape.raised.e))
  const off = len(sub(norm(sub(pose.w, pose.e)), [c * x - s * y, s * x + c * y, z]))
  return [up * (1 - smoothstep(0, 0.5, exact)), up * Math.max(smoothstep(0.5, 0.75, off), smoothstep(0, 0.1, hanging))]
}

/** The gap shadow and small holes, from the arm just drawn, within the hand's box. */
export function drawArm3DGap(kit: Arm3DPassKit, bound: Arm3DBound, pose: Arm3DPose, hand: Arm3DMesh, frame: Arm3DFrame, t: Arm3DTarget, px: number): void {
  const gl = kit.gl
  const d = bound.shape
  const toBuffer = t.width / frame.view.width
  const hs = len(sub(pose.hand[9], pose.hand[0]))
  let x0 = Infinity
  let y0 = Infinity
  let x1 = -Infinity
  let y1 = -Infinity
  for (let i = 0; i < hand.pos.length; i += 3) {
    x0 = Math.min(x0, hand.pos[i])
    x1 = Math.max(x1, hand.pos[i])
    y0 = Math.min(y0, hand.pos[i + 1])
    y1 = Math.max(y1, hand.pos[i + 1])
  }
  const box = (pad: number): [number, number, number, number] | null => {
    const bx0 = Math.max(0, Math.floor((x0 - pad) * toBuffer))
    const bx1 = Math.min(t.width, Math.ceil((x1 + pad) * toBuffer))
    // Buffer rows count up from the bottom.
    const by0 = Math.max(0, Math.floor(t.height - (y1 + pad) * toBuffer))
    const by1 = Math.min(t.height, Math.ceil(t.height - (y0 - pad) * toBuffer))
    return bx1 > bx0 && by1 > by0 ? [bx0, by0, bx1 - bx0, by1 - by0] : null
  }
  const inner = box(hs * 0.4)
  const outer = box(hs * 0.4 + 14 * px)
  if (!inner || !outer) return
  const step: [number, number] = [px * toBuffer / t.width, px * toBuffer / t.height]
  const holeTone = d.shade.map((v, i) => (v * 0.7 + d.skin[i] * 0.3) / 255)
  const tone = d.shade.map((v, i) => (v * 0.55 + d.line[i] * 0.45) / 255)
  gl.disable(gl.BLEND)
  // The hand and wrist alone, solid: with the sleeve (a portrait's coat drawn over it) and the drawing laid on
  // the arm counted, a stretch of the body by the wrist they close in would be taken for a hole and filled with skin.
  gl.bindFramebuffer(gl.FRAMEBUFFER, t.cover)
  gl.viewport(0, 0, t.width, t.height)
  gl.disable(gl.SCISSOR_TEST)
  gl.clearColor(0, 0, 0, 0)
  gl.clear(gl.COLOR_BUFFER_BIT)
  gl.enable(gl.SCISSOR_TEST)
  gl.scissor(...outer)
  const h = kit.handProgram
  gl.useProgram(h.program)
  setArm3DPlacing(h, frame, px)
  h.set1f('uPush', 0)
  h.set1f('uAlpha', 1)
  h.set1f('uExact', 0)
  h.set4f('uSolid', 1, 1, 1, 1)
  // As drawHand sent them this frame.
  kit.wrist.bind(h, ARM3D_SOLID_LAYOUT)
  gl.drawElements(gl.TRIANGLES, kit.wrist.count, gl.UNSIGNED_INT, 0)
  kit.hand.bind(h, ARM3D_SOLID_LAYOUT)
  gl.drawElements(gl.TRIANGLES, kit.hand.count, gl.UNSIGNED_INT, 0)
  h.set4f('uSolid', 0, 0, 0, 0)
  // What the drawn hand laid under it fills is no hole or gap.
  drawArm3DWhole(kit, bound, pose, frame, t, px, true)
  gl.bindVertexArray(kit.vao)
  gl.bindFramebuffer(gl.FRAMEBUFFER, t.mask)
  gl.viewport(0, 0, t.width, t.height)
  gl.disable(gl.SCISSOR_TEST)
  gl.clearColor(0, 0, 0, 0)
  gl.clear(gl.COLOR_BUFFER_BIT)
  gl.enable(gl.SCISSOR_TEST)
  gl.scissor(...outer)
  const g = kit.gapProgram
  gl.useProgram(g.program)
  gl.activeTexture(gl.TEXTURE0)
  gl.bindTexture(gl.TEXTURE_2D, t.resolvedTexture)
  g.set1i('uSrc', 0)
  gl.activeTexture(gl.TEXTURE1)
  gl.bindTexture(gl.TEXTURE_2D, t.coverTexture)
  g.set1i('uCov', 1)
  gl.activeTexture(gl.TEXTURE0)
  g.set2f('uPixel', 1 / t.width, 1 / t.height)
  g.setv('uStep', 2, step)
  g.set1f('uSigma', Math.max(1.5, hs / px * 0.03))
  g.set1f('uReach', hs / px * 0.25)
  g.setv('uHoleTone', 3, holeTone)
  g.setv('uSkin', 3, d.skin.map((c) => c / 255))
  gl.drawArrays(gl.TRIANGLES, 0, 3)
  gl.bindFramebuffer(gl.FRAMEBUFFER, t.resolved)
  gl.scissor(...inner)
  const g2 = kit.gap2Program
  gl.useProgram(g2.program)
  gl.bindTexture(gl.TEXTURE_2D, t.maskTexture)
  g2.set1i('uMask', 0)
  g2.set2f('uPixel', 1 / t.width, 1 / t.height)
  g2.setv('uStep', 2, step)
  g2.setv('uTone', 3, tone)
  g2.setv('uHoleTone', 3, holeTone)
  gl.enable(gl.BLEND)
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
  gl.drawArrays(gl.TRIANGLES, 0, 3)
  gl.disable(gl.SCISSOR_TEST)
  gl.bindVertexArray(null)
}

/**
 * The whole drawn hand, held as drawn, where it lies now: into the bound target over what is drawn (the caller
 * keeps it off the modelled hand), or (`solid`) only where it lies, for the gap pass's cover, the hand's mark on
 * the figure's surface for the light, and the way made for it through what stands in front of the upper arm.
 */
export function drawArm3DWhole(kit: Arm3DPassKit, bound: Arm3DBound, pose: Arm3DPose, frame: Arm3DFrame, t: Arm3DTarget, px: number, solid: boolean): void {
  // In the drawn shape and raised: the shape alone would hold the hanging hand too, and the picture would show by it
  // at rest where the figure's edge cuts the modelled hand off. Not only where it was drawn: a bust's hand held
  // elsewhere is its drawing still, turned and sized. (A standing figure's hand is modelled whole.)
  const flat = arm3DFlatHand(bound.shape)
  const exact = bound.full ? handExactness(bound.drawnHand, pose.hand, px, 1, 4, flat) * Math.max(frame.held?.near ?? 0, flat ? smoothstep(0, 0.3, 1 - frame.hanging) : 0) : 0
  if (exact <= 0) return
  const gl = kit.gl
  // This frame's hand to the drawn one, as one turn, scale and shift.
  const was = bound.drawnHand
  const fit = similarity2D(pose.hand, was)
  if (!fit) return
  const p = kit.wholeProgram
  gl.useProgram(p.program)
  gl.bindVertexArray(kit.vao)
  gl.activeTexture(gl.TEXTURE1)
  gl.bindTexture(gl.TEXTURE_2D, bound.full)
  p.set1i('uFull', 1)
  gl.activeTexture(gl.TEXTURE0)
  gl.bindTexture(gl.TEXTURE_2D, bound.hand)
  p.set1i('uHand', 0)
  p.set4f('uFullMap', ...bound.fullMap)
  p.set4f('uPicMap', ...bound.drawnPic)
  p.set2f('uToView', frame.view.width / t.width, frame.view.height / t.height)
  p.set1f('uRows', t.height)
  p.setv('uRow0', 3, fit[0])
  p.setv('uRow1', 3, fit[1])
  p.set1f('uExact', exact)
  p.set2f('uAway', arm3DAway(bound.shape, bound.drawnHand, pose, frame.held?.exact ?? 0, frame.hanging)[0], flat ? 1 : 0)
  p.set1f('uSolid', solid ? 1 : 0)
  p.set4f('uAxis', was[0][0], was[0][1], was[9][0] - was[0][0], was[9][1] - was[0][1])
  gl.drawArrays(gl.TRIANGLES, 0, 3)
}
