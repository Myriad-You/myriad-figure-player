// The figure's light (docs/light.md): a rim on the outline toward the light, a faint glow outside it, a grade of the
// whole figure and an atmosphere behind it. A host or a direction asks for one (FigureLight); every port resolves it
// the same way (resolveFigureLight), eases toward it the same way (easeFigureLight), lays out the atmosphere the same
// way (figureAtmosphere) and draws each pixel by the same formula (figureLightPixel). Nothing here touches the GPU.

/** Linear-free colour, each channel 0…1, as the canvas holds it (sRGB). */
export type FigureLightColor = readonly [number, number, number]

/** The light asked for. Every part is optional; a part left out, or at strength 0, is not drawn. */
export interface FigureLight {
  /**
   * Where the light comes from, in degrees on the canvas, counter-clockwise from the right with up positive: 90 from
   * straight above, 135 (the default) from the upper left, which is where the modelled arm's shading has it.
   */
  angle?: number
  /** A rim on the outline on the side toward the light. */
  rim?: {
    /** 0…1. 0 is none. */
    strength: number
    /** How far in from the outline it reaches, as a share of the canvas height: 0.001…0.02 (default 0.004). */
    width?: number
    /** 0…1: how much of it goes all round the outline rather than only on the light's side (default 0.3). */
    wrap?: number
    color?: FigureLightColor
  }
  /** A faint glow just outside the outline. */
  glow?: {
    /** 0…1. 0 is none. */
    strength: number
    /** How far out it reaches, as a share of the canvas height: 0.002…0.05 (default 0.015). */
    radius?: number
    color?: FigureLightColor
  }
  /** The whole figure toward a colour, its lightness kept. */
  grade?: {
    /** 0…1. 0 is none. */
    amount: number
    color: FigureLightColor
  }
  /** Out-of-focus lights and drifting motes behind the figure, on the canvas. */
  atmosphere?: {
    /** 0…1: how bright the out-of-focus lights are. 0 is none. */
    bokeh?: number
    /** 0…1: how bright the motes are. 0 is none. */
    dust?: number
    /** One end of the lights' colours (default a warm gold); each light and mote is somewhere between it and `accent`. */
    color?: FigureLightColor
    /** The other end (default a violet). */
    accent?: FigureLightColor
    /** Which layout (an integer); the same seed lays them out the same everywhere. Default 1. */
    seed?: number
  }
}

/** A FigureLight with every value in range and every default filled in: what a port draws from. */
export interface ResolvedFigureLight {
  /** The way toward the light on the canvas, a unit vector with y down (canvas pixels). */
  towardX: number
  towardY: number
  rimStrength: number
  rimWidth: number
  rimWrap: number
  rimColor: [number, number, number]
  glowStrength: number
  glowRadius: number
  glowColor: [number, number, number]
  gradeAmount: number
  gradeColor: [number, number, number]
  bokeh: number
  dust: number
  atmosphereColor: [number, number, number]
  atmosphereAccent: [number, number, number]
  seed: number
}

export const FIGURE_LIGHT_DEFAULT_ANGLE = 135
const WARM_WHITE: FigureLightColor = [1, 0.96, 0.9]
const GOLD: FigureLightColor = [1, 0.75, 0.4]
const VIOLET: FigureLightColor = [0.72, 0.58, 1]

/**
 * Lights a direction can pick from: plain to see on a card, the outline lit from the upper left. Away from the
 * outline only `warm` and `cool` change the figure, by their grade. `atmosphere` is `backlight` with lights and motes
 * behind her.
 */
