import assert from 'node:assert/strict'
import test from 'node:test'
import { RESTING_MOUTH } from './articulation'
import { voice, VOWELS } from './synth.test-support'
import { createVoiceMouth } from './webAudio'

// A stand-in for the few Web Audio pieces the mouth touches: nodes record what they are connected to, the
// analyser hands out a slice of a synthetic voice ending at the context's current time.

class FakeNode {
  readonly edges = new Set<FakeNode>()
  constructor(readonly context: FakeContext, readonly kind: string) {}
  connect(target: FakeNode): FakeNode {
    this.edges.add(target)
    return target
  }

  disconnect(target?: FakeNode): void {
    if (target === undefined) this.edges.clear()
    else if (!this.edges.delete(target)) throw new Error('InvalidAccessError: not connected')
  }
}

class FakeAnalyser extends FakeNode {
  fftSize = 2048
  smoothingTimeConstant = 0.8
  getFloatTimeDomainData(out: Float32Array): void {
    const end = Math.round(this.context.currentTime * this.context.sampleRate)
    for (let index = 0; index < out.length; index += 1) out[index] = this.context.signal[end - out.length + index] ?? 0
  }
}

class FakeContext {
  readonly sampleRate = 48000
  readonly destination = new FakeNode(this, 'destination')
  currentTime = 0.5
  state: 'running' | 'suspended' | 'closed' = 'running'
  signal: Float32Array = voice({ f0: 220, formants: VOWELS.female.a, rms: 0.1 }, 2, 48000)
  elementSources = 0
  closed = false
  createAnalyser(): FakeAnalyser { return new FakeAnalyser(this, 'analyser') }
  createGain(): FakeNode & { gain: { value: number } } { return Object.assign(new FakeNode(this, 'gain'), { gain: { value: 1 } }) }
  createMediaElementSource(_element: unknown): FakeNode {
    this.elementSources += 1
    if (this.elementSources > 1) throw new Error('InvalidStateError: element already has a source')
    return new FakeNode(this, 'element')
  }

  createMediaStreamSource(_stream: unknown): FakeNode { return new FakeNode(this, 'stream') }
  async resume(): Promise<void> { this.state = 'running' }
  async close(): Promise<void> {
    this.closed = true
    this.state = 'closed'
  }
}

const fakeElement = (): HTMLMediaElement => ({ canPlayType: () => '' }) as unknown as HTMLMediaElement
const fakeStream = (): MediaStream => ({ getAudioTracks: () => [] }) as unknown as MediaStream

function sourceNode(context: FakeContext): FakeNode {
  const node = nodesOf(context).find(node => node.kind === 'element' || node.kind === 'stream')
  if (!node) throw new Error('no source node')
  return node
}

const made = new WeakMap<FakeContext, FakeNode[]>()
function nodesOf(context: FakeContext): FakeNode[] {
  return made.get(context) ?? []
}
function tracked(context: FakeContext): FakeContext {
  const nodes: FakeNode[] = []
  made.set(context, nodes)
  for (const name of ['createAnalyser', 'createGain', 'createMediaElementSource', 'createMediaStreamSource'] as const) {
    const create = context[name].bind(context) as (...args: unknown[]) => FakeNode
    ;(context as unknown as Record<string, unknown>)[name] = (...args: unknown[]) => {
      const node = create(...args)
      nodes.push(node)
      return node
    }
  }
  return context
}

test('a media element is heard through the context and stays so; a second mouth reuses its source', () => {
  const context = tracked(new FakeContext())
  const element = fakeElement()
  const mouth = createVoiceMouth(element, { context: context as unknown as AudioContext })
  const source = sourceNode(context)
  assert.ok(source.edges.has(context.destination), 'routed back out, or it would play silent')
  mouth.dispose()
  assert.ok(source.edges.has(context.destination), 'still heard after dispose')
  assert.equal(source.edges.size, 1, 'only the analyser was let go')
  const again = createVoiceMouth(element, { context: context as unknown as AudioContext })
  assert.equal(context.elementSources, 1)
  again.dispose()
})

