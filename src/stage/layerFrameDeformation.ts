import type { Anime25DGpuLayer } from '../bind/layerGpuBinding'
import type { JellyElement } from '../body/jellyVolume'
import type { PiecePhysics } from '../clothes/piecePhysics'
import type { Anime25DExpressionDeformationFrame } from '../face/expressionDeformation'
import type { Anime25DIrisRebound } from '../face/irisRebound'
import type { Anime25DMouthDeformationFrame } from '../face/mouthDeformation'
import type { OwnFaceBinding } from '../face/ownFace'
import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DPlaybackAnchors } from '../package/types'
import type { Anime25DFrameWork } from '../player/performanceTelemetry'
import type { Anime25DSecondaryDeformationFrame } from './secondaryDeformation'
import { figureAffineAt, multiplyAffine } from '../body/figureSkeleton'
import { jellyDisplacement } from '../body/jellyVolume'
import { BODY_HEAD_FOLLOW } from '../clothes/collarRuntime'
import { bendHanging } from '../clothes/earwearPhysics'
import { carryWithCoiffure, deformNeckwearBridge, leanAnime25DAttachment, writeAnime25DAttachmentTransform } from '../clothes/layerAttachment'
import { cryTearHorizontalOffset, cryTearVerticalOffset } from '../face/cryMotion'
import { deformAnime25DExpressionPoint } from '../face/expressionDeformation'
import { keyedGazeShift } from '../face/keyedGaze'
import { deformAnime25DEyeFeaturePoint } from '../face/layerDeformation'
import {
  deformAnime25DFaceJawPoint,
  deformAnime25DMouthPoint,
} from '../face/mouthDeformation'
import { shouldDeformLayer } from '../face/mouthRuntime'
import { ownEyeShutting } from '../face/ownEye'
import { deformOwnFacePoint, ownFaceMoves } from '../face/ownFace'
import { carryHairBetween, constrainHairSurface } from '../hair/hairSurface'
import { bendHairTails } from '../hair/hairTails'
import { ownMouthStretch } from '../head/ownTurn'
import { writePoseCorrectionWeights } from '../head/poseCorrections'
import { bodyLeanShare } from '../head/poseScale'
import { deformAttachmentTurn, hostKeyRoll, turnKeyformMultiply, turnKeyformOffset } from '../head/turnKeyforms'
import { DEFAULT_REAR_HAIR_SWAY } from '../motion/driver'
import { onGpu } from '../pose/poseFrame'
import { applyCropBoundary } from '../skin/cropBoundary'
import { applySurfaceContact } from '../skin/surfaceContact'
import { markAnime25DLayerGeometryUpdated, shouldUpdateAnime25DLayerGeometry } from './deformationDependencies'
import { writeAnime25DLayerGlobalTransform } from './layerTransform'
import {
  deformAnime25DHairPoint,
  deformAnime25DSecondaryPoint,
} from './secondaryDeformation'

/** A soft volume a layer's vertices sway and squash with. */
export interface LayerJelly {
  element: JellyElement
  volume: { readonly stretch: number; readonly sway: number }
}

/** One frame's shared pose, read by every layer's deformation. */
export interface LayerDeformationContext {
  anchors: Anime25DPlaybackAnchors
  current: Anime25DDriver
  time: number
  /** The loop the air comes round in, seconds; 0 or absent for none. */
  loop?: number
  deformationFrame: Anime25DMouthDeformationFrame & Anime25DExpressionDeformationFrame
  secondaryDeformationFrame: Anime25DSecondaryDeformationFrame
  irisRebound: Anime25DIrisRebound
  /** The figure's own eyes and mouth as they are this frame; null for a package without. */
  ownFace?: OwnFaceBinding | null
  /** The head's soft volume, while physics runs. */
  headJellyElement: JellyElement | null
  headStretch: number
  /** Scratch space, reused so the per-vertex loop never allocates. */
  deformationPoint: { x: number; y: number }
  jellyShift: { x: number; y: number }
}

/**
 * A rigid part's whole-layer carry: head tilt, breath and turn, applied by
 * the shader instead of per vertex.
 */
