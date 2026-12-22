// The figure's light (docs/light.md): a key light across the figure (its side toward the light lit, the far side in
// shade, rounded by its outline), a rim on the outline toward the light, a faint glow outside it, a grade of the whole
// figure and an atmosphere behind it. A host or a direction asks for one (FigureLight); every port resolves it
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
  /**
   * A light across the figure itself: the side toward the light brighter in `color`, the far side darker toward
   * `shadowColor`, and near the outline more so, so that hair, sleeves and limbs read as rounded. The line work stays.
   */
  key?: {
    /** 0…1: how much brighter the side toward the light. 0 is none. */
    strength?: number
    color?: FigureLightColor
    /** 0…1: how much darker the far side. 0 is none. */
    shadow?: number
    shadowColor?: FigureLightColor
    /** 0…3: how soon across the canvas it goes from shade to light (default 1.4). */
    spread?: number
    /** 0…1: how much the outline rounds it (default 0.9). */
    round?: number
    /** 0…1: how far its shading falls into flat bands, as cel painting does, rather than grading smoothly (default 0). */
    cel?: number
  }
  /**
   * Shadows the figure's parts cast on one another (hair on the face, the chin on the neck), moving with the light.
   * Drawn only with a key light and a package that carries a light atlas.
   */
  cast?: {
    /** 0…1. 0 is none. */
    strength: number
    /** How far a shadow reaches, as a share of the canvas height: 0.005…0.1 (default 0.02). */
    reach?: number
    /** 0…0.5: how fast the light climbs away from the surface; higher keeps shadows close to what casts them (default 0.1). */
    rise?: number
    /**
     * 0…1: the hair's shadow on the skin under it, which is drawn its own way, as illustrators paint it: the hair's
     * own shape, moved a little away from the light, in one tone: faint, thin and soft, since hair seldom throws
     * much of a shadow on a face. 0 is none (default).
     */
    hair?: number
    /** How far the hair's shadow is moved, as a share of the canvas height: 0.003…0.06 (default 0.011). */
    hairReach?: number
    /** What the skin is multiplied by in the hair's shadow (default a warm rose). */
    hairColor?: FigureLightColor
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
  keyStrength: number
  keyColor: [number, number, number]
  keyShadow: number
  keyShadowColor: [number, number, number]
  keySpread: number
  keyRound: number
  keyCel: number
  castStrength: number
  castReach: number
  castRise: number
  castHair: number
  castHairReach: number
  castHairColor: [number, number, number]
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
const HAIR_SHADE: FigureLightColor = [0.9, 0.68, 0.7]
/** Heights of a light atlas: at and above the second, hair; at and below the first of the others, skin under it. */
export const FIGURE_HAIR_HEIGHT: readonly [number, number] = [0.72, 0.86]
/** From the first of these heights to the second, a surface is above hair (a modelled arm) and casts no hair's shadow. */
export const FIGURE_HAIR_OVER: readonly [number, number] = [0.885, 0.9]
/** How far about a height read blurred for hair's shadow (at mip level 2.5) one above hair is looked for, in pixels each way. */
export const FIGURE_HAIR_ABOUT = 2
export const FIGURE_SKIN_HEIGHT: readonly [number, number] = [0.66, 0.72]
/**
 * What casts on skin and garments (a face, a collar, a piece of jewellery) stands below the first, what is hair (or
 * worn in it) above the second: between them there is only the edge of one over the other.
 */
export const FIGURE_CASTER_HEIGHT: readonly [number, number] = [0.58, 0.64]
const KEY_WARM: FigureLightColor = [1, 0.9, 0.75]
const SHADE_VIOLET: FigureLightColor = [0.45, 0.45, 0.8]
/** With a surface to read: how much of the key's `round` its normals count for, and how much of `spread` stays. */
export const FIGURE_SURFACE_FORM = 0.45
export const FIGURE_SURFACE_ACROSS = 0.9
/** How high the light stands off the canvas, against its unit way across it. */
export const FIGURE_LIGHT_HEIGHT = 0.7
/**
 * The heights a modelled arm's surface is given: in front of all the rest, so nothing casts a shadow on it. Its bare
 * hand and wrist the higher.
 */
export const FIGURE_ARM_HEIGHT = 0.9
export const FIGURE_HAND_HEIGHT = 1
/**
 * From the first of these heights to the second, a surface stands clear of the figure (a modelled arm's hand,
 * wherever it is held): the key's light across the canvas falls away from it, so a raised hand keeps the tone of
 * the face. A sleeve stays below, shaded as the body beside it. Both at the pixel and about it (FIGURE_CLEAR_LEVEL):
 * a line a pixel or two wide that reads this high, as the edge of one layer over another can, is not a hand.
 */
export const FIGURE_CLEAR_HEIGHT: readonly [number, number] = [0.905, 0.915]
/** The surface's mip level a height about the pixel is read at, and the heights it clears between. */
export const FIGURE_CLEAR_LEVEL = 3
export const FIGURE_CLEAR_ABOUT: readonly [number, number] = [0.93, 0.96]
/** How many heights a cast shadow reads on its way toward the light. */
export const FIGURE_CAST_STEPS = 12
/** How far round the outline the key light's rounding reaches, as a share of the canvas height. */
export const FIGURE_KEY_REACH = 0.022

/**
 * Lights a direction can pick from, plain to see on a card, all lit from the upper left. `backlight`, `warm`, `cool`
 * and `atmosphere` light the outline (`warm` and `cool` grade the figure too, `atmosphere` adds lights and motes
 * behind her); `lit` and `dramatic` light the figure itself, gently and strongly; `sunset` (warm light, cool shade) and
 * `stage` (cold blue) light it as a scene would.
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
  lit: {
    key: { strength: 0.35, color: KEY_WARM, shadow: 0.45, shadowColor: SHADE_VIOLET, spread: 1.3, round: 0.9 },
    cast: { strength: 0.35, reach: 0.02, rise: 0.1, hair: 0.8 },
    rim: { strength: 0.8, width: 0.008, wrap: 0.35, color: WARM_WHITE },
    glow: { strength: 0.3, radius: 0.03, color: WARM_WHITE },
  },
  dramatic: {
    key: { strength: 0.5, color: KEY_WARM, shadow: 0.65, shadowColor: [0.4, 0.4, 0.8], spread: 1.4, round: 1 },
    cast: { strength: 0.35, reach: 0.02, rise: 0.1, hair: 0.8 },
    rim: { strength: 0.8, width: 0.008, wrap: 0.35, color: WARM_WHITE },
    glow: { strength: 0.3, radius: 0.03, color: WARM_WHITE },
  },
  sunset: {
    key: { strength: 0.5, color: [1, 0.75, 0.45], shadow: 0.6, shadowColor: [0.35, 0.4, 0.85], spread: 1.4, round: 0.9 },
    cast: { strength: 0.35, reach: 0.02, rise: 0.1, hair: 0.8 },
    rim: { strength: 0.8, width: 0.008, wrap: 0.35, color: [1, 0.9, 0.75] },
    glow: { strength: 0.3, radius: 0.03, color: [1, 0.85, 0.65] },
    grade: { amount: 0.3, color: [1, 0.9, 0.76] },
  },
  stage: {
    key: { strength: 0.35, color: [0.6, 0.8, 1], shadow: 0.6, shadowColor: [0.35, 0.4, 0.85], spread: 1.4, round: 0.9 },
    cast: { strength: 0.35, reach: 0.02, rise: 0.1, hair: 0.8 },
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
  const key = part(asked.key)
  const cast = part(asked.cast)
  const atmosphere = part(asked.atmosphere)
  return {
    towardX: round(Math.cos(angle)),
    towardY: round(-Math.sin(angle)),
    keyStrength: clamp(key.strength, 0, 1, 0),
    keyColor: color(key.color, KEY_WARM),
    keyShadow: clamp(key.shadow, 0, 1, 0),
    keyShadowColor: color(key.shadowColor, SHADE_VIOLET),
    keySpread: clamp(key.spread, 0, 3, 1.4),
    keyRound: clamp(key.round, 0, 1, 0.9),
    keyCel: clamp(key.cel, 0, 1, 0),
    castStrength: clamp(cast.strength, 0, 1, 0),
    castReach: clamp(cast.reach, 0.005, 0.1, 0.02),
    castRise: clamp(cast.rise, 0, 0.5, 0.1),
    castHair: clamp(cast.hair, 0, 1, 0),
    castHairReach: clamp(cast.hairReach, 0.003, 0.06, 0.011),
    castHairColor: color(cast.hairColor, HAIR_SHADE),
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
  return light.keyStrength === 0 && light.keyShadow === 0 && light.rimStrength === 0 && light.glowStrength === 0 && light.gradeAmount === 0 && light.bokeh === 0 && light.dust === 0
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
  const keyNow = Math.max(current.keyStrength, current.keyShadow)
  const keyAsked = Math.max(target.keyStrength, target.keyShadow)
  blend(keyNow, keyAsked, current.keyColor, target.keyColor)
  blend(keyNow, keyAsked, current.keyShadowColor, target.keyShadowColor)
  current.keySpread = settle(keyNow, keyAsked, current.keySpread, target.keySpread)
  current.keyRound = settle(keyNow, keyAsked, current.keyRound, target.keyRound)
  current.keyCel = settle(keyNow, keyAsked, current.keyCel, target.keyCel)
  current.castReach = settle(current.castStrength, target.castStrength, current.castReach, target.castReach)
  current.castRise = settle(current.castStrength, target.castStrength, current.castRise, target.castRise)
  current.castHairReach = settle(current.castHair, target.castHair, current.castHairReach, target.castHairReach)
  blend(current.castHair, target.castHair, current.castHairColor, target.castHairColor)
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
  current.keyStrength = fade(current.keyStrength, target.keyStrength)
  current.keyShadow = fade(current.keyShadow, target.keyShadow)
  current.castStrength = fade(current.castStrength, target.castStrength)
  current.castHair = fade(current.castHair, target.castHair)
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
  /** Where the pixel is: its centre as a share of the canvas width and height, y down. Default the centre. */
  place?: readonly [number, number]
  /**
   * How the figure's coverage, blurred over FIGURE_KEY_REACH of the canvas height, changes across the pixel: that
   * coverage a reach to the right less a reach to the left, and a reach below less a reach above. Default none.
   */
  slope?: readonly [number, number]
  /**
   * The figure's surface at the pixel, where the package has a light atlas: its normal's x and y (y down), its
   * height 0…1, and the heights met on the way toward the light, FIGURE_CAST_STEPS of them, the i-th (from 1) at
   * `cast.reach` × the canvas height × i / FIGURE_CAST_STEPS pixels (0 where there is no figure). Default none.
   */
  surface?: {
    normal: readonly [number, number]
    height: number
    ahead: readonly number[]
    /**
     * At each of `ahead`, the most of it and of eight unblurred heights about it: with p = max(1, the canvas height /
     * 1000) pixels, p both across and down each way, and 2.5 p straight each way. Default `ahead`.
     */
    aheadMost?: readonly number[]
    /** The heights half of and all of `cast.hairReach` × the canvas height toward the light. Default none. */
    hairAhead?: readonly [number, number]
    /**
     * At each of `hairAhead`, the most of it and of the arm's heights among five unblurred ones: there, and
     * FIGURE_HAIR_ABOUT pixels both across and down each way. An arm's is a height of the surface where it is flat, as
     * an arm is laid on it, and more than half opaque. Default `hairAhead`.
     */
    hairAheadMost?: readonly [number, number]
    /** The height about the pixel: the surface blurred over some 8 pixels (its mip level FIGURE_CLEAR_LEVEL). Default `height`. */
    about?: number
  }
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
  if (light.keyStrength > 0 || light.keyShadow > 0) {
    const [u, v] = sample.place ?? [0.5, 0.5]
    const [sx, sy] = sample.slope ?? [0, 0]
    const unit = (value: number) => Math.min(1, Math.max(-1, value))
    // Across the figure, from the far side (-1) to the side toward the light (1); then its outline rounds it.
    const across = unit(((u - 0.5) * light.towardX + (v - 0.5) * light.towardY) * light.keySpread)
    const facing = unit(-(sx * light.towardX + sy * light.towardY) * 1.5)
    let t = unit(across + facing * light.keyRound)
    let cast = 0
    let hairShade = 0
    const ramp = (edges: readonly [number, number], v: number) => {
      const s = Math.min(1, Math.max(0, (v - edges[0]) / (edges[1] - edges[0])))
      return s * s * (3 - 2 * s)
    }
    if (sample.surface) {
      // By its surface instead: how far its normal turns toward the light, past what a flat surface gets.
      const [nx, ny] = sample.surface.normal
      const nz = Math.sqrt(Math.max(0, 1 - nx * nx - ny * ny)) + 0.05
      const length = Math.hypot(nx, ny, nz)
      const reach = Math.hypot(1, FIGURE_LIGHT_HEIGHT)
      const flat = FIGURE_LIGHT_HEIGHT / reach
      const form = unit(((nx * light.towardX + ny * light.towardY + nz * FIGURE_LIGHT_HEIGHT) / (length * reach) - flat) * 1.8)
      t = unit(across * FIGURE_SURFACE_ACROSS * (1 - ramp(FIGURE_CLEAR_HEIGHT, sample.surface.height) * ramp(FIGURE_CLEAR_ABOUT, sample.surface.about ?? sample.surface.height)) + form * light.keyRound * FIGURE_SURFACE_FORM)
      // Shadows cast on it: anything on the way toward the light that stands higher than the light's ray there.
      const skin = 1 - ramp(FIGURE_SKIN_HEIGHT, sample.surface.height)
      let shade = 0
      for (let i = 1; i <= FIGURE_CAST_STEPS; i += 1) {
        const f = i / FIGURE_CAST_STEPS
        const ahead = sample.surface.ahead[i - 1] ?? 0
        const most = sample.surface.aheadMost?.[i - 1] ?? ahead
        const over = ahead - sample.surface.height - light.castRise * f
        const s = Math.min(1, Math.max(0, (over - 0.03) / 0.06))
        // On skin, only what stands a little above it casts (a chin, a collar): hair is left to its own shadow. Its soft
        // edge over a garment reads as some height between the two, a collar's: what is about it tells.
        shade = Math.max(shade, s * s * (3 - 2 * s) * (1 - 0.6 * f) * (1 - skin * ramp(FIGURE_CASTER_HEIGHT, most)))
      }
      cast = shade * light.castStrength
      const [half, all] = sample.surface.hairAhead ?? [0, 0]
      const [halfMost, allMost] = sample.surface.hairAheadMost ?? [half, all]
      // A modelled arm's blurred edge goes down through hair's height: what is about it tells it from hair.
      const hairAt = (height: number, most: number) => ramp(FIGURE_HAIR_HEIGHT, height) * (1 - ramp(FIGURE_HAIR_OVER, most))
      hairShade = 0.5 * (hairAt(half, halfMost) + hairAt(all, allMost)) * skin * light.castHair
    }
    if (light.keyCel > 0) {
      const step = (v: number) => {
        const s = Math.min(1, Math.max(0, (v - 0.18) / 0.12))
        return s * s * (3 - 2 * s)
      }
      t += ((step(t) - step(-t)) * 0.8 - t) * light.keyCel
    }
    t += (Math.min(t, -0.8) - t) * cast
    for (let i = 0; i < 3; i += 1) {
      const gain = 1 + light.keyColor[i]! * light.keyStrength * Math.max(t, 0) - (1 - light.keyShadowColor[i]!) * light.keyShadow * Math.max(-t, 0)
      const lit = straight[i]! * gain
      // Lit, it rolls off toward 1 above 0.75 rather than clipping, never below the colour unlit.
      const rolled = lit > 0.75 ? 0.75 + 0.25 * (1 - Math.exp(-(lit - 0.75) / 0.25)) : lit
      straight[i] = lit < straight[i]! ? lit : Math.max(straight[i]!, rolled)
      // The hair's shadow: one flat tone over the skin, whatever the key made of it.
      straight[i] *= 1 + (light.castHairColor[i]! - 1) * hairShade
    }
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
