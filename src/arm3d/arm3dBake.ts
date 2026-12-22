import type { Steps } from '../bind/steps'
// The modelled sleeve's textures (arm3dView.ts), baked once as an arm is bound: each picture laid on the very mesh
// the sleeve is worn on, in a framebuffer of its own.
import type { Arm3DGpuMesh, Arm3DLayout, Arm3DProgram } from './arm3dGpu'
import type { Arm3DPose, Arm3DShape } from './arm3dMotion'
import { runSteps } from '../bind/steps'
import { uploadPixels } from '../render/pixelTexture'
import { ARM3D_AROUND, ARM3D_ELBOW_CHART, ARM3D_RINGS, arm3DBareElbowRow, arm3DSleeveMesh } from './arm3dMesh'
import { bareBelowSleeve, clothCuffMouth, clothFillSteps, ringFillSteps, spreadFill } from './arm3dPrepare'
import { arm3DTexture } from './arm3dTarget'

const BAKE_W = 1024
const BAKE_H = 2048
// The elbow's own pieces' texture: they are a small part of the sleeve.
export const ARM3D_ELBOW_SIZE = 512
/** How far up the forearm (elbow 0, wrist 1) the elbow's undrawn cloth is taken from, first to last. */
export const ARM3D_ELBOW_FROM = [0.45, 0.3, 0.6] as const
// How far past what is drawn of the elbow (its texels) that cloth comes in.
const ELBOW_REACH = 24
/** One picture laid on the sleeve's texture: where the picture is, the pose it shows, and how much of the sleeve it may give. With a `shift` (the elbow's own pieces'), what the others leave undrawn is worn from it, read this far off where the sleeve lies in the picture (its pixels). */
export interface Arm3DBakePass { src: WebGLTexture; rect: [number, number, number, number]; pose: Arm3DPose; rest: number; minFace: number; maskFrom: number; vmax: number; over?: { from: [number, number]; to: [number, number]; r: number }; inset?: number; shift?: [number, number] }

/** What the sleeve's programs read of it: where it is, which way it faces, its rows, and where it was drawn. */
export const ARM3D_BAKE_LAYOUT: Arm3DLayout = [['aPos', 'pos', 3], ['aNrm', 'nrm', 3], ['aUv', 'uv', 2], ['aPic', 'pic', 2]]

/** What a bake draws with: the arm's context, its program and mesh, and where a texture it makes is kept (`making`). */
export interface Arm3DBaking {
  gl: WebGL2RenderingContext
  program: Arm3DProgram
  mesh: Arm3DGpuMesh
  made: (texture: WebGLTexture) => void
}

/**
 * The sleeve's one texture, made on the very mesh it is worn on: the portrait where it lies hanging (the
 * upper arm from the whole picture, its sleeve there may be drawn with the body; past it only the arm),
 * then the gesture's picture where it lies raised; first come, first kept. What none shows (the back, the
 * sides) takes the colour already on its ring. With `elbow`, the elbow's own pieces' texture instead, laid out as
 * `ARM3D_ELBOW_CHART` has them.
 */
export function arm3DBake(b: Arm3DBaking, shape: Arm3DShape, px: number, view: { width: number; height: number }, passes: Arm3DBakePass[], elbow: boolean): { texture: WebGLTexture; written: number } {
  return runSteps(arm3DBakeSteps(b, shape, px, view, passes, elbow))
}

/**
 * `arm3DBake` in steps: drawn and read back at once, its fill a band of rows at a time, then taken up as the
 * texture. Between steps the context is as the figure's frames leave it.
 */
