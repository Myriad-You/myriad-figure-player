import type { Anime25DDriver } from '../motion/driver'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { fakePage } from '../bind/atlasReads.test-support'
import { lineAt as heightAt } from '../face/ownCurve'
import { OWN_CLIPS, ownEye, ownFace, ownLayers, ownMouth } from '../face/ownFace.test-support'
import { isAnime25DPlayback } from '../package/types'
import { FigurePlayer } from '../player/player'
import { fakeCanvas, installStagePage, newGlLedger } from './stage.test-support'

// A face with its own eyes and mouth (ownFace.ts), as a whole player draws it: that a package's layers are bound as
// parts of it, posed as it, placed and shown as it, front on and turned.

/** Where the formulas' face lies on the canvas. */
const AT = { x: 250, y: 200 }
interface Curve { x0: number, x1: number }
const lineAt = <C extends Curve>(line: C): C => ({ ...line, x0: line.x0 + AT.x, x1: line.x1 + AT.x })
const down = (line: number[]) => line.map(y => y + AT.y)

function eyeAt(side: 'L' | 'R') {
  const eye = ownEye(side)
  const line = (l: typeof eye.open) => ({ ...lineAt(l), y: down(l.y) })
  return { ...eye, open: line(eye.open), shutLine: line(eye.shutLine!), smileLine: line(eye.smileLine), lower: line(eye.lower) }
}

function mouthAt() {
  const mouth = ownMouth()
  const vowel = (v: typeof mouth.ah) => ({ ...lineAt(v), upper: down(v.upper), lower: down(v.lower) })
  return { ...mouth, rest: { ...lineAt(mouth.rest), y: down(mouth.rest.y) }, ah: vowel(mouth.ah), ee: vowel(mouth.ee) }
}

/** A turn key that moves a part by `move`, squeezes it to `width` about `cx` and leans it, both ways alike. */
function key(cx: number, move: number, width: number, lean: number) {
  const box = [0, 0, 500, 400]
  const grid = 26
  const lattice = (sign: number) => {
    const back: number[] = []
    for (let j = 0; j < grid; j++) {
      for (let i = 0; i < grid; i++) {
        const [x, y] = [500 * i / (grid - 1), 400 * j / (grid - 1)]
        back.push(AT.x + cx + (x - AT.x - cx - sign * move - lean * (y - AT.y)) / width - x, 0)
      }
    }
    return { box, grid, back }
  }
  return { plus: lattice(1), minus: lattice(-1) }
}

/** `irisRise`: how much higher than the left iris the right one is drawn, as on a face drawn tilted. */
function ownPackage(irisRise = 0): any {
  const { packages } = JSON.parse(readFileSync(new URL('../../contracts/figure_package_conformance.json', import.meta.url), 'utf8')) as { packages: Record<string, any> }
  const base = structuredClone(packages.v9 ?? { ...packages.v8, version: 9 })
  const [face] = base.layers
  const eye = (side: 'L' | 'R') => {
    const cx = AT.x + (side === 'L' ? -80 : 80)
    return { x0: cx - 50, x1: cx + 50, y0: AT.y - 30, y1: AT.y + 30, icx: cx, icy: AT.y + (side === 'L' ? irisRise : -irisRise) / 2, closeY: AT.y + 12 }
  }
  const own = ownFace()
  return {
    ...base,
    version: 10,
    pixelCanvas: { width: 500, height: 600 },
    layers: [
      { ...face, x: 80, y: 40, w: 340, h: 340 },
      ...ownLayers().map(layer => ({ ...structuredClone(face), ...layer, x: layer.x + AT.x, y: layer.y + AT.y })),
    ],
    anchors: {
      ...base.anchors,
      face: { x0: 90, y0: 50, x1: 410, y1: 370, cx: 250, cy: 210 },
      neckPivot: { x: 250, y: 380 },
      neckTop: 370,
      neckBottom: 420,
      bodyPivot: { x: 250, y: 560 },
      mouth: { x0: 220, y0: 290, x1: 280, y1: 310, cx: 250, cy: 300 },
      eyeL: eye('L'),
      eyeR: eye('R'),
    },
    turnKeyforms: { 'face': key(0, 15, 0.95, 0), 'eye:L': key(-80, 20, 0.75, 0.2), 'eye:R': key(80, 20, 0.75, 0.2), 'mouth': key(0, 25, 0.8, 0.1) },
    drawing: { version: 1, ownFace: { ...own, eyes: { L: eyeAt('L'), R: eyeAt('R') }, mouth: mouthAt() }, clips: OWN_CLIPS },
  }
}

