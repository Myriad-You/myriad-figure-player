import type { Anime25DRenderableLayer } from '../render/renderer'
import type { DrawingParts, DrawnFrame } from './drawnFrame'
import assert from 'node:assert/strict'
import test from 'node:test'
import { drawFrame } from './drawnFrame'

/** What is drawn of a hair and a bow over it, and through which mask, with `said` of the frame: its surface, its colours, then both again over a modelled arm. */
function drawn(said: Partial<DrawnFrame>, kept: string | null = null): string[] {
  const calls: string[] = []
  let bound = ''
  // Every constant its own name; what is drawn, and through which mask, told of.
  const gl = new Proxy({ drawingBufferWidth: 4, drawingBufferHeight: 4 } as Record<string, unknown>, {
    get: (target, key: string) => key in target
      ? target[key]
      : /^[A-Z_0-9]+$/.test(key)
        ? key
        : (...args: unknown[]) => {
            if (key === 'bindVertexArray') bound = String(args[0])
            if (key === 'bindFramebuffer' && kept) calls.push(`to ${args[1]}`)
            if (key === 'drawElements') calls.push(bound)
            if (key === 'uniform2f' && args[0] === 'eyeMaskChannel') calls.push(args[1] || args[2] ? 'cut' : 'whole')
            return key.startsWith('create') ? {} : undefined
          },
  }) as unknown as WebGL2RenderingContext
  const layer = (name: string, role: string) => ({
    source: { name, role, side: null, atlas: { x: 0, y: 0, w: 1, h: 1 } },
    vao: name, indexCount: 6, layerTransform: new Float32Array(9), frameOpacity: 1, renderKind: 'ordinary', retainWhenHidden: false, cryDirection: 0,
  }) as unknown as Anime25DRenderableLayer
  const [hair, bow] = [layer('hair', 'front-hair'), layer('bow', 'headwear')]
  const parts = {
    gl,
    program: {},
    bindings: new Proxy({ eyeMask: { framebuffer: null, texture: null, width: 0, height: 0 } } as Record<string, unknown>, { get: (target, key: string) => (key in target ? target[key] : key === 'clipMasks' || key === 'atlasLevels' ? undefined : key) }),
    armVariants: { drawModelled: (_arms: unknown, _width: number, _height: number, redraw: (layers: unknown[]) => void) => { calls.push('arm'); redraw([hair, bow]) } },
    sticker: {},
    lighting: { surfaceFor: () => ({}), surfaceTarget: () => kept, captureSurface: () => calls.push('captured'), paint: () => {} },
    bustFade: () => null,
  } as unknown as DrawingParts
  const frame = {
    layers: [hair, bow],
    collarClip: null,
    renderFrame: { viewWidth: 9, viewHeight: 9, bodyPivotX: 4, bodyPivotY: 9, bodyRotationCosine: 1, bodyRotationSine: 0, bodyBendHeight: 0, time: 0, eyeCry: 0 },
    arms: [],
    sticker: null,
    ...said,
  } as unknown as DrawnFrame
  drawFrame(parts, {} as WebGLTexture, frame)
  return calls
}

test('a frame is drawn with its package\'s clips: its colours, its surface and what goes over a modelled arm', () => {
  const over = ['hair', 'cut', 'bow', 'whole']
  assert.deepEqual(drawn({ drawing: { version: 1, clips: [{ layers: ['bow'], outside: ['hair'] }] } }), ['hair', ...over, 'captured', 'hair', ...over, 'arm', ...over])
})

test('and in the order its switches have left it, over a modelled arm too', () => {
  const drawing = { version: 1 as const, switches: [{ layers: ['bow'], axis: 'headYaw' as const, past: 0.4, back: 0.3, under: 'hair' }] }
  const [at, moved] = [['hair', 'bow'], ['bow', 'hair']]
  assert.deepEqual(drawn({ drawing, switched: [0] }), [...at, 'captured', ...at, 'arm', ...at])
  assert.deepEqual(drawn({ drawing, switched: [1] }), [...moved, 'captured', ...moved, 'arm', ...moved])
})

test('the face is marked on the surface too, before a modelled arm goes onto it with an earring behind the face', () => {
  const layer = (name: string, role: string, behindFace = 0) => ({
    source: { name, role, side: null, atlas: { x: 0, y: 0, w: 1, h: 1 } },
    vao: name, indexCount: 6, layerTransform: new Float32Array(9), frameOpacity: 1, renderKind: 'ordinary', retainWhenHidden: false, cryDirection: 0, behindFace,
  }) as unknown as Anime25DRenderableLayer
  const marks = (behindFace: number, arms: unknown[]) => drawn({ layers: [layer('face', 'face'), layer('drop', 'earwear', behindFace)], arms: arms as DrawnFrame['arms'] }, 'surface').join().includes('to surface,face,to null,arm')
  assert.ok(marks(1, [{}]))
  assert.ok(!marks(0, [{}]) && !marks(1, []))
  // Kept without a stencil, the surface has no arm laid onto it, nor a mark: the face is marked and drawn on the canvas,
  // for the surface and for the colours, and no more.
  const faces = (kept: string | null) => {
    const calls = drawn({ layers: [layer('face', 'face'), layer('drop', 'earwear', 1)], arms: [{}] as unknown as DrawnFrame['arms'] }, kept)
    return calls.slice(0, calls.indexOf('arm')).filter(call => call === 'face').length
  }
  assert.deepEqual([faces(null), faces('surface')], [4, 5])
})
