import type { Anime25DPart, Anime25DPlaybackLayer } from '../package/types'
import type { GivenChains } from './givenChains'
import assert from 'node:assert/strict'
import test from 'node:test'
import { variant } from '../../scripts/variants'
import { isAnime25DPlayback } from '../package/types'
import { alongChain, areChains, chainCells, chainedCells, chainWeights, givenChainsOf, MAX_CHAIN_JOINTS, MAX_PART_CHAINS, takesChains, withChains } from './givenChains'
import { pieceMaterialOf, PiecePhysics, piecePhysicsFor } from './piecePhysics'

type Joints = Array<[number, number]>

/** A square of cloth from (0, 0) to (200, 200), a vertex every `step` px, and its drawn indices. */
function cloth(step = 10): { rest: Float32Array, across: number, indices: Uint16Array } {
  const across = 200 / step + 1
  const rest: number[] = []
  const indices: number[] = []
  for (let j = 0; j < across; j++) { for (let i = 0; i < across; i++) {
    rest.push(i * step, j * step)
    const v = j * across + i
    if (i + 1 < across && j + 1 < across) indices.push(v, v + 1, v + across, v + 1, v + across + 1, v + across)
  }
}
  return { rest: new Float32Array(rest), across, indices: new Uint16Array(indices) }
}

function line(x0: number, y0: number, x1: number, y1: number, segments: number): Joints {
  return Array.from({ length: segments + 1 }, (_, i) => [x0 + (x1 - x0) * i / segments, y0 + (y1 - y0) * i / segments])
}

function part(chains: GivenChains, fields: Partial<Anime25DPart> = {}): Anime25DPart {
  return {
  name: 'ribbon', layer: 'neckwear:ribbon', separate: true, box: [0, 0, 200, 200], anchor: [100, 0], bone: 'chest', motion: 'flutter',
  material: 'ribbon', stiffness: 0.3, weight: 0.3, chains: chains.map(joints => ({ joints: joints.map(([x, y]) => [x, y]) })), ...fields,
}
}
const layer = (fields: Partial<Anime25DPlaybackLayer> = {}) => ({ name: 'neckwear:ribbon', role: 'neckwear', group: 'body', x: 0, y: 0, w: 200, h: 200, phys: null, fade: null, side: null, strands: [], ...fields }) as unknown as Anime25DPlaybackLayer
const profile = (...parts: Anime25DPart[]) => ({ version: 1 as const, source: 'human' as const, parts })
const FACE = { y0: 0, y1: 300 }
const IDENTITY = Float32Array.of(1, 0, 0, 0, 1, 0, 0, 0, 1)

/** The most a vertex's cell is squashed: the least signed area of a drawn triangle, of its own at rest. */
function leastArea(rest: Float32Array, deformed: Float32Array, indices: Uint16Array): number {
  const area = (p: Float32Array, k: number) => {
    const [a, b, c] = [indices[k]! * 2, indices[k + 1]! * 2, indices[k + 2]! * 2]
    return (p[b]! - p[a]!) * (p[c + 1]! - p[a + 1]!) - (p[c]! - p[a]!) * (p[b + 1]! - p[a + 1]!)
  }
  let least = Infinity
  for (let k = 0; k < indices.length; k += 3) least = Math.min(least, area(deformed, k) / area(rest, k))
  return least
}

/** The swing of a square of cloth worn as `neckwear:<name>` and given `chains`. */
function swingOf(chains: GivenChains, name: string): PiecePhysics {
  const { rest, indices } = cloth()
  const worn = `neckwear:${name}`
  return piecePhysicsFor(layer({ name: worn }), profile(part(chains, { name, layer: worn })), undefined, rest, indices, FACE)!
}

/** Swings cloth by `chains`: thrown right in a tenth of a second, then held 6 s. What each frame made of it. */
function thrown(chains: GivenChains, name = 'ribbon', each: (deformed: Float32Array, frame: number) => void = () => {}): { swing: PiecePhysics, deformed: Float32Array, rest: Float32Array } {
  const { rest } = cloth()
  const swing = swingOf(chains, name)
  const deformed = rest.slice()
  for (let f = 0; f < 366; f++) {
    const x = 150 * Math.min(1, f / 6)
    deformed.set(rest.map((v, i) => i % 2 ? v : v + x))
    swing.apply(f / 60, true, false, rest, deformed, IDENTITY)
    each(deformed, f)
  }
  return { swing, deformed, rest }
}