interface View { opacity: number, rest: Float32Array, placed: Float32Array }

/** Every layer two seconds into a pose. */
const drawn = (driver: Partial<Anime25DDriver>, irisRise = 0) => played(ownPackage(irisRise), [driver])

/** Every layer of a package two seconds into the last of some poses, each held as long. */
async function played(playback: any, poses: Partial<Anime25DDriver>[]): Promise<(name: string) => View> {
  const restore = installStagePage(fakePage({ width: 500, height: 600 }), true)
  const player = new FigurePlayer(fakeCanvas(newGlLedger()), playback, undefined, () => 0.5)
  try {
    await player.loadAtlas('atlas.png')
    player.resize(500, 600, 1)
    player.set({ breathing: false, idleSway: false, autoBlink: false, followPointer: false, hairWind: false } as never)
    for (const driver of poses) {
      player.set(driver as never)
      for (let i = 0; i < 120; i++) player.tick(1 / 60)
    }
    const { layers } = (player as any).stage.inspect() as { layers: ({ name: string } & View)[] }
    return name => layers.find(layer => layer.name === name)!
  } finally {
    player.dispose()
    restore()
  }
}

/** Where the vertex drawn nearest (x, y) of the formulas' face is placed. */
function placedAt({ rest, placed }: View, x: number, y: number): { x: number, y: number } {
  let at = 0
  let least = Infinity
  for (let i = 0; i < rest.length; i += 2) {
    const far = Math.hypot(rest[i]! - x - AT.x, rest[i + 1]! - y - AT.y)
    if (far < least) [at, least] = [i, far]
  }
  assert.ok(least < 5, `no vertex by ${x}, ${y}`)
  return { x: placed[at]!, y: placed[at + 1]! }
}
const curveAt = (curve: { x0: number, x1: number, y: number[] }, t: number) => [curve.x0 + (curve.x1 - curve.x0) * t, curve.y[Math.round(t * (curve.y.length - 1))]!] as const

test('an own eye closes lash and white together on its own line, and the line takes the lash\'s place', async () => {
  const { open } = ownEye('R')
  const [asDrawn, half, shut] = [await drawn({}), await drawn({ lidL: 0.35, lidR: 0.35 }), await drawn({ lidL: 0, lidR: 0 })]
  const lidOf = (view: (name: string) => View, name = 'eyelash-R') => placedAt(view(name), ...curveAt(open, 0.5)).y
  // (The eye's own white is cut by the lash as it comes down: both by one lid.)
  assert.ok(lidOf(half) - lidOf(asDrawn) > 15, `the lid came down ${lidOf(half) - lidOf(asDrawn)}`)
  assert.ok(lidOf(half, 'eyewhite-R') - lidOf(asDrawn, 'eyewhite-R') > 15)
  assert.deepEqual(['eyelash-R', 'eyewhite-R', 'eye-smile-R'].map(name => [asDrawn(name).opacity, half(name).opacity, shut(name).opacity]), [[1, 1, 0], [1, 1, 0], [0, 0, 1]])
})

test('an own mouth speaks every shape with its one drawing, whole, at the size of each', async () => {
  const { ah, talk } = ownMouth()
  const widthOf = (view: (name: string) => View) => placedAt(view('mouth-own-line'), ah.x1, ah.upper.at(-1)!).x - placedAt(view('mouth-own-line'), ah.x0, ah.upper[0]!).x
  for (const [shape, driver] of [['open', {}], ['wide', { mouthWide: 1 }], ['round', { mouthRound: 1 }]] as const) {
    const view = await drawn({ jaw: 0.8, ...driver })
    assert.deepEqual(['mouth-own-fill', 'mouth-own-line', 'mouth-close'].map(name => view(name).opacity), [1, 1, 0], shape)
    assert.ok(Math.abs(widthOf(view) - talk[shape][0]) < talk[shape][0] * 0.15, `${shape}: ${widthOf(view)} wide for ${talk[shape][0]}`)
  }
})

