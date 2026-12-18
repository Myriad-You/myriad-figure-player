// A mouth read from a voice, for a host that has audio but no text: from the sound alone, how far the mouth opens
// and which way it is shaped, as the driver values a FigurePlayer takes (jaw, mouthWide, mouthRound, mouthNarrow,
// mouthSeal, talking). It only listens and computes: nothing here holds or moves a player, and the player never
// listens to audio itself. Each frame the host calls `player.set(mouth.read())`.
//
// createVoiceMouth listens on Web Audio; analyzeVoiceFrame is the pure reading under it (a frame of PCM in, an
// articulation out), for a worker, a test, or audio from elsewhere; articulationDriverPatch maps an articulation to
// the driver values the same way Myriad's text-driven mouth does. Unstable: names and shapes here may change in any
// release before 1.0.

export type { VoiceAnalysis, VoiceAnalysisOptions, VoiceFeatures, VoiceFrame, VoiceShape, VoiceState } from './voice/analysis'
export { analyzeVoiceFrame, forgetSpeaker, restingVoiceState } from './voice/analysis'
export type { SpeechArticulation, SpeechViseme, VoiceMouthPatch } from './voice/articulation'
export { articulationDriverPatch, RESTING_MOUTH, VISEME_JAW } from './voice/articulation'
export type { SpeakerSpread } from './voice/vowels'
export type { VoiceAudioContext, VoiceMouth, VoiceMouthOptions, VoiceSource } from './voice/webAudio'
export { createVoiceMouth } from './voice/webAudio'
