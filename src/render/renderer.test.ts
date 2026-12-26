import type { CollarClipMesh } from '../clothes/collarRuntime'
import type { Anime25DDrawClip } from '../package/drawing'
import type { Anime25DPlaybackLayer } from '../package/types'
import type {
  Anime25DRenderableLayer,
  Anime25DRendererBindings,
} from './renderer'
import assert from 'node:assert/strict'
import test from 'node:test'
import { createAnime25DFrameWork } from '../player/performanceTelemetry'
import { fakeGl as countingGl } from '../stage/stage.test-support'
import { anime25DLayerUsesOwnGeometry, drawAnime25DFrame, markAnime25DFace, redrawAnime25DLayers } from './renderer'

test('renderer preserves collar stencil and eye mask order while skipping hidden art', () => {
  const calls: string[] = []
  let boundVao = 'none'
  const gl = fakeGl(
    calls,
    (vao) => {
      boundVao = vao
    },
    () => boundVao,
  )
  const bindings = fakeBindings()
  const layers = [
    renderLayer('neck', 'neck', 1, 12),
    renderLayer('eyewhite_L', 'eye-open', 0, 9),
    renderLayer('irides_L', 'iris', 0.8, 9),
    renderLayer('face', 'face', 1, 18),
    renderLayer('hidden_accent', 'accent', 0, 6),
  ]
  layers[0].vao = null
  const collarClip = {
    vao: 'clip',
    indexCount: 6,
  } as unknown as CollarClipMesh
  const work = createAnime25DFrameWork()

  drawAnime25DFrame(
    gl,
    'program' as unknown as WebGLProgram,
    bindings,
    layers,
    'atlas' as unknown as WebGLTexture,
    collarClip,
    {
      viewWidth: 900,
      viewHeight: 1200,
      bodyPivotX: 450,
      bodyPivotY: 780,
      bodyRotationCosine: 0.98,
      bodyRotationSine: 0.2,
      time: 2.5,
      eyeCry: 0.7,
    },
    work,
  )

  assert.deepEqual(
    calls.filter((call) => call.startsWith('draw:')),
    [
      'draw:eyewhite_L:9',
      'draw:clip:6',
      'draw:clip:6',
      'draw:eyewhite_L:9',
      'draw:irides_L:9',
      'draw:face:18',
    ],
  )
  assert.deepEqual(
    calls.filter((call) => call.startsWith('stencilFunc:')),
    ['stencilFunc:20', 'stencilFunc:21'],
    'only the collar still uses the stencil',
  )
  assert.deepEqual(
    calls.filter(
      (call) =>
        call.startsWith('bindFramebuffer:') ||
        call.startsWith('uniform2f:eyeMaskChannel') ||
        call === 'draw:eyewhite_L:9' ||
        call === 'draw:irides_L:9',
    ),
    [
      'bindFramebuffer:mask',
      'bindFramebuffer:none',
      'bindFramebuffer:mask',
      'draw:eyewhite_L:9',
      'bindFramebuffer:none',
      'draw:eyewhite_L:9',
      'uniform2f:eyeMaskChannel:1:0',
      'draw:irides_L:9',
      'uniform2f:eyeMaskChannel:0:0',
    ],
    'whites fill the mask first; the iris reads its own eye, then resets',
  )
  assert.equal(calls.at(-1), 'bindVao:none')
  assert.equal(calls.includes('bindVao:neck'), false)
  assert.equal(work.drawnLayers, 4)
  assert.equal(work.drawCalls, 6)
})

test('collar clip is the sole geometry source for a replaced neck', () => {
  assert.equal(anime25DLayerUsesOwnGeometry('neck', true), false)
  assert.equal(anime25DLayerUsesOwnGeometry('neck', false), true)
  assert.equal(anime25DLayerUsesOwnGeometry('ordinary', true), true)
})

