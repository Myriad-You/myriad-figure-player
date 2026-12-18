import assert from 'node:assert/strict'
import test, { mock } from 'node:test'
import { RESTING_MOUTH } from './articulation'
import { concat, voice, VOWELS } from './synth.test-support'
import { createVoiceMouth } from './webAudio'

// A stand-in for the few Web Audio pieces the mouth touches: nodes record what they are connected to, the
// analyser hands out a slice of a synthetic voice ending at the context's current time.

class FakeNode {
  readonly edges = new Set<FakeNode>()
  constructor(readonly context: FakeContext, readonly kind: string) {
    context.nodes.push(this)
  }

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
  reads = 0
  getFloatTimeDomainData(out: Float32Array): void {
    this.reads += 1
    const end = Math.round(this.context.currentTime * this.context.sampleRate)
    for (let index = 0; index < out.length; index += 1) out[index] = this.context.signal[end - out.length + index] ?? 0
  }
}

class FakeContext {
  readonly nodes: FakeNode[] = []
  readonly sampleRate = 48000
  readonly destination = new FakeNode(this, 'destination')
  currentTime = 0.5
  state: 'running' | 'suspended' | 'closed' = 'running'
  signal: Float32Array = voice({ f0: 220, formants: VOWELS.female.a, rms: 0.1 }, 2, 48000)
  elementSources = 0
  resumes = 0
  closed = false
  /** Whether resume() succeeds (a browser refuses it outside a user gesture). */
  allowResume = true
  createAnalyser(): FakeAnalyser { return new FakeAnalyser(this, 'analyser') }
  createGain(): FakeNode & { gain: { value: number } } { return Object.assign(new FakeNode(this, 'gain'), { gain: { value: 1 } }) }
  createMediaElementSource(element: FakeElement): FakeNode {
    if (element.taken) throw new Error('InvalidStateError: element already has a source')
    element.taken = true
    this.elementSources += 1
    return new FakeNode(this, 'element')
  }

  createMediaStreamSource(stream: { audio: boolean }): FakeNode {
    if (!stream.audio) throw new Error('InvalidStateError: no audio track')
    return new FakeNode(this, 'stream')
  }

  async resume(): Promise<void> {
    if (this.state === 'closed') throw new Error('InvalidStateError: the context is closed')
    this.resumes += 1
    if (this.allowResume) this.state = 'running'
  }

  async close(): Promise<void> {
    this.closed = true
    this.state = 'closed'
  }
}

class FakeElement {
  taken = false
  readonly listeners = new Map<string, Set<() => void>>()
  canPlayType(): string { return '' }
  addEventListener(type: string, listener: () => void): void {
    if (!this.listeners.has(type)) this.listeners.set(type, new Set())
    this.listeners.get(type)!.add(listener)
  }

  removeEventListener(type: string, listener: () => void): void { this.listeners.get(type)?.delete(listener) }
  dispatch(type: string): void { for (const listener of this.listeners.get(type) ?? []) listener() }
}

const asContext = (context: FakeContext): AudioContext => context as unknown as AudioContext
const element = (): FakeElement & HTMLMediaElement => new FakeElement() as FakeElement & HTMLMediaElement
const stream = (audio = true): MediaStream => ({ audio, getAudioTracks: () => [] }) as unknown as MediaStream

function sourceNode(context: FakeContext): FakeNode {
  const node = context.nodes.find(node => node.kind === 'element' || node.kind === 'stream')
  if (!node) throw new Error('no source node')
  return node
}

function reachesDestination(from: FakeNode, context: FakeContext, seen = new Set<FakeNode>()): boolean {
  if (from === context.destination) return true
  if (seen.has(from)) return false
  seen.add(from)
  const gain = (from as FakeNode & { gain?: { value: number } }).gain
  if (gain && gain.value === 0) return false
  return [...from.edges].some(next => reachesDestination(next, context, seen))
}

/** Swaps in a global AudioContext made like FakeContext, starting suspended, for the length of `body`. */
async function withMadeContexts(body: (made: FakeContext[]) => Promise<void> | void, allowResume = true): Promise<void> {
  const made: FakeContext[] = []
  const global = globalThis as { AudioContext?: unknown }
  const before = global.AudioContext
  global.AudioContext = class extends FakeContext {
    constructor() {
      super()
      this.state = 'suspended'
      this.allowResume = allowResume
      made.push(this)
    }
  }
  try {
    await body(made)
  }
  finally {
    global.AudioContext = before
  }
}

test('a media element is heard through the context and stays so; a second mouth reuses its source', () => {
  const context = new FakeContext()
  const audio = element()
  const mouth = createVoiceMouth(audio, { context: asContext(context) })
  const source = sourceNode(context)
  assert.ok(reachesDestination(source, context), 'routed back out, or it would play silent')
  mouth.dispose()
  assert.ok(source.edges.has(context.destination), 'still heard after dispose')
  assert.equal(source.edges.size, 1, 'only the analyser was let go')
  const again = createVoiceMouth(audio, { context: asContext(context) })
  assert.equal(context.elementSources, 1)
  again.dispose()
})

