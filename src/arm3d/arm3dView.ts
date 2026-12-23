import type { Steps } from '../bind/steps'
import type { Arm3DBakePass, Arm3DBaking } from './arm3dBake'
import type { Arm3DPassKit } from './arm3dGap'
import type { Arm3DLayout } from './arm3dGpu'
import type { V3 } from './arm3dMath'
import type { Arm3DMesh } from './arm3dMesh'
import type { Arm3DFrame, Arm3DPose, Arm3DShape } from './arm3dMotion'
import type { Arm3DPicture } from './arm3dPrepare'
import type { Arm3DSurface } from './arm3dSurface'
import type { Arm3DTarget } from './arm3dTarget'
import { runSteps } from '../bind/steps'
import { ARM3D_BAKE_LAYOUT, ARM3D_ELBOW_SIZE, arm3DBakeSteps } from './arm3dBake'
import { ARM3D_SOLID_LAYOUT, arm3DAway, drawArm3DGap, drawArm3DWhole, setArm3DPlacing } from './arm3dGap'
import { Arm3DGpuMesh, Arm3DProgram } from './arm3dGpu'
import { arm3DBand } from './arm3dLook'
import { handExactness, len, smoothstep, sub } from './arm3dMath'
import { arm3DBareFromElbow, arm3DHandMesh, arm3DSleeveMesh, arm3DWristBare, arm3DWristMesh } from './arm3dMesh'
import { arm3DFlatHand, liftForearm, wristOverUpper } from './arm3dMotion'
import { ARM3D_INK, arm3DProject } from './arm3dPrepare'
import { BAKE_FS, BAKE_VS, COMPOSITE_FS, FULL_VS, GAP2_FS, GAP_FS, HAND_FS, HAND_VS, HELD_FS, HELD_VS, SLEEVE_FS, SLEEVE_VS, WHOLE_FS } from './arm3dShaders'
import { markArm3DHand } from './arm3dSurface'
import { arm3DTexture, createArm3DTarget, dropArm3DTarget, setArm3DGround } from './arm3dTarget'

export type { Arm3DBakePass } from './arm3dBake'
export type { Arm3DFrame } from './arm3dMotion'

const SLEEVE_LAYOUT: Arm3DLayout = [...ARM3D_BAKE_LAYOUT, ['aOwn', 'own', 2]]
/** The sleeve where the upper arm is marked: where it is, which way it faces and its rows; no picture is read. */
const MARK_LAYOUT: Arm3DLayout = [['aPos', 'pos', 3], ['aNrm', 'nrm', 3], ['aUv', 'uv', 2]]
const HELD_LAYOUT: Arm3DLayout = [['aPos', 'pos', 2], ['aUv', 'uv', 2]]
const HAND_LAYOUT: Arm3DLayout = [['aPos', 'pos', 3], ['aNrm', 'nrm', 3], ['aUv', 'uv', 2], ['aPic', 'pic', 2], ['aWt', 'wt', 1], ['aHangPic', 'hangPic', 2], ['aHangWt', 'hangWt', 1], ['aAlong', 'along', 1], ['aFace', 'face', 1]]
/** The portrait's arm laid under the tube near its rest: its rectangle's corners, the whole picture on them. */
const REST_UV = [0, 0, 1, 0, 1, 1, 0, 1]
const REST_IDX = [0, 1, 2, 0, 2, 3]
/** A bust's sleeve on its way between gestures: the uniforms of the first other gesture's drawing, then the second's. */
const ALSO = [
  { tex: 'uTexB', lifted: 'uLiftedB', band: 'uBandB', elbow: 'uElbowB' },
  { tex: 'uTexC', lifted: 'uLiftedC', band: 'uBandC', elbow: 'uElbowC' },
] as const

/** A stencil bit of the figure's own buffer: the upper arm, where what the portrait draws over it stays in front. */
export const ARM3D_STENCIL = 16

/**
 * One arm's own meshes on the GPU, made as it is first drawn: another arm's numbers are never written over them,
 * so what an arm draws again unchanged is not sent again.
 */
interface Arm3DOwn {
  /** The portrait's arm laid under the tube near its rest, and the gesture's drawing laid on the arm held there. */
  rest: Arm3DGpuMesh
  held: Arm3DGpuMesh
  sleeve: Arm3DGpuMesh
  /** The sleeve as the upper arm is marked: the sleeve's own vertex arrays, its indices the stretches marked. */
  marked: Arm3DGpuMesh
  wrist: Arm3DGpuMesh
  hand: Arm3DGpuMesh
  /** The view's passes over this arm's wrist and hand. */
  kit: Arm3DPassKit
}

