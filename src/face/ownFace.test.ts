import type { Anime25DDriver } from '../motion/driver'
import type { MouthMorphState } from './mouthRuntime'
import type { OwnMouthPart } from './ownMouth'
import assert from 'node:assert/strict'
import test from 'node:test'
import { layAlongLips } from '../mesh/lipMesh'
import { IDENTITY_DRIVER } from '../motion/driver'
import { isOwnFace, ownFaceCells } from '../package/ownFace'
import { Anime25DFaceFrames } from './faceFrames'
import { mouthOpenMix, resolveMouthMorph } from './mouthRuntime'
import { CURVE_STEPS, lineAt } from './ownCurve'
import { bindOwnEye, deformOwnEyePoint, ownEyeOpening, poseOwnEye } from './ownEye'
import { poseOwnFace } from './ownFace'
import { EYE_ANCHOR, OWN_CLIPS, ownEye, ownFace, ownLayers, ownMouth } from './ownFace.test-support'
import { bindOwnMouth, deformOwnMouthPoint, ownMouthBoxes, ownMouthFull, poseOwnMouth, readOwnMouth } from './ownMouth'

const near = (a: number, b: number, by: number, what: string) => assert.ok(Math.abs(a - b) <= by, `${what}: ${a} against ${b}`)
const driver = (change: Partial<Anime25DDriver> = {}): Anime25DDriver => ({ ...IDENTITY_DRIVER, ...change })
const lids = (lid: number): Partial<Anime25DDriver> => ({ lidL: lid, lidR: lid })

function eyeAt(change: Partial<Anime25DDriver>, two = false) {
  const eye = bindOwnEye(ownEye('R', two), 'R', EYE_ANCHOR.R)
  poseOwnEye(eye, driver(change), 1)
  return { eye, move: (part: 'lash' | 'white' | 'smile' | 'shut', x: number, y: number) => {
    const point = { x, y }
    deformOwnEyePoint(eye, part, point)
    return point
  } }
}

test('an open eye lies as it is drawn', () => {
  const { eye, move } = eyeAt({})
  assert.deepEqual(eye.now.opacity, { lash: 1, white: 1, smile: 0, shut: 0 })
  for (const part of ['lash', 'white'] as const) {
    for (const [x, y] of [[30, -5], [55, -24], [80, -36], [80, 10], [105, 25], [128, 2]] as const) {
      const at = move(part, x, y)
      near(at.x, x, 1e-6, `${part} x`)
      near(at.y, y, 1e-6, `${part} y`)
    }
  }
})

test('a closing eye only ever closes, and its white never shows over its lash', () => {
  let last = Infinity
  for (let lid = 1; lid >= 0; lid -= 0.02) {
    const { eye, move } = eyeAt(lids(lid))
    const { now } = eye
    const open = lineAt(now.lower.y, 0.5) - lineAt(now.upper.y, 0.5)
    assert.ok(open <= last + 1e-9, `lid ${lid}`)
    last = open
    for (const x of [40, 60, 80, 100, 120]) {
      const t = (x - now.upper.x0) / (now.upper.x1 - now.upper.x0)
      // A strip of the white drawn far over the lash (as some cuts have) is under the lash from the first of the closing.
      if (now.open < 0.9) assert.ok(move('white', x, -44).y >= lineAt(now.upper.y, t) - 8, `white at ${x}, lid ${lid}`)
      assert.ok(move('white', x, 20).y >= move('white', x, -20).y - 1e-9)
    }
    assert.ok(now.opacity.lash > 0.99 || now.opacity.smile > 0.99, `something whole is drawn at lid ${lid}`)
  }
  assert.ok(last < 1e-6)
})

test('the ink of the outer corner folds up with the lids, and never hangs under them', () => {
  let first = 0
  let last = Infinity
  for (let lid = 1; lid >= 0.3; lid -= 0.05) {
    const { eye, move } = eyeAt(lids(lid))
    // Under the corner itself, a little inside it, and between the lids.
    const hangs = [[128, 6], [122, 10], [118, 6]].map(([x, y]) => {
      const at = move('lash', x!, y!)
      return at.y - lineAt(eye.now.upper.y, (at.x - eye.now.upper.x0) / (eye.now.upper.x1 - eye.now.upper.x0))
    })
    const most = Math.max(...hangs)
    assert.ok(most <= last + 0.05, `lid ${lid}: ${most} after ${last}`)
    first ||= most
    last = most
  }
  assert.ok(last < first / 2, `${last} of ${first}`)
})

