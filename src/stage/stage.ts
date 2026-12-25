import type { Anime25DArmBones } from '../arm3d/arm3dArm'
import type { Anime25DWornPoint } from '../arm3d/arm3dCarry'
import type { Anime25DArmAim } from '../arm3d/arm3dReach'
import type { Anime25DArmSide } from '../arms/armVariantPresenter'
import type { AtlasReads } from '../bind/atlasReads'
import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Steps } from '../bind/steps'
import type { CollarClipMesh } from '../clothes/collarRuntime'
import type { Anime25DPartChains } from '../clothes/partChains'
import type { AddedLayerContext, AddedLayers } from '../edit/editAddition'
import type { ChainedLayers } from '../edit/editChains'
import type { Anime25DEditAddition, Anime25DEditPreview } from '../edit/editPreview'
import type { PoseCorrectionStageSource } from '../edit/poseCorrectionStage'
import type { Anime25DClosedEyePresentation } from '../face/closedEyePresentation'
import type { FaceFrameInput } from '../face/faceFrames'
import type { Anime25DIrisRebound } from '../face/irisRebound'
import type { PoseCorrection } from '../head/poseCorrections'
import type { FigureLight, ResolvedFigureLight } from '../light/light'
import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DDriving } from '../motion/driving'
import type { Anime25DMotionEnvelopeProfile } from '../motion/motionEnvelope'
import type { MeropeRigManifest } from '../package/manifest/types'
import type { Anime25DPlayback, Anime25DPlaybackDocument, Anime25DPlaybackLayer } from '../package/types'
import type { Anime25DFrameWork } from '../player/performanceTelemetry'
import type { Anime25DDebugSnapshot } from '../player/playerDebug'
import type { Anime25DInspection } from '../player/playerInspection'
import type { TouchAtlas, TouchPaintLayer, VisibleTouchHit } from '../player/touchVisibility'
import type { Anime25DPose } from '../pose/pose'
import type { PresentedFigure } from '../pose/posePresenter'
import type { AtlasDensity } from '../render/atlasSampling'
import type { Anime25DRenderableLayer, Anime25DRendererBindings, Anime25DRenderFrame } from '../render/renderer'
import type { DrawnFrame } from './drawnFrame'
import type { LayerDeformationContext } from './layerFrameDeformation'
import type { PackageState, PreparedSwap, SwapParts } from './playerSwap'
import { carriedPieces } from '../arms/armCarried'
import { Anime25DArmVariants } from '../arms/armVariantPresenter'
import { Anime25DGestureCarry } from '../arms/gestureCarry'
import { AtlasReader } from '../bind/atlasReads'
import { releaseCompiledGpu, touchLayersFor } from '../bind/playerPackage'
import { abortError, runStepsSliced } from '../bind/steps'
import { Anime25DBodyFrames } from '../body/bodyFrames'
import { drawOrder } from '../body/legOrder'
import { Anime25DAccessoryGlints } from '../clothes/accessoryGlint'
import { carryCollarClipOnFigure, deformCollarClipMesh, uploadCollarClipMesh } from '../clothes/collarRuntime'
import { partChainsOf } from '../clothes/partChains'
import { playPieces } from '../clothes/piecePlay'
import { checkAdditions, holdsPieces, placeAddedLayers } from '../edit/editAddition'
import { checkPreviewedChains, placeChains } from '../edit/editChains'
import { checkMarks, EditMarks } from '../edit/editMarks'
import { applyEditPreview, checkTints, packageLayerOf } from '../edit/editPreview'
import { Anime25DFaceFrames } from '../face/faceFrames'
import { SpinnerSticker } from '../face/spinnerSticker'
import { bindPoseCorrections, isPoseCorrections } from '../head/poseCorrections'
import { FigureLighting } from '../light/lightPass'
import { loopLength } from '../motion/loopRate'
import { Anime25DPoseInertia } from '../motion/poseInertia'
import { drawingOf } from '../package/drawing'
import { FigureError } from '../package/errors'
import { readAnime25DPlayback } from '../package/packageFormat'
import { animationCatchupSeconds, animationElapsedSeconds, animationSubstepCount } from '../player/frameClock'
import { Anime25DFrameCostTelemetry, createAnime25DFrameWork } from '../player/performanceTelemetry'
import { describeAnime25DPlayback } from '../player/playerDebug'
import { inspectAnime25DFrame } from '../player/playerInspection'
import { resolveAnime25DRenderSurface, shouldApplyAnime25DResize } from '../player/runtimePolicy'
import { touchPointInView } from '../player/touchHitTest'
import { drawnTouchLayers, hitTestVisibleTouch, touchRegionForRole } from '../player/touchVisibility'
import { PosePresenter } from '../pose/posePresenter'
import { AtlasSamplingProgram } from '../render/atlasSamplingProgram'
import { BustFade } from '../render/bustFade'
import { createAnime25DRendererBindings, disposeAnime25DRendererBindings } from '../render/renderer'
import { compileProgram, createAtlasTexture, loadImage } from '../render/webglRuntime'
import { drawFrame } from './drawnFrame'
import { DrawSwitches } from './drawSwitches'
import { deformLayers, settleDependentLayers } from './layerFrameDeformation'
import { measurePackage, prepareSwapSteps, releaseSwap } from './playerSwap'

/** What the stage and its driving share: the driving writes them, the stage draws them. */
export interface Anime25DStageShared {
  current: Anime25DDriver
  closedEyes: Anime25DClosedEyePresentation
  irisRebound: Anime25DIrisRebound
}

/**
 * The figure on a canvas: its outfit on the GPU, the body, face and arms that deform it, and the drawing. Each tick
 * the driving writes `current` substep by substep and the stage draws what it says.
 */
export class Anime25DStage<Measured = unknown> {
  private readonly spinnerSticker = new SpinnerSticker()
  private readonly fade = new BustFade()
  private fadeAsked = false
  /** The loop asked for (setLoop), seconds; 0 for none. */
  private loop = 0
  private readonly lighting = new FigureLighting()
  /** Counts the light atlases asked for, so one loading is dropped when another is asked for meanwhile. */
  private lightAtlasAsked = 0
  private readonly gl: WebGL2RenderingContext
  private playback!: Anime25DPlayback
  private rigManifest: MeropeRigManifest | undefined
  private readonly program: WebGLProgram
  /** What an outfit swap measures against (playerSwap). */
  private readonly parts: SwapParts<Measured>
  private readonly rendererBindings: Anime25DRendererBindings
  private readonly poses: PosePresenter
  /** The frame drawn last; null before the first, and for another outfit. */
  private drawn: DrawnFrame | null = null
  private readonly renderFrame: Anime25DRenderFrame = {
    viewWidth: 1,
    viewHeight: 1,
    bodyPivotX: 0,
    bodyPivotY: 0,
    bodyRotationCosine: 1,
    bodyRotationSine: 0,
    bodyBendHeight: 0,
    time: 0,
    eyeCry: 0,
  }

