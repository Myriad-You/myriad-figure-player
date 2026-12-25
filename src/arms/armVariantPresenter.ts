import type { Anime25DArmBones, Arm3DBodyFrame, Arm3DSide, ReadLayer } from '../arm3d/arm3dArm'
import type { Anime25DWornPoint } from '../arm3d/arm3dCarry'
import type { Arm3DClothFold, Arm3DClothLayer } from '../arm3d/arm3dClothLayer'
import type { Arm3DFrame } from '../arm3d/arm3dMotion'
import type { Anime25DArmAim } from '../arm3d/arm3dReach'
import type { Arm3DSurface } from '../arm3d/arm3dSurface'
import type { Arm3DBound, Arm3DView } from '../arm3d/arm3dView'
import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { Steps } from '../bind/steps'
import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DArmLift } from '../package/types'
import type { Anime25DRenderableLayer } from '../render/renderer'
import type { AtlasSource } from '../render/webglRuntime'
import type { Anime25DSecondaryDeformationFrame } from '../stage/secondaryDeformation'
import type { CarriedPiece, CarriedPieces } from './armCarried'
import type { ArmVariantGesture } from './armGestures'
import { arm3DRuntime, loadArm3DRuntime } from '../arm3d/arm3dLoad'
import { isAbort, runSteps } from '../bind/steps'
import { cutFrom } from '../clothes/partSplit'
import { carriedPieces } from './armCarried'

export type Anime25DArmSide = 'L' | 'R'

/** The driver that raises each gesture arm (directed by the `leftHandWave`… body controls). */
export const ARM_VARIANT_DRIVERS = {
  L: { wave: 'handWaveL', point: 'handPointL', chest: 'handChestL', chin: 'handChinL' },
  R: { wave: 'handWaveR', point: 'handPointR', chest: 'handChestR', chin: 'handChinR' },
} as const satisfies Record<Anime25DArmSide, Record<ArmVariantGesture, keyof Anime25DDriver>>
/** A gesture's driver past this raises it; the strongest one on a side wins. */
const RAISED_AT = 0.5
/** A cloth's piece counts as drawn where it is at least this opaque. */
const CLOTH_DRAWN = 4 / 255

/**
 * Raises a drawn gesture arm (an `arm-variant` layer) in from below the
 * picture over the portrait's own arm, and puts it back down the same way
 * played backwards:
 *
 * - rising, RISE_SECONDS: the gesture arm is opaque from the first frame and
 *   eases up out of RISE_SHARE of the drop from its top to the canvas floor;
 *   the portrait's arm stays under it until halfway, then fades out by the
 *   end (gone sooner, a white gap shows for two or three frames);
 * - lowering is exactly that backwards: the portrait's arm is back by
 *   halfway, the gesture arm sinks slow then fast and is gone at the floor
 *   (faded on the way down, it dissolves for about three frames);
 * - an arm across the body (`shoulder` lift) stays on its shoulder and lifts
 *   most at the hand, or it shows a second shoulder as it comes up; a hand
 *   raised clear of the body moves whole (weighted, it is squashed).
 *
 * One gesture per side at a time: another one waits for this one to go down.
 * On a side whose arm is a modelled one, the gestures it has no model of come up
 * this way too: the modelled arm hangs and leaves the portrait's own in its
 * place first, and comes back once the gesture arm is down.
 */
export const ARM_VARIANT_RISE_SECONDS = 0.3
const RISE_SHARE = 0.35
/** A `shoulder` lift reaches its full shift this share of the arm's length from the shoulder. */
const SHOULDER_REACH = 0.6
/** The shoulder: the top of the portrait's arm, over the rows this close to it. */
const SHOULDER_ROWS = 20

interface BoundVariant {
  layer: Anime25DGpuLayer
  gesture: string
  rise: number
  /** Per-vertex share of the shift (`shoulder` lift); null moves the layer whole. */
  weights: Float32Array | null
}

interface SideState {
  bases: Anime25DGpuLayer[]
  /** What the drawn arm wears that is a layer of its own: it goes as that arm does. */
  carried: readonly CarriedPiece[]
  variants: BoundVariant[]
  shown: BoundVariant | null
  phase: 'rising' | 'held' | 'lowering' | null
  since: number
  wanted: string | null
  /** The shift last written into the shown layer's vertices. */
  written: number
}