test('a vertex goes with its nearest place on the nearest chain; what is past a root is held', () => {
  const { rest, across } = cloth()
  const { start, joint, share } = chainWeights([line(50, 40, 50, 200, 4), line(150, 40, 150, 200, 4)], rest)
  const of = (x: number, y: number) => {
    const v = (y / 10) * across + x / 10
    return new Map(Array.from({ length: start[v + 1]! - start[v]! }, (_, i) => [joint[start[v]! + i]!, share[start[v]! + i]!]))
  }
  assert.deepEqual([...of(50, 80)], [[1, 1]], 'on a joint, that joint\'s')
  assert.deepEqual([...of(50, 60)].map(([j, w]) => [j, Math.round(w * 100)]), [[1, 50]], 'half way to it from the root, half of it')
  for (const [x, y] of [[50, 0], [0, 30]] as const) assert.ok([...of(x, y).values()].reduce((a, b) => a + b, 0) < 0.08, `over the root and beside it, held: ${x}, ${y}`)
  const between = of(100, 200)
  const halves = [0, 0]
  for (const [index, value] of between) halves[index < 5 ? 0 : 1]! += value
  assert.ok(Math.abs(halves[0]! - halves[1]!) < 1e-6 && between.get(4)! > 0.4, 'half way between two tails, as much of each, of their tips most')
  for (let v = 0; v < rest.length / 2; v++) {
    const sum = share.slice(start[v]!, start[v + 1]!).reduce((a, b) => a + b, 0)
    assert.ok(sum <= 1 + 1e-6, `vertex ${v} goes no further than its joints: ${sum}`)
  }
})

test('nothing jumps from one vertex to the next: between tails, and inside a bend', () => {
  const step = 1
  const { rest, across } = cloth(step)
  for (const [what, chains] of Object.entries({
    'two tails': [line(100, 0, 40, 200, 5), line(100, 0, 160, 200, 5)],
    'a right angle': [[[20, 20], [100, 20], [180, 20], [180, 100], [180, 180]]],
  } satisfies Record<string, GivenChains>)) {
    const { start, joint, share } = chainWeights(chains, rest)
    // As far as each joint swings at most: its way down its chain, turned to its limit.
    const swung = chains.flatMap(joints => alongChain(joints).along.map(at => 0.5 * at * alongChain(joints).length))
    const moved = (v: number) => {
      let sum = 0
      for (let i = start[v]!; i < start[v + 1]!; i++) sum += share[i]! * swung[joint[i]!]!
      return sum
    }
    let most = 0
    for (let v = 0; v < rest.length / 2; v++) {
      if (v % across) most = Math.max(most, Math.abs(moved(v) - moved(v - 1)))
      if (v >= across) most = Math.max(most, Math.abs(moved(v) - moved(v - across)))
    }
    assert.ok(most < 6, `${what}: ${most.toFixed(2)} px between neighbours a pixel apart`)
  }
})

test('two tails bend each its own way, the cloth between them never folded', () => {
  let least = Infinity
  const { rest, indices } = cloth()
  let apart = 0
  const { deformed } = thrown([line(100, 20, 50, 200, 5), line(100, 20, 150, 200, 5)], 'ribbon', (at) => {
    least = Math.min(least, leastArea(rest, at, indices))
    apart = Math.max(apart, Math.abs(at[(21 * 20 + 5) * 2]! - rest[(21 * 20 + 5) * 2]! - 150))
  })
  assert.ok(apart > 15, `a tail's tip swings: ${apart}`)
  assert.ok(least > 0, `no triangle turns over: ${least}`)
  assert.ok(deformed.every((v, i) => Math.abs(v - rest[i]! - (i % 2 ? 0 : 150)) < 0.5), 'and hangs as drawn again')
})

