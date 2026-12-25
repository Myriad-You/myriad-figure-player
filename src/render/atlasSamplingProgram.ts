import type { AtlasDensity, AtlasShaderVariant } from './atlasSampling'
import type { Anime25DRendererBindings } from './renderer'
import { atlasFinerLevel, planAtlasSampling } from './atlasSampling'
import { refreshAnime25DRendererBindings } from './renderer'
import { createFinerAtlasSampler, linkProgram, requiredUniform } from './webglRuntime'

/**
 * The layer program's atlas sampling (atlasSampling.ts) for how large an atlas pixel is drawn: the program is linked
 * again only when the variant changes (after a resize or another atlas), never per frame, and in place, so what
 * holds it stays valid. A variant that does not link is not tried again: the program is linked as it always was.
 */
export class AtlasSamplingProgram {
  private variant: AtlasShaderVariant = 'default'
  private lodBias = 0
  /** Variants that did not link here: drawn as the shader always was instead. */
  private readonly failed = new Set<AtlasShaderVariant>()

  constructor(
    private readonly gl: WebGL2RenderingContext,
    private readonly program: WebGLProgram,
    private readonly bindings: Anime25DRendererBindings,
  ) {}

  /** `magnification`: drawing-buffer pixels per atlas pixel. `finer`: the atlas, if it has layers finer than the rest. */
  update(magnification: number, finer?: Readonly<AtlasDensity>): void {
    if (this.gl.isContextLost()) return
    const plan = planAtlasSampling(magnification, Boolean(finer))
    if (this.failed.has(plan.variant)) plan.variant = 'default'
    try {
      if (plan.variant !== this.variant) this.link(plan.variant)
      if (this.variant === 'lodBias' && plan.lodBias !== this.lodBias) {
        this.gl.useProgram(this.program)
        this.gl.uniform1f(requiredUniform(this.gl, this.program, 'u_lod_bias'), plan.lodBias)
        this.lodBias = plan.lodBias
      }
      this.levels(magnification, finer)
    }
    catch {
      this.failed.add(plan.variant)
      this.bindings.atlasLevels = undefined
      try {
        this.link('default')
        this.levels(magnification, finer)
      }
      catch {
        // Only a lost context fails here, and nothing is drawn on it.
      }
    }
  }

  /** What level each layer is read at, by the program as it is linked now. */
  private levels(magnification: number, finer?: Readonly<AtlasDensity>): void {
    this.bindings.atlasLevels = finer && {
      atlas: finer,
      uniform: this.variant === 'catmullRomLevels' ? requiredUniform(this.gl, this.program, 'u_atlas_level') : null,
      level: atlasFinerLevel(magnification),
    }
    if (finer) this.bindings.finerSampler ??= createFinerAtlasSampler(this.gl)
  }

  private link(variant: AtlasShaderVariant): void {
    // Whatever the link comes to, the program's uniforms are new: none is taken as set.
    this.variant = variant
    this.lodBias = 0
    linkProgram(this.gl, this.program, variant)
    refreshAnime25DRendererBindings(this.gl, this.program, this.bindings)
  }
}
