import type { bindArmRig, bindArmRigMesh } from '../arms/armRig'
import type { ChestWeightField } from '../body/chestPhysics'
import type { FrontCollarContactModel } from '../clothes/collarContact'
import type { CollarClipMesh } from '../clothes/collarRuntime'
import type { PiecePhysics } from '../clothes/piecePhysics'
import type { OwnFacePart } from '../face/ownFace'
import type { headTurnFeatures } from '../head/headTurn'
import type { Anime25DLayerBinding } from '../mesh/layerBinding'
import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DPlayback, Anime25DPlaybackLayer, Anime25DShellProfile } from '../package/types'
import type { AtlasPixelPatch, CroppedLayerPixels } from '../render/webglRuntime'
import type { Anime25DGpuLayer } from './layerGpuBinding'
import { bindBodyTurnKeyform, playbackBodyKeys, standingLegOf } from '../body/bodyTurnKeyforms'
import { sampleChestWeight } from '../body/chestPhysics'
import { bindLimbColumn } from '../body/figureColumns'
import { bindFigureLayer } from '../body/figureSkeleton'
import { bindStanding } from '../body/standing'
import { anime25DTorsoShellModeForLayer } from '../body/torsoDeformation'
import { removeDuplicatedNeckComponents } from '../clothes/accessoryComponents'
import { frontCollarNeckWeights } from '../clothes/collarRuntime'
import { bindEarwearPhysics, bindHangBend, bindHangingPhysics, earSideOf, liesOnFace, longEar } from '../clothes/earwearPhysics'
import { bindAnime25DLayerAttachment, bindNeckwearBridge } from '../clothes/layerAttachment'
import { layerMount } from '../clothes/layerMount'
import { piecePhysicsFor } from '../clothes/piecePhysics'
import { shareSurfacePatch, surfacePixels, wornSurface } from '../clothes/wornSurface'
import { packageLayerOf } from '../edit/editPreview'
import { resolveAnime25DExpressionDeformation } from '../face/expressionDeformation'
import { bindKeyedGaze } from '../face/keyedGaze'
import { bindAnime25DEyeFeature, isAnime25DIrisHighlight } from '../face/layerDeformation'
import { resolveAnime25DMouthDeformation } from '../face/mouthDeformation'
import { bindHairHang } from '../hair/hairHang'
import { bindHairRootMotion } from '../hair/hairRootMotion'
import { bindHairSurface, hairSwingCells } from '../hair/hairSurface'
import { bindHairTails } from '../hair/hairTails'
import { bindOwnIris, bindOwnMouthStretch, bindOwnPart, bindOwnShutting } from '../head/ownTurn'
import { bindPoseCorrections } from '../head/poseCorrections'
import {
  anime25DShellModeForLayer,
  sampleAnime25DHairlinePinWeights,
} from '../head/shellDeformation'
import { bindAttachmentTurn, bindTurnKeyform } from '../head/turnKeyforms'
import { isAnime25DRigidAttachment } from '../package/anime25dLayerSemantics'
import { drawingOf, isIris } from '../package/drawing'
import {
  createIndexedDeformableMesh,
} from '../render/webglRuntime'
import { bindCropBoundary } from '../skin/cropBoundary'
import { deriveCrownOcclusionBand, unionDrawing } from '../skin/crownOcclusion'
import { resolveAnime25DNeckSurface } from '../skin/neckSurface'
import { canLiftNeckwearOverSkin } from '../skin/neckwearOcclusion'
import { shoulderContactWeights } from '../skin/shoulderContact'
import { fuseShoulderSurface } from '../skin/shoulderSurface'
import { bindSurfaceContact } from '../skin/surfaceContact'
import { buildContactSurfaceMesh } from '../skin/surfaceMesh'
import {
  createAnime25DLayerDeformationPlan,
  resolveAnime25DDeformationDependencies,
} from '../stage/deformationDependencies'
import { writeIdentityLayerTransform } from '../stage/layerTransform'
import { createAnime25DSecondaryDeformationBinding } from '../stage/secondaryDeformation'
import { resolveAnime25DLayerDeformationPolicy } from './layerDeformationPolicy'

type PlaybackLayer = Anime25DPlayback['layers'][number]
type ReadPixels = (source: PlaybackLayer) => CroppedLayerPixels | null

/** What building one layer's GPU binding reads, shared by every layer. */
export interface GpuLayerBuildContext {
  gl: WebGL2RenderingContext
  program: WebGLProgram
  playback: Readonly<Anime25DPlayback>
  /** The part of the figure's own face each layer draws, by name; absent for a layer added to a figure already bound. */
  ownParts?: ReadonlyMap<string, OwnFacePart>
  shellProfile: Readonly<Anime25DShellProfile>
  current: Anime25DDriver
  chestWeightField: ChestWeightField | null
  readBindingPixels: ReadPixels
  collarContacts: ReadonlyMap<PlaybackLayer, FrontCollarContactModel>
  collarClip: CollarClipMesh | null
  torso: PlaybackLayer | null
  torsoPixels: CroppedLayerPixels | null
  linkedArmAnchorX: number | undefined
  turnFeatures: ReturnType<typeof headTurnFeatures>
  bindingFor: (source: PlaybackLayer) => Anime25DLayerBinding
  armBinding: (source: PlaybackLayer, rest: Float32Array) => {
    arm: ReturnType<typeof bindArmRig> | null
    armMesh: ReturnType<typeof bindArmRigMesh> | null
  }
}

