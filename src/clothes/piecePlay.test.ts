import type { Anime25DPart, Anime25DPiece, Anime25DPlayback, Anime25DPlaybackAnchors, Anime25DPlaybackLayer } from '../package/types'
import type { CroppedLayerPixels } from '../render/webglRuntime'
import assert from 'node:assert/strict'
import test from 'node:test'
import { bindBodyTurnKeyform } from '../body/bodyTurnKeyforms'
import { drawnFor } from '../edit/editPreview'
import { bindTurnKeyform, turnKeyformOffset } from '../head/turnKeyforms'
import { resolveAnime25DLayerSemantics } from '../package/anime25dLayerSemantics'
import { bindAnime25DLayerAttachment } from './layerAttachment'
import { splitHangingParts } from './partSplit'
import { isSplitPiece, ownPieceKey, playPieces } from './piecePlay'
import { shareSurfacePatch, surfacePixels, wornSurface } from './wornSurface'

// How the player plays a figure split into pieces (docs/format.md §5.14.5).

function layer(fields: Partial<Anime25DPlaybackLayer>): Anime25DPlaybackLayer {
  return { name: 'layer', role: 'topwear', group: 'body', side: null, x: 10, y: 20, w: 4, h: 2, atlas: { x: 0, y: 0, w: 0.1, h: 0.1 }, ...fields } as Anime25DPlaybackLayer
}

function piece(fields: Partial<Anime25DPiece> & Pick<Anime25DPiece, 'id'>): Anime25DPiece {
  return { label: fields.id, kind: 'accessory', source: 'ai-vision', ...fields } as Anime25DPiece
}

function playbackOf(layers: Anime25DPlaybackLayer[], pieces?: Anime25DPiece[]): Anime25DPlayback {
  return { layers, ...(pieces ? { pieces: { version: 1, pieces } } : {}) } as unknown as Anime25DPlayback
}

/** Pixels of `w`×`h`, each one the RGBA `at` gives. */
function pixels(w: number, h: number, at: (x: number, y: number) => readonly number[]): CroppedLayerPixels {
  const out = new Uint8ClampedArray(w * h * 4)
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) out.set(at(x, y), (y * w + x) * 4)
  }
  return { pixels: out, width: w, height: h }
}

test('the worn surface: the one top layer, or a split figure\'s top pieces on one rectangle', () => {
  const one = layer({ name: 'topwear' })
  const lining = layer({ name: 'topwear-lining' })
  assert.deepEqual(wornSurface([one, lining, layer({ role: 'face', name: 'face' })], 'topwear'), [one], 'a lining is not the surface')
  const shirt = layer({ name: 'topwear:shirt', piece: 'topwear:shirt' })
  const bow = layer({ name: 'topwear:bow', piece: 'topwear:bow' })
  assert.deepEqual(wornSurface([shirt, layer({ role: 'face' }), bow], 'topwear'), [shirt, bow], 'in drawing order')
  assert.equal(wornSurface([shirt, layer({ name: 'topwear:bow', piece: 'topwear:bow', x: 11 })], 'topwear'), null, 'not on one rectangle')
  assert.equal(wornSurface([layer({ name: 'a' }), layer({ name: 'b' })], 'topwear'), null, 'two layers of a figure not split, as ever')
  assert.equal(wornSurface([shirt], 'bottomwear'), null)
})

test('the surface\'s pixels are its pieces drawn in order, at the first one\'s size', () => {
  const [base, top] = [layer({ piece: 'topwear:a' }), layer({ piece: 'topwear:b' })]
  const red = pixels(4, 2, () => [200, 0, 0, 255])
  // The top piece at half the size: its left texel opaque blue, its right one clear.
  const blue = pixels(2, 1, x => (x === 0 ? [0, 0, 200, 255] : [0, 0, 0, 0]))
  const read = (l: Anime25DPlaybackLayer) => (l === base ? red : blue)
  const drawn = surfacePixels([base, top], read)!
  assert.equal(drawn.width, 4)
  assert.deepEqual([...drawn.pixels.subarray(0, 4)], [0, 0, 200, 255])
  assert.deepEqual([...drawn.pixels.subarray(12, 16)], [200, 0, 0, 255])
  assert.equal(surfacePixels([base], read), red, 'one layer\'s are its own')
  // Repainted, each changed pixel goes to the piece on top there.
  const after = { ...drawn, pixels: drawn.pixels.slice() }
  after.pixels.set([9, 9, 9, 255], 0)
  after.pixels.set([8, 8, 8, 255], 12)
  const blueFull = pixels(4, 2, x => (x < 2 ? [0, 0, 200, 255] : [0, 0, 0, 0]))
  const shares = shareSurfacePatch([base, top], drawn, after, l => (l === base ? red : blueFull))
  assert.deepEqual(shares.map(s => s.layer), [top, base])
  assert.deepEqual([...shares[0]!.pixels.pixels.subarray(0, 4)], [9, 9, 9, 255])
  assert.deepEqual([...shares[1]!.pixels.pixels.subarray(12, 16)], [8, 8, 8, 255])
  assert.deepEqual([...shares[1]!.pixels.pixels.subarray(0, 4)], [200, 0, 0, 255], 'the base keeps what it had under the top')
})