test('a stream is listened to, not played out, and let go on dispose', () => {
  const context = new FakeContext()
  const mouth = createVoiceMouth(stream(), { context: asContext(context) })
  const source = sourceNode(context)
  assert.ok(!reachesDestination(source, context), 'only through the silent pull')
  mouth.dispose()
  assert.equal(source.edges.size, 0)
  assert.ok(!context.closed, 'a context passed in is the host\'s')
})

test('monitor plays a stream out when asked, and an element silent when told not to', () => {
  const streamContext = new FakeContext()
  createVoiceMouth(stream(), { context: asContext(streamContext), monitor: true })
  assert.ok(reachesDestination(sourceNode(streamContext), streamContext))
  const elementContext = new FakeContext()
  createVoiceMouth(element(), { context: asContext(elementContext), monitor: false })
  assert.ok(!reachesDestination(sourceNode(elementContext), elementContext))
})

test('an AudioNode is tapped in its own context, its routing left alone, even when monitored', () => {
  const context = new FakeContext()
  const node = new FakeNode(context, 'host')
  node.connect(context.destination)
  const mouth = createVoiceMouth(node as unknown as AudioNode, { monitor: true })
  assert.equal(mouth.context, context as unknown)
  mouth.dispose()
  assert.deepEqual([...node.edges], [context.destination], 'the host\'s own link to the destination stays')
  assert.throws(() => createVoiceMouth(node as unknown as AudioNode, { context: asContext(new FakeContext()) }))
  const offline = { connect() {}, context: { state: 'running' } }
  assert.throws(() => createVoiceMouth(offline as unknown as AudioNode), /live AudioContext/)
})

test('read() gives the mouth values of the voice, reading the audio once per moment', () => {
  const context = new FakeContext()
  const mouth = createVoiceMouth(stream(), { context: asContext(context) })
  const analyser = context.nodes.find(node => node.kind === 'analyser') as FakeAnalyser
  let patch = mouth.read()
  for (let frame = 0; frame < 20; frame += 1) {
    context.currentTime += 1 / 60
    patch = mouth.read()
  }
  assert.equal(analyser.reads, 21)
  assert.deepEqual(Object.keys(patch).toSorted(), ['jaw', 'mouthNarrow', 'mouthRound', 'mouthSeal', 'mouthWide', 'talking'])
  assert.equal(mouth.articulation().viseme, 'open')
  assert.ok(patch.jaw > 0.5)
  // Reading again at the same audio time reads nothing new and changes nothing.
  assert.deepEqual(mouth.read(), patch)
  mouth.articulation()
  assert.equal(analyser.reads, 21)
})

test('a held context rests the mouth, which opens afresh once it runs again', () => {
  const context = new FakeContext()
  const mouth = createVoiceMouth(stream(), { context: asContext(context) })
  for (let frame = 0; frame < 20; frame += 1) {
    context.currentTime += 1 / 60
    mouth.read()
  }
  const open = mouth.articulation().amount
  assert.ok(open > 0.9)
  context.state = 'suspended'
  assert.deepEqual(mouth.read(), RESTING_MOUTH)
  assert.equal(context.resumes, 0, 'a context passed in is not resumed behind the host\'s back')
  context.state = 'running'
  context.currentTime += 1 / 60
  // From rest the amount rises again over a few frames instead of carrying on wide open.
  assert.ok(mouth.articulation().amount < 0.8 * open)
  mouth.dispose()
  assert.deepEqual(mouth.read(), RESTING_MOUTH)
  assert.equal(mouth.articulation().viseme, 'rest')
})

test('a second mouth on an element already played out refuses monitor: false rather than leave it audible', () => {
  const context = new FakeContext()
  const audio = element()
  createVoiceMouth(audio, { context: asContext(context) }).dispose()
  assert.throws(() => createVoiceMouth(audio, { context: asContext(context), monitor: false }), /already played out/)
  assert.equal(context.nodes.filter(node => node.kind === 'analyser').length, 1, 'nothing made for the refused one')
  // The other way round is kept: one heard silent first may be played out by a later mouth.
  const quiet = element()
  createVoiceMouth(quiet, { context: asContext(context), monitor: false })
  const elementSource = context.nodes.filter(node => node.kind === 'element').at(-1)!
  assert.ok(!reachesDestination(elementSource, context))
  createVoiceMouth(quiet, { context: asContext(context) })
  assert.ok(reachesDestination(elementSource, context))
  createVoiceMouth(quiet, { context: asContext(context), monitor: true })
})

test('resume() after dispose() resolves, even where the context made here is closed', async () => {
  await withMadeContexts(async (made) => {
    const mouth = createVoiceMouth(stream())
    await mouth.resume()
    mouth.dispose()
    await Promise.resolve()
    assert.equal(made[0]!.state, 'closed')
    await assert.doesNotReject(mouth.resume())
    await assert.rejects(asContext(made[0]!).resume(), /closed/, 'the context itself would refuse')
  })
})