  private layers: Anime25DGpuLayer[] = []
  private atlasTexture: WebGLTexture | null = null
  /** Atlas pixels per canvas unit of the live atlas: with the drawing buffer's size, how large an atlas pixel is drawn. */
  private atlasTexelsPerUnit = 1
  /** The atlas, when it has layers packed finer than the rest of it. */
  private finerAtlas: AtlasDensity | undefined
  private readonly sampling: AtlasSamplingProgram
  private touchAtlas: TouchAtlas | null = null
  private touchLayers: TouchPaintLayer[] = []
  /** What an editor previews over the figure (previewEdits); null for none. */
  private editPreview: Readonly<Anime25DEditPreview> | null = null
  /** The layers that preview adds, among `layers` (editAddition.ts). */
  private added: AddedLayers = { entries: [] }
  /** The layers that preview gives chains, among `layers` (editChains.ts). */
  private readonly chained: ChainedLayers = new Map()
  /** Whether resize has laid the canvas out: before, nothing is drawn where it is on the page. */
  private laidOut = false
  /** The live package's atlas, which an added layer's hosts' pixels are read from. */
  private atlasImage: HTMLImageElement | null = null
  /** Whether the live package was written in a version whose layers name pieces (holdsPieces), as an `add` step reads it. */
  private holdsPieces = false
  private readonly performanceTelemetry = new Anime25DFrameCostTelemetry()
  private readonly current: Anime25DDriver
  private readonly deformationPoint = { x: 0, y: 0 }
  private readonly jellyShift = { x: 0, y: 0 }

  private time = 0
  private readonly irisRebound: Anime25DIrisRebound
  private readonly closedEyes: Anime25DClosedEyePresentation
  private readonly body: Anime25DBodyFrames
  private readonly armVariants = new Anime25DArmVariants()
  /** What its recolours' marks paint on the atlas (editMarks.ts). */
  private readonly marks = new EditMarks(this.armVariants, () => this.redrawShown())
  private readonly face: Anime25DFaceFrames
  private readonly poseInertia = new Anime25DPoseInertia()
  private readonly gestureCarry = new Anime25DGestureCarry()
  private readonly switches = new DrawSwitches()
  private motionEnvelopeProfile!: Anime25DMotionEnvelopeProfile
  private collarClip: CollarClipMesh | null = null
  /** The jewellery's glints, for the outfit taken. */
  private glints: Anime25DAccessoryGlints | null = null
  private disposed = false
  /** While a swap's modelled arms are made: its layers are taken, its arms not yet. */
  private making = false
  /** What a preview's colours are put on, read of the live package as it was prepared. */
  private previewed: PreparedSwap<Measured>['previewed'] = { sources: [], patches: [], canvas: { width: 1, height: 1 } }
  /** Whether the live layers' arms are theirs: not while an outfit is being taken. */
  private armsIn = false
  /** A resize cleared the canvas while an outfit was being taken in: it is drawn as soon as the outfit is in. */
  private owesFrame = false
  private atlasAbort: AbortController | null = null
  /** A swap being taken (its modelled arms made, a slice at a time); nothing is drawn meanwhile. */
  private taking: Promise<void> | null = null
  /** Stops a swap being taken: only dispose() does. */
  private readonly takingAbort = new AbortController()
  /** Reads a next outfit's atlas off the page's thread. */
  private readonly atlasReader = new AtlasReader()
  /** Per-frame inputs every layer's deformation reads; refilled, never reallocated. */
  private readonly layerContext: LayerDeformationContext

  private readonly faceInput: FaceFrameInput = {
    time: 0,
    jawDrop: 0,
    jawOpen: 0,
    stickerFaceMotion: null,
    stickerMouthShare: 1,
    headTurn: null,
  }

  constructor(
    canvas: HTMLCanvasElement,
    playback: Anime25DPlaybackDocument,
    rigManifest: MeropeRigManifest | undefined,
    private readonly driving: Anime25DDriving<Measured>,
    shared: Anime25DStageShared,
  ) {
    const held = playPieces(readAnime25DPlayback(playback))
    this.holdsPieces = holdsPieces(playback)
    this.current = shared.current
    this.irisRebound = shared.irisRebound
    this.closedEyes = shared.closedEyes
    this.body = new Anime25DBodyFrames(this.current, this.renderFrame, driving)
    this.face = new Anime25DFaceFrames(this.current, this.irisRebound, this.closedEyes)
    this.layerContext = {
      anchors: undefined!,
      current: this.current,
      time: 0,
      deformationFrame: undefined!,
      secondaryDeformationFrame: undefined!,
      irisRebound: this.irisRebound,
      headJellyElement: null,
      headStretch: 0,
      deformationPoint: this.deformationPoint,
      jellyShift: this.jellyShift,
    }
    const gl = canvas.getContext('webgl2', {
      alpha: true,
      premultipliedAlpha: true,
      stencil: true,
      antialias: true,
      preserveDrawingBuffer: true,
      powerPreference: 'low-power',
    })
    if (!gl) throw new FigureError('anime25dWebglFailed')
    this.gl = gl
    this.program = compileProgram(gl)
    this.parts = { gl, program: this.program, current: this.current, driving, body: this.body, face: this.face, armVariants: this.armVariants }
    let bindings: Anime25DRendererBindings | null = null
    try {
      bindings = createAnime25DRendererBindings(gl, this.program)
      this.rendererBindings = bindings
      this.sampling = new AtlasSamplingProgram(gl, this.program, bindings)
      this.poses = new PosePresenter({ gl, program: this.program, bindings, armVariants: this.armVariants, sticker: this.spinnerSticker, lighting: this.lighting, bustFade: () => this.bustFade() })
      this.adoptPackage(measurePackage(this.parts, held, rigManifest))
    } catch (error) {
      // A failed constructor has no owner that can call dispose().
      if (bindings) disposeAnime25DRendererBindings(gl, bindings)
      gl.deleteProgram(this.program)
      throw error
    }
  }