test('an own mouth opens along the line through the irises', async () => {
  const { ah } = ownMouth()
  for (const irisRise of [0, 24, -24]) {
    // (The irises are 160 apart.)
    const roll = Math.atan2(-irisRise, 160)
    for (const shape of [{}, { mouthWide: 1 }, { mouthRound: 1 }]) {
      const line = (await drawn({ jaw: 0.8, ...shape }, irisRise))('mouth-own-line')
      const [left, right] = [placedAt(line, ah.x0, ah.upper[0]!), placedAt(line, ah.x1, ah.upper.at(-1)!)]
      const angle = Math.atan2(right.y - left.y, right.x - left.x)
      assert.ok(Math.abs(angle - roll) < 0.02, `${JSON.stringify(shape)}: ${angle} for ${roll}`)
    }
  }
})

test('an own eye is gone while another drawing has its place', async () => {
  const own = ['L', 'R'].flatMap(side => ['eyelash', 'eyewhite', 'eye-smile'].map(name => `${name}-${side}`))
  for (const driver of [{ eyeDizzy: 1 }, { eyeSqueeze: 1 }, { eyeCry: 1 }, { silly: 1 }]) {
    const view = await drawn(driver)
    assert.deepEqual(own.filter(name => view(name).opacity > 0.01), [], JSON.stringify(driver))
  }
})

test('turned, the far eye shuts where its line is, and the mouth narrows by one share at every size', async () => {
  const { open, smileLine } = ownEye('R')
  const turn = { headYaw: 1 }
  // What the turn moves each place along the lids by: of the lash just before the line comes in, and of the line.
  const near = { lidL: 0.3, lidR: 0.3 }
  const [lash, lashTurned] = [await drawn(near), await drawn({ ...near, ...turn })].map(view => view('eyelash-R'))
  const [line, lineTurned] = [await drawn({ lidL: 0, lidR: 0 }), await drawn({ lidL: 0, lidR: 0, ...turn })].map(view => view('eye-smile-R'))
  assert.ok(lashTurned!.opacity > 0 && lineTurned!.opacity > 0)
  for (const t of [0.125, 0.5, 0.875]) {
    const moved = (front: View, turned: View, curve: typeof open) => {
      const [a, b] = [placedAt(front, ...curveAt(curve, t)), placedAt(turned, ...curveAt(curve, t))]
      return { x: b.x - a.x, y: b.y - a.y }
    }
    const [of, to] = [moved(lash!, lashTurned!, open), moved(line!, lineTurned!, smileLine)]
    assert.ok(Math.abs(of.x - to.x) < 0.6 && Math.abs(of.y - to.y) < 0.6, `at ${t}: ${of.x}, ${of.y} and ${to.x}, ${to.y}`)
  }
  const { ah } = ownMouth()
  const share = async (driver: Partial<Anime25DDriver>) => {
    const widths = [await drawn(driver), await drawn({ ...driver, ...turn })].map((view) => {
      const line = view('mouth-own-line')
      return placedAt(line, ah.x1, ah.upper.at(-1)!).x - placedAt(line, ah.x0, ah.upper[0]!).x
    })
    return widths[1]! / widths[0]!
  }
  for (const driver of [{ jaw: 0.6 }, { jaw: 0.6, mouthWide: 1 }, { jaw: 0.6, mouthRound: 1 }]) {
    const by = await share(driver)
    // (The key's own squeeze.)
    assert.ok(Math.abs(by - 0.8) < 0.01, `${JSON.stringify(driver)}: ${by}`)
  }
})

test('an own mouth is bound with its mesh along its lips as drawn', async () => {
  const { ah } = ownMouth()
  const view = await drawn({})
  for (const name of ['mouth-own-fill', 'mouth-own-line']) {
    const { rest } = view(name)
    const heights = new Map<number, number[]>()
    for (let i = 0; i < rest.length; i += 2) heights.set(rest[i]!, [...heights.get(rest[i]!) ?? [], rest[i + 1]!])
    const across = [...heights].map(([x, ys]) => [(x - AT.x - ah.x0) / (ah.x1 - ah.x0), ys] as const).filter(([t]) => t > 0 && t < 1)
    assert.ok(across.length > 20, `${name}: ${across.length} columns between the corners`)
    for (const lip of [ah.upper, ah.lower]) {
      for (const [t, ys] of across) {
        const off = Math.min(...ys.map(y => Math.abs(y - AT.y - heightAt(lip, t))))
        assert.ok(off < 0.01, `${name}, ${t} across: ${off} off the lip`)
      }
    }
  }
})