/**
 * Neck ornaments drawn twice (once on the headwear, once on their own layer):
 * the headwear copy is erased in the atlas, and its binding pixels replaced.
 */
export function patchNeckOrnaments(
  playback: Readonly<Anime25DPlayback>,
  atlasImage: HTMLImageElement,
  readBindingPixels: ReadPixels,
  bindingPixels: Map<PlaybackLayer, CroppedLayerPixels | null>,
): AtlasPixelPatch[] {
  const atlasPatches: AtlasPixelPatch[] = []
  const neckOrnaments = playback.layers.filter((l) => l.role === 'neckwear' && !layerMount(l))
  if (neckOrnaments.length) {
    // A piece an editor added holds no neck ornament the import left in it.
    for (const source of playback.layers.filter(
      (l) => l.role === 'headwear' && !layerMount(l),
    )) {
      if (
        !neckOrnaments.some(
          (l) =>
            source.x < l.x + l.w &&
            source.x + source.w > l.x &&
            source.y < l.y + l.h &&
            source.y + source.h > l.y,
        )
      ) {
        continue
}
      const art = readBindingPixels(source)
      if (!art) continue
      const targets = neckOrnaments.flatMap((layer) => {
        const image = readBindingPixels(layer)
        return image ? [{ layer, image }] : []
      })
      const patch = removeDuplicatedNeckComponents(
        source,
        art,
        targets,
        playback.anchors.neckTop,
      )
      if (patch) {
        bindingPixels.set(source, patch)
        atlasPatches.push({
          ...patch,
          x: Math.round(source.atlas.x * atlasImage.width),
          y: Math.round(source.atlas.y * atlasImage.height),
        })
      }
    }
}
  return atlasPatches
}

/** A layer's mesh as what rides it finds its place on it. */
function hostMesh<T extends { rest: Float32Array, indices: Uint16Array, hostIndices?: Uint16Array }>(binding: T): { rest: Float32Array, indices: Uint16Array } {
  return { rest: binding.rest, indices: binding.hostIndices ?? binding.indices }
}

/** A split garment's piece swinging as what it is, or a worn layer by the chains it is given (piecePhysics.ts). */
function pieceSwing(source: PlaybackLayer, playback: Readonly<Anime25DPlayback>, rest: Float32Array, indices: Uint16Array): { piecePhysics?: PiecePhysics } {
  const label = playback.pieces?.pieces.find(piece => piece.id === source.piece)?.label
  const physics = piecePhysicsFor(source, playback.partProfile, label, rest, indices, playback.anchors.face, packageLayerOf(source).name)
  return physics ? { piecePhysics: physics } : {}
}