/** One gesture's arm, bound: its model, its textures and where its pictures lie on its meshes. */
export interface Arm3DBound {
  shape: Arm3DShape
  /** Document pixels to a reference pixel (a bust drawn 540 wide): the arm's drawn sizes (outlines, gaps) are in these. */
  px: number
  sleeve: WebGLTexture
  /** The sleeve with the gesture's own drawing where the portrait wears a band only while hanging (`restBand`). */
  lifted?: WebGLTexture
  hand: WebGLTexture
  /** The gesture's layer itself: seen through where it drew what the portrait has, so opaque where it drew the hand. */
  drawn: WebGLTexture
  /** The gesture's whole drawn hand, if its import kept one, and where it lies (offset, scale) on the gesture's layer. */
  full: WebGLTexture | null
  fullMap: [number, number, number, number]
  /** The drawn pose's place to the gesture layer's texture: u = (x - [0]) * [2], v = (y - [1]) * [3]. */
  drawnPic: [number, number, number, number]
  armMask: WebGLTexture
  /** Playback's own: how far round the elbow's rings turned last frame. */
  elbowTwist?: number
  /** A standing figure's: the arm layer about its shoulder where the portrait shows it (on the arm mask's rectangle). */
  cap?: WebGLTexture
  /** The arm mask's rectangle on the playback canvas, as a share of it. */
  maskRect: [number, number, number, number]
  /** Each hand vertex's place in the hand texture and how much of it to take (at the drawn pose). */
  handPic: Float32Array
  handWt: Float32Array
  /** The same for the wrist in the hand texture, raised, and in the arm mask, hanging. */
  wristPic: Float32Array
  wristWt: Float32Array
  wristHangPic: Float32Array
  wristHangWt: Float32Array
  /** A standing figure's: the hand in the arm mask as it hangs, where the portrait draws it (a bust's is off the picture). */
  handHangPic?: Float32Array
  handHangWt?: Float32Array
  /** Each sleeve vertex's place on the playback canvas (a share of it) as the arm hangs. */
  hangPic: Float32Array
  palm: Array<[number, number]> | null
  wristTone: [number, number, number]
  /** How dark the sleeve's outline is, of its cloth (`arm3DInk`); as ever (`ARM3D_INK`) where not given. */
  ink?: number
  /** A bust's: what its elbow's own pieces wear lifted, the gesture's drawing of the elbow laid out on them (`ARM3D_ELBOW_CHART`). */
  elbow?: WebGLTexture
  /** The drawn pose's hand, for how near the hand is to it. */
  drawnHand: V3[]
  /** Its elbow and wrist at the drawn pose. */
  drawnFore: [e: V3, w: V3]
  /** Its own cuff: `shape`'s is where the sleeve ends now, on its way from another gesture's. */
  drawnCuff: number
  /** The gesture's drawing of its upper arm and elbow alone (in the gesture layer's texture space), laid under the arm held there. Null (as the three below) for a bust, whose arm is the modelled one alone (its hand still wears the whole drawn hand, `full`). */
  held: WebGLTexture | null
  /** The same where the body under the drawn arm keeps the portrait's arm: laid on whether or not the sleeve covers it. */
  heldBeside: WebGLTexture | null
  /** The drawn forearm of a gesture holding it still, laid over the arm after its hand; null for a wave. */
  heldFore: WebGLTexture | null
  /** Its share where the portrait draws in front of its arm, laid on only as the arm is all but held where drawn. */
  heldForeFront: WebGLTexture | null
  /** Where the arm held is cut away (the drawing's own ground about its upper arm), on `rect` of the canvas; null when nowhere. */
  groundClip: { texture: WebGLTexture; rect: [number, number, number, number] } | null
  /** The portrait's arm as it hangs (its arm layers, on `rect` of the canvas), and the hanging arm's points there. */
  restArm: { texture: WebGLTexture; rect: [number, number, number, number]; at: number[] }
}

/** What a modelled arm is at a pixel (`Arm3DView.pickAt`). */
export interface Arm3DPick {
  /** How opaque it is there (0…1). */
  alpha: number
  /** Whether what the portrait draws in front of its upper arm is drawn over it there (`markUpperArm`). */
  upper: boolean
  /** Whether its forearm or hand is there, over what lies on its upper arm. */
  crossed: boolean
}

/** Nowhere in a picture: past its edge by far, where the hand's shading takes none of it (at its corner, 0, it would). */
const OFF_PICTURE = -1e3

/**
 * Where each vertex of `wrist` (the bare forearm too), as it is at `pose`, lies in the gesture's picture, and how
 * squarely that saw it. As bound where that was for a wrist of these rings. A forearm on its way from another gesture's
 * cuff, or bent so its cuff is further off the hand than drawn, has others: its place is found anew, at the drawn pose
 * with the cuff it has now. Not with more of it bare than was drawn, which has its sleeve there; that has no picture.
 */
export function arm3DWristPic(bound: Pick<Arm3DBound, 'shape' | 'drawnHand' | 'drawnFore' | 'drawnCuff' | 'drawnPic' | 'wristPic' | 'wristWt'>, wrist: Arm3DMesh, pose: Arm3DPose, hanging: number): [Float32Array, Float32Array] {
  const { shape, drawnHand, drawnFore: [e, w], drawnCuff, drawnPic: [x0, y0, kx, ky], wristPic, wristWt } = bound
  const n = wrist.pos.length / 3
  if (wristPic.length === n * 2) return [wristPic, wristWt]
  if (hanging >= 1 || shape.cuff < drawnCuff - 1e-3) return [new Float32Array(n * 2).fill(OFF_PICTURE), new Float32Array(n)]
  const drawn = arm3DWristMesh(shape, { s: e, e, w, hand: drawnHand }, 0, arm3DWristBare(shape, pose, hanging))
  return arm3DProject(drawn, (x, y) => [(x - x0) * kx, (y - y0) * ky])
}

/**
 * Draws the modelled gesture arm into the figure's own WebGL context: into a
 * target of its own (antialiased, with depth), the gap shadow between the
 * fingers over it, then onto the figure.
 */
export class Arm3DView {
  private sleeveProgram: Arm3DProgram
  private handProgram: Arm3DProgram
  private bakeProgram: Arm3DProgram
  private gapProgram: Arm3DProgram
  private gap2Program: Arm3DProgram
  private compositeProgram: Arm3DProgram
  private heldProgram: Arm3DProgram
  private wholeProgram: Arm3DProgram
  /** No arrays: the full-screen passes make their triangle from the vertex's number. */
  private vao: WebGLVertexArrayObject
  private bakeMesh: Arm3DGpuMesh
  /**
   * Each bound arm's meshes, until it is released. Kept by its `restArm`: a copy of the bound (a pose drawn again,
   * poseFrame.ts) has the arm's own, so it draws with the arm's meshes and leaves none of its own behind.
   */
  private arms = new Map<Arm3DBound['restArm'], Arm3DOwn>()
  /** This frame's sleeve's places on the canvas, and the marked stretches' indices, kept from frame to frame. */
  private pic = new Float32Array(0)
  private marked = new Uint32Array(0)
  private feet = new Float32Array(32)
  /**
   * The meshes the last draw made, for the marks that follow it in the same frame: made again from the same bound
   * and frame they come out the same, number for number.
   */
  private drawn: { bound: Arm3DBound; frame: Arm3DFrame; sleeve: Arm3DMesh; wrist: Arm3DMesh; hand: Arm3DMesh } | null = null
  private passes: Omit<Arm3DPassKit, 'wrist' | 'hand'>
  private baking: Arm3DBaking
  private target: Arm3DTarget | null = null
  /** What `making` has made so far. */
  private made: Set<WebGLTexture> | null = null

