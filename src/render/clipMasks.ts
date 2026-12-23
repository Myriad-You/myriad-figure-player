import type { Anime25DDrawClip } from '../package/drawing'

/** Where a clipped layer reads its mask this frame. */
export interface ClipMask {
  texture: WebGLTexture | null
  channel: 0 | 1
}

interface MaskTarget {
  framebuffer: WebGLFramebuffer | null
  texture: WebGLTexture | null
  width: number
  height: number
}

/**
 * The masks that cut layers to others (docs/format.md §5.15.2): for each clip with something of it showing, how much
 * of each pixel its layers may be drawn on. One texel is one pixel of the drawing buffer, so an edge is as sharp as
 * the drawing it is cut to at any size. Two masks go into one two-channel texture, made when first needed.
 */
export class ClipMasks {
  private readonly targets: MaskTarget[] = []
  private readonly masks = new Map<string, ClipMask>()

  constructor(private readonly gl: WebGL2RenderingContext) {}

  /** The mask of the package's layer `name` this frame; none for one drawn whole. */
  of(name: string): ClipMask | undefined {
    return this.masks.get(name)
  }

  /**
   * Paints the masks of the clips `shown` says have something to cut. `paint` draws the named layers' own coverage,
   * alike into every channel; the caller has the layer program in use with nothing sampled from these textures.
   */
  paint(clips: readonly Anime25DDrawClip[], shown: (clip: Anime25DDrawClip) => boolean, paint: (names: readonly string[]) => void): void {
    const { gl } = this
    this.masks.clear()
    let used = 0
    for (const clip of clips) {
      if (!shown(clip)) continue
      const target = this.target(used >> 1)
      const channel = (used & 1) as 0 | 1
      used += 1
      gl.bindFramebuffer(gl.FRAMEBUFFER, target.framebuffer)
      gl.colorMask(channel === 0, channel === 1, false, false)
      // Cut to nothing, a layer may be drawn everywhere, but for what `outside` takes away.
      const everywhere = clip.inside ? 0 : 1
      gl.clearColor(everywhere, everywhere, everywhere, everywhere)
      gl.clear(gl.COLOR_BUFFER_BIT)
      if (clip.inside) paint(clip.inside)
      if (clip.outside) {
        gl.blendFunc(gl.ZERO, gl.ONE_MINUS_SRC_ALPHA)
        paint(clip.outside)
        gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
      }
      for (const name of clip.layers) this.masks.set(name, { texture: target.texture, channel })
    }
    if (used === 0) return
    gl.clearColor(0, 0, 0, 0)
    gl.colorMask(true, true, true, true)
    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
  }

  dispose(): void {
    for (const { framebuffer, texture } of this.targets) {
      this.gl.deleteFramebuffer(framebuffer)
      this.gl.deleteTexture(texture)
    }
    this.targets.length = 0
    this.masks.clear()
  }

  /** The `index`th texture and its framebuffer, at the drawing buffer's size. */
  private target(index: number): MaskTarget {
    const { gl } = this
    const width = Math.max(1, gl.drawingBufferWidth)
    const height = Math.max(1, gl.drawingBufferHeight)
    const target = this.targets[index] ??= { framebuffer: gl.createFramebuffer(), texture: gl.createTexture(), width: 0, height: 0 }
    if (target.width === width && target.height === height) return target
    gl.bindTexture(gl.TEXTURE_2D, target.texture)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RG8, width, height, 0, gl.RG, gl.UNSIGNED_BYTE, null)
    gl.bindTexture(gl.TEXTURE_2D, null)
    gl.bindFramebuffer(gl.FRAMEBUFFER, target.framebuffer)
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, target.texture, 0)
    target.width = width
    target.height = height
    return target
  }
}