/** What a gesture arm with a 3D model needs to be drawn: the figure's context and its atlas. */
export interface Anime25DArmGpu {
  gl: WebGL2RenderingContext
  atlas: HTMLImageElement
  canvasWidth: number
  /** The atlas as uploaded and the layers' program: with them a figure's cloth over its arm is a piece of its own. */
  texture?: WebGLTexture
  program?: WebGLProgram
}

/** A modelled arm to draw: drawing turns the bound arm's elbow on from `twist`. */
export interface DrawnArm {
  bound: Arm3DBound
  frame: Arm3DFrame
  twist: number | undefined
}

/** A side's modelled arm to draw this frame, with what is drawn again over it and its cloths away from their layers. */
export interface DrawnArms {
  side: Anime25DArmSide
  leaving: DrawnArm | null
  now: DrawnArm | null
  /** What it wears that is a layer of its own, laid on it. */
  carried: { upper: readonly Anime25DRenderableLayer[]; lower: readonly Anime25DRenderableLayer[] }
  front: readonly Anime25DRenderableLayer[]
  cloths: readonly { cloth: Arm3DClothLayer; fold: Arm3DClothFold; host: Anime25DRenderableLayer; over: readonly Anime25DRenderableLayer[] }[]
}

/** What a modelled arm is at a point of the canvas (`modelledAt`). */
export interface Anime25DArmPick {
  /** The layer it is there; null where it is not. */
  layer: Anime25DGpuLayer | null
  /** What lies over it there, if it is drawn there itself: layers drawn together, each over those after. */
  over: readonly (readonly Anime25DRenderableLayer[])[]
}

/** Gesture arms readied for a package, not yet the ones shown. Holds nothing on the GPU: it can just be let go. */
export interface ArmVariantBinding {
  layers: readonly Anime25DGpuLayer[]
  canvasHeight: number
  /** Each side's arms raised flat; of a modelled side's, those it turns out to have no model of. */
  sides: Record<Anime25DArmSide, SideState>
  /** Sides whose arm is to be a modelled one, made when shown. */
  modelled: Partial<Record<Anime25DArmSide, Anime25DArmGpu>>
  /** Of those, what readySteps worked out from the pictures, and what makes the rest on the GPU; null if it could not be. */
  ready: Partial<Record<Anime25DArmSide, { arm: Arm3DSide; make: () => Steps<void> } | null>>
}

export class Anime25DArmVariants {
  private sides: Record<Anime25DArmSide, SideState> = { L: emptySide(), R: emptySide() }
  /** Sides whose gesture arms carry a 3D model: that side's arm is the modelled one, hanging too, but while it raises one without. */
  private modelled: Partial<Record<Anime25DArmSide, Arm3DSide>> = {}
  private view: Arm3DView | null = null

  /** Readies the new layers' gesture arms while the arms shown stay as they are; adopt() shows them. */
  measure(layers: readonly Anime25DGpuLayer[], canvasHeight: number, gpu?: Anime25DArmGpu): ArmVariantBinding {
    const binding: ArmVariantBinding = { layers, canvasHeight, sides: { L: emptySide(), R: emptySide() }, modelled: {}, ready: {} }
    for (const side of ['L', 'R'] as const) {
      const bases = layers.filter((layer) => layer.source.role === 'handwear' && layer.source.side === side)
      const drawn = layers.filter((layer) => layer.source.role === 'arm-variant' && layer.source.armVariant && layer.source.side === side)
      const variants = drawn.map((layer) => {
        const { gesture, lift } = layer.source.armVariant!
        return { layer, gesture, rise: RISE_SHARE * Math.max(0, canvasHeight - minY(layer.rest)), weights: liftWeights(lift, layer.rest, bases) }
      })
      binding.sides[side] = { ...emptySide(), bases, variants }
      if (gpu && bases.length > 0 && drawn.some((layer) => layer.source.armVariant?.model)) binding.modelled[side] = gpu
    }
    return binding
  }

