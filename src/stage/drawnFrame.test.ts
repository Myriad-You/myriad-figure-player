import type { Anime25DRenderableLayer } from '../render/renderer'
import type { DrawingParts, DrawnFrame } from './drawnFrame'
import assert from 'node:assert/strict'
import test from 'node:test'
import { drawFrame } from './drawnFrame'

test('a frame is drawn with its package\'s clips: its colours, its surface and what goes over a modelled arm', () => {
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
    bindings: new Proxy({ eyeMask: { framebuffer: null, texture: null, width: 0, height: 0 } } as Record<string, unknown>, { get: (target, key: string) => (key in target ? target[key] : key === 'clipMasks' ? undefined : key) }),
    armVariants: { drawModelled: (_arms: unknown, _width: number, _height: number, redraw: (layers: unknown[]) => void) => { calls.push('arm'); redraw([hair, bow]) } },
    sticker: {},
    lighting: { surfaceFor: () => ({}), surfaceTarget: () => null, captureSurface: () => calls.push('captured'), paint: () => {} },
    bustFade: () => null,
  } as unknown as DrawingParts
  const frame = {
    layers: [hair, bow],
    drawing: { version: 1, clips: [{ layers: ['bow'], outside: ['hair'] }] },
    collarClip: null,
    renderFrame: { viewWidth: 9, viewHeight: 9, bodyPivotX: 4, bodyPivotY: 9, bodyRotationCosine: 1, bodyRotationSine: 0, bodyBendHeight: 0, time: 0, eyeCry: 0 },
    arms: [],
    sticker: null,
  } as unknown as DrawnFrame
  drawFrame(parts, {} as WebGLTexture, frame)
  const over = ['hair', 'cut', 'bow', 'whole']
  assert.deepEqual(calls, ['hair', ...over, 'captured', 'hair', ...over, 'arm', ...over])
})
