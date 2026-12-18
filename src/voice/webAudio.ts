import type { VoiceAnalysis, VoiceAnalysisOptions, VoiceState } from './analysis'
import type { SpeechArticulation, VoiceMouthPatch } from './articulation'
import { analyzeVoiceFrame, restingVoiceState } from './analysis'
import { articulationDriverPatch, RESTING_MOUTH } from './articulation'

// The voice reading on Web Audio: an AnalyserNode taps the source, and each read() takes its newest samples through
// analyzeVoiceFrame. It only listens. It never touches a player; the host passes what read() gives to
// player.set() itself, each frame, and is free to change it first.

/** What a mouth can listen to: a stream (a microphone, a call), a media element, or a node already in a graph. */
export type VoiceSource = MediaStream | HTMLMediaElement | AudioNode

export interface VoiceMouthOptions extends VoiceAnalysisOptions {
  /**
   * The context to listen in. Default: the source node's own for an AudioNode, otherwise a new one, made here and
   * closed by dispose(). A context made outside a user gesture may start suspended; then pass one, or resume it.
   */
  context?: AudioContext
  /**
   * Whether the source is also played out through the context's destination. Default true for an HTMLMediaElement
   * (once a context takes an element's sound, the element itself goes silent, so it is routed back out to be
   * heard), false for a MediaStream (a microphone played back would echo) and for an AudioNode (the host has routed
   * it already).
   */
  monitor?: boolean
}

export interface VoiceMouth {
  /** The mouth's driver values now, for player.set(); reads the newest audio, at most once per audio moment. */
  read: () => VoiceMouthPatch
  /** The articulation read() turns into those values. */
  articulation: () => SpeechArticulation
  /** The context listened in. */
  readonly context: BaseAudioContext
  /** Stops listening. Leaves the source as it was given, except an element's sound, which stays routed out. */
  dispose: () => void
}

interface ElementRoute {
  context: BaseAudioContext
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

/**
 * Listens to `source` and reads a mouth from it: each animation frame, `player.set(mouth.read())`.
 *
 * An HTMLMediaElement is heard through the context from then on: its sound is routed back out to the destination
 * unless `monitor` is false (then it plays silent), and stays so after dispose(), because a browser does not hand an
 * element's sound back. A cross-origin element without CORS (`crossOrigin` and the server's headers) reads as
 * silence. A MediaStream is not played out unless `monitor` is true, and its tracks are left running on dispose():
 * they are the host's to stop.
 */
export function createVoiceMouth(source: VoiceSource, options: VoiceMouthOptions = {}): VoiceMouth {
  const node = isAudioNode(source) ? source : null
  if (node && options.context && node.context !== options.context)
    throw new Error('createVoiceMouth: the AudioNode belongs to another context than options.context.')
  const element = !node && isMediaElement(source) ? source : null
  const route = element ? elementRoutes.get(element) : undefined
  const owned = !node && !options.context && !route
  const context: BaseAudioContext = node?.context ?? options.context ?? route?.context ?? new AudioContext()
  if (route && route.context !== context)
    throw new Error('createVoiceMouth: this media element is already heard through another AudioContext.')

  const analyser = context.createAnalyser()
  analyser.fftSize = analyserSize(context.sampleRate)
  analyser.smoothingTimeConstant = 0
  // The analyser is pulled through a silent gain to the destination: some browsers only process nodes that lead
  // there. Nothing is heard through it.
  const sink = context.createGain()
  sink.gain.value = 0
  analyser.connect(sink)
  sink.connect(context.destination)

  let input: AudioNode
  let ownsInput = false
  let monitoring = false
  if (node) {
    input = node
    monitoring = options.monitor === true
  }
  else if (element) {
    if (route) {
      input = route.source
      if (options.monitor !== false && !route.monitored) {
        route.source.connect(context.destination)
        route.monitored = true
      }
    }
    else {
      // Not a node's context here: options.context or one made here, an AudioContext either way.
      const made = (context as AudioContext).createMediaElementSource(element)
      const monitored = options.monitor !== false
      if (monitored) made.connect(context.destination)
      elementRoutes.set(element, { context, source: made, monitored, made: owned })
      input = made
    }
  }
  else {
    input = (context as AudioContext).createMediaStreamSource(source as MediaStream)
    ownsInput = true
    monitoring = options.monitor === true
  }
  input.connect(analyser)
  if (monitoring) input.connect(context.destination)
  if ((owned || route?.made) && context.state === 'suspended') void (context as AudioContext).resume().catch(() => {})

  const samples = new Float32Array(analyser.fftSize)
  let state: VoiceState | undefined
  let latest: VoiceAnalysis | undefined
  let readAt = Number.NaN
  let disposed = false

  function update(): SpeechArticulation {
    if (disposed || context.state !== 'running') {
      // Held or gone: the mouth shuts rather than freezing mid-syllable; the gain keeps what it learned.
      state = state && { ...restingVoiceState(), peak: state.peak }
      latest = undefined
      readAt = Number.NaN
      return { energy: 0, viseme: 'rest', amount: 0 }
    }
    const now = context.currentTime
    if (latest && Math.abs(now - readAt) < SAME_MOMENT_SECONDS) return latest.articulation
    const seconds = Number.isFinite(readAt) ? Math.max(0, now - readAt) : samples.length / context.sampleRate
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
    dispose() {
      if (disposed) return
      disposed = true
      try {
        input.disconnect(analyser)
        if (monitoring) input.disconnect(context.destination)
      }
      catch {}
      if (ownsInput) input.disconnect()
      analyser.disconnect()
      sink.disconnect()
      if (owned && !element) void (context as AudioContext).close().catch(() => {})
    },
  }
}

/** About 43 ms of audio: 2048 samples at 44.1 or 48 kHz. */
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
