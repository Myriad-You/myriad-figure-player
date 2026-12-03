import type { Arm3DLayout } from './arm3dGpu'
import type { V3 } from './arm3dMath'
import type { Arm3DMesh } from './arm3dMesh'
import type { Arm3DFrame, Arm3DPose, Arm3DShape } from './arm3dMotion'
import type { Arm3DPicture } from './arm3dPrepare'
import type { Arm3DTarget } from './arm3dTarget'
import { Arm3DGpuMesh, Arm3DProgram } from './arm3dGpu'
import { handExactness, len, similarity2D, smoothstep, sub } from './arm3dMath'
import { ARM3D_AROUND, ARM3D_ELBOW_CHART, ARM3D_RINGS, arm3DBareElbowRow, arm3DBareFromElbow, arm3DHandMesh, arm3DSleeveMesh, arm3DWristMesh } from './arm3dMesh'
import { liftForearm, wristOverUpper } from './arm3dMotion'
import { ARM3D_INK, bareBelowSleeve, clothCuffMouth, ringFill, spreadFill } from './arm3dPrepare'
import { BAKE_FS, BAKE_VS, COMPOSITE_FS, FULL_VS, GAP2_FS, GAP_FS, HAND_FS, HAND_VS, HELD_FS, HELD_VS, SLEEVE_FS, SLEEVE_VS, WHOLE_FS } from './arm3dShaders'
import { arm3DTexture, createArm3DTarget, dropArm3DTarget, setArm3DGround } from './arm3dTarget'
import { uploadPixels } from './pixelTexture'

export type { Arm3DFrame } from './arm3dMotion'

/** What the sleeve's programs read of it: where it is, which way it faces, its rows, and where it was drawn. */
const BAKE_LAYOUT: Arm3DLayout = [['aPos', 'pos', 3], ['aNrm', 'nrm', 3], ['aUv', 'uv', 2], ['aPic', 'pic', 2]]
const SLEEVE_LAYOUT: Arm3DLayout = [...BAKE_LAYOUT, ['aOwn', 'own', 2]]
const HELD_LAYOUT: Arm3DLayout = [['aPos', 'pos', 2], ['aUv', 'uv', 2]]
const HAND_LAYOUT: Arm3DLayout = [['aPos', 'pos', 3], ['aNrm', 'nrm', 3], ['aUv', 'uv', 2], ['aPic', 'pic', 2], ['aWt', 'wt', 1], ['aHangPic', 'hangPic', 2], ['aHangWt', 'hangWt', 1], ['aAlong', 'along', 1], ['aFace', 'face', 1]]
/** The hand and wrist only where they are: the program's other attributes read as nothing. */
const SOLID_LAYOUT: Arm3DLayout = [['aPos', 'pos', 3], ['aNrm', 'nrm', 3]]
/** The portrait's arm laid under the tube near its rest: its rectangle's corners, the whole picture on them. */
const REST_UV = [0, 0, 1, 0, 1, 1, 0, 1]
const REST_IDX = [0, 1, 2, 0, 2, 3]
/** A bust's sleeve on its way between gestures: the uniforms of the first other gesture's drawing, then the second's. */
const ALSO = [
  { tex: 'uTexB', lifted: 'uLiftedB', band: 'uBandB', elbow: 'uElbowB' },
  { tex: 'uTexC', lifted: 'uLiftedC', band: 'uBandC', elbow: 'uElbowC' },
] as const

const BAKE_W = 1024
const BAKE_H = 2048
// The elbow's own pieces' texture: they are a small part of the sleeve.
const ELBOW_SIZE = 512
/** A stencil bit of the figure's own buffer: the upper arm, where what the portrait draws over it stays in front. */
export const ARM3D_STENCIL = 16

