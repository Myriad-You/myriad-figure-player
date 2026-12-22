import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Anime25DEditPreview } from '../edit/editPreview'
import type { Anime25DPlaybackDocument } from '../package/types'
import type { Anime25DStage } from './stage'
import assert from 'node:assert/strict'
import test from 'node:test'
import { variant } from '../../scripts/variants'
import { fakePage } from '../bind/atlasReads.test-support'
import { FigurePlayer } from '../player/player'
import { atlasTexelsPerUnit } from '../render/atlasSampling'
import { conformancePackage, fakeCanvas, installStagePage, newGlLedger } from './stage.test-support'

// A swap whose package fails as it is read, at the first or the last read of any field of it: the outfit on screen
// stays as it was, and nothing of the one that failed is left on the GPU (stage.ts, replaceLivePackage).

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
async function shown(preview: Anime25DEditPreview | null = null) {
  const ledger = { ...newGlLedger(), held: new Map<unknown, Float32Array>(), floats: [] as [string, number][] }
  const player = new FigurePlayer(fakeCanvas(ledger), conformancePackage(), undefined, () => 0.5)
  await player.loadAtlas(ATLAS)
  player.resize(300, 400, 1)
  const stage = (player as unknown as { stage: Anime25DStage }).stage
  stage.previewEdits(preview)
  for (let i = 0; i < 5; i++) player.tick(1 / 60)
  return { ledger, player, stage }
}

// Version 7 is read into a copy; a version 9 package is held as it is given, its layers too. The second with an
// editor's preview open, which marks layers by their names.
const packages: [string, () => Anime25DPlaybackDocument, Anime25DEditPreview | null][] = [
  ['version 7', conformancePackage, null],
  ['version 9, in pieces, a preview open', () => variant('pieces'), { hidden: ['headwear-bow'], selected: ['face'], recolor: [{ layers: ['topwear'], hue: 40, saturation: 0, lightness: 0 }] }],
]

for (const [name, next, preview] of packages) {
  test(`a swap that fails as its package is read leaves the figure as it was (${name})`, async () => {
    const restore = installStagePage(fakePage({ width: 200, height: 240 }), true)
    let her = await shown(preview)
    const still = await shown(preview)
    try {
      // How often each field is read in a swap that is taken.
      const reads = new Map<string, number>()
      const other = await shown(preview)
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
          her = await shown(preview)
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

test('an outfit is taken with what was read of its package: its closed eyes, its atlas\'s scale, its face\'s width, its layers\' names', async () => {
  const restore = installStagePage(fakePage({ width: 200, height: 240 }), true)
  const { player, stage } = await shown({ hidden: ['headwear-bow'] })
  try {
    const next = variant('pieces')
    const eye = next.layers.find((layer: { name: string }) => layer.name === 'eyelash-R')
    next.layers.push({ ...eye, name: 'eye-close2-R', role: 'eye-close2', fade: 'eyeClose' })
    await player.replaceLivePackage(next, undefined, ATLAS)
    const taken = stage as unknown as { closedEyes: { available: boolean[] }; atlasTexelsPerUnit: number; glints: { faceWidth: number }; layers: Anime25DGpuLayer[] }
    assert.deepEqual(taken.closedEyes.available, [false, true])
    const { face } = next.anchors
    assert.equal(taken.glints.faceWidth, face.x1 - face.x0)
    assert.equal(taken.atlasTexelsPerUnit, atlasTexelsPerUnit(next.layers, 200))
    assert.notEqual(taken.atlasTexelsPerUnit, 1)
    assert.deepEqual(taken.layers.filter(layer => layer.editLook?.hidden).map(layer => layer.source.name), ['headwear-bow'])
  } finally {
    player.dispose()
    restore()
  }
})

test('an outfit is taken with what its arms wear and a preview\'s colours on their sleeves; an arm made again is drawn, in a pose shown too', async () => {
  const restore = installStagePage(fakePage({ width: 200, height: 240 }), true)
  const mask = { width: 1, height: 1, pixels: new Uint8ClampedArray(4).fill(255) }
  const { player, stage } = await shown({ recolor: [{ layers: [], hue: 40, saturation: 0, lightness: 0, piece: 'topwear', marks: [{ layer: 'handwear-L', mask, x: 0, y: 0 }] }] })
  try {
    const next = variant('pieces')
    const cloth = next.layers.find((layer: { role: string }) => layer.role === 'topwear')
    next.layers.push({ ...cloth, name: 'handwear-L', role: 'handwear', side: 'L' }, { ...cloth, name: 'objects:band', role: 'objects', mount: 'handwear@l' })
    await player.replaceLivePackage(next, undefined, ATLAS)
    interface Sides { L: { carried: { layer: Anime25DGpuLayer }[] } }
    const taken = stage as unknown as { layers: Anime25DGpuLayer[]; armVariants: { sides: Sides; modelledArms: () => unknown }; marks: { laid: Map<{ name: string }, unknown>; remade: () => void; show: () => void }; poses: { retake: () => void; redraw: () => void } }
    assert.deepEqual(taken.armVariants.sides.L.carried.map(({ layer }) => layer.source.name), ['objects:band'])
    assert.deepEqual([...taken.marks.laid.keys()].map(({ name }) => name), ['handwear-L'])

    player.tick(1 / 60)
    const pose = player.getPose()!
    assert.equal(player.renderPose(pose), true)
    const told: string[] = []
    for (const name of ['retake', 'redraw'] as const) taken.poses[name] = () => { told.push(name) }
    taken.marks.remade()
    assert.deepEqual(told, ['retake', 'redraw'])

    // A gesture's own picture is made in the preview's colours already: its layer is not turned again.
    const [layer] = taken.layers
    const colours = { recolor: [{ layers: [layer.source.name], hue: 40, saturation: 0, lightness: 0 }] }
    taken.marks.show = () => {}
    taken.armVariants.modelledArms = () => [{ arm: { gestures: [{ layer }] } }]
    stage.previewEdits(colours)
    assert.ok(layer.editLook?.shift, 'one drawn off the atlas is')
    const own = layer.ownTexture
    layer.ownTexture = {} as WebGLTexture
    stage.previewEdits({ ...colours })
    layer.ownTexture = own
    assert.equal(layer.editLook, undefined)
  } finally {
    player.dispose()
    restore()
  }
})
