import type { Anime25DRenderableLayer } from '../render/renderer'
import type { TouchPaintLayer } from './touchVisibility'
import assert from 'node:assert/strict'
import test from 'node:test'
import { writeIdentityLayerTransform } from '../stage/layerTransform'
import { drawnTouchLayers, hitTestVisibleTouch, touchRegionForRole } from './touchVisibility'

const frame = { viewWidth: 100, viewHeight: 100, bodyPivotX: 50, bodyPivotY: 100,
  bodyRotationCosine: 1, bodyRotationSine: 0, time: 0, eyeCry: 0 }
const atlas = { alpha: new Uint8Array([255]), width: 1, height: 1 }
function layer(role: string): TouchPaintLayer {
  const transform = new Float32Array(9)
  writeIdentityLayerTransform(transform)
  return {
    paint: { source: { name: role, role, depth: 1, group: 'head', phys: null,
      fade: null, side: null, x: 0, y: 0, w: 100, h: 100,
      atlas: { x: 0, y: 0, w: 1, h: 1 }, strands: [] },
    renderKind: 'ordinary', frameOpacity: 1, retainWhenHidden: false, cryDirection: 0 },
    mesh: { positions: new Float32Array([0, 0, 100, 0, 0, 100, 100, 100]),
      atlasUvs: new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]),
      indices: new Uint16Array([0, 1, 2, 1, 3, 2]), layerTransform: transform },
  }
}

test('paint order preserves accessories; opaque unknown art blocks anatomy behind it', () => {
  const face = layer('face')
  const accessory = layer('neckwear')
  assert.equal(hitTestVisibleTouch(50, 50, [face, accessory], atlas, frame)?.region, 'accessory')
  const unknown = layer('necklace-shadow')
  assert.equal(hitTestVisibleTouch(50, 50, [face, unknown], atlas, frame)?.region, null)
  assert.equal(touchRegionForRole('front-hair-shadow'), null)
})

test('hidden and transparent drawings do not intercept contact', () => {
  const face = layer('face')
  const hair = layer('front-hair')
  hair.paint.frameOpacity = 0
  hair.paint.retainWhenHidden = true
  assert.equal(hitTestVisibleTouch(50, 50, [face, hair], atlas, frame)?.region, 'face')
  assert.equal(hitTestVisibleTouch(50, 50, [face], { ...atlas, alpha: new Uint8Array([0]) }, frame), null)
})

test('iris picking is bounded by its own eye stencil even during expression fades', () => {
  const body = layer('topwear')
  const white = layer('eyewhite')
  white.paint.renderKind = 'eyewhite'
  white.paint.source.side = 'L'
  white.paint.frameOpacity = 0
  white.paint.retainWhenHidden = true
  const iris = layer('iris')
  iris.paint.renderKind = 'iris'
  iris.paint.source.side = 'R'
  assert.equal(hitTestVisibleTouch(50, 50, [body, white, iris], atlas, frame)?.region, 'body')
  iris.paint.source.side = 'L'
  assert.equal(hitTestVisibleTouch(50, 50, [body, white, iris], atlas, frame)?.region, 'face')
  white.mesh!.layerTransform[6] = 200
  assert.equal(hitTestVisibleTouch(50, 50, [body, white, iris], atlas, frame)?.region, 'body')
})

test('neck surface fade does not hide a necklace underneath its transparent tail', () => {
  const accessory = layer('neckwear')
  const neck = layer('neck')
  neck.paint.renderKind = 'neck'
  neck.paint.neckSurfaceFade = { start: 0.4, end: 0.6 }
  assert.equal(hitTestVisibleTouch(50, 20, [accessory, neck], atlas, frame)?.region, 'body')
  assert.equal(hitTestVisibleTouch(50, 80, [accessory, neck], atlas, frame)?.region, 'accessory')
  neck.paint.neckSurfaceFade.contour = { left: 0, right: 1, bands: new Float32Array([0.1, 0.2, 0.8, 0.9]) }
  assert.equal(hitTestVisibleTouch(0, 50, [accessory, neck], atlas, frame)?.region, 'accessory')
  assert.equal(hitTestVisibleTouch(100, 50, [accessory, neck], atlas, frame)?.region, 'body')
})

test('replacement neck mesh, not its source rectangle, defines the high-collar hit', () => {
  const collar = layer('collar-front')
  const neck = layer('neck')
  neck.mesh!.positions = new Float32Array([40, 0, 60, 0, 40, 30, 60, 30])
  assert.equal(hitTestVisibleTouch(50, 15, [collar, neck], atlas, frame)?.layerIndex, 1)
  assert.equal(hitTestVisibleTouch(50, 70, [collar, neck], atlas, frame)?.layerIndex, 0)
})

test('animated tears are not a touchable floating extension of the face', () => {
  const tear = layer('iris')
  tear.paint.cryDirection = 1
  assert.equal(hitTestVisibleTouch(50, 50, [tear], atlas, frame), null)
})

