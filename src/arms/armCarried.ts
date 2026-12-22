import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Anime25DArmSide } from './armVariantPresenter'
import { layerMount } from '../clothes/layerMount'
import { cutFrom } from '../clothes/partSplit'
import { packageLayerOf } from '../edit/editPreview'

type Worn = Pick<Anime25DGpuLayer, 'source'>

/** A piece an arm wears, and the middle of the one straight on the arm: itself, or the one it hangs from or is worn on. */
export interface CarriedPiece<L extends Worn = Anime25DGpuLayer> {
  layer: L
  x: number
  y: number
}

export type CarriedPieces<L extends Worn = Anime25DGpuLayer> = Record<Anime25DArmSide, CarriedPiece<L>[]>

const middle = ({ x, w }: Readonly<{ x: number; w: number }>) => x + w / 2

/**
 * What each side's drawn arm wears that is a layer of its own: mounted on it (docs/format.md §5.3.7), on such a piece, or
 * cut out of one to swing. One worn on either arm (`handwear`, no side) is the nearer one's; one worn on what is only
 * partly on an arm (a class alone, `objects`) is not the arm's.
 */
export function carriedPieces<L extends Worn>(layers: readonly L[]): CarriedPieces<L> {
  const out: CarriedPieces<L> = { L: [], R: [] }
  const arms = layers.filter(layer => layer.source.role === 'handwear' && layer.source.side)
  if (arms.length === 0) return out
  const found = new Map<L, { side: Anime25DArmSide; on: L }>()
  for (let more = true; more;) {
    more = false
    for (const layer of layers) {
      if (found.has(layer) || arms.includes(layer)) continue
      const from = cutFrom(layer.source)
      const mount = from ? null : layerMount(layer.source)
      if (!mount && !from) continue
      const off = (arm: L) => Math.abs(middle(arm.source) - middle(layer.source))
      const arm = mount && arms.filter(it => mount.holds(packageLayerOf(it.source))).reduce<L | null>((best, it) => best && off(best) <= off(it) ? best : it, null)
      const hosts = arm ? [] : layers.filter(it => it !== layer && (from ? it.source.name === from : mount!.holds(packageLayerOf(it.source))))
      const host = hosts.every(it => found.has(it)) ? found.get(hosts[0]) : undefined
      if (!arm && !host) continue
      found.set(layer, arm ? { side: arm.source.side!, on: layer } : host!)
      more = true
    }
  }
  for (const layer of layers) {
    const at = found.get(layer)
    if (at) out[at.side].push({ layer, x: middle(at.on.source), y: at.on.source.y + at.on.source.h / 2 })
  }
  return out
}