  /**
   * The last outfit keeps drawing until the next one is ready, and stays exactly as it was if the next one fails:
   * everything that can fail it is measured and made on the GPU first, touching nothing on screen, and only then taken
   * in a step that cannot fail. Its modelled arms are worked out from the pictures with the rest, but made on the GPU
   * only in that step, the last one's gone (two figures' at once take hundreds of MB); should they not be, its
   * gestures are raised flat. While they are made nothing is drawn, not a tick, a resize's redraw nor a pose: the
   * canvas keeps the last frame (clear, if a resize cleared it), and the arms are partly neither outfit's (an aim
   * set meanwhile goes with the last one's).
   *
   * The making is cut into short slices with the page let go between them, so frames go on being drawn meanwhile;
   * the atlas's pixels it looks at are read in a worker (AtlasReader). A swap that another swap or dispose() overtakes
   * stops at its next slice, releases what it made, and rejects with an AbortError, whatever step it was in; it
   * resolves only once its outfit is taken. One already being taken (its modelled arms made, the figure held still
   * meanwhile) is let finish, and the next one starts after it; dispose() stops that one too.
   */
  async replaceLivePackage(
    playback: Anime25DPlaybackDocument,
    rigManifest: MeropeRigManifest | undefined,
    atlasUrl: string,
  ): Promise<void> {
    await this.swapPackage(playback, rigManifest, atlasUrl, holdsPieces(playback))
  }

  /** replaceLivePackage, `pieces` whether the package as written holds pieces (holdsPieces): the one held is read as the current version. */
  private async swapPackage(
    playback: Anime25DPlaybackDocument,
    rigManifest: MeropeRigManifest | undefined,
    atlasUrl: string,
    pieces: boolean,
  ): Promise<void> {
    const held = playPieces(readAnime25DPlayback(playback))
    this.atlasAbort?.abort()
    const atlasAbort = new AbortController()
    const { signal } = atlasAbort
    this.atlasAbort = atlasAbort
    const stopped = () => this.disposed || signal.aborted
    let image: HTMLImageElement
    try {
      image = await loadImage(atlasUrl, signal)
    } catch (error) {
      // What a swap this one stopped had readied its arms with goes, unless an outfit being taken is making arms with it.
      if (!stopped() && !this.taking) this.armVariants.releaseIdle()
      throw error
    }
    // A swap still being taken is the outfit this one replaces.
    while (this.taking) await this.taking
    if (stopped()) throw abortError(signal)
    let next: PreparedSwap<Measured>
    let reads: AtlasReads | null = null
    try {
      reads = await this.atlasReader.read(image, atlasUrl, held.layers, signal)
      if (stopped()) throw abortError(signal)
      next = await runStepsSliced(prepareSwapSteps(this.parts, held, rigManifest, image, reads), { signal })
    } catch (error) {
      // Stopped, it rejects with the stop, whatever step it was in: the swap that stopped it may be readying arms with
      // what this one made. Failed, nothing comes after it, and the figure is left with no more on the GPU than before.
      if (stopped()) throw abortError(signal)
      this.armVariants.releaseIdle()
      throw error
    } finally {
      reads?.release()
    }
    if (stopped()) {
      releaseSwap(this.parts, next)
      throw abortError(signal)
    }
    // (An arm a preview is making is of the outfit that goes.)
    await this.marks.stop()
    if (stopped()) {
      releaseSwap(this.parts, next)
      throw abortError(signal)
    }
    const taking = runStepsSliced(this.commitSwap(next, image, pieces), { signal: this.takingAbort.signal })
    this.taking = taking.then(() => {}, () => {})
    try {
      await taking
    } finally {
      this.taking = null
    }
  }

  /** Takes a prepared outfit in place of the live one, whose GPU resources go. Cannot fail, but for dispose(). */
  private* commitSwap(next: PreparedSwap<Measured>, image: HTMLImageElement, pieces: boolean): Steps<void> {
    const { prepared } = next
    const { compiled } = prepared
    this.adoptPackage(next.state)
    this.holdsPieces = pieces
    releaseCompiledGpu(this.gl, this.layers, this.collarClip, this.atlasTexture)
    this.lighting.setAtlas(this.gl, null)
    this.marks.reset()
    this.armsIn = false
    this.previewed = next.previewed
    this.atlasTexture = prepared.texture
    this.atlasTexelsPerUnit = next.texelsPerUnit
    this.finerAtlas = next.finerAtlas
    this.updateAtlasSampling()
    this.layers = compiled.layers
    this.collarClip = compiled.collarClip
    this.atlasImage = image
    // What an editor previews adding goes onto the new outfit's layers, which it rides; a pose of the one before goes.
    this.added = { entries: [] }
    this.poses.reset()
    this.takeAdditions()
    this.face.bindAtlas(next.mouth)
    // Last of what is taken on the GPU: modelled arms are made here, with all of the outfit before gone.
    this.making = true
    try {
      yield* this.armVariants.adoptSteps(next.arms)
    } finally {
      this.making = false
    }
    this.armsIn = true
    // (As read of the package while the swap could still fail, unless a preview added to it.)
    this.armVariants.carry(this.added.entries.length > 0 ? carriedPieces(this.layers) : next.carried)
    // A preview changed while the arms were made is placed now.
    this.takeAdditions()
    this.driving.bindCapabilities(next.capabilities)
    this.touchAtlas = prepared.touchAtlas
    this.spinnerSticker.setTint(next.tint)
    this.touchLayers = touchLayersFor(this.layers, this.collarClip)
    this.glints?.dispose()
    this.glints = null
    try {
      this.glints = new Anime25DAccessoryGlints(this.gl, this.program, this.layers, next.faceWidth)
    }
    catch {
      // Only a lost context fails here, and the outfit is taken all the same: it does without glints.
    }
    this.drawn = null
    this.poses.reset()
    // Its own switches from the first frame drawn, which may come before a tick.
    this.switches.step(drawingOf(this.playback)?.switches, this.current, 0)
    // A canvas cleared meanwhile is not left empty for a page that draws no frame of its own next (hidden, or still).
    if (this.owesFrame) {
      this.owesFrame = false
      try {
        this.draw()
      }
      catch (error) {
        // The outfit is taken all the same: should this ail the next frame too, the page is thrown it there.
        console.warn('[figure] the canvas a resize cleared is left empty: its frame could not be drawn', error)
      }
    }
  }

  async loadAtlas(url: string): Promise<void> {
    await this.swapPackage(this.playback, this.rigManifest, url, this.holdsPieces)
  }