test('the lid of an own eye comes down over the iris, which keeps its height', async () => {
  const heightOf = (view: (name: string) => View) => {
    const ys = view('irides-R').placed.filter((_, i) => i % 2 === 1)
    return Math.max(...ys) - Math.min(...ys)
  }
  const [open, nearlyShut] = [heightOf(await drawn({})), heightOf(await drawn({ lidL: 0.1, lidR: 0.1 }))]
  assert.ok(open > 30 && Math.abs(nearlyShut - open) < 0.5, `${open} tall open, ${nearlyShut} nearly shut`)
})

test('an own mouth follows all that moves it, on a head with no shell too', async () => {
  // Without a shell a layer is worked out again only when something it is known to follow has changed; an own mouth's
  // corners go up as the eyes smile, which no other mouth's do.
  const flat = () => {
    const made = ownPackage()
    made.shellProfile = { ...made.shellProfile, enabled: false }
    return made
  }
  const { ah } = ownMouth()
  const speaking = { jaw: 0.5 }
  const smiling = { jaw: 0.5, eyeSmile: 1 }
  // How far the lower lip's ends are above its middle.
  const cornersOf = (view: (name: string) => View) => {
    const line = view('mouth-own-line')
    const at = (t: number) => placedAt(line, ah.x0 + (ah.x1 - ah.x0) * t, heightAt(ah.lower, t)).y
    return at(0.5) - (at(0.1) + at(0.9)) / 2
  }
  const [still, then, whole] = [await played(flat(), [speaking]), await played(flat(), [speaking, smiling]), await played(flat(), [smiling])].map(cornersOf)
  assert.ok(whole! - still! > 1, `a smile lifts the corners: ${still}, ${whole}`)
  assert.ok(Math.abs(then! - whole!) < 0.05, `smiling after a word ${then}, from the first ${whole}`)
})

test('a package whose own face would be meshed past what a figure may have is none', () => {
  // Large layers that by themselves come near it, and a hundred small lashes (a name stands for every layer that has
  // it): few vertices each, but for the cells the lines of an own face need.
  const near = (large: number, own: boolean) => {
    const made = ownPackage()
    const nose = { ...made.layers[0], name: 'nose', role: 'nose', group: 'head', w: 2350, h: 2350 }
    const lash = { ...made.layers.find((layer: { name: string }) => layer.name === 'eyelash-R'), w: 10, h: 10 }
    made.layers.push(...Array.from({ length: large }, () => nose), ...Array.from({ length: 100 }, () => lash))
    made.layers = made.layers.map((layer: object) => ({ ...layer, atlas: { x: 0, y: 0, w: 0.01, h: 0.01 } }))
    if (!own) made.drawing = { version: 1 }
    return isAnime25DPlayback(made)
  }
  assert.deepEqual([near(7, true), near(8, false), near(8, true)], [true, true, false])
})

test('a hidden layer others are cut to moves with the head, as a shown one does', async () => {
  const cut = ownPackage()
  cut.drawing.clips = [...cut.drawing.clips, { layers: ['face'], outside: ['eye-smile-R'] }]
  assert.ok(isAnime25DPlayback(cut))
  const moved = async (playback: any) => {
    const [front, turned] = [(await played(playback, [{}]))('eye-smile-R'), (await played(playback, [{ headYaw: 1 }]))('eye-smile-R')]
    assert.deepEqual([front.opacity, turned.opacity], [0, 0])
    return Math.max(...front.placed.map((at, i) => Math.abs(at - turned.placed[i]!)))
  }
  assert.ok(await moved(cut) > 5)
  // (With none cut to it, one not shown is not worked out.)
  assert.ok(await moved(ownPackage()) < 1e-3)
})