test('a stream is listened to, not played out, and let go on dispose', () => {
  const context = tracked(new FakeContext())
  const mouth = createVoiceMouth(fakeStream(), { context: context as unknown as AudioContext })
  const source = sourceNode(context)
  assert.ok(!source.edges.has(context.destination))
  const gains = nodesOf(context).filter(node => node.kind === 'gain') as (FakeNode & { gain: { value: number } })[]
  // The only way to the destination is the silent pull.
  assert.deepEqual(gains.map(gain => gain.gain.value), [0])
  mouth.dispose()
  assert.equal(source.edges.size, 0)
  assert.ok(!context.closed, 'a context passed in is the host\'s')
})

test('monitor plays a stream out when asked, and an element silent when told not to', () => {
  const streamContext = tracked(new FakeContext())
  createVoiceMouth(fakeStream(), { context: streamContext as unknown as AudioContext, monitor: true })
  assert.ok(sourceNode(streamContext).edges.has(streamContext.destination))
  const elementContext = tracked(new FakeContext())
  createVoiceMouth(fakeElement(), { context: elementContext as unknown as AudioContext, monitor: false })
  assert.ok(!sourceNode(elementContext).edges.has(elementContext.destination))
})

test('an AudioNode is tapped in its own context, its routing left alone', () => {
  const context = tracked(new FakeContext())
  const node = new FakeNode(context, 'host')
  const out = new FakeNode(context, 'host-out')
  node.connect(out)
  const mouth = createVoiceMouth(node as unknown as AudioNode)
  assert.equal(mouth.context, context as unknown)
  assert.equal(node.edges.size, 2)
  mouth.dispose()
  assert.deepEqual([...node.edges], [out])
  assert.throws(() => createVoiceMouth(node as unknown as AudioNode, { context: new FakeContext() as unknown as AudioContext }))
})

test('read() gives the mouth values of the voice, once per moment of audio', () => {
  const context = new FakeContext()
  const mouth = createVoiceMouth(fakeStream(), { context: context as unknown as AudioContext })
  let patch = mouth.read()
  for (let frame = 0; frame < 20; frame += 1) {
    context.currentTime += 1 / 60
    patch = mouth.read()
  }
  assert.deepEqual(Object.keys(patch).toSorted(), ['jaw', 'mouthNarrow', 'mouthRound', 'mouthSeal', 'mouthWide', 'talking'])
  assert.equal(mouth.articulation().viseme, 'open')
  assert.ok(patch.jaw > 0.5)
  // Reading again at the same audio time changes nothing.
  assert.deepEqual(mouth.read(), patch)
  assert.deepEqual(mouth.read(), patch)
})

test('a suspended context or a disposed mouth rests the mouth', () => {
  const context = new FakeContext()
  const mouth = createVoiceMouth(fakeStream(), { context: context as unknown as AudioContext })
  context.currentTime += 0.1
  assert.ok(mouth.read().jaw > 0)
  context.state = 'suspended'
  assert.deepEqual(mouth.read(), RESTING_MOUTH)
  context.state = 'running'
  mouth.dispose()
  assert.deepEqual(mouth.read(), RESTING_MOUTH)
  assert.equal(mouth.articulation().viseme, 'rest')
})

test('a context made here is resumed, and closed on dispose unless an element is heard through it', async () => {
  const contexts: FakeContext[] = []
  const global = globalThis as { AudioContext?: unknown }
  const before = global.AudioContext
  global.AudioContext = class extends FakeContext {
    constructor() {
      super()
      this.state = 'suspended'
      contexts.push(this)
    }
  }
  try {
    const stream = createVoiceMouth(fakeStream())
    const element = createVoiceMouth(fakeElement())
    await Promise.resolve()
    assert.deepEqual(contexts.map(context => context.state), ['running', 'running'])
    stream.dispose()
    element.dispose()
    await Promise.resolve()
    assert.deepEqual(contexts.map(context => context.closed), [true, false])
  }
  finally {
    global.AudioContext = before
  }
})