  /**
   * Works out the measured modelled arms from their pictures, making nothing on the GPU: the arms shown stay as
   * they are, and may go on being drawn between the steps. One that cannot be worked out is raised flat.
   */
  * readySteps(binding: ArmVariantBinding, atlas?: { read?: ReadLayer; from?: AtlasSource }): Steps<void> {
    const sides = (['L', 'R'] as const).filter((side) => binding.modelled[side] && !(side in binding.ready))
    if (sides.length === 0) return
    // The modelled arm's code is loaded the first time a package has one (arm3dLoad.ts), once for both its arms:
    // sliced, the step waits for it here, while the outfit shown goes on being drawn. What is waited for never fails,
    // so a stop asked meanwhile is thrown in here as one, and run straight through nothing is left unhandled.
    if (!arm3DRuntime()) {
      let unfetched: { error: unknown } | undefined
      yield loadArm3DRuntime().then(() => {}, (error: unknown) => { unfetched = { error } })
      if (!arm3DRuntime()) {
        // Run straight through (runSteps), nothing waits for the code: whoever does so loads it first.
        if (!unfetched) throw new Error('the modelled arm\'s code is not loaded: ready the arm sliced (runStepsSliced), or load it first (loadArm3DRuntime)')
        console.warn('[figure] gesture arm drawn flat: its 3D code could not be fetched (chunks/arm3dRuntime.js)', unfetched.error)
        for (const side of sides) binding.ready[side] = null
        return
      }
    }
    for (const side of sides) binding.ready[side] = yield* this.readyModelled(side, binding, binding.modelled[side]!, atlas)
  }

  /**
   * Shows measured arms in place of the ones shown. Their modelled arms are made only here, once the ones shown are
   * gone: two figures' at once take hundreds of MB. One that cannot be made is raised flat, so this does not fail.
   */
  adopt(binding: ArmVariantBinding): void {
    runSteps(this.adoptSteps(binding))
  }

  /** `adopt` in steps (readySteps first, where it has not been). Draw nothing until it ends: both figures' arms are partly gone. */
  * adoptSteps(binding: ArmVariantBinding): Steps<void> {
    yield* this.readySteps(binding)
    this.dropModelled()
    for (const side of ['L', 'R'] as const) {
      const ready = binding.ready[side]
      // What was readied is made once (its pictures go as they are laid on the GPU): adopted again, it is readied again.
      delete binding.ready[side]
      const modelled = ready ? yield* this.makeModelled(ready) : null
      this.sides[side] = binding.sides[side]
      if (modelled) {
        this.modelled[side] = modelled
        const variants = binding.sides[side].variants.filter(({ gesture }) => modelled.gestures.every((g) => g.gesture !== gesture))
        this.sides[side] = variants.length ? { ...binding.sides[side], variants } : emptySide()
      }
      for (const { layer } of this.sides[side].variants) {
        if (layer.deformed === layer.rest) {
          layer.deformed = layer.rest.slice()
          continue
        }
        // (As a modelled arm left it.)
        layer.deformed.set(layer.rest)
        layer.geometryDirty = true
      }
    }
    // An outfit with no modelled arm leaves nothing to draw with what readying another's made.
    this.releaseIdle()
  }

  /** A side's arm as a 3D model worked out from its pictures, if it can be; null raises its gestures flat. */
  private* readyModelled(side: Anime25DArmSide, { layers, canvasHeight, sides }: ArmVariantBinding, gpu: Anime25DArmGpu, atlas?: { read?: ReadLayer; from?: AtlasSource }): Steps<{ arm: Arm3DSide; make: () => Steps<void> } | null> {
    const { bases } = sides[side]
    // readySteps has loaded the code.
    const { Arm3DSide, Arm3DView } = arm3DRuntime()!
    try {
      const view = (this.view ??= new Arm3DView(gpu.gl))
      const names = new Set(bases.map((base) => base.source.name))
      // A standing figure's arm pieces (a charm cut out of the sleeve) go with its drawn arm; a bust keeps its own.
      const figure = layers.some((layer) => layer.source.role === 'arm-variant' && layer.source.side === side && layer.source.armVariant?.model?.restFore !== undefined)
      const pieces = figure ? layers.filter((layer) => names.has(cutFrom(layer.source) ?? '')) : []
      const arm = new Arm3DSide(view, bases, { width: gpu.canvasWidth, height: canvasHeight }, pieces)
      const make = yield* arm.bindSteps(withoutCarried(layers), gpu.gl, gpu.atlas, gpu.texture && gpu.program ? { texture: gpu.texture, program: gpu.program } : undefined, atlas)
      return { arm, make }
    } catch (error) {
      if (isAbort(error)) throw error
      console.warn('[figure] gesture arm drawn flat: its 3D model could not be bound', error)
      return null
    }
  }

