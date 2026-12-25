/**
 * The rate nearest `rate` that comes round a whole number of times, once at least, in `loopSeconds`; `rate` itself
 * without a loop (0). `turn` is what one time round is in the rate's own units: 1 for Hz, 2π for radians a second.
 */
export function loopRate(rate: number, loopSeconds: number, turn: number): number {
  if (!(loopSeconds > 0)) return rate
  const looped = Math.max(1, Math.round((rate * loopSeconds) / turn)) * turn / loopSeconds
  // (A loop too short or too long for its numbers is none.)
  return Number.isFinite(looped) ? looped : rate
}

/** What a host asks for as a loop, in seconds; 0 for none, and for anything that is no length of time. */
export function loopLength(seconds: number | null): number {
  return seconds !== null && Number.isFinite(seconds) && seconds > 0 ? seconds : 0
}

/** The air at `time` for what stands `phase` along it: two slow swings that never repeat together, but in a loop. */
export function breezeAt(time: number, phase: number, loopSeconds: number): number {
  return 1.8 * Math.sin(time * loopRate(0.8, loopSeconds, 2 * Math.PI) + phase) +
    Math.sin(time * loopRate(1.9, loopSeconds, 2 * Math.PI) + phase * 2.3)
}