export function writeRigidLayerTransform(
  layer: Anime25DGpuLayer,
  context: LayerDeformationContext,
): void {
  const A = context.anchors
  const e = context.current
  const secondaryDeformationFrame = context.secondaryDeformationFrame
  const { headJellyElement, headStretch } = context
  const source = layer.source
  const isHead = source.group === 'head'
  // A rigid body part takes the head tilt its centre would under the bend.
  const carriedRoll = isHead ? 1 : bodyLeanShare(source.y + source.h / 2,
    A.bodyPivot.y, secondaryDeformationFrame.bodyBendHeight ?? 0)
  const roll = (secondaryDeformationFrame.headRollAngle ?? 0) * carriedRoll
  writeAnime25DLayerGlobalTransform(
    {
      headFollow: isHead
        ? 1
        : source.group === 'body'
          ? BODY_HEAD_FOLLOW
          : 0,
      headRotationCosine: carriedRoll === 1 ? secondaryDeformationFrame.headRotationCosine : Math.cos(roll),
      headRotationSine: carriedRoll === 1 ? secondaryDeformationFrame.headRotationSine : Math.sin(roll),
      neckPivotX: A.neckPivot.x,
      neckPivotY: A.neckPivot.y,
      faceScale: A.faceScale,
      headYaw: e.headYaw,
      headPitch: e.headPitch,
      depthOffset: source.depth - 1,
      faceCenterY: A.face.cy,
      specialOffsetY: isHead ? secondaryDeformationFrame.specialHeadOffset : 0,
      breathOffset: isHead
        ? secondaryDeformationFrame.headBreathOffset
        : secondaryDeformationFrame.bodyBreathOffset,
    },
    layer.layerTransform,
  )
  if (isHead) layer.layerTransform[6] += secondaryDeformationFrame.torsoNeckOffsetX
  if (isHead && headJellyElement && headStretch !== 0) {
    // A small rigid feature rides the squashed head at its own centre.
    const m = layer.layerTransform
    const shift = jellyDisplacement(source.x + source.w / 2, source.y + source.h / 2,
      headJellyElement, headStretch, 0, context.jellyShift)
    m[6] += m[0] * shift.x + m[3] * shift.y
    m[7] += m[1] * shift.x + m[4] * shift.y
  }
  const figure = secondaryDeformationFrame.figure
  const skin = layer.secondaryDeformation.figureSkin
  if (figure && skin) {
    // Then the bones carry it, as drawn at its middle.
    figureAffineAt(source.y + source.h / 2, skin, figure.rest, figure.pose, figureCarry)
    multiplyAffine(layer.layerTransform, figureCarry, layer.layerTransform)
    // And lean it toward the viewer or away, as drawn at its middle too.
    const pitch = layer.secondaryDeformation.figurePitch
    if (figure.pitch?.active && pitch) figure.pitch.carryAffine(layer.layerTransform, pitch, source.x + source.w / 2, source.y + source.h / 2)
  }
}

const figureCarry = new Float32Array(9)
const hostCarry = new Float32Array(9)
const stretch = { x: 0, y: 0 }

/**
 * Run every vertex of one layer through the deformation chain: face features,
 * expression, mouth, jaw, soft volumes, then body, shell and hair.
 * Returns whether any vertex moved at GPU precision.
 */
