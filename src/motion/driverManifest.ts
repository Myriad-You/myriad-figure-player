import type { Anime25DDriver } from './driver'
import { DRIVER_V1_KEYS } from '../pose/pose'
import { DRIVER_LIMITS, IDENTITY_DRIVER } from './driver'

/**
 * The driver's fields as data, for a host that is not this package (a game engine's plugin, another language's
 * player): each number's rest and range and each switch's rest, in the order of `Anime25DDriver`. docs/driver.json
 * is this, written out; a test keeps the two the same.
 */
export interface Anime25DDriverManifest {
  /**
   * The manifest's own version (not a pose's): 1. Raised when a field is renamed or removed, or a rest or range
   * changes meaning; adding a field keeps it.
   */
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
  /**
   * Its key in a pose's JSON of version 1 and in the native players (rust/, swift/), where that differs from `name`.
   * Absent, that key is `name`, except for the two switches version 1 lacks (docs/format.md §9.3).
   */
  poseV1Key?: string
}

export interface Anime25DDriverSwitch {
  name: keyof Anime25DDriver
  rest: boolean
  /**
   * As for a number. `hairWind` and `breathing` have none and are not in version 1 at all: reading it, `hairWind`
   * takes the value of `torsoBreath` and `breathing` is true (docs/format.md §9.3).
   */
  poseV1Key?: string
}

export const DRIVER_MANIFEST_VERSION = 1

/** The manifest of the driver this package draws from (docs/driver.json). */
export function driverManifest(): Anime25DDriverManifest {
  const numbers: Anime25DDriverNumber[] = []
  const switches: Anime25DDriverSwitch[] = []
  const v1Keys: Partial<Record<keyof Anime25DDriver, string>> = DRIVER_V1_KEYS
  for (const name of Object.keys(IDENTITY_DRIVER) as Array<keyof Anime25DDriver>) {
    const rest = IDENTITY_DRIVER[name]
    const poseV1Key = v1Keys[name]
    if (typeof rest === 'boolean') {
      switches.push(poseV1Key ? { name, rest, poseV1Key } : { name, rest })
      continue
    }
    const limits = DRIVER_LIMITS[name]
    if (!limits) throw new Error(`driver field ${name} has no range`)
    const [min, max] = limits
    numbers.push(poseV1Key ? { name, rest, min, max, poseV1Key } : { name, rest, min, max })
  }
  return { version: DRIVER_MANIFEST_VERSION, numbers, switches }
}
