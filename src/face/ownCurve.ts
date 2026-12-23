import type { OwnCurve } from '../package/ownFace'

/** Steps a line is run along at: more than any own layer's mesh has columns. */
export const CURVE_STEPS = 48
/** Past its end a line goes on at this share of the slope it ends with. */
const RUN_ON = 0.6

/** A line as this frame has it: `y` at CURVE_STEPS even steps from `x0` to `x1`. */
export interface Line {
  x0: number
  x1: number
  y: Float64Array
}

export function newLine(): Line {
  return { x0: 0, x1: 1, y: new Float64Array(CURVE_STEPS + 1) }
}

/** `samples` at `t` (0 at the first, 1 at the last), straight between them and straight on past the ends. */
export function lineAt(samples: ArrayLike<number>, t: number): number {
  const last = samples.length - 1
  const at = t * last
  if (at <= 0) return samples[0]! + (samples[1]! - samples[0]!) * at * RUN_ON
  if (at >= last) return samples[last]! + (samples[last]! - samples[last - 1]!) * (at - last) * RUN_ON
  const i = Math.floor(at)
  return samples[i]! + (samples[i + 1]! - samples[i]!) * (at - i)
}

/** How far the line falls along its length at `t`, per unit of `t`. */
function fallAt(samples: ArrayLike<number>, t: number): number {
  const last = samples.length - 1
  const step = 1.5 / last
  const from = Math.max(0, Math.min(1 - 2 * step, t - step))
  return (lineAt(samples, from + 2 * step) - lineAt(samples, from)) / (2 * step)
}

/** The slope of a line `width` wide, at `t`. */
export function slopeAt(samples: ArrayLike<number>, width: number, t: number): number {
  return fallAt(samples, t) / Math.max(1, width)
}

/** How much taller a stroke along slope `from` is drawn along slope `to`, to be as thick there. */
export function strokeScale(from: number, to: number): number {
  return clamp(Math.sqrt((1 + to * to) / (1 + from * from)), 0.6, 1.7)
}

/** A package's line as a Line; `span` reads it between other ends than its own. */
export function lineOf(curve: Readonly<OwnCurve>, span: { x0: number, x1: number } = curve): Line {
  const line = newLine()
  line.x0 = span.x0
  line.x1 = span.x1
  const width = curve.x1 - curve.x0
  for (let i = 0; i <= CURVE_STEPS; i++) {
    const x = span.x0 + (span.x1 - span.x0) * i / CURVE_STEPS
    line.y[i] = lineAt(curve.y, (x - curve.x0) / width)
  }
  return line
}

export function clamp(value: number, least: number, most: number): number {
  return Math.max(least, Math.min(most, value))
}

export function smoothstep(value: number): number {
  const bounded = clamp(value, 0, 1)
  return bounded * bounded * (3 - 2 * bounded)
}

export function mix(from: number, to: number, share: number): number {
  return from + (to - from) * share
}