/** One playback layer as the GPU draws and deforms it. */
export function buildGpuLayer(source: PlaybackLayer, context: GpuLayerBuildContext): Anime25DGpuLayer {
  const {
    gl,
    program,
    playback,
    shellProfile,
    current,
    chestWeightField,
    readBindingPixels,
    collarContacts,
    collarClip,
    torso,
    torsoPixels,
    linkedArmAnchorX,
    turnFeatures,
    bindingFor,
    armBinding,
  } = context
  const collarContact = collarContacts.get(source) ?? null
  const binding = bindingFor(source)
  const {
    rest: gridRest,
    atlasUvs: gridUvs,
    indices: gridIndices,
    hostIndices,
    cols,
    rows,
    swingCells,
    extensions: _extensions,
    ...hair
  } = binding
  const hasShoulderContact = source.role === 'handwear' && source.phys !== 'hair' && torso && torsoPixels &&
    shoulderContactWeights(source, readBindingPixels(source), torso, torsoPixels, gridRest)
  const surfaceMesh = hasShoulderContact
    ? buildContactSurfaceMesh(hostMesh(bindingFor(torso!)), source)
    : null
  const { rest, atlasUvs, indices } = surfaceMesh ?? { rest: gridRest, atlasUvs: gridUvs, indices: gridIndices }
  const chestWeights =
    source.role === 'topwear' && chestWeightField
      ? samplePlaybackChestWeights(
          chestWeightField,
          rest,
          playback.pixelCanvas.width,
        )
      : null
  const baseRole = anime25DLayerBaseName(source.role)
  const renderKind = anime25DRenderKind(source)
  const shellMode = anime25DShellModeForLayer(source)
  const torsoShellMode = anime25DTorsoShellModeForLayer(source)
  const hairlinePinWeights =
    shellMode === 'front-hair' && source.role === 'front-hair'
      ? sampleAnime25DHairlinePinWeights(rest, source, rows, shellProfile)
      : null
  // A skirt cut in pieces (its lining behind the legs) swings as the one skirt.
  const standing = bindStanding(baseRole, baseRole === 'bottomwear' ? skirtSpan(playback.layers, source) : source, playback.anchors)
  const bodyTurnKeyform = bindBodyTurnKeyform(playbackBodyKeys(playback), source, rest, standingLegOf(playback))
  // A standing figure's bones carry every layer and shift its weight themselves.
  const { figureSkin, figurePitch, partSways } = bindFigureLayer(baseRole, source, playback)
  const deformationPolicy = resolveAnime25DLayerDeformationPolicy({
    standing: Boolean(standing),
    // A part on a standing leg goes with the leg, not with the body as a whole.
    rigidAttachment: !standing && isAnime25DRigidAttachment(source),
    baseRole,
    fade: source.fade,
    hairPhysics: source.phys === 'hair',
    hasBangWeights: Boolean(hair.bangWeights),
    hasFrontHairParallax: Boolean(hair.frontHairParallaxScale),
    hasCollarContact: Boolean(collarContact),
    shellDeformation: Boolean(
      shellMode && shellProfile.enabled && shellProfile.blend > 0,
    ),
    torsoShellDeformation: Boolean(bodyTurnKeyform) || Boolean(
      torsoShellMode &&
      shellProfile.enabled &&
      shellProfile.blend > 0 &&
      shellProfile.torso.enabled &&
      shellProfile.torso.blend > 0,
    ),
  })
  const eye =
    source.side === 'L'
      ? playback.anchors.eyeL
      : source.side === 'R'
        ? playback.anchors.eyeR
        : undefined
  const ownFace = drawingOf(playback)?.ownFace
  const ownPart = ownFace && context.ownParts?.get(source.name)
  // What is drawn in an own eye: the iris it goes with, whose highlight is a layer of its own.
  const ownIris = eye && isIris(source) && source.fade === 'eyeOpen' && ownFace?.eyes?.[source.side as 'L' | 'R']
    ? playback.layers.find(layer => layer.side === source.side && layer.role === 'irides' && !isAnime25DIrisHighlight(layer))
    : undefined
  const expressionDeformationKind = resolveAnime25DExpressionDeformation(
    source,
    Boolean(eye),
  )
  const expressionDeformation = expressionDeformationKind
    ? {
        kind: expressionDeformationKind,
        source,
        eye,
        centerX: source.x + source.w / 2,
        centerY: source.y + source.h / 2,
      }
    : null
  const eyeFeatureInput = bindAnime25DEyeFeature(
    source,
    eye,
    playback.anchors.faceScale,
    current,
  )
  if ((eyeFeatureInput?.kind === 'eye-open-iris' || eyeFeatureInput?.kind === 'eye-open-highlight') && eye) {
    eyeFeatureInput.keyedGaze = bindKeyedGaze(playback.turnKeyforms, source, eye) ?? undefined
    if (ownIris) {
      eyeFeatureInput.ownLids = true
      const { keyedGaze } = eyeFeatureInput
      if (keyedGaze) keyedGaze.iris = bindOwnIris(playback.turnKeyforms, { ...source, name: ownIris.name }, ownIris, eye, Float32Array.of(eye.icx, eye.icy)) ?? keyedGaze.iris
    }
  }
  const mouthDeformation = resolveAnime25DMouthDeformation(source.fade)
  const deformationPlan = createAnime25DLayerDeformationPlan(
    deformationPolicy.shaderGlobalTransform &&
      deformationPolicy.localDynamic,
    resolveAnime25DDeformationDependencies({
      baseRole,
      fade: source.fade,
      shaderGlobalTransform: deformationPolicy.shaderGlobalTransform,
      localDynamic: deformationPolicy.localDynamic,
      eyeFeatureKind: eyeFeatureInput?.kind ?? null,
      keyedGaze: Boolean(eyeFeatureInput?.keyedGaze),
      expressionDeformationKind,
      mouthDeformationKind: mouthDeformation,
      ownFace: Boolean(ownPart),
    }),
  )
  const secondaryDeformation = createAnime25DSecondaryDeformationBinding({
    poseCorrections: isAnime25DRigidAttachment(source) ? undefined :
      bindPoseCorrections(shellProfile.poseCorrections, shellMode, rest, shellProfile.head),
    source,
    baseRole,
    shaderGlobalTransform: deformationPolicy.shaderGlobalTransform,
    collarContact: Boolean(collarContact),
    frontHair: hair.frontHair,
    frontHairParallaxScale: hair.frontHairParallaxScale,
    chestWeights,
    collarNeckWeights: source.role === 'collar-front' ? frontCollarNeckWeights(rest, playback.layers, readBindingPixels) : null,
    bangWeights: hair.bangWeights,
    strandWeights: hair.strandWeights,
    alongStrand: hair.alongStrand,
    springs: hair.springs,
    hairHang: hair.springs ? bindHairHang(hair.springs.map(spring => spring.lengthRatio), hair.frontHair, playback.anchors.face, source.y + source.h) : null,
    shellMode,
    hairlinePinWeights,
    torsoShellMode,
    handwearAnchorX: linkedArmAnchorX,
    turnFeature: turnFeatures.get(source) ?? null,
    turnKeyform: ownPart ? bindOwnPart(playback.turnKeyforms, source, rest, ownPart, ownFace!)
      : ownIris && eye ? bindOwnIris(playback.turnKeyforms, source, ownIris, eye, rest)
        : bindTurnKeyform(playback.turnKeyforms, source, rest),
    bodyTurnKeyform,
    figureColumn: figureSkin ? bindLimbColumn(rest, source, playback.layers, (layer) => readBindingPixels((layer ?? source) as Anime25DPlaybackLayer), standingLegOf(playback)) : null,
    standing,
    figureSkin,
    figurePitch,
    partSways,
    ...armBinding(source, rest),
  })
  const layerTransform = new Float32Array(9)
  writeIdentityLayerTransform(layerTransform)
  const swing = pieceSwing(source, playback, rest, indices)
  // Hair drawn in finer cells than it swings by still swings by those, its roots with them.
  const swung = swingCells > 1 ? hairSwingCells(cols, rows, swingCells) : null
  const hairRoots = bindHairRootMotion(source, secondaryDeformation, rest, swung?.indices ?? indices)
  const packageName = packageLayerOf(source).name
  const layer: Anime25DGpuLayer = {
    source,
    packageName,
    cutsOthers: drawingOf(playback)?.clips?.some(clip => clip.inside?.includes(packageName) || clip.outside?.includes(packageName)),
    baseRole,
    rest,
    deformed: deformationPolicy.localDynamic || swing.piecePhysics?.given ? rest.slice() : rest,
    hairSurface: source.phys === 'hair' && ['front-hair', 'back-hair'].includes(source.role) && hair.springs && hair.alongStrand
      ? bindHairSurface(rest, swung?.indices ?? indices, hair.alongStrand, hairlinePinWeights, swung?.between)
      : undefined,
    hairTails: source.phys === 'hair' && source.role === 'back-hair' && hair.springs ? bindHairTails(rest, source.tails, swung?.between) : null,
    atlasUvs,
    indices,
    ...(hostIndices && !surfaceMesh ? { hostIndices } : {}),
    ...swing,
    vao: null,
    vertexBuffer: null,
    uvBuffer: null,
    indexBuffer: null,
    indexCount: 0,
    layerTransform,
    ...deformationPolicy,
    eyeFeatureInput,
    ...(ownPart ? {
      ownFacePart: ownPart,
      ownShutting: bindOwnShutting(playback.turnKeyforms, source, rest, ownPart, ownFace!),
      ownMouthStretch: bindOwnMouthStretch(playback.turnKeyforms, source, rest, ownPart, ownFace!),
    } : {}),
    mouthDeformation,
    expressionDeformation,
    secondaryDeformation,
    hairRoots,
    frameOpacity: source.fade ? 0 : 1,
    renderKind,
    retainWhenHidden: source.name.startsWith('eyewhite'),
    cryDirection:
      source.fade === 'eyeCry' ? (source.side === 'L' ? -1 : 1) : 0,
    chestWeights,
    ...hair,
    collarContact,
    deformationPlan,
    geometryDirty: false,
    attachment: null,
  }
  // Last, when nothing more is read of the package: a read that fails after it would leave it on the GPU, no one's.
  if (renderKind !== 'neck' || !collarClip) {
    const mesh = createIndexedDeformableMesh(gl, program, rest, atlasUvs, indices)
    layer.vao = mesh.vao
    layer.vertexBuffer = mesh.positionBuffer
    layer.uvBuffer = mesh.uvBuffer
    layer.indexBuffer = mesh.indexBuffer
    layer.indexCount = indices.length
  }
  return layer
}

