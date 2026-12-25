import type { CarriedPieces } from '../arms/armCarried'
import type { Anime25DArmVariants, ArmVariantBinding } from '../arms/armVariantPresenter'
import type { AtlasReads } from '../bind/atlasReads'
import type { PreparedLivePackage } from '../bind/playerPackage'
import type { Steps } from '../bind/steps'
import type { BodyBinding } from '../body/bodyBinding'
import type { Anime25DBodyFrames } from '../body/bodyFrames'
import type { PaintSource } from '../edit/editMarks'
import type { ClosedEyeLayer } from '../face/closedEyePresentation'
import type { ContinuousMouthTexture } from '../face/continuousMouthTexture'
import type { Anime25DFaceFrames, FaceBinding } from '../face/faceFrames'
import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DDriving } from '../motion/driving'
import type { Anime25DHandPose, Anime25DMotionEnvelopeProfile } from '../motion/motionEnvelope'
import type { MeropeRigManifest } from '../package/manifest/types'
import type { Anime25DPlayback } from '../package/types'
import type { AtlasDensity } from '../render/atlasSampling'
import type { AtlasPixelPatch } from '../render/webglRuntime'
import { carriedPieces } from '../arms/armCarried'
import { readAtlasOnPage } from '../bind/atlasReads'
import { createContinuousMouth, prepareLivePackageSteps, releaseCompiledGpu } from '../bind/playerPackage'
import { runSteps } from '../bind/steps'
import { isStandingFigure } from '../body/standing'
import { armPatches, paintSources } from '../edit/editMarks'
import { sampleDizzyEyeTint } from '../face/dizzyEye'
import { deriveAnime25DMotionEnvelopeProfile } from '../motion/motionEnvelope'
import { resolveAnime25DLayerSemantics } from '../package/anime25dLayerSemantics'
import { atlasLayerFiner, atlasTexelsPerUnit } from '../render/atlasSampling'

// An outfit swap in two halves: everything the next outfit needs is measured and made here, beside the live one
// and touching nothing of it; the stage then takes it in a step that cannot fail. What that step asks of the package
// is read here too, but for what it does without: glints, modelled arms and an editor's additions, left out where
// they cannot be made. A swap that fails here leaves the figure on screen exactly as it was.

/** A package measured for the driving, the body and the face, not yet the live one. */
export interface PackageState<Measured = unknown> {
  playback: Anime25DPlayback
  rigManifest: MeropeRigManifest | undefined
  motionEnvelopeProfile: Anime25DMotionEnvelopeProfile
  /** What the driving measured of it. */
  measured: Measured
  body: BodyBinding
  face: FaceBinding
  /** What the closed eyes read of its layers. */
  closedEyes: readonly ClosedEyeLayer[]
}

/** The next outfit, ready to take: compiled, its arms measured and mouth made, what the driving reads of it. */
export interface PreparedSwap<Measured = unknown> {
  prepared: PreparedLivePackage
  state: PackageState<Measured>
  arms: ArmVariantBinding
  mouth: ContinuousMouthTexture | null
  capabilities: readonly string[]
  tint: ReturnType<typeof sampleDizzyEyeTint>
  /** The atlas's pixels to one of the package's units. */
  texelsPerUnit: number
  /** The atlas, when it has layers packed finer than the rest of it. */
  finerAtlas: AtlasDensity | undefined
  /** How wide its face is, which its glints are sized by. */
  faceWidth: number
  /** What its drawn arms wear, for its modelled ones to carry. */
  carried: CarriedPieces
  /** What an editor's preview puts its colours on (editMarks.ts): its layers, and its canvas. */
  previewed: { sources: PaintSource[]; patches: AtlasPixelPatch[]; canvas: { width: number; height: number } }
}

/** The stage's parts a swap measures against; it reads them and changes none of what they show. */
export interface SwapParts<Measured = unknown> {
  gl: WebGL2RenderingContext
  program: WebGLProgram
  current: Anime25DDriver
  driving: Pick<Anime25DDriving<Measured>, 'measure' | 'measureCapabilities'>
  body: Anime25DBodyFrames
  face: Anime25DFaceFrames
  armVariants: Anime25DArmVariants
}