export const FIGURE_LIGHT_PRESETS = {
  backlight: {
    rim: { strength: 0.8, width: 0.008, wrap: 0.35, color: WARM_WHITE },
    glow: { strength: 0.3, radius: 0.03, color: WARM_WHITE },
  },
  warm: {
    rim: { strength: 0.8, width: 0.008, wrap: 0.35, color: [1, 0.9, 0.75] },
    glow: { strength: 0.3, radius: 0.03, color: [1, 0.85, 0.65] },
    grade: { amount: 0.3, color: [1, 0.9, 0.76] },
  },
  cool: {
    rim: { strength: 0.8, width: 0.008, wrap: 0.35, color: [0.8, 0.9, 1] },
    glow: { strength: 0.3, radius: 0.03, color: [0.7, 0.85, 1] },
    grade: { amount: 0.3, color: [0.8, 0.88, 1] },
  },
  atmosphere: {
    rim: { strength: 0.8, width: 0.008, wrap: 0.35, color: WARM_WHITE },
    glow: { strength: 0.3, radius: 0.03, color: WARM_WHITE },
    atmosphere: { bokeh: 0.8, dust: 0.8, color: GOLD, accent: VIOLET, seed: 1 },
  },
} as const satisfies Record<string, FigureLight>

export type FigureLightPreset = keyof typeof FIGURE_LIGHT_PRESETS

function clamp(value: unknown, low: number, high: number, fallback: number): number {
  return typeof value === 'number' && Number.isFinite(value) ? Math.min(high, Math.max(low, value)) : fallback
}

function color(value: unknown, fallback: FigureLightColor): [number, number, number] {
  if (!Array.isArray(value) || value.length !== 3) return [fallback[0], fallback[1], fallback[2]]
  return [clamp(value[0], 0, 1, fallback[0]), clamp(value[1], 0, 1, fallback[1]), clamp(value[2], 0, 1, fallback[2])]
}

function part(value: unknown): Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value) ? value as Record<string, unknown> : {}
}

/** The light asked for, in range with its defaults; null or nothing asked is all off. Never throws. */
export function resolveFigureLight(light: FigureLight | null | undefined): ResolvedFigureLight {
  const asked = part(light)
  const angle = clamp(asked.angle, -1e6, 1e6, FIGURE_LIGHT_DEFAULT_ANGLE) * Math.PI / 180
  const rim = part(asked.rim)
  const glow = part(asked.glow)
  const grade = part(asked.grade)
  const atmosphere = part(asked.atmosphere)
  return {
    towardX: round(Math.cos(angle)),
    towardY: round(-Math.sin(angle)),
    rimStrength: clamp(rim.strength, 0, 1, 0),
    rimWidth: clamp(rim.width, 0.001, 0.02, 0.004),
    rimWrap: clamp(rim.wrap, 0, 1, 0.3),
    rimColor: color(rim.color, WARM_WHITE),
    glowStrength: clamp(glow.strength, 0, 1, 0),
    glowRadius: clamp(glow.radius, 0.002, 0.05, 0.015),
    glowColor: color(glow.color, WARM_WHITE),
    gradeAmount: clamp(grade.amount, 0, 1, 0),
    gradeColor: color(grade.color, [1, 1, 1]),
    bokeh: clamp(atmosphere.bokeh, 0, 1, 0),
    dust: clamp(atmosphere.dust, 0, 1, 0),
    atmosphereColor: color(atmosphere.color, GOLD),
    atmosphereAccent: color(atmosphere.accent, VIOLET),
    seed: Math.trunc(clamp(atmosphere.seed, -2147483648, 2147483647, 1)),
  }
}

// Exact zeros and ones for the axis-aligned angles, so every port gets the same vector at 90, 180, …
function round(value: number): number {
  return Math.abs(value) < 1e-12 ? 0 : value
}

/** Whether nothing of `light` would be drawn. */
export function figureLightIsOff(light: Readonly<ResolvedFigureLight>): boolean {
  return light.rimStrength === 0 && light.glowStrength === 0 && light.gradeAmount === 0 && light.bokeh === 0 && light.dust === 0
}

/** Seconds for a change of light to come 63% of the way. */
export const FIGURE_LIGHT_EASE_SECONDS = 1.2
/** Strengths this close to 0 on their way out count as 0, so an eased-out light is off. */
const OFF_BELOW = 1e-3

