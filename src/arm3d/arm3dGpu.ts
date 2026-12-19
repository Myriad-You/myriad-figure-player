// The modelled arm's programs and meshes on the GPU (arm3dView.ts). A program sends a uniform only when its value
// changes, as it keeps its uniforms between draws. A mesh keeps its own vertex arrays and indices in buffers of its
// own, read through a vertex array object per program and layout, and sends a buffer on only when its numbers change.

/** Which attribute reads which of a mesh's arrays, and how many floats a vertex has there. */
export type Arm3DLayout = readonly (readonly [attribute: string, array: string, size: number])[]

function compile(gl: WebGL2RenderingContext, vs: string, fs: string): WebGLProgram {
  const program = gl.createProgram()
  let shader: WebGLShader | null = null
  try {
    for (const [type, source] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]] as const) {
      shader = gl.createShader(type)
      if (!shader) throw new Error('arm shader')
      gl.shaderSource(shader, source)
      gl.compileShader(shader)
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader) ?? 'arm shader')
      gl.attachShader(program, shader)
      gl.deleteShader(shader)
    }
    gl.linkProgram(program)
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program) ?? 'arm program')
    return program
  } catch (error) {
    gl.deleteShader(shader)
    gl.deleteProgram(program)
    throw error
  }
}

/** One of the arm's programs. Its uniforms are set only while it is the program in use. */
export class Arm3DProgram {
  readonly program: WebGLProgram
  private readonly attributes = new Map<string, number>()
  private readonly locations = new Map<string, WebGLUniformLocation | null>()
  /** What each uniform holds: an array uniform's elements from its first. */
  private readonly held = new Map<string, Float64Array>()
  private readonly next = new Float64Array(4)

  constructor(private readonly gl: WebGL2RenderingContext, vs: string, fs: string) {
    this.program = compile(gl, vs, fs)
  }

  attribute(name: string): number {
    let at = this.attributes.get(name)
    if (at === undefined) this.attributes.set(name, at = this.gl.getAttribLocation(this.program, name))
    return at
  }

  /** Where to send `values` (the first `count`) for `name`; null when it holds them already, or has no such uniform. */
  private changed(name: string, values: ArrayLike<number>, count: number): WebGLUniformLocation | null {
    let at = this.locations.get(name)
    if (at === undefined) this.locations.set(name, at = this.gl.getUniformLocation(this.program, name))
    if (!at) return null
    let held = this.held.get(name)
    if (held && held.length >= count) {
      let same = true
      for (let i = 0; i < count && same; i += 1) same = Object.is(held[i], values[i])
      if (same) return null
    } else {
      const grown = new Float64Array(count)
      if (held) grown.set(held)
      this.held.set(name, held = grown)
    }
    for (let i = 0; i < count; i += 1) held[i] = values[i]
    return at
  }

  set1i(name: string, x: number): void {
    this.next[0] = x
    const at = this.changed(name, this.next, 1)
    if (at) this.gl.uniform1i(at, x)
  }

  set1f(name: string, x: number): void {
    this.next[0] = x
    const at = this.changed(name, this.next, 1)
    if (at) this.gl.uniform1f(at, x)
  }

  set2f(name: string, x: number, y: number): void {
    this.next[0] = x
    this.next[1] = y
    const at = this.changed(name, this.next, 2)
    if (at) this.gl.uniform2f(at, x, y)
  }

  set3f(name: string, x: number, y: number, z: number): void {
    this.next[0] = x
    this.next[1] = y
    this.next[2] = z
    const at = this.changed(name, this.next, 3)
    if (at) this.gl.uniform3f(at, x, y, z)
  }

  set4f(name: string, x: number, y: number, z: number, w: number): void {
    this.next[0] = x
    this.next[1] = y
    this.next[2] = z
    this.next[3] = w
    const at = this.changed(name, this.next, 4)
    if (at) this.gl.uniform4f(at, x, y, z, w)
  }

  /** A vec2 or vec3 or vec4 (`size`), or an array of them from its first: the first `count` floats of `values`. */
  setv(name: string, size: 2 | 3 | 4, values: ArrayLike<number>, count = values.length): void {
    const at = this.changed(name, values, count)
    if (!at) return
    const list = values as Float32List
    if (size === 2) this.gl.uniform2fv(at, list, 0, count)
    else if (size === 3) this.gl.uniform3fv(at, list, 0, count)
    else this.gl.uniform4fv(at, list, 0, count)
  }