/** A package measured for the driving, the body and the face; nothing live changes. */
export function measurePackage<Measured>(
  parts: Pick<SwapParts<Measured>, 'body' | 'face' | 'driving'>,
  playback: Anime25DPlayback,
  rigManifest?: MeropeRigManifest,
  hands: Anime25DHandPose = {},
): PackageState<Measured> {
  playback = {
    ...playback,
    layers: playback.layers.map(resolveAnime25DLayerSemantics),
  }
  const motionEnvelopeProfile = deriveAnime25DMotionEnvelopeProfile(
    playback,
    rigManifest,
    hands,
  )
  return {
    playback,
    rigManifest,
    motionEnvelopeProfile,
    measured: parts.driving.measure(playback),
    body: parts.body.measure(playback, motionEnvelopeProfile),
    face: parts.face.measure(playback),
    closedEyes: playback.layers.map(({ fade, role, side }) => ({ fade, role, side })),
  }
}

/** Everything the next outfit needs, made beside the live one. Fails having released what it made. */
export function prepareSwap<Measured>(
  parts: SwapParts<Measured>,
  playback: Anime25DPlayback,
  rigManifest: MeropeRigManifest | undefined,
  image: HTMLImageElement,
): PreparedSwap<Measured> {
  return runSteps(prepareSwapSteps(parts, playback, rigManifest, image, readAtlasOnPage(image)))
}

/** prepareSwap as Steps (steps.ts), reading the atlas's pixels through `reads`. */
export function* prepareSwapSteps<Measured>(
  parts: SwapParts<Measured>,
  playback: Anime25DPlayback,
  rigManifest: MeropeRigManifest | undefined,
  image: HTMLImageElement,
  reads: AtlasReads,
): Steps<PreparedSwap<Measured>> {
  const { gl, program } = parts
  const prepared = yield* prepareLivePackageSteps(gl, program, playback, rigManifest, image, parts.current, reads)
  const { resolved, compiled } = prepared
  let mouth: ContinuousMouthTexture | null = null
  try {
    yield
    const state = measurePackage(parts, playback, rigManifest, {
      linked: compiled.armsLinked,
      touchingHead: compiled.handTouchesHead,
    })
    yield
    const arms = parts.armVariants.measure(compiled.layers, resolved.pixelCanvas.height, { gl, atlas: image, canvasWidth: resolved.pixelCanvas.width, texture: prepared.texture ?? undefined, program })
    yield
    // All of the modelled arms that is taken from the pictures; what they make on the GPU waits for the swap.
    yield* parts.armVariants.readySteps(arms, { read: reads.layer, from: reads.upload })
    yield
    mouth = createContinuousMouth(gl, resolved, image, compiled.layers, reads)
    yield
    parts.body.measureLayers(state.body, compiled.layers, compiled.headSilhouette ?? null, Boolean(playback.turnKeyforms))
    const shell = resolved.shellProfile
    const capabilities = parts.driving.measureCapabilities(rigManifest, {
      torsoVolume: shell.enabled && shell.blend > 0 && shell.torso.enabled && shell.torso.blend > 0,
      arms: state.motionEnvelopeProfile.rigidArm.limit > 0 && !isStandingFigure(playback.anchors)
        ? compiled.layers.flatMap(layer => {
            const binding = layer.secondaryDeformation
            return binding.arm && binding.armMesh && (binding.handwearSide === 'L' || binding.handwearSide === 'R')
              ? [binding.handwearSide] : []
          }) : [],
    })
    const sources = paintSources(compiled.layers)
    const atlas = { width: image.naturalWidth, height: image.naturalHeight, texelsPerUnit: atlasTexelsPerUnit(playback.layers, image.naturalWidth) }
    return {
      prepared, state, arms, mouth, capabilities,
      tint: sampleDizzyEyeTint(prepared.linePixels),
      texelsPerUnit: atlas.texelsPerUnit,
      finerAtlas: playback.layers.some(layer => atlasLayerFiner(layer, atlas)) ? atlas : undefined,
      faceWidth: resolved.anchors.face.x1 - resolved.anchors.face.x0,
      carried: carriedPieces(compiled.layers),
      previewed: { sources, patches: armPatches(image, sources, compiled.atlasPatches ?? []), canvas: { ...resolved.pixelCanvas } },
    }
  } catch (error) {
    // Keep the live outfit; the not-yet-owned replacement must be released.
    mouth?.dispose()
    releaseCompiledGpu(gl, compiled.layers, compiled.collarClip, prepared.texture)
    throw error
  }
}

/** Lets a prepared outfit go without taking it. */
export function releaseSwap<Measured>(parts: Pick<SwapParts<Measured>, 'gl'>, next: PreparedSwap<Measured>): void {
  next.mouth?.dispose()
  const { compiled, texture } = next.prepared
  releaseCompiledGpu(parts.gl, compiled.layers, compiled.collarClip, texture)
}
