// Reference values from the TypeScript player's own runtime for the native ports: how a layer of hair is bound to its
// strands (`bindHair` in layerBinding.ts): each vertex's weight on each strand and how far along it it lies. Run from
// the repository root:
// `cp rust/scripts/hair-oracle.ts src/ && pnpm exec tsx src/hair-oracle.ts > rust/fixtures/hair-oracle.json; rm src/hair-oracle.ts`.
import { buildAnime25DLayerBinding } from './anime25drig/layerBinding'

// The face of the test manifests (`rust/src/tests.rs`, `manifest`): a 300 × 400 canvas.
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
  // Her back hair: five strands of their own lengths.
  layer('back-hair', 'back-hair', [20, 10, 260, 360], [[41.5, 200, 204], [98.2, 40, 330], [151, 15, 360], [203.7, 22, 340], [260.4, 60, 300]]),
]
const out = layers.map((source) => {
  const b = buildAnime25DLayerBinding({ source: source as never, canvasWidth: 300, face, layerZ: 0 })
  return { layer: source, rest: Array.from(b.rest), weights: Array.from(b.strandWeights!), along: Array.from(b.alongStrand!) }
})
console.log(JSON.stringify({ face, layers: out }))