test('eye masks isolate both eyes and collars across paint orders and frames', () => {
  // Overlapping eye pixels must keep coverage in both channels.
  for (const collarIndex of [0, 2, 6]) {
    let bound = ''
    const gl = fakeGl(
      [],
      (vao) => {
        bound = vao
      },
      () => bound,
    )
    const stencil = new Uint8Array(5)
    const mask = Array.from({ length: 5 }, () => [0, 0])
    let framebuffer = 'none'
    let maskChannels = [true, true]
    let irisChannel = [0, 0]
    const painted = new Map<string, number[]>()
    const coverage: Record<string, number[]> = {
      eyewhite_L: [0],
      eyewhite_fragment_L: [1],
      eyewhite_R: [1, 2],
      hidden_white_L: [3],
      clip: [3, 4],
      irides_L: [0, 1, 2, 3, 4],
      irides_R: [0, 1, 2, 3, 4],
      accessory: [0, 1, 2, 3, 4],
      face: [0, 4],
      backHair: [0, 1, 2, 3, 4],
    }
    let writeMask = 255
    let readMask = 255
    let reference = 0
    let func = gl.ALWAYS
    let operation = gl.KEEP
    let enabled = false
    let color = true
    let opacity = 1
    Object.assign(gl, {
      clear: (bits: number) => {
        if (framebuffer === 'mask' && bits & gl.COLOR_BUFFER_BIT) {
          for (const pixel of mask) pixel.fill(0)
        }
        if (bits & gl.STENCIL_BUFFER_BIT) {
          for (let i = 0; i < stencil.length; i += 1) stencil[i] &= ~writeMask
        }
      },
      bindFramebuffer: (_target: number, next: unknown) => {
        framebuffer = next == null ? 'none' : String(next)
      },
      stencilMask: (mask: number) => {
        writeMask = mask
      },
      stencilFunc: (next: number, ref: number, mask: number) => {
        func = next
        reference = ref
        readMask = mask
      },
      stencilOp: (_fail: number, _depthFail: number, pass: number) => {
        operation = pass
      },
      enable: (cap: number) => {
        if (cap === gl.STENCIL_TEST) enabled = true
      },
      disable: (cap: number) => {
        if (cap === gl.STENCIL_TEST) enabled = false
      },
      colorMask: (red: boolean, green: boolean) => {
        color = red
        maskChannels = [red, green]
      },
      uniform1f: (location: WebGLUniformLocation, value: number) => {
        if (String(location) === 'opacity') opacity = value
      },
      uniform2f: (location: WebGLUniformLocation, x: number, y: number) => {
        if (String(location) === 'eyeMaskChannel') irisChannel = [x, y]
      },
      drawElements: () => {
        if (framebuffer === 'mask') {
          for (const pixel of coverage[bound] ?? []) {
            if (maskChannels[0]) mask[pixel][0] = 1
            if (maskChannels[1]) mask[pixel][1] = 1
          }
          return
        }
        const visible: number[] = []
        for (const pixel of coverage[bound] ?? []) {
          const pass =
            !enabled ||
            func === gl.ALWAYS ||
            (stencil[pixel] & readMask) === (reference & readMask)
          if (!pass) continue
          if (enabled && operation === gl.REPLACE) {
            stencil[pixel] =
              (stencil[pixel] & ~writeMask) | (reference & writeMask)
          }
          const eye =
            irisChannel[0] || irisChannel[1]
              ? mask[pixel][0] * irisChannel[0] + mask[pixel][1] * irisChannel[1]
              : 1
          if (color && opacity > 0 && eye > 0) visible.push(pixel)
        }
        if (color && opacity > 0) painted.set(bound, visible)
      },
    })
    let layers = [
      renderLayer('irides_L', 'iris', 1, 6),
      renderLayer('eyewhite_R', 'eyewhite', 0, 6),
      renderLayer('irides_R', 'iris', 1, 6),
      renderLayer('eyewhite_L', 'eyewhite', 0, 6),
      renderLayer('eyewhite_fragment_L', 'eyewhite', 0, 6),
      renderLayer('accessory', 'ordinary', 1, 6),
    ]
    const hiddenVariant = renderLayer('hidden_white_L', 'ordinary', 0, 6)
    hiddenVariant.renderKind = 'eyewhite'
    layers.push(hiddenVariant)
    layers = layers.toSpliced(collarIndex, 0, renderLayer('neck', 'neck', 1, 6))
    const hair = renderLayer('backHair', 'ordinary', 1, 6)
    const face = renderLayer('face', 'face', 1, 6)
    face.crownOccluders = [{ layer: hair, start: 0.3, end: 0.5 }]
    layers.unshift(hair, face)
    const frame = {
      viewWidth: 5,
      viewHeight: 1,
      bodyPivotX: 0,
      bodyPivotY: 0,
      bodyRotationCosine: 1,
      bodyRotationSine: 0,
      time: 0,
      eyeCry: 0,
    }
    const draw = (current: Anime25DRenderableLayer[]) =>
      drawAnime25DFrame(
        gl,
        {} as WebGLProgram,
        fakeBindings(),
        current,
        {} as WebGLTexture,
        { vao: 'clip', indexCount: 6 } as unknown as CollarClipMesh,
        frame,
      )
    draw(layers)
    assert.deepEqual(painted.get('irides_L'), [0, 1])
    assert.deepEqual(painted.get('irides_R'), [1, 2])
    assert.deepEqual(painted.get('clip'), [3, 4])
    assert.deepEqual(painted.get('accessory'), [0, 1, 2, 3, 4])
    assert.deepEqual(painted.get('backHair'), [0, 4], 'replay uses only the face stencil')
    assert.deepEqual(mask[1], [1, 1], 'overlapping eyes keep both channels')
    draw(layers.filter((layer) => layer.renderKind !== 'eyewhite'))
    assert.deepEqual(painted.get('irides_L'), [])
    assert.deepEqual(painted.get('irides_R'), [])
    assert.deepEqual(painted.get('clip'), [3, 4])
    assert.deepEqual(painted.get('backHair'), [0, 4])
  }
})