  dispose(): void {
    this.gl.deleteProgram(this.program)
  }
}

interface Held<T extends Float32Array | Uint32Array> {
  buffer: WebGLBuffer
  /** The numbers sent: the first `length` of it, past them room to grow into. */
  data: T
  length: number
  /** Changed since sent (indices only: a vertex array is sent as it changes). */
  stale: boolean
  /** The very array `data` was last taken from, where that one is never changed once made (`sendKept`); else null. */
  from: object | null
}

const NONE = new Float32Array(0)

/**
 * One mesh of the arm on the GPU. `send` and `indices` hold this frame's numbers (unchanged ones are not sent again),
 * `bind` makes it the vertex array a program draws from.
 */
export class Arm3DGpuMesh {
  private readonly arrays = new Map<string, Held<Float32Array>>()
  private index: Held<Uint32Array> | null = null
  private readonly bound = new Map<Arm3DProgram, Map<Arm3DLayout, WebGLVertexArrayObject>>()

  /**
   * `missing` is told of a buffer or vertex array the context would not make (a lost one makes none). With `shared`,
   * the mesh has only indices of its own: its vertex arrays are that mesh's, as that mesh was last sent them.
   */
  constructor(private readonly gl: WebGL2RenderingContext, private readonly missing: () => void, private readonly shared?: Arm3DGpuMesh) {}

  /** How many indices it draws. */
  get count(): number {
    return this.index?.length ?? 0
  }

  private array(name: string): Held<Float32Array> {
    if (this.shared) return this.shared.array(name)
    let held = this.arrays.get(name)
    if (!held) this.arrays.set(name, held = this.made(this.gl.createBuffer(), NONE))
    return held
  }

  private made<T extends Float32Array | Uint32Array>(buffer: WebGLBuffer | null, data: T): Held<T> {
    if (!buffer) this.missing()
    return { buffer: buffer!, data, length: 0, stale: false, from: null }
  }

  /** The vertex array `name`: the first `length` of `values`, or as many zeros without them. */
  send(name: string, values: ArrayLike<number> | null, length = values?.length ?? 0): void {
    const held = this.array(name)
    held.from = null
    if (held.data.length < length) held.data = grown(held.data, new Float32Array(length))
    const changed = !values
      ? takeZeros(held.data, length)
      : values instanceof Float64Array
        ? takeFloat64(held.data, values, length)
        : values instanceof Float32Array ? takeFloat32(held.data, values, length) : takeNumbers(held.data, values, length)
    if (!changed && held.length === length) return
    held.length = length
    this.gl.bindBuffer(this.gl.ARRAY_BUFFER, held.buffer)
    upload(this.gl, this.gl.ARRAY_BUFFER, held)
  }

  /**
   * `send` for an array that is never changed once it is made (a mesh's own, arm3dTube.ts): while it is the one
   * held, the same array given again holds the same numbers, and is not looked through again.
   */
  sendKept(name: string, values: ArrayLike<number>): void {
    const held = this.array(name)
    if (held.from === values && held.length === values.length) return
    this.send(name, values)
    held.from = values
  }

  /** The triangles' indices, the first `length` of `values`; sent with the next bind. */
  indices(values: ArrayLike<number>, length = values.length): void {
    const held = (this.index ??= this.made(this.gl.createBuffer(), new Uint32Array(0)))
    held.from = null
    if (held.data.length < length) held.data = grown(held.data, new Uint32Array(length))
    if ((values instanceof Uint32Array ? takeUint32(held.data, values, length) : takeIndices(held.data, values, length)) || held.length !== length) held.stale = true
    held.length = length
  }

  /** `indices` for an array never changed once it is made, as `sendKept`. */
  indicesKept(values: ArrayLike<number>): void {
    if (this.index?.from === values && this.index.length === values.length) return
    this.indices(values)
    this.index!.from = values
  }

