import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Anime25DEditAddition } from '../edit/editPreview'
import type { Anime25DStage } from './stage'
import assert from 'node:assert/strict'
import test from 'node:test'
import { variant } from '../../scripts/variants'
import { fakePage } from '../bind/atlasReads.test-support'
import { withChains } from '../clothes/givenChains'
import { IDENTITY_DRIVER } from '../motion/driver'
import { FigurePlayer } from '../player/player'
import { fakeCanvas, installStagePage, newGlLedger } from './stage.test-support'

// A live stage's figure swung by chains her package gives, and by those an editor previews (givenChains.ts).

type Chains = Array<Array<[number, number]>>
type Playback = ReturnType<typeof variant>

const CHAINS: Record<string, Chains> = {
  'neckwear': [[[150, 262], [145, 274], [140, 286]]],
  'headwear-bow': [[[200, 32], [190, 45], [184, 58]], [[200, 32], [210, 45], [216, 58]]],
  'earwear-R': [[[222, 152], [222, 170], [222, 188]]],
  'bottomwear': [[[80, 335], [75, 400], [70, 465]], [[220, 335], [225, 400], [230, 465]]],
}

function given(playback: Playback, chains: Readonly<Record<string, Chains>>): Playback {
  const partProfile = Object.entries(chains).reduce((profile, [name, own]) => withChains(profile, playback.layers.find(layer => layer.name === name)!, own), playback.partProfile)
  return { ...playback, partProfile }
}

async function withFigure(playback: Playback, run: (it: { stage: Anime25DStage, layer: (name: string) => Anime25DGpuLayer, move: (to: number, ticks?: number) => void, ledger: ReturnType<typeof newGlLedger> }) => void | Promise<void>): Promise<void> {
  const restore = installStagePage(fakePage({ width: 300, height: 680 }), true)
  const ledger = newGlLedger()
  const player = new FigurePlayer(fakeCanvas(ledger), playback, undefined, () => 0.5)
  const { stage } = player as unknown as { stage: Anime25DStage }
  const { layers } = { get layers() { return () => (stage as unknown as { layers: Anime25DGpuLayer[] }).layers } }
  try {
    await player.loadAtlas('atlas.png')
    player.resize(300, 680, 1)
    await run({
      stage,
      ledger,
      layer: name => layers().find(layer => layer.source.name === name)!,
      move: (to, ticks = 12) => {
        player.set({ ...IDENTITY_DRIVER, headYaw: 0.6 * to, headRoll: 0.6 * to, torsoTurn: 0.6 * to, bodyLean: 0.4 * to })
        for (let i = 0; i < ticks; i++) player.tick(1 / 60)
      },
    })
  }
  finally {
    player.dispose()
    restore()
  }
  assert.deepEqual([Object.entries(ledger.live).filter(([, count]) => count !== 0), ledger.twice], [[], []], 'nothing is left on the GPU, nor let go twice')
}

const far = (a: Chains, b: Chains) => Math.max(...a.flatMap((joints, c) => joints.map(([x, y], i) => Math.hypot(x - b[c]![i]![0], y - b[c]![i]![1]))))

test('a package\'s chains are what its parts swing by, worn or of a garment, and it hangs as drawn at rest', async () => {
  await withFigure(given(variant('pieces'), CHAINS), ({ stage, layer, move }) => {
    for (const [name, chains] of Object.entries(CHAINS)) {
      assert.deepEqual(stage.partChains(name), { source: 'package', rest: chains, now: chains }, name)
    }
    for (const name of ['neckwear', 'headwear-bow', 'earwear-R']) {
      assert.equal(layer(name).earwearPhysics, null, `${name} does not swing whole as well`)
      assert.ok(layer(name).rest.length / 2 >= 17 * 3, `${name} is meshed to bend`)
    }
    move(0, 1)
    const bent = Object.fromEntries(Object.keys(CHAINS).map(name => [name, 0]))
    for (let f = 0; f < 40; f++) {
      move(1, 1)
      for (const name of Object.keys(CHAINS)) {
        const { layerTransform: m, piecePhysics } = layer(name)
        const { rest, now } = piecePhysics!.joints()[0]!
        // Off where its host alone would have carried its tip, seen from its root.
        const [dx, dy] = [rest[2]![0] - rest[0]![0], rest[2]![1] - rest[0]![1]]
        bent[name] = Math.max(bent[name]!, Math.hypot(now![2]![0] - now![0]![0] - m[0]! * dx - m[3]! * dy, now![2]![1] - now![0]![1] - m[1]! * dx - m[4]! * dy))
        assert.ok(layer(name).deformed.every(Number.isFinite), name)
      }
    }
    for (const [name, most] of Object.entries(bent)) assert.ok(most > 0.5, `${name} swings: ${most}`)
  })
})