export function deformLayerVertices(
  layer: Anime25DGpuLayer,
  context: LayerDeformationContext,
  jellyPart: LayerJelly | undefined,
): boolean {
  const e = context.current
  const t = context.time
  const fs = context.anchors.faceScale
  const { deformationFrame, deformationPoint, secondaryDeformationFrame } = context
  const { headJellyElement, headStretch } = context
  const rest = layer.rest
  const deformed = layer.surfaceContact?.unconstrained ?? layer.hairSurface?.candidate ?? layer.deformed
  const vertexCount = rest.length / 2
  const source = layer.source
  const bn = layer.baseRole
  const isHead = source.group === 'head'
  const eyeFeatureInput = layer.eyeFeatureInput
  const cryLayer = source.fade === 'eyeCry'
  const tearVertical = cryLayer
    ? cryTearVerticalOffset(t, source.side, e.eyeCry, fs)
    : 0
  const tearHorizontal = cryLayer
    ? cryTearHorizontalOffset(t, source.side, e.eyeCry, fs)
    : 0
  const mouthDeformation = layer.mouthDeformation
  if (layer.secondaryDeformation.poseCorrections) {
    writePoseCorrectionWeights(layer.secondaryDeformation.poseCorrections, e)
  }
  const keyedGaze = eyeFeatureInput?.keyedGaze
  if (keyedGaze) {
    const turn = secondaryDeformationFrame.headTurn
    keyedGazeShift(keyedGaze, turn?.amount ?? 0, turn?.nodAmount ?? 0, e.gazeX, e.gazeY, fs)
  }
  const ownFace = layer.ownFacePart && context.ownFace
  const ownEye = ownFace && 'eye' in layer.ownFacePart! ? ownFace.eyes[layer.ownFacePart!.eye] : null
  const headTurn = secondaryDeformationFrame.headTurn
  const shutting = layer.ownShutting && ownEye && headTurn ? ownEyeShutting(ownEye.now.open) : 0
  const stretching = layer.ownMouthStretch && headTurn ? stretch : null
  if (stretching) ownMouthStretch(layer.ownMouthStretch!, headTurn!.amount, headTurn!.nodAmount, stretching)
  const ownMoves = ownFace && ownFaceMoves(ownFace, layer.ownFacePart!)
  const between = layer.hairSurface?.between?.is
  let geometryChanged = false
  for (let vertex = 0; vertex < vertexCount; vertex += 1) {
    const index = vertex * 2
    const previousX = deformed[index]
    const previousY = deformed[index + 1]
    let x = rest[index]
    let y = rest[index + 1]
    if (ownMoves) {
      deformationPoint.x = x
      deformationPoint.y = y
      deformOwnFacePoint(ownFace, layer.ownFacePart!, deformationPoint)
      x = deformationPoint.x
      y = deformationPoint.y
      if (shutting > 0) {
        turnKeyformOffset(layer.ownShutting!, vertex, headTurn!.amount, deformationPoint, headTurn!.nodAmount)
        x += deformationPoint.x * shutting
        y += deformationPoint.y * shutting
      }
      if (stretching) {
        x += (x - rest[index]) * stretching.x
        y += (y - rest[index + 1]) * stretching.y
      }
    } else if (eyeFeatureInput && !ownFace) {
      deformationPoint.x = x
      deformationPoint.y = y
      deformAnime25DEyeFeaturePoint(
        deformationPoint,
        eyeFeatureInput,
        context.irisRebound,
      )
      x = deformationPoint.x
      y = deformationPoint.y
    }
    if (layer.expressionDeformation) {
      deformationPoint.x = x
      deformationPoint.y = y
      deformAnime25DExpressionPoint(
        deformationPoint,
        rest[index + 1],
        layer.expressionDeformation,
        tearHorizontal,
        tearVertical,
        deformationFrame,
      )
      x = deformationPoint.x
      y = deformationPoint.y
    }
    if (mouthDeformation && !ownFace) {
      deformationPoint.x = x
      deformationPoint.y = y
      deformAnime25DMouthPoint(
        deformationPoint,
        rest[index],
        rest[index + 1],
        source,
        deformationFrame,
        mouthDeformation,
      )
      x = deformationPoint.x
      y = deformationPoint.y
    }
    if (bn === 'face') {
      deformationPoint.x = x
      deformationPoint.y = y
      deformAnime25DFaceJawPoint(
        deformationPoint,
        rest[index + 1],
        deformationFrame,
      )
      x = deformationPoint.x
      y = deformationPoint.y
    }
    // (A layer the shader carries whole gives with the head in its layer transform, every frame, as its middle does.)
    if (isHead && !layer.shaderGlobalTransform && headJellyElement && headStretch !== 0) {
      const shift = jellyDisplacement(rest[index], rest[index + 1], headJellyElement, headStretch, 0, context.jellyShift)
      x += shift.x
      y += shift.y
    }
    if (jellyPart) {
      const shift = jellyDisplacement(rest[index], rest[index + 1], jellyPart.element,
        jellyPart.volume.stretch, jellyPart.volume.sway, context.jellyShift)
      x += shift.x
      y += shift.y
    }
    deformationPoint.x = x
    deformationPoint.y = y
    deformAnime25DSecondaryPoint(
      deformationPoint,
      rest[index],
      rest[index + 1],
      vertex,
      layer.secondaryDeformation,
      secondaryDeformationFrame,
    )
    if (layer.hairSurface) {
      layer.hairSurface.base[index] = deformationPoint.x
      layer.hairSurface.base[index + 1] = deformationPoint.y
    }
    // (Between the cells the hair swings by, `carryHairBetween` moves it once they have.)
    if (!between?.[vertex]) {
      deformAnime25DHairPoint(
        deformationPoint,
        vertex,
        layer.secondaryDeformation,
        secondaryDeformationFrame,
        rest[index],
        rest[index + 1],
      )
    }
    // Compare in the GPU buffer's precision. Comparing a double to last
    // frame's float marks an identical pose dirty forever.
    x = Math.fround(deformationPoint.x)
    y = Math.fround(deformationPoint.y)
    if (x !== previousX || y !== previousY) {
      geometryChanged = true
      deformed[index] = x
      deformed[index + 1] = y
    }
  }
  if (layer.hairSurface) {
    if (layer.hairTails && e.physics) bendHairTails(layer.hairTails, rest, layer.hairSurface.base, deformed, e.rearHairSway / DEFAULT_REAR_HAIR_SWAY)
    constrainHairSurface(layer.hairSurface)
    carryHairBetween(layer.hairSurface)
    geometryChanged = false
    for (let i = 0; i < deformed.length; i++) {
      if (layer.deformed[i] !== deformed[i]) {
        layer.deformed[i] = deformed[i]
        geometryChanged = true
      }
    }
  }
  return geometryChanged
}