test('a piece that follows its host is played as mounted on it, one that follows its own key takes it', () => {
  const brooch = layer({ name: 'neckwear:brooch', role: 'neckwear', piece: 'neckwear:brooch' })
  const clip = layer({ name: 'headwear:clip', role: 'headwear', group: 'head', piece: 'headwear:clip' })
  const mounted = layer({ name: 'headwear:pin', role: 'headwear', group: 'head', piece: 'headwear:pin', mount: 'face' })
  const cardigan = layer({ name: 'topwear:cardigan', piece: 'topwear:cardigan' })
  const plain = playbackOf([brooch, clip, mounted, cardigan])
  assert.equal(playPieces(plain), plain, 'without a table, the playback')
  const playback = playbackOf([brooch, clip, mounted, cardigan], [
    piece({ id: 'neckwear:brooch', follow: 'host', host: 'topwear:cardigan' }),
    piece({ id: 'headwear:clip', follow: 'own' }),
    piece({ id: 'headwear:pin', follow: 'host', host: 'back-hair' }),
    piece({ id: 'topwear:cardigan', kind: 'garment', follow: 'own' }),
  ])
  const played = playPieces(playback)
  assert.notEqual(played, playback)
  assert.equal(brooch.mount, undefined, 'the package is left as it is')
  assert.equal(played.layers[0]!.mount, 'topwear:cardigan')
  assert.equal(played.layers[1], clip)
  assert.equal(ownPieceKey(clip), 'headwear:clip')
  assert.equal(played.layers[2]!.mount, 'face', 'a layer\'s own mount comes first')
  assert.equal(ownPieceKey(mounted), undefined)
  assert.equal(ownPieceKey(cardigan), undefined, 'the worn surface takes no key of a piece\'s own')
  const hosted = playbackOf([clip], [piece({ id: 'headwear:clip', follow: 'host', host: null })])
  assert.equal(playPieces(hosted), hosted, 'with no host it plays as its family')
})

test('a piece\'s own key, where one was measured; else its family\'s', () => {
  const grid = (dx: number) => ({ box: [0, 0, 100, 100], grid: 2, back: [dx, 0, dx, 0, dx, 0, dx, 0] })
  const lattice = (dx: number) => ({ plus: grid(dx), minus: grid(dx) })
  const rest = new Float32Array([50, 50])
  const head = layer({ name: 'headwear:clip', role: 'headwear', group: 'head', piece: 'headwear:clip' })
  playPieces(playbackOf([head], [piece({ id: 'headwear:clip', follow: 'own' })]))
  const offset = (keyforms: Record<string, unknown>, of: Anime25DPlaybackLayer) => {
    const out = { x: 0, y: 0 }
    turnKeyformOffset(bindTurnKeyform(keyforms as never, of, rest)!, 0, 1, out)
    return out.x
  }
  assert.equal(offset({ 'headwear': lattice(1), 'headwear:clip': lattice(5) }, head), -5)
  assert.equal(offset({ headwear: lattice(1) }, head), -1)
  const sock = layer({ name: 'legwear:sock@l', role: 'legwear', side: 'L', piece: 'legwear:sock@l' })
  playPieces(playbackOf([sock], [piece({ id: 'legwear:sock@l', kind: 'garment', side: 'L', follow: 'own' })]))
  const bodyOffset = (keyforms: Record<string, unknown>) => {
    const out = { x: 0, y: 0 }
    turnKeyformOffset(bindBodyTurnKeyform(keyforms as never, sock, rest)!, 0, 1, out)
    return out.x
  }
  assert.equal(bodyOffset({ 'legwear': lattice(1), 'legwear:sock@l': lattice(5) }), -5)
  assert.equal(bodyOffset({ legwear: lattice(1) }), -1)
})

test('a layer that is a piece already is not cut again', () => {
  assert.equal(isSplitPiece(layer({ piece: 'topwear:brooch' })), true)
  assert.equal(isSplitPiece(layer({ piece: 'topwear' })), false, 'a class alone')
  assert.equal(isSplitPiece(layer({})), false)
  // A pink band with a gold pendant hanging from it into the clear below (as partSplit.test.ts draws one).
  const gold = pixels(60, 40, (x, y) => (x >= 16 && x < 24 && y >= 14 && y < 30 ? [210, 160, 40, 255] : y < 16 ? [240, 170, 190, 255] : [0, 0, 0, 0]))
  const host = (fields: Partial<Anime25DPlaybackLayer>) => layer({ name: 'neckwear', role: 'neckwear', x: 100, y: 100, w: 60, h: 40, ...fields })
  const part = (name: string | null): Anime25DPart => ({
    name: 'pendant', layer: name, separate: false, box: [114, 112, 126, 132], anchor: [120, 112],
    bone: 'neck', motion: 'dangle', material: 'metal', stiffness: 0.6, weight: 0.5,
  })
  const cut = (of: Anime25DPlaybackLayer, name: string | null) =>
    splitHangingParts([of], { version: 1, source: 'ai-vision', parts: [part(name)] }, { width: 1000, height: 1000 }, () => gold)
  assert.equal(cut(host({}), 'neckwear').length, 1, 'a layer of no piece is cut, as ever')
  assert.equal(cut(host({ name: 'neckwear:choker', piece: 'neckwear:choker' }), 'neckwear:choker').length, 0, 'named')
  assert.equal(cut(host({ name: 'neckwear:choker', piece: 'neckwear:choker' }), null).length, 0, 'found on top')
})