test('crown replay resets its shader band before later art and frames and skips hidden hair', () => {
  const calls: string[] = []; let bound = 'none'
  const gl = fakeGl(calls, vao => { bound = vao }, () => bound)
  const hair = renderLayer('backHair', 'ordinary', 1, 6)
  const face = renderLayer('face', 'face', 1, 6)
  const accessory = renderLayer('headwear', 'ordinary', 1, 6)
  face.crownOccluders = [{ layer: hair, start: 0.3, end: 0.5 }]
  const frame = { viewWidth: 100, viewHeight: 100, bodyPivotX: 50, bodyPivotY: 100,
    bodyRotationCosine: 1, bodyRotationSine: 0, time: 0, eyeCry: 0 }
  const draw = () => {
    calls.length = 0
    const work = createAnime25DFrameWork()
    drawAnime25DFrame(gl, {} as WebGLProgram, fakeBindings(), [hair, face, accessory], {} as WebGLTexture, null, frame, work)
    return work
  }
  assert.equal(draw().drawCalls, 5)
  assert.deepEqual(calls.filter(call => call.startsWith('draw:')), [
    'draw:backHair:6', 'draw:face:6', 'draw:face:6', 'draw:backHair:6', 'draw:headwear:6',
  ])
  assert.deepEqual(calls.filter(call => call.startsWith('uniform2f:crownBand')), [
    'uniform2f:crownBand:0:0', 'uniform2f:crownBand:0:0', 'uniform2f:crownBand:0:0',
    'uniform2f:crownBand:0.3:0.5', 'uniform2f:crownBand:0:0',
  ])
  hair.frameOpacity = 0
  draw()
  assert.equal(calls.includes('draw:backHair:6'), false)
  face.frameOpacity = 0
  assert.equal(draw().drawCalls, 1)
  assert.deepEqual(calls.filter(call => call.startsWith('uniform2f:crownBand')), ['uniform2f:crownBand:0:0'])
})

test('open-neck fading is draw-local and is reset before accessories and collar stencils', () => {
  const calls: string[] = []
  let boundVao = 'none'
  const gl = fakeGl(
    calls,
    (vao) => {
      boundVao = vao
    },
    () => boundVao,
  )
  const openNeck = renderLayer('open-neck', 'neck', 1, 12)
  openNeck.neckSurfaceFade = {
    start: 0.8,
    end: 0.95,
    contour: { left: 0.1, right: 0.9, bands: new Float32Array(32).fill(0.85) },
  }
  const frame = {
    viewWidth: 900,
    viewHeight: 1200,
    bodyPivotX: 450,
    bodyPivotY: 780,
    bodyRotationCosine: 1,
    bodyRotationSine: 0,
    time: 0,
    eyeCry: 0,
  }
  drawAnime25DFrame(
    gl,
    {} as WebGLProgram,
    fakeBindings(),
    [
      renderLayer('topwear', 'ordinary', 1, 18),
      openNeck,
      renderLayer('neckwear', 'ordinary', 1, 6),
    ],
    {} as WebGLTexture,
    null,
    frame,
  )
  drawAnime25DFrame(
    gl,
    {} as WebGLProgram,
    fakeBindings(),
    [renderLayer('collared-neck', 'neck', 1, 12)],
    {} as WebGLTexture,
    { vao: 'clip', indexCount: 6 } as unknown as CollarClipMesh,
    frame,
  )
  assert.deepEqual(
    calls.filter(
      (call) =>
        call.startsWith('uniform2f:neckSurfaceBounds') ||
        call.startsWith('uniform2fv:neckSurfaceContour'),
    ),
    [
      'uniform2f:neckSurfaceBounds:0:0',
      'uniform2f:neckSurfaceBounds:0.1:0.9',
      'uniform2fv:neckSurfaceContour:32',
      'uniform2f:neckSurfaceBounds:0:0',
      'uniform2f:neckSurfaceBounds:0:0',
    ],
  )
  assert.deepEqual(
    calls.filter(
      (call) =>
        call.startsWith('uniform2f:neckSurfaceFade') ||
        call.startsWith('draw:'),
    ),
    [
      'uniform2f:neckSurfaceFade:0:0',
      'draw:topwear:18',
      'uniform2f:neckSurfaceFade:0.8:0.95',
      'draw:open-neck:12',
      'uniform2f:neckSurfaceFade:0:0',
      'draw:neckwear:6',
      'uniform2f:neckSurfaceFade:0:0',
      'draw:clip:6',
      'draw:clip:6',
    ],
  )
})

test('renderer clears the frame but submits no layers before atlas readiness', () => {
  const calls: string[] = []
  let boundVao = 'none'
  const gl = fakeGl(
    calls,
    (vao) => {
      boundVao = vao
    },
    () => boundVao,
  )

  drawAnime25DFrame(
    gl,
    'program' as unknown as WebGLProgram,
    fakeBindings(),
    [renderLayer('face', 'face', 1, 18)],
    null,
    null,
    {
      viewWidth: 1,
      viewHeight: 1,
      bodyPivotX: 0,
      bodyPivotY: 0,
      bodyRotationCosine: 1,
      bodyRotationSine: 0,
      time: 0,
      eyeCry: 0,
    },
  )

  assert.ok(calls.includes('clear'))
  assert.equal(
    calls.some((call) => call.startsWith('draw:')),
    false,
  )
})