test('replayed scalp hair is touchable only inside the face stencil and the upper band', () => {
  const hair = layer('back-hair'); const face = layer('face'); const accessory = layer('headwear')
  face.paint.crownOccluders = [{ layer: hair.paint as Anime25DRenderableLayer, start: 0.3, end: 0.5 }]
  const layers = [hair, face]
  assert.equal(hitTestVisibleTouch(50, 20, layers, atlas, frame)?.region, 'hair')
  assert.equal(hitTestVisibleTouch(50, 40, layers, atlas, frame)?.region, 'hair')
  assert.equal(hitTestVisibleTouch(50, 60, layers, atlas, frame)?.region, 'face')
  assert.equal(hitTestVisibleTouch(50, 20, [...layers, accessory], atlas, frame)?.region, 'accessory')
  hair.paint.frameOpacity = 0
  assert.equal(hitTestVisibleTouch(50, 20, layers, atlas, frame)?.region, 'face')
  hair.paint.frameOpacity = 1
  // One atlas pixel per drawing: low-alpha face does not write the cap mask.
  face.paint.source.atlas = { x: 0.5, y: 0, w: 0.5, h: 1 }
  face.mesh!.atlasUvs = new Float32Array([0.5, 0, 1, 0, 0.5, 1, 1, 1])
  hair.paint.source.atlas = { x: 0, y: 0, w: 0.5, h: 1 }
  hair.mesh!.atlasUvs = new Float32Array([0, 0, 0.5, 0, 0, 1, 0.5, 1])
  assert.equal(hitTestVisibleTouch(50, 20, layers, { alpha: new Uint8Array([255, 50]), width: 2, height: 1 }, frame)?.region, 'face')
})

test('a layer drawn from a picture of its own is touched where that picture covers, not the atlas', () => {
  const face = layer('face')
  const clip = { ...layer('headwear'), alpha: { alpha: new Uint8Array([255, 0]), width: 2, height: 1 } }
  // Its left half is drawn, its right half clear: the face shows through there.
  assert.equal(hitTestVisibleTouch(25, 50, [face, clip], atlas, frame)?.layerIndex, 1)
  assert.equal(hitTestVisibleTouch(75, 50, [face, clip], atlas, frame)?.layerIndex, 0)
  // The atlas clear under it does not hide it.
  assert.equal(hitTestVisibleTouch(25, 50, [clip], { ...atlas, alpha: new Uint8Array([0]) }, frame)?.layerIndex, 0)
})

test('a touch lands on what is drawn uppermost once the switches have moved, and not where a layer is cut away', () => {
  const layers = [layer('front-hair'), layer('headwear')]
  const drawing = { version: 1 as const, switches: [{ layers: ['headwear'], axis: 'headYaw' as const, past: 0.4, back: 0.3, under: 'front-hair' }] }
  const hit = (stack: readonly TouchPaintLayer[]) => hitTestVisibleTouch(25, 25, stack, atlas, frame)?.region
  assert.equal(hit(drawnTouchLayers(layers, drawing, [0])), 'accessory')
  assert.equal(hit(drawnTouchLayers(layers, drawing, [1])), 'hair')
  // The mask covers the left half alone.
  const mask = { ...layer('face'), alpha: { alpha: new Uint8Array([255, 0]), width: 2, height: 1 } }
  const cut = (clip: object) => drawnTouchLayers([mask, layers[1]!], { version: 1, clips: [{ layers: ['headwear'], ...clip }] }, undefined)
  const at = (x: number, stack: readonly TouchPaintLayer[]) => hitTestVisibleTouch(x, 50, stack, atlas, frame)?.region
  const inside = cut({ inside: ['face'] })
  const outside = cut({ outside: ['face'] })
  assert.deepEqual([at(25, inside), at(75, inside), at(25, outside), at(75, outside)], ['accessory', undefined, 'face', 'accessory'])
  // One an editor hides cuts nothing, as in the drawing.
  mask.paint.editLook = { hidden: true } as TouchPaintLayer['paint']['editLook']
  assert.deepEqual([25, 75].map(x => [at(x, inside.slice(1)), at(x, outside.slice(1))]), [[undefined, 'accessory'], [undefined, 'accessory']])
  mask.paint.editLook = undefined
  // Asked for alone, a layer is still cut to one that was not asked for.
  assert.equal(at(25, inside.slice(1)), 'accessory')
  assert.equal(at(75, inside.slice(1)), undefined)
})

test('scalp hair drawn again over the face is touched there only where its clip leaves it', () => {
  const hair = layer('back-hair')
  const face = layer('face')
  face.paint.crownOccluders = [{ layer: hair.paint as Anime25DRenderableLayer, start: 0.3, end: 0.5 }]
  // The hat covers the left half alone.
  const hat = { ...layer('headwear'), alpha: { alpha: new Uint8Array([255, 0]), width: 2, height: 1 } }
  const at = (x: number, outside: string[]) => {
    const drawn = drawnTouchLayers([hat, hair, face], { version: 1, clips: [{ layers: ['back-hair'], outside }] }, undefined)
    return hitTestVisibleTouch(x, 20, drawn, atlas, frame)?.region
  }
  assert.deepEqual([at(25, ['headwear']), at(75, ['headwear'])], ['face', 'hair'])
})
