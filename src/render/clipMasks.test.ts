import type { Anime25DDrawClip } from '../package/drawing'
import assert from 'node:assert/strict'
import test from 'node:test'
import { ClipMasks } from './clipMasks'

test('a mask starts as nowhere when its layers are kept inside others, and as everywhere when they are only kept off some', () => {
  const calls: string[] = []
  // Every constant its own name, every call told of with what it is given.
  const gl = new Proxy({ drawingBufferWidth: 4, drawingBufferHeight: 4 }, {
    get: (target, key: string) => key in target
      ? target[key as keyof typeof target]
      : /^[A-Z_0-9]+$/.test(key)
        ? key
        : (...args: unknown[]) => { calls.push(`${key} ${args.join(' ')}`); return key.startsWith('create') ? {} : undefined },
  }) as unknown as WebGL2RenderingContext
  const masks = new ClipMasks(gl)
  const painted = (clip: Omit<Anime25DDrawClip, 'layers'>) => {
    calls.length = 0
    masks.paint([{ layers: ['blush'], ...clip }], () => true, names => calls.push(`paint ${names.join(' ')}`))
    return calls.filter(call => /^(?:clear|paint)/.test(call))
  }
  assert.deepEqual(painted({ inside: ['face'] }), ['clearColor 0 0 0 0', 'clear COLOR_BUFFER_BIT', 'paint face', 'clearColor 0 0 0 0'])
  assert.deepEqual(painted({ inside: ['face'], outside: ['hair'] }), ['clearColor 0 0 0 0', 'clear COLOR_BUFFER_BIT', 'paint face', 'paint hair', 'clearColor 0 0 0 0'])
  assert.deepEqual(painted({ outside: ['hair'] }), ['clearColor 1 1 1 1', 'clear COLOR_BUFFER_BIT', 'paint hair', 'clearColor 0 0 0 0'])
})