export function* arm3DBakeSteps(b: Arm3DBaking, shape: Arm3DShape, px: number, view: { width: number; height: number }, passes: Arm3DBakePass[], elbow: boolean): Steps<{ texture: WebGLTexture; written: number }> {
  const gl = b.gl
  const [W, H] = elbow ? [ARM3D_ELBOW_SIZE, ARM3D_ELBOW_SIZE] : [BAKE_W, BAKE_H]
  const out = arm3DTexture(gl, W, H, null, false)
  b.made(out)
  const fb = gl.createFramebuffer()
  // The figure's frames keep the viewport their last resize set, and go on being drawn while the next outfit is made.
  const viewport = gl.getParameter(gl.VIEWPORT) as Int32Array | null
  let px8: Uint8Array
  let cloth: Uint8Array | undefined
  try {
    // Without one of its own it would bake onto the canvas.
    if (!fb) throw new Error('arm framebuffer')
    gl.bindFramebuffer(gl.FRAMEBUFFER, fb)
    px8 = bakeInto(b, out, W, H, shape, px, view, passes.filter((pass) => !pass.shift), elbow)
    const worn = passes.filter((pass) => pass.shift)
    if (worn.length > 0) cloth = bakeInto(b, out, W, H, shape, px, view, worn, elbow)
  } finally {
    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    gl.deleteFramebuffer(fb)
    if (viewport) gl.viewport(viewport[0], viewport[1], viewport[2], viewport[3])
    gl.bindVertexArray(null)
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
  }
  // About 11° round the ring in from where a picture saw the sleeve last: past the outline it draws there.
  // (Asked of the elbow's only: whether the picture shows enough of it.)
  let written = 0
  if (elbow) {
    for (let at = 3; at < px8.length; at += 4) written += px8[at] > 0 ? 1 : 0
  }
  yield
  if (cloth) yield* clothFillSteps(px8, cloth, W, H, ELBOW_REACH)
  else if (elbow) spreadFill(px8, W, H)
  else yield* ringFillSteps(px8, W, H, W >> 5)
  if (!elbow && shape.restCuff !== undefined) clothCuffMouth(px8, W, H)
  if (!elbow && shape.shortSleeve !== undefined) bareBelowSleeve(px8, W, H, shape.shortSleeve, arm3DBareElbowRow(shape.shortSleeve), shape.skin, shape.shade)
  yield
  gl.bindTexture(gl.TEXTURE_2D, out)
  uploadPixels(gl, W, H, px8)
  gl.generateMipmap(gl.TEXTURE_2D)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT)
  // Seen slanting round the sleeve's sides the texture is squeezed one way only; a plain mip would blur it both ways.
  const aniso = gl.getExtension('EXT_texture_filter_anisotropic')
  if (aniso) gl.texParameterf(gl.TEXTURE_2D, aniso.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(8, gl.getParameter(aniso.MAX_TEXTURE_MAX_ANISOTROPY_EXT)))
  return { texture: out, written }
}

/** The pictures drawn onto `out`, in the framebuffer bound, and read back. */
function bakeInto(b: Arm3DBaking, out: WebGLTexture, W: number, H: number, shape: Arm3DShape, px: number, view: { width: number; height: number }, passes: Arm3DBakePass[], elbow: boolean): Uint8Array {
  const gl = b.gl
  const p = b.program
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
    for (let i = 0; i < m.pos.length / 3; i += 1) pic.push((m.pos[i * 3] + (pass.shift?.[0] ?? 0)) / view.width, (m.pos[i * 3 + 1] + (pass.shift?.[1] ?? 0)) / view.height)
    // The two tubes only (the elbow's balls and the cuff's end have their own v); or the elbow's pieces by their own.
    const mesh = b.mesh
    mesh.send('pos', m.pos)
    mesh.send('nrm', m.nrm)
    mesh.send('uv', elbow ? m.own ?? [] : m.uv)
    mesh.send('pic', pic)
    mesh.indices(elbow ? m.idx.slice(m.elbow ?? m.idx.length) : m.idx.slice(m.tubes ?? 0, (m.tubes ?? 0) + 2 * (ARM3D_RINGS / 2) * ARM3D_AROUND * 6))
    mesh.bind(p, ARM3D_BAKE_LAYOUT)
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
  return px8
}
