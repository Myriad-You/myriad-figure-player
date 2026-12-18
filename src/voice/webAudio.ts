import type { VoiceAnalysis, VoiceAnalysisOptions, VoiceState } from './analysis'
import type { SpeechArticulation, VoiceMouthPatch } from './articulation'
import { analyzeVoiceFrame, forgetSpeaker, restingVoiceState } from './analysis'
import { articulationDriverPatch, RESTING_MOUTH } from './articulation'

// The voice reading on Web Audio: an AnalyserNode taps the source, and each read() takes its newest samples through
// analyzeVoiceFrame. It only listens. It never touches a player; the host passes what read() gives to
// player.set() itself, each frame, and is free to change it first.

/**
 * A Web Audio or DOM type, named through the global scope rather than directly: these declarations then compile in a
 * project without the DOM lib (a worker or Node one that only uses analyzeVoiceFrame), where it is `never`.
 */
type Platform<Name extends string> = typeof globalThis extends { readonly [K in Name]: { prototype: infer Instance } } ? Instance : never

/** An AudioContext (the DOM lib's; `never` without it). */
export type VoiceAudioContext = Platform<'AudioContext'>

/**
 * What a mouth can listen to: a stream (a microphone, a call), a media element, or a node already in a graph. The DOM
 * lib's MediaStream, HTMLMediaElement and AudioNode; `never` without it.
 */
export type VoiceSource = Platform<'MediaStream'> | Platform<'HTMLMediaElement'> | Platform<'AudioNode'>

export interface VoiceMouthOptions extends VoiceAnalysisOptions {
  /**
   * The context to listen in. Default: the source node's own for an AudioNode, otherwise a new one, made here and
   * closed by dispose(). A context made here that a browser starts suspended (made outside a user gesture) is
   * resumed as soon as it may be: retried on read() and when a media element starts playing. One passed in is the
   * host's to resume.
   */
  context?: VoiceAudioContext
  /**
   * Whether the source is also played out through the context's destination. Default true for an HTMLMediaElement
   * (once a context takes an element's sound, the element itself goes silent, so it is routed back out to be
   * heard), false for a MediaStream (a microphone played back would echo) and for an AudioNode (the host has routed
   * it already). A media element an earlier mouth played out stays played out: given false then, createVoiceMouth
   * throws; leave `monitor` out instead.
   */
  monitor?: boolean
}

export interface VoiceMouth {
  /** The mouth's driver values now, for player.set(); reads the newest audio, at most once per audio moment. */
  read: () => VoiceMouthPatch
  /** The articulation read() turns into those values. */
  articulation: () => SpeechArticulation
  /** The context listened in. */
  readonly context: VoiceAudioContext
  /**
   * Resumes the context, for a host to call from a user gesture (a click) when the browser has held it. After
   * dispose() it does nothing and resolves.
   */
  resume: () => Promise<void>
  /**
   * Forgets the speaker's resonances learned so far (the gain is kept): for when the host knows another person is
   * about to speak (a new caller, another character's line). A new voice is also noticed without it, within about
   * two seconds of speech.
   */
  forgetSpeaker: () => void
  /** Stops listening. Leaves the source as it was given, except an element's sound, which stays routed out. */
  dispose: () => void
}

interface ElementRoute {
  context: AudioContext
  source: MediaElementAudioSourceNode
  monitored: boolean
  /** Whether the context was made here (then a later mouth may resume it too). */
  made: boolean
}

/**
 * A browser gives an element's sound to one source node, once, for good; a second mouth on the same element in the
 * same context listens to the node the first one made.
 */
const elementRoutes = new WeakMap<HTMLMediaElement, ElementRoute>()

/** Below this many seconds of audio between two reads the newest reading stands. */
const SAME_MOMENT_SECONDS = 0.001
const FIRST_READ_SECONDS = 1 / 60
/** How often read() retries resuming a held context made here, milliseconds. */
const RESUME_RETRY_MS = 500

/**
 * Listens to `source` and reads a mouth from it: each animation frame, `player.set(mouth.read())`.
 *
 * An HTMLMediaElement is heard through the context from then on: its sound is routed back out to the destination
 * unless `monitor` is false (then it plays silent), and stays so after dispose(), because a browser does not hand an
 * element's sound back; a later mouth on an element played out so throws if given `monitor: false`. A cross-origin
 * element without CORS (`crossOrigin` and the server's headers) reads as silence. A MediaStream is not played out
 * unless `monitor` is true, and its tracks are left running on dispose(): they are the host's to stop. An AudioNode
 * must belong to a live AudioContext.
 */
