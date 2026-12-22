import type { PaintSource, PixelShift } from './editMarks'
import type { Anime25DEditRecolor } from './editPreview'
import assert from 'node:assert/strict'
import test from 'node:test'
import { checkMarks, inRegion, paintsOf, shiftPixel, underMark } from './editMarks'

const plain = [1, 1, 1] as const

test('a pixel is shifted to the byte as the edit program shifts it', () => {
  // What `apply` (edit/examples) made of these pixels with each step.
  const share = (value: number) => 1 - 0.65 * (1 - value / 255)
  const steps: PixelShift[] = [
    { hue: 120, saturation: 20, lightness: 0, tint: plain },
    { hue: -73, saturation: -35, lightness: 18, tint: plain },
    { hue: 25, saturation: 60, lightness: -22, tint: [share(0x40), share(0x80), share(0xC0)] },
  ]
  const made: [number[], number[][]][] = [
    [[231, 190, 231], [[236, 236, 185], [208, 212, 229], [121, 63, 148]]],
    [[91, 63, 139], [[152, 88, 50], [98, 150, 160], [58, 13, 116]]],
    [[125, 99, 175], [[191, 120, 83], [138, 173, 178], [76, 20, 155]]],
    [[138, 125, 223], [[229, 133, 119], [162, 215, 210], [75, 24, 198]]],
    [[125, 135, 146], [[168, 103, 134], [151, 163, 155], [20, 31, 145]]],
    [[230, 172, 231], [[236, 235, 167], [195, 203, 227], [122, 52, 145]]],
  ]
  for (const [[r, g, b], results] of made) assert.deepEqual(steps.map(by => shiftPixel(r, g, b, by)), results)
  // A grey keeps no hue to turn.
  assert.deepEqual(shiftPixel(100, 100, 100, { hue: 90, saturation: 100, lightness: 0, tint: plain }), [100, 100, 100])
})

const source = (name: string, role: string, more: Partial<PaintSource> = {}): PaintSource => ({ name, role, side: null, x: 0, y: 0, w: 10, h: 10, atlas: { x: 0, y: 0, w: 1, h: 1 }, ...more } as PaintSource)
const recolor = (more: Partial<Anime25DEditRecolor>): Anime25DEditRecolor => ({ layers: ['topwear'], hue: 30, saturation: 0, lightness: 0, ...more })
function mask(width: number, height: number, on: (x: number, y: number) => boolean) {
  const pixels = new Uint8ClampedArray(width * height * 4)
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) pixels[(y * width + x) * 4 + 3] = on(x, y) ? 128 : 127
  }
  return { width, height, pixels }
}

test('a mark takes the pixels whose middle on the canvas is under its mask, at the layer\'s own scale', () => {
  // Drawn at half its pixels: 8 across a layer 4 wide at x 10. The mask's second column is canvas x 12 to 13.
  const within = underMark({ width: 8, height: 4 }, { x: 10, y: 20, w: 4, h: 4 }, { layer: 'a', mask: mask(2, 2, x => x === 1), x: 11, y: 21 })
  const taken = [0, 1, 2, 3].map(v => [0, 1, 2, 3, 4, 5, 6, 7].filter(u => within(u, v)))
  assert.deepEqual(taken, [[], [4, 5], [4, 5], []])
})

test('a region\'s mask is stretched over the layer\'s cut, in from an alpha of 128', () => {
  const within = inRegion({ width: 6, height: 2 }, mask(3, 1, x => x === 1))
  assert.deepEqual([0, 1, 2, 3, 4, 5].filter(u => within(u, 0) && within(u, 1)), [2, 3])
})

test('a piece\'s regions in the arms\' layers turn with it; a mark not saved yet takes the place of the one there', () => {
  const region = (piece: string) => ({ piece, mask: { x: 0, y: 0, w: 0.1, h: 0.1 } })
  const arm = source('handwear-L', 'handwear', { side: 'L', pieceRegions: [region('topwear'), region('wristwear')] })
  const wave = source('wave', 'arm-variant', { side: 'L', pieceRegions: [region('topwear')] })
  const sources = [source('topwear', 'topwear'), arm, wave, source('hat', 'headwear', { pieceRegions: [region('topwear')] })]
  const what = (step: Partial<Anime25DEditRecolor>) => paintsOf(sources, [recolor(step)]).map(paint => [paint.source.name, paint.what])
  assert.deepEqual(what({}), [['topwear', 'all']])
  assert.deepEqual(what({ piece: 'topwear' }), [['topwear', 'all'], ['handwear-L', arm.pieceRegions![0]], ['wave', wave.pieceRegions![0]]])
  const mark = { layer: 'wave', mask: mask(1, 1, () => true), x: 0, y: 0 }
  assert.deepEqual(what({ piece: 'topwear', marks: [mark, { ...mark, layer: 'hat' }] }), [['topwear', 'all'], ['handwear-L', arm.pieceRegions![0]], ['wave', mark]])
  // Named in two entries, a layer takes the last, as it is drawn.
  assert.deepEqual(paintsOf(sources, [recolor({}), recolor({ hue: 90 })]).map(paint => paint.by.hue), [90])
})

test('a mark a region step would not take is refused', () => {
  const mark = { layer: 'wave', mask: mask(2, 2, () => true), x: 0, y: 0 }
  checkMarks([recolor({ marks: [mark] })])
  for (const wrong of [{ ...mark, x: Number.NaN }, { ...mark, y: 16385 }, { ...mark, mask: { ...mark.mask, width: 3 } }, { ...mark, mask: { width: 0, height: 0, pixels: new Uint8ClampedArray(0) } }])
    assert.throws(() => checkMarks([recolor({ marks: [wrong] })]), /Invalid edit mark/)
})