/**
 * What can only be settled once every host layer has moved: surface
 * contact, crop boundaries, and attachments riding their hosts.
 * Returns the upload bytes the contact pass found unchanged.
 */
export function settleDependentLayers(
  layers: readonly Anime25DGpuLayer[],
  secondaryDeformationFrame: Anime25DSecondaryDeformationFrame,
  time: number,
  current: Anime25DDriver,
  /** The loop the air comes round in, seconds; 0 for none. */
  loop = 0,
): number {
  let savedUploadBytes = 0
  for (const layer of layers) {
    if (
      !layer.surfaceContact ||
      !worked(layer)
    ) {
      continue
    }
    layer.geometryDirty = applySurfaceContact(
      layer.surfaceContact,
      layer.surfaceContact.unconstrained,
      layer.deformed,
    )
    if (!layer.geometryDirty) savedUploadBytes += layer.deformed.byteLength
  }
  for (const layer of layers) {
    if (layer.cropBoundary && worked(layer)) {
      layer.geometryDirty = applyCropBoundary(layer.cropBoundary, layer.deformed) || layer.geometryDirty
    }
  }
  // Hosts may be later in draw order. Resolve attachments only after all host
  // vertices include this frame's shell, breathing and hair physics.
  laid.clear()
  for (const layer of layers) layAttached(layer, secondaryDeformationFrame, time, current, loop)
  laid.clear()
  return savedUploadBytes
}

/** What settleDependentLayers has laid this frame so far. */
const laid = new Set<Anime25DGpuLayer>()

/**
 * An attachment laid on its host, then swung by the chains it is given. A host held on another layer itself, or swinging
 * so, is laid first, wherever it is drawn: a pin drawn behind a ribbon goes with it as it swings now, not as it did last
 * frame.
 */
