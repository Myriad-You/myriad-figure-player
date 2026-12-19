import type { Anime25DDriver } from '../motion/driver'

/**
 * Drawn eyes that take the place of her own (squeezed shut, crying, dizzy
 * spirals, silly circles) are swapped in while her eye is shut, the way a
 * hand-drawn cut does it, never faded over it: two half-seen pairs of eyes
 * on one face read as a double exposure.
 *
 * On the way in her own eye closes over the first part of the change; the
 * drawn one comes in over the next part, the closed lid giving way to it.
 * Going back is the same, reversed.
 */
export type Anime25DEyeTakeoverDriver = Pick<
  Anime25DDriver,
  'eyeDizzy' | 'eyeCry' | 'eyeSqueeze' | 'silly' | 'maniac'
>

/** By this share of the change her own eye is shut. */
const SHUT_BY = 0.4
/** The drawn eye comes in over this short span after it: a swap, not a fade. */
const REVEAL_OVER = 0.12

/**
 * How far a drawn eye has taken hers: the largest of them. The silly eyes give
 * way to a maniac face (which keeps her own eyes), so they take hers only as
 * far as it lets them.
 */
export function eyeTakeover(driver: Readonly<Partial<Anime25DEyeTakeoverDriver>>): number {
  return Math.max(
    finiteShare(driver.eyeDizzy),
    finiteShare(driver.eyeCry),
    finiteShare(driver.eyeSqueeze),
    finiteShare(driver.silly) * (1 - smoothstep(finiteShare(driver.maniac))),
  )
}

/** How open her own eye may be at `takeover`: shut before anything else is shown. */
export function eyeTakeoverOpenLimit(takeover: number): number {
  return 1 - smoothstep(takeover / SHUT_BY)
}

/** How much of a drawn eye at `amount` is shown: only once her own is shut. */
export function eyeTakeoverShown(amount: number): number {
  return smoothstep((amount - SHUT_BY) / REVEAL_OVER)
}

function finiteShare(value: number | undefined): number {
  return value !== undefined && Number.isFinite(value) ? Math.max(0, Math.min(1, value)) : 0
}

function smoothstep(value: number): number {
  const bounded = Math.max(0, Math.min(1, value))
  return bounded * bounded * (3 - 2 * bounded)
}
