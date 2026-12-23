import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DPlayback } from '../package/types'
import type { Anime25DDeformationChangeState } from '../stage/deformationDependencies'
import type { Anime25DClosedEyePresentation } from './closedEyePresentation'
import type { ContinuousMouthTexture } from './continuousMouthTexture'
import type { Anime25DExpressionDeformationFrame } from './expressionDeformation'
import type { Anime25DIrisRebound } from './irisRebound'
import type { Anime25DMouthDeformationFrame } from './mouthDeformation'
import type {
  Anime25DMouthMorphSources,
  Anime25DOpacityFrame,
  MouthMorphState,
} from './mouthRuntime'
import type { SpeechMouthMaterial } from './mouthTransition'
import type { OwnFaceBinding } from './ownFace'
import type { Anime25DStickerFaceMotion } from './stickerFaceMotion'
import {
  captureAnime25DDeformationChanges,
  createAnime25DDeformationChangeState,
} from '../stage/deformationDependencies'
import { resolveAnime25DFaceFrame } from './faceFrame'
import {
  applyMouthTransitionBridge,
  compileAnime25DMouthMorphSources,
  createAnime25DOpacityFrame,
  fadeOpacityFromFrame,
  resolveMouthMorph,
  writeAnime25DOpacityFrame,
} from './mouthRuntime'
import { MouthTransitionController } from './mouthTransition'
import { bindOwnFace, ownFaceOpacity, poseOwnFace } from './ownFace'
import { ownMouthBoxes } from './ownMouth'

/** A package's face, measured and not yet the one shown. */
export interface FaceBinding {
  anchors: Anime25DPlayback['anchors']
  mouthTransition: MouthTransitionController
  mouthMorphSources: Anime25DMouthMorphSources
  deformationFrame: Anime25DMouthDeformationFrame & Anime25DExpressionDeformationFrame
  own: OwnFaceBinding | null
}

/** What the face contributes to one frame beyond the driver itself. */
export interface FaceFrameInput {
  time: number
  jawDrop: number
  jawOpen: number
  stickerFaceMotion: Readonly<Anime25DStickerFaceMotion> | null
  stickerMouthShare: number
  /** The head's turn this frame (secondaryDeformationFrame.headTurn), once worked out. */
  headTurn: Readonly<{ amount: number, nodAmount: number }> | null
}

/**
 * The face between the driver and the drawn layers: the speaking mouth's
 * shape and material, the expression deformation frame, and which fading
 * layers show. Returns what changed so unchanged layers can skip work.
 */
export class Anime25DFaceFrames {
  private readonly mouthMorph: MouthMorphState = {
    centerX: 0,
    centerY: 0,
    width: 1,
    height: 1,
    openMix: 0,
    wide: 0,
    round: 0,
    narrow: 0,
    openCenterY: 0,
    openHeight: 1,
  }

  private mouthMorphSources!: Anime25DMouthMorphSources
  private readonly opacityFrame: Anime25DOpacityFrame =
    createAnime25DOpacityFrame()

  private readonly deformationChangeState: Anime25DDeformationChangeState =
    createAnime25DDeformationChangeState()

  /** The frame the mouth and expression deformation of every layer reads. */
  deformationFrame!: Anime25DMouthDeformationFrame &
    Anime25DExpressionDeformationFrame

  /** The speaking mouth drawn live, when the portrait's speaking mouths are the import tool's. */
  private continuousMouth: ContinuousMouthTexture | null = null
  /** The figure's own eyes and mouth; null for a package without. */
  own: OwnFaceBinding | null = null
  private mouthTransition!: MouthTransitionController
  private activeMouthMaterial: SpeechMouthMaterial = 'mouthClose'
  private anchors!: Anime25DPlayback['anchors']

  constructor(
    private readonly current: Anime25DDriver,
    private readonly irisRebound: Anime25DIrisRebound,
    private readonly closedEyes: Anime25DClosedEyePresentation,
  ) {}

  /** Measures a new package's mouths and face; the face keeps the one it has until it is bound. */
  measure(playback: Anime25DPlayback): FaceBinding {
    const mouthTransition = new MouthTransitionController(playback.mouthProfile)
    const own = bindOwnFace(playback)
    const drawn = compileAnime25DMouthMorphSources(playback.layers)
    const mouthMorphSources = own?.mouth ? { ...drawn, ...ownMouthBoxes(own.mouth), ...(own.others.maniac ? { maniac: drawn.maniac } : {}) } : drawn
    const faceFrame = resolveAnime25DFaceFrame(playback.anchors)
    const deformationFrame: FaceBinding['deformationFrame'] = {
      mouth: playback.anchors.mouth,
      face: playback.anchors.face,
      faceAxes: { cos: faceFrame.cos, sin: faceFrame.sin },
      faceScale: playback.anchors.faceScale,
      morph: this.mouthMorph,
      mouthMorph: this.mouthMorph,
      expression: this.current,
      jawDrop: 0,
      jawOpen: 0,
      time: 0,
      stickerFaceMotion: null,
    }
    return { anchors: playback.anchors, mouthTransition, mouthMorphSources, deformationFrame, own }
  }

