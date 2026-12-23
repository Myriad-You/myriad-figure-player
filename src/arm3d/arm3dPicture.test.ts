import type { PaintedImage } from '../arms/armFigure.test-support'
import type { AtlasSource } from '../render/webglRuntime'
import type { Arm3DSourceLayer } from './arm3dPrepare'
import assert from 'node:assert/strict'
import test from 'node:test'
import { armModel, installPaintPage } from '../arms/armFigure.test-support'
import { arm3DWholeHand, composeArm3DPicture, composeArm3DPictureSteps, splitArm3DLayer } from './arm3dPrepare'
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

test('a bare forearm takes no colour from where neither picture has any', () => {
  const { restore } = installPaintPage()
  try {
    const model = armModel('L', 'wave')
    const [width, height] = [100, 230]
    const { elbow, wrist } = model.raised
    const t = (1 + model.cuff) / 2
    const x = Math.round(elbow[0] + (wrist[0] - elbow[0]) * t)
    const y = Math.round(elbow[1] + (wrist[1] - elbow[1]) * t)
    // The gesture drew nothing there, and the portrait ends at the forearm's middle.
    const none = new Uint8ClampedArray(width * height * 4)
    const whole = none.slice()
    for (let i = 0; i < width * height; i += 1) {
      if (i % width >= x) whole.set([200, 150, 140, i % width === x + 1 ? 128 : 255], i * 4)
    }
    const { hand } = splitArm3DLayer({ pixels: none, width, height }, model, 1, { whole, arm: none, near: none })
    const at = (column: number) => [...hand.slice((y * width + column) * 4, (y * width + column) * 4 + 4)]
    assert.deepEqual(at(x + 2), [200, 150, 140, 255])
    assert.deepEqual(at(x + 1), [200, 150, 140, 128], 'half there, half taken')
    assert.deepEqual(at(x - 2), [0, 0, 0, 0])
  } finally {
    restore()
  }
})

test('a hand painted away in its arm\'s picture is whole all the same, in its skin', () => {
  const { restore } = installPaintPage()
  try {
    const model = armModel('L', 'wave')
    const [width, height] = [100, 230]
    const [x, y] = model.hand[0].map(Math.round)
    model.handOutline = [[[x - 20, y - 20], [x + 20, y - 20], [x + 20, y + 20], [x - 20, y + 20]]]
    model.skin = [240, 210, 200]
    const none = new Uint8ClampedArray(width * height * 4)
    const at = (from: Uint8ClampedArray) => [...from.slice((y * width + x) * 4, (y * width + x) * 4 + 4)]
    const { hand, arm } = splitArm3DLayer({ pixels: none, width, height }, model, 1, { whole: none, arm: none, near: none })
    assert.deepEqual(at(hand), [240, 210, 200, 255])
    assert.deepEqual(at(arm), [0, 0, 0, 0], 'no cloth of it')
    // Half drawn, it is that over its skin.
    const drawn = none.slice()
    for (let i = 0; i < drawn.length; i += 4) drawn.set([90, 80, 70, 128], i)
    assert.deepEqual(at(splitArm3DLayer({ pixels: drawn, width, height }, model, 1, { whole: none, arm: none, near: none }).hand), [165, 145, 135, 255])
    // Along its outline (as softened; the stand-in canvas does not blur) only what was drawn.
    const made = document.createElement.bind(document)
    document.createElement = ((name: string) => {
      const canvas = made(name) as HTMLCanvasElement
      const context = canvas.getContext('2d')!
      const read = context.getImageData
      context.getImageData = ((...box: [number, number, number, number]) => {
        const image = read.apply(context, box)
        if (context.filter === 'blur(4px)') image.data.fill(128)
        return image
      }) as typeof context.getImageData
      return canvas
    }) as typeof document.createElement
    assert.equal(at(splitArm3DLayer({ pixels: none, width, height }, model, 1, { whole: none, arm: none, near: none }).hand)[3], 0)
    assert.deepEqual(at(splitArm3DLayer({ pixels: drawn, width, height }, model, 1, { whole: none, arm: none, near: none }).hand), [90, 80, 70, 128])
  } finally {
    restore()
  }
})