  /**
   * For authoring tools (see the ./workbench entry; no stability promise): draws `corrections` in place of the
   * package's own pose corrections, null for the package's again. The playback package itself is never changed.
   */
  previewPoseCorrections(corrections: readonly PoseCorrection[] | null): void {
    if (corrections !== null && !isPoseCorrections(corrections)) throw new Error('Invalid pose corrections')
    const profile = this.playback.shellProfile
    for (const layer of this.layers) {
      if (layer.attachment || layer.neckwearBridge || layer.shaderGlobalTransform) continue
      layer.secondaryDeformation.poseCorrections = bindPoseCorrections(
        corrections ?? profile.poseCorrections, layer.secondaryDeformation.shellMode, layer.rest, profile.head,
      )
    }
  }

  /**
   * For authoring tools (see the ./workbench entry; no stability promise): the live frame and GPU layers that pose
   * correction picking reads; null once disposed or while a pose is shown.
   */
  poseStage(): PoseCorrectionStageSource | null {
    return this.disposed || this.making || this.poses.showing ? null : { canvas: this.gl.canvas, frame: this.renderFrame, layers: this.layers,
      head: this.playback.shellProfile.head, atlas: this.touchAtlas, gain: this.body.poseCorrectionGain(), driver: this.body.poseCorrectionDriver() }
  }

  /**
   * What of her is under a pointer on the page, as last drawn; null for nothing. A modelled arm that is up is told by its
   * bones and given as its gesture's layer, with no place on the atlas (`triangle`, `u`, `v` 0).
   */
  hitTestTouch(clientX: number, clientY: number): VisibleTouchHit | null {
    const point = this.touchable(clientX, clientY)
    if (!point) return null
    const { opacity, arms } = this.armVariants.touchedAt(point.x, point.y)
    for (const { on, over } of arms) {
      for (const layers of over) {
        const among = this.touchLayers.filter(({ paint }) => (layers as readonly unknown[]).includes(paint))
        const hit = among.length ? this.hitAmong(clientX, clientY, among) : null
        if (hit) return { ...hit, layerIndex: this.touchLayers.indexOf(among[hit.layerIndex]) }
      }
      // (An arm in the round has no place on the atlas to tell.)
      if (on) return { triangle: 0, u: 0, v: 0, layerIndex: this.touchLayers.findIndex(({ paint }) => paint === on), region: touchRegionForRole(on.source.role) }
    }
    return this.hitAmong(clientX, clientY, this.touchLayers, opacity)
  }

  /**
   * For authoring tools (see the ./workbench entry; no stability promise): draws the live figure as an edit record
   * would leave it (editPreview.ts), null for as it is, and draws it so now. The package itself is never changed.
   */
  previewEdits(preview: Readonly<Anime25DEditPreview> | null): void {
    checkAdditions(preview?.added ?? [])
    checkTints(preview?.recolor ?? [])
    checkMarks(preview?.recolor ?? [])
    checkPreviewedChains(preview?.chains ?? {})
    const drawn = this.drawn !== null
    // Placed first: what cannot be made (a lost context) throws here, and the preview before stays the one placed next.
    const changed = !this.disposed && !this.making && this.layers.length > 0 && this.placeEdits(preview)
    this.editPreview = preview
    if (changed) {
      // Other layers are another figure: a pose of the one before is not of it, nor is its last frame.
      this.drawn = null
      this.poses.reset()
    }
    this.applyPreview()
    // Seen at once on a figure that is not ticking (a layer added where the figure now is); a pose shown meanwhile
    // takes it when it is shown again.
    if (!this.disposed && !this.making && drawn && !this.poses.showing) {
      if (changed) {
        this.deform()
        this.uploadGeometry()
      }
      this.draw()
    }
  }

  /** What is shown, a pose or the live figure as it stands, drawn anew: a preview's arm is made. */
  private redrawShown(): void {
    // (Also while nothing may be drawn: the pictures the pose was shown with are gone.)
    this.poses.retake()
    if (this.disposed || this.making || this.drawn === null) return
    if (this.poses.showing) this.poses.redraw(this.presented())
    else this.draw()
  }

  /** Each live layer's look for the preview, also when the colours of its arms' parts cannot be laid, which throws. */
  private applyPreview(): void {
    // (An addition's opacity is its own drawn layer's.)
    const added = new Map(this.added.entries.flatMap(({ addition, layer }) => layer ? [[layer, addition] as const] : []))
    try {
      this.showMarks(added)
    }
    finally {
      const made = this.armVariants.modelledArms().flatMap(({ arm }) => arm.gestures.map(({ layer }) => layer).filter(layer => layer.ownTexture))
      applyEditPreview(this.layers, this.editPreview, added, new Set(made))
    }
  }

  /** The preview's colours on the parts of the arms' layers that turn with a piece. */
  private showMarks(added: ReadonlyMap<Anime25DRenderableLayer, unknown>): void {
    const recolor = this.editPreview?.recolor ?? []
    if ((recolor.length > 0 || this.marks.any) && !this.disposed && this.armsIn && this.atlasImage && this.atlasTexture) {
      const { gl, program, atlasImage: atlas, atlasTexture: texture } = this
      const { sources, patches, canvas: { width: canvasWidth, height: canvasHeight } } = this.previewed
      const layers = this.layers.filter(layer => !added.has(layer))
      this.marks.show({ gl, layers, sources, patches, atlas, texture, canvasHeight, arm: { gl, atlas, canvasWidth, texture, program } }, recolor)
    }
  }

  /** The preview taken on by an outfit being taken, which cannot fail: what of it cannot be made is left out. */
  private takeAdditions(): void {
    try {
      this.placeEdits(this.editPreview)
    }
    catch {
      // Only a lost context fails here (previewEdits checked them): the outfit is taken without what was not made.
    }
    try {
      this.applyPreview()
    }
    catch (error) {
      console.warn('[figure] a previewed colour is not on the arm: it could not be laid', error)
    }
  }

  /** The preview's additions, and the chains it gives the layers, theirs too; true when any layer is another or is meshed anew. */
  private placeEdits(preview: Readonly<Anime25DEditPreview> | null): boolean {
    const added = this.placeAdditions(preview?.added ?? [])
    if (!placeChains(this.chained, this.layers, preview?.chains ?? {}, this.editContext())) return added
    this.poses.leave(this.presented())
    this.touchLayers = touchLayersFor(this.layers, this.collarClip)
    return true
  }

  /** What is made for an editor's preview is made with. */
  private editContext(): AddedLayerContext {
    return { gl: this.gl, program: this.program, playback: this.playback, current: this.current, collarClip: this.collarClip, atlas: this.atlasImage, pieces: this.holdsPieces }
  }