test('moved brows are drawn again after the last front hair, kept to the face skin, and only then', () => {
  function draw(overHair: number, withFace = true): string[] {
    const calls: string[] = []
    let bound = 'none'
    const gl = fakeGl(calls, (vao) => { bound = vao }, () => bound)
    Object.assign(gl, {
      uniform1f: (location: WebGLUniformLocation, value: number) => calls.push(`uniform1f:${location}:${value}`),
      colorMask: (r: boolean, g: boolean, b: boolean, a: boolean) => calls.push(`colorMask:${+r}${+g}${+b}${+a}`),
    })
    const layers = [
      renderLayer('eyewhite_L', 'eye-open', 1, 9),
      renderLayer('irides_L', 'iris', 1, 9),
      ...(withFace ? [renderLayer('face', 'face', 1, 18)] : []),
      renderLayer('brow_L', 'eyebrow', 1, 4),
      renderLayer('bangs', 'front-hair', 1, 12),
      renderLayer('clip', 'accessory', 1, 3),
    ]
    for (const layer of layers) (layer.source as { group?: string }).group = 'head'
    layers.find((layer) => layer.source.name === 'brow_L')!.overHair = overHair
    drawAnime25DFrame(gl, 'program' as unknown as WebGLProgram, fakeBindings(), layers, 'atlas' as unknown as WebGLTexture, null, {
      viewWidth: 900,
      viewHeight: 1200,
      bodyPivotX: 450,
      bodyPivotY: 780,
      bodyRotationCosine: 1,
      bodyRotationSine: 0,
      time: 1,
    })
    return calls
  }
  const draws = (calls: string[]) => calls.filter((call) => call.startsWith('draw:'))
  const eyes = (calls: string[]) =>
    calls.filter((call) => call.startsWith('draw:eyewhite') || call.startsWith('draw:irides') || call.startsWith('uniform2f:eyeMaskChannel'))

  // At rest: drawn once each, in order, and the face never goes into the mask.
  const still = draw(0)
  assert.deepEqual(draws(still), ['draw:eyewhite_L:9', 'draw:eyewhite_L:9', 'draw:irides_L:9', 'draw:face:18', 'draw:brow_L:4', 'draw:bangs:12', 'draw:clip:3'])
  assert.equal(still.includes('colorMask:0010'), false)
  assert.equal(still.some((call) => call.startsWith('uniform1f:faceMask')), false)

  // Moved: the face fills the mask's blue alone, and the brows come again
  // straight after the bangs (before later art), the face mask on just for them.
  const moved = draw(0.3)
  const face = moved.indexOf('colorMask:0010')
  assert.ok(face >= 0 && draws(moved.slice(face))[0] === 'draw:face:18')
  assert.deepEqual(draws(moved), ['draw:eyewhite_L:9', 'draw:face:18', 'draw:eyewhite_L:9', 'draw:irides_L:9', 'draw:face:18', 'draw:brow_L:4', 'draw:bangs:12', 'draw:brow_L:4', 'draw:clip:3'])
  const bangs = moved.indexOf('draw:bangs:12')
  assert.deepEqual(
    moved.slice(bangs).filter((call) => call.startsWith('draw:') || call.startsWith('uniform1f:faceMask')).slice(0, 5),
    ['draw:bangs:12', 'uniform1f:faceMask:1', 'draw:brow_L:4', 'uniform1f:faceMask:0', 'draw:clip:3'],
  )
  // The irises' own mask is as it was.
  assert.deepEqual(eyes(moved), eyes(still))

  // No face skin to keep them to: no second pass at all.
  const faceless = draw(0.3, false)
  assert.equal(draws(faceless).filter((call) => call === 'draw:brow_L:4').length, 1)
  assert.equal(faceless.some((call) => call.startsWith('uniform1f:faceMask')), false)
})

test('layers drawn again onto the figure\'s surface leave out what carries a texture of its own, as the surface itself does', () => {
  const calls: string[] = []; let bound = 'none'
  const gl = fakeGl(calls, vao => { bound = vao }, () => bound)
  const hair = renderLayer('frontHair', 'ordinary', 1, 6)
  const cloth = renderLayer('cape', 'ordinary', 1, 9)
  cloth.ownTexture = { texture: {} as WebGLTexture, uv: [0, 0, 1, 1] }
  const frame = { viewWidth: 100, viewHeight: 100, bodyPivotX: 50, bodyPivotY: 100,
    bodyRotationCosine: 1, bodyRotationSine: 0, time: 0, eyeCry: 0 }
  const drawn = (surface: boolean) => {
    calls.length = 0
    redrawAnime25DLayers(gl, {} as WebGLProgram, fakeBindings(), [hair, cloth], {} as WebGLTexture, frame, 0, surface)
    return calls.filter(call => call.startsWith('draw:'))
  }
  assert.deepEqual(drawn(true), ['draw:frontHair:6'])
  // Onto the figure after it, all of them again.
  assert.deepEqual(drawn(false), ['draw:frontHair:6', 'draw:cape:9'])
})