  /** The arm readied, its textures made: shown if it has any gesture; null raises its gestures flat. */
  private* makeModelled({ arm, make }: { arm: Arm3DSide; make: () => Steps<void> }): Steps<Arm3DSide | null> {
    try {
      yield* this.view!.makingSteps(make())
      if (arm.gestures.length > 0) return arm
    } catch (error) {
      if (isAbort(error)) {
        arm.dispose()
        throw error
      }
      console.warn('[figure] gesture arm drawn flat: its 3D model could not be bound', error)
    }
    arm.dispose()
    return null
  }

  /**
   * The side's modelled arm made again from other pixels of the same layers (`atlas`), then drawn in place of the one
   * shown, which is drawn until then and keeps its pose: an editor's preview (editMarks.ts). It fails, or is stopped,
   * leaving the arm shown as it was.
   */
  * repaintSteps(side: Anime25DArmSide, layers: readonly Anime25DGpuLayer[], canvasHeight: number, gpu: Anime25DArmGpu, atlas: { read: ReadLayer; from: AtlasSource }): Steps<void> {
    const shown = this.modelled[side]
    const view = this.view
    const runtime = arm3DRuntime()
    if (!shown || !view || !runtime) return
    const next = new runtime.Arm3DSide(view, shown.bases, { width: gpu.canvasWidth, height: canvasHeight }, shown.pieces)
    // (No cloth is cut again: a cape is drawn from the atlas, not from the arm's pictures.)
    const make = yield* next.bindSteps(withoutCarried(layers), gpu.gl, gpu.atlas, undefined, atlas)
    const worn = shown.worn3D()
    const making = view.makingSteps(make())
    try {
      let step = making.next()
      while (!step.done) {
        // (Whatever is drawn between its steps is the arm shown: its layers keep their pictures until all is made.)
        const made = next.worn3D()
        for (const [layer, picture] of worn) layer.ownTexture = picture
        try {
          yield step.value
        } finally {
          for (const [layer, picture] of made) layer.ownTexture = picture
        }
        step = making.next()
      }
    } catch (error) {
      // (Stopped between steps, what they made goes with their own clearing up.)
      try {
        making.throw(error)
      } catch { /* the same error */ }
      next.undo(worn)
      throw error
    }
    shown.takeTextures(next, worn)
  }

  private dropModelled(): void {
    for (const side of ['L', 'R'] as const) {
      if (!this.modelled[side]) continue
      this.modelled[side].dispose()
      this.sides[side] = emptySide()
    }
    this.modelled = {}
  }

  /**
   * Lets the modelled arms' programs go when no arm shown draws with them. readySteps makes them as it works an arm
   * out; a swap that then fails takes nothing in, and what it made would stay until dispose().
   */
  releaseIdle(): void {
    if (this.modelled.L || this.modelled.R) return
    this.view?.dispose()
    this.view = null
  }

  /** Releases the modelled arms' GPU resources. */
  dispose(): void {
    this.dropModelled()
    this.view?.dispose()
    this.view = null
  }

  /** The pieces the arms wear, of the live layers' (carriedPieces), go with them: told again whenever those change. */
  carry(worn: CarriedPieces): void {
    for (const side of ['L', 'R'] as const) {
      this.sides[side].carried = worn[side]
      this.modelled[side]?.carry(worn[side])
    }
  }

  /** The gestures each side has. */
  gestures(): Record<Anime25DArmSide, string[]> {
    const of = (side: Anime25DArmSide) => [...this.modelled[side]?.gestures ?? [], ...this.sides[side].variants].map(({ gesture }) => gesture)
    return { L: of('L'), R: of('R') }
  }

