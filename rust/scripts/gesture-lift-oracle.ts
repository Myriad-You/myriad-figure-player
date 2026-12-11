// Reference lifts of drawn gesture arms from the TypeScript presenter (`Anime25DArmVariants`) for rust/src/tests.rs:
// each arm's `deformed` as `applyLift` writes it (its vertices as they rest, moved down by the shift), to the bit. A
// hand on her chest lifted from her left shoulder (her drawn arm's top) and a wave on her right moved whole, on a
// canvas 400 tall, raised at 1 s and put down at 3 s, then raised at 5 s and put down on the way up. Many vertices at
// odd places, so that weights kept as f64 or a shift rounded before it is added would miss on some. Run from the
// repository root:
//
//   cp rust/scripts/gesture-lift-oracle.ts src/ && pnpm exec tsx src/gesture-lift-oracle.ts > rust/fixtures/gesture-lift-oracle.json; rm src/gesture-lift-oracle.ts

import type { Anime25DGpuLayer } from './anime25drig/layerGpuBinding'
import { Anime25DArmVariants, ARM_VARIANT_RISE_SECONDS as RISE } from './anime25drig/armVariantPresenter'

function layer(source: Record<string, unknown>, rest: number[]): Anime25DGpuLayer {
  const points = Float32Array.from(rest)
  return { source: { name: source.name, fade: null, side: null, ...source }, rest: points, deformed: points, frameOpacity: 1, geometryDirty: false } as unknown as Anime25DGpuLayer
}

/** `count` points in the box (x, y, w, h), spread by a fixed sequence. */
function points(count: number, x: number, y: number, w: number, h: number): number[] {
  let seed = 7
  const next = () => (seed = (seed * 16807) % 2147483647) / 2147483647
  return Array.from({ length: count }, () => [x + w * next(), y + h * next()]).flat()
}

const arm = layer({ name: 'arm-L', role: 'handwear', side: 'L' }, [290.3, 300.7, 310.1, 300.2, 300.9, 399.3])
const chest = layer({ name: 'arm-chest-L', role: 'arm-variant', side: 'L', fade: 'armVariant', armVariant: { gesture: 'chest', lift: 'shoulder' } }, points(64, 280, 290, 120, 100))
const wave = layer({ name: 'arm-wave-R', role: 'arm-variant', side: 'R', fade: 'armVariant', armVariant: { gesture: 'wave' } }, points(64, 180, 240, 60, 90))
const layers = [arm, chest, wave]
const presenter = new Anime25DArmVariants()
presenter.adopt(presenter.measure(layers, 400))
const frames: { t: number; raised: boolean; lifted: Record<string, number[]> }[] = []
let raised = false
const request = (up: boolean) => {
  raised = up
  presenter.request('L', up ? 'chest' : null)
  presenter.request('R', up ? 'wave' : null)
}
const at = (t: number) => {
  for (const each of layers) each.frameOpacity = each.source.fade === 'armVariant' ? 0 : 1
  presenter.applyOpacity(t)
  presenter.applyLift(t)
  frames.push({ t, raised, lifted: { 'arm-chest-L': Array.from(chest.deformed), 'arm-wave-R': Array.from(wave.deformed) } })
}
request(true)
for (const share of [0, 0.13, 0.57, 0.9]) at(1 + RISE * share)
request(false)
for (const share of [0, 0.31, 0.77]) at(3 + RISE * share)
// Down, hidden; raised again and put down halfway up: down from where it is.
at(4)
request(true)
for (const share of [0, 0.37]) at(5 + RISE * share)
request(false)
for (const share of [0.41, 0.6, 0.83]) at(5 + RISE * share)
process.stdout.write(`${JSON.stringify({
  about: 'rust/scripts/gesture-lift-oracle.ts: the TypeScript presenter\'s lifts of two drawn gesture arms (`layers`, their vertices as they rest), raised at 1 s and put down at 3 s, raised at 5 s and put down at 5 s + 0.41 of the rise, on a canvas 400 tall: at each frame\'s `t`, whether both are asked up (`raised`) and each arm\'s `deformed`.',
  canvasHeight: 400,
  layers: layers.map((l) => ({ name: l.source.name, role: l.source.role, side: l.source.side, armVariant: l.source.armVariant ?? null, rest: Array.from(l.rest) })),
  frames,
})}\n`)