  /** Binds the mesh's vertex array for `program` reading `layout`, its indices sent first if they changed. */
  bind(program: Arm3DProgram, layout: Arm3DLayout): void {
    const gl = this.gl
    let made = this.bound.get(program)
    if (!made) this.bound.set(program, made = new Map())
    const vao = made.get(layout)
    if (vao) gl.bindVertexArray(vao)
    else made.set(layout, this.vertexArray(program, layout))
    const index = this.index
    if (index?.stale) {
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, index.buffer)
      upload(gl, gl.ELEMENT_ARRAY_BUFFER, index)
      index.stale = false
    }
  }

  /** A vertex array reading `layout` of this mesh's arrays for `program`, bound. */
  private vertexArray(program: Arm3DProgram, layout: Arm3DLayout): WebGLVertexArrayObject {
    const gl = this.gl
    const vao = gl.createVertexArray()
    if (!vao) this.missing()
    gl.bindVertexArray(vao)
    for (const [attribute, name, size] of layout) {
      const at = program.attribute(attribute)
      if (at < 0) continue
      gl.bindBuffer(gl.ARRAY_BUFFER, this.array(name).buffer)
      gl.enableVertexAttribArray(at)
      gl.vertexAttribPointer(at, size, gl.FLOAT, false, 0, 0)
    }
    this.index ??= this.made(gl.createBuffer(), new Uint32Array(0))
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.index.buffer)
    return vao!
  }

  dispose(): void {
    const gl = this.gl
    for (const made of this.bound.values()) {
      for (const vao of made.values()) gl.deleteVertexArray(vao)
    }
    for (const held of this.arrays.values()) gl.deleteBuffer(held.buffer)
    if (this.index) gl.deleteBuffer(this.index.buffer)
    this.bound.clear()
    this.arrays.clear()
    this.index = null
  }
}

/** `to`, holding what `from` held: it is compared against before it is written over. */
function grown<T extends Float32Array | Uint32Array>(from: T, to: T): T {
  to.set(from)
  return to
}

// What changed of the first `length` numbers, written into `data` (the GPU's float32, so a number as float32 and a
// negative zero apart from a zero). One loop for each kind of array it is given: kept apart, each stays fast.

function takeNumbers(data: Float32Array, values: ArrayLike<number>, length: number): boolean {
  let changed = false
  for (let i = 0; i < length; i += 1) {
    const v = Math.fround(values[i])
    if (Object.is(data[i], v)) continue
    data[i] = v
    changed = true
  }
  return changed
}

function takeFloat64(data: Float32Array, values: Float64Array, length: number): boolean {
  let changed = false
  for (let i = 0; i < length; i += 1) {
    const v = Math.fround(values[i])
    if (Object.is(data[i], v)) continue
    data[i] = v
    changed = true
  }
  return changed
}

function takeFloat32(data: Float32Array, values: Float32Array, length: number): boolean {
  let changed = false
  for (let i = 0; i < length; i += 1) {
    const v = values[i]
    if (Object.is(data[i], v)) continue
    data[i] = v
    changed = true
  }
  return changed
}

function takeZeros(data: Float32Array, length: number): boolean {
  let changed = false
  for (let i = 0; i < length; i += 1) {
    if (Object.is(data[i], 0)) continue
    data[i] = 0
    changed = true
  }
  return changed
}

function takeIndices(data: Uint32Array, values: ArrayLike<number>, length: number): boolean {
  let changed = false
  for (let i = 0; i < length; i += 1) {
    const v = values[i]
    if (data[i] === v) continue
    data[i] = v
    changed = true
  }
  return changed
}

function takeUint32(data: Uint32Array, values: Uint32Array, length: number): boolean {
  let changed = false
  for (let i = 0; i < length; i += 1) {
    const v = values[i]
    if (data[i] === v) continue
    data[i] = v
    changed = true
  }
  return changed
}

/** Sends what `held` holds as its buffer's whole (bound to `target`). */
function upload(gl: WebGL2RenderingContext, target: number, held: Held<Float32Array | Uint32Array>): void {
  // (A length of 0 would send all of `data`.)
  if (held.length === 0) gl.bufferData(target, 0, gl.DYNAMIC_DRAW)
  else gl.bufferData(target, held.data, gl.DYNAMIC_DRAW, 0, held.length)
}