test('an editor\'s chains swing the live figure as its package\'s would, and are taken back', async () => {
  let packaged: Record<string, Chains> = {}
  const now = (stage: Anime25DStage) => Object.fromEntries(Object.keys(CHAINS).map(name => [name, stage.partChains(name)!.now]))
  await withFigure(given(variant('pieces'), CHAINS), ({ stage, move }) => {
    move(0, 30)
    move(1)
    packaged = now(stage)
  })
  await withFigure(variant('pieces'), ({ stage, layer, move, ledger }) => {
    const before = Object.keys(CHAINS).map(name => stage.partChains(name))
    const kept = Object.keys(CHAINS).map(name => ({ ...layer(name) }))
    const buffers = JSON.stringify(ledger.live)
    // The side it goes behind the face on is that of all its earring's layers, whatever this one swings by.
    layer('earwear-R').earSide = 7
    stage.previewEdits({ chains: CHAINS })
    assert.equal(layer('earwear-R').earSide, 7)
    for (const [name, chains] of Object.entries(CHAINS)) assert.deepEqual(stage.partChains(name)!.rest, chains)
    move(0, 30)
    move(1)
    for (const [name, chains] of Object.entries(now(stage))) assert.ok(far(chains, packaged[name]!) < 1.5, `${name}: ${far(chains, packaged[name]!)}`)
    // The same chains again leave the swing going; others, and others' looks, leave it alone too.
    const swinging = layer('neckwear').piecePhysics
    const skirt = layer('bottomwear').piecePhysics
    stage.previewEdits({ chains: structuredClone({ ...CHAINS, bottomwear: [[[150, 335], [150, 465]]] }), selected: ['neckwear'] })
    assert.equal(layer('neckwear').piecePhysics, swinging)
    assert.notEqual(layer('bottomwear').piecePhysics, skirt)
    // Taken back, each is as it was, its mesh too.
    stage.previewEdits(null)
    Object.keys(CHAINS).forEach((name, i) => {
      for (const field of ['rest', 'indices', 'deformed', 'piecePhysics', 'earwearPhysics', 'attachmentTurn', 'pinnedTurn'] as const) assert.equal(layer(name)[field], kept[i]![field], `${name}.${field}`)
      assert.equal(layer(name).indexCount, kept[i]!.indexCount)
    })
    assert.equal(JSON.stringify(ledger.live), buffers)
    move(0, 400)
    assert.deepEqual(Object.keys(CHAINS).map(name => stage.partChains(name)?.rest), before.map(chains => chains?.rest))
  })
})

test('null gives a part the player\'s own chains back over its package\'s; a layer that takes none is left', async () => {
  let own: unknown[] = []
  await withFigure(variant('pieces'), ({ stage }) => { own = Object.keys(CHAINS).map(name => stage.partChains(name) && { source: 'automatic', rest: stage.partChains(name)!.rest }) })
  await withFigure(given(variant('pieces'), CHAINS), ({ stage, move }) => {
    stage.previewEdits({ chains: { ...Object.fromEntries(Object.keys(CHAINS).map(name => [name, null])), 'face': [[[150, 40], [150, 90]]], 'front-hair': [[[150, 40], [150, 90]]], 'nothing': [[[0, 0], [1, 1]]] } })
    const back = Object.keys(CHAINS).map(name => stage.partChains(name) && { source: stage.partChains(name)!.source, rest: stage.partChains(name)!.rest })
    assert.deepEqual(back, own)
    for (const name of ['face', 'front-hair', 'nothing']) assert.equal(stage.partChains(name), null)
    move(1, 20)
    stage.previewEdits(null)
    assert.equal(stage.partChains('neckwear')!.source, 'package')
    move(-1, 20)
  })
})

