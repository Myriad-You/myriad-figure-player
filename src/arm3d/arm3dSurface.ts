import type { Arm3DGpuMesh, Arm3DProgram } from './arm3dGpu'
import type { Arm3DMesh } from './arm3dMesh'
import type { Arm3DFrame } from './arm3dMotion'
import { ARM3D_SOLID_LAYOUT, setArm3DPlacing } from './arm3dGap'

/** The figure's surface for the light (docs/light.md §5), as large as its buffer and with a stencil, and the height an arm has on it. */
export interface Arm3DSurface {
  framebuffer: WebGLFramebuffer
  height: number
  /** The height its bare hand and wrist have on it. */
  hand: number
}

/**
 * Marks `stencil` in the buffer bound where the arm's bare parts just drawn are (`parts`: its wrist and hand, each
 * with the mesh it was drawn from, sent already; `whole` draws, solid, the drawn hand laid where the modelled one is
 * not), and leaves the test on for there: the figure's surface for the light (docs/light.md §5) has them at a height
 * of their own. `hand` is the hand's program.
 */
export function markArm3DHand(gl: WebGL2RenderingContext, hand: Arm3DProgram, stencil: number, frame: Arm3DFrame, px: number, parts: ReadonlyArray<readonly [Arm3DGpuMesh, Arm3DMesh]>, whole: () => void): void {
  gl.enable(gl.STENCIL_TEST)
  gl.stencilMask(stencil)
  gl.clearStencil(0)
  gl.clear(gl.STENCIL_BUFFER_BIT)
  gl.colorMask(false, false, false, false)
  gl.stencilOp(gl.KEEP, gl.KEEP, gl.REPLACE)
  gl.stencilFunc(gl.ALWAYS, stencil, stencil)
  gl.useProgram(hand.program)
  setArm3DPlacing(hand, frame, px)
  hand.set1f('uPush', px)
  hand.set1f('uAlpha', 1)
  hand.set4f('uSolid', 1, 1, 1, 1)
  for (const [mesh, m] of parts) {
    mesh.sendKept('pos', m.pos)
    mesh.sendKept('nrm', m.nrm)
    mesh.indicesKept(m.idx)
    mesh.bind(hand, ARM3D_SOLID_LAYOUT)
    gl.drawElements(gl.TRIANGLES, mesh.count, gl.UNSIGNED_INT, 0)
  }
  whole()
  gl.colorMask(true, true, true, true)
  gl.stencilMask(0)
  gl.stencilFunc(gl.EQUAL, stencil, stencil)
  gl.stencilOp(gl.KEEP, gl.KEEP, gl.KEEP)
}