/** The back hair covering the crown shows through the face's top edge. */
export function linkCrownOcclusion(layers: Anime25DGpuLayer[], playback: Readonly<Anime25DPlayback>, readBindingPixels: ReadPixels): void {
  const scalpFace = layers.find(layer => layer.source.role === 'face')
  const scalpHair = layers.find(layer => layer.source.role === 'back-hair')
  // Front hair cut into locks covers the scalp together.
  const fringe = unionDrawing(layers
    .filter(layer => layer.source.role === 'front-hair')
    .map(layer => ({ drawing: layer.source, pixels: readBindingPixels(layer.source) })))
  const eyeTop = Math.min(playback.anchors.eyeL?.y0 ?? Infinity, playback.anchors.eyeR?.y0 ?? Infinity)
  if (scalpFace && scalpHair && fringe && layers.indexOf(scalpHair) < layers.indexOf(scalpFace)) {
    const band = deriveCrownOcclusionBand(scalpFace.source, fringe.drawing, scalpHair.source, eyeTop,
      readBindingPixels(scalpFace.source), fringe.pixels, readBindingPixels(scalpHair.source))
    if (band) scalpFace.crownOccluders = [{ layer: scalpHair, ...band }]
  }
}

/** The neck drawn over the body, with neckwear lifted over both skins. */
export function liftNeckOverBody(
  initial: Anime25DGpuLayer[],
  playback: Readonly<Anime25DPlayback>,
  readBindingPixels: ReadPixels,
): Anime25DGpuLayer[] {
  let layers = initial
  // A split figure's top pieces are read as the one surface they draw.
  const surface = wornSurface(playback.layers, 'topwear')
  const surfaceImage = surface && surface.length > 1 ? surfacePixels(surface, readBindingPixels) : null
  const read: ReadPixels = (source) => surfaceImage && surface!.includes(source) ? surfaceImage : readBindingPixels(source)
  const neckSurface = resolveAnime25DNeckSurface(
    playback.layers,
    playback.anchors,
    read,
  )
  if (neckSurface) {
    const neckIndex = layers.findIndex(
      (layer) => layer.source === neckSurface.neck,
    )
    const bodyIndex = layers.findIndex(
      (layer) => layer.source === neckSurface.body,
    )
    const neckLayer = layers[neckIndex]
    neckLayer.neckSurfaceFade = {
      start: neckSurface.fadeStart,
      end: neckSurface.fadeEnd,
      contour: neckSurface.contour,
    }
    // What fades into the body's skin stays with the body: the neck goes with
    // the head only above it, and over at least a third of its follow span.
    const { neckBottom } = playback.anchors
    const followTop = neckBottom - Math.max(1, neckBottom - Math.max(playback.anchors.neckTop, playback.anchors.face.y1))
    const fadeTop = neckSurface.neck.y + neckSurface.fadeStart * neckSurface.neck.h
    if (neckLayer.secondaryDeformation && fadeTop < neckBottom) {
      neckLayer.secondaryDeformation.neckFollowBottom = Math.max(fadeTop, followTop + (neckBottom - followTop) / 3)
    }
    if (neckIndex < bodyIndex) {
      layers = layers.toSpliced(neckIndex, 1)
      layers = layers.toSpliced(bodyIndex, 0, neckLayer)
    }
    // Moving only the neck would still bury that independent drawing under both skin surfaces.
    const recoveredNeckIndex = layers.indexOf(neckLayer)
    const accessories = layers.filter(
      (layer, index) =>
        index < recoveredNeckIndex &&
        layer.source.role === 'neckwear' &&
        layer.source.x < neckSurface.neck.x + neckSurface.neck.w &&
        layer.source.x + layer.source.w > neckSurface.neck.x &&
        layer.source.y < neckSurface.neck.y + neckSurface.neck.h &&
        layer.source.y + layer.source.h > neckSurface.neck.y &&
        canLiftNeckwearOverSkin(
          layer.source,
          neckSurface.neck,
          neckSurface.body,
          layers
            .slice(index + 1, recoveredNeckIndex)
            .map((entry) => entry.source),
          (source) => surfaceImage && source === neckSurface.body ? surfaceImage : readBindingPixels(source),
        ),
    )
    for (const accessory of accessories) {
      const index = layers.indexOf(accessory)
      if (index >= 0) layers = layers.toSpliced(index, 1)
    }
    layers = layers.toSpliced(
      layers.indexOf(neckLayer) + 1,
      0,
      ...accessories,
    )
  }
  return layers
}

