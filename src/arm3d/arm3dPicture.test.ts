import type { PaintedImage } from '../arms/armFigure.test-support'
import type { AtlasSource } from '../render/webglRuntime'
import type { Arm3DSourceLayer } from './arm3dPrepare'
import assert from 'node:assert/strict'
import test from 'node:test'
import { armModel, installPaintPage } from '../arms/armFigure.test-support'
import { runSteps } from '../bind/steps'
import { arm3DMendHandSteps, arm3DWholeHand, composeArm3DPicture, composeArm3DPictureSteps, splitArm3DLayer } from './arm3dPrepare'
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

test('what a hand\'s outline bit off it is given back, and what only lies beside it is not', () => {
  const [w, h, fw, fh] = [100, 100, 140, 120]
  // The gesture's layer at (20, 10) of the whole hand's picture, both in the layer's places here.
  const full = new Uint8ClampedArray(fw * fh * 4)
  const hand = new Uint8ClampedArray(w * h * 4)
  const paint = (x0: number, y0: number, x1: number, y1: number, c: number[]) => {
    for (let y = y0; y < y1; y += 1) { for (let x = x0; x < x1; x += 1) full.set([...c, 255], ((y + 10) * fw + x + 20) * 4)
}
  }
  const cut = (x0: number, y0: number, x1: number, y1: number, c: number[]) => {
    for (let y = y0; y < y1; y += 1) { for (let x = x0; x < x1; x += 1) hand.set(c, (y * w + x) * 4)
}
  }
  const [skin, shade, line, none] = [[240, 210, 200], [200, 150, 145], [110, 60, 55], [0, 0, 0, 0]]
  paint(-20, -10, 120, 110, [120, 90, 200])
  paint(20, 20, 80, 80, skin)
  cut(20, 20, 80, 80, [...skin, 255])
  // A knuckle, its line outside it, and a hole in the palm's shadow.
  paint(80, 28, 82, 40, line)
  cut(70, 30, 80, 38, none)
  paint(40, 50, 48, 58, shade)
  cut(40, 50, 48, 58, none)
  // (The soft edge of the cut, in another colour.)
  cut(69, 33, 70, 34, [90, 90, 90, 200])
  // (A crease of the cloth behind that ends at its line.)
  paint(82, 34, 90, 35, [100, 85, 85])
  // White cloth between the fingers, a neck running off the picture, a cheek the hand touches, and below the wrist.
  paint(55, 50, 60, 55, [252, 252, 252])
  cut(55, 50, 60, 55, none)
  paint(-20, 20, 20, 60, skin)
  paint(80, 45, 90, 55, skin)
  cut(45, 73, 50, 78, none)
  const before = hand.slice()
  runSteps(arm3DMendHandSteps({ pixels: hand, width: w, height: h }, { pixels: full, width: fw, height: fh }, [20 / fw, 10 / fh, w / fw, h / fh], { skin: [240, 210, 200], shade: [200, 150, 145] }, [50, 75], [50, 35]))
  const at = (x: number, y: number) => [...hand.slice((y * w + x) * 4, (y * w + x) * 4 + 4)]
  assert.deepEqual(at(75, 33), [...skin, 255])
  assert.deepEqual(at(81, 33), [...line, 255], 'its line with it')
  assert.deepEqual(at(69, 33), [...skin, 255], 'and the soft edge there was')
  assert.deepEqual(at(43, 53), [...shade, 255])
  let changed = 0
  for (let i = 0; i < hand.length; i += 4) changed += [0, 1, 2, 3].some((c) => hand[i + c] !== before[i + c]) ? 1 : 0
  assert.equal(changed, 10 * 8 + 2 * 12 + 1 + 8 * 8, 'nothing else')
})