  constructor(private gl: WebGL2RenderingContext) {
    const made: Arm3DProgram[] = []
    const program = (vs: string, fs: string) => {
      const p = new Arm3DProgram(gl, vs, fs)
      made.push(p)
      return p
    }
    try {
      this.sleeveProgram = program(SLEEVE_VS, SLEEVE_FS)
      this.handProgram = program(HAND_VS, HAND_FS)
      this.bakeProgram = program(BAKE_VS, BAKE_FS)
      this.gapProgram = program(FULL_VS, GAP_FS)
      this.gap2Program = program(FULL_VS, GAP2_FS)
      this.compositeProgram = program(FULL_VS, COMPOSITE_FS)
      this.heldProgram = program(HELD_VS, HELD_FS)
      this.wholeProgram = program(FULL_VS, WHOLE_FS)
      this.vao = gl.createVertexArray()
      if (!this.vao) throw new Error('arm vertex array')
    } catch (error) {
      for (const p of made) p.dispose()
      throw error
    }
    // Its buffers and vertex array are made as it is first drawn.
    this.bakeMesh = this.mesh()
    this.passes = { gl, vao: this.vao, handProgram: this.handProgram, gapProgram: this.gapProgram, gap2Program: this.gap2Program, wholeProgram: this.wholeProgram }
    this.baking = { gl, program: this.bakeProgram, mesh: this.bakeMesh, made: (texture) => this.made?.add(texture) }
  }

  /** A mesh of the view's own. Without a buffer a bake has nothing to bake; a frame of a lost context just draws nothing. */
  private mesh(of?: Arm3DGpuMesh): Arm3DGpuMesh {
    return new Arm3DGpuMesh(this.gl, () => {
      if (this.made) throw new Error('arm buffer')
    }, of)
  }

  /** The meshes `bound`'s arm draws with; their buffers and vertex arrays are made as each is first drawn. */
  private own(bound: Arm3DBound): Arm3DOwn {
    let own = this.arms.get(bound.restArm)
    if (!own) {
      const wrist = this.mesh()
      const hand = this.mesh()
      const sleeve = this.mesh()
      own = { rest: this.mesh(), held: this.mesh(), sleeve, marked: this.mesh(sleeve), wrist, hand, kit: { ...this.passes, wrist, hand } }
      this.arms.set(bound.restArm, own)
    }
    return own
  }

  private drop(own: Arm3DOwn): void {
    for (const mesh of [own.rest, own.held, own.sleeve, own.marked, own.wrist, own.hand]) mesh.dispose()
  }

  /** Runs `make`; should it fail, the textures it made here go too, and nothing of it is left in the context. */
  making<T>(make: () => T): T {
    return runSteps(this.makingSteps((function* () {
      return make()
    })()))
  }

  /** `making` for steps: what they make until they end, fail, or are stopped (thrown into). */
  * makingSteps<T>(steps: Steps<T>): Steps<T> {
    const made = new Set<WebGLTexture>()
    this.made = made
    try {
      return yield* steps
    } catch (error) {
      for (const texture of made) this.gl.deleteTexture(texture)
      throw error
    } finally {
      this.made = null
    }
  }

  dispose(): void {
    for (const p of [this.sleeveProgram, this.handProgram, this.bakeProgram, this.gapProgram, this.gap2Program, this.compositeProgram, this.heldProgram, this.wholeProgram]) p.dispose()
    this.bakeMesh.dispose()
    for (const own of this.arms.values()) this.drop(own)
    this.arms.clear()
    this.drawn = null
    this.gl.deleteVertexArray(this.vao)
    this.dropTarget()
  }

  release(bound: Arm3DBound): void {
    if (this.drawn?.bound.restArm === bound.restArm) this.drawn = null
    const own = this.arms.get(bound.restArm)
    if (own) this.drop(own)
    this.arms.delete(bound.restArm)
    for (const t of [bound.sleeve, bound.lifted, bound.elbow, bound.hand, bound.drawn, bound.full, bound.armMask, bound.cap, bound.held, bound.heldBeside, bound.heldFore, bound.heldForeFront, bound.groundClip?.texture, bound.restArm.texture]) {
      if (t) this.gl.deleteTexture(t)
    }
  }

  releaseTexture(t: WebGLTexture): void {
    this.gl.deleteTexture(t)
  }

  /** A picture as a texture (straight colour). */
  picture(picture: Pick<Arm3DPicture, 'pixels' | 'width' | 'height'>, mip = true): WebGLTexture {
    const texture = arm3DTexture(this.gl, picture.width, picture.height, picture.pixels, mip)
    this.made?.add(texture)
    return texture
  }

  bakeSleeve(shape: Arm3DShape, px: number, view: { width: number; height: number }, passes: Arm3DBakePass[]): WebGLTexture {
    return runSteps(this.bakeSleeveSteps(shape, px, view, passes))
  }

  * bakeSleeveSteps(shape: Arm3DShape, px: number, view: { width: number; height: number }, passes: Arm3DBakePass[]): Steps<WebGLTexture> {
    return (yield* arm3DBakeSteps(this.baking, shape, px, view, passes, false)).texture
  }

  /**
   * The texture a bust's elbow's own pieces wear (`ARM3D_ELBOW_CHART`), from the gesture's picture; none where the
   * picture shows next to nothing of the elbow (off its foot, or all under the forearm): a texture with nothing
   * written is black, and the elbow keeps the sleeve's own rows.
   */
  bakeElbow(shape: Arm3DShape, px: number, view: { width: number; height: number }, passes: Arm3DBakePass[]): WebGLTexture | undefined {
    return runSteps(this.bakeElbowSteps(shape, px, view, passes))
  }

  * bakeElbowSteps(shape: Arm3DShape, px: number, view: { width: number; height: number }, passes: Arm3DBakePass[]): Steps<WebGLTexture | undefined> {
    const { texture, written } = yield* arm3DBakeSteps(this.baking, shape, px, view, passes, true)
    if (written >= 0.005 * ARM3D_ELBOW_SIZE * ARM3D_ELBOW_SIZE) return texture
    this.gl.deleteTexture(texture)
    return undefined
  }

  private dropTarget(): void {
    if (this.target) dropArm3DTarget(this.gl, this.target)
    this.target = null
  }

  private ensureTarget(width: number, height: number): Arm3DTarget {
    if (this.target && this.target.width === width && this.target.height === height) return this.target
    this.dropTarget()
    this.target = createArm3DTarget(this.gl, width, height)
    return this.target
  }

