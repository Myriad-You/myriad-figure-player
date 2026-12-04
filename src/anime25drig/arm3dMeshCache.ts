// The modelled arm's meshes kept from one draw to the next (arm3dView.ts). Each is built from numbers alone (its
// shape, pose and the like); asked for again with the very same numbers, the mesh kept is handed back instead of one
// built again, which would come out the same, number for number. The same means the same bits: a number apart in its
// last place, or a negative zero for a zero, is another input, and the mesh is built.
import type { Arm3DMesh } from './arm3dMesh'
import type { Arm3DPose, Arm3DShape } from './arm3dMotion'
import { arm3DHandMesh, arm3DSleeveMesh, arm3DWristMesh } from './arm3dMesh'

const LIST = Symbol('list')
const VIEW = Symbol('view')
const RECORD = Symbol('record')
const OTHER = Symbol('other')

/**
 * Inputs written out flat: their numbers in order (as numbers, so none is made into an object), and everything else
 * about them (each list's and record's kind and size, a record's keys, which places hold something other than a
 * number and what) in `marks`. Two inputs write out the same only if they are the same all through.
 */
class Written {
  marks: unknown[] = []
  numbers = new Float64Array(512)
  /** The numbers' bits, a pair to each. */
  bits = new Uint32Array(this.numbers.buffer)
  count = 0

  clear(): void {
    this.marks.length = 0
    this.count = 0
  }

  private number(value: number): void {
    if (this.count === this.numbers.length) {
      const grown = new Float64Array(this.count * 2)
      grown.set(this.numbers)
      this.numbers = grown
      this.bits = new Uint32Array(grown.buffer)
    }
    this.numbers[this.count] = value
    this.count += 1
  }

  /**
   * `value` after what is written. False where it holds something that is not plain data (a function, an object of
   * a class): what that would do to a mesh cannot be told from here.
   */
  write(value: unknown): boolean {
    if (typeof value === 'number') {
      this.number(value)
      return true
    }
    return this.other(value)
  }

  /**
   * A value that is not a number: itself; or a list's kind and size, how many of its places hold no number, and each
   * of those (its place, then what is there); or a record's size and its keys, each key of no number marked so and
   * followed by what it has.
   */
  private other(value: unknown): boolean {
    const marks = this.marks
    if (value === null || typeof value !== 'object') {
      if (typeof value === 'function' || typeof value === 'symbol') return false
      marks.push(value)
      return true
    }
    if (Array.isArray(value) || (ArrayBuffer.isView(value) && !(value instanceof DataView))) {
      const list = value as unknown[] | Float64Array
      // (A typed array with its kind: the numbers one kind holds are not another's.)
      if (!Array.isArray(value)) marks.push(VIEW, (value as object).constructor)
      const at = marks.push(LIST, list.length, 0) - 1
      let others = 0
      let i = 0
      // Stepped through, not read by its places (`list[i]`), though either reads the same. Read by their places here
      // (the one place lists of every kind are read), the pose's points made the meshes built after them about a
      // third slower in Node, by its count of instructions; why was not found. Stepped through, they do not.
      for (const item of list) {
        if (typeof item === 'number') {
          this.number(item)
        }
        else {
          marks.push(i)
          if (!this.other(item)) return false
          others += 1
        }
        i += 1
      }
      marks[at] = others
      return true
    }
    const proto: unknown = Object.getPrototypeOf(value)
    if (proto !== Object.prototype && proto !== null) return false
    const at = marks.push(RECORD, 0) - 1
    let keys = 0
    for (const key in value) {
      const item = (value as Record<string, unknown>)[key]
      marks.push(key)
      keys += 1
      if (typeof item === 'number') {
        this.number(item)
        continue
      }
      marks.push(OTHER)
      if (!this.other(item)) return false
    }
    marks[at] = keys
    return true
  }

  /** The same as `other`, as `Object.is` has it: every number the same bits (or neither a number at all), every mark the same. */
  same(other: Written): boolean {
    if (this.count !== other.count || this.marks.length !== other.marks.length) return false
    for (let i = 0; i < this.marks.length; i += 1) {
      if (!Object.is(this.marks[i], other.marks[i])) return false
    }
    const a = this.bits
    const b = other.bits
    for (let i = 0; i < this.count; i += 1) {
      if (a[i * 2] === b[i * 2] && a[i * 2 + 1] === b[i * 2 + 1]) continue
      // (Not a number is not a number whatever its bits.)
      if (!Number.isNaN(this.numbers[i]) || !Number.isNaN(other.numbers[i])) return false
    }
    return true
  }
}

/** What was last built, with the inputs it was built from as they were before it was. */
class Kept {
  private inputs = new Written()
  private asked = new Written()
  private mesh: Arm3DMesh | null = null

  /** The mesh kept if `inputs` are the ones it was built from, bit for bit; else `build`'s, kept for the next time. */
  get(inputs: readonly unknown[], build: () => Arm3DMesh): Arm3DMesh {
    const asked = this.asked
    asked.clear()
    const plain = asked.write(inputs)
    if (plain && this.mesh !== null && asked.same(this.inputs)) return this.mesh
    // (Written out before it is built: an input the building changed would not be the one kept.)
    this.asked = this.inputs
    this.inputs = asked
    this.mesh = null
    const mesh = build()
    if (plain) this.mesh = mesh
    return mesh
  }
}

/**
 * One arm's sleeve, wrist and hand as last built. What they hand back is never to be changed: it is handed back
 * again, and what is drawn with it is not sent again (`Arm3DGpuMesh.sendKept`).
 */
export class Arm3DBuiltMeshes {
  private readonly kept = { sleeve: new Kept(), wrist: new Kept(), hand: new Kept() }

  /** `arm3DSleeveMesh`. */
  sleeve(shape: Arm3DShape, pose: Arm3DPose, rest: number, px: number, near: number | undefined): Arm3DMesh {
    return this.kept.sleeve.get([shape, pose, rest, px, near], () => arm3DSleeveMesh(shape, pose, rest, px, near))
  }

  /** `arm3DWristMesh`. */
  wrist(shape: Arm3DShape, pose: Arm3DPose, rest: number): Arm3DMesh {
    return this.kept.wrist.get([shape, pose, rest], () => arm3DWristMesh(shape, pose, rest))
  }

  /** `arm3DHandMesh`. */
  hand(shape: Arm3DShape, pose: Arm3DPose, palm: Array<[number, number]> | null): Arm3DMesh {
    return this.kept.hand.get([shape, pose, palm], () => arm3DHandMesh(shape, pose, palm))
  }
}