test('eyes opened wide do not tear the ink of the outer corner', () => {
  const { move } = eyeAt({ ...lids(1), eyeWide: 1 })
  let last = move('lash', 100, 6).y
  for (let x = 100.5; x <= 135; x += 0.5) {
    const { y } = move('lash', x, 6)
    assert.ok(Math.abs(y - last) < 1.5, `at ${x}: ${last} to ${y}`)
    last = y
  }
})

test('shut, the line lies on its own curve: the closed one at rest, the smile smiling; one drawing serves both', () => {
  const own = ownEye('R')
  const middle = (curve: { y: number[] }) => curve.y[16]!
  for (const [smile, curve] of [[0, own.shutLine], [1, own.smileLine]] as const) {
    const { eye, move } = eyeAt({ ...lids(0), eyeSmile: smile })
    assert.deepEqual(eye.now.opacity, { lash: 0, white: 0, smile: 1, shut: 0 })
    near(move('smile', 80, middle(own.smileLine)).y, middle(curve), 1e-6, `smile ${smile}`)
  }
  assert.equal(eyeAt(lids(0), true).eye.now.opacity.shut, 1)
  const smiling = eyeAt({ ...lids(0), eyeSmile: 1 }, true).eye.now.opacity
  assert.deepEqual([smiling.shut, smiling.smile], [0, 1])
})

test('a lid opens an eye as a squint does down to where it shuts', () => {
  assert.equal(ownEyeOpening(1, 0.3), 1)
  assert.equal(ownEyeOpening(0, 0.3), 0)
  near(ownEyeOpening(0.5, 0.3), 1 - 0.85 / 2, 1e-9, 'half')
})

test('a squint brings the lower lid up towards the upper one', () => {
  const still = eyeAt({}).eye.now
  const squinting = eyeAt(lids(0.4)).eye.now
  assert.ok(lineAt(squinting.lower.y, 0.5) < lineAt(still.lower.y, 0.5) - 2)
  assert.ok(lineAt(squinting.lower.y, 0.5) > lineAt(squinting.upper.y, 0.5))
})

test('a smile lifts the lower lid, and leaves the corners', () => {
  const still = eyeAt({}).eye.now
  const smiling = eyeAt({ eyeSmile: 0.8 }).eye.now
  assert.ok(lineAt(smiling.lower.y, 0.5) < lineAt(still.lower.y, 0.5) - 4)
  near(lineAt(smiling.lower.y, 0), lineAt(still.lower.y, 0), 2, 'corner')
})

function mouthAt(change: Partial<Anime25DDriver> & { openMix: number, wide?: number, round?: number, narrow?: number, cry?: number, maniac?: number }, own = ownMouth(), roll = 0) {
  const { openMix, wide = 0, round = 0, narrow = 0, cry = 0, maniac = 0, ...drive } = change
  const mouth = bindOwnMouth(own, { cos: Math.cos(roll), sin: Math.sin(roll) })
  poseOwnMouth(mouth, {
    driver: driver(drive),
    morph: { openMix, wide, round, narrow } as never,
    maniac,
    cry,
    jawDrop: 0,
    time: 0,
    anchors: { mouth: { cx: 0, cy: 100 }, faceScale: 1 } as never,
  })
  const { upper, lower } = mouth.now
  let height = 0
  for (let i = 0; i <= CURVE_STEPS; i++) height = Math.max(height, lower.y[i]! - upper.y[i]!)
  return { mouth, width: upper.x1 - upper.x0, height, move: (part: OwnMouthPart, x: number, y: number) => {
    const point = { x, y }
    deformOwnMouthPoint(mouth, part, point, { cx: 0, cy: 100 })
    return point
  } }
}