/** Sleeves resting on the torso keep to its surface. */
export function bindShoulderContacts(
  layers: Anime25DGpuLayer[],
  torso: PlaybackLayer | null,
  torsoPixels: CroppedLayerPixels | null,
  readBindingPixels: ReadPixels,
): void {
  const torsoLayer = layers.find((layer) => layer.source === torso)
  if (torsoLayer && torso && torsoPixels) {
    for (const layer of layers) {
      if (layer.source.role !== 'handwear') continue
      const weights = shoulderContactWeights(
        layer.source, readBindingPixels(layer.source), torso, torsoPixels, layer.rest,
      )
      if (!weights) continue
      layer.surfaceContact = bindSurfaceContact(
        {
          rest: torsoLayer.rest,
          deformed: torsoLayer.deformed,
          indices: torsoLayer.hostIndices ?? torsoLayer.indices,
          transform: torsoLayer.layerTransform,
        },
        layer.rest,
        weights,
      )
      ;(torsoLayer.attachmentDependents ??= []).push(layer)
    }
  }
}

/** Accessories ride their hosts; hosts learn who depends on them. */
export function bindLayerAttachments(
  layers: Anime25DGpuLayer[],
  collarClip: CollarClipMesh | null,
  playback: Readonly<Anime25DPlayback>,
  chestWeightField: ChestWeightField | null,
  readBindingPixels: ReadPixels,
): void {
  // A split figure's top pieces deform as one surface (wornSurface): to what rides it they are one host, the first
  // piece, read as the surface's pixels; the pieces themselves ride nothing, as the one top layer rode nothing.
  const surface = wornSurface(playback.layers, 'topwear')
  const split = surface && surface.length > 1 ? surface : null
  const surfaceImage = split ? surfacePixels(split, readBindingPixels) : null
  const read: ReadPixels = (source) => split?.[0] === source ? surfaceImage : readBindingPixels(source)
  // High-collar necks are rendered by the aperture mesh, not a
  // rectangular neck grid. Attachments must sample that same visible surface.
  const attachmentHosts = layers.flatMap((layer) =>
    split && split.indexOf(layer.source) > 0
      ? []
      : layer.renderKind === 'neck' && collarClip
        ? [{
            ...layer,
            rest: collarClip.rest,
            deformed: collarClip.deformed,
            indices: collarClip.indices,
          }]
        : [layer],
  )
  for (const layer of layers) {
    const worn = split?.includes(layer.source) ?? false
    layer.neckwearBridge = worn ? null : bindNeckwearBridge(
      layer.source,
      attachmentHosts,
      playback.anchors,
      chestWeightField,
      playback.pixelCanvas.width,
      layer.rest,
      read,
    )
    if (layer.neckwearBridge) layer.deformed = layer.rest.slice()
    layer.attachment = worn ? null : bindAnime25DLayerAttachment(
      layer.source,
      attachmentHosts,
      playback.anchors,
      chestWeightField,
      playback.pixelCanvas.width,
      read,
      split ? new Map([[split[0], split]]) : undefined,
    )
    bindAttachmentRide(layer, playback, readBindingPixels)
  }
  shareEarringHosts(layers, playback, readBindingPixels)
  shareHatAnchor(layers, playback, readBindingPixels)
  for (const child of layers) {
    const sources = new Set([
      child.attachment?.hostSource,
      child.neckwearBridge?.upper.hostSource,
      child.neckwearBridge?.lower.hostSource,
    ])
    for (const parent of layers) {
      if (sources.has(parent.source)) {
        ;(parent.attachmentDependents ??= []).push(child)
        ;(child.attachmentHosts ??= []).push(parent)
      }
    }
  }
}