  /**
   * The arm into its own target and onto the figure's buffer (bound, `width` × `height`). Leaves the
   * figure's blending as it found it (premultiplied over), depth and culling off. With `surface`, laid on that
   * too (the figure's surface for the light, the same size), not as its colours but flat, at that height (0…1).
   */
  draw(bound: Arm3DBound, frame: Arm3DFrame, width: number, height: number, surface?: Arm3DSurface | null): void {
    const gl = this.gl
    const px = bound.px
    const { t, own, pose, hand, wrist } = this.drawAlone(bound, frame, width, height)
    // Onto the figure.
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
    const c = this.layOn(t, frame, width, height)
    if (surface) {
      gl.bindFramebuffer(gl.FRAMEBUFFER, surface.framebuffer)
      c.set1f('uFlat', surface.height)
      gl.drawArrays(gl.TRIANGLES, 0, 3)
      // Again where its hand and wrist are, at their own height.
      markArm3DHand(gl, this.handProgram, ARM3D_STENCIL, frame, px, [[own.wrist, wrist], [own.hand, hand]], () => drawArm3DWhole(own.kit, bound, pose, frame, t, px, true))
      gl.useProgram(c.program)
      gl.activeTexture(gl.TEXTURE0)
      gl.bindTexture(gl.TEXTURE_2D, t.resolvedTexture)
      c.set1f('uFlat', surface.hand)
      gl.bindVertexArray(this.vao)
      gl.drawArrays(gl.TRIANGLES, 0, 3)
      gl.disable(gl.STENCIL_TEST)
      gl.stencilMask(255)
      gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    }
    gl.bindVertexArray(null)
  }

  /** What of the arm's target is the figure's, onto the framebuffer bound; returns its program, in use. */
  private layOn(t: Arm3DTarget, frame: Arm3DFrame, width: number, height: number): Arm3DView['compositeProgram'] {
    const gl = this.gl
    const c = this.compositeProgram
    gl.useProgram(c.program)
    gl.activeTexture(gl.TEXTURE0)
    gl.bindTexture(gl.TEXTURE_2D, t.resolvedTexture)
    c.set1i('uArm', 0)
    c.set2f('uPixel', 1 / width, 1 / height)
    c.set2f('uToView', frame.view.width / width, frame.view.height / height)
    const feet = Math.min(16, frame.foot.length)
    for (let i = 0; i < feet; i += 1) this.feet.set(frame.foot[i], i * 2)
    if (!feet) this.feet.fill(0, 0, 2)
    c.setv('uFoot[0]', 2, this.feet, Math.max(2, feet * 2))
    c.set1i('uFeet', feet)
    c.set2f('uSides', Math.max(-1e9, frame.sides[0]), Math.min(1e9, frame.sides[1]))
    c.set1f('uAlpha', frame.presence)
    c.set1f('uFlat', 0)
    gl.bindVertexArray(this.vao)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
    return c
  }

