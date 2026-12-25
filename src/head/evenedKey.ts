import type { Anime25DTurnKey, Anime25DTurnKeyforms, Anime25DTurnLattice } from './turnKeyforms'

/** How far the face's key is evened, as a share of its box: the standard deviation of the average it is taken by. */
const FACE_EVENING = 0.08
/** Where down its box the face's key begins to be evened, and from where it is wholly so: her jaw, not her temples. */
const EVENED_FROM = 0.5
const EVENED_BY = 0.8
/**
 * Where her cheek by the near ear keeps to the drawing: from its edge, as shares of the box's width, whole to the first
 * and gone by the second; and down the box the same.
 */
const CHEEK_ACROSS = [0.25, 0.5] as const
const CHEEK_DOWN = [0.7, 0.9] as const

const evenedFaces = new WeakMap<Anime25DTurnKey, Anime25DTurnKey>()

/**
 * The face's key, evened. It is fitted along the drawn line of her jaw, and
 * the fit leaves small bumps there from one lattice point to the next, which
 * draw her chin flat or with a corner either side. The skin has no feature of
 * its own to keep in place, so its key can be averaged over its neighbours;
 * above the jaw it is left as fitted, where it meets her ears. A mouth, nose
 * or brow that takes the face's key takes it evened too, and stays on the skin.
 * Turned, the average draws her cheek in from the near ear, the left one of the canvas at
 * a full turn right, and what is behind shows between the two: there it is kept out where it was fitted.
 */
export function evenedFace(keyforms: Readonly<Anime25DTurnKeyforms>): Anime25DTurnKey | undefined {
  const face = keyforms.face
  if (!face) return undefined
  let evened = evenedFaces.get(face)
  if (!evened) {
    evened = { ...face, plus: cheekKept(face.plus, 1), minus: cheekKept(face.minus, -1) }
    if (face.up) evened.up = evenedLattice(face.up)
    if (face.down) evened.down = evenedLattice(face.down)
    evenedFaces.set(face, evened)
  }
  return evened
}

/** Eased from 0 at `from` to 1 at `by`. */
function eased(at: number, from: number, by: number): number {
  const t = Math.max(0, Math.min(1, (at - from) / (by - from)))
  return t * t * (3 - 2 * t)
}

/** A turn's lattice evened, but no further into her face by the near ear than as fitted; `side` 1 has that ear on the left of the canvas, -1 on the right. */
export function cheekKept(lattice: Readonly<Anime25DTurnLattice>, side: 1 | -1): Anime25DTurnLattice {
  const { grid, back } = lattice
  const last = grid - 1
  const evened = evenedLattice(lattice)
  return {
    ...evened,
    back: evened.back.map((v, n) => {
      // A lattice point's offset is back to rest: less of it at the left edge draws the edge further right.
      const drawnIn = (back[n]! - v) * side
      if (n % 2 || drawnIn <= 0) return v
      const across = ((n / 2) % grid) / last
      const down = Math.floor(n / 2 / grid) / last
      const share = (1 - eased(side > 0 ? across : 1 - across, ...CHEEK_ACROSS)) * (1 - eased(down, ...CHEEK_DOWN))
      return v + (back[n]! - v) * share
    }),
  }
}

/**
 * A lattice with its lower part averaged over its neighbours, across and then down. Past an edge
 * the offsets go on as they came to it (each the edge's twice less the one as
 * far inside), so a key that only moves or stretches the part is left as it is.
 */
export function evenedLattice(lattice: Readonly<Anime25DTurnLattice>): Anime25DTurnLattice {
  const { grid, back } = lattice
  const last = grid - 1
  const deviation = FACE_EVENING * last
  const reach = Math.ceil(3 * deviation)
  const weights = Array.from({ length: 2 * reach + 1 }, (_, n) => Math.exp((-0.5 * (n - reach) * (n - reach)) / (deviation * deviation)))
  const total = weights.reduce((sum, w) => sum + w, 0)
  const averaged = (values: readonly number[], step: number, across: number) => {
    const out = Array.from(values)
    for (let line = 0; line < grid; line++) {
      for (let c = 0; c < 2; c++) {
        const at = (n: number) => values[(line * across + n * step) * 2 + c]
        for (let n = 0; n < grid; n++) {
          let sum = 0
          for (let k = -reach; k <= reach; k++) {
            const m = n + k
            const value = m < 0 ? 2 * at(0) - at(-m) : m > last ? 2 * at(last) - at(2 * last - m) : at(m)
            sum += weights[k + reach] * value
          }
          out[(line * across + n * step) * 2 + c] = sum / total
        }
      }
    }
    return out
  }
  const even = averaged(averaged(back, 1, grid), grid, 1)
  return {
    ...lattice,
    back: back.map((v, n) => {
      return v + (even[n] - v) * eased(Math.floor(n / 2 / grid) / last, EVENED_FROM, EVENED_BY)
    }),
  }
}