/**
 * What a layer's attachment (or neck bridge) brings with it once bound: how it hangs, turns and stands, and its host's
 * body key and figure column at its anchor. For a layer bound in a package (bindLayerAttachments) and one an editor's
 * preview adds (editAddition.ts) alike.
 */
export function bindAttachmentRide(
  layer: Anime25DGpuLayer,
  playback: Readonly<Anime25DPlayback>,
  readBindingPixels: ReadPixels,
): void {
  bindHang(layer, playback, readBindingPixels)
  if (layer.source.role === 'earwear' && layer.attachment) layer.earSide = earringSide(layer.attachment.x, [layer.source], playback, readBindingPixels)
  standOnLimb(layer, playback, readBindingPixels)
  for (const attachment of [layer.attachment, layer.neckwearBridge?.upper, layer.neckwearBridge?.lower]) {
    // Its host's body key, per vertex of the host, is taken at the anchor and a pixel across (vertices 0, 1).
    if (attachment?.hostSource) {
      const points = Float32Array.of(attachment.x, attachment.y, attachment.x + 1, attachment.y)
      attachment.binding.bodyTurnKeyform = bindBodyTurnKeyform(playbackBodyKeys(playback), attachment.hostSource, points, standingLegOf(playback))
      // ...and its host's column in a figure's turn, which it copied per vertex of the host.
      if (attachment.binding.figureColumn) {
        attachment.binding.figureColumn = bindLimbColumn(points, attachment.hostSource, playback.layers, (layer) => readBindingPixels((layer ?? attachment.hostSource) as Anime25DPlaybackLayer), standingLegOf(playback))
      }
    }
  }
}

/** The side an earring hung at `x` goes behind the face on (Anime25DGpuLayer.earSide), by all its layers (`pieces`): its own, whatever chains it swings by. */
function earringSide(x: number, pieces: readonly PlaybackLayer[], playback: Readonly<Anime25DPlayback>, readBindingPixels: ReadPixels): number {
  const side = earSideOf(x, playback.anchors.face)
  if (longEar(side, playback.anchors.face, playback.layers)) return 0
  const face = playback.layers.find((layer) => layer.role === 'face')
  return face && liesOnFace(pieces.map((piece) => [piece, readBindingPixels(piece)]), face, readBindingPixels(face)) ? 0 : side
}

/** How a layer held on its host hangs from there and turns by its own keys, as its part and its chains have it. */
export function bindHang(layer: Anime25DGpuLayer, playback: Readonly<Anime25DPlayback>, readBindingPixels: ReadPixels): void {
  if (layer.neckwearBridge) {
    // A keyed bridge rides the neck at its upper anchor.
    const { upper } = layer.neckwearBridge
    layer.attachmentTurn = bindAttachmentTurn(playback.turnKeyforms, layer.source, layer.rest, upper.hostSource, upper)
  } else if (layer.attachment) {
    // A piece that hangs and swings is rigid: it rides its anchor and turns
    // with its swing, not by a key warping it like a patch of its host.
    // (By chains it is given it bends instead, over its keys: swingOver.)
    layer.earwearPhysics = layer.piecePhysics ? null : bindHangingPhysics(layer.source, layer.attachment, playback, readBindingPixels)
    bindHangBend(layer, playback.partProfile)
    const { hostSource } = layer.attachment
    layer.attachmentTurn = layer.earwearPhysics ? null : bindAttachmentTurn(playback.turnKeyforms, layer.source, layer.rest, hostSource, layer.attachment)
    if (layer.attachmentTurn) layer.deformed = layer.rest.slice()
    // A head ornament whose chains swing still turns by its keys, as drawn; only its chains swing.
    const pinned = layer.earwearPhysics?.from && bindAttachmentTurn(playback.turnKeyforms, layer.source, layer.rest, hostSource, layer.attachment)
    if (pinned) layer.pinnedTurn = { turn: pinned, keyed: layer.rest.slice() }
  }
}