test('a clip paints its mask by the layers it is cut to and draws only its own layers through it', () => {
  function draw(clips?: Anime25DDrawClip[], blush = 1): { calls: string[], drawCalls: number } {
    const calls: string[] = []
    let boundVao = 'none'
    const gl = fakeGl(calls, vao => { boundVao = vao }, () => boundVao)
    const work = createAnime25DFrameWork()
    const layers = [renderLayer('face', 'face', 1, 18), renderLayer('lock', 'front-hair', 0, 12), renderLayer('blush', 'accent-blush', blush, 6)]
    drawAnime25DFrame(gl, 'program' as unknown as WebGLProgram, fakeBindings(), layers, 'atlas' as unknown as WebGLTexture, null, {
      viewWidth: 900, viewHeight: 1200, bodyPivotX: 450, bodyPivotY: 780, bodyRotationCosine: 1, bodyRotationSine: 0, bodyBendHeight: 0, time: 0, eyeCry: 0,
    }, work, false, clips)
    return { calls, drawCalls: work.drawCalls }
  }
  const told = (calls: string[]) => calls.filter(call => /^(?:draw|blendFunc|bindFramebuffer|clear$|uniform2f:eyeMaskChannel)/.test(call))
  const plain = draw()
  assert.deepEqual(draw([]), plain, 'a package without clips draws as ever')
  assert.deepEqual(draw([{ layers: ['blush'], inside: ['face'] }], 0).calls.filter(call => call.startsWith('draw:')), ['draw:face:18'], 'nor a mask for what is not showing')
  const cut = draw([{ layers: ['blush'], inside: ['face'], outside: ['lock'] }])
  assert.deepEqual(told(cut.calls), [
    'clear',
    'bindFramebuffer:mask',
    'bindFramebuffer:mask',
    'clear',
    'draw:face:18',
    'blendFunc:0:771',
    // However faint the lock is: a mask is its drawing alone.
    'draw:lock:12',
    'blendFunc:1:771',
    'bindFramebuffer:none',
    'draw:face:18',
    'uniform2f:eyeMaskChannel:1:0',
    'draw:blush:6',
    'uniform2f:eyeMaskChannel:0:0',
  ])
  assert.equal(cut.drawCalls, plain.drawCalls + 2)
})

test('a layer an editor hides is in no mask: the preview is the figure without it', () => {
  const calls: string[] = []
  let boundVao = 'none'
  const gl = fakeGl(calls, vao => { boundVao = vao }, () => boundVao)
  const lock = renderLayer('lock', 'front-hair', 1, 12)
  const layers = [renderLayer('face', 'face', 1, 18), lock, renderLayer('blush', 'accent-blush', 1, 6)]
  const draws = () => {
    calls.length = 0
    drawAnime25DFrame(gl, 'program' as unknown as WebGLProgram, fakeBindings(), layers, 'atlas' as unknown as WebGLTexture, null, {
      viewWidth: 900, viewHeight: 1200, bodyPivotX: 450, bodyPivotY: 780, bodyRotationCosine: 1, bodyRotationSine: 0, bodyBendHeight: 0, time: 0, eyeCry: 0,
    }, undefined, false, [{ layers: ['blush'], inside: ['face'], outside: ['lock'] }])
    return calls.filter(call => call.startsWith('draw:'))
  }
  assert.deepEqual(draws(), ['draw:face:18', 'draw:lock:12', 'draw:face:18', 'draw:lock:12', 'draw:blush:6'])
  lock.editLook = { hidden: true } as Anime25DRenderableLayer['editLook']
  assert.deepEqual(draws(), ['draw:face:18', 'draw:face:18', 'draw:blush:6'])
})

test('a clipped layer drawn again over a modelled arm is cut there too', () => {
  const calls: string[] = []
  let boundVao = 'none'
  const gl = fakeGl(calls, vao => { boundVao = vao }, () => boundVao)
  const bindings = fakeBindings()
  const [face, hair, bow] = [renderLayer('face', 'face', 1, 18), renderLayer('hair', 'front-hair', 1, 12), renderLayer('bow', 'headwear', 1, 6)]
  const [program, atlas] = ['program' as unknown as WebGLProgram, 'atlas' as unknown as WebGLTexture]
  const frame = { viewWidth: 900, viewHeight: 1200, bodyPivotX: 450, bodyPivotY: 780, bodyRotationCosine: 1, bodyRotationSine: 0, bodyBendHeight: 0, time: 0, eyeCry: 0 }
  drawAnime25DFrame(gl, program, bindings, [face, hair, bow], atlas, null, frame, undefined, false, [{ layers: ['bow'], outside: ['hair'] }])
  calls.length = 0
  redrawAnime25DLayers(gl, program, bindings, [hair, bow], atlas, frame)
  assert.deepEqual(calls.filter(call => /^(?:draw:|uniform2f:eyeMaskChannel)/.test(call)), [
    'draw:hair:12', 'uniform2f:eyeMaskChannel:1:0', 'draw:bow:6', 'uniform2f:eyeMaskChannel:0:0',
  ])
})