function layAttached(
  layer: Anime25DGpuLayer,
  secondaryDeformationFrame: Anime25DSecondaryDeformationFrame,
  time: number,
  current: Anime25DDriver,
  loop: number,
): void {
  if (!(layer.neckwearBridge || layer.attachment || layer.piecePhysics) || laid.has(layer)) return
  laid.add(layer)
  for (const host of layer.attachmentHosts ?? []) layAttached(host, secondaryDeformationFrame, time, current, loop)
  if (
    layer.neckwearBridge &&
    shouldDeformLayer(layer.source, layer.frameOpacity)
  ) {
    layer.geometryDirty = deformNeckwearBridge(
      layer.neckwearBridge,
      secondaryDeformationFrame,
      layer.rest,
      layer.deformed,
      layer.attachmentTurn,
    )
    layer.layerTransform.fill(0)
    layer.layerTransform[0] =
      layer.layerTransform[4] =
      layer.layerTransform[8] =
        1
  } else if (layer.attachment) {
    writeAnime25DAttachmentTransform(
      layer.attachment,
      secondaryDeformationFrame,
      layer.layerTransform,
    )
    // An ornament on the head's side turns with it; a keyed head's takes its keys.
    if (!secondaryDeformationFrame.keyedHead) carryWithCoiffure(layer.attachment, secondaryDeformationFrame.headTurn, layer.layerTransform)
    // A pinned ornament takes its keys first; its chains then swing from that.
    if (layer.pinnedTurn) deformAttachmentTurn(layer.pinnedTurn.turn, secondaryDeformationFrame.headTurn?.amount ?? 0, secondaryDeformationFrame.headTurn?.nodAmount ?? 0, layer.rest, layer.pinnedTurn.keyed)
    if (layer.hangBend) hostCarry.set(layer.layerTransform)
    layer.earwearPhysics?.apply(layer.attachment, layer.layerTransform, time, current.headYaw, current.headPitch, current.physics,
      layer.attachmentTurn ? hostKeyRoll(layer.attachmentTurn, secondaryDeformationFrame.headTurn?.amount ?? 0, secondaryDeformationFrame.headTurn?.nodAmount ?? 0) : null,
      secondaryDeformationFrame.figure?.pitch?.headAhead)
    if (layer.hangBend && layer.deformed) {
      // A cut piece stays on its host at its cut and bends by its swing below.
      layer.geometryDirty = bendHanging(layer.hangBend, hostCarry, layer.layerTransform, layer.pinnedTurn?.keyed ?? layer.rest, layer.deformed, onGpu(layer)) || layer.geometryDirty
      layer.layerTransform.set(hostCarry)
    }
    if (layer.attachmentTurn && deformAttachmentTurn(layer.attachmentTurn, secondaryDeformationFrame.headTurn?.amount ?? 0, secondaryDeformationFrame.headTurn?.nodAmount ?? 0, layer.rest, layer.deformed))
      layer.geometryDirty = true
    if (layer.earSide) layer.behindFace = earBehindFace(layer.earSide, secondaryDeformationFrame.headTurn?.sine ?? 0, layer.behindFace)
    leanAnime25DAttachment(layer.attachment, secondaryDeformationFrame, layer.layerTransform)
  }
  if (layer.piecePhysics && swingsWhole(layer) && drawnFor(layer)) swingOver(layer, layer.piecePhysics, time, current, loop)
}

/**
 * Whether a layer given chains swings over its carry, not over its own deformed vertices: what is worn, but for one that
 * stands with its limb (standOnLimb), and a garment's piece carried whole, which by the player's own chains never swings.
 */
function swingsWhole(layer: Pick<Anime25DGpuLayer, 'attachment' | 'neckwearBridge' | 'localDynamic' | 'piecePhysics'>): boolean {
  return Boolean(layer.piecePhysics?.given) && (Boolean(layer.attachment || layer.neckwearBridge) || !layer.localDynamic)
}

/** Whether a layer swinging whole is worked out this frame: shown, or followed, or what is worn on it is. (A bridge is laid only while it is shown.) */
function drawnFor(layer: Anime25DGpuLayer): boolean {
  if (layer.neckwearBridge) return shouldDeformLayer(layer.source, layer.frameOpacity)
  return worked(layer) || Boolean(layer.attachmentDependents?.some(worked))
}

/** A layer carried whole swung by the chains it is given, over where its host has carried it and its keys have turned it. */
function swingOver(layer: Anime25DGpuLayer, swing: PiecePhysics, time: number, current: Anime25DDriver, loop: number): void {
  if (!layer.neckwearBridge && !layer.attachmentTurn) layer.deformed.set(layer.rest)
  swing.apply(time, current.physics, current.hairWind, layer.rest, layer.deformed, layer.layerTransform, loop)
  layer.geometryDirty = layer.vertexBuffer !== null
  // Its keys are laid anew under its next swing, as far as she has turned or not.
  if (layer.attachmentTurn) layer.attachmentTurn.amount = Number.NaN
}

/**
 * Every rigid layer's carry this frame, hidden or not; every visible layer's
 * vertices when they can have moved, and those of a layer a modelled arm follows
 * and of what such a layer is held on (its crop, contact or attachment host). Counts the work when the frame is sampled.
 */
