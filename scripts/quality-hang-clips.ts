// The clips a change to how hair and hanging things swing is measured and shown with, besides the recorder's own
// (scripts/quality-record.ts): kept apart from them so that neither list has to change for the other.
//
//   stop-long, stop-roll-long   the recorder's sudden stops, each held 4.5 s: long enough for what swings longest to
//                               be still before the hold ends, so that when it settles is read and not cut short
//   sway, sway-body             the head, then the body, turned to and fro at an ordinary pace (2.4 s there and back)
//   air                         nothing but idle air and breath
//   demo                        what a change is shown with: to and fro twice, a sudden stop held 2 s, a tilt each way

import type { Clip } from './quality-record.page'
import type { Pose } from './quality-stage.page'
import { CLIPS, POSES } from './quality-record'

/** From rest to `a`, then to `b` and back to `a` `trips` times (2.4 s a round trip, eased), ending at `b`. */
function toAndFro(a: Pose, b: Pose, trips: number): Clip['segments'] {
  const segments: Clip['segments'] = [{ to: a, ease: 0.6, hold: 0 }]
  for (let i = 0; i < trips; i++) {
    segments.push({ to: b, ease: 1.2, hold: 0 })
    if (i < trips - 1) segments.push({ to: a, ease: 1.2, hold: 0 })
  }
  return segments
}

/** A pose jumped to in 0.2 s and held, then the front again the same way. */
function stopped(name: string, to: Pose, key: string, hold: number): Clip {
  return { name, segments: [{ to: {}, ease: 0, hold: 0.5, key: 'front' }, { to, ease: 0.2, hold, linear: true, key }, { to: {}, ease: 0.2, hold, linear: true, key: 'front2' }] }
}

export const HANG_CLIPS: readonly Clip[] = [
  stopped('stop-long', POSES.L, 'left', 4.5),
  stopped('stop-roll-long', { headRoll: 1 }, 'roll-pos', 4.5),
  { name: 'sway', segments: [{ to: {}, ease: 0, hold: 0.4, key: 'front' }, ...toAndFro({ headYaw: -0.7 }, { headYaw: 0.7 }, 2), { to: {}, ease: 0.6, hold: 1.2, key: 'front2' }] },
  { name: 'sway-body', segments: [{ to: {}, ease: 0, hold: 0.4, key: 'front' }, ...toAndFro({ bodyLean: -0.6, torsoTurn: -0.6 }, { bodyLean: 0.6, torsoTurn: 0.6 }, 2), { to: {}, ease: 0.6, hold: 1.2, key: 'front2' }] },
  { name: 'air', segments: [{ to: { hairWind: true, breathing: true, torsoBreath: true }, ease: 0, hold: 8, key: 'front' }] },
  {
    name: 'demo',
    segments: [
      { to: {}, ease: 0, hold: 0.4, key: 'front' },
      ...toAndFro({ headYaw: -0.7 }, { headYaw: 0.7 }, 2),
      { to: {}, ease: 0.6, hold: 0.6, key: 'front2' },
      { to: POSES.L, ease: 0.2, hold: 2, linear: true, key: 'left' },
      { to: {}, ease: 0.6, hold: 0.6, key: 'front3' },
      // About 15° (the tilt a performance reaches), each way.
      { to: { headRoll: 0.85 }, ease: 0.6, hold: 1.2, key: 'roll-pos' },
      { to: { headRoll: -0.85 }, ease: 1.2, hold: 1.2, key: 'roll-neg' },
      { to: {}, ease: 0.6, hold: 0.8, key: 'front4' },
    ],
  },
]

/** The recorder's clips and these. */
export const ALL_CLIPS: readonly Clip[] = [...CLIPS, ...HANG_CLIPS]