test('drawn again over a modelled arm, a finer layer is read a level down from the atlas and from a texture of its own, and no sampler is left bound', () => {
  const sampler = { bound: null as unknown, draws: [] as unknown[] }
  const gl = countingGl({ live: {}, draws: 0, sampler }, {})
  const own = (texels?: [number, number]) => ({ texture: {} as WebGLTexture, uv: [0, 0, 1, 1] as const, ...(texels ? { texels } : {}) })
  const layer = (across: number, texture?: ReturnType<typeof own>): Anime25DRenderableLayer => {
    const made = renderLayer('bow', 'headwear', 1, 6)
    return { ...made, source: { ...made.source, w: 100, h: 50, atlas: { x: 0, y: 0, w: across * 0.1, h: across * 0.1 } }, ...(texture ? { ownTexture: texture } : {}) }
  }
  const finerSampler = { finer: true } as unknown as WebGLSampler
  const bindings = { ...fakeBindings(), finerSampler, atlasLevels: { atlas: { width: 1000, height: 500, texelsPerUnit: 1 }, uniform: null, level: 1 } }
  const frame = { viewWidth: 900, viewHeight: 1200, bodyPivotX: 450, bodyPivotY: 780, bodyRotationCosine: 1, bodyRotationSine: 0, bodyBendHeight: 0, time: 0, eyeCry: 0 }
  // From the atlas, even and finer; from a texture of its own, finer with a level 1, finer with none, and even. The last
  // has it bound, for the redraw to let go.
  const layers = [layer(1), layer(2), layer(2, own([200, 100])), layer(2, own()), layer(2, own([100, 50])), layer(2)]
  redrawAnime25DLayers(gl, {} as WebGLProgram, bindings, layers, {} as WebGLTexture, frame)
  assert.deepEqual(sampler.draws, [null, finerSampler, finerSampler, null, null, finerSampler])
  assert.equal(sampler.bound, null)
})

test('a layer seen from behind the face is drawn whole: where the face is painted before it, elsewhere in its place, clipped in both', () => {
  const calls: string[] = []
  let boundVao = 'none'
  const gl = fakeGl(calls, vao => { boundVao = vao }, () => boundVao)
  const drop = { ...renderLayer('drop', 'earwear', 1, 6), behindFace: 1 }
  drawAnime25DFrame(gl, 'program' as unknown as WebGLProgram, fakeBindings(), [renderLayer('hair', 'back-hair', 1, 12), renderLayer('face', 'face', 1, 18), drop], 'atlas' as unknown as WebGLTexture, null, {
    viewWidth: 900, viewHeight: 1200, bodyPivotX: 450, bodyPivotY: 780, bodyRotationCosine: 1, bodyRotationSine: 0, bodyBendHeight: 0, time: 0, eyeCry: 0,
  }, undefined, false, [{ layers: ['drop'], outside: ['hair'] }])
  assert.deepEqual(calls.filter(call => /^(?:draw:|stencilFunc|uniform2f:eyeMaskChannel)/.test(call)), [
    'draw:hair:12', 'stencilFunc:20', 'draw:face:18', 'draw:hair:12', 'stencilFunc:21', 'uniform2f:eyeMaskChannel:1:0', 'draw:drop:6', 'uniform2f:eyeMaskChannel:0:0', 'draw:face:18',
    'stencilFunc:22', 'uniform2f:eyeMaskChannel:1:0', 'draw:drop:6', 'uniform2f:eyeMaskChannel:0:0',
  ])
  assert.ok(calls.filter(call => call.startsWith('uniform1f:opacity')).every(call => call === 'uniform1f:opacity:1'))
})

test('the face hides what is behind it by how much of it shows: a fading face from a fuller pixel of its picture', () => {
  const cuts = (opacity: number) => {
    const calls: string[] = []
    let boundVao = 'none'
    const gl = fakeGl(calls, vao => { boundVao = vao }, () => boundVao)
    const set = gl.uniform1f
    const seen: number[] = []
    Object.assign(gl, { uniform1f: (at: unknown, value: number) => { if (at === fakeBindings().cut && value > 0) seen.push(value); set.call(gl, at as WebGLUniformLocation, value) } })
    drawAnime25DFrame(gl, 'program' as unknown as WebGLProgram, fakeBindings(), [renderLayer('face', 'face', opacity, 18), { ...renderLayer('drop', 'earwear', 1, 6), behindFace: 0.5 }], 'atlas' as unknown as WebGLTexture, null, {
      viewWidth: 900, viewHeight: 1200, bodyPivotX: 450, bodyPivotY: 780, bodyRotationCosine: 1, bodyRotationSine: 0, bodyBendHeight: 0, time: 0, eyeCry: 0,
    })
    return { seen, drops: calls.filter(call => call === 'draw:drop:6').length }
  }
  // (Behind it by half, as an older pose may say, is behind it.)
  assert.deepEqual(cuts(1), { seen: [1 / 16], drops: 2 })
  assert.deepEqual(cuts(0.5), { seen: [1 / 8], drops: 2 })
  // Fainter than a sixteenth it is nowhere enough to be marked (no pixel is more than 1), and what is behind it is drawn
  // whole in its place; not drawn, there is no mark to make.
  assert.deepEqual(cuts(1 / 32), { seen: [2], drops: 2 })
  assert.deepEqual(cuts(0.0039), { seen: [], drops: 1 })
  assert.deepEqual(cuts(0), { seen: [], drops: 1 })
})