export function deformLayers(
  layers: readonly Anime25DGpuLayer[],
  context: LayerDeformationContext,
  /** What changed since last frame (`captureAnime25DDeformationChanges`). */
  deformationChanges: number,
  jellyFor: (layer: Anime25DGpuLayer) => LayerJelly | undefined,
  work: Anime25DFrameWork | undefined,
): void {
  for (const layer of layers) {
    const visible =
      worked(layer) ||
      Boolean(
        layer.attachmentDependents?.some((child) => worked(child)),
      )
    // A swinging piece (piecePhysics.ts) moves every frame, whatever else changed.
    const updateLocalGeometry = layer.deformationPlan.cacheable && !layer.piecePhysics
      ? shouldUpdateAnime25DLayerGeometry(
          layer.deformationPlan,
          deformationChanges,
          visible,
        )
      : true
    // A rigid layer's carry, hidden or not: what follows it (a modelled arm's cut at the picture's edge, the gesture's
    // drawing laid under the arm) reads where it is drawn this frame, as the Rust port places every layer. (A hidden
    // layer's own vertices stay as last drawn, unless a modelled arm follows them or others are cut to it: `worked`.)
    if (!layer.attachment && layer.shaderGlobalTransform) {
      writeRigidLayerTransform(layer, context)
    }
    if (!visible) continue
    // The keyed multiply colour, whether or not the vertices move this frame.
    const keyform = layer.secondaryDeformation.turnKeyform
    const turn = context.secondaryDeformationFrame.headTurn
    if (keyform?.multiply && turn) {
      layer.frameMultiply ??= new Float32Array([1, 1, 1])
      turnKeyformMultiply(keyform, turn.amount, turn.nodAmount, layer.frameMultiply)
    }
    const deformed = layer.surfaceContact?.unconstrained ?? layer.hairSurface?.candidate ?? layer.deformed
    const vertexCount = layer.rest.length / 2
    // Do not deform/mark it dirty and later upload into a null binding.
    if (!layer.vertexBuffer) {
      layer.geometryDirty = false
      continue
    }
    if (!layer.localDynamic) {
      if (work) {
        work.shaderOnlyLayers += 1
        work.skippedVertices += vertexCount
        work.savedUploadBytes += deformed.byteLength
      }
      continue
    }
    if (!updateLocalGeometry) {
      if (work) {
        work.skippedVertices += vertexCount
        work.savedUploadBytes += deformed.byteLength
      }
      continue
    }
    if (work) {
      work.deformedLayers += 1
      work.deformedVertices += vertexCount
    }
    const based = deformLayerVertices(
      layer,
      context,
      jellyFor(layer),
    )
    const swung = !swingsWhole(layer) && Boolean(layer.piecePhysics?.apply(context.time, context.current.physics, context.current.hairWind, layer.rest, layer.deformed, layer.layerTransform, context.loop))
    const geometryChanged = based || swung
    if (layer.deformationPlan.cacheable) {
      markAnime25DLayerGeometryUpdated(layer.deformationPlan)
    }
    // Contact layers compare only their final output, never the intermediate
    // free arm, against the surface retained by attachments and the GPU.
    if (layer.surfaceContact) continue
    if (!geometryChanged) {
      layer.geometryDirty = false
      if (work) work.savedUploadBytes += deformed.byteLength
      continue
    }
    layer.geometryDirty = true
  }
}

/**
 * Whether a layer's vertices are worked out this frame: shown, or others cut to its drawing whatever its own opacity
 * (clipMasks.ts), or followed by a modelled arm. A bust's drawn arm is hidden while a gesture's arm is up, and the
 * picture's foot and cut sides the modelled arm is cut at are partly its vertices: left as last drawn, the cut would
 * stay where the figure was then, not where she is now.
 */
function worked(layer: Pick<Anime25DGpuLayer, 'source' | 'frameOpacity' | 'followedByArms' | 'cutsOthers'>): boolean {
  return shouldDeformLayer(layer.source, layer.frameOpacity) || Boolean(layer.cutsOthers) || (layer.followedByArms ?? 0) > 0
}

/**
 * Whether (1 or 0) the face hides what it covers of an earring: from the head's turning its side away by BEHIND_FROM
 * until it is back within BEHIND_TO, so a head held still by either does not go back and forth. Beside the face at
 * rest (earSide), it is nowhere on it yet as that begins, and is hidden as far as the cheek comes over it, no sooner.
 */
const BEHIND_FROM = Math.sin((2 * Math.PI) / 180)
const BEHIND_TO = Math.sin((0.5 * Math.PI) / 180)

export function earBehindFace(side: number, turnSine: number, before = 0): number {
  return side * turnSine >= (before > 0 ? BEHIND_TO : BEHIND_FROM) ? 1 : 0
}
