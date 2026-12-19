import type { CollarClipMesh } from '../clothes/collarRuntime'
import type { Anime25DDriver } from '../motion/driver'
import type { MeropeRigManifest } from '../package/manifest/types'
import type { Anime25DPlayback } from '../package/types'
import type { TouchAtlas, TouchPaintLayer } from '../player/touchVisibility'
import type { AtlasReads } from './atlasReads'
import type { Anime25DCompiledGpuLayers, Anime25DGpuLayer } from './layerGpuBinding'
import type { Steps } from './steps'
import { buildChestWeightField, chestProfileUsesGeometryWeights } from '../body/chestPhysics'
import { disposeCollarClipMesh } from '../clothes/collarRuntime'
import { ContinuousMouthTexture, prepareContinuousMouth } from '../face/continuousMouthTexture'
import { resolveAnime25DLayerSemantics } from '../package/anime25dLayerSemantics'
import { createAtlasTexture } from '../render/webglRuntime'
import { readAtlasOnPage } from './atlasReads'
import { compileAnime25DGpuLayerSteps } from './layerGpuBinding'
import { runSteps } from './steps'

/** A package compiled for the GPU, not yet the one on screen. */
export interface PreparedLivePackage {
  resolved: Anime25DPlayback
  compiled: Anime25DCompiledGpuLayers
  texture: WebGLTexture | null
  touchAtlas: TouchAtlas | null
  /** The eyelash's line art, which the spinner sticker draws in. */
  linePixels: Uint8ClampedArray | undefined
}

export function releaseCompiledGpu(
  gl: WebGL2RenderingContext,
  layers: readonly Anime25DGpuLayer[],
  collarClip: CollarClipMesh | null,
  texture: WebGLTexture | null,
): void {
  for (const layer of layers) {
    if (layer.vertexBuffer) gl.deleteBuffer(layer.vertexBuffer)
    if (layer.uvBuffer) gl.deleteBuffer(layer.uvBuffer)
    if (layer.indexBuffer) gl.deleteBuffer(layer.indexBuffer)
    if (layer.vao) gl.deleteVertexArray(layer.vao)
    if (layer.cutTexture) gl.deleteTexture(layer.cutTexture.texture)
  }
  if (collarClip) disposeCollarClipMesh(gl, collarClip)
  if (texture) gl.deleteTexture(texture)
}

/**
 * Compile a package's layers against its atlas and read what touch and the
 * sticker need from it. A failure part-way releases what was already made.
 */
export function prepareLivePackage(
  gl: WebGL2RenderingContext,
  program: WebGLProgram,
  playback: Anime25DPlayback,
  rigManifest: MeropeRigManifest | undefined,
  image: HTMLImageElement,
  current: Anime25DDriver,
): PreparedLivePackage {
  return runSteps(prepareLivePackageSteps(gl, program, playback, rigManifest, image, current, readAtlasOnPage(image)))
}

/** prepareLivePackage as Steps (steps.ts), reading the atlas's pixels through `reads`. */
export function* prepareLivePackageSteps(
  gl: WebGL2RenderingContext,
  program: WebGLProgram,
  playback: Anime25DPlayback,
  rigManifest: MeropeRigManifest | undefined,
  image: HTMLImageElement,
  current: Anime25DDriver,
  reads: AtlasReads,
): Steps<PreparedLivePackage> {
  const resolved: Anime25DPlayback = {
    ...playback,
    layers: playback.layers.map(resolveAnime25DLayerSemantics),
  }
  const chestWeightField = chestProfileUsesGeometryWeights(
    resolved.chestProfile,
  )
    ? buildChestWeightField(rigManifest)
    : null
  yield
  const compiled = yield* compileAnime25DGpuLayerSteps(
    gl,
    program,
    resolved,
    resolved.shellProfile,
    current,
    chestWeightField,
    image,
    reads,
  )
  let texture: WebGLTexture | null = null
  try {
    yield
    texture = createAtlasTexture(gl, reads.upload, compiled.atlasPatches)
    yield
    const touchAtlas = reads.touch()
    const eyelash = resolved.layers.find((layer) => layer.role === 'eyelash')
    const linePixels = eyelash ? reads.layer(eyelash)?.pixels : undefined
    return { resolved, compiled, texture, touchAtlas, linePixels }
  } catch (error) {
    // Keep the live outfit; the not-yet-owned replacement must be released.
    releaseCompiledGpu(gl, compiled.layers, compiled.collarClip, texture)
    throw error
  }
}

/** The speaking mouth drawn live, when the portrait's speaking mouths are the import tool's. */
export function createContinuousMouth(
  gl: WebGL2RenderingContext,
  playback: Readonly<Anime25DPlayback>,
  atlas: HTMLImageElement,
  layers: readonly Anime25DGpuLayer[],
  reads: AtlasReads = readAtlasOnPage(atlas),
): ContinuousMouthTexture | null {
  const setup = prepareContinuousMouth(
    playback.layers,
    playback.anchors,
    atlas.naturalWidth || atlas.width,
    atlas.naturalHeight || atlas.height,
    reads.layer,
  )
  const layer = setup && layers.find((candidate) => candidate.source === setup.layer)
  if (!setup || !layer) return null
  const mouth = new ContinuousMouthTexture(gl, setup)
  layer.ownTexture = mouth.own
  return mouth
}

/** What touch hit-testing reads of each layer: its paint and its live mesh. */
export function touchLayersFor(
  layers: readonly Anime25DGpuLayer[],
  collarClip: CollarClipMesh | null,
): TouchPaintLayer[] {
  return layers.map((layer) => {
    const mesh =
      layer.renderKind === 'neck' && collarClip ? collarClip : layer
    return {
      paint: layer,
      mesh: {
        positions: mesh.deformed,
        atlasUvs: mesh.atlasUvs,
        indices: mesh.indices,
        layerTransform: layer.layerTransform,
      },
      ...(layer.touchAlpha ? { alpha: layer.touchAlpha } : {}),
    }
  })
}