test('the face\'s mark in another buffer is of this frame: the last one\'s goes even if the face is not drawn now', () => {
  const marked = (opacity: number, behindFace: number) => {
    const calls: string[] = []
    const gl = fakeGl(calls, () => {}, () => 'face')
    Object.assign(gl, { stencilMask: (mask: number) => calls.push(`mask:${mask}`) })
    markAnime25DFace(gl, 'program' as unknown as WebGLProgram, fakeBindings(), [renderLayer('face', 'face', opacity, 18), { ...renderLayer('drop', 'earwear', 1, 6), behindFace }], 'atlas' as unknown as WebGLTexture, {
      viewWidth: 900, viewHeight: 1200, bodyPivotX: 450, bodyPivotY: 780, bodyRotationCosine: 1, bodyRotationSine: 0, bodyBendHeight: 0, time: 0, eyeCry: 0,
    })
    return calls.filter(call => /^(?:mask|clear$|draw)/.test(call))
  }
  assert.deepEqual(marked(1, 1), ['mask:32', 'clear', 'draw:face:18'])
  assert.deepEqual(marked(0, 1), ['mask:32', 'clear'])
  // (Nothing behind the face: nothing asks for its mark.)
  assert.deepEqual(marked(1, 0), [])
})

test('over a modelled arm a layer seen from behind the face is drawn again only past the face, within the arm\'s mark', () => {
  const calls: string[] = []
  let boundVao = 'none'
  const gl = fakeGl(calls, vao => { boundVao = vao }, () => boundVao)
  const tests: number[][] = []
  Object.assign(gl, { stencilFunc: (...test: number[]) => tests.push(test) })
  const drop = { ...renderLayer('drop', 'earwear', 1, 6), behindFace: 1 }
  const again = (cut: number) => redrawAnime25DLayers(gl, 'program' as unknown as WebGLProgram, fakeBindings(), [renderLayer('hair', 'back-hair', 1, 12), drop], 'atlas' as unknown as WebGLTexture, {
    viewWidth: 900, viewHeight: 1200, bodyPivotX: 450, bodyPivotY: 780, bodyRotationCosine: 1, bodyRotationSine: 0, bodyBendHeight: 0, time: 0, eyeCry: 0,
  }, cut)
  again(0)
  assert.deepEqual(calls.filter(call => call.startsWith('draw:')), ['draw:hair:12', 'draw:drop:6'])
  // (16 the arm's bit, 32 the face's; after it the caller's own test again.)
  assert.deepEqual(tests.splice(0), [[gl.EQUAL, 16, 48], [gl.EQUAL, 16, 16]])
  again(0.5)
  assert.deepEqual(tests, [[gl.EQUAL, 16, 32], [gl.ALWAYS, 16, 16]])
})

test('every layer, in a mask and on the figure, is drawn from the atlas on the frame its mask is made too', () => {
  const calls: string[] = []
  let boundVao = 'none'
  const gl = fakeGl(calls, vao => { boundVao = vao }, () => boundVao)
  const bound = new Map<number, unknown>()
  let unit = 0
  const drawnFrom: unknown[] = []
  Object.assign(gl, {
    activeTexture: (at: number) => { unit = at - gl.TEXTURE0 },
    bindTexture: (_target: number, texture: unknown) => { bound.set(unit, texture) },
    drawElements: () => { drawnFrom.push(bound.get(0)) },
  })
  const clips: Anime25DDrawClip[] = [{ layers: ['blush'], inside: ['face'] }]
  const bindings = fakeBindings()
  // Part way through a switch, the face is in two places; its mask takes it once.
  const face = renderLayer('face', 'face', 1, 18)
  const blush = renderLayer('blush', 'accent-blush', 1, 6)
  for (let frame = 0; frame < 2; frame += 1) {
    drawnFrom.length = 0
    drawAnime25DFrame(gl, 'program' as unknown as WebGLProgram, bindings, [face, blush, face], 'atlas' as unknown as WebGLTexture, null, {
      viewWidth: 900, viewHeight: 1200, bodyPivotX: 450, bodyPivotY: 780, bodyRotationCosine: 1, bodyRotationSine: 0, bodyBendHeight: 0, time: 0, eyeCry: 0,
    }, undefined, false, clips, [face, blush])
    assert.deepEqual(drawnFrom, ['atlas', 'atlas', 'atlas', 'atlas'], `frame ${frame}`)
  }
})

