import type { Anime25DDrawSwitch } from '../package/drawing'
import { DRAW_SWITCH_SECONDS } from '../package/drawing'

// Layers that change places in the stack as the head turns (docs/format.md §5.15.1). Each switch has a share, 0 in the
// layers' own place … 1 moved, that runs from one to the other over the switch's seconds once the head has passed its
// angle; the stack to draw is made from the shares alone, so a pose that keeps them draws the same picture.

/** What of a layer the stack is made by. */
export interface SwitchedLayer {
  source: { name: string }
  /** The package's layer it is drawn for (a piece cut out of a layer goes with it). */
  packageName?: string
  frameOpacity: number
  followers?: SwitchedLayer[]
}

/** The head as the switches read it: the turn and nod that pick the layers' turn keys. */
type HeadPose = Readonly<Record<Anime25DDrawSwitch['axis'], number>>

export class DrawSwitches {
  private switches: readonly Anime25DDrawSwitch[] | undefined
  private moved: boolean[] = []
  private shares: number[] = []

  /** Moves on by `dt` seconds (Infinity: to where the head has them); a package's switches seen for the first time are where the head has them, at once. */
  step(switches: readonly Anime25DDrawSwitch[] | undefined, head: HeadPose, dt: number): void {
    const first = switches !== this.switches
    if (first) {
      this.switches = switches
      this.moved = (switches ?? []).map(() => false)
      this.shares = (switches ?? []).map(() => 0)
    }
    switches?.forEach((own, i) => {
      const further = own.past > own.back ? 1 : -1
      const value = head[own.axis] * further
      if (value >= own.past * further) this.moved[i] = true
      else if (value <= own.back * further) this.moved[i] = false
      const seconds = own.seconds ?? DRAW_SWITCH_SECONDS
      const most = first || seconds <= 0 ? 1 : Math.max(0, dt) / seconds
      const left = (this.moved[i] ? 1 : 0) - this.shares[i]!
      // (Landing on 0 or 1 exactly: only there is the layer drawn once.)
      this.shares[i] = Math.abs(left) <= most ? this.shares[i]! + left : this.shares[i]! + Math.sign(left) * most
    })
  }

  /** Each switch's share now; undefined for a package without any. */
  now(): number[] | undefined {
    return this.switches?.length ? this.shares.slice() : undefined
  }
}

/**
 * `layers` with what the switches have moved in its place; the same array while none has. Part way, a moving layer is
 * drawn twice: first its other place fades in with its own still whole, then its own fades out. So wherever nothing
 * lies between the two it is never seen through, and wherever something does it fades from over it to under it.
 *
 * With `among` (what of the stack is drawn again over a raised arm), only what is in it: a layer in its own place when
 * it is one of them, a moved one when the layer it is moved to is (one moved over the arm's own layer is not drawn again). Drawings that are not of the stack are as they are.
 */
export function switchedStack<T extends SwitchedLayer>(layers: readonly T[], switches: readonly Anime25DDrawSwitch[] | undefined, shares: readonly number[] | undefined, among?: readonly T[]): readonly T[] {
  if (!switches || !shares || !shares.some(share => share > 0) || among?.some(layer => !layers.includes(layer))) return among ?? layers
  const nameOf = (layer: T) => layer.packageName ?? layer.source.name
  /** How much of a layer is left in its own place. */
  const left = new Map<T, number>()
  /** What is drawn just before and just after each place of the stack. */
  const before = new Map<number, T[]>()
  const after = new Map<number, T[]>()
  switches.forEach(({ layers: names, under, over }, i) => {
    const share = shares[i] ?? 0
    if (!(share > 0)) return
    const place = under === undefined ? layers.findLastIndex(layer => nameOf(layer) === over) : layers.findIndex(layer => nameOf(layer) === under)
    // A layer the player did not make (one with no picture) is no place: they stay in their own.
    if (place < 0) return
    const moving = layers.filter(layer => names.includes(nameOf(layer)))
    const places = under === undefined ? after : before
    places.set(place, [...places.get(place) ?? [], ...moving.map(layer => faded(layer, Math.min(1, share * 2)))])
    for (const layer of moving) left.set(layer, Math.min(left.get(layer) ?? 1, Math.min(1, 2 - share * 2)))
  })
  return layers.flatMap((layer, at) => {
    if (among && !among.includes(layer)) return []
    const own = left.get(layer) ?? 1
    return [...before.get(at) ?? [], ...(own > 0 ? [faded(layer, own)] : []), ...after.get(at) ?? []]
  })
}

/** The layer as it is, drawn at a share of its opacity with what follows it; itself when that is all of it. */
function faded<T extends SwitchedLayer>(layer: T, share: number): T {
  if (share >= 1) return layer
  return Object.assign(Object.create(layer) as T, {
    frameOpacity: layer.frameOpacity * share,
    ...(layer.followers ? { followers: layer.followers.map(follower => faded(follower, share)) } : {}),
  })
}