  /** Takes a measured package's face. */
  bind(binding: FaceBinding): void {
    this.anchors = binding.anchors
    this.mouthTransition = binding.mouthTransition
    this.mouthMorphSources = binding.mouthMorphSources
    this.deformationFrame = binding.deformationFrame
    this.own = binding.own
  }

  /** Takes the new atlas's live speaking mouth (null when the portrait has none), releasing the one before. */
  bindAtlas(mouth: ContinuousMouthTexture | null): void {
    this.continuousMouth?.dispose()
    this.continuousMouth = mouth
  }

  /** The live speaking mouth; null when the portrait has none. */
  get mouth(): ContinuousMouthTexture | null {
    return this.continuousMouth
  }

  dispose(): void {
    this.continuousMouth?.dispose()
    this.continuousMouth = null
  }

  private browShown = 0
  private browShownAt: number | null = null

  /**
   * The brows' show through the hair eased in time: they come through quickly
   * as a brow moves and fade back slowly, so the beats of speech do not make
   * them pulse.
   */
  private browOverHairShown(target: number, time: number): number {
    const elapsed = this.browShownAt === null ? 0 : Math.max(0, Math.min(0.25, time - this.browShownAt))
    this.browShownAt = time
    const seconds = target > this.browShown ? BROW_OVER_HAIR_IN_SECONDS : BROW_OVER_HAIR_OUT_SECONDS
    this.browShown += (target - this.browShown) * (1 - Math.exp(-elapsed / seconds))
    if (target === 0 && this.browShown < 0.02) this.browShown = 0
    return this.browShown
  }

  prepare(input: FaceFrameInput, layers: readonly Anime25DGpuLayer[]): number {
    const A = this.anchors
    const e = this.current
    const t = input.time
    const { jawDrop, jawOpen } = input
    const mouthTransition = this.mouthTransition.sample(e, t)
    this.activeMouthMaterial = mouthTransition.material
    resolveMouthMorph(
      this.mouthMorphSources,
      e,
      A.mouth,
      A.face,
      this.mouthMorph,
    )
    applyMouthTransitionBridge(this.mouthMorph, mouthTransition)
    if (this.continuousMouth && this.mouthMorph.openMix > 0) this.continuousMouth.paint(this.mouthMorph)
    const deformationFrame = this.deformationFrame
    deformationFrame.faceScale = A.faceScale
    deformationFrame.jawDrop = jawDrop
    deformationFrame.jawOpen = jawOpen
    deformationFrame.time = t
    deformationFrame.stickerFaceMotion = input.stickerFaceMotion
    writeAnime25DOpacityFrame(
      this.opacityFrame,
      e,
      this.activeMouthMaterial,
      input.stickerMouthShare,
      mouthTransition,
      this.continuousMouth !== null,
    )
    const { own } = this
    if (own) poseOwnFace(own, { driver: e, morph: this.mouthMorph, opacity: this.opacityFrame, jawDrop, time: t, anchors: A })
    const deformationChanges = captureAnime25DDeformationChanges(
      this.deformationChangeState,
      e,
      this.mouthMorph,
      jawDrop,
      jawOpen,
      input.stickerFaceMotion,
      this.irisRebound,
      input.headTurn,
    )
    const overHair = this.browOverHairShown(browOverHair(e), t)
    for (const layer of layers) {
      if (own && layer.ownFacePart) {
        layer.frameOpacity = ownFaceOpacity(own, layer.ownFacePart, this.opacityFrame)
        continue
      }
      layer.frameOpacity =
        fadeOpacityFromFrame(layer.source, this.opacityFrame) *
        this.closedEyes.opacity(layer.source)
      if (layer.source.role === 'eyebrow') layer.overHair = overHair
    }
    return deformationChanges
  }
}

/** At most this share of a brow shows through the bangs. */
const BROW_OVER_HAIR = 0.45
/** A brow moved less than this from rest stays as drawn, under the hair. */
const BROW_OVER_HAIR_FROM = 0.18
/** It comes through over about this long, and fades back over about this. */
const BROW_OVER_HAIR_IN_SECONDS = 0.08
const BROW_OVER_HAIR_OUT_SECONDS = 0.7
/** ...and shows through fully once moved this far. */
const BROW_OVER_HAIR_BY = 0.5

/**
 * How much of the brows shows through the front hair: none at rest, so the
 * portrait stays as drawn; as a brow is raised, lowered or knit it shows
 * through the bangs, the way drawn faces let a brow read through hair.
 */
export function browOverHair(
  driver: Readonly<Pick<Anime25DDriver, 'browLift' | 'browTilt' | 'browTiltL' | 'browTiltR'>>,
): number {
  const moved = Math.max(
    Math.abs(driver.browLift),
    Math.abs(driver.browTiltL + driver.browTilt),
    Math.abs(driver.browTiltR - driver.browTilt),
  )
  if (!(moved > BROW_OVER_HAIR_FROM)) return 0
  const t = Math.min(1, (moved - BROW_OVER_HAIR_FROM) / (BROW_OVER_HAIR_BY - BROW_OVER_HAIR_FROM))
  return BROW_OVER_HAIR * t * t * (3 - 2 * t)
}