test('a mouth speaks at the size it had, however loud, and opens as drawn only for a laugh or a start', () => {
  const { talk, ah } = ownMouth()
  for (const [shape, change] of [['open', {}], ['wide', { wide: 1 }], ['round', { round: 1 }], ['narrow', { narrow: 1 }]] as const) {
    const { width, height } = mouthAt({ jaw: 1, openMix: 1, ...change })
    near(width, talk[shape][0], 0.01, `${shape} width`)
    near(height, talk[shape][1], talk[shape][1] * 0.12, `${shape} height`)
  }
  for (const [what, change] of [['a laugh', { eyeSmile: 1 }], ['a start', { eyeWide: 0.6 }]] as const) {
    const { width, height, move } = mouthAt({ jaw: 1, openMix: 1, ...change })
    near(width, ah.x1 - ah.x0, 0.01, `${what}: width`)
    near(height, 50, 0.5, `${what}: height`)
    if (what === 'a start') near(move('line', 0, 142).y, 142, 0.01, 'the lower lip as drawn')
  }
  assert.equal(ownMouthFull({ jaw: 1, eyeSmile: 0.4, eyeWide: 0.1 }), 0)
  assert.equal(ownMouthFull({ jaw: 0.5, eyeSmile: 1, eyeWide: 1 }), 0)
})

test('a shape\'s corners are where it has them from a small opening on; shut, the lips are as drawn', () => {
  const { talk, rest } = ownMouth()
  for (const shape of ['wide', 'round', 'narrow'] as const) {
    near(mouthAt({ openMix: 0, [shape]: 1 }).width, rest.x1 - rest.x0, 1e-9, `${shape}, shut`)
    for (const jaw of [0.2, 0.3, 0.6, 1]) near(mouthAt({ jaw, openMix: mouthOpenMix(driver({ jaw })), [shape]: 1 }).width, talk[shape][0], 1e-9, `${shape}, jaw ${jaw}`)
    // Shut, a face coming over it takes the lips to its own width, not to the shape's on the way.
    for (const face of ['maniac', 'cry'] as const) {
      const [from, to] = [0, 1].map(by => mouthAt({ openMix: 0, [shape]: 1, [face]: by }).width) as [number, number]
      for (const by of [0.1, 0.2, 0.3]) {
        const { width } = mouthAt({ openMix: face === 'maniac' ? by : 0, [shape]: 1, [face]: by })
        assert.ok(width > Math.min(from, to) - 16 && width < Math.max(from, to) + 1, `${shape}, ${face} ${by}: ${width}, ${from} to ${to}`)
      }
    }
  }
  // A plain open mouth goes on widening with the opening.
  const plain = [0, 0.12, 0.3, 0.6, 1].map(openMix => Math.abs(mouthAt({ openMix }).width - talk.open[0]))
  for (let i = 1; i < 4; i++) assert.ok(plain[i]! < plain[i - 1]! - 1e-6, plain.join(' '))
})

test('on a face drawn tilted the mouth keeps the face\'s tilt, whatever it says and however its vowels were drawn', () => {
  const roll = -0.15
  const slanted = (x0: number, x1: number, y: number[], by: number) => y.map((v, i) => v + by * (x1 - x0) * (i / (y.length - 1) - 0.5))
  const { rest, ah, ee, ...drawn } = ownMouth()
  const own = {
    ...drawn,
    rest: { ...rest, y: slanted(rest.x0, rest.x1, rest.y, Math.tan(roll)) },
    // (An image model draws a mouth nearer level than the face it is in.)
    ah: { ...ah, upper: slanted(ah.x0, ah.x1, ah.upper, 0.02), lower: slanted(ah.x0, ah.x1, ah.lower, 0.02) },
    ee: { ...ee, upper: slanted(ee.x0, ee.x1, ee.upper, -0.05), lower: slanted(ee.x0, ee.x1, ee.lower, -0.05) },
  }
  const shut = mouthAt({ openMix: 0 }, own, roll).move('closed', 12, 97)
  near(shut.x, 12, 1e-6, 'shut, it lies as drawn')
  near(shut.y, 97, 0.05, 'shut, it lies as drawn')
  const corners = (change: Parameters<typeof mouthAt>[0]) => {
    const { move } = mouthAt(change, own, roll)
    const [left, right] = [move('line', ah.x0, own.ah.upper[0]!), move('line', ah.x1, own.ah.upper.at(-1)!)]
    return Math.atan2(right.y - left.y, right.x - left.x)
  }
  for (const smile of [{}, { lipCurve: 0.6 }, { jaw: 1, eyeSmile: 1 }]) {
    for (const shape of [{}, { wide: 1 }, { round: 1 }, { narrow: 1 }, { cry: 1 }, { maniac: 1 }]) {
      for (const openMix of [0.1, 0.4, 1]) near(corners({ openMix, ...shape, ...smile }), roll, 0.02, JSON.stringify({ openMix, ...shape, ...smile }))
    }
  }
})