test('a knuckle given back at the edge of its drawing has the light and the line along it, soft edge and all', () => {
  const [w, h] = [100, 100]
  const [skin, light, line, none] = [[240, 210, 200, 255], [255, 254, 255, 255], [110, 60, 55, 255], [0, 0, 0, 0]]
  const full = new Uint8ClampedArray(w * h * 4)
  const paint = (on: Uint8ClampedArray, [x0, y0, x1, y1]: number[], c: number[]) => {
    for (let y = y0; y < y1; y += 1) { for (let x = x0; x < x1; x += 1) on.set(c, (y * w + x) * 4) }
  }
  paint(full, [20, 20, 80, 80], skin)
  const hand = full.slice()
  paint(hand, [70, 30, 80, 44], none)
  paint(full, [80, 28, 82, 38], light)
  paint(full, [82, 28, 83, 38], line)
  paint(full, [83, 28, 84, 38], [...line.slice(0, 3), 172])
  paint(full, [84, 28, 85, 38], [...line.slice(0, 3), 52])
  paint(full, [85, 28, 86, 38], [0, 0, 0, 1])
  // White cloth, which runs on a little further; and on her other side a lock of blue hair, and gauze past it.
  paint(full, [80, 38, 87, 60], light)
  paint(hand, [20, 30, 30, 44], none)
  paint(full, [17, 28, 20, 38], [150, 170, 240, 255])
  paint(full, [10, 38, 20, 46], [255, 254, 255, 200])
  const size = { width: w, height: h }
  runSteps(arm3DMendHandSteps({ pixels: hand, ...size }, { pixels: full, ...size }, [0, 0, 1, 1], { skin: [240, 210, 200], shade: [200, 150, 145] }, [50, 75], [50, 35]))
  const at = (x: number, y: number) => [...hand.slice((y * w + x) * 4, (y * w + x) * 4 + 4)]
  assert.deepEqual([75, 80, 81, 82, 83, 84, 85].map((x) => at(x, 33)), [skin, light, light, line, [...line.slice(0, 3), 172], [...line.slice(0, 3), 52], none])
  assert.deepEqual([80, 82, 85].map((x) => at(x, 42)), [none, none, none], 'the cloth is not the hand\'s')
  assert.deepEqual([[25, 33], [19, 33], [18, 33], [19, 41]].map(([x, y]) => at(x, y)), [skin, none, none, none], 'nor the hair and the gauze')
})

test('how small, how near its colour and how far shut in by the hand a patch must be to be the hand\'s', () => {
  const [w, h] = [100, 100]
  const [skin, behind] = [[240, 210, 200, 255], [120, 90, 200, 255]]
  const full = new Uint8ClampedArray(w * h * 4)
  const hand = new Uint8ClampedArray(w * h * 4)
  const paint = (on: Uint8ClampedArray, [x, y, across, down]: number[], c: number[]) => {
    for (let v = y; v < y + down; v += 1) { for (let u = x; u < x + across; u += 1) on.set(c, (v * w + u) * 4) }
  }
  paint(full, [0, 0, w, h], behind)
  for (const on of [full, hand]) paint(on, [15, 5, 85, 90], skin)
  // [x, y, w, h], its colour, and whether it is given back. The hand is 40 long: a tenth of its square is 160.
  const patches: Array<[number[], number[], boolean]> = [
    [[20, 10, 12, 13], skin, true],
    [[40, 10, 13, 13], skin, false],
    [[20, 30, 2, 1], skin, true],
    [[30, 30, 1, 1], skin, false],
    // To the picture's edge.
    [[94, 10, 6, 6], skin, false],
    // A yellow, a cold white, and what the picture itself has see-through.
    [[20, 40, 6, 6], [240, 230, 160, 255], false],
    [[30, 40, 6, 6], [225, 205, 222, 255], false],
    [[40, 40, 6, 6], [240, 210, 200, 240], false],
    // Ten square, three deep in the hand (18 of the 44 about it are the hand's) and two deep (16).
    [[8, 50, 10, 10], skin, true],
    [[7, 70, 10, 10], skin, false],
  ]
  for (const [at, colour] of patches) {
    paint(full, at, colour)
    paint(hand, at, [0, 0, 0, 0])
  }
  const cut = hand.slice()
  const mend = (map: [number, number, number, number]) => runSteps(arm3DMendHandSteps({ pixels: hand, width: w, height: h }, { pixels: full, width: w, height: h }, map, { skin: [240, 210, 200], shade: [200, 150, 145] }, [50, 95], [50, 55]))
  mend([-Infinity, 0, Infinity, 1])
  mend([0, -Infinity, 1, Infinity])
  assert.deepEqual(hand, cut, 'a picture that lies nowhere gives nothing')
  mend([0, 0, 1, 1])
  assert.deepEqual(patches.map(([[x, y]]) => hand[(y * w + x) * 4 + 3] === 255), patches.map(([, , given]) => given))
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