  /** What each side shows or is raising now; null while down or going down. */
  raised(): Record<Anime25DArmSide, string | null> {
    const shown = (side: SideState) => side.phase === 'rising' || side.phase === 'held' ? side.shown?.gesture ?? null : null
    const of = (side: Anime25DArmSide) => this.modelled[side]?.raised() ?? shown(this.sides[side])
    return { L: of('L'), R: of('R') }
  }

  /** Raises on each side the gesture whose driver is strongest past RAISED_AT, or puts it down. */
  follow(driver: Readonly<Anime25DDriver>): void {
    for (const side of ['L', 'R'] as const) {
      let best: string | null = null
      let strongest = RAISED_AT
      for (const gesture of this.gestures()[side]) {
        const key = (ARM_VARIANT_DRIVERS[side] as Record<string, keyof Anime25DDriver>)[gesture]
        const value = key ? Number(driver[key]) : 0
        if (value >= strongest) {
          strongest = value
          best = gesture
        }
      }
      this.request(side, best)
    }
  }

  /** Raise `gesture` on `side`, or put that side down with null. Unknown gestures put it down. */
  request(side: Anime25DArmSide, gesture: string | null): void {
    this.modelled[side]?.request(gesture)
    const state = this.sides[side]
    state.wanted = gesture && state.variants.some((variant) => variant.gesture === gesture) ? gesture : null
  }

  /**
   * Put a side's hand where `aim` says, from wherever its arm is (a modelled arm only); null lets it follow the
   * gestures asked for again.
   */
  aim(side: Anime25DArmSide, aim: Anime25DArmAim | null): void {
    this.modelled[side]?.aimAt(aim)
  }

  /** The layers of a side's gesture arms that are raised flat. */
  flatLayers(side: Anime25DArmSide): readonly Anime25DGpuLayer[] {
    return this.sides[side].variants.map(({ layer }) => layer)
  }

  /** The aim that holds a side's arm where `gesture` holds it (as drawn, or its `held` off that); null without a model of it. */
  aimOf(side: Anime25DArmSide, gesture: string): Anime25DArmAim | null {
    return this.modelled[side]?.aimOf(gesture) ?? null
  }

  /** A point of what a side's modelled arm wears, now or as the arm hangs (Arm3DSide.wornPoint); null without one, or where the drawn arm is shown. */
  wornPoint(side: Anime25DArmSide, to: 'now' | 'hanging', x: number, y: number, bone?: number): Anime25DWornPoint | null {
    return this.modelled[side]?.wornPoint(to, x, y, bone) ?? null
  }

  /** Where a side's modelled arm has its bones now, or would with its hand at `aim` (Arm3DSide.bones); null without one. */
  bones(side: Anime25DArmSide, aim?: Anime25DArmAim): Anime25DArmBones | null {
    return this.modelled[side]?.bones(aim) ?? null
  }

  /**
   * Steps each side to `time` and writes this frame's opacity: the gesture
   * arm shown, the others hidden, the portrait's arm faded under it. Runs
   * after the face frame has written every layer's own opacity. What a
   * modelled arm does held comes round in `loop` seconds (0: none).
   */
  applyOpacity(time: number, loop = 0): void {
    for (const side of ['L', 'R'] as const) {
      const state = this.sides[side]
      const modelled = this.modelled[side]
      if (modelled) {
        // It is out of the way from before a gesture arm comes up till that is down again.
        if (state.variants.length) modelled.standAside(state.phase !== null || (state.wanted !== null && !modelled.aimAsked))
        modelled.applyOpacity(time, loop)
      }
      if (state.variants.length === 0) continue
      step(state, time, !modelled || (modelled.gone && !modelled.aimAsked) ? state.wanted : null)
      const x = progress(state, time)
      for (const variant of state.variants) {
        variant.layer.frameOpacity = variant === state.shown && state.phase ? 1 : 0
      }
      const base = state.phase === 'rising'
        ? x < 0.5 ? 1 : Math.max(0, 1 - (x - 0.5) / 0.5)
        : state.phase === 'held'
          ? 0
          : state.phase === 'lowering'
            ? Math.min(1, x / 0.5)
            : 1
      if (base < 1) {
        for (const layer of state.bases) layer.frameOpacity *= base
        for (const { layer } of state.carried) layer.frameOpacity *= base
      }
    }
  }