test('a piece an editor adds swings by the chains given its name; an outfit taken meanwhile keeps them; bad ones are refused', async () => {
  const pixels = new Uint8ClampedArray(40 * 60 * 4).fill(255)
  const addition: Anime25DEditAddition = { name: 'objects:bow', image: { width: 40, height: 60, pixels }, x: 130, y: 270, mount: 'torso', above: 'topwear' }
  const chains = { 'objects:bow': [[[150, 272], [140, 300], [135, 328]], [[150, 272], [160, 300], [165, 328]]] as Chains }
  await withFigure(variant('pieces'), async ({ stage, layer, move }) => {
    stage.previewEdits({ added: [addition] })
    assert.equal(stage.partChains('objects:bow'), null, 'a piece just added has no part that moves')
    stage.previewEdits({ added: [addition], chains })
    assert.deepEqual(stage.partChains('objects:bow')!.rest, chains['objects:bow'])
    const made = layer('objects:bow').piecePhysics
    stage.previewEdits({ added: [addition], chains, hidden: ['headwear'] })
    assert.equal(layer('objects:bow').piecePhysics, made)
    move(1)
    for (const bad of [[], [[[1, 2]]], [[[1, 2], [Number.NaN, 3]]]] as Chains[]) {
      assert.throws(() => stage.previewEdits({ chains: { neckwear: bad } }), /Invalid edit chains/)
    }
    assert.equal(layer('objects:bow').piecePhysics, made, 'a preview refused leaves the one before')
    await stage.replaceLivePackage(variant('pieces'), undefined, 'atlas.png')
    assert.deepEqual(stage.partChains('objects:bow')!.rest, chains['objects:bow'])
    move(-1)
    stage.previewEdits(null)
    move(0)
  })
})

test('a skirt carried whole swings by chains its package gives it and by no others; what is worn on it goes along', async () => {
  const without = variant('chains-bust-shell-off')
  without.partProfile = { ...without.partProfile!, parts: without.partProfile!.parts.map(({ chains: _, ...part }) => part) }
  const moved: number[][] = []
  for (const playback of [without, variant('chains-bust-shell-off')]) {
    await withFigure(playback, ({ layer, move }) => {
      const skirt = layer('bottomwear')
      const charm = layer('charm-on-skirt')
      assert.deepEqual([skirt.localDynamic, skirt.attachment ?? null], [false, null], 'it is carried whole')
      move(0, 1)
      let [hem, off] = [0, 0]
      for (let f = 0; f < 40; f++) {
        move(1, 1)
        for (let i = 0; i < skirt.rest.length; i++) hem = Math.max(hem, Math.abs(skirt.deformed[i]! - skirt.rest[i]!))
        // The charm's anchor against where the skirt's own transform alone would have it.
        const { x, y } = charm.attachment!
        const at = (m: Float32Array) => [m[0]! * x + m[3]! * y + m[6]!, m[1]! * x + m[4]! * y + m[7]!]
        const [a, b] = [at(charm.layerTransform), at(skirt.layerTransform)]
        off = Math.max(off, Math.hypot(a[0]! - b[0]!, a[1]! - b[1]!))
      }
      moved.push([hem, off])
    })
  }
  assert.deepEqual(moved[0]!.map(v => v < 1e-3), [true, true], `left as it was: ${moved[0]}`)
  assert.ok(moved[1]!.every(v => v > 0.5), `swung: ${moved[1]}`)
})

/** The variant without its package's chains, and those chains by layer. */
function parted(name: string): { playback: Playback, chains: Record<string, Chains> } {
  const playback = variant(name)
  const { parts } = playback.partProfile!
  const chains = Object.fromEntries(parts.flatMap(part => part.chains ? [[part.layer!, part.chains.map(({ joints }) => joints.map(([x, y]): [number, number] => [x, y]))]] : []))
  playback.partProfile = { ...playback.partProfile!, parts: parts.map(({ chains: _, ...part }) => part) }
  return { playback, chains }
}