test('whatever chains are drawn, the swing stays about the cloth and comes to rest', () => {
  const zigzag: Joints = Array.from({ length: MAX_CHAIN_JOINTS }, (_, i) => [100 + (i % 2 ? 60 : -60), 10 + (i % 3) * 5])
  for (const [what, chains] of Object.entries({
    'all joints in one place': [[[100, 100], [100, 100], [100, 100]]],
    'two joints a hair apart, then far': [[[100, 0], [100, 0.001], [100, 200]]],
    'back to its root': [[[100, 0], [100, 150], [150, 80], [100, 0], [100, 1]]],
    'off the picture': [[[-9000, -9000], [16_384, 16_384]], [[100, 0], [100, 9000]]],
    'a zigzag': [zigzag],
    'as many as may be, one on another': Array.from({ length: MAX_PART_CHAINS }, () => line(100, 0, 100, 200, MAX_CHAIN_JOINTS - 1)),
  } satisfies Record<string, GivenChains>)) {
    assert.ok(areChains(chains), what)
    for (const name of ['ribbon', 'charm', 'skirt', 'cord']) {
      let most = 0
      const { deformed, rest } = thrown(chains, name, (at) => {
        for (let i = 0; i < at.length; i++) most = Math.max(most, Number.isFinite(at[i]!) ? Math.abs(at[i]! - rest0[i]! - (i % 2 ? 0 : 75)) : Infinity)
      })
      assert.ok(most < 500, `${what}, a ${name}: ${most} px off`)
      // (A charm on a chain many times her height is a slow pendulum: it is still swinging.)
      if (what !== 'off the picture') assert.ok(deformed.every((v, i) => Math.abs(v - rest[i]! - (i % 2 ? 0 : 150)) < 2), `${what}, a ${name}: at rest again`)
    }
  }
})
const rest0 = cloth().rest

test('a straight chain given swings as the player\'s own of the same joints', () => {
  const { rest } = cloth()
  const drawn = Array.from({ length: rest.length / 2 }, (_, i) => i)
  const given = part([])
  const own = new PiecePhysics('rope', pieceMaterialOf(given, 'rope'), rest, drawn, [100, 0], 300)
  const chain = own.joints()[0]!.rest
  const told = new PiecePhysics('rope', pieceMaterialOf(given, 'rope'), rest, drawn, [100, 0], 300, true, [chain])
  const [a, b] = [rest.slice(), rest.slice()]
  for (let f = 0; f < 60; f++) {
    for (const [swing, at] of [[own, a], [told, b]] as const) {
      at.set(rest.map((v, i) => i % 2 ? v : v + 40 * Math.sin(f / 8)))
      swing.apply(f / 60, true, true, rest, at, IDENTITY)
    }
    own.joints()[0]!.now!.forEach(([x, y], i) => {
      const [tx, ty] = told.joints()[0]!.now![i]!
      assert.ok(Math.hypot(x - tx, y - ty) < 0.05, `frame ${f}, joint ${i}`)
    })
  }
})

test('one straight link turns a charm whole; more bend it', () => {
  const kind = (chains: GivenChains) => swingOf(chains, 'charm').kind
  assert.equal(kind([line(100, 0, 100, 200, 1)]), 'pendant')
  assert.equal(kind([line(100, 0, 100, 200, 3)]), 'rope')
  assert.equal(kind([line(50, 0, 50, 200, 1), line(150, 0, 150, 200, 1)]), 'rope')
  const { rest } = cloth()
  let swung = 0
  thrown([line(100, 0, 100, 200, 1)], 'charm', (at) => {
    // Its foot's two corners stay as far apart.
    const [l, r] = [21 * 20 * 2, (21 * 20 + 20) * 2]
    swung = Math.max(swung, Math.abs(at[l + 1]! - at[r + 1]!))
    assert.ok(Math.abs(Math.hypot(at[r]! - at[l]!, at[r + 1]! - at[l + 1]!) - 200) < 0.1)
  })
  assert.ok(swung > 5, `it turns: ${swung}`)
  assert.equal(rest.length, 21 * 21 * 2)
})