test('a closed line whose ends hook under the ink is not hooked the other way as the lips part', () => {
  const drawn = ownMouth()
  const hooked = { ...drawn, rest: { ...drawn.rest, y: drawn.rest.y.map((y, i, all) => i === 0 || i === all.length - 1 ? y + 6 : y) } }
  const { move } = mouthAt({ openMix: 0.2 }, hooked)
  // Ink straight across at 100, where the line under it falls away at its ends.
  const place = (x: number) => move('closed', x, 100).y
  near(place(-30) - place(-24), place(-24) - place(-18), 1.5, 'the ink runs on straight to its end')
})

test('shut, the mouth is its closed line; opening, one of the two is whole from first to last', () => {
  const shut = mouthAt({ openMix: 0 })
  assert.deepEqual([shut.mouth.now.closedShown, shut.mouth.now.openShown], [1, 0])
  const rest = shut.move('closed', 10, 101)
  near(rest.x, 10, 1e-6, 'x')
  near(rest.y, 101, 1e-6, 'y')
  for (let open = 0; open <= 1; open += 0.02) {
    const { closedShown, openShown } = mouthAt({ openMix: open }).mouth.now
    assert.ok(Math.max(closedShown, openShown) > 0.99, `open ${open}`)
  }
})

test('speaking, the corners are up only in a smile, and down in tears', () => {
  // How far down the opening the corners lie: 0 at the top of the upper lip, 1 at the bottom of the lower one.
  const corner = (change: Parameters<typeof mouthAt>[0]) => {
    const { upper, lower } = mouthAt(change).mouth.now
    const top = Math.min(...upper.y)
    return ((upper.y[0]! + lower.y[0]!) / 2 - top) / (Math.max(...lower.y) - top)
  }
  for (const shape of [{}, { wide: 1 }, { narrow: 1 }]) {
    const still = corner({ openMix: 1, ...shape })
    assert.ok(still > 0.3 && still < 0.6, `still ${still}`)
    for (const smile of [{ lipCurve: 0.6 }, { eyeSmile: 0.6 }]) assert.ok(corner({ openMix: 1, ...shape, ...smile }) < still - 0.12)
  }
  assert.ok(corner({ openMix: 1, cry: 1, jaw: 0.5 }) > 0.85)
})

test('the teeth show only where a mouth has the room and the shape for them', () => {
  const teeth = (change: Parameters<typeof mouthAt>[0]) => mouthAt(change).mouth.now.teeth
  assert.ok(teeth({ openMix: 1 }) > 3)
  for (const change of [{ openMix: 1, round: 1 }, { openMix: 1, narrow: 1 }, { openMix: 0.2 }, { openMix: 1, cry: 1 }]) assert.equal(teeth(change), 0)
})

test('the outline keeps its thickness at every size, and the teeth hang from the upper lip', () => {
  for (const openMix of [0.3, 0.5, 1]) {
    const { mouth, move } = mouthAt({ jaw: openMix, openMix })
    near(move('line', 0, 92 + 1.5).y - move('line', 0, 92).y, 1.5, 0.35, `upper lip, open ${openMix}`)
    near(move('line', 0, 142).y - move('line', 0, 142 - 1.5).y, 1.5, 0.35, `lower lip, open ${openMix}`)
    near(move('teeth', 0, 92).y, lineAt(mouth.now.upper.y, 0.5), 1e-6, 'teeth')
    near(move('tongue', 0, 142).y, lineAt(mouth.now.lower.y, 0.5), 1e-6, 'tongue')
  }
})