  /**
   * Moves the shown gesture arm's vertices by this frame's shift. Runs once
   * the layers are deformed; the layer itself only rides its host.
   */
  applyLift(time: number, sway?: Anime25DSecondaryDeformationFrame, body?: Arm3DBodyFrame): void {
    for (const side of ['L', 'R'] as const) {
      this.modelled[side]?.applyLift(sway, body)
      const state = this.sides[side]
      const variant = state.shown
      if (!variant || !state.phase) continue
      const x = progress(state, time)
      const shift = state.phase === 'rising'
        ? (1 - easeOutCubic(x)) * variant.rise
        : state.phase === 'lowering'
          ? x * x * x * variant.rise
          : 0
      if (shift === state.written) continue
      writeShift(variant, shift)
      state.written = shift
    }
  }

  /**
   * What the modelled arms are at a point (`x`, `y`) of the canvas, `scale` buffer pixels to one of its, the uppermost
   * arm first: the layer each is there (its gesture's, or hanging the portrait's arm; null where it is not), and the
   * layers that lie over it, the uppermost first. For a tool's pick: each arm is drawn again to see where it is.
   */
  modelledAt(x: number, y: number, scale: { x: number; y: number }, width: number, height: number): Anime25DArmPick[] {
    const view = this.view
    if (!view) return []
    return this.drawnArms().flatMap(({ side, now, carried, front, cloths }) => {
      // (Not while it hands over to the drawn arm, which is whole under it, nor in the moment it takes another look.)
      if (!now || now.frame.presence < 1) return []
      const arm = this.modelled[side]!
      const { alpha, upper, crossed } = view.pickAt(now.bound, now.frame, width, height, x * scale.x, y * scale.y)
      const drawn = alpha >= 0.1
      const hangs = now.frame.hanging > 0.5 ? arm.bases[0] : undefined
      const layer = drawn ? hangs ?? arm.gestures.find(({ bound }) => bound === now.bound)?.layer ?? null : null
      // As `drawModelled` lays them on it, each over the ones after it here.
      const over = [
        ...(drawn && !crossed ? cloths.map(({ host, over: above }) => [host, ...above]) : []),
        ...(drawn && upper ? [front] : []),
        carried.lower,
        ...(drawn && crossed && arm3DRuntime()!.arm3DFolded(now.frame.pose) ? [] : [carried.upper]),
      ].filter(layers => layers.length > 0)
      return [{ layer, over }]
    }).reverse()
  }

  /**
   * How the modelled arms are touched at (`x`, `y`) of the canvas. Their gestures' layers never are, still drawn as in the
   * package with only what lies under the arm shown of them; the portrait's are while the arm hangs as those draw it
   * (`opacity`, in place of these layers' own). Else, over all of these, the `arms` that are up, the uppermost first: the
   * layer each is touched as there (`on`; null where it is not), and those over it, as `modelledAt` has them.
   */
  touchedAt(x: number, y: number): { opacity: ReadonlyMap<unknown, number>; arms: { on: Anime25DRenderableLayer | null; over: (readonly Anime25DRenderableLayer[])[] }[] } {
    const opacity = new Map<unknown, number>()
    const arms = this.modelledArms().flatMap(({ arm }) => {
      const touched = arm.touchedAt(x, y)
      if (!touched) return []
      for (const { layer } of arm.gestures) opacity.set(layer, 0)
      for (const layer of touched.hanging ? [...arm.bases, ...arm.pieces] : []) opacity.set(layer, 1)
      const { upper, lower } = arm.carried
      return touched.hanging ? [] : [{ on: touched.on, over: [touched.upper ? arm.front : [], lower, touched.crossed ? [] : upper].filter((layers) => layers.length > 0) }]
    }).reverse()
    return { opacity, arms }
  }

  /** The gesture layers of the modelled arms: what of them is drawn as a picture is only there to lie under the arm. */
  modelledLayers(): Set<Anime25DRenderableLayer> {
    return new Set(this.modelledArms().flatMap(({ arm }) => arm.gestures.map(({ layer }) => layer)))
  }

