// Reference values from the TypeScript player's own runtime for the native ports: where her face's vertices rest and
// where each reads the atlas (`buildAnime25DLayerBinding`, `gridBinding` in layerBinding.ts), its grid cut along her
// face's profile (`face-profile-grid`): the cuts in doubles, each vertex kept in singles and its place in the atlas
// worked out from the cut as it is. The face of `rust/fixtures/bake-figure`, as the package has it and moved to a
// place singles cannot hold. Run from the repository root:
// `cp rust/scripts/mesh-oracle.ts src/ && pnpm exec tsx src/mesh-oracle.ts > rust/fixtures/mesh-oracle.json; rm src/mesh-oracle.ts`.
import { readFileSync } from 'node:fs'
import { buildAnime25DLayerBinding } from './anime25drig/layerBinding'
import { readAnime25DPlayback } from './anime25drig/packageFormat'

const manifest = JSON.parse(readFileSync('rust/fixtures/bake-figure/manifest.json', 'utf8'))
// The face as the package has it, and moved and resized to a place a single cannot hold (`MOVED` in the Rust test).
const MOVED = { x: 74.1, y: 40.3, w: 152.7, h: 180.9 }
const out: Record<string, unknown> = { place: MOVED }
for (const [name, place] of [['package', null], ['moved', MOVED]] as const) {
  const document = structuredClone(manifest.anime25dPlayback)
  const face = document.layers.find((l: { role: string }) => l.role === 'face')
  if (place) Object.assign(face, place)
  const playback = readAnime25DPlayback(document)
  const shell = playback.shellProfile
  const source = playback.layers.find(l => l.role === 'face')!
  const binding = buildAnime25DLayerBinding({
    source,
    canvasWidth: playback.pixelCanvas.width,
    face: playback.anchors.face,
    layerZ: typeof source.z === 'number' && Number.isFinite(source.z) ? source.z : playback.layers.indexOf(source),
    faceShell: shell.enabled && shell.blend > 0 ? shell : undefined,
    figure: false,
  })
  out[name] = { rest: Array.from(binding.rest), uv: Array.from(binding.atlasUvs) }
}
console.log(JSON.stringify(out))
