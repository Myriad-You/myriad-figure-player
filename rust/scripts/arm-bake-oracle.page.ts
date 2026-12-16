// The page side of arm-bake-oracle.ts, bundled for the browser: each job's passes drawn with the sleeve's own bake
// program as `bakeInto` (src/anime25drig/arm3dBake.ts) draws them, and read back.
import { BAKE_FS, BAKE_VS } from '../../src/anime25drig/arm3dShaders'

export interface Pass {
  mip: boolean
  rect: number[]
  minFace: number
  maskFrom: number
  vmax: number
  over: number[] | null
  inset: number
  /** Where in the picture's canvas each vertex is (shares), then how far it faces you. */
  at: number[]
}
export interface Job { uv: number[]; idx: number[]; view: number[]; overRows: number[]; passes: Pass[] }

export function run(picture: { width: number; height: number; pixels: number[] }, W: number, H: number, jobs: Job[]): { baked: number[][]; renderer: string } {
  const gl = document.createElement('canvas').getContext('webgl2')!
  gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, 0)
  const program = gl.createProgram()
  for (const [kind, source] of [[gl.VERTEX_SHADER, BAKE_VS], [gl.FRAGMENT_SHADER, BAKE_FS]] as const) {
    const shader = gl.createShader(kind)!
    gl.shaderSource(shader, source)
    gl.compileShader(shader)
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(String(gl.getShaderInfoLog(shader)))
    gl.attachShader(program, shader)
  }
  gl.linkProgram(program)
  gl.useProgram(program)
  const pictures = [true, false].map(mip => {
    const texture = gl.createTexture()
    gl.bindTexture(gl.TEXTURE_2D, texture)
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, picture.width, picture.height, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(picture.pixels))
    if (mip) gl.generateMipmap(gl.TEXTURE_2D)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, mip ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
    return texture
  })
  const out = gl.createTexture()
  gl.bindTexture(gl.TEXTURE_2D, out)
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, W, H, 0, gl.RGBA, gl.UNSIGNED_BYTE, null)
  gl.bindFramebuffer(gl.FRAMEBUFFER, gl.createFramebuffer())
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, out, 0)
  gl.viewport(0, 0, W, H)
  gl.enable(gl.BLEND)
  gl.blendFunc(gl.ONE_MINUS_DST_ALPHA, gl.ONE)
  const at = (name: string) => gl.getUniformLocation(program, name)
  const send = (name: string, size: number, values: number[]) => {
    const i = gl.getAttribLocation(program, name)
    if (i < 0) return
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer())
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(values), gl.STATIC_DRAW)
    gl.enableVertexAttribArray(i)
    gl.vertexAttribPointer(i, size, gl.FLOAT, false, 0, 0)
  }
  const baked = jobs.map((job) => {
    gl.clear(gl.COLOR_BUFFER_BIT)
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer())
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint32Array(job.idx), gl.STATIC_DRAW)
    send('aUv', 2, job.uv)
    for (const pass of job.passes) {
      send('aPic', 2, pass.at.filter((_, i) => i % 3 !== 2))
      send('aNrm', 3, pass.at.flatMap((v, i) => i % 3 === 2 ? [0, 0, v] : []))
      gl.bindTexture(gl.TEXTURE_2D, pictures[pass.mip ? 0 : 1]!)
      gl.uniform4fv(at('uRect'), pass.rect)
      gl.uniform1f(at('uMinFace'), pass.minFace)
      gl.uniform1f(at('uMaskFrom'), pass.maskFrom)
      gl.uniform1f(at('uVmax'), pass.vmax)
      gl.uniform4fv(at('uOver'), pass.over?.slice(0, 4) ?? [0, 0, 0, 0])
      gl.uniform1f(at('uOverR'), pass.over?.[4] ?? 0)
      gl.uniform2fv(at('uView'), job.view)
      gl.uniform1f(at('uInset'), pass.inset)
      gl.uniform2fv(at('uOverRows'), job.overRows)
      gl.drawElements(gl.TRIANGLES, job.idx.length, gl.UNSIGNED_INT, 0)
    }
    const pixels = new Uint8Array(W * H * 4)
    gl.readPixels(0, 0, W, H, gl.RGBA, gl.UNSIGNED_BYTE, pixels)
    return [...pixels]
  })
  const info = gl.getExtension('WEBGL_debug_renderer_info')
  if (gl.getError()) throw new Error('GL error')
  return { baked, renderer: info ? String(gl.getParameter(info.UNMASKED_RENDERER_WEBGL)) : 'unknown' }
}