  /** The sides whose arm is a modelled one. */
  modelledArms(): { side: Anime25DArmSide; arm: Arm3DSide; canvas: { width: number; height: number } }[] {
    return (['L', 'R'] as const).flatMap((side) => {
      const arm = this.modelled[side]
      return arm ? [{ side, arm, canvas: arm.canvas }] : []
    })
  }

  /** This frame's modelled arms, to draw. */
  drawnArms(): DrawnArms[] {
    const drawn = (arm: { bound: Arm3DBound; frame: Arm3DFrame } | null): DrawnArm | null => arm && { ...arm, twist: arm.bound.elbowTwist }
    return this.modelledArms().map(({ side, arm }) => {
      const leaving = drawn(arm.leavingFrame())
      const now = drawn(arm.frame())
      const cloths = now ? arm.cloths.filter((cloth) => cloth.awake).map((cloth) => ({ cloth, fold: cloth.fold(), host: cloth.host, over: cloth.over })) : []
      return { side, leaving, now, carried: arm.carried, front: arm.front, cloths }
    })
  }

  /**
   * The modelled arms over the drawn frame (the figure's buffer bound, `width` × `height`), then
   * `redraw` of what the portrait draws in front of each upper arm, within the stencil marked for it
   * (`cut`: only where it is that opaque). With `surface`, each arm is laid on the figure's surface for the light
   * too, flat, and what the portrait draws in front of it there by `surface.redraw`.
   */
  drawModelled(arms: readonly DrawnArms[], width: number, height: number, redraw: (layers: readonly Anime25DRenderableLayer[], cut?: number) => void, surface?: Arm3DSurface & { redraw: (layers: readonly Anime25DRenderableLayer[]) => void } | null): void {
    const view = this.view
    if (!view) return
    // `layers` within what `mark` marks: on the figure, and on its surface.
    const within = (mark: () => void, layers: readonly Anime25DRenderableLayer[]) => {
      mark()
      redraw(layers)
      view.endUpperArm()
      if (!surface) return
      view.drawOnto(surface.framebuffer)
      mark()
      surface.redraw(layers)
      view.endUpperArm()
      view.drawOnto(null)
    }
    const onto = (layers: readonly Anime25DRenderableLayer[]) => {
      redraw(layers)
      if (!surface) return
      view.drawOnto(surface.framebuffer)
      surface.redraw(layers)
      view.drawOnto(null)
    }
    for (const { leaving, now, carried, front: over, cloths } of arms) {
      if (leaving) view.draw(leaving.bound, leaving.frame, width, height, surface)
      if (!now) continue
      view.draw(now.bound, now.frame, width, height, surface)
      // What it wears, laid on it: on the upper arm, but for where the forearm is folded up in front of that.
      if (carried.upper.length && arm3DRuntime()!.arm3DFolded(now.frame.pose)) within(() => view.markUpperArm(now.bound, now.frame, () => redraw(carried.upper, CLOTH_DRAWN)), carried.upper)
      else if (carried.upper.length) onto(carried.upper)
      if (carried.lower.length) onto(carried.lower)
      if (over.length) within(() => view.markUpperArm(now.bound, now.frame), over)
      // The arm's cloth over it: what of it lies under the forearm, but for the forearm and hand come in front, then
      // what lies over them; and over the cloth, where it is, what the portrait draws over its layer. (The cloth has
      // no surface of its own: the arm's, where it lies over the arm.)
      for (const { cloth, fold, host, over: above } of cloths) {
        const { under, front } = cloth.drawn(fold, host)
        if (under.indexCount) {
          view.markUpperArm(now.bound, now.frame, () => redraw([under], CLOTH_DRAWN))
          redraw([under])
          view.endUpperArm()
        }
        if (front) redraw([front])
        if (above.length) within(() => view.markUpperArm(now.bound, now.frame, () => redraw([under], CLOTH_DRAWN), front ? () => redraw([front], CLOTH_DRAWN) : undefined), above)
      }
    }
  }
}

