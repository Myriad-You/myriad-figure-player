import type { PaintedImage } from '../arms/armFigure.test-support'
import type { AtlasSource } from '../render/webglRuntime'
import type { Arm3DSourceLayer } from './arm3dPrepare'
import assert from 'node:assert/strict'
import test from 'node:test'
import { armModel, installPaintPage } from '../arms/armFigure.test-support'
import { composeArm3DPicture, splitArm3DLayer } from './arm3dPrepare'
import { splitArm3DLayerReference } from './arm3dPrepare.test-support'

/** An atlas of 64 × 64 no two texels of which are alike, see-through in places. */
function atlas(): PaintedImage {
  const pixels = new Uint8ClampedArray(64 * 64 * 4)
  for (let i = 0; i < 64 * 64; i += 1) pixels.set([i % 251, (i * 7) % 253, (i * 13) % 255, i % 5 === 0 ? 0 : 55 + (i * 3) % 200], i * 4)
  return { width: 64, height: 64, naturalWidth: 64, naturalHeight: 64, pixels }
}

const at = (x: number, y: number, w = 20, h = 20): Arm3DSourceLayer => ({ x, y, w, h, atlas: { x: 0, y: 0, w: 1, h: 1 } })

test('a picture is the same without the layers that do not reach it, which are not drawn', () => {
  const { restore } = installPaintPage()
  try {
    const image = atlas()
    let drawn = 0
    const counted = new Proxy(image, {
      get: (target, key) => {
        if (key === 'pixels') drawn += 1
        return target[key as keyof PaintedImage]
      },
    }) as unknown as AtlasSource
    const rect = { x: 100, y: 100, w: 40, h: 30 }
    const reaching = [at(90, 95), at(125.5, 110.25), at(139.5, 129.5)]
    const away = [at(10, 100), at(200, 100), at(110, 20), at(110, 300)]
    const want = composeArm3DPicture(counted, reaching, rect)
    const each = drawn
    drawn = 0
    const got = composeArm3DPicture(counted, [away[0], reaching[0], away[1], reaching[1], away[2], reaching[2], away[3]], rect)
    assert.deepEqual(got, want)
    assert.equal(drawn, each, 'only what reaches the picture is drawn')
    assert.ok(got.pixels.some((v) => v > 0))
  } finally {
    restore()
  }
})

test('a layer near enough for its blur to reach the picture is drawn', () => {
  const { restore } = installPaintPage()
  try {
    let drawn = 0
    const counted = new Proxy(atlas(), {
      get: (target, key) => {
        if (key === 'pixels') drawn += 1
        return target[key as keyof PaintedImage]
      },
    }) as unknown as AtlasSource
    const rect = { x: 100, y: 100, w: 40, h: 30 }
    // Ends 10 short of the picture; the same picture at half the size, a blur of its pixels reaches twice as far.
    const layers = [at(70, 100)]
    const reads = (blur: number, size?: { width: number; height: number }) => {
      drawn = 0
      composeArm3DPicture(counted, layers, rect, size, blur)
      return drawn
    }
    assert.equal(reads(0), 0)
    assert.ok(reads(3) > 0)
    assert.equal(reads(1.2), 0)
    assert.ok(reads(1.2, { width: 20, height: 15 }) > 0)
  } finally {
    restore()
  }
})

test('splitArm3DLayer gives the bytes it gave before, for a bust\'s arm and a standing figure\'s', () => {
  const { restore } = installPaintPage()
  try {
    for (const [side, gesture] of [['L', 'wave'], ['L', 'point'], ['R', 'wave'], ['R', 'chin']] as const) {
      for (const scale of [0.5, 1, 1.3]) {
        for (const bare of [true, false]) {
          const model = armModel(side, gesture)
          if (!bare) delete model.bare
          const width = Math.round(100 * scale)
          const height = Math.round(230 * scale)
          const picture = (seed: number, holes: number) => {
            const pixels = new Uint8ClampedArray(width * height * 4)
            for (let i = 0; i < width * height; i += 1) {
              const n = Math.imul(i + 1, seed) >>> 0
              pixels.set([n % 256, (n >>> 8) % 256, (n >>> 16) % 256, (n >>> 5) % 10 < holes ? 0 : (n >>> 12) % 256], i * 4)
            }
            return pixels
          }
          const layer = { pixels: picture(2654435761, 6), width, height }
          const portrait = { whole: picture(2246822519, 2), arm: picture(3266489917, 5), near: picture(668265263, 4) }
          for (const only of [false, true]) {
            assert.deepEqual(splitArm3DLayer(layer, model, scale, portrait, only), splitArm3DLayerReference(layer, model, scale, portrait, only), `${side} ${gesture} at ${scale}${only ? ', the portrait only' : ''}`)
          }
        }
      }
    }
  } finally {
    restore()
  }
})