export function createVoiceMouth(source: VoiceSource, options: VoiceMouthOptions = {}): VoiceMouth {
  const node = isAudioNode(source) ? source : null
  if (node && !isLiveContext(node.context))
    throw new Error('createVoiceMouth: the AudioNode is not in a live AudioContext.')
  if (node && options.context && node.context !== options.context)
    throw new Error('createVoiceMouth: the AudioNode belongs to another context than options.context.')
  const element = !node && isMediaElement(source) ? source : null
  const route = element ? elementRoutes.get(element) : undefined
  if (route && options.context && route.context !== options.context)
    throw new Error('createVoiceMouth: this media element is already heard through another AudioContext.')
  // An element once played out cannot be made silent again without cutting it off for whoever else listens; asked
  // for, it is refused rather than quietly left audible.
  if (route?.monitored && options.monitor === false)
    throw new Error('createVoiceMouth: this media element is already played out by an earlier mouth (monitor was not false then), and stays so; monitor: false cannot apply to it now: leave monitor out.')
  const owned = !node && !options.context && !route
  const context: AudioContext = (node?.context as AudioContext | undefined) ?? options.context ?? route?.context ?? new AudioContext()
  const resumable = owned || route?.made === true

  // The input first: it is what can fail (an element already taken by another context, a stream without audio).
  let input: AudioNode
  let ownsInput = false
  try {
    if (node) {
      input = node
    }
    else if (element) {
      if (route) {
        input = route.source
      }
      else {
        const made = context.createMediaElementSource(element)
        elementRoutes.set(element, { context, source: made, monitored: false, made: owned })
        input = made
      }
    }
    else {
      input = context.createMediaStreamSource(source as MediaStream)
      ownsInput = true
    }
  }
  catch (error) {
    if (owned) void context.close().catch(() => {})
    throw error
  }

  const analyser = context.createAnalyser()
  analyser.fftSize = analyserSize(context.sampleRate)
  analyser.smoothingTimeConstant = 0
  // The analyser is pulled through a silent gain to the destination: some browsers only process nodes that lead
  // there. Nothing is heard through it.
  const sink = context.createGain()
  sink.gain.value = 0
  analyser.connect(sink)
  sink.connect(context.destination)
  input.connect(analyser)

  // Played out: an element through its route, kept for good; anything else through a gain of its own, so that
  // dispose() cuts only this link and none the host made.
  let monitor: GainNode | null = null
  const elementRoute = element ? elementRoutes.get(element)! : null
  if (elementRoute) {
    if (options.monitor !== false && !elementRoute.monitored) {
      elementRoute.source.connect(context.destination)
      elementRoute.monitored = true
    }
  }
  else if (options.monitor === true) {
    monitor = context.createGain()
    input.connect(monitor)
    monitor.connect(context.destination)
  }

  let resumeTriedAt = Number.NEGATIVE_INFINITY
  function tryResume(): void {
    if (!resumable || context.state !== 'suspended') return
    const now = Date.now()
    if (now - resumeTriedAt < RESUME_RETRY_MS) return
    resumeTriedAt = now
    void context.resume().catch(() => {})
  }
  const onPlay = (): void => {
    resumeTriedAt = Number.NEGATIVE_INFINITY
    tryResume()
  }
  if (element && resumable) element.addEventListener('play', onPlay)
  tryResume()

  const samples = new Float32Array(analyser.fftSize)
  let state: VoiceState | undefined
  let latest: VoiceAnalysis | undefined
  let readAt = Number.NaN
  let disposed = false

  function update(): SpeechArticulation {
    if (!disposed && context.state === 'suspended') tryResume()
    if (disposed || context.state !== 'running') {
      // Held or gone: the mouth shuts rather than freezing mid-syllable; the gain keeps what it learned.
      state = state && { ...restingVoiceState(), peak: state.peak, speaker: state.speaker }
      latest = undefined
      readAt = Number.NaN
      return { energy: 0, viseme: 'rest', amount: 0 }
    }
    const now = context.currentTime
    if (latest && Math.abs(now - readAt) < SAME_MOMENT_SECONDS) return latest.articulation
    // The first read after a start or a hold counts as one animation frame's worth.
    const seconds = Number.isFinite(readAt) ? Math.max(0, now - readAt) : FIRST_READ_SECONDS
    readAt = now
    analyser.getFloatTimeDomainData(samples)
    latest = analyzeVoiceFrame({ samples, sampleRate: context.sampleRate, seconds }, state, options)
    state = latest.state
    return latest.articulation
  }

  return {
    context,
    read: () => disposed ? { ...RESTING_MOUTH } : articulationDriverPatch(update()),
    articulation: () => update(),
    // Nothing to resume once disposed (a context made here is closed then, and would refuse).
    resume: () => disposed ? Promise.resolve() : context.resume(),
    forgetSpeaker() {
      if (state) state = forgetSpeaker(state)
    },
    dispose() {
      if (disposed) return
      disposed = true
      if (element && resumable) element.removeEventListener('play', onPlay)
      if (ownsInput) {
        input.disconnect()
      }
      else {
        try {
          input.disconnect(analyser)
          if (monitor) input.disconnect(monitor)
        }
        catch {}
      }
      monitor?.disconnect()
      analyser.disconnect()
      sink.disconnect()
      if (owned && !element) void context.close().catch(() => {})
    },
  }
}

/**
 * About 43 ms of audio, a power of two: 2048 samples at 44.1 or 48 kHz, 512 (32 ms) at 16 kHz. The reading takes the
 * most samples, a power of two, within 50 ms, so a longer buffer would add nothing.
 */
function analyserSize(sampleRate: number): number {
  return Math.min(32768, Math.max(256, 2 ** Math.round(Math.log2(sampleRate * 0.043))))
}

// Told apart by shape rather than instanceof, so a source from another frame's realm is recognised too.
function isAudioNode(source: VoiceSource): source is AudioNode {
  return typeof (source as AudioNode).connect === 'function' && 'context' in source
}

function isMediaElement(source: VoiceSource): source is HTMLMediaElement {
  return typeof (source as HTMLMediaElement).canPlayType === 'function'
}

/** An AudioContext, not an OfflineAudioContext: only a live one plays what is being listened to. */
function isLiveContext(context: BaseAudioContext): boolean {
  return typeof (context as AudioContext).close === 'function' && typeof (context as AudioContext).resume === 'function'
}