/** The layers but for what the arms wear: drawn over the arm wherever it is, those are not baked into its pictures too. */
function withoutCarried(layers: readonly Anime25DGpuLayer[]): readonly Anime25DGpuLayer[] {
  const { L, R } = carriedPieces(layers)
  if (L.length + R.length === 0) return layers
  const worn = new Set([...L, ...R].map(({ layer }) => layer))
  return layers.filter(layer => !worn.has(layer))
}

function emptySide(): SideState {
  return { bases: [], carried: [], variants: [], shown: null, phase: null, since: 0, wanted: null, written: 0 }
}

/** `wanted`: what of `state.wanted` may be up now. */
function step(state: SideState, time: number, wanted: string | null): void {
  const x = progress(state, time)
  if (state.phase === 'rising' && x >= 1) state.phase = 'held'
  if (state.phase === 'lowering' && x >= 1) {
    // Back to rest, hidden, for the next time it comes up.
    if (state.shown && state.written !== 0) writeShift(state.shown, 0)
    state.phase = null
    state.shown = null
    state.written = 0
  }
  if ((state.phase === 'rising' || state.phase === 'held') && state.shown?.gesture !== wanted) {
    // Down from wherever it is now, so the arm never jumps.
    const at = state.phase === 'rising' ? 1 - easeOutCubic(x) : 0
    state.phase = 'lowering'
    state.since = time - Math.cbrt(at) * ARM_VARIANT_RISE_SECONDS
  }
  if (state.phase === null && wanted) {
    state.shown = state.variants.find((variant) => variant.gesture === wanted) ?? null
    if (state.shown) {
      state.phase = 'rising'
      state.since = time
    }
  }
}

function progress(state: SideState, time: number): number {
  return Math.max(0, Math.min(1, (time - state.since) / ARM_VARIANT_RISE_SECONDS))
}

function writeShift(variant: BoundVariant, shift: number): void {
  const { rest, deformed } = variant.layer
  const weights = variant.weights
  for (let i = 0; i < rest.length; i += 2) {
    deformed[i] = rest[i]
    deformed[i + 1] = Math.fround(rest[i + 1] + shift * (weights ? weights[i >> 1] : 1))
  }
  variant.layer.geometryDirty = true
}

function easeOutCubic(x: number): number {
  return 1 - (1 - x) ** 3
}

function minY(rest: Float32Array): number {
  let y = Number.POSITIVE_INFINITY
  for (let i = 1; i < rest.length; i += 2) y = Math.min(y, rest[i])
  return Number.isFinite(y) ? y : 0
}

/**
 * The share of the shift each vertex takes for a `shoulder` lift: none at
 * the shoulder, all of it SHOULDER_REACH of the arm's length away. The
 * shoulder is the top of the portrait's arm; without one, the top of this one.
 */
function liftWeights(
  lift: Anime25DArmLift,
  rest: Float32Array,
  bases: readonly Anime25DGpuLayer[],
): Float32Array | null {
  if (lift !== 'shoulder') return null
  const arm = bases.map((layer) => layer.rest).find((points) => points.length >= 6 && extent(points) > 8) ?? rest
  let top = Number.POSITIVE_INFINITY
  let bottom = Number.NEGATIVE_INFINITY
  for (let i = 1; i < arm.length; i += 2) {
    top = Math.min(top, arm[i])
    bottom = Math.max(bottom, arm[i])
  }
  let sumX = 0
  let count = 0
  for (let i = 0; i < arm.length; i += 2) {
    if (arm[i + 1] < top + SHOULDER_ROWS) {
      sumX += arm[i]
      count += 1
    }
  }
  const shoulderX = count > 0 ? sumX / count : 0
  const reach = Math.max(1, SHOULDER_REACH * (bottom - top))
  const weights = new Float32Array(rest.length / 2)
  for (let i = 0; i < weights.length; i += 1) {
    const x = Math.min(1, Math.hypot(rest[i * 2] - shoulderX, rest[i * 2 + 1] - top) / reach)
    weights[i] = x * x * (3 - 2 * x)
  }
  return weights
}

function extent(points: Float32Array): number {
  let top = Number.POSITIVE_INFINITY
  let bottom = Number.NEGATIVE_INFINITY
  for (let i = 1; i < points.length; i += 2) {
    top = Math.min(top, points[i])
    bottom = Math.max(bottom, points[i])
  }
  return bottom - top
}
