import type { Anime25DDrawClip } from '../package/drawing'
import type { OwnEye, OwnFace, OwnMouth } from '../package/ownFace'
import type { Anime25DPlaybackLayer } from '../package/types'

// An own face drawn by formulas: eyes 100 wide and 60 high about (±80, 0), a mouth 60 wide at (0, 100).

const SAMPLES = 33
const across = (f: (u: number) => number) => Array.from({ length: SAMPLES }, (_, i) => f(2 * i / (SAMPLES - 1) - 1))

export function ownEye(side: 'L' | 'R', two = false): OwnEye {
  const cx = side === 'L' ? -80 : 80
  const span = { x0: cx - 50, x1: cx + 50 }
  return {
    lash: [`eyelash-${side}`],
    white: [`eyewhite-${side}`],
    ...(two ? { shut: [`eye-close-${side}`] } : {}),
    smile: [`eye-smile-${side}`],
    open: { ...span, y: across(u => -30 + 25 * u * u) },
    shutLine: { ...span, y: across(u => 12 - 8 * u * u) },
    smileLine: { x0: cx - 44, x1: cx + 44, y: across(u => -8 + 18 * u * u) },
    lower: { ...span, y: across(u => 30 - 30 * u * u) },
    lashWidth: 8,
    lineWidth: 6,
  }
}

export function ownMouth(): OwnMouth {
  return {
    closed: ['mouth-close'],
    rest: { x0: -30, x1: 30, y: across(u => 102 - 4 * u * u) },
    fill: 'mouth-own-fill',
    line: 'mouth-own-line',
    tongue: 'mouth-own-tongue',
    teeth: 'mouth-own-teeth',
    lineWidth: 1.5,
    ah: { x0: -32, x1: 32, upper: across(u => 92 + 3 * u * u), lower: across(u => 142 - 45 * u * u), teeth: 0.2, tongue: 0.45 },
    ee: { x0: -40, x1: 40, upper: across(u => 95 + 2 * u * u), lower: across(u => 117 - 18 * u * u), teeth: 0.5, tongue: 0.3 },
    talk: { open: [32, 24], wide: [54, 16], round: [26, 30], narrow: [36, 12] },
  }
}

export const ownFace = (two = false): OwnFace => ({ version: 1, eyes: { L: ownEye('L', two), R: ownEye('R', two) }, mouth: ownMouth() })

/** What cuts its tongue and its teeth. */
export const OWN_CLIPS: Anime25DDrawClip[] = [{ layers: ['mouth-own-tongue', 'mouth-own-teeth'], inside: ['mouth-own-fill'] }]

/** The layers it names, over nothing. */
export function ownLayers(two = false): Anime25DPlaybackLayer[] {
  const layer = (name: string, role: string, fade: string, side: 'L' | 'R' | null = null, box = [0, 0, 10, 10]) =>
    ({ name, role, fade, side, group: 'head', z: 0, depth: 1, phys: null, x: box[0], y: box[1], w: box[2], h: box[3], atlas: { x: 0, y: 0, w: 0.5, h: 0.5 }, strands: [] }) as unknown as Anime25DPlaybackLayer
  const eye = (side: 'L' | 'R') => {
    const x = side === 'L' ? -135 : 25
    return [
      layer(`eyewhite-${side}`, 'eyewhite', 'eyeOpen', side, [x, -36, 110, 72]),
      layer(`irides-${side}`, 'irides', 'eyeOpen', side, [x + 35, -26, 40, 52]),
      layer(`eyelash-${side}`, 'eyelash', 'eyeOpen', side, [x, -45, 110, 85]),
      ...(two ? [layer(`eye-close-${side}`, 'eye-close', 'eyeClose', side, [x, -5, 110, 25])] : []),
      layer(`eye-smile-${side}`, 'eye-close', 'eyeClose', side, [x, -20, 110, 35]),
    ]
  }
  return [
    layer('mouth-close', 'mouth-close', 'mouthClose', null, [-34, 94, 68, 12]),
    ...['fill', 'tongue', 'teeth', 'line'].map(part => layer(`mouth-own-${part}`, 'mouth-open', 'mouthOpen', null, [-36, 88, 72, 58])),
    ...eye('L'),
    ...eye('R'),
  ]
}

export const EYE_ANCHOR = {
  L: { x0: -130, x1: -30, y0: -30, y1: 30, icx: -80, icy: 0, closeY: 12 },
  R: { x0: 30, x1: 130, y0: -30, y1: 30, icx: 80, icy: 0, closeY: 12 },
}
