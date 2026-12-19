import type { Anime25DPlaybackDocument } from '../package/types'
import assert from 'node:assert/strict'
import test from 'node:test'
import { variant } from '../../scripts/variants'
import { fakePage } from '../bind/atlasReads.test-support'
import { FigurePlayer } from '../player/player'
import { conformancePackage, fakeCanvas, installStagePage, newGlLedger } from './stage.test-support'

// A swap whose package fails as it is read, at any read of it: the outfit on screen stays as it was, and nothing of
// the one that failed is left on the GPU (stage.ts, replaceLivePackage).

const ATLAS = 'atlas.png'

/** A package every read of which is told of, by its path, the entries of a list told of as one. */
function read<T>(value: T, told: (path: string) => void, path = '', seen = new WeakMap<object, unknown>()): T {
  if (typeof value !== 'object' || value === null) return value
  if (!seen.has(value)) {
    seen.set(value, new Proxy(value, {
      get(target, key, receiver) {
        const inner: unknown = Reflect.get(target, key, receiver)
        if (typeof key === 'symbol' || typeof inner === 'function' || key === 'length') return inner
        const at = /^\d+$/.test(key) ? `${path}[]` : `${path}.${key}`
        if (!at.endsWith(']')) told(at)
        return read(inner, told, at, seen)
      },
    }))
  }
  return seen.get(value) as T
}

/** All the player holds, but for what a swap may leave otherwise: what it reads with, and its stop signals. */
function heldBy(player: FigurePlayer): string {
  const seen = new Map<object, number>()
  const spare = new Set(['atlasReader', 'atlasAbort', 'taking', 'gl', 'canvas'])
  return JSON.stringify(player, (key, value: unknown) => {
    if (spare.has(key)) return undefined
    if (typeof value === 'number' && !Number.isFinite(value)) return String(value)
    if (typeof value !== 'object' || value === null) return value
    if (seen.has(value)) return `#${seen.get(value)}`
    seen.set(value, seen.size)
    if (value instanceof Map) return [...value]
    if (value instanceof Set) return [...value]
    return ArrayBuffer.isView(value) ? [...value as Float32Array] : value
  })
}

/** A player showing the smallest package, its GL objects counted and the vertices and numbers it sends the GPU kept. */
async function shown() {
  const ledger = { ...newGlLedger(), held: new Map<unknown, Float32Array>(), floats: [] as [string, number][] }
  const player = new FigurePlayer(fakeCanvas(ledger), conformancePackage(), undefined, () => 0.5)
  await player.loadAtlas(ATLAS)
  player.resize(300, 400, 1)
  for (let i = 0; i < 5; i++) player.tick(1 / 60)
  return { ledger, player }
}

// Version 7 is read into a copy; a version 9 package is held as it is given, its layers too.
const packages: [string, () => Anime25DPlaybackDocument][] = [['version 7', conformancePackage], ['version 9, in pieces', () => variant('pieces')]]

for (const [name, next] of packages) {
  test(`a swap that fails at any read of its package leaves the figure as it was (${name})`, async () => {
    const restore = installStagePage(fakePage({ width: 200, height: 240 }), true)
    let her = await shown()
    const still = await shown()
    try {
      // How often each field is read in a swap that is taken.
      const reads = new Map<string, number>()
      const other = await shown()
      await other.player.replaceLivePackage(read(next(), path => reads.set(path, (reads.get(path) ?? 0) + 1)), undefined, ATLAS)
      other.player.dispose()
      assert.ok(reads.size > 50, `${reads.size} fields read`)

      const wrong: string[] = []
      const before = heldBy(her.player)
      const live = { ...her.ledger.live }
      for (const [field, times] of reads) {
        for (const at of new Set([1, times])) {
          let count = 0
          const broken = read(next(), (path) => {
            if (path === field && ++count === at) throw new Error(`no ${field}`)
          })
          const said = await her.player.replaceLivePackage(broken, undefined, ATLAS).then(() => 'taken', (error: Error) => error.message)
          const left = Object.entries(her.ledger.live).filter(([kind, number]) => number !== live[kind]).map(([kind, number]) => `${number - (live[kind] ?? 0)} ${kind}`)
          const changed = heldBy(her.player) !== before
          if (said === `no ${field}` && left.length === 0 && !changed) continue
          wrong.push(`${field}, read ${at} of ${times}: ${said}${changed ? ', she changed' : ''}${left.length > 0 ? `, left ${left.join(', ')}` : ''}`)
          her.player.dispose()
          her = await shown()
        }
      }
      assert.equal(wrong.join('\n'), '')

      // Drawn on as one never asked to change.
      for (const { ledger, player } of [her, still]) {
        ledger.floats.length = 0
        for (let i = 0; i < 3; i++) player.tick(1 / 60)
      }
      const sent = ({ ledger }: typeof her) => [...ledger.held].flatMap(([buffer, floats]) => (buffer as { deleted: boolean }).deleted ? [] : [floats])
      assert.ok(her.ledger.floats.length > 0 && sent(her).length > 0)
      assert.deepEqual(her.ledger.floats, still.ledger.floats)
      assert.deepEqual(sent(her), sent(still))
    } finally {
      her.player.dispose()
      still.player.dispose()
      restore()
    }
  })
}
