import type { Anime25DDriver } from './driver'
import { DRIVER_LIMITS, IDENTITY_DRIVER } from './driver'
import { DRIVER_V1_KEYS } from './pose'

/**
 * The driver's fields as data, for a host that is not this package (a game engine's plugin, another language's
 * player): each number's rest and range and each switch's rest, in the order of `Anime25DDriver`. docs/driver.json
 * is this, written out; a test keeps the two the same.
 */
export interface Anime25DDriverManifest {
  /** 1. Raised when a field is renamed or removed, or a rest or range changes meaning; adding a field keeps it. */
  version: 1
  numbers: Anime25DDriverNumber[]
  switches: Anime25DDriverSwitch[]
}

export interface Anime25DDriverNumber {
  name: keyof Anime25DDriver
  /** Where it rests: what a figure shows with nothing driving it. */
  rest: number
  /** The values the stage takes; outside them it clamps (sanitizeDriverPatch). */
  min: number
  max: number
  /** Its key in a pose's JSON of version 1 and in the older native players, where that differs from `name`. */
  v1?: string
}

export interface Anime25DDriverSwitch {
  name: keyof Anime25DDriver
  rest: boolean
  v1?: string
}

export const DRIVER_MANIFEST_VERSION = 1

/** The manifest of the driver this package draws from (docs/driver.json). */
export function driverManifest(): Anime25DDriverManifest {
  const numbers: Anime25DDriverNumber[] = []
  const switches: Anime25DDriverSwitch[] = []
  const v1Keys: Partial<Record<keyof Anime25DDriver, string>> = DRIVER_V1_KEYS
  for (const name of Object.keys(IDENTITY_DRIVER) as Array<keyof Anime25DDriver>) {
    const rest = IDENTITY_DRIVER[name]
    const v1 = v1Keys[name]
    if (typeof rest === 'boolean') {
      switches.push(v1 ? { name, rest, v1 } : { name, rest })
      continue
    }
    const limits = DRIVER_LIMITS[name]
    if (!limits) throw new Error(`driver field ${name} has no range`)
    const [min, max] = limits
    numbers.push(v1 ? { name, rest, min, max, v1 } : { name, rest, min, max })
  }
  return { version: DRIVER_MANIFEST_VERSION, numbers, switches }
}