/** One picture laid on the sleeve's texture: where the picture is, the pose it shows, and how much of the sleeve it may give. */
export interface Arm3DBakePass { src: WebGLTexture; rect: [number, number, number, number]; pose: Arm3DPose; rest: number; minFace: number; maskFrom: number; vmax: number; over?: { from: [number, number]; to: [number, number]; r: number }; inset?: number }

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
  private meshes: Arm3DGpuMesh[] = []
  private bakeMesh: Arm3DGpuMesh
  private restMesh: Arm3DGpuMesh
  private heldMesh: Arm3DGpuMesh
  private sleeve: Arm3DGpuMesh
  /** The sleeve as the upper arm is marked: its own indices, the stretches marked. */
  private markedSleeve: Arm3DGpuMesh
  private wrist: Arm3DGpuMesh
  private hand: Arm3DGpuMesh
  /** This frame's sleeve's places on the canvas, and the marked stretches' indices, kept from frame to frame. */
  private pic = new Float32Array(0)
  private marked = new Uint32Array(0)
  private feet = new Float32Array(32)
  /**
   * The meshes the last draw made, for the marks that follow it in the same frame: made again from the same bound
   * and frame they come out the same, number for number.
   */
  private drawn: { bound: Arm3DBound; frame: Arm3DFrame; sleeve: Arm3DMesh; wrist: Arm3DMesh; hand: Arm3DMesh } | null = null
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
    // Their buffers and vertex arrays are made as each is first drawn.
    this.bakeMesh = this.mesh()
    this.restMesh = this.mesh()
    this.heldMesh = this.mesh()
    this.sleeve = this.mesh()
    this.markedSleeve = this.mesh()
    this.wrist = this.mesh()
    this.hand = this.mesh()
  }

  /** A mesh of the view's own. Without a buffer a bake has nothing to bake; a frame of a lost context just draws nothing. */
  private mesh(): Arm3DGpuMesh {
    const mesh = new Arm3DGpuMesh(this.gl, () => {
      if (this.made) throw new Error('arm buffer')
    })
    this.meshes.push(mesh)
    return mesh
  }

  /** Runs `make`; should it fail, the textures it made here go too, and nothing of it is left in the context. */
  making<T>(make: () => T): T {
    const made = new Set<WebGLTexture>()
    this.made = made
    try {
      return make()
    } catch (error) {
      for (const texture of made) this.gl.deleteTexture(texture)
      throw error
    } finally {
      this.made = null
    }
  }

  dispose(): void {
    for (const p of [this.sleeveProgram, this.handProgram, this.bakeProgram, this.gapProgram, this.gap2Program, this.compositeProgram, this.heldProgram, this.wholeProgram]) p.dispose()
    for (const mesh of this.meshes) mesh.dispose()
    this.drawn = null
    this.gl.deleteVertexArray(this.vao)
    this.dropTarget()
  }

  release(bound: Arm3DBound): void {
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
    return this.bake(shape, px, view, passes, false).texture
  }

  /**
   * The texture a bust's elbow's own pieces wear (`ARM3D_ELBOW_CHART`), from the gesture's picture; none where the
   * picture shows next to nothing of the elbow (off its foot, or all under the forearm): a texture with nothing
   * written is black, and the elbow keeps the sleeve's own rows.
   */
  bakeElbow(shape: Arm3DShape, px: number, view: { width: number; height: number }, passes: Arm3DBakePass[]): WebGLTexture | undefined {
    const { texture, written } = this.bake(shape, px, view, passes, true)
    if (written >= 0.005 * ELBOW_SIZE * ELBOW_SIZE) return texture
    this.gl.deleteTexture(texture)
    return undefined
  }

  /**
   * The sleeve's one texture, made on the very mesh it is worn on: the portrait where it lies hanging (the
   * upper arm from the whole picture, its sleeve there may be drawn with the body; past it only the arm),
   * then the gesture's picture where it lies raised; first come, first kept. What none shows (the back, the
   * sides) takes the colour already on its ring. With `elbow`, the elbow's own pieces' texture instead, laid out as
   * `ARM3D_ELBOW_CHART` has them.
   */
  private bake(shape: Arm3DShape, px: number, view: { width: number; height: number }, passes: Arm3DBakePass[], elbow: boolean): { texture: WebGLTexture; written: number } {
    const gl = this.gl
    const [W, H] = elbow ? [ELBOW_SIZE, ELBOW_SIZE] : [BAKE_W, BAKE_H]
    const out = arm3DTexture(gl, W, H, null, false)
    this.made?.add(out)
    const fb = gl.createFramebuffer()
    // The figure's frames keep the viewport their last resize set, and go on being drawn while the next outfit is made.
    const viewport = gl.getParameter(gl.VIEWPORT) as Int32Array | null
    try {
      // Without one of its own it would bake onto the canvas.
      if (!fb) throw new Error('arm framebuffer')
      gl.bindFramebuffer(gl.FRAMEBUFFER, fb)
      return { texture: out, written: this.bakeInto(out, W, H, shape, px, view, passes, elbow) }
    } finally {
      gl.bindFramebuffer(gl.FRAMEBUFFER, null)
      gl.deleteFramebuffer(fb)
      if (viewport) gl.viewport(viewport[0], viewport[1], viewport[2], viewport[3])
      gl.bindVertexArray(null)
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
    }
  }

  /** `bake` into `out`, in the framebuffer bound; returns how much of it the pictures wrote. */
  private bakeInto(out: WebGLTexture, W: number, H: number, shape: Arm3DShape, px: number, view: { width: number; height: number }, passes: Arm3DBakePass[], elbow: boolean): number {
    const gl = this.gl
    const p = this.bakeProgram
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, out, 0)
    gl.viewport(0, 0, W, H)
    gl.clearColor(0, 0, 0, 0)
    gl.clear(gl.COLOR_BUFFER_BIT)
    gl.disable(gl.DEPTH_TEST)
    gl.disable(gl.CULL_FACE)
    gl.disable(gl.STENCIL_TEST)
    gl.enable(gl.BLEND)
    gl.blendFunc(gl.ONE_MINUS_DST_ALPHA, gl.ONE)
    gl.useProgram(p.program)
    // As wide as the sleeve is drawn where that is wider than it is modelled: all of the drawing is its texture.
    const drawn = shape.drawnRadius ? { ...shape, radius: shape.drawnRadius } : shape
    for (const pass of passes) {
      const m = arm3DSleeveMesh(drawn, pass.pose, pass.rest, px)
      const pic: number[] = []
      for (let i = 0; i < m.pos.length / 3; i += 1) pic.push(m.pos[i * 3] / view.width, m.pos[i * 3 + 1] / view.height)
      // The two tubes only (the elbow's balls and the cuff's end have their own v); or the elbow's pieces by their own.
      const mesh = this.bakeMesh
      mesh.send('pos', m.pos)
      mesh.send('nrm', m.nrm)
      mesh.send('uv', elbow ? m.own ?? [] : m.uv)
      mesh.send('pic', pic)
      mesh.indices(elbow ? m.idx.slice(m.elbow ?? m.idx.length) : m.idx.slice(m.tubes ?? 0, (m.tubes ?? 0) + 2 * (ARM3D_RINGS / 2) * ARM3D_AROUND * 6))
      mesh.bind(p, BAKE_LAYOUT)
      const n = mesh.count
      gl.activeTexture(gl.TEXTURE0)
      gl.bindTexture(gl.TEXTURE_2D, pass.src)
      p.set1i('uSrc', 0)
      p.setv('uRect', 4, pass.rect)
      p.set1f('uMinFace', pass.minFace)
      p.set1f('uMaskFrom', pass.maskFrom)
      p.set1f('uVmax', pass.vmax)
      p.set4f('uOver', pass.over?.from[0] ?? 0, pass.over?.from[1] ?? 0, pass.over?.to[0] ?? 0, pass.over?.to[1] ?? 0)
      p.set1f('uOverR', pass.over?.r ?? 0)
      p.set2f('uView', view.width, view.height)
      p.set1f('uInset', pass.inset ?? 0)
      // Under the forearm: the upper sleeve; of the elbow's pieces, what goes on past the elbow as the upper sleeve does.
      p.set2f('uOverRows', elbow ? ARM3D_ELBOW_CHART.past[0] - 0.01 : -10, elbow ? 10 : 0.5)
      gl.drawElements(gl.TRIANGLES, n, gl.UNSIGNED_INT, 0)
    }
    const px8 = new Uint8Array(W * H * 4)
    gl.readPixels(0, 0, W, H, gl.RGBA, gl.UNSIGNED_BYTE, px8)
    // About 11° round the ring in from where a picture saw the sleeve last: past the outline it draws there.
    let written = 0
    for (let at = 3; at < px8.length; at += 4) written += px8[at] > 0 ? 1 : 0
    if (elbow) spreadFill(px8, W, H)
    else ringFill(px8, W, H, W >> 5)
    if (!elbow && shape.restCuff !== undefined) clothCuffMouth(px8, W, H)
    if (!elbow && shape.shortSleeve !== undefined) bareBelowSleeve(px8, W, H, shape.shortSleeve, arm3DBareElbowRow(shape.shortSleeve), shape.skin, shape.shade)
    gl.bindTexture(gl.TEXTURE_2D, out)
    uploadPixels(gl, W, H, px8)
    gl.generateMipmap(gl.TEXTURE_2D)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT)
    // Seen slanting round the sleeve's sides the texture is squeezed one way only; a plain mip would blur it both ways.
    const aniso = gl.getExtension('EXT_texture_filter_anisotropic')
    if (aniso) gl.texParameterf(gl.TEXTURE_2D, aniso.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(8, gl.getParameter(aniso.MAX_TEXTURE_MAX_ANISOTROPY_EXT)))
    return written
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
   * figure's blending as it found it (premultiplied over), depth and culling off.
   */
  draw(bound: Arm3DBound, frame: Arm3DFrame, width: number, height: number): void {
    const gl = this.gl
    const t = this.ensureTarget(width, height)
    const px = bound.px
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
    if (frame.rest) this.drawHeld(bound, frame, bound.restArm.texture, frame.rest.alpha, true)
    const sleeve = this.drawSleeve(bound, pose, frame, px, line)
    if (bound.held && frame.held && frame.held.near > 0.004) this.drawHeld(bound, frame)
    const { hand, wrist } = this.drawHand(bound, pose, frame, px, line)
    this.drawn = { bound, frame, sleeve, wrist, hand }
    if (bound.heldFore && frame.held && frame.held.near > 0.004) {
      // Wherever the modelled hand is not (its stencil): the drawn heel of the hand where the model's palm falls
      // short of it too, which a cut-out of the drawn hand would leave open on the body under it.
      gl.enable(gl.STENCIL_TEST)
      gl.stencilFunc(gl.NOTEQUAL, 1, 255)
      gl.stencilOp(gl.KEEP, gl.KEEP, gl.KEEP)
      this.drawHeld(bound, frame, bound.heldFore)
      if (bound.heldForeFront && frame.held.exact > 0.004) this.drawHeld(bound, frame, bound.heldForeFront, frame.held.exact)
      gl.disable(gl.STENCIL_TEST)
    }
    // Held as drawn, the whole drawn hand wherever the modelled one is not.
    gl.enable(gl.STENCIL_TEST)
    gl.stencilFunc(gl.NOTEQUAL, 1, 255)
    gl.stencilOp(gl.KEEP, gl.KEEP, gl.KEEP)
    gl.disable(gl.DEPTH_TEST)
    this.drawWhole(bound, pose, frame, t, px, false)
    gl.disable(gl.STENCIL_TEST)
    gl.disable(gl.CULL_FACE)
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, t.msaa)
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, t.resolved)
    gl.blitFramebuffer(0, 0, width, height, 0, 0, width, height, gl.COLOR_BUFFER_BIT, gl.NEAREST)
    this.drawGap(bound, pose, hand, frame, t, px)
    // Onto the figure (the gap pass leaves the scissor off and blending on).
    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    gl.viewport(0, 0, width, height)
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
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
    gl.bindVertexArray(this.vao)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
    gl.bindVertexArray(null)
  }

  /** The sleeve as posed, its elbow turned the way it was last frame (afresh once the arm hangs). */
  private sleeveMesh(bound: Arm3DBound, pose: Arm3DPose, frame: Arm3DFrame, px: number): Arm3DMesh {
    const m = arm3DSleeveMesh(bound.shape, pose, frame.hanging, px, frame.hanging >= 1 ? undefined : bound.elbowTwist)
    bound.elbowTwist = m.twist
    return m
  }

  /** The sleeve, outline and all; returns its mesh. */
  private drawSleeve(bound: Arm3DBound, pose: Arm3DPose, frame: Arm3DFrame, px: number, line: number[]): Arm3DMesh {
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
    const mesh = this.sleeve
    mesh.send('pos', m.pos)
    mesh.send('nrm', m.nrm)
    mesh.send('uv', m.uv)
    mesh.send('pic', pic, n * 2)
    mesh.send('own', m.own ?? null, m.own?.length ?? n * 2)
    mesh.indices(m.idx)
    mesh.bind(p, SLEEVE_LAYOUT)
    const count = mesh.count
    this.common(p, frame, px)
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
      const otherBand = other.lifted && other.shape.restBand
      p.set3f(name.band, otherBand ? otherBand[0] : 0, otherBand ? otherBand[1] : 0, otherBand ? 1 : 0)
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
    const band = bound.lifted && bound.shape.restBand
    p.set3f('uBand', band ? band[0] : 0, band ? band[1] : 0, band ? 1 : 0)
    setArm3DGround(gl, p, bound.groundClip, frame.held, bound.armMask)
    p.set1f('uFadeTop', 0.26)
    p.setv('uLine', 3, line)
    p.set1f('uInk', bound.ink ?? ARM3D_INK)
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
  private drawHeld(bound: Arm3DBound, frame: Arm3DFrame, only?: WebGLTexture, alpha = frame.held!.near, rest = false): void {
    const { gl, heldProgram: p } = this
    const mesh = rest ? this.restMesh : this.heldMesh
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

  private common(p: Arm3DProgram, frame: Arm3DFrame, px: number): void {
    p.set2f('uSize', frame.view.width, frame.view.height)
    p.set1f('uDepth', 6000 * px)
    p.set1f('uBack', 0)
  }

  /** The wrist and hand, both outlines first, then both fills, so no outline crosses the heel. Returns their meshes. */
  private drawHand(bound: Arm3DBound, pose: Arm3DPose, frame: Arm3DFrame, px: number, line: number[]): { hand: Arm3DMesh; wrist: Arm3DMesh } {
    const gl = this.gl
    const p = this.handProgram
    const d = bound.shape
    const hand = arm3DHandMesh(d, pose, bound.palm)
    const wrist = arm3DWristMesh(d, pose, frame.hanging)
    const n = hand.pos.length / 3
    const fits = bound.handPic.length === n * 2
    const wristFits = bound.wristPic.length === wrist.pos.length / 3 * 2 && bound.wristHangPic.length === bound.wristPic.length
    const hangs = fits && bound.handHangPic?.length === n * 2
    gl.useProgram(p.program)
    this.common(p, frame, px)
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
    p.set1f('uExact', handExactness(bound.drawnHand, pose.hand, px, 1, 4))
    p.set1f('uNear', handExactness(bound.drawnHand, pose.hand, px, 2, 12))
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
    sendPart(this.wrist, wrist, wristFits ? bound.wristPic : null, wristFits ? bound.wristWt : null, wristFits ? bound.wristHangPic : null, wristFits ? bound.wristHangWt : null)
    sendPart(this.hand, hand, fits ? bound.handPic : null, fits ? bound.handWt : null, hangs ? bound.handHangPic! : null, hangs ? bound.handHangWt! : null)
    gl.enable(gl.CULL_FACE)
    gl.cullFace(gl.FRONT)
    p.set1f('uPush', 1.6 * px * 0.6)
    p.set4f('uSolid', skinLine[0], skinLine[1], skinLine[2], 1)
    // Set back about a finger's thickness: where parts meet at much the same depth (a finger's root in the
    // palm's edge) the skin covers the outline; a finger well in front of the palm keeps its outline over it.
    p.set1f('uBack', len(sub(pose.hand[9], pose.hand[0])) * 0.1)
    // The hand (not its wrist) marks the stencil where it is drawn, for the drawn forearm laid over after it.
    const drawParts = () => {
      this.wrist.bind(p, HAND_LAYOUT)
      gl.drawElements(gl.TRIANGLES, this.wrist.count, gl.UNSIGNED_INT, 0)
      gl.enable(gl.STENCIL_TEST)
      gl.stencilFunc(gl.ALWAYS, 1, 255)
      gl.stencilOp(gl.KEEP, gl.KEEP, gl.REPLACE)
      this.hand.bind(p, HAND_LAYOUT)
      gl.drawElements(gl.TRIANGLES, this.hand.count, gl.UNSIGNED_INT, 0)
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

  /** The gap shadow and small holes, from the arm just drawn, within the hand's box. */
  private drawGap(bound: Arm3DBound, pose: Arm3DPose, hand: Arm3DMesh, frame: Arm3DFrame, t: Arm3DTarget, px: number): void {
    const gl = this.gl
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
    const h = this.handProgram
    gl.useProgram(h.program)
    this.common(h, frame, px)
    h.set1f('uPush', 0)
    h.set1f('uAlpha', 1)
    h.set1f('uExact', 0)
    h.set4f('uSolid', 1, 1, 1, 1)
    // As drawHand sent them this frame.
    this.wrist.bind(h, SOLID_LAYOUT)
    gl.drawElements(gl.TRIANGLES, this.wrist.count, gl.UNSIGNED_INT, 0)
    this.hand.bind(h, SOLID_LAYOUT)
    gl.drawElements(gl.TRIANGLES, this.hand.count, gl.UNSIGNED_INT, 0)
    h.set4f('uSolid', 0, 0, 0, 0)
    // What the drawn hand laid under it fills is no hole or gap.
    this.drawWhole(bound, pose, frame, t, px, true)
    gl.bindVertexArray(this.vao)
    gl.bindFramebuffer(gl.FRAMEBUFFER, t.mask)
    gl.viewport(0, 0, t.width, t.height)
    gl.disable(gl.SCISSOR_TEST)
    gl.clearColor(0, 0, 0, 0)
    gl.clear(gl.COLOR_BUFFER_BIT)
    gl.enable(gl.SCISSOR_TEST)
    gl.scissor(...outer)
    const g = this.gapProgram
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
    const g2 = this.gap2Program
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
   * keeps it off the modelled hand), or (`solid`) only where it lies, for the gap pass's cover.
   */
  private drawWhole(bound: Arm3DBound, pose: Arm3DPose, frame: Arm3DFrame, t: Arm3DTarget, px: number, solid: boolean): void {
    // In the drawn shape and where it was drawn (the elbow there, the hand near): the shape alone would hold the
    // hanging hand too, and the picture would show by it at rest where the figure's edge cuts the modelled hand off.
    const exact = bound.full ? handExactness(bound.drawnHand, pose.hand, px, 1, 4) * (frame.held?.near ?? 0) : 0
    if (exact <= 0) return
    const gl = this.gl
    // This frame's hand to the drawn one, as one turn, scale and shift.
    const was = bound.drawnHand
    const fit = similarity2D(pose.hand, was)
    if (!fit) return
    const p = this.wholeProgram
    gl.useProgram(p.program)
    gl.bindVertexArray(this.vao)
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
    p.set1f('uSolid', solid ? 1 : 0)
    p.set4f('uAxis', was[0][0], was[0][1], was[9][0] - was[0][0], was[9][1] - was[0][1])
    gl.drawArrays(gl.TRIANGLES, 0, 3)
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
    const s = this.sleeveProgram
    gl.useProgram(s.program)
    this.common(s, frame, px)
    s.set1f('uRest', 0)
    s.set1f('uFadeTop', 0.0001)
    s.set4f('uSolid', 1, 1, 1, 1)
    // Cut as the sleeve is (the program's last cut and textures would stand otherwise, the hand's picture bound there).
    setArm3DGround(gl, s, bound.groundClip, frame.held, bound.armMask)
    const last = this.drawn?.bound === bound && this.drawn.frame === frame ? this.drawn : null
    const sleeve = last?.sleeve ?? this.sleeveMesh(bound, pose, frame, px)
    if (this.marked.length < sleeve.idx.length) this.marked = new Uint32Array(sleeve.idx.length)
    const marked = this.marked
    // What the sleeve gains past a bent elbow is the elbow's once raised, whichever rows it wears (the upper sleeve's,
    // by their v the upper arm's: the portrait's front layers would come back over the elbow's point). Its
    // triangles with v in [lo, hi) go into `marked` from `from`; returns where they end.
    const along = (lo: number, hi: number, from: number) => {
      let end = from
      for (let i = 0; i < sleeve.idx.length; i += 3) {
        const v = i < (sleeve.gained ?? Infinity) || frame.hanging >= 1 ? sleeve.uv[sleeve.idx[i] * 2 + 1] : 0.5
        if (v < lo || v >= hi) continue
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
    // The upper arm's stretch (none with `drawn`), then the forearm's after it, in one set of indices.
    const upper = drawn ? 0 : along(-Infinity, 0.36 + 0.14 * stays, 0)
    const end = along(0.5, Infinity, upper)
    const mesh = this.markedSleeve
    mesh.send('pos', sleeve.pos)
    mesh.send('nrm', sleeve.nrm)
    mesh.send('uv', sleeve.uv)
    mesh.send('pic', null, sleeve.pos.length / 3 * 2)
    mesh.indices(marked, end)
    mesh.bind(s, BAKE_LAYOUT)
    gl.stencilFunc(gl.ALWAYS, ARM3D_STENCIL, ARM3D_STENCIL)
    s.set1f('uPush', 2 * px)
    if (!drawn) gl.drawElements(gl.TRIANGLES, upper, gl.UNSIGNED_INT, 0)
    gl.stencilFunc(gl.ALWAYS, 0, ARM3D_STENCIL)
    s.set1f('uPush', 0)
    gl.drawElements(gl.TRIANGLES, end - upper, gl.UNSIGNED_INT, upper * 4)
    const h = this.handProgram
    gl.useProgram(h.program)
    this.common(h, frame, px)
    h.set1f('uPush', px)
    h.set1f('uAlpha', 1)
    h.set4f('uSolid', 1, 1, 1, 1)
    // The same wrist and hand the arm was drawn with: unchanged, nothing is sent again.
    this.markPart(this.wrist, last?.wrist ?? arm3DWristMesh(bound.shape, pose, frame.hanging))
    this.markPart(this.hand, last?.hand ?? arm3DHandMesh(bound.shape, pose, bound.palm))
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
    mesh.send('pos', m.pos)
    mesh.send('nrm', m.nrm)
    mesh.indices(m.idx)
    mesh.bind(this.handProgram, SOLID_LAYOUT)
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
  mesh.send('pos', m.pos)
  mesh.send('nrm', m.nrm)
  mesh.send('uv', m.uv)
  mesh.send('pic', pic, pic?.length ?? k * 2)
  mesh.send('wt', wt, wt?.length ?? k)
  mesh.send('hangPic', hangPic, hangPic?.length ?? k * 2)
  mesh.send('hangWt', hangWt, hangWt?.length ?? k)
  mesh.send('along', m.along ?? null, m.along?.length ?? k)
  mesh.send('face', m.face ?? null, m.face?.length ?? k)
  mesh.indices(m.idx)
}