  /** The arm into its own target (`resolved`) only. Leaves the figure's buffer bound, the scissor off and blending on. */
  private drawAlone(bound: Arm3DBound, frame: Arm3DFrame, width: number, height: number): { t: Arm3DTarget; own: Arm3DOwn; pose: Arm3DPose; hand: Arm3DMesh; wrist: Arm3DMesh } {
    const gl = this.gl
    const t = this.ensureTarget(width, height)
    const px = bound.px
    const own = this.own(bound)
    const pose = liftForearm(bound.shape, frame.pose)
    gl.bindFramebuffer(gl.FRAMEBUFFER, t.msaa)
    gl.viewport(0, 0, width, height)
    gl.clearColor(0, 0, 0, 0)
    gl.clearDepth(1)
    gl.clearStencil(0)
    gl.stencilMask(255)
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT | gl.STENCIL_BUFFER_BIT)
    gl.disable(gl.STENCIL_TEST)
    gl.disable(gl.SCISSOR_TEST)
    gl.enable(gl.DEPTH_TEST)
    gl.depthFunc(gl.LEQUAL)
    gl.enable(gl.BLEND)
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
    const line = bound.shape.line.map((c) => c / 255 * 0.85)
    if (frame.rest) this.drawHeld(own, bound, frame, bound.restArm.texture, frame.rest.alpha, true)
    const sleeve = this.drawSleeve(own.sleeve, bound, pose, frame, px, line)
    if (bound.held && frame.held && frame.held.near > 0.004) this.drawHeld(own, bound, frame)
    const { hand, wrist } = this.drawHand(own, bound, pose, frame, px, line)
    this.drawn = { bound, frame, sleeve, wrist, hand }
    if (bound.heldFore && frame.held && frame.held.near > 0.004) {
      // Wherever the modelled hand is not (its stencil): the drawn heel of the hand where the model's palm falls
      // short of it too, which a cut-out of the drawn hand would leave open on the body under it.
      gl.enable(gl.STENCIL_TEST)
      gl.stencilFunc(gl.NOTEQUAL, 1, 255)
      gl.stencilOp(gl.KEEP, gl.KEEP, gl.KEEP)
      this.drawHeld(own, bound, frame, bound.heldFore)
      if (bound.heldForeFront && frame.held.exact > 0.004) this.drawHeld(own, bound, frame, bound.heldForeFront, frame.held.exact)
      gl.disable(gl.STENCIL_TEST)
    }
    // Held as drawn, the whole drawn hand wherever the modelled one is not.
    gl.enable(gl.STENCIL_TEST)
    gl.stencilFunc(gl.NOTEQUAL, 1, 255)
    gl.stencilOp(gl.KEEP, gl.KEEP, gl.KEEP)
    gl.disable(gl.DEPTH_TEST)
    drawArm3DWhole(own.kit, bound, pose, frame, t, px, false)
    gl.disable(gl.STENCIL_TEST)
    gl.disable(gl.CULL_FACE)
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, t.msaa)
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, t.resolved)
    gl.blitFramebuffer(0, 0, width, height, 0, 0, width, height, gl.COLOR_BUFFER_BIT, gl.NEAREST)
    drawArm3DGap(own.kit, bound, pose, hand, frame, t, px)
    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    gl.viewport(0, 0, width, height)
    return { t, own, pose, hand, wrist }
  }

  /**
   * What the arm is at a pixel of the figure's buffer (`width` × `height`, `y` down), drawn again by itself to be read:
   * the figure's buffer is left as it is. For a tool's pick, never while a frame is drawn.
   */
  pickAt(bound: Arm3DBound, frame: Arm3DFrame, width: number, height: number, x: number, y: number): Arm3DPick {
    if (!(x >= 0 && y >= 0 && x < width && y < height)) return { alpha: 0, upper: false, crossed: false }
    const gl = this.gl
    const { t } = this.drawAlone(bound, frame, width, height)
    const column = Math.floor(x)
    const row = height - 1 - Math.floor(y)
    const pixel = new Uint8Array(4)
    // As it is laid on the figure (cut where her picture ends), in a target it is done with: `mark` first, and then
    // only within it.
    const read = (mark?: () => void): number => {
      gl.bindFramebuffer(gl.FRAMEBUFFER, t.msaa)
      gl.enable(gl.SCISSOR_TEST)
      gl.scissor(column, row, 1, 1)
      gl.clearColor(0, 0, 0, 0)
      gl.clear(gl.COLOR_BUFFER_BIT)
      mark?.()
      gl.disable(gl.DEPTH_TEST)
      gl.disable(gl.BLEND)
      this.layOn(t, frame, width, height)
      gl.enable(gl.BLEND)
      if (mark) this.endUpperArm()
      gl.bindVertexArray(null)
      gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, t.cover)
      gl.blitFramebuffer(0, 0, width, height, 0, 0, width, height, gl.COLOR_BUFFER_BIT, gl.NEAREST)
      gl.disable(gl.SCISSOR_TEST)
      gl.bindFramebuffer(gl.FRAMEBUFFER, t.cover)
      gl.readPixels(column, row, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixel)
      gl.bindFramebuffer(gl.FRAMEBUFFER, null)
      return pixel[3] / 255
    }
    const alpha = read()
    if (alpha === 0) return { alpha, upper: false, crossed: false }
    return {
      alpha,
      upper: read(() => this.markUpperArm(bound, frame)) > alpha / 2,
      // (Marked all over, less where the forearm or hand is.)
      crossed: read(() => this.markUpperArm(bound, frame, () => this.layOn(t, frame, width, height))) <= alpha / 2,
    }
  }

  /** What is drawn next goes to `framebuffer` (the figure's surface for the light), or with null to the figure's buffer again. */
  drawOnto(framebuffer: WebGLFramebuffer | null): void {
    this.gl.bindFramebuffer(this.gl.FRAMEBUFFER, framebuffer)
  }

  /** The sleeve as posed, its elbow turned the way it was last frame (afresh once the arm hangs). */
  private sleeveMesh(bound: Arm3DBound, pose: Arm3DPose, frame: Arm3DFrame, px: number): Arm3DMesh {
    const m = arm3DSleeveMesh(bound.shape, pose, frame.hanging, px, frame.hanging >= 1 ? undefined : bound.elbowTwist)
    bound.elbowTwist = m.twist
    return m
  }

  /** The sleeve, outline and all; returns its mesh. */
  private drawSleeve(mesh: Arm3DGpuMesh, bound: Arm3DBound, pose: Arm3DPose, frame: Arm3DFrame, px: number, line: number[]): Arm3DMesh {
    const gl = this.gl
    const p = this.sleeveProgram
    const m = this.sleeveMesh(bound, pose, frame, px)
    const n = m.pos.length / 3
    if (this.pic.length < n * 2) this.pic = new Float32Array(n * 2)
    const pic = this.pic
    const hung = Math.min(bound.hangPic.length, n * 2)
    for (let i = 0; i < hung; i += 1) pic[i] = bound.hangPic[i]
    // Points the hanging sleeve has not (past the elbow, bent) take where they are now.
    for (let i = bound.hangPic.length / 2; i < n; i += 1) {
      pic[i * 2] = m.pos[i * 3] / frame.view.width
      pic[i * 2 + 1] = m.pos[i * 3 + 1] / frame.view.height
    }
    gl.useProgram(p.program)
    // (The mesh's own arrays are never changed once made: one sent already, by this frame's draw before, is not gone through again.)
    mesh.sendKept('pos', m.pos)
    mesh.sendKept('nrm', m.nrm)
    mesh.sendKept('uv', m.uv)
    mesh.send('pic', pic, n * 2)
    if (m.own) mesh.sendKept('own', m.own)
    else mesh.send('own', null, n * 2)
    mesh.indicesKept(m.idx)
    mesh.bind(p, SLEEVE_LAYOUT)
    const count = mesh.count
    setArm3DPlacing(p, frame, px)
    gl.activeTexture(gl.TEXTURE0)
    gl.bindTexture(gl.TEXTURE_2D, bound.sleeve)
    p.set1i('uTex', 0)
    gl.activeTexture(gl.TEXTURE1)
    gl.bindTexture(gl.TEXTURE_2D, bound.armMask)
    p.set1i('uArmMask', 1)
    gl.activeTexture(gl.TEXTURE2)
    gl.bindTexture(gl.TEXTURE_2D, bound.lifted ?? bound.sleeve)
    p.set1i('uLifted', 2)
    gl.activeTexture(gl.TEXTURE4)
    gl.bindTexture(gl.TEXTURE_2D, bound.cap ?? bound.armMask)
    p.set1i('uCap', 4)
    // (A bust's on its way between gestures: the others' drawings of the sleeve, by how much of each.)
    const also = frame.also
    for (let i = 0; i < 2; i += 1) {
      const other = also?.[i]?.bound ?? bound
      const name = ALSO[i]!
      gl.activeTexture(gl.TEXTURE5 + i * 2)
      gl.bindTexture(gl.TEXTURE_2D, other.sleeve)
      p.set1i(name.tex, 5 + i * 2)
      gl.activeTexture(gl.TEXTURE6 + i * 2)
      gl.bindTexture(gl.TEXTURE_2D, other.lifted ?? other.sleeve)
      p.set1i(name.lifted, 6 + i * 2)
      p.set3f(name.band, ...arm3DBand(other.lifted ? other.shape : {}))
      gl.activeTexture(gl.TEXTURE10 + i)
      gl.bindTexture(gl.TEXTURE_2D, other.elbow ?? other.sleeve)
      p.set1i(name.elbow, 10 + i)
    }
    gl.activeTexture(gl.TEXTURE9)
    gl.bindTexture(gl.TEXTURE_2D, bound.elbow ?? bound.sleeve)
    p.set1i('uElbow', 9)
    p.set3f('uElbowOn', bound.elbow ? 1 : 0, (also?.[0]?.bound ?? bound).elbow ? 1 : 0, (also?.[1]?.bound ?? bound).elbow ? 1 : 0)
    p.set2f('uAlso', also?.[0]?.weight ?? 0, also?.[1]?.weight ?? 0)
    gl.activeTexture(gl.TEXTURE0)
    p.setv('uMaskRect', 4, bound.maskRect)
    p.set1f('uRest', frame.hanging)
    p.set1f('uUnlined', frame.unlined)
    // Lifting only the wrist, the forearm would come out in front of the upper sleeve only near the hand: the sleeve
    // would cut it off half way (pointing with the left hand), where the drawing has it across the sleeve.
    const fold = wristOverUpper(bound.shape, pose)
    p.set1f('uFold', fold.over * fold.ru * 2.5)
    p.set1f('uRestEnd', bound.shape.restEnd)
    p.set1f('uOpen', arm3DBareFromElbow(bound.shape) ? 0.5 : 1)
    p.set1f('uLined', bound.shape.restCuff === undefined ? 0 : 1)
    p.set3f('uBand', ...arm3DBand(bound.lifted ? bound.shape : {}))
    setArm3DGround(gl, p, bound.groundClip, frame.held, bound.armMask, pose, bound.shape.raised, arm3DFlatHand(bound.shape) ? bound.shape.radius : [])
    p.set1f('uFadeTop', 0.26)
    p.setv('uLine', 3, line)
    p.set1f('uInk', bound.ink ?? ARM3D_INK)
    p.setv('uSkin', 3, bound.shape.skin.map((c) => c / 255))
    p.setv('uSkinShade', 3, bound.shape.shade.map((c) => c / 255))
    p.set1f('uSkinEnd', arm3DFlatHand(bound.shape) ? 1 : 0)
    // Its outline first (back faces pushed out), then itself.
    gl.enable(gl.CULL_FACE)
    gl.cullFace(gl.FRONT)
    p.set1f('uPush', 1.6 * px)
    p.set4f('uSolid', line[0], line[1], line[2], 2)
    gl.drawElements(gl.TRIANGLES, count, gl.UNSIGNED_INT, 0)
    gl.disable(gl.CULL_FACE)
    p.set1f('uPush', 0)
    p.set4f('uSolid', 0, 0, 0, 0)
    gl.drawElements(gl.TRIANGLES, count, gl.UNSIGNED_INT, 0)
    return m
  }

  /**
   * The drawing laid on as held: over the sleeve and beside it, or (`only`) that one picture plainly over all; with
   * `rest`, laid on the rectangle the portrait's arm is carried to near its rest.
   */
  private drawHeld(own: Arm3DOwn, bound: Arm3DBound, frame: Arm3DFrame, only?: WebGLTexture, alpha = frame.held!.near, rest = false, cut = 0): void {
    const { gl, heldProgram: p } = this
    const mesh = rest ? own.rest : own.held
    if (rest) {
      mesh.send('pos', frame.rest!.corners)
      mesh.send('uv', REST_UV)
      mesh.indices(REST_IDX)
    } else {
      mesh.send('pos', frame.held!.pos)
      mesh.send('uv', frame.held!.uv)
      mesh.indices(frame.held!.idx)
    }
    gl.useProgram(p.program)
    mesh.bind(p, HELD_LAYOUT)
    const count = mesh.count
    p.set2f('uSize', frame.view.width, frame.view.height)
    gl.activeTexture(gl.TEXTURE0)
    p.set1i('uHeld', 0)
    p.set1f('uAlpha', alpha)
    p.set1f('uCut', cut)
    gl.disable(gl.DEPTH_TEST)
    if (only) {
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
      gl.bindTexture(gl.TEXTURE_2D, only)
      gl.drawElements(gl.TRIANGLES, count, gl.UNSIGNED_INT, 0)
      gl.enable(gl.DEPTH_TEST)
      return
    }
    gl.bindTexture(gl.TEXTURE_2D, bound.held)
    // Only over the sleeve already drawn, its coverage kept: past it the drawing's still copy of what lies beside
    // the arm (a collar, hair) would stand over the figure's own, which moves.
    gl.blendFuncSeparate(gl.DST_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ZERO, gl.ONE)
    gl.drawElements(gl.TRIANGLES, count, gl.UNSIGNED_INT, 0)
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
    gl.bindTexture(gl.TEXTURE_2D, bound.heldBeside)
    gl.drawElements(gl.TRIANGLES, count, gl.UNSIGNED_INT, 0)
    gl.enable(gl.DEPTH_TEST)
  }

  /** The wrist and hand, both outlines first, then both fills, so no outline crosses the heel. Returns their meshes. */
  private drawHand(own: Arm3DOwn, bound: Arm3DBound, pose: Arm3DPose, frame: Arm3DFrame, px: number, line: number[]): { hand: Arm3DMesh; wrist: Arm3DMesh } {
    const gl = this.gl
    const p = this.handProgram
    const d = bound.shape
    // How far between gestures, eased out over the last of the way: dropped at once as the arm arrives, the palm and
    // the picture would jump back in a frame wherever the hand was not yet its drawing.
    const between = smoothstep(0, 0.3, frame.switching ?? 0)
    // (A bust's palm only: a standing figure's is laid on its lead gesture's hand, not on this one's.)
    const hand = arm3DHandMesh(d, pose, bound.palm, between > 0 && !d.restHand ? bound.drawnHand : undefined, between)
    const wrist = arm3DWristMesh(d, pose, frame.hanging)
    const n = hand.pos.length / 3
    const fits = bound.handPic.length === n * 2
    // Each picture of the wrist as far as it was made for this wrist: a forearm modelled bare raised but not hanging
    // (or the other way) has a wrist of other rings in each, and the one that fits is still the drawn skin.
    const [wristPic, wristWt] = arm3DWristPic(bound, wrist, pose, frame.hanging)
    const wristHangs = bound.wristHangPic.length === wrist.pos.length / 3 * 2
    const hangs = fits && bound.handHangPic?.length === n * 2
    gl.useProgram(p.program)
    setArm3DPlacing(p, frame, px)
    gl.activeTexture(gl.TEXTURE0)
    gl.bindTexture(gl.TEXTURE_2D, bound.hand)
    p.set1i('uHand', 0)
    gl.activeTexture(gl.TEXTURE1)
    gl.bindTexture(gl.TEXTURE_2D, bound.armMask)
    p.set1i('uHang', 1)
    gl.activeTexture(gl.TEXTURE2)
    gl.bindTexture(gl.TEXTURE_2D, bound.drawn)
    p.set1i('uDrawn', 2)
    gl.activeTexture(gl.TEXTURE3)
    // (Without one, any texture: the program samples it and takes none of it.)
    gl.bindTexture(gl.TEXTURE_2D, bound.full ?? bound.hand)
    p.set1i('uFull', 3)
    p.set4f('uFullMap', ...bound.fullMap)
    p.set1f('uHasFull', bound.full ? 1 : 0)
    p.set1f('uHanging', frame.hanging)
    p.set1f('uRestNear', frame.restNear)
    p.set1f('uHandHang', hangs ? 1 : 0)
    p.set1f('uHandRest', frame.handRest)
    p.set1f('uRestShown', frame.rest?.alpha ?? 0)
    gl.activeTexture(gl.TEXTURE0)
    const flat = arm3DFlatHand(d)
    p.set1f('uFlatHand', flat ? 1 - frame.hanging : 0)
    p.set2f('uAway', ...arm3DAway(d, bound.drawnHand, pose, frame.held?.exact ?? 0, frame.hanging))
    p.set1f('uExact', handExactness(bound.drawnHand, pose.hand, px, 1, 4, flat))
    p.set1f('uNear', handExactness(bound.drawnHand, pose.hand, px, 2, 12, flat))
    // Between gestures, how far the hand has gone from its picture's: over a wider span than uNear, so the picture
    // goes over a few frames, not all at once as the hand starts to move.
    setUnworn(p, between > 0 ? (1 - handExactness(bound.drawnHand, pose.hand, px, 2, 40)) * between : 0)
    p.setv('uLit', 3, d.skin.map((c) => c / 255))
    p.setv('uShade', 3, d.shade.map((c) => c / 255 * 0.97))
    p.setv('uWristTone', 3, bound.wristTone)
    p.set1f('uPlainWrist', d.restCuff === undefined ? 0 : 1)
    // Only a forearm bare from the elbow: one in a sleeve stays inside its cuff.
    const fold = wristOverUpper(d, pose)
    p.set1f('uFold', arm3DBareFromElbow(d) ? fold.over * fold.ru * 2.5 : 0)
    p.set1f('uAlpha', 1)
    // The drawings line a hand thinly, in a warm shade of the skin: a full dark line makes each finger a tube.
    const skinLine = line.map((c, i) => c * 0.35 + d.shade[i] / 255 * 0.55)
    sendPart(own.wrist, wrist, wristPic, wristWt, wristHangs ? bound.wristHangPic : null, wristHangs ? bound.wristHangWt : null)
    sendPart(own.hand, hand, fits ? bound.handPic : null, fits ? bound.handWt : null, hangs ? bound.handHangPic! : null, hangs ? bound.handHangWt! : null)
    gl.enable(gl.CULL_FACE)
    gl.cullFace(gl.FRONT)
    p.set1f('uPush', 1.6 * px * 0.6)
    p.set4f('uSolid', skinLine[0], skinLine[1], skinLine[2], 1)
    // Set back about a finger's thickness: where parts meet at much the same depth (a finger's root in the
    // palm's edge) the skin covers the outline; a finger well in front of the palm keeps its outline over it.
    p.set1f('uBack', len(sub(pose.hand[9], pose.hand[0])) * 0.1)
    // The hand (not its wrist) marks the stencil where it is drawn, for the drawn forearm laid over after it.
    const drawParts = () => {
      own.wrist.bind(p, HAND_LAYOUT)
      gl.drawElements(gl.TRIANGLES, own.wrist.count, gl.UNSIGNED_INT, 0)
      gl.enable(gl.STENCIL_TEST)
      gl.stencilFunc(gl.ALWAYS, 1, 255)
      gl.stencilOp(gl.KEEP, gl.KEEP, gl.REPLACE)
      own.hand.bind(p, HAND_LAYOUT)
      gl.drawElements(gl.TRIANGLES, own.hand.count, gl.UNSIGNED_INT, 0)
      gl.disable(gl.STENCIL_TEST)
    }
    drawParts()
    p.set1f('uBack', 0)
    gl.disable(gl.CULL_FACE)
    p.set1f('uPush', 0)
    p.set4f('uSolid', 0, 0, 0, 0)
    drawParts()
    return { hand, wrist }
  }

  /**
   * Marks ARM3D_STENCIL in the figure's buffer (bound) where the upper arm is, less where the forearm or
   * hand crosses it: what the portrait draws over the upper arm (hair over the shoulder) stays in front there.
   * With `drawn`, instead of the upper arm, wherever `drawn` draws (called with the mark being written): a cloth
   * of the arm's own lies over all of it but what comes in front; and `over` draws what lies over those too.
   */
  markUpperArm(bound: Arm3DBound, frame: Arm3DFrame, drawn?: () => void, over?: () => void): void {
    const gl = this.gl
    const px = bound.px
    const own = this.own(bound)
    const pose = liftForearm(bound.shape, frame.pose)
    gl.enable(gl.STENCIL_TEST)
    gl.stencilMask(ARM3D_STENCIL)
    gl.clearStencil(0)
    gl.clear(gl.STENCIL_BUFFER_BIT)
    gl.colorMask(false, false, false, false)
    gl.disable(gl.DEPTH_TEST)
    gl.disable(gl.CULL_FACE)
    gl.stencilOp(gl.KEEP, gl.KEEP, gl.REPLACE)
    if (drawn) {
      gl.stencilFunc(gl.ALWAYS, ARM3D_STENCIL, ARM3D_STENCIL)
      drawn()
    }
    // A bust's arm hanging is behind what the portrait draws over its arm all the way down, as drawn: come out in
    // front below the elbow, its sleeve would step over the coat's side as she leans.
    const hung = bound.shape.restFore === undefined ? smoothstep(0.93, 1, frame.hanging) : 0
    // (The portrait's own arm laid under it there, too: wider than the tube where the sleeve flares.)
    if (!drawn && hung >= 1 && frame.rest && frame.rest.alpha > 0.5) {
      gl.stencilFunc(gl.ALWAYS, ARM3D_STENCIL, ARM3D_STENCIL)
      this.drawHeld(own, bound, frame, bound.restArm.texture, 1, true, 0.5)
      gl.disable(gl.DEPTH_TEST)
    }
    const s = this.sleeveProgram
    gl.useProgram(s.program)
    setArm3DPlacing(s, frame, px)
    s.set1f('uRest', 0)
    s.set1f('uFadeTop', 0.0001)
    s.set4f('uSolid', 1, 1, 1, 1)
    // Cut as the sleeve is (the program's last cut and textures would stand otherwise, the hand's picture bound there).
    setArm3DGround(gl, s, bound.groundClip, frame.held, bound.armMask, pose, bound.shape.raised, arm3DFlatHand(bound.shape) ? bound.shape.radius : [])
    const last = this.drawn?.bound === bound && this.drawn.frame === frame ? this.drawn : null
    const sleeve = last?.sleeve ?? this.sleeveMesh(bound, pose, frame, px)
    // (Twice over: near hanging the two stretches overlap.)
    if (this.marked.length < sleeve.idx.length * 2) this.marked = new Uint32Array(sleeve.idx.length * 2)
    const marked = this.marked
    // What the sleeve gains past a bent elbow is the elbow's once raised, whichever rows it wears (the upper sleeve's,
    // by their v the upper arm's: the portrait's front layers would come back over the elbow's point). Its
    // triangles with v in [lo, hi) go into `marked` from `from`; returns where they end.
    const along = (lo: number, hi: number, from: number) => {
      let end = from
      for (let i = 0; i < sleeve.idx.length; i += 3) {
        const v = i < (sleeve.gained ?? Infinity) || frame.hanging >= 1 ? sleeve.uv[sleeve.idx[i] * 2 + 1] : 0.5
        if (!(v >= lo && v < hi)) continue
        marked[end] = sleeve.idx[i]
        marked[end + 1] = sleeve.idx[i + 1]
        marked[end + 2] = sleeve.idx[i + 2]
        end += 3
      }
      return end
    }
    // While the upper arm lies where the portrait drew it hanging (as on the canvas: a body turning carries it off
    // too) the portrait covers it down to the elbow as it did hanging; the stretch above the elbow comes out in
    // front as the upper arm leaves. Early in the rise and late in the lowering only (by how far along it is):
    // hanging, the stretch is the portrait's own picture either way, and further up the portrait there is the arm
    // it drew hanging (its cuff, across the raised elbow).
    const at = bound.restArm.at
    const was = [at[2] - at[0], at[3] - at[1]]
    const moved = Math.hypot(pose.e[0] - pose.s[0] - was[0], pose.e[1] - pose.s[1] - was[1]) / Math.max(1e-6, Math.hypot(was[0], was[1]))
    const stays = (1 - smoothstep(0.08, 0.3, moved)) * smoothstep(0, 0.05, 1 - frame.hanging) * smoothstep(0.3, 0.6, frame.hanging)
    const down = 0.36 + 0.14 * stays
    // The upper arm's stretch (none with `drawn`), then the forearm's after it, in one set of indices.
    const upper = drawn ? 0 : along(-Infinity, down + (1.2 - down) * hung, 0)
    const end = along(Math.max(0.5, 1.2 * hung), Infinity, upper)
    // The sleeve's own buffers, as the draw before sent them (the same numbers: nothing is sent again), read through
    // a vertex array without the sleeve's places in its pictures: those read as zeros, as a mark has them.
    own.sleeve.sendKept('pos', sleeve.pos)
    own.sleeve.sendKept('nrm', sleeve.nrm)
    own.sleeve.sendKept('uv', sleeve.uv)
    const mesh = own.marked
    mesh.indices(marked, end)
    mesh.bind(s, MARK_LAYOUT)
    gl.stencilFunc(gl.ALWAYS, ARM3D_STENCIL, ARM3D_STENCIL)
    s.set1f('uPush', 2 * px)
    if (!drawn) gl.drawElements(gl.TRIANGLES, upper, gl.UNSIGNED_INT, 0)
    gl.stencilFunc(gl.ALWAYS, 0, ARM3D_STENCIL)
    s.set1f('uPush', 0)
    gl.drawElements(gl.TRIANGLES, end - upper, gl.UNSIGNED_INT, upper * 4)
    const h = this.handProgram
    gl.useProgram(h.program)
    setArm3DPlacing(h, frame, px)
    h.set1f('uPush', px)
    h.set1f('uAlpha', 1)
    h.set4f('uSolid', 1, 1, 1, 1)
    // The same wrist and hand the arm was drawn with: unchanged, nothing is sent again.
    this.markPart(own.wrist, last?.wrist ?? arm3DWristMesh(bound.shape, pose, frame.hanging))
    this.markPart(own.hand, last?.hand ?? arm3DHandMesh(bound.shape, pose, bound.palm))
    // And the drawn hand laid where the modelled one is not: a fingertip that is the drawing's alone would be under the coat.
    if (last && this.target) drawArm3DWhole(own.kit, bound, pose, frame, this.target, px, true)
    if (over) {
      gl.bindVertexArray(null)
      gl.stencilFunc(gl.ALWAYS, ARM3D_STENCIL, ARM3D_STENCIL)
      over()
    }
    gl.colorMask(true, true, true, true)
    gl.stencilMask(0)
    gl.stencilFunc(gl.EQUAL, ARM3D_STENCIL, ARM3D_STENCIL)
    gl.stencilOp(gl.KEEP, gl.KEEP, gl.KEEP)
    gl.bindVertexArray(null)
  }

  /** A part of the hand, only where it is, with the hand's program in use. */
  private markPart(mesh: Arm3DGpuMesh, m: Arm3DMesh): void {
    mesh.sendKept('pos', m.pos)
    mesh.sendKept('nrm', m.nrm)
    mesh.indicesKept(m.idx)
    mesh.bind(this.handProgram, ARM3D_SOLID_LAYOUT)
    this.gl.drawElements(this.gl.TRIANGLES, mesh.count, this.gl.UNSIGNED_INT, 0)
  }

  /** The stencil test markUpperArm left on, off again. */
  endUpperArm(): void {
    this.gl.disable(this.gl.STENCIL_TEST)
    this.gl.stencilMask(255)
  }
}