test('semantics resolution, split halves, unsplit remnants, surface mount aliases and scaled shareSurfacePatch', () => {
  // 1. An unknown-role topwear layer and a mismatched-group clip stay valid after resolveAnime25DLayerSemantics.
  const unknownTop = layer({ name: 'topwear', role: 'unknown', group: 'head', piece: undefined })
  const wrongGroupClip = layer({ name: 'headwear:bow', role: 'headwear', group: 'body', piece: 'headwear:bow' })
  const unsplitRemnant = layer({ name: 'earwear', role: 'earwear', group: 'head', piece: undefined })
  const played = playPieces(playbackOf([unknownTop, wrongGroupClip, unsplitRemnant], [
    piece({ id: 'topwear:ignored', kind: 'garment', follow: 'host', host: 'neck' }),
    piece({ id: 'headwear:bow', follow: 'own' }),
    piece({ id: 'earwear', follow: 'host', host: 'ears@l' }),
  ]))
  assert.equal(played.layers[0]!.role, 'topwear')
  assert.equal(played.layers[0]!.mount, undefined, 'resolved topwear never becomes a rigid attachment')
  const resolvedClip = resolveAnime25DLayerSemantics(played.layers[1]!)
  assert.equal(resolvedClip, played.layers[1], 'semantics resolution is already done')
  assert.equal(ownPieceKey(resolvedClip), 'headwear:bow', 'ownPieceKey survives semantics normalization')
  assert.equal(played.layers[2]!.mount, 'ears@l', 'omitted piece falls back to class-alone entry in table')

  // 2. Half layers created via drawnFor keep ownPieceKey from their package layer.
  const halfLeft = { ...resolvedClip, name: 'headwear:bow@l', side: 'L' as const }
  drawnFor(halfLeft, resolvedClip)
  assert.equal(ownPieceKey(halfLeft), 'headwear:bow', 'halved pair keeps follow: own')

  // 3. Unsplit remnant (piece omitted) alongside named piece still forms one wornSurface.
  const unsplitShirt = layer({ name: 'topwear', piece: undefined })
  const splitBow = layer({ name: 'topwear:bow', piece: 'topwear:bow' })
  assert.deepEqual(wornSurface([unsplitShirt, splitBow], 'topwear'), [unsplitShirt, splitBow])

  // 4. shareSurfacePatch with a smaller-crop upper piece returns own.width x own.height buffer without overflow.
  const red = pixels(4, 2, () => [200, 0, 0, 255])
  const halfBlue = pixels(2, 1, x => (x === 0 ? [0, 0, 200, 255] : [0, 0, 0, 0]))
  const surfaceImg = surfacePixels([unsplitShirt, splitBow], l => (l === unsplitShirt ? red : halfBlue))!
  const painted = { ...surfaceImg, pixels: surfaceImg.pixels.slice() }
  painted.pixels.set([9, 9, 9, 255], 0)
  const scaledShares = shareSurfacePatch([unsplitShirt, splitBow], surfaceImg, painted, l => (l === unsplitShirt ? red : halfBlue))
  assert.equal(scaledShares.length, 1)
  assert.equal(scaledShares[0]!.layer, splitBow)
  assert.equal(scaledShares[0]!.pixels.width, 2)
  assert.equal(scaledShares[0]!.pixels.height, 1)
  assert.deepEqual([...scaledShares[0]!.pixels.pixels.subarray(0, 4)], [9, 9, 9, 255])

  // 5. mount targeting a non-first split topwear piece binds to split[0] via surfaceAliases rather than neck.
  const cardigan = layer({ name: 'topwear:cardigan', piece: 'topwear:cardigan', x: 0, y: 100, w: 100, h: 100 })
  const neck = layer({ name: 'neck', role: 'neck', group: 'body', x: 30, y: 80, w: 40, h: 40 })
  const brooch = layer({ name: 'neckwear:pin', role: 'neckwear', group: 'body', x: 40, y: 105, w: 20, h: 20, mount: 'topwear:cardigan' })
  const anchors = { neckBottom: 120 } as unknown as Anime25DPlaybackAnchors
  const noDeform = { kind: 'head' } as never
  const attached = bindAnime25DLayerAttachment(
    brooch,
    [{ source: unsplitShirt, secondaryDeformation: noDeform }, { source: neck, secondaryDeformation: noDeform }],
    anchors,
    null,
    300,
    undefined,
    new Map([[unsplitShirt, [unsplitShirt, cardigan]]]),
  )
  assert.equal(attached?.hostSource, unsplitShirt)
})
