// Reference values from the TypeScript player's own runtime for the native ports: how a layer of hair is bound to its
// strands (`bindHair` in layerBinding.ts): each vertex's weight on each strand and how far along it it lies; and how far
// each vertex may be moved back into shape (`bindHairSurface`'s `mobility`), a front lock's held at her hairline by the
// shell's pin (`sampleAnime25DHairlinePinWeights`): along its strands' roots, or at a rectangle; each shell with its
// layers; and where its vertices are put when one side of it is swung across the other, cells turned inside out
// (`constrainHairSurface`). Run from the repository root:
// `cp rust/scripts/hair-oracle.ts src/ && pnpm exec tsx src/hair-oracle.ts > rust/fixtures/hair-oracle.json; rm src/hair-oracle.ts`.
import { buildAnime25DLayerBinding } from './mesh/layerBinding'
import { bindHairSurface, constrainHairSurface } from './hair/hairSurface'
import { sampleAnime25DHairlinePinWeights } from './head/shellDeformation'

// The face of the test manifests (`rust/src/tests/tests.rs`, `manifest`): a 300 × 400 canvas.
const face = { x0: 90, x1: 210, y0: 60, y1: 200, cx: 150, cy: 130 }
const layer = (name: string, role: string, [x, y, w, h]: number[], strands: number[][]) => ({
  name, role, group: 'head', side: null, fade: null, phys: 'hair', x, y, w, h, z: 0, depth: 1,
  atlas: { x: 0, y: 0, w: 0.5, h: 0.5 }, strands: strands.map(([sx, rootY, tipY]) => ({ x: sx, rootY, tipY })),
})
const layers = [
  // One strand longer than her face: a side lock, whose far hair goes with her head.
  layer('front-hair-1', 'front-hair', [150, 20, 120, 300], [[250.3, 31, 289]]),
  // Two strands, shorter than her face.
  layer('front-hair-2', 'front-hair', [60, 30, 150, 200], [[90.7, 31, 181], [161.2, 31, 152]]),
  // Her back hair: five strands of their own lengths, the first a stray end, its depth measured along a longer strand.
  layer('back-hair', 'back-hair', [20, 10, 260, 360], [[41.5, 200, 204], [98.2, 40, 330], [151, 15, 360], [203.7, 22, 340], [260.4, 60, 300]]),
  // Hair further than about four sigma (two spacings) from every strand is weighed on none: a side lock's goes with her head,
  // a shorter lock's swings with its one strand as far as it would, and a lock of more strands keeps their own
  // weights unshared.
  layer('front-hair-3', 'front-hair', [0, 40, 300, 260], [[295.5, 41, 290]]),
  layer('front-hair-4', 'front-hair', [0, 40, 300, 100], [[295.5, 41, 120]]),
  layer('back-hair-2', 'back-hair', [0, 10, 300, 300], [[280.5, 20, 250], [290.2, 15, 280]]),
  // Two strands close together (a sigma under six) over a lock wide of them: the hairline under hair further than
  // about four sigma from both is the nearest strand's root (each of its own height, neither the head's), not their mean.
  layer('front-hair-5', 'front-hair', [0, 30, 300, 120], [[200.5, 45, 140], [210.2, 70, 135]]),
  // And hair between two strands about eight sigma apart (three close together keep the sigma at six), each a little
  // past four sigma: weighed on both, but too little (under 1e-6 in all) to be their mean; its hairline is the nearer's.
  layer('front-hair-7', 'front-hair', [80, 30, 120, 120], [[103, 40, 140], [113, 42, 140], [123, 44, 140], [173, 80, 140]]),
  // A lock hung well below its strands' roots (more than two rows under them everywhere) is held nowhere: it has no
  // pin at all (null, not a pin of nothing), and all of it moves as far along as it lies.
  layer('front-hair-8', 'front-hair', [60, 160, 180, 100], [[100.5, 40, 250], [200.5, 45, 255]]),
  // A stray end between two long locks; rear hair that is short all over, whose strands keep each its own depth; a
  // strand of 0.47 face heights, just too long to be a stray end; and a stray end of 0.44 midway between two long locks.
  layer('back-hair-3', 'back-hair', [60, 30, 120, 180], [[70.5, 40, 180], [130.2, 120, 150], [165.7, 60, 200]]),
  layer('back-hair-4', 'back-hair', [60, 30, 120, 90], [[80.5, 40, 100], [150.2, 80, 110]]),
  layer('back-hair-5', 'back-hair', [60, 30, 120, 180], [[70.5, 40, 180], [130.2, 100, 165.8], [165.7, 60, 200]]),
  layer('back-hair-6', 'back-hair', [60, 30, 120, 180], [[70, 40, 180], [120, 100, 161.6], [170, 60, 200]]),
  // Long twin tails, tied beside her face, which a turn of her head bends besides (twinTails.ts).
  layer('back-hair-7', 'back-hair', [10, 60, 280, 260], [[45, 130, 290], [255, 135, 300]]),
]
// The shell of the test manifests (`rust/src/tests/tests.rs`, `shell`), its hairline pin on: held along the locks' roots.
const shellProfile = {
  version: 1, source: 'anchor-derived', enabled: true, blend: 0.5,
  head: { centerX: 150, centerY: 130, radiusX: 110, radiusY: 120, radiusZ: 90 },
  hair: {
    centerX: 150, centerY: 120, radiusX: 125, radiusY: 135, radiusZ: 95, frontGap: 0.18, frontBulge: 1, backDepth: 0.35, crownRound: 0.22,
    hairlinePin: { enabled: true, centerX: 0, centerY: -0.45, halfWidth: 1.1, halfHeight: 0.32, feather: 0.06 },
  },
  faceProfile: {
    enabled: true, startY: 60, endY: 200,
    points: [{ v: 0.06, z: 0.1 }, { v: 0.45, z: 0.02 }, { v: 0.6, z: 0.3 }, { v: 0.7, z: 0.06 }, { v: 0.9, z: 0.14 }],
  },
}
// A shell held at a rectangle about her hairline instead (`mode: 'rectangle'`), set a little off her middle, its edge
// feathered wide, so a front lock across it is held in its corners as well as along its sides.
const rectangleShellProfile = {
  ...shellProfile,
  hair: { ...shellProfile.hair, hairlinePin: { enabled: true, mode: 'rectangle', centerX: 0.05, centerY: -0.45, halfWidth: 0.9, halfHeight: 0.32, feather: 0.4 } },
}
const rectangleLayers = [
  layer('front-hair-6', 'front-hair', [0, 0, 300, 170], [[60.5, 10, 150], [150.2, 5, 165], [240.7, 12, 155]]),
  // And one hung below the rectangle and past its feather: held nowhere either.
  layer('front-hair-9', 'front-hair', [40, 180, 220, 90], [[90.5, 182, 260], [210.5, 185, 265]]),
]
const bind = (layers: ReturnType<typeof layer>[], shellProfile: unknown) => layers.map((source) => {
  const b = buildAnime25DLayerBinding({ source: source as never, canvasWidth: 300, face, layerZ: 0 })
  // As layerGpuAssembly binds it: pinned on a front lock only.
  const pins = source.role === 'front-hair' ? sampleAnime25DHairlinePinWeights(b.rest, source as never, b.rows, shellProfile as never) : null
  const surface = bindHairSurface(b.rest, b.indices, b.alongStrand!, pins)
  for (let v = 0; v < b.alongStrand!.length; v++) surface.candidate[v * 2] += (b.rest[v * 2] < source.x + source.w / 2 ? 0.9 : -0.2) * source.w * b.alongStrand![v] ** 2
  const swung = Array.from(surface.candidate)
  constrainHairSurface(surface)
  return {
    layer: source, rest: Array.from(b.rest), weights: Array.from(b.strandWeights!), along: Array.from(b.alongStrand!),
    pins: pins && Array.from(pins), mobility: Array.from(surface.mobility), swung, settled: Array.from(surface.candidate),
  }
})
console.log(JSON.stringify({
  face,
  shells: [{ shellProfile, layers: bind(layers, shellProfile) }, { shellProfile: rectangleShellProfile, layers: bind(rectangleLayers, rectangleShellProfile) }],
}))