test('what is worn on a layer a preview gives chains goes along with it, as it would by the package\'s; and as before when they are taken back', async () => {
  const RIDERS = ['pin-on-bow', 'charm-on-skirt']
  for (const name of ['chains', 'chains-bust', 'chains-bust-shell-off']) {
    const { playback, chains } = parted(name)
    /** Where each is carried over 40 frames of her turning, after `preview`. */
    const path = async (from: Playback, preview: (stage: Anime25DStage) => void) => {
      const at: number[][] = []
      await withFigure(from, ({ stage, layer, move }) => {
        move(0, 5)
        preview(stage)
        move(0, 60)
        for (let f = 0; f < 40; f++) {
          move(1, 1)
          at.push(RIDERS.flatMap((rider) => {
            const { attachment, layerTransform: m } = layer(rider)
            const { x, y } = attachment!
            return [m[0]! * x + m[3]! * y + m[6]!, m[1]! * x + m[4]! * y + m[7]!]
          }))
        }
      })
      return at
    }
    const off = (a: number[][], b: number[][], rider: number) => Math.max(...a.map((at, f) => Math.hypot(at[rider * 2]! - b[f]![rider * 2]!, at[rider * 2 + 1]! - b[f]![rider * 2 + 1]!)))
    const packaged = await path(variant(name), () => {})
    const plain = await path(playback, () => {})
    const previewed = await path(playback, stage => stage.previewEdits({ chains }))
    const taken = await path(playback, (stage) => { stage.previewEdits({ chains }); stage.previewEdits(null) })
    RIDERS.forEach((rider, i) => {
      assert.ok(off(packaged, plain, i) > 0.2, `${name} ${rider}: chains tell (${off(packaged, plain, i)})`)
      assert.ok(off(previewed, packaged, i) < 0.2 * off(packaged, plain, i) + 0.05, `${name} ${rider}: ${off(previewed, packaged, i)} of ${off(packaged, plain, i)} off`)
      assert.ok(off(taken, plain, i) < 0.2 * off(packaged, plain, i) + 0.05, `${name} ${rider} taken back: ${off(taken, plain, i)} off`)
    })
  }
})

test('a piece added on what swings by a preview\'s chains rides it, whatever comes of its mesh', async () => {
  const { playback, chains } = parted('chains')
  const addition: Anime25DEditAddition = { name: 'objects:gem', image: { width: 10, height: 10, pixels: new Uint8ClampedArray(400).fill(255) }, x: 184, y: 50, mount: 'headwear:bow', above: 'headwear:bow' }
  await withFigure(playback, ({ stage, layer, move }) => {
    const given = { 'headwear:bow': chains['headwear:bow']! }
    const steps = [{ added: [addition] }, { added: [addition], chains: given }, { added: [addition] }, { chains: given }, { added: [addition], chains: given }, { added: [addition] }]
    for (const preview of steps) {
      stage.previewEdits(preview)
      for (const to of [1, -1]) move(to, 8)
      if (!('added' in preview)) continue
      const [bow, gem] = [layer('headwear:bow'), layer('objects:gem')]
      const { mesh } = gem.attachment!.meshSamples![0]
      assert.deepEqual([mesh.rest === bow.rest, mesh.deformed === bow.deformed, mesh.indices === bow.indices], [true, true, true])
      assert.ok(gem.layerTransform.every(Number.isFinite))
    }
  })
})

test('a preview whose meshes cannot be made throws, and leaves every layer as it was, to be given them later', async () => {
  const { playback, chains } = parted('chains')
  for (let made = 0; made < 3; made++) {
    await withFigure(playback, ({ stage, layer, move, ledger }) => {
      const names = Object.keys(chains)
      const before = names.map(name => ({ ...layer(name) }))
      const live = JSON.stringify(ledger.live)
      let left = made
      ledger.refuse = kind => kind === 'VertexArray' && left-- <= 0
      assert.throws(() => stage.previewEdits({ chains }))
      ledger.refuse = undefined
      names.forEach((name, i) => {
        for (const field of ['rest', 'indices', 'deformed', 'vao', 'vertexBuffer', 'indexCount', 'piecePhysics'] as const) assert.equal(layer(name)[field], before[i]![field], `${name}.${field}`)
      })
      assert.equal(JSON.stringify(ledger.live), live)
      stage.previewEdits({ chains })
      for (const name of names) assert.deepEqual(stage.partChains(name)!.rest.length, chains[name]!.length)
      move(1)
    })
  }
})
