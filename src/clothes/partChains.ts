import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Anime25DRenderFrame } from '../render/renderer'
import { packageLayerOf } from '../edit/editPreview'
import { layerPointInView } from '../edit/poseCorrectionStage'
import { carryRestPoint } from '../mesh/carryRestPoint'
import { cutFrom } from './partSplit'

/** The chains of joints a layer's own part swings by (`Anime25DStage.partChains`), each from its root to its tip. */
export interface Anime25DPartChains {
  /** Whose they are: `automatic`, worked out by the player from what the part is; `package`, given by the package or by an editor's preview (givenChains.ts). */
  source: 'automatic' | 'package'
  /** The joints as the part is drawn in the package, canvas pixels. */
  rest: Array<Array<[number, number]>>
  /** The same joints where they were on the canvas in the last frame; as at rest before the first. */
  now: Array<Array<[number, number]>>
}

type ChainLayer = Pick<Anime25DGpuLayer, 'source' | 'packageName' | 'rest' | 'deformed' | 'indices' | 'layerTransform' | 'attachment' | 'piecePhysics' | 'earwearPhysics'>

const CARRIED = Float32Array.of(1, 0, 0, 0, 1, 0, 0, 0, 1)

/**
 * The chains of the part drawn alone in the package's layer `name`, over every layer the player draws it as (a pair's
 * two halves). A garment's piece, or one given chains, has its own (piecePhysics.ts); a pendulum (earwearPhysics.ts) is one of two joints,
 * where it hangs from and its foot. Null for a layer with neither, a charm cut out of the layer included: that is not
 * the layer's own. `frame` null, none was drawn yet.
 */
export function partChainsOf(layers: readonly ChainLayer[], name: string, frame: Readonly<Anime25DRenderFrame> | null): Anime25DPartChains | null {
  const rest: Anime25DPartChains['rest'] = []
  let source: Anime25DPartChains['source'] = 'automatic'
  const now: Anime25DPartChains['now'] = []
  const add = (joints: Array<[number, number]>, placed: Array<[number, number]>, transform: Float32Array) => {
    rest.push(joints)
    now.push(frame ? placed.map(([x, y]) => { const at = layerPointInView(x, y, transform, frame); return [at.x, at.y] }) : joints.map(([x, y]) => [x, y]))
  }
  for (const layer of layers) {
    if ((layer.packageName ?? packageLayerOf(layer.source).name) !== name || cutFrom(layer.source) !== undefined) continue
    if (layer.piecePhysics) {
      if (layer.piecePhysics.given) source = 'package'
      // Posed, they are where the layer's transform puts them already; never swung (a bust's skirt that is all her own
      // turning), they go as the layer does.
      for (const chain of layer.piecePhysics.joints()) add(chain.rest, chain.now ?? chain.rest, chain.now ? CARRIED : layer.layerTransform)
    }
    else if (layer.earwearPhysics && layer.attachment) {
      const { x, y } = layer.earwearPhysics.from ?? layer.attachment
      const joints: Array<[number, number]> = [[x, y], [x, y + layer.earwearPhysics.length]]
      // Where its drawing has gone, by its swing and by its host's keys alike.
      add(joints, joints.map(([jx, jy]) => {
        const at = carryRestPoint(layer.rest, layer.indices, layer.deformed, jx, jy)
        return [at.x, at.y]
      }), layer.layerTransform)
    }
  }
  return rest.length ? { source, rest, now } : null
}