/**
 * The torso's shoulders repainted where sleeves meet it. A split figure's surface is repainted as one, and each pixel
 * written to the piece drawn on top there.
 */
export function fuseShoulderPatch(
  layers: Anime25DGpuLayer[],
  torsoSurface: readonly PlaybackLayer[] | null,
  torsoPixels: CroppedLayerPixels | null,
  readBindingPixels: ReadPixels,
  atlasImage: HTMLImageElement,
  atlasPatches: AtlasPixelPatch[],
): void {
  const torso = torsoSurface?.[0]
  if (torsoSurface && torso && torsoPixels) {
    const arms = layers
      .filter((layer) => layer.surfaceContact)
      .flatMap((layer) => {
        const image = readBindingPixels(layer.source)
        return image ? [{ layer: layer.source, image }] : []
      })
    const patch = fuseShoulderSurface(torso, torsoPixels, arms)
    if (!patch) return
    const shares = torsoSurface.length === 1 ? [{ layer: torso, pixels: patch }] : shareSurfacePatch(torsoSurface, torsoPixels, patch, readBindingPixels)
    for (const { layer, pixels } of shares) {
      atlasPatches.push({
        ...pixels,
        x: Math.round(layer.atlas.x * atlasImage.width),
        y: Math.round(layer.atlas.y * atlasImage.height),
      })
    }
  }
}

/** Hair and sleeves end where the torso is cropped by the frame. */
export function bindCropBoundaries(
  layers: Anime25DGpuLayer[],
  torso: PlaybackLayer | null,
  torsoPixels: CroppedLayerPixels | null,
  readBindingPixels: ReadPixels,
): void {
  const cropHost = layers.find((layer) => layer.source === torso)
  if (cropHost && !cropHost.shaderGlobalTransform) {
    const bottom = Math.max(...layers.map((layer) => layer.source.y + layer.source.h))
    for (const layer of layers) {
      if (!layer.localDynamic || layer.shaderGlobalTransform || layer.attachment || layer.neckwearBridge) continue
      if (!['back-hair', 'front-hair', 'handwear'].includes(layer.source.role)) continue
      const binding = bindCropBoundary(layer, cropHost, readBindingPixels(layer.source), torsoPixels, bottom)
      if (!binding) continue
      layer.cropBoundary = binding
      // A new correction always starts from primary geometry, never last frame's
      // corrected vertices. Keep its host fresh even when hidden by an outfit.
      layer.deformationPlan.cacheable = false
      ;(cropHost.attachmentDependents ??= []).push(layer)
    }
  }
}

function samplePlaybackChestWeights(
  field: ChestWeightField,
  rest: Float32Array,
  frameWidth: number,
): Float32Array {
  const scale = Math.max(1, frameWidth)
  const weights = new Float32Array(rest.length / 2)
  for (let vertex = 0; vertex < weights.length; vertex += 1) {
    weights[vertex] = sampleChestWeight(
      field,
      rest[vertex * 2] / scale,
      rest[vertex * 2 + 1] / scale,
    )
  }
  return weights
}

export function anime25DLayerBaseName(role: string): string {
  if (role === 'front-hair') return 'front hair'
  if (role === 'back-hair') return 'back hair'
  return role.replaceAll('-', '_')
}

function anime25DRenderKind(
  source: Anime25DPlayback['layers'][number],
): Anime25DGpuLayer['renderKind'] {
  if (source.role === 'neck') return 'neck'
  if (source.name.startsWith('eyewhite') || source.role === 'eye-silly-white') {
    return 'eyewhite'
  }
  return isIris(source) ? 'iris' : 'ordinary'
}

/**
 * One earring drawn as several layers (a cage under the face, its lines over
 * the hair) hangs from one ear: every piece rides the piece hung on the ear,
 * so a turning head never pulls them apart.
 */
function shareEarringHosts(
  layers: Anime25DGpuLayer[],
  playback: Readonly<Anime25DPlayback>,
  readBindingPixels: ReadPixels,
): void {
  // One that follows what it is worn on rides that itself (layerMount.ts).
  const earrings = layers.filter((layer) => layer.source.role === 'earwear' && layer.attachment && !layerMount(layer.source))
  const touches = (a: PlaybackLayer, b: PlaybackLayer) =>
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
  const placed = new Set<Anime25DGpuLayer>()
  for (const earring of earrings) {
    if (placed.has(earring)) continue
    const group = [earring]
    for (let i = 0; i < group.length; i++) {
      for (const other of earrings) {
        if (!group.includes(other) && touches(group[i].source, other.source)) group.push(other)
      }
    }
    for (const member of group) placed.add(member)
    if (group.length < 2) continue
    const lead = group.find((member) => member.attachment!.hostSource?.role === 'ears') ??
      group.toSorted((a, b) => b.source.w * b.source.h - a.source.w * a.source.h)[0]
    const earSide = earringSide(lead.attachment!.x, group.map(({ source }) => source), playback, readBindingPixels)
    for (const member of group) {
      member.earSide = earSide
      if (member === lead) continue
      member.attachment = { ...lead.attachment! }
      if (member.piecePhysics) {
        // By its own chains it is turned by its keys still, from where it hangs now.
        member.attachmentTurn = bindAttachmentTurn(playback.turnKeyforms, member.source, member.rest, member.attachment.hostSource, member.attachment)
        continue
      }
      member.earwearPhysics = bindEarwearPhysics(member.source, member.attachment,
        readBindingPixels(member.source), playback.anchors.face.y1 - playback.anchors.face.y0)
      if (member.earwearPhysics) member.attachmentTurn = null
    }
  }
}