  /**
   * The live layers with the preview's additions among them (editAddition.ts), and what is picked among them; true
   * when they changed. A pose shown is taken away: its frame draws the layers before.
   */
  private placeAdditions(additions: readonly Readonly<Anime25DEditAddition>[]): boolean {
    const unchanged = additions.length === this.added.entries.length &&
      additions.every((addition, index) => this.added.entries[index].addition === addition)
    if (unchanged) return false
    this.layers = placeAddedLayers(this.added, this.layers, additions, this.editContext())
    if (this.armsIn) this.armVariants.carry(carriedPieces(this.layers))
    this.poses.leave(this.presented())
    this.touchLayers = touchLayersFor(this.layers, this.collarClip)
    return true
  }

  /**
   * For authoring tools (see the ./workbench entry; no stability promise): the point of the package's canvas
   * (docs/format.md §2.1, canvas pixels) shown at a point in client coordinates, as an `add` step's `x` and `y` are
   * given; null with no canvas on the page or none laid out (resize). A point off the canvas maps as well, beyond its
   * edges. The stage draws the whole canvas over its element, so this holds as the figure moves: she turns, breathes
   * and leans on the canvas, which stays where it is on the page. The element's border box is taken for it: a CSS
   * border, padding, object-fit, rotation or skew on it is not followed.
   */
  canvasPointAtClient(clientX: number, clientY: number): { x: number; y: number } | null {
    const shown = this.canvasOnPage()
    if (!shown || !Number.isFinite(clientX) || !Number.isFinite(clientY)) return null
    return { x: (clientX - shown.rect.left) * shown.width / shown.rect.width, y: (clientY - shown.rect.top) * shown.height / shown.rect.height }
  }

  /** For authoring tools: the client point a point of the package's canvas is shown at (canvasPointAtClient's inverse). */
  clientPointOfCanvas(x: number, y: number): { x: number; y: number } | null {
    const shown = this.canvasOnPage()
    if (!shown || !Number.isFinite(x) || !Number.isFinite(y)) return null
    return { x: shown.rect.left + x * shown.rect.width / shown.width, y: shown.rect.top + y * shown.rect.height / shown.height }
  }

  /**
   * For authoring tools: where the middle of a piece worn on `side`'s arm (`mount` handwear) is as that arm hangs, which
   * an `add` step is given in, for it to be drawn at (`x`, `y`) of the canvas as the live arm is now. Null where that
   * arm is not drawn as a modelled one now. `bone`, the one it went with as it was dragged so far, is kept where it still can be.
   */
  hangingPointOfWorn(side: Anime25DArmSide, x: number, y: number, bone?: number): Anime25DWornPoint | null {
    return this.armVariants.wornPoint(side, 'hanging', x, y, bone)
  }

  /**
   * For authoring tools: where a point worn on `side`'s arm at (`x`, `y`) as it hangs is drawn now (hangingPointOfWorn's
   * inverse), on `bone`, its piece's; without, on the one a piece whose middle it is goes with.
   */
  drawnPointOfWorn(side: Anime25DArmSide, x: number, y: number, bone?: number): Anime25DWornPoint | null {
    return this.armVariants.wornPoint(side, 'now', x, y, bone)
  }

  /**
   * For authoring tools: where the bones of `side`'s modelled arm are on the canvas (clientPointOfCanvas puts them on the
   * page) as it was last drawn, null while the drawn arm is shown there; or, with `aim`, where they would be with the hand
   * there (aimArm) and the body as it is now. It works out bones only, and changes and draws nothing. Null too with no
   * modelled arm on that side, before the first frame, and for an aim that is not numbers.
   */
  armBonesOnCanvas(side: Anime25DArmSide, aim?: Anime25DArmAim): Anime25DArmBones | null {
    return this.armVariants.bones(side, aim)
  }

  /**
   * For authoring tools (see the ./workbench entry; no stability promise): the chains of joints that the part drawn alone
   * in the package's layer `layer` swings by now, as the package has it and on the canvas as last drawn (as
   * armBonesOnCanvas: with the body's lean, of the live figure, not of a pose shown). Null for a layer without such a
   * part, or whose part moves with no joints, and while an outfit is being taken (docs/edit-record.md §7). It changes and draws
   * nothing.
   */
  partChains(layer: string): Anime25DPartChains | null {
    return this.disposed || this.making ? null : partChainsOf(this.layers, layer, this.drawn && this.renderFrame)
  }

  /** The canvas element's box on the page and the package canvas it shows; null with none laid out. */
  private canvasOnPage(): { rect: DOMRect; width: number; height: number } | null {
    const canvas = this.gl.canvas
    if (this.disposed || !(canvas instanceof HTMLCanvasElement)) return null
    const rect = canvas.getBoundingClientRect()
    // The canvas as it is drawn (resize): the view the shader maps, as touches are mapped (touchPointInView).
    const { viewWidth: width, viewHeight: height } = this.renderFrame
    return this.laidOut && rect.width > 0 && rect.height > 0 && width > 0 && height > 0 ? { rect, width, height } : null
  }

  /**
   * For authoring tools (see the ./workbench entry; no stability promise): the package's layer drawn uppermost under
   * a point in client coordinates, among those `accept` takes (all, without it), past any the preview hides; null
   * for none. What lies over the ones not taken does not stop the pick: an earring is picked through the hair. A modelled
   * arm is picked where it is drawn (its gesture's layer; hanging, the portrait's arm), drawn once more to be read: some
   * milliseconds a call.
   */
  pickPackageLayer(clientX: number, clientY: number, accept?: (layer: Readonly<Anime25DPlaybackLayer>) => boolean): Anime25DPlaybackLayer | null {
    const point = this.touchable(clientX, clientY)
    if (!point) return null
    const under = this.armVariants.modelledLayers()
    const taken = ({ source, editLook }: Pick<Anime25DGpuLayer, 'source' | 'editLook'>) => !editLook?.hidden && (!accept || accept(packageLayerOf(source)))
    const pick = (among: TouchPaintLayer[]) => {
      const hit = this.hitAmong(clientX, clientY, among)
      return hit ? packageLayerOf(among[hit.layerIndex].paint.source) : null
    }
    // A modelled arm is over all the rest wherever it is, but for what lies on it.
    const { viewWidth, viewHeight } = this.renderFrame
    const { drawingBufferWidth: width, drawingBufferHeight: height } = this.gl
    for (const { layer, over } of this.armVariants.modelledAt(point.x, point.y, { x: width / viewWidth, y: height / viewHeight }, width, height)) {
      for (const layers of over) {
        const on = pick(this.touchLayers.filter(({ paint }) => (layers as readonly unknown[]).includes(paint) && taken(paint)))
        if (on) return on
      }
      if (layer && taken(layer)) return packageLayerOf(layer.source)
    }
    return pick(this.touchLayers.filter(({ paint }) => !(under as ReadonlySet<unknown>).has(paint) && taken(paint)))
  }