test('a context made here is resumed, and closed on dispose unless an element is heard through it', async () => {
  await withMadeContexts(async (made) => {
    const fromStream = createVoiceMouth(stream())
    const fromElement = createVoiceMouth(element())
    await Promise.resolve()
    assert.deepEqual(made.map(context => context.state), ['running', 'running'])
    fromStream.dispose()
    fromElement.dispose()
    await Promise.resolve()
    assert.deepEqual(made.map(context => context.closed), [true, false])
  })
})

test('a held context made here is retried on read(), now and then, and when the element plays', async () => {
  await withMadeContexts(async (made) => {
    const audio = element()
    const mouth = createVoiceMouth(audio)
    const context = made[0]
    assert.equal(context!.resumes, 1)
    for (let frame = 0; frame < 10; frame += 1) mouth.read()
    assert.equal(context!.resumes, 1, 'not every frame')
    audio.dispatch('play')
    assert.equal(context!.resumes, 2)
    context!.allowResume = true
    await mouth.resume()
    assert.equal(context!.state, 'running')
    mouth.dispose()
    audio.dispatch('play')
    assert.equal(context!.resumes, 3, 'the listener went with dispose')
  }, false)
})

test('read() retries a held context about every half second, not every frame and not never', async () => {
  mock.timers.enable({ apis: ['Date'], now: 0 })
  try {
    await withMadeContexts(async (made) => {
      const mouth = createVoiceMouth(element())
      const context = made[0]!
      assert.equal(context.resumes, 1, 'tried at once')
      mock.timers.tick(400)
      mouth.read()
      assert.equal(context.resumes, 1, 'not again within 0.4 s')
      mock.timers.tick(200)
      mouth.read()
      assert.equal(context.resumes, 2, 'again by 0.6 s')
      for (let step = 0; step < 10; step += 1) {
        mock.timers.tick(100)
        mouth.read()
      }
      assert.equal(context.resumes, 4, 'twice more over the next second')
      mouth.dispose()
    }, false)
  }
  finally {
    mock.timers.reset()
  }
})

test('forgetSpeaker() reads the next voice as from a cold start', () => {
  // 6 s of a child, then a deep voice, in syllables of 0.2 s with 0.06 s between.
  const names = ['a', 'i', 'u', 'e', 'o'] as const
  const expected = { a: 'open', i: 'wide', u: 'round', e: 'wide', o: 'round' } as const
  const syllables = (formants: typeof VOWELS.male, scale: number, f0: number, count: number): Float32Array[] =>
    Array.from({ length: count }, (_, index) => concat(
      voice({ f0, formants: formants[names[index % 5]!].map(formant => ({ ...formant, hz: formant.hz * scale })), rms: 0.1 }, 0.2, 48000),
      new Float32Array(0.06 * 48000),
    ))
  const child = concat(...syllables(VOWELS.female, 1.2, 300, 23))
  const switchAt = child.length / 48000
  const signal = concat(child, ...syllables(VOWELS.male, 0.82, 85, 8))
  // The share of the deep voice's first 2 s of syllables whose middle reads as their shape.
  const right = (forget: boolean): number => {
    const context = new FakeContext()
    context.signal = signal
    context.currentTime = 0.05
    const mouth = createVoiceMouth(stream(), { context: asContext(context) })
    let hits = 0
    let count = 0
    for (let frame = 0; context.currentTime < switchAt + 8 * 0.26; frame += 1, context.currentTime = 0.05 + frame / 60) {
      if (forget && context.currentTime >= switchAt && context.currentTime < switchAt + 1 / 60) mouth.forgetSpeaker()
      const viseme = mouth.articulation().viseme
      const into = context.currentTime - switchAt
      const syllable = Math.floor(into / 0.26)
      if (into < 0 || into - syllable * 0.26 < 0.09 || into - syllable * 0.26 > 0.2) continue
      count += 1
      if (viseme === expected[names[syllable % 5]!]) hits += 1
    }
    mouth.dispose()
    return hits / count
  }
  const forgotten = right(true)
  const kept = right(false)
  assert.ok(forgotten >= 0.8, `with it ${forgotten.toFixed(2)}`)
  assert.ok(forgotten >= kept + 0.15, `with it ${forgotten.toFixed(2)}, without ${kept.toFixed(2)}`)
})

test('a source that cannot be listened to leaves nothing behind', async () => {
  await withMadeContexts(async (made) => {
    assert.throws(() => createVoiceMouth(stream(false)), /no audio track/)
    const taken = element()
    taken.taken = true
    assert.throws(() => createVoiceMouth(taken), /already has a source/)
    await Promise.resolve()
    assert.deepEqual(made.map(context => context.closed), [true, true])
    assert.deepEqual(made.map(context => context.nodes.filter(node => node.kind !== 'destination').length), [0, 0])
  })
})
