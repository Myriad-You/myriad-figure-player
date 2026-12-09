import type { AtlasShaderVariant } from './atlasSampling'
import type { Anime25DRendererBindings } from './renderer'
import { planAtlasSampling } from './atlasSampling'
import { refreshAnime25DRendererBindings } from './renderer'
import { linkProgram, requiredUniform } from './webglRuntime'

/**
 * The layer program's atlas sampling (atlasSampling.ts) for how large an atlas pixel is drawn: the program is linked
 * again only when the variant changes (after a resize or another atlas), never per frame, and in place, so what
 * holds it stays valid. Should a variant not link, the program is linked as it always was and stays so.
 */
export class AtlasSamplingProgram {
  private variant: AtlasShaderVariant = 'default'
  private lodBias = 0
  private fixed = false

  constructor(
    private readonly gl: WebGL2RenderingContext,
    private readonly program: WebGLProgram,
    private readonly bindings: Anime25DRendererBindings,
  ) {}

  /** `magnification`: drawing-buffer pixels per atlas pixel. */
  update(magnification: number): void {
    if (this.fixed || this.gl.isContextLost()) return
    const plan = planAtlasSampling(magnification)
    try {
      if (plan.variant !== this.variant) this.link(plan.variant)
      if (this.variant === 'lodBias' && plan.lodBias !== this.lodBias) {
        this.gl.useProgram(this.program)
        this.gl.uniform1f(requiredUniform(this.gl, this.program, 'u_lod_bias'), plan.lodBias)
        this.lodBias = plan.lodBias
      }
    }
    catch {
      this.fixed = true
      try {
        this.link('default')
      }
      catch {
        // Only a lost context fails here, and nothing is drawn on it.
      }
    }
  }

  private link(variant: AtlasShaderVariant): void {
    // Whatever the link comes to, the program's uniforms are new: none is taken as set.
    this.variant = variant
    this.lodBias = 0
    linkProgram(this.gl, this.program, variant)
    refreshAnime25DRendererBindings(this.gl, this.program, this.bindings)
  }
}
