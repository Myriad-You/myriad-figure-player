// The rules of scripts/quality-record.ts that are plain arithmetic, kept apart from the page and the browser so they
// are tested as they are used (scripts/quality.test.ts).

import still from './quality-still.json'

/**
 * When what hangs has stopped, one rule for the recorder and the measuring (scripts/quality-still.json):
 *
 * - The recorder (scripts/quality-record.page.ts) calls the figure still when no coordinate of any vertex of any layer
 *   ranged over more than `recordPx` frame pixels within the last `seconds`.
 * - scripts/quality-measure.py (at_rest) calls a tip at rest at the end of a hold when, over the same last `seconds`
 *   (counted in seconds, whatever the frame rate), its range is within `settledPx`, and the recorder called the hold's
 *   end still (`held.still`; a hold that reached the --settle cap still moving is not at rest for any tip).
 *
 * A tip is a weighted mean of vertices (weights ≥ 0, summing to 1), so it ranges no further than the furthest of
 * them: whatever the recorder calls still the measuring calls at rest (`recordPx` is half `settledPx` besides). Before, the recorder looked at half a second only: a tip creeping 0.03 px a frame and then,
 * over the last half second, 0.015 px a frame was still to it, and still moving (0.6 px) to the measuring.
 */
export const STILL_PX: number = still.recordPx
export const STILL_SECONDS: number = still.seconds

/** The furthest any one coordinate ranges over `history` (each the same vertices, x and y interleaved). */
export function largestMove(history: readonly Float32Array[]): number {
  const first = history[0]
  if (!first) return 0
  let most = 0
  for (let i = 0; i < first.length; i++) {
    let lo = first[i]!
    let hi = lo
    for (let h = 1; h < history.length; h++) {
      const v = history[h]![i]!
      if (v < lo) lo = v
      else if (v > hi) hi = v
    }
    if (hi - lo > most) most = hi - lo
  }
  return most
}

/**
 * Where a layer is seen in the picture, one byte per pixel (255 seen, 0 not): among the pixels it draws when drawn
 * `alone` (alpha ≥ 8), those where the `whole` picture differs from the picture drawn `without` it. All three are
 * straight RGBA of the same size.
 *
 * Not by colour: an ear under a cheek of the same skin colour is the picture's colour everywhere and seen nowhere.
 * Hiding a layer may change the picture elsewhere too (what follows it goes with it, what it masked is unmasked),
 * hence only among its own pixels.
 */
export function seenMask(whole: Uint8Array, without: Uint8Array, alone: Uint8Array): Uint8Array {
  const seen = new Uint8Array(alone.length / 4)
  for (let p = 0, at = 0; p < seen.length; p++, at += 4) {
    if (alone[at + 3]! < 8) continue
    if (whole[at] !== without[at] || whole[at + 1] !== without[at + 1] || whole[at + 2] !== without[at + 2] || whole[at + 3] !== without[at + 3]) seen[p] = 255
  }
  return seen
}

/** What a recording was made of and with: written into its clip.json, and what `--resume` holds a folder to. */
export interface RecordingStamp {
  /** The player's commit, and whether its tree had changes not committed (then the commit does not say what drew it). */
  player: { commit: string | null, dirty: boolean }
  /** SHA-256 of the package's manifest.json and atlas.png. */
  package: { manifest: string, atlas: string }
  /** What frames the picture, and what is saved of it. */
  options: { size: number, head: number, frame: string, fps: number, solo: boolean, software: boolean, keysOnly: boolean }
}

/**
 * Why the recording whose clip.json is `before` is not the recording `stamp` and `clip` would make now (so it has to
 * be made again), or null when it is: the same clip, of the same package, drawn by the same committed player, framed
 * and saved the same.
 */
export function staleReason(before: unknown, stamp: RecordingStamp, clip: unknown): string | null {
  const old = before as { recorded?: RecordingStamp, clip?: unknown } | null
  if (!old?.recorded) return 'it does not say what recorded it'
  const was = old.recorded
  if (!was.player.commit || !stamp.player.commit) return 'the player\'s commit is not known'
  if (was.player.dirty || stamp.player.dirty) return 'the player had changes not committed'
  if (was.player.commit !== stamp.player.commit) return `the player was at ${was.player.commit.slice(0, 7)}, and is at ${stamp.player.commit.slice(0, 7)}`
  if (was.package.manifest !== stamp.package.manifest || was.package.atlas !== stamp.package.atlas) return 'the package has changed'
  if (JSON.stringify(was.options) !== JSON.stringify(stamp.options)) return 'it was framed or saved otherwise'
  if (JSON.stringify(old.clip) !== JSON.stringify(clip)) return 'the clip has changed'
  return null
}