test('a maniac and a crying face part way into each other keep the mouth where it is', () => {
  const by = 600
  const own = ownMouth()
  const moved = <T extends { x0: number, x1: number }>(line: T): T => ({ ...line, x0: line.x0 + by, x1: line.x1 + by })
  const away = { ...own, rest: moved(own.rest), ah: moved(own.ah), ee: moved(own.ee) }
  for (const cry of [0, 0.5, 1]) {
    for (const maniac of [0, 0.25, 0.5, 1]) {
      const { upper, lower } = mouthAt({ jaw: 1, openMix: 1, cry, maniac }, away).mouth.now
      near((upper.x0 + upper.x1) / 2, by, 1, `cry ${cry}, maniac ${maniac}`)
      const middle = (lineAt(upper.y, 0.5) + lineAt(lower.y, 0.5)) / 2
      assert.ok(middle > 90 && middle < 130, `cry ${cry}, maniac ${maniac}: ${middle}`)
    }
  }
})

test('other drawings of the mouth are sized by the mouth that speaks, and by the lips in a laugh', () => {
  const { talk } = ownMouth()
  const boxes = ownMouthBoxes(bindOwnMouth(ownMouth()))
  for (const [box, size] of [['ordinary', talk.open], ['wide', talk.wide], ['round', talk.round], ['narrow', talk.narrow]] as const) {
    assert.deepEqual([boxes[box].w, boxes[box].h], size, box)
    near(boxes[box].x + boxes[box].w / 2, 0, 1e-9, box)
  }
  const { mouth, width, height } = mouthAt({ jaw: 1, openMix: 1, eyeSmile: 1 })
  const talking = { centerX: 0, centerY: 105, width: 32, height: 24, openCenterY: 105, openHeight: 24 }
  const morph = { ...talking } as MouthMorphState
  readOwnMouth(mouth, morph, 0)
  assert.deepEqual(morph, talking)
  readOwnMouth(mouth, morph, 1)
  near(morph.width, width, 1e-9, 'width')
  near(morph.height, height, 2, 'height')
})

test('an artist\'s own maniac mouth keeps its size beside an own mouth', () => {
  const layers = ownLayers()
  const maniac = { ...layers[0]!, name: 'mouth-maniac', role: 'mouth-maniac', fade: 'mouthManiac', x: -40, y: 90, w: 80, h: 45 }
  const anchors = {
    face: { x0: -160, x1: 160, y0: -160, y1: 200, cx: 0, cy: 20 }, mouth: { x0: -30, x1: 30, y0: 94, y1: 106, cx: 0, cy: 100 }, eyeL: EYE_ANCHOR.L, eyeR: EYE_ANCHOR.R, faceScale: 1,
  }
  const current = driver({ maniac: 1, eyeSmile: 1, jaw: 1 })
  const frames = new Anime25DFaceFrames(current, {} as never, { opacity: () => 1 } as never)
  const binding = frames.measure({ version: 10, layers: [...layers, maniac], anchors, mouthProfile: { bridges: [] }, drawing: { version: 1, ownFace: ownFace() } } as never)
  frames.bind(binding)
  const morph = binding.deformationFrame.morph
  resolveMouthMorph(binding.mouthMorphSources, current, anchors.mouth as never, anchors.face as never, morph)
  poseOwnFace(binding.own!, { driver: current, morph, opacity: { maniac: 1 } as never, jawDrop: 0, time: 0, anchors: anchors as never })
  assert.ok(morph.width > 75 && morph.height > 40, `${morph.width}×${morph.height}`)
})

test('a mouth\'s mesh runs along its lips, inside its cut, its vertices as many', () => {
  const [cols, rows] = [32, 20]
  const source = { x: -36, y: 88, w: 72, h: 58, atlas: { x: 0.25, y: 0.5, w: 0.25, h: 0.25 } }
  const binding = { cols, rows, rest: new Float32Array((cols + 1) * (rows + 1) * 2), atlasUvs: new Float32Array((cols + 1) * (rows + 1) * 2) }
  layAlongLips(binding as never, source, ownMouth())
  const at = (col: number, row: number) => [binding.rest[(row * (cols + 1) + col) * 2]!, binding.rest[(row * (cols + 1) + col) * 2 + 1]!] as const
  const mouth = ownMouth()
  for (let col = 1; col < cols; col++) {
    const [x, top] = at(col, 1)
    const t = (x + 32) / 64
    near(top, lineAt(mouth.ah.upper, t), 1e-3, `upper lip, column ${col}`)
    near(at(col, rows - 1)[1], lineAt(mouth.ah.lower, t), 1e-3, `lower lip, column ${col}`)
  }
  for (let row = 0; row <= rows; row++) {
    for (let col = 0; col <= cols; col++) {
      const [x, y] = at(col, row)
      assert.ok(x >= source.x && x <= source.x + source.w && y >= source.y && y <= source.y + source.h)
      if (col > 0) assert.ok(x >= at(col - 1, row)[0])
      if (row > 0) assert.ok(y >= at(col, row - 1)[1] - 1e-4)
      near(binding.atlasUvs[(row * (cols + 1) + col) * 2]!, 0.25 + (x - source.x) / source.w * 0.25, 1e-5, 'u')
    }
  }
})

