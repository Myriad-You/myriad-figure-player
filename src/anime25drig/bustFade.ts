/** The share of the figure's drawn height a bust fades out over, at its lower edge. */
export const BUST_FADE = 0.12

/**
 * How much of the figure shows `fromBottom` pixels above the lower edge of where it is drawn, `height` pixels tall:
 * nothing at the edge, all of it from BUST_FADE of the height up, smoothstep between. As the shader has it.
 */
export function bustFadeAt(fromBottom: number, height: number): number {
  const t = Math.min(1, Math.max(0, fromBottom / (height * BUST_FADE)))
  return t * t * (3 - 2 * t)
}

/**
 * A bust that ends in a soft fade at its lower edge instead of a cut (FigurePlayer.setBustFade): the finished figure,
 * light and all, multiplied by bustFadeAt, once, so layers over layers fade as one. Off unless a host asks for it: a
 * host that fades the figure itself would fade it twice. A standing figure never fades: its feet are on the ground.
 */
export class BustFade {
  private program: WebGLProgram | null = null
  private vao: WebGLVertexArrayObject | null = null
  private failed = false

  /** Over the drawing buffer bound now, `width` × `height` pixels, all of which the figure fills. */
  paint(gl: WebGL2RenderingContext, width: number, height: number): void {
    if (this.failed || width <= 0 || height <= 0) return
    if (!this.program) {
      const program = gl.createProgram()!
      const sources = [
        `#version 300 es
        void main() {
          vec2 p = vec2(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0);
          gl_Position = vec4(p, 0.0, 1.0);
        }`,
        `#version 300 es
        precision highp float; uniform float edge; out vec4 color;
        void main() {
          float shown = smoothstep(0.0, 1.0, gl_FragCoord.y / edge);
          if (shown >= 1.0) discard;
          color = vec4(0.0, 0.0, 0.0, shown);
        }`,
      ]
      const shaders = sources.map((source, i) => {
        const shader = gl.createShader(i ? gl.FRAGMENT_SHADER : gl.VERTEX_SHADER)!
        gl.shaderSource(shader, source)
        gl.compileShader(shader)
        gl.attachShader(program, shader)
        return shader
      })
      gl.linkProgram(program)
      const linked = gl.getProgramParameter(program, gl.LINK_STATUS)
      for (const shader of shaders) gl.deleteShader(shader)
      if (!linked) {
        gl.deleteProgram(program)
        this.failed = true
        return
      }
      this.program = program
      this.vao = gl.createVertexArray()
    }
    gl.useProgram(this.program)
    gl.bindVertexArray(this.vao)
    gl.disable(gl.STENCIL_TEST)
    gl.enable(gl.BLEND)
    // What is drawn, colour and alpha alike (premultiplied), times how much of it shows there.
    gl.blendFuncSeparate(gl.ZERO, gl.SRC_ALPHA, gl.ZERO, gl.SRC_ALPHA)
    gl.uniform1f(gl.getUniformLocation(this.program, 'edge'), height * BUST_FADE)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
    gl.bindVertexArray(null)
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
  }

  dispose(gl: WebGL2RenderingContext): void {
    if (this.program) gl.deleteProgram(this.program)
    if (this.vao) gl.deleteVertexArray(this.vao)
    this.program = null
    this.vao = null
  }
}
