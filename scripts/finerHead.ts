// A package whose head is packed twice as fine as the rest of its atlas, made of one packed evenly: for holding the
// players to reading each layer at its own density (src/render/atlasSampling.ts). The finer cuts are the package's own
// at twice the size, each pixel made four that differ and average to it: read whole they have a fine check over them,
// read a level down they are the cut they were made of.

const GUTTER = 8
/** How far the four pixels are from the one they are made of, up and down in turn. */
const CHECK = 24

export interface FinerPicture { width: number, height: number, rgba: Uint8Array | Uint8ClampedArray }
interface Layer { group: string, w: number, h: number, atlas: { x: number, y: number, w: number, h: number } }

/** Packs `layers`' head at twice its density, changing where they lie in the atlas, and gives the atlas they then have. */
export function finerHead(layers: Layer[], atlas: FinerPicture): FinerPicture {
  const { width, height } = atlas
  const widest = Math.max(...layers.map(layer => layer.w))
  const cuts = layers
    .filter(layer => layer.group === 'head' && layer.w < widest)
    .map(layer => ({ layer, x: Math.round(layer.atlas.x * width), y: Math.round(layer.atlas.y * height), w: Math.round(layer.atlas.w * width), h: Math.round(layer.atlas.h * height) }))
    // (A cut drawn larger than it is would not be twice as fine as the canvas.)
    .filter(({ layer, w, h }) => w >= layer.w && h >= layer.h)
  const across = Math.max(width, ...cuts.map(cut => 2 * cut.w + 2 * GUTTER))
  // In rows under the atlas as it was.
  let [x, y, row] = [GUTTER, height + GUTTER, 0]
  const places = cuts.map((cut) => {
    if (x + 2 * cut.w + GUTTER > across) [x, y, row] = [GUTTER, y + row + GUTTER, 0]
    const place = { ...cut, left: x, top: y }
    x += 2 * cut.w + GUTTER
    row = Math.max(row, 2 * cut.h)
    return place
  })
  const down = y + row + GUTTER
  const rgba = new Uint8ClampedArray(across * down * 4)
  for (let line = 0; line < height; line += 1) rgba.set(atlas.rgba.subarray(line * width * 4, (line + 1) * width * 4), line * across * 4)
  for (const { x: fromX, y: fromY, w, h, left, top } of places) {
    for (let v = 0; v < 2 * h; v += 1) {
      for (let u = 0; u < 2 * w; u += 1) {
        const from = ((fromY + (v >> 1)) * width + fromX + (u >> 1)) * 4
        const to = ((top + v) * across + left + u) * 4
        for (let c = 0; c < 3; c += 1) {
          const own = atlas.rgba[from + c]!
          const off = Math.min(CHECK, own, 255 - own)
          rgba[to + c] = own + ((u + v) % 2 === 0 ? off : -off)
        }
        rgba[to + 3] = atlas.rgba[from + 3]!
      }
    }
  }
  for (const { atlas: rect } of layers) Object.assign(rect, { x: rect.x * width / across, y: rect.y * height / down, w: rect.w * width / across, h: rect.h * height / down })
  for (const { layer, left, top, w, h } of places) layer.atlas = { x: left / across, y: top / down, w: 2 * w / across, h: 2 * h / down }
  return { width: across, height: down, rgba }
}