/**
 * A hat drawn in more than one layer (its crown, its brim's front, its band) is
 * one rigid thing: each piece anchored at its own point on the hair under it
 * goes as the hair bends there, and the pieces part along their seam (a gap
 * showing what is under the hat, an ornament cut across it out of register).
 * Pieces that overlap ride the largest one's anchor. One that swings on its
 * own (a ribbon) keeps its own, one that would but for the chains it is given too.
 */
function shareHatAnchor(layers: Anime25DGpuLayer[], playback: Readonly<Anime25DPlayback>, readBindingPixels: ReadPixels): void {
  const swings = (layer: Anime25DGpuLayer) => layer.earwearPhysics ?? (layer.piecePhysics && bindHangingPhysics(layer.source, layer.attachment ?? null, playback, readBindingPixels))
  const pieces = layers.filter((layer) =>
    layer.source.group === 'head' && layer.source.role === 'headwear' && layer.attachment && !swings(layer) && !layerMount(layer.source))
  const touches = (a: PlaybackLayer, b: PlaybackLayer) =>
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
  const placed = new Set<Anime25DGpuLayer>()
  for (const piece of pieces) {
    if (placed.has(piece)) continue
    const group = [piece]
    for (let i = 0; i < group.length; i++) {
      for (const other of pieces) {
        if (!group.includes(other) && touches(group[i].source, other.source)) group.push(other)
      }
    }
    for (const member of group) placed.add(member)
    if (group.length < 2) continue
    const lead = group.toSorted((a, b) => b.source.w * b.source.h - a.source.w * a.source.h)[0]
    for (const member of group) {
      if (member === lead || member.attachment!.hostSource !== lead.attachment!.hostSource) continue
      member.attachment = { ...lead.attachment! }
      member.attachmentTurn = bindAttachmentTurn(playback.turnKeyforms, member.source, member.rest,
        member.attachment.hostSource, member.attachment)
      if (member.attachmentTurn) member.deformed = member.rest.slice()
    }
  }
}

/** The bounds every layer of a skirt spans together. */
function skirtSpan(layers: readonly Anime25DPlaybackLayer[], source: Anime25DPlaybackLayer): Anime25DPlaybackLayer {
  let top = source.y
  let bottom = source.y + source.h
  for (const layer of layers) {
    if (layer.group !== source.group || anime25DLayerBaseName(layer.role) !== 'bottomwear') continue
    top = Math.min(top, layer.y)
    bottom = Math.max(bottom, layer.y + layer.h)
  }
  return top === source.y && bottom === source.y + source.h ? source : { ...source, y: top, h: bottom - top }
}

/**
 * A piece drawn on a standing figure's lower leg or shoe (laces, a buckle) stands with that leg's own bones,
 * point by point (bindStanding). Carried by an anchor on the leg as well, it would go twice as far as what
 * it is drawn on: in a sway the laces would leave the shoe. Unless it swings from that anchor, it lets it go
 * and is a patch of its limb, turning as the limb's column does under it, and drawn with that leg still
 * (`rides`). One that keeps its anchor because it swings from it, or because no limb's column is under it,
 * rides it whole, as a rigid accessory does: its own bones no longer carry it, or it would go twice as far
 * all the same, off the shoe by the stance's lift and behind it in a turn. (One turning by keys of its own
 * is left as it was: its keys rewrite its vertices from rest only as the head turns.)
 */
export function standOnLimb(
  layer: Pick<Anime25DGpuLayer, 'attachment' | 'secondaryDeformation' | 'earwearPhysics' | 'attachmentTurn' | 'rest' | 'rides' | 'localDynamic'>,
  playback: Pick<Anime25DPlayback, 'layers' | 'anchors'>,
  readBindingPixels: ReadPixels,
): void {
  const host = layer.attachment?.hostSource
  const own = layer.secondaryDeformation
  if (!host || !own.standing || !own.figureSkin || layer.attachmentTurn) return
  const column = layer.earwearPhysics ? null : bindLimbColumn(layer.rest, host, playback.layers, (other) => readBindingPixels((other ?? host) as Anime25DPlaybackLayer), standingLegOf(playback))
  if (!column) {
    // Its vertices stay as drawn (deformLayers leaves them); its anchor's carry and its swing place it.
    layer.localDynamic = false
    return
  }
  // (By the limb's own bones and stance, not the ones its own box would give it: a point of it goes where the limb's there does.)
  const limb = layer.attachment!.binding
  own.figureSkin = limb.figureSkin
  own.figurePitch = limb.figurePitch
  own.standing = limb.standing
  own.figureColumn = column
  layer.rides = host.name
  layer.attachment = null
}