  private hitAmong(clientX: number, clientY: number, layers: TouchPaintLayer[], opacities?: ReadonlyMap<unknown, number>): VisibleTouchHit | null {
    const point = this.touchable(clientX, clientY)
    if (!point || !this.touchAtlas) return null
    const drawing = drawingOf(this.playback)
    if (!drawing) return hitTestVisibleTouch(point.x, point.y, layers, this.touchAtlas, this.renderFrame, opacities)
    // (Those not asked for still say where the others lie and what they are cut to.)
    const drawn = drawnTouchLayers(this.touchLayers, drawing, this.switches.now()).filter(({ paint }) => layers.some(layer => layer.paint === paint))
    const hit = hitTestVisibleTouch(point.x, point.y, drawn, this.touchAtlas, this.renderFrame, opacities)
    return hit && { ...hit, layerIndex: layers.findIndex(({ paint }) => paint === drawn[hit.layerIndex]!.paint) }
  }

  /** The canvas point under a point in client coordinates, while what is drawn there can be told; else null. */
  private touchable(clientX: number, clientY: number): { x: number; y: number } | null {
    const canvas = this.gl.canvas
    if (
      this.disposed ||
      this.making ||
      this.poses.showing ||
      !this.touchAtlas ||
      !(canvas instanceof HTMLCanvasElement)
    ) {
      return null
}
    return touchPointInView(
      clientX,
      clientY,
      canvas.getBoundingClientRect(),
      {
        width: this.renderFrame.viewWidth,
        height: this.renderFrame.viewHeight,
      },
    )
  }

  private adoptPackage(state: PackageState<Measured>): void {
    const { playback, motionEnvelopeProfile } = state
    this.playback = playback
    this.closedEyes.bind(state.closedEyes)
    this.rigManifest = state.rigManifest
    this.motionEnvelopeProfile = motionEnvelopeProfile
    this.driving.bind(state.measured, motionEnvelopeProfile)
    this.body.bind(state.body)
    this.face.bind(state.face)
  }

  /** The seconds the figure has moved through, which `current` is written for. */
  animationTime(): number {
    return this.time
  }

  /** The gesture arms each side of the picture was drawn with. */
  armVariantGestures(): Record<Anime25DArmSide, string[]> {
    return this.armVariants.gestures()
  }

  /** The gesture each side is raising or holding now. */
  raisedArmVariants(): Record<Anime25DArmSide, string | null> {
    return this.armVariants.raised()
  }

  /**
   * Put a side's hand where `aim` says (from its shoulder, in arm lengths), from wherever the arm is and whatever
   * the drivers ask; null lets it follow them again. Led a little each frame the hand is there at once; moved
   * far at once the arm goes there. A hand drawn on the face goes with the face too, near where it was drawn on it.
   * Only a modelled gesture arm of a bound figure can.
   */
  aimArm(side: Anime25DArmSide, aim: Anime25DArmAim | null): void {
    this.armVariants.aim(side, aim)
  }

  /** The aim that holds a side's arm where its `gesture` holds it (as drawn, or its `held` off that): a place to start an aim from. */
  armGestureAim(side: Anime25DArmSide, gesture: string): Anime25DArmAim | null {
    return this.armVariants.aimOf(side, gesture)
  }

  /** What was drawn this frame, copied out for tests and inspectors. */
  inspect(): Anime25DInspection {
    const { current, layers, collarClip, renderFrame } = this
    return inspectAnime25DFrame({ current, layers, collarClip, renderFrame, torsoYaw: this.body.torsoTurn(), figurePitch: this.body.secondaryDeformationFrame.figure?.pitch?.angle })
  }

  /** The package, its motion envelope, the frame cost and the driver as it now stands. */
  debugSnapshot(): Anime25DDebugSnapshot {
    return describeAnime25DPlayback(
      this.playback,
      this.motionEnvelopeProfile,
      this.performanceTelemetry.observe(),
      { ...this.current },
    )
  }

  resize(cssWidth: number, cssHeight: number, devicePixelRatio: number): void {
    if (!shouldApplyAnime25DResize(cssWidth, cssHeight)) return
    const { width: pixelWidth, height: pixelHeight } = this.playback.pixelCanvas
    const surface = resolveAnime25DRenderSurface({
      sourceWidth: pixelWidth,
      sourceHeight: pixelHeight,
      cssWidth,
      cssHeight,
      devicePixelRatio,
    })
    const canvas = this.gl.canvas
    const cleared = canvas instanceof HTMLCanvasElement
      && (canvas.width !== surface.bufferWidth || canvas.height !== surface.bufferHeight)
    if (canvas instanceof HTMLCanvasElement) {
      if (canvas.width !== surface.bufferWidth)
        canvas.width = surface.bufferWidth
      if (canvas.height !== surface.bufferHeight)
        canvas.height = surface.bufferHeight
      const nextWidth = `${surface.displayWidth}px`
      const nextHeight = `${surface.displayHeight}px`
      if (canvas.style.width !== nextWidth) canvas.style.width = nextWidth
      if (canvas.style.height !== nextHeight) canvas.style.height = nextHeight
    }
    this.renderFrame.viewWidth = pixelWidth
    this.renderFrame.viewHeight = pixelHeight
    this.laidOut = true
    this.gl.viewport(0, 0, surface.bufferWidth, surface.bufferHeight)
    this.updateAtlasSampling()
    // 改缓冲区会清空画布；ResizeObserver 跑在本帧 rAF 之后、绘制之前，不当场补画就空一帧。
    // 换装正在建手臂时不补画（新装还没建完）：画布空着，建完后由 commitSwap 补画一次。
if (cleared && this.making && !this.disposed) this.owesFrame = true
    if (!cleared || this.disposed || this.making || this.layers.length === 0) return
    if (this.poses.showing) this.poses.redraw(this.presented())
    else this.draw()
  }

  /**
   * The figure's own frame drawn last, as data (pose.ts), also while another is shown: drawn again it is the same
   * picture to the pixel, but for a glint on her jewellery, which passes and is drawn only live. Null until one is drawn, for another outfit until its own, and while one is being taken in.
   */
  getPose(): Anime25DPose | null {
    return this.disposed || this.making || !this.drawn ? null : this.poses.take(this.presented(), this.drawn, this.time, this.current)
  }