/**
 * `current` moved toward `target` over `seconds` (clamped to 0…0.1), in place: strengths, sizes and colours
 * exponentially, the way toward the light along the shorter arc. A part switching on takes its target's size and
 * colour at once; a part fading out keeps its own, and a light fading out all the way keeps its direction, so it only
 * dims. The layout's seed goes with the atmosphere's colours.
 */
export function easeFigureLight(current: ResolvedFigureLight, target: Readonly<ResolvedFigureLight>, seconds: number): void {
  const dt = Math.min(0.1, Math.max(0, Number.isFinite(seconds) ? seconds : 0))
  const share = -Math.expm1(-dt / FIGURE_LIGHT_EASE_SECONDS)
  const toward = (from: number, to: number) => from + (to - from) * share
  const fade = (from: number, to: number) => {
    const next = toward(from, to)
    return to === 0 && next < OFF_BELOW ? 0 : next
  }
  const settle = (now: number, asked: number, from: number, to: number) => now === 0 ? to : asked === 0 ? from : toward(from, to)
  const blend = (now: number, asked: number, from: number[], to: readonly number[]) => {
    for (let i = 0; i < 3; i += 1) from[i] = settle(now, asked, from[i]!, to[i]!)
  }
  const angle = Math.atan2(current.towardY, current.towardX)
  const wanted = Math.atan2(target.towardY, target.towardX)
  if (figureLightIsOff(current) || !figureLightIsOff(target)) {
    let turn = wanted - angle
    turn -= Math.round(turn / (2 * Math.PI)) * 2 * Math.PI
    const next = figureLightIsOff(current) ? wanted : angle + turn * share
    current.towardX = round(Math.cos(next))
    current.towardY = round(Math.sin(next))
  }
  current.rimWidth = settle(current.rimStrength, target.rimStrength, current.rimWidth, target.rimWidth)
  current.rimWrap = settle(current.rimStrength, target.rimStrength, current.rimWrap, target.rimWrap)
  blend(current.rimStrength, target.rimStrength, current.rimColor, target.rimColor)
  current.glowRadius = settle(current.glowStrength, target.glowStrength, current.glowRadius, target.glowRadius)
  blend(current.glowStrength, target.glowStrength, current.glowColor, target.glowColor)
  blend(current.gradeAmount, target.gradeAmount, current.gradeColor, target.gradeColor)
  const atmosphereNow = Math.max(current.bokeh, current.dust)
  const atmosphereAsked = Math.max(target.bokeh, target.dust)
  blend(atmosphereNow, atmosphereAsked, current.atmosphereColor, target.atmosphereColor)
  blend(atmosphereNow, atmosphereAsked, current.atmosphereAccent, target.atmosphereAccent)
  current.rimStrength = fade(current.rimStrength, target.rimStrength)
  current.glowStrength = fade(current.glowStrength, target.glowStrength)
  current.gradeAmount = fade(current.gradeAmount, target.gradeAmount)
  current.bokeh = fade(current.bokeh, target.bokeh)
  current.dust = fade(current.dust, target.dust)
  // Like the atmosphere's colours: the layout stays while it fades out, so its lights only dim.
  if (atmosphereNow === 0 || atmosphereAsked > 0) current.seed = target.seed
}

/** How many out-of-focus lights and motes the atmosphere has. */
export const FIGURE_BOKEH_COUNT = 6
export const FIGURE_DUST_COUNT = 24
/** The most a light or a mote covers at its centre, at full strength and brightness. */
export const FIGURE_BOKEH_PEAK = 0.7
export const FIGURE_DUST_PEAK = 1

/**
 * One light or mote at a moment: its centre (x, y) as a share of the canvas width and height, its radius as a share
 * of the canvas height, how bright it is, 0…1 (before the atmosphere's own strength), and where its colour lies
 * between the atmosphere's `color` (0) and `accent` (1).
 */
export interface FigureAtmosphereSpot {
  x: number
  y: number
  radius: number
  alpha: number
  hue: number
}