test('chains are for a garment\'s piece and for what is worn, in a layer alone; a pair\'s halves share them out', () => {
  assert.deepEqual([
    layer(), layer({ role: 'headwear' }), layer({ role: 'earwear' }), layer({ role: 'objects' }), layer({ role: 'topwear', piece: 'topwear:bow' }),
    layer({ role: 'topwear', piece: 'topwear' }), layer({ role: 'bottomwear' }), layer({ role: 'front-hair', phys: 'hair' }), layer({ role: 'face' }), layer({ role: 'handwear' }), layer({ role: 'objects', fade: 'armVariant' }),
  ].map(takesChains), [true, true, true, true, true, false, false, false, false, false, false])
  const chains = [line(30, 0, 30, 50, 2), line(170, 0, 170, 50, 2)]
  const own = profile(part(chains, { layer: 'earwear' }))
  const half = (side: 'L' | 'R') => givenChainsOf(layer({ name: `earwear-${side}`, role: 'earwear', side, x: side === 'L' ? 0 : 100, w: 100 }), 'earwear', own)!.chains
  assert.deepEqual([half('L'), half('R')], [[chains[0]], [chains[1]]])
  assert.equal(givenChainsOf(layer(), 'neckwear:ribbon', profile(part(chains, { separate: false }))), null, 'drawn with other things')
  assert.equal(givenChainsOf(layer({ name: 'neckwear' }), 'neckwear', own), null)
})

test('a layer given chains gets a part where it has none; its own keeps what it was, and loses them again', () => {
  const chains = [line(100, 10, 100, 200, 3)]
  const made = withChains(undefined, layer(), chains)!
  assert.deepEqual(made.parts.map(({ name, layer, separate, motion, anchor, box }) => ({ name, layer, separate, motion, anchor, box })),
    [{ name: 'ribbon', layer: 'neckwear:ribbon', separate: true, motion: 'flutter', anchor: [100, 10], box: [0, 0, 200, 200] }])
  assert.equal(withChains(undefined, layer(), null), undefined)
  assert.equal(withChains(undefined, layer({ name: 'earwear', role: 'earwear', group: 'head' }), chains)!.parts[0]!.motion, 'dangle')
  const { chains: _, ...rigid } = part([], { motion: 'rigid', material: 'metal' })
  const other = { ...rigid, layer: 'headwear' }
  const given = withChains(profile(other, rigid), layer(), chains)!
  assert.deepEqual(given.parts, [other, { ...rigid, chains: [{ joints: chains[0] }] }])
  assert.deepEqual(withChains(given, layer(), null), profile(other, rigid))
})

test('a package\'s chains are held to their numbers and the canvas; what is worn is meshed for them', () => {
  const P = variant('pieces')
  const read = (chains: unknown) => isAnime25DPlayback({ ...P, partProfile: { ...P.partProfile!, parts: P.partProfile!.parts.map(own => own.layer === 'neckwear' ? { ...own, chains } : own) } })
  const joints = (n: number) => line(150, 262, 150, 286, n - 1)
  assert.equal(read([{ joints: joints(2) }]), true)
  assert.equal(read(Array.from({ length: MAX_PART_CHAINS }, () => ({ joints: joints(MAX_CHAIN_JOINTS), note: 'left alone' }))), true)
  for (const [what, chains] of Object.entries({
    'none': [],
    'too many': Array.from({ length: MAX_PART_CHAINS + 1 }, () => ({ joints: joints(2) })),
    'a joint alone': [{ joints: joints(2).slice(1) }],
    'too long': [{ joints: joints(MAX_CHAIN_JOINTS + 1) }],
    'three numbers': [{ joints: [[1, 2, 3], [4, 5, 6]] }],
    'not a number': [{ joints: [[1, 2], [3, '4']] }],
    'far off': [{ joints: [[1, 2], [3, 16_385]] }],
    'no chain': [null],
    'bare joints': [joints(2)],
    'null': null,
  })) assert.equal(read(chains), false, what)
  assert.deepEqual(chainCells({ w: 20, h: 160 }), [2, 16])
  assert.deepEqual(chainCells({ w: 160, h: 20 }), [16, 2])
  const chained = withChains(P.partProfile, P.layers.find(({ name }) => name === 'neckwear')!, [joints(4)])
  assert.deepEqual([...chainedCells(P.layers, chained)], [['neckwear', [16, 10]]])
  assert.equal(chainedCells(P.layers, P.partProfile).size, 0)
})