/** A part of the hand (`m`) into `mesh`, with where its vertices lie in the pictures; with none, zeros. */
function sendPart(mesh: Arm3DGpuMesh, m: Arm3DMesh, pic: Float32Array | null, wt: Float32Array | null, hangPic: Float32Array | null, hangWt: Float32Array | null): void {
  const k = m.pos.length / 3
  mesh.sendKept('pos', m.pos)
  mesh.sendKept('nrm', m.nrm)
  mesh.sendKept('uv', m.uv)
  mesh.send('pic', pic, pic?.length ?? k * 2)
  mesh.send('wt', wt, wt?.length ?? k)
  mesh.send('hangPic', hangPic, hangPic?.length ?? k * 2)
  mesh.send('hangWt', hangWt, hangWt?.length ?? k)
  if (m.along) mesh.sendKept('along', m.along)
  else mesh.send('along', null, k)
  if (m.face) mesh.sendKept('face', m.face)
  else mesh.send('face', null, k)
  mesh.indicesKept(m.idx)
}

/**
 * Each hand program's `uUnworn` as last set (0, a uniform's start, until set): set only when it changes, so a
 * figure that never goes from one gesture to another issues exactly the calls it always did.
 */
const unwornSet = new WeakMap<Arm3DProgram, number>()

function setUnworn(p: Arm3DProgram, unworn: number): void {
  if ((unwornSet.get(p) ?? 0) === unworn) return
  p.set1f('uUnworn', unworn)
  unwornSet.set(p, unworn)
}