function renderLayer(
  name: string,
  role: string,
  frameOpacity: number,
  indexCount: number,
): Anime25DRenderableLayer {
  const renderKind =
    role === 'neck'
      ? 'neck'
      : name.startsWith('eyewhite')
        ? 'eyewhite'
        : name.startsWith('irides')
          ? 'iris'
          : 'ordinary'
  return {
    source: {
      name,
      role,
      side: name.endsWith('_L') ? 'L' : name.endsWith('_R') ? 'R' : null,
      atlas: { x: 0, y: 0, w: 1, h: 1 },
    } as Anime25DPlaybackLayer,
    vao: name as unknown as WebGLVertexArrayObject,
    indexCount,
    layerTransform: new Float32Array(9),
    frameOpacity,
    renderKind,
    retainWhenHidden: name.startsWith('eyewhite'),
    cryDirection: 0,
  }
}

function fakeBindings(): Anime25DRendererBindings {
  const location = (name: string) => name as unknown as WebGLUniformLocation
  return {
    view: location('view'),
    layerTransform: location('layerTransform'),
    bodyTransform: location('bodyTransform'),
    bodyLift: location('bodyLift'),
    bodyPitch: location('bodyPitch'),
    opacity: location('opacity'),
    cut: location('cut'),
    cryTime: location('cryTime'),
    cry: location('cry'),
    atlasRect: location('atlasRect'),
    crownBand: location('crownBand'),
    eyeMaskChannel: location('eyeMaskChannel'),
    eyeMaskPass: location('eyeMaskPass'),
    faceMask: location('faceMask'),
    eyeMask: { framebuffer: null, texture: null, width: 0, height: 0 },
    neckSurfaceFade: location('neckSurfaceFade'),
    neckSurfaceContour: location('neckSurfaceContour'),
    neckSurfaceBounds: location('neckSurfaceBounds'),
  }
}

function fakeGl(
  calls: string[],
  setBoundVao: (vao: string) => void,
  getBoundVao: () => string,
): WebGL2RenderingContext {
  return {
    COLOR_BUFFER_BIT: 1,
    STENCIL_BUFFER_BIT: 2,
    TEXTURE0: 3,
    TEXTURE_2D: 4,
    TRIANGLES: 5,
    UNSIGNED_SHORT: 6,
    STENCIL_TEST: 7,
    FRAMEBUFFER: 8,
    COLOR_ATTACHMENT0: 9,
    RGBA: 12,
    UNSIGNED_BYTE: 13,
    NEAREST: 14,
    CLAMP_TO_EDGE: 15,
    TEXTURE_MIN_FILTER: 16,
    TEXTURE_MAG_FILTER: 17,
    TEXTURE_WRAP_S: 18,
    TEXTURE_WRAP_T: 19,
    drawingBufferWidth: 5,
    drawingBufferHeight: 1,
    KEEP: 10,
    REPLACE: 11,
    ALWAYS: 20,
    EQUAL: 21,
    NOTEQUAL: 22,
    ZERO: 0,
    ONE: 1,
    ONE_MINUS_SRC_ALPHA: 771,
    blendFunc: (source: number, target: number) => calls.push(`blendFunc:${source}:${target}`),
    clearColor: () => calls.push('clearColor'),
    createTexture: () => 'maskTexture' as unknown as WebGLTexture,
    createFramebuffer: () => 'mask' as unknown as WebGLFramebuffer,
    bindFramebuffer: (_target: number, framebuffer: unknown) =>
      calls.push(`bindFramebuffer:${framebuffer ?? 'none'}`),
    framebufferTexture2D: () => calls.push('framebufferTexture2D'),
    texImage2D: () => calls.push('texImage2D'),
    texParameteri: () => {},
    clearStencil: () => calls.push('clearStencil'),
    clear: () => calls.push('clear'),
    useProgram: () => calls.push('useProgram'),
    uniform2f: (location: WebGLUniformLocation, x: number, y: number) =>
      calls.push(`uniform2f:${location}:${x}:${y}`),
    uniform2fv: (location: WebGLUniformLocation, values: Float32Array) =>
      calls.push(`uniform2fv:${location}:${values.length}`),
    uniform4f: () => calls.push('uniform4f'),
    uniform3f: () => calls.push('uniform3f'),
    uniform1f: () => calls.push('uniform1f'),
    uniformMatrix3fv: () => calls.push('uniformMatrix3fv'),
    activeTexture: () => calls.push('activeTexture'),
    bindTexture: () => calls.push('bindTexture'),
    bindVertexArray: (vao: WebGLVertexArrayObject | null) => {
      const name = vao == null ? 'none' : String(vao)
      setBoundVao(name)
      calls.push(`bindVao:${name}`)
    },
    enable: () => calls.push('enable'),
    disable: () => calls.push('disable'),
    stencilMask: () => calls.push('stencilMask'),
    stencilFunc: (func: number) => calls.push(`stencilFunc:${func}`),
    stencilOp: () => calls.push('stencilOp'),
    colorMask: () => calls.push('colorMask'),
    drawElements: (_mode: number, count: number) => {
      calls.push(`draw:${getBoundVao()}:${count}`)
    },
  } as unknown as WebGL2RenderingContext
}
