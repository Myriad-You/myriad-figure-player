import type { OwnMouth } from '../package/ownFace'
import type { Anime25DPlaybackLayer } from '../package/types'
import type { Anime25DLayerBinding } from './layerBinding'
import { lineAt, slopeAt } from '../face/ownCurve'
import { localToAtlasUv } from './atlasUv'

/** The outline takes this many rows of cells along either lip, over this many of its widths. */
const RIM_ROWS = 2
const RIM = 1.3

/**
 * Lays an own mouth's mesh along its lips as drawn (docs/format.md §5.15.3): its columns closer to the corners, its
 * rows with the outline. Cells straight across the canvas would cut the outline slantwise, and a mouth nearly shut
 * would have it in steps. As many vertices as before, joined as they were.
 */
export function layAlongLips(binding: Anime25DLayerBinding, source: Readonly<Pick<Anime25DPlaybackLayer, 'x' | 'y' | 'w' | 'h' | 'atlas'>>, mouth: Readonly<OwnMouth>): void {
  const { rest, atlasUvs, cols, rows } = binding
  if (cols < 6 || rows < 2 * RIM_ROWS + 4) return
  const { ah, lineWidth } = mouth
  const width = ah.x1 - ah.x0
  const right = source.x + source.w
  const bottom = source.y + source.h
  const within = (value: number, least: number, most: number) => Math.max(least, Math.min(most, value))
  for (let col = 0; col <= cols; col++) {
    const x = col === 0 ? source.x : col === cols ? right
      : within(ah.x0 + width * (1 - Math.cos(Math.PI * (col - 1) / (cols - 2))) / 2, source.x, right)
    const t = (x - ah.x0) / width
    const top = lineAt(ah.upper, t)
    const height = Math.max(0, lineAt(ah.lower, t) - top)
    // (A steep lip's stroke is that much taller.)
    const rimOf = (lip: readonly number[]) => Math.min(lineWidth * RIM * Math.min(6, Math.hypot(1, slopeAt(lip, width, t))), height / 3)
    const rim = rimOf(ah.upper)
    const under = rimOf(ah.lower)
    const inner = rows - 2 - 2 * RIM_ROWS
    for (let row = 0; row <= rows; row++) {
      const down = row - 1
      const up = rows - 1 - row
      const y = row === 0 ? source.y : row === rows ? bottom
        : down <= RIM_ROWS ? top + rim * down / RIM_ROWS
          : up <= RIM_ROWS ? top + height - under * up / RIM_ROWS
            : top + rim + (height - rim - under) * (down - RIM_ROWS) / inner
      const i = (row * (cols + 1) + col) * 2
      rest[i] = x
      rest[i + 1] = within(y, source.y, bottom)
      const [u, v] = localToAtlasUv(source.atlas, (x - source.x) / source.w, (rest[i + 1]! - source.y) / source.h)
      atlasUvs[i] = u
      atlasUvs[i + 1] = v
    }
  }
}