/** mulberry32: the same 32-bit stream in every port. */
export function figureLightRandom(seed: number): () => number {
  let state = seed | 0
  return () => {
    state = (state + 0x6D2B79F5) | 0
    let t = Math.imul(state ^ (state >>> 15), 1 | state)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

/** `value` wrapped into −margin…1 + margin, so a spot leaves wholly past one edge before it comes in at the other. */
function wrapPast(value: number, margin: number): number {
  const span = 1 + 2 * margin
  const t = (value + margin) / span
  return (t - Math.floor(t)) * span - margin
}

/**
 * The atmosphere at `time` seconds: FIGURE_BOKEH_COUNT lights, then FIGURE_DUST_COUNT motes. Each drifts slowly up
 * and sideways, wrapping round the canvas once wholly past its edge (across, for a canvas up to twice as tall as wide),
 * and breathes. The lights keep to the sides and the
 * upper part, where the figure covers least; a few are bright, the rest fainter. Drawn behind the figure, so nothing
 * of it lies over her.
 */
export function figureAtmosphere(seed: number, time: number): { bokeh: FigureAtmosphereSpot[], dust: FigureAtmosphereSpot[] } {
  const random = figureLightRandom(seed)
  const t = Number.isFinite(time) ? time : 0
  const bokeh: FigureAtmosphereSpot[] = []
  for (let i = 0; i < FIGURE_BOKEH_COUNT; i += 1) {
    const side = random() < 0.5 ? random() * 0.3 : 0.7 + random() * 0.3
    const height = random() * 0.55
    const drift = 0.003 + random() * 0.004
    const sway = random() * Math.PI * 2
    const breath = 0.05 + random() * 0.07
    const radius = 0.04 + random() * 0.06
    const bright = 0.3 + 0.7 * random() ** 2
    const hue = random()
    bokeh.push({
      x: wrapPast(side + 0.015 * Math.sin(t * 0.11 + sway), 2 * radius),
      y: wrapPast(height - t * drift, radius),
      radius,
      alpha: bright * (0.75 + 0.25 * Math.sin(t * breath * Math.PI * 2 + sway)),
      hue,
    })
  }
  const dust: FigureAtmosphereSpot[] = []
  for (let i = 0; i < FIGURE_DUST_COUNT; i += 1) {
    const x = random()
    const y = random()
    const rise = 0.008 + random() * 0.012
    const sway = random() * Math.PI * 2
    const twinkle = 0.15 + random() * 0.35
    const radius = 0.0025 + random() * 0.0025
    const hue = random()
    dust.push({
      x: wrapPast(x + 0.02 * Math.sin(t * 0.23 + sway), 2 * radius),
      y: wrapPast(y - t * rise, radius),
      radius,
      alpha: 0.5 + 0.5 * Math.sin(t * twinkle * Math.PI * 2 + sway),
      hue,
    })
  }
  return { bokeh, dust }
}

/** Rec. 709 weights: what "lightness kept" means for the grade. */
export const FIGURE_LIGHT_LUMA: readonly [number, number, number] = [0.2126, 0.7152, 0.0722]

/** What one pixel's lighting reads. Alphas are coverage, 0…1; colours premultiplied, as the canvas holds them. */
export interface FigureLightSample {
  /** The figure as drawn at the pixel. */
  figure: readonly [number, number, number, number]
  /** The figure's coverage blurred over the rim's width, a rim's width toward the light from the pixel. */
  toward: number
  /** The figure's coverage blurred over the rim's width, at the pixel. */
  near: number
  /** The figure's coverage blurred over the glow's radius, at the pixel. */
  far: number
  /** The figure's coverage blurred widely (mip level 6 of the reference player's copy), at the pixel. */
  wide: number
  /** The atmosphere at the pixel, premultiplied. */
  behind: readonly [number, number, number, number]
}

/**
 * The lit pixel, premultiplied: the figure graded and rimmed, over the glow, over the atmosphere. The shaders in
 * every port compute exactly this; docs/light.md writes it out and the conformance cases hold it.
 */
export function figureLightPixel(light: Readonly<ResolvedFigureLight>, sample: Readonly<FigureLightSample>): [number, number, number, number] {
  const [r, g, b, a] = sample.figure
  const straight = a > 0 ? [r / a, g / a, b / a] : [0, 0, 0]
  const luma = (c: readonly number[]) => c[0]! * FIGURE_LIGHT_LUMA[0] + c[1]! * FIGURE_LIGHT_LUMA[1] + c[2]! * FIGURE_LIGHT_LUMA[2]
  if (light.gradeAmount > 0) {
    const before = luma(straight)
    const tinted = straight.map((c, i) => c * light.gradeColor[i]!)
    const after = luma(tinted)
    const keep = after > 1e-4 ? before / after : 1
    for (let i = 0; i < 3; i += 1) straight[i] += (Math.min(1, tinted[i]! * keep) - straight[i]!) * light.gradeAmount
  }
  if (light.rimStrength > 0) {
    const facing = 1 - sample.toward
    const around = Math.min(1, Math.max(0, 2 * (1 - sample.near)))
    const rim = light.rimStrength * (facing + (around - facing) * light.rimWrap)
    for (let i = 0; i < 3; i += 1) straight[i] = 1 - (1 - straight[i]!) * (1 - light.rimColor[i]! * rim)
  }
  const glow = light.glowStrength * sample.far * (1 - a)
  // The atmosphere keeps its distance from the outline.
  const under = (1 - glow) * (1 - Math.min(1, 2 * sample.wide))
  const out: [number, number, number, number] = [0, 0, 0, 0]
  for (let i = 0; i < 3; i += 1) {
    const behind = light.glowColor[i]! * glow + sample.behind[i]! * under
    out[i] = straight[i]! * a + behind * (1 - a)
  }
  out[3] = a + (glow + sample.behind[3] * under) * (1 - a)
  return out
}

/**
 * The atmosphere at a point, premultiplied: (x, y) and the spots in one frame of pixels, `height` that frame's
 * height. Each light is a soft disc, a touch brighter toward its rim; each mote a soft dot. Each is laid over the ones
 * before it (the lights in order, then the motes), in its own colour between the atmosphere's `color` and `accent`.
 */
export function figureAtmosphereBehind(
  light: Readonly<ResolvedFigureLight>,
  atmosphere: ReturnType<typeof figureAtmosphere>,
  x: number,
  y: number,
  width: number,
  height: number,
): [number, number, number, number] {
  const smooth = (low: number, high: number, v: number) => {
    const t = Math.min(1, Math.max(0, (v - low) / (high - low)))
    return t * t * (3 - 2 * t)
  }
  const out: [number, number, number, number] = [0, 0, 0, 0]
  const over = (spot: FigureAtmosphereSpot, a: number) => {
    for (let i = 0; i < 3; i += 1) {
      const c = light.atmosphereColor[i]! + (light.atmosphereAccent[i]! - light.atmosphereColor[i]!) * spot.hue
      out[i] = c * a + out[i]! * (1 - a)
    }
    out[3] = a + out[3] * (1 - a)
  }
  const distance = (spot: FigureAtmosphereSpot) => Math.hypot(x - spot.x * width, y - spot.y * height) / (spot.radius * height)
  if (light.bokeh > 0) {
    for (const spot of atmosphere.bokeh) {
      const d = distance(spot)
      over(spot, spot.alpha * light.bokeh * FIGURE_BOKEH_PEAK * (1 - smooth(0.35, 1, d)) * (0.85 + 0.15 * smooth(0.55, 0.95, d)))
    }
  }
  if (light.dust > 0) {
    for (const spot of atmosphere.dust) over(spot, spot.alpha * light.dust * FIGURE_DUST_PEAK * (1 - smooth(0, 1, distance(spot))))
  }
  return out
}