test('an own face names layers of its own kind, each once, and lines that can be run along', () => {
  for (const two of [false, true]) {
    assert.equal(isOwnFace(ownFace(two), ownLayers(two), OWN_CLIPS), true)
    assert.equal(ownFaceCells({ version: 1, ownFace: ownFace(two) }).size, two ? 13 : 11)
  }
  const layers = ownLayers()
  const eyeOf = (change: object) => ({ version: 1, eyes: { R: { ...ownEye('R'), ...change } } })
  const mouthOf = (change: object) => ({ version: 1, mouth: { ...ownMouth(), ...change } })
  assert.equal(isOwnFace({ version: 1 }, layers), true)
  assert.equal(isOwnFace(eyeOf({}), layers), true)
  const bad: Record<string, unknown> = {
    'another version': { version: 2 },
    'a layer it has not': eyeOf({ lash: ['eyelash-X'] }),
    'the other eye\'s': eyeOf({ lash: ['eyelash-L'] }),
    'an open layer for a shut one': eyeOf({ smile: ['eyelash-R'] }),
    'an empty list': eyeOf({ shut: [] }),
    'a line of one point': eyeOf({ open: { x0: 0, x1: 10, y: [1] } }),
    'a line of no length': eyeOf({ open: { x0: 10, x1: 10, y: [1, 2] } }),
    'a line with a hole': eyeOf({ lower: { x0: 0, x1: 10, y: [1, Number.NaN] } }),
    'no thickness': eyeOf({ lashWidth: 0 }),
    'one layer twice': mouthOf({ tongue: 'mouth-own-teeth' }),
    'lips crossed': mouthOf({ ah: { ...ownMouth().ah, upper: ownMouth().ah.lower, lower: ownMouth().ah.upper } }),
    'a size of nothing': mouthOf({ talk: { ...ownMouth().talk, open: [1e-14, 10] } }),
    'a size short': mouthOf({ talk: { open: [1, 1], wide: [1, 1], round: [1, 1] } }),
  }
  for (const [what, face] of Object.entries(bad)) assert.equal(isOwnFace(face, layers, OWN_CLIPS), false, what)
})

test('an own face with a part of the old one left beside it, or its teeth uncut, is none', () => {
  const layers = ownLayers()
  const [first] = layers
  const beside = (change: object) => [...layers, { ...first!, name: 'another', side: null, ...change }] as typeof layers
  const good = (of: typeof layers, clips = OWN_CLIPS) => isOwnFace(ownFace(), of, clips)
  assert.equal(good(beside({ fade: 'mouthManiac' })), true, 'a mouth it does not draw may stay')
  for (const fade of ['mouthClose', 'mouthOpen', 'mouthWide', 'mouthRound', 'mouthNarrow']) assert.equal(good(beside({ fade })), false, fade)
  assert.equal(good(beside({ fade: 'eyeClose', side: 'L' })), false, 'a second shut eye')
  assert.equal(good(beside({ fade: 'eyeClose' })), false, 'a shut eye of no side')
  // A name is every layer that has it, whatever eye it is of.
  assert.equal(good(beside({ name: 'eyelash-L', fade: 'eyeOpen', side: 'R' })), false, 'one name on both eyes')
  assert.equal(good(beside({ name: 'eyelash-L', fade: 'eyeOpen', side: 'L' })), true)
  assert.equal(good(layers, []), false, 'no clips')
  assert.equal(good(layers, [{ ...OWN_CLIPS[0]!, layers: ['mouth-own-tongue'] }]), false, 'the teeth uncut')
  assert.equal(good(layers, [{ ...OWN_CLIPS[0]!, inside: ['mouth-own-fill', 'mouth-close'] }]), false, 'cut to more than the mouth')
})