  /**
   * Draws a pose in place of the figure, which does not move by it: the next tick goes on from where it was. False,
   * and nothing drawn, for a pose that is not of this outfit, or while an outfit is being taken in. Meanwhile nothing
   * is touched (hitTestTouch) or corrected; inspect() is of the figure's own frame.
   */
  renderPose(pose: Readonly<Anime25DPose>): boolean {
    return !this.disposed && !this.making && this.layers.length > 0 && this.poses.show(this.presented(), pose)
  }

  /**
   * The live package's light atlas (docs/light.md §7: its surface's normals and heights, laid out as its atlas), or
   * null for none. With one, a key light shades the figure by its surface and its parts cast shadows on one another;
   * without, the light goes by the figure's outline alone. A new package starts without one. An ImageBitmap is made
   * premultiplied: WebGL uploads its pixels as they are.
   */
  setLightAtlas(source: HTMLImageElement | ImageBitmap | null): void {
    if (this.disposed) return
    this.lightAtlasAsked += 1
    this.lighting.setAtlas(this.gl, source ? createAtlasTexture(this.gl, source) : null)
  }

  /**
   * setLightAtlas from a URL, for the package that is live when it is called: call it once that package is in (after
   * loadAtlas or replaceLivePackage has resolved). It is dropped if another package is swapped in, or another light
   * atlas asked for, before it arrives.
   */
  async loadLightAtlas(url: string): Promise<void> {
    const texture = this.atlasTexture
    const asked = this.lightAtlasAsked += 1
    const image = await loadImage(url)
    if (this.atlasTexture === texture && this.lightAtlasAsked === asked) this.setLightAtlas(image)
  }

  /**
   * Lights the figure (docs/light.md): a key light across the figure itself, a rim on the outline toward the light, a
   * faint glow, a grade and an atmosphere behind her, each only as asked; null is none, as it is until asked. The
   * light eases from the one drawn now as the stage ticks, over about a second; `immediate` takes it at once. Either
   * is drawn with the next tick or redraw. With none asked for, nothing of it is compiled or drawn.
   */
  setLight(light: FigureLight | null, options: { immediate?: boolean } = {}): void {
    this.lighting.set(light, options.immediate === true)
  }

  /**
   * Whether a bust ends in a soft fade over its lowest eighth or so (BUST_FADE) instead of a cut: off unless asked, as a
   * host that fades the figure itself would fade it twice. A standing figure (one with ground) never fades. Drawn
   * with the next tick or redraw.
   */
  setBustFade(on: boolean): void {
    this.fadeAsked = on === true
  }

  /**
   * Makes a figure held in a pose come round whole in `seconds`, for a recording that is to loop: the sway of a modelled
   * arm held up, its wave, and the air in the hair and clothes (`hairWind`) each run at the rate nearest their own that
   * goes a whole number of times into it. Null, as at first, lets each run at its own. The breath and the breathing
   * body come round every 3.4 s: ask for a whole number of those. The idle sway (`idle`), crying, the
   * thinking sticker and a light's atmosphere keep their own rates. The hand and the air jump to where the new rates
   * have them, so ask before what is recorded.
   */
  setLoop(seconds: number | null): void {
    this.loop = loopLength(seconds)
  }

  private bustFade(): BustFade | null {
    return this.fadeAsked && this.playback?.anchors.groundY === undefined ? this.fade : null
  }

  /** The light drawn now, as eased toward what setLight asked. */
  light(): Readonly<ResolvedFigureLight> {
    return this.lighting.now()
  }

  private presented(): PresentedFigure {
    return { drawing: drawingOf(this.playback), layers: this.layers, collarClip: this.collarClip, armVariants: this.armVariants, atlas: this.atlasTexture, mouth: this.face.mouth }
  }

  tick(deltaSeconds: number): void {
    if (this.disposed || this.making || this.layers.length === 0) return
    this.poses.leave(this.presented())
    const elapsed = animationElapsedSeconds(deltaSeconds)
    this.lighting.advance(elapsed)
    const catchup = animationCatchupSeconds(elapsed)
    const substeps = animationSubstepCount(catchup)
    const dt = catchup / substeps
    const dropped = elapsed > 0.05
    this.time += elapsed - catchup
    if (!this.performanceTelemetry.shouldSample()) {
      for (let step = 0; step < substeps; step += 1) {
        this.time += dt
        this.smoothDriver(dt)
        this.body.updateSprings(dt, this.layers, this.time, this.loop)
      }
      this.deform()
      this.glints?.update(this.time)
      this.uploadGeometry()
      this.draw()
      if (dropped) this.driving.frame({ dropped: true })
      return
    }
    const work = createAnime25DFrameWork()
    const frameStarted = performance.now()
    let driverMs = 0
    let springsMs = 0
    for (let step = 0; step < substeps; step += 1) {
      this.time += dt
      const driverStarted = performance.now()
      this.smoothDriver(dt)
      const driverFinished = performance.now()
      this.body.updateSprings(dt, this.layers, this.time, this.loop)
      const springsFinished = performance.now()
      driverMs += driverFinished - driverStarted
      springsMs += springsFinished - driverFinished
    }
    const springsFinished = performance.now()
    this.deform(work)
    this.glints?.update(this.time)
    this.uploadGeometry(work)
    const deformFinished = performance.now()
    this.draw(work)
    const drawFinished = performance.now()
    this.performanceTelemetry.record({
      ...work,
      frameCpuMs: drawFinished - frameStarted,
      driverMs,
      springsMs,
      deformMs: deformFinished - springsFinished,
      drawSubmitMs: drawFinished - deformFinished,
    })
    this.driving.frame({
      dropped,
      cpuMs: drawFinished - frameStarted,
    })
  }

  dispose(): void {
    if (this.disposed) return
    this.disposed = true
    this.atlasAbort?.abort()
    this.atlasAbort = null
    this.takingAbort.abort()
    this.atlasReader.dispose()
    this.marks.reset()
    this.armVariants.dispose()
    this.glints?.dispose()
    this.glints = null
    releaseCompiledGpu(this.gl, this.layers, this.collarClip, this.atlasTexture)
    this.face.dispose()
    this.layers = []
    this.added = { entries: [] }
    this.atlasImage = null
    this.collarClip = null
    this.atlasTexture = null
    this.touchAtlas = null
    this.touchLayers = []
    this.gl.deleteProgram(this.program)
    disposeAnime25DRendererBindings(this.gl, this.rendererBindings)
    this.spinnerSticker.dispose(this.gl)
    this.fade.dispose(this.gl)
    this.lighting.dispose(this.gl)
    // A canvas still in the document must keep the context
    try {
      const surface = this.gl.canvas
      if (surface instanceof HTMLCanvasElement && surface.isConnected) return
      this.gl.getExtension('WEBGL_lose_context')?.loseContext()
    } catch {
      /* ignore */
    }
  }