test('a picture no layer reaches is empty, and read back on a step of its own', () => {
  const { restore } = installPaintPage()
  try {
    const steps = composeArm3DPictureSteps(atlas() as unknown as AtlasSource, [at(0, 0)], { x: 100, y: 100, w: 8, h: 8 })
    assert.equal(steps.next().done, false)
    const last = steps.next()
    assert.ok(last.done)
    assert.deepEqual(last.value.pixels, new Uint8ClampedArray(8 * 8 * 4))
  } finally {
    restore()
  }
})

test('a softened outline is read back as far as its blur reaches, and no further than its picture', () => {
  const { restore } = installPaintPage()
  try {
    // (The stand-in canvas does not blur, so what is asked of it is looked at: each canvas's blur, rings and read.)
    const made = document.createElement.bind(document)
    const reads: Array<{ blur: number; box: number[]; read: number[] }> = []
    document.createElement = ((name: string) => {
      const canvas = made(name) as HTMLCanvasElement
      const context = canvas.getContext('2d')!
      const box = [Infinity, Infinity, -Infinity, -Infinity]
      for (const kind of ['moveTo', 'lineTo'] as const) {
        const own = context[kind]
        context[kind] = (x, y) => {
          box.splice(0, 4, Math.min(box[0], x), Math.min(box[1], y), Math.max(box[2], x), Math.max(box[3], y))
          own.call(context, x, y)
        }
      }
      const read = context.getImageData
      context.getImageData = ((x: number, y: number, w: number, h: number) => {
        reads.push({ blur: Number(/blur\((.+)px\)/.exec(context.filter)?.[1] ?? 0), box, read: [x, y, x + w, y + h] })
        return read.call(context, x, y, w, h)
      }) as typeof context.getImageData
      return canvas
    }) as typeof document.createElement
    const [width, height] = [100, 230]
    const empty = () => new Uint8ClampedArray(width * height * 4)
    splitArm3DLayer({ pixels: empty(), width, height }, armModel('L', 'wave'), 1, { whole: empty(), arm: empty(), near: empty() })
    assert.deepEqual(reads.map(({ blur }) => blur), [0, 4, 2, 0])
    for (const { blur, box, read } of reads) {
      assert.ok(read[0] <= Math.max(0, box[0] - 3 * blur) && read[1] <= Math.max(0, box[1] - 3 * blur), `${read} of ${box}, blur ${blur}`)
      assert.ok(read[2] >= Math.min(width, box[2] + 3 * blur) && read[3] >= Math.min(height, box[3] + 3 * blur), `${read} of ${box}, blur ${blur}`)
      assert.ok(read[0] >= 0 && read[1] >= 0 && read[2] <= width && read[3] <= height)
    }
  } finally {
    restore()
  }
})

test('a hand painted away in its own whole picture is made good in its skin, where that picture lies', () => {
  const { restore } = installPaintPage()
  try {
    const model = armModel('L', 'wave')
    model.handOutline = [[[40, 50], [80, 50], [80, 90], [40, 90]]]
    model.skin = [240, 210, 200]
    // The picture's corner at (30, 40) of the gesture's layer, two pixels to a unit.
    const [width, height] = [120, 120]
    const whole = new Uint8ClampedArray(width * height * 4)
    for (let i = 0; i < whole.length; i += 4) whole.set([90, 80, 70, 255], i)
    const layer = { pixels: whole, width, height }
    assert.equal(arm3DWholeHand(layer, model, 2, [30, 40]), whole, 'whole, it is the picture itself')
    const cut = whole.slice()
    const put = (x: number, y: number, a: number) => cut.set([90, 80, 70, a], (y * width + x) * 4)
    put(60, 60, 0)
    put(62, 60, 128)
    put(10, 60, 0)
    const made = arm3DWholeHand({ ...layer, pixels: cut }, model, 2, [30, 40])
    const at = (x: number, y: number) => [...made.slice((y * width + x) * 4, (y * width + x) * 4 + 4)]
    assert.deepEqual(at(60, 60), [240, 210, 200, 255])
    assert.deepEqual(at(62, 60), [165, 145, 135, 255])
    assert.equal(at(10, 60)[3], 0, 'beside the hand')
    assert.equal(cut[(60 * width + 60) * 4 + 3], 0, 'the package\'s own pixels are left alone')
  } finally {
    restore()
  }
})
