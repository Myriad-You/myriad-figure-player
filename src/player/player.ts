import type { FigureLight, ResolvedFigureLight } from '../light/light'
import type { Anime25DBasicFigure } from '../motion/basicDriving'
import type { Anime25DDriver } from '../motion/driver'
import type { MeropeRigManifest } from '../package/manifest/types'
import type { Anime25DPlaybackDocument } from '../package/types'
import type { Anime25DPose } from '../pose/pose'
import type { Anime25DInspection } from './playerInspection'
import type { VisibleTouchHit } from './touchVisibility'
import { Anime25DBasicDriving } from '../motion/basicDriving'
import { Anime25DStage } from '../stage/stage'

/**
 * A figure on a canvas that lives on its own: the stage (Anime25DStage) moved by the basic driving
 * (Anime25DBasicDriving), which sways, blinks and eases toward what set() asks.
 *
 * The page drives the frames. Nothing is drawn until the atlas is in (loadAtlas or replaceLivePackage) and resize()
 * has given the canvas its size; then each animation frame the page calls tick() with the seconds since the last
 * one, usually from requestAnimationFrame, and stops calling it while the figure is hidden. A long gap is caught up
 * on only so far, so a page coming back does not fast-forward. resize() goes with every change of the canvas's
 * CSS size or the device pixel ratio. dispose() releases the GPU.
 */
export class FigurePlayer {
  private readonly driving: Anime25DBasicDriving
  private readonly stage: Anime25DStage<Anime25DBasicFigure>

  /** `random` decides the blinks; seed it for a repeatable figure. Throws a FigureError without WebGL2. */
  constructor(
    canvas: HTMLCanvasElement,
    playback: Anime25DPlaybackDocument,
    rigManifest?: MeropeRigManifest,
    random: () => number = Math.random,
  ) {
    this.driving = new Anime25DBasicDriving(random)
    this.stage = new Anime25DStage(canvas, playback, rigManifest, this.driving, this.driving.shared)
  }

  /** Asks for some of the driver's values, each bounded to its range; the figure eases there. */
  set(partial: Partial<Anime25DDriver>): void {
    this.driving.set(partial)
  }

  /** What has been asked for (set), not what is drawn now (inspect().driver). */
  get(): Anime25DDriver {
    return { ...this.driving.target }
  }

  /** The pointer over the canvas, −1…1 across and down it; followed while the driver's `followPointer` is on. */
  setPointer(x: number, y: number, inside: boolean): void {
    this.driving.setPointer(x, y, inside)
  }

  /** The light drawn now, as eased toward what was asked: every value in range, every default filled in. */
  light(): Readonly<ResolvedFigureLight> {
    return this.stage.light()
  }

  /**
   * The live package's light atlas (docs/light.md §7), or null for none: with it a key light shades the figure by
   * its surface and its parts cast shadows on one another. A new package starts without one. An ImageBitmap is made
   * premultiplied (`premultiplyAlpha: 'premultiply'`): WebGL uploads its pixels as they are.
   */
  setLightAtlas(source: HTMLImageElement | ImageBitmap | null): void {
    this.stage.setLightAtlas(source)
  }

  /** setLightAtlas from a URL, for the package live now: call it once that package is in. */
  loadLightAtlas(url: string): Promise<void> {
    return this.stage.loadLightAtlas(url)
  }

  /** Lights the figure (docs/light.md); null is none. Eased toward over about a second unless `immediate`. */
  setLight(light: FigureLight | null, options?: { immediate?: boolean }): void {
    this.stage.setLight(light, options)
  }

  /**
   * Whether a bust ends in a soft fade at its lower edge instead of a cut; off until asked. A host that fades the
   * figure in its own view leaves it off. A standing figure never fades.
   */
  setBustFade(on: boolean): void {
    this.stage.setBustFade(on)
  }

  /**
   * Makes a figure held in a pose come round whole in `seconds`, for a recording that is to loop; null, as at first,
   * does not. A whole number of breaths (3.4 s each), asked before what is recorded (see Anime25DStage.setLoop).
   */
  setLoop(seconds: number | null): void {
    this.stage.setLoop(seconds)
  }

  /** Blinks now, then goes on blinking at its own pace. */
  blinkNow(): void {
    this.driving.blinkNow(this.stage.animationTime())
  }

  /** Moves the figure on by `deltaSeconds` and draws it. */
  tick(deltaSeconds: number): void {
    this.stage.tick(deltaSeconds)
  }

  resize(cssWidth: number, cssHeight: number, devicePixelRatio: number): void {
    this.stage.resize(cssWidth, cssHeight, devicePixelRatio)
  }

  /**
   * Another outfit; the last one keeps drawing until it is ready, and stays if it fails. Resolves once it is taken;
   * one overtaken by the next call or by dispose() rejects with an error named AbortError.
   */
  replaceLivePackage(playback: Anime25DPlaybackDocument, rigManifest: MeropeRigManifest | undefined, atlasUrl: string): Promise<void> {
    return this.stage.replaceLivePackage(playback, rigManifest, atlasUrl)
  }

  /** The atlas of the package the player was made with; settles as replaceLivePackage does. */
  loadAtlas(url: string): Promise<void> {
    return this.stage.loadAtlas(url)
  }

  /** What is drawn under a point in client coordinates, if anything. */
  hitTestTouch(clientX: number, clientY: number): VisibleTouchHit | null {
    return this.stage.hitTestTouch(clientX, clientY)
  }

  /** The frame drawn last, as data; null until one is drawn. */
  getPose(): Anime25DPose | null {
    return this.stage.getPose()
  }

  /** Draws a pose in place of the figure; false for a pose of another outfit. */
  renderPose(pose: Readonly<Anime25DPose>): boolean {
    return this.stage.renderPose(pose)
  }

  /** What was drawn this frame, copied out. */
  inspect(): Anime25DInspection {
    return this.stage.inspect()
  }

  dispose(): void {
    this.stage.dispose()
  }
}