  /** One substep of the driver: the pose's inertia let go, the driving's step, posture, inertia again. */
  private smoothDriver(dt: number): void {
    this.spinnerSticker.update(this.time, this.driving.spinnerLevel())
    this.gestureCarry.release(this.current)
    this.poseInertia.release(this.current)
    this.driving.step(dt, this.time)
    this.body.stepPosture(dt, this.time)
    this.poseInertia.step(this.current, dt, Boolean(this.body.secondaryDeformationFrame.figure?.pitch))
    // The body's small answer to a raised hand (gestureCarry), on top of all the pose's own.
    this.gestureCarry.step(this.current, dt, this.armVariants.raised())
    // (At once until a frame has been drawn: what is first seen is not seen changing places.)
    this.switches.step(drawingOf(this.playback)?.switches, this.current, this.drawn ? dt : Infinity)
  }

  /**
   * Write this frame's shared deformation inputs: chest, jaw and mouth frames,
   * layer opacity, and the collar clip. Returns what changed since last frame.
   */
  private prepareDeformationFrames(work?: Anime25DFrameWork) {
    const body = this.body
    body.prepareHeadFrame(this.time)
    body.prepareChestFrame(this.time)
    const faceInput = this.faceInput
    faceInput.time = this.time
    faceInput.jawDrop = body.jawDrop()
    faceInput.jawOpen = body.jawOpen()
    faceInput.stickerFaceMotion = this.driving.stickerFaceMotion
    faceInput.stickerMouthShare = this.driving.stickerMouthShare
    faceInput.headTurn = body.secondaryDeformationFrame.headTurn ?? null
    const deformationChanges = this.face.prepare(faceInput, this.layers)
    this.armVariants.follow(this.current)
    this.armVariants.applyOpacity(this.time, this.loop)
    const collarMotion = body.prepareCollarMotion()
    if (this.collarClip) {
      deformCollarClipMesh(this.collarClip, collarMotion, body.neckDepth)
      const neck = this.layers.find((layer) => layer.source.role === 'neck')
      carryCollarClipOnFigure(this.collarClip, neck?.secondaryDeformation, body.secondaryDeformationFrame)
      if (work) {
        work.deformedLayers += 1
        work.deformedVertices += this.collarClip.rest.length / 2
      }
    }
    return deformationChanges
  }

  private deform(work?: Anime25DFrameWork): void {
    const deformationChanges = this.prepareDeformationFrames(work)
    const e = this.current
    const t = this.time
    const secondaryDeformationFrame = this.body.secondaryDeformationFrame
    const context = this.layerContext
    context.anchors = this.playback.anchors
    context.current = e
    context.time = t
    context.loop = this.loop
    context.deformationFrame = this.face.deformationFrame
    context.ownFace = this.face.own
    context.secondaryDeformationFrame = secondaryDeformationFrame
    context.headJellyElement = this.body.headJellyFor(e.physics)
    context.headStretch = this.body.headStretch()
    deformLayers(
      this.layers,
      context,
      deformationChanges,
      (layer) => (e.physics ? this.body.jellyFor(layer) : undefined),
      work,
    )
    const settledBytes = settleDependentLayers(
      this.layers,
      secondaryDeformationFrame,
      t,
      e,
      this.loop,
    )
    this.armVariants.applyLift(t, secondaryDeformationFrame, this.renderFrame)
    if (work) work.savedUploadBytes += settledBytes
  }

  private uploadGeometry(work?: Anime25DFrameWork): void {
    const { gl } = this
    if (this.collarClip) {
      const uploadStarted = work ? performance.now() : 0
      uploadCollarClipMesh(gl, this.collarClip)
      if (work) {
        work.uploadedBytes += this.collarClip.deformed.byteLength
        work.uploadSubmitMs += performance.now() - uploadStarted
      }
    }
    for (const layer of this.layers) {
      if (!layer.geometryDirty) continue
      gl.bindBuffer(gl.ARRAY_BUFFER, layer.vertexBuffer)
      const uploadStarted = work ? performance.now() : 0
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, layer.deformed)
      if (layer.hangBend) (layer.uploaded ??= new Float32Array(layer.deformed.length)).set(layer.deformed)
      layer.geometryDirty = false
      if (work) {
        work.uploadedBytes += layer.deformed.byteLength
        work.uploadSubmitMs += performance.now() - uploadStarted
      }
    }
  }

  /** What drawing the figure as it now is takes. */
  private frameNow(): DrawnFrame {
    const { renderFrame, playback: { anchors: a } } = this
    const faceWidth = a.face.x1 - a.face.x0
    const point = this.body.headPointNow(a.face.x1 - faceWidth * 0.04, a.face.y0 + (a.face.y1 - a.face.y0) * 0.08)
    return {
      layers: drawOrder(this.layers, this.body.secondaryDeformationFrame.standing),
      drawing: drawingOf(this.playback),
      switched: this.switches.now(),
      collarClip: this.collarClip,
      renderFrame,
      arms: this.atlasTexture ? this.armVariants.drawnArms() : [],
      sticker: this.atlasTexture
        ? this.spinnerSticker.shown(this.time, this.driving.spinnerLevel(), point.x, point.y, faceWidth * 0.155)
        : null,
    }
  }

  /**
   * The layer program's atlas sampling for how large an atlas pixel is drawn now (atlasSamplingProgram.ts): drawing
   * buffer pixels over the atlas pixels across the view. Not before the first resize(), before which nothing is drawn.
   */
  private updateAtlasSampling(): void {
    const { viewWidth } = this.renderFrame
    if (!this.disposed && viewWidth > 1) this.sampling.update(this.gl.drawingBufferWidth / (viewWidth * this.atlasTexelsPerUnit), this.finerAtlas)
  }

  private draw(work?: Anime25DFrameWork): void {
    this.renderFrame.time = this.time
    this.renderFrame.eyeCry = this.current.eyeCry
    const frame = this.frameNow()
    this.drawn = frame
    drawFrame({ gl: this.gl, program: this.program, bindings: this.rendererBindings, armVariants: this.armVariants, sticker: this.spinnerSticker, lighting: this.lighting, bustFade: () => this.bustFade() }, this.atlasTexture, frame, work)
    this.driving.drawn()
  }
}
