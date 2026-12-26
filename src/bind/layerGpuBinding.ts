import type { ChestWeightField } from '../body/chestPhysics'
import type { AccessoryGlintSpot } from '../clothes/accessoryGlintSpots'
import type { FrontCollarContactModel } from '../clothes/collarContact'
import type { CollarClipMesh } from '../clothes/collarRuntime'
import type { EarwearPhysics } from '../clothes/earwearPhysics'
import type { Anime25DLayerAttachment, Anime25DNeckwearBridge } from '../clothes/layerAttachment'
import type { PiecePhysics } from '../clothes/piecePhysics'
import type { Anime25DExpressionDeformationBinding } from '../face/expressionDeformation'
import type { Anime25DEyeFeatureInput } from '../face/layerDeformation'
import type { Anime25DMouthDeformationKind } from '../face/mouthDeformation'
import type { OwnFacePart } from '../face/ownFace'
import type { HairRootMotion } from '../hair/hairRootMotion'
import type { HairSurface } from '../hair/hairSurface'
import type { HairTails } from '../hair/hairTails'
import type { HeadSilhouette } from '../head/headTurn'
import type { AttachmentTurn, BoundTurnKeyform } from '../head/turnKeyforms'
import type { Anime25DLayerBinding, Anime25DLayerSpringBinding } from '../mesh/layerBinding'
import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DPlayback, Anime25DShellProfile } from '../package/types'
import type { TouchAtlas } from '../player/touchVisibility'
import type { Anime25DOwnTexture, Anime25DRenderableLayer } from '../render/renderer'
import type { AtlasPixelPatch, CroppedLayerPixels } from '../render/webglRuntime'
import type { CropBoundary } from '../skin/cropBoundary'
import type { SurfaceContact } from '../skin/surfaceContact'
import type { Anime25DLayerDeformationPlan } from '../stage/deformationDependencies'
import type { Anime25DSecondaryDeformationBinding } from '../stage/secondaryDeformation'
import type { AtlasReads } from './atlasReads'
import type { Anime25DLayerDeformationExtension } from './layerDeformationPolicy'
import type { GpuLayerBuildContext } from './layerGpuAssembly'
import type { Steps } from './steps'
import { anime25DArmsTouch, anime25DHandTouchesHead, bindArmRig, bindArmRigMesh } from '../arms/armRig'
import { figureRestOf } from '../body/figureSkeleton'
import { splitPairedHeadAccessory } from '../clothes/accessoryComponents'
import { duplicateAccessoryLayers } from '../clothes/accessoryDuplicate'
import { findAccessoryGlintSpots, GLINT_ROLES } from '../clothes/accessoryGlintSpots'
import { buildFrontCollarContactModel } from '../clothes/collarContact'
import { createCollarClipMesh, disposeCollarClipMesh } from '../clothes/collarRuntime'
import { chainedCells } from '../clothes/givenChains'

import { plainHiddenCollars } from '../clothes/hiddenCollar'
import { createCutTexture, cutFrom, hangCutFrom, splitHangingPartSteps } from '../clothes/partSplit'
import { surfacePixels, wornSurface } from '../clothes/wornSurface'
import { drawnFor, packageLayerOf } from '../edit/editPreview'
import { ownFaceParts } from '../face/ownFace'
import { headSilhouetteFromFace, headTurnFeatures } from '../head/headTurn'
import { turnsAndNodsByKey } from '../head/turnKeyforms'
import { GARMENT_MESH_MAX_VERTICES, GARMENT_MESH_VERTEX_BUDGET } from '../mesh/garmentMesh'
import { buildAnime25DLayerBinding } from '../mesh/layerBinding'
import { GARMENT_MESH_ROLES } from '../mesh/layerGrid'
import { layAlongLips } from '../mesh/lipMesh'
import { drawingOf } from '../package/drawing'
import { ownFaceCells } from '../package/ownFace'
import { atlasTexelsPerUnit } from '../render/atlasSampling'
import { disposeIndexedDeformableMesh } from '../render/webglRuntime'
import { shadeHiddenBackHair } from '../skin/hiddenHair'
import { trimHiddenNeck } from '../skin/hiddenNeck'
import { clearHiddenTemples, fillHiddenSkinSteps } from '../skin/hiddenSkin'
import { readAtlasOnPage } from './atlasReads'
import {
  bindCropBoundaries,
  bindLayerAttachments,
  bindShoulderContacts,
  buildGpuLayer,
  fuseShoulderPatch,
  liftNeckOverBody,
  linkCrownOcclusion,
  patchNeckOrnaments,
} from './layerGpuAssembly'
import { runSteps } from './steps'

export interface Anime25DGpuLayer extends Anime25DRenderableLayer {
  baseRole: string
  rest: Float32Array
  atlasUvs: Float32Array
  indices: Uint16Array
  /** See Anime25DLayerBinding.hostIndices. */
  hostIndices?: Uint16Array
  /** A split garment's piece swinging as what it is, or a worn layer by the chains it is given (piecePhysics.ts). */
  piecePhysics?: PiecePhysics
  deformed: Float32Array
  vertexBuffer: WebGLBuffer | null
  uvBuffer: WebGLBuffer | null
  indexBuffer: WebGLBuffer | null
  shaderGlobalTransform: boolean
  localDynamic: boolean
  deformationExtensions: Anime25DLayerDeformationExtension[]
  eyeFeatureInput: Anime25DEyeFeatureInput | null
  /** The part of the figure's own face it draws (package/ownFace.ts), which then moves it in place of the eye and mouth features. */
  ownFacePart?: OwnFacePart
  /** What its key takes on as its eye shuts, turned away (ownTurn.ts). */
  ownShutting?: BoundTurnKeyform | null
  /** Its key's stretch, for a mouth not at the size it is drawn at (ownTurn.ts). */
  ownMouthStretch?: BoundTurnKeyform | null
  mouthDeformation: Anime25DMouthDeformationKind | null
  expressionDeformation: Anime25DExpressionDeformationBinding | null
  secondaryDeformation: Anime25DSecondaryDeformationBinding
  chestWeights: Float32Array | null
  frontHair: boolean
  frontHairParallaxScale: Float32Array | null
  strandWeights: Float32Array | null
  alongStrand: Float32Array | null
  bangWeights: Float32Array | null
  springs: Anime25DLayerSpringBinding[] | null
  hairRoots: HairRootMotion | null
  collarContact: FrontCollarContactModel | null
  deformationPlan: Anime25DLayerDeformationPlan
  geometryDirty: boolean
  attachment: Anime25DLayerAttachment | null
  /** A keyed accessory's own turn, less what its host's key already carries it at the anchor. */
  attachmentTurn?: AttachmentTurn | null
  /** A pinned head ornament's own keys, vertex by vertex, under the swing of its chains; `keyed` is its rest so keyed. */
  pinnedTurn?: { turn: AttachmentTurn; keyed: Float32Array } | null
  /** The leg or shoe a piece drawn on it stands with, having let go of its anchor there (standOnLimb): it is drawn with that leg (legOrder). */
  rides?: string | null
  earwearPhysics?: EarwearPhysics | null
  /** An earring's side of the head, +1 on the right of the picture; it goes behind the face as the head turns that side away. 0 for one that never does: in front of the face or drawn over it, or on a long ear. */
  earSide?: number
  /** A piece cut out of its host bends from its cut by its swing: each vertex's share (bindHangBend). */
  hangBend?: Float32Array | null
  /** For one that bends so: its vertices as last uploaded, its rest before; sent again when they are elsewhere (`bendHanging`). */
  uploaded?: Float32Array
  /** A hanging piece cut out of the layer it shared draws its own pixels (partSplit); released with the layer. */
  cutTexture?: Anime25DOwnTexture | null
  neckwearBridge?: Anime25DNeckwearBridge | null
  attachmentDependents?: Anime25DGpuLayer[]
  /** What its attachment (or neck bridge) holds it on, laid before it (settleDependentLayers). */
  attachmentHosts?: Anime25DGpuLayer[]
  /**
   * How many modelled arms follow its vertices (their shoulder, the picture's foot and cut sides): while any does, they
   * are worked out every frame, shown or not, so what follows them reads where the layer would be drawn now
   * (deformLayers).
   */
  followedByArms?: number
  /** One of the package's clips cuts others to its drawing: its vertices are worked out every frame, shown or not. */
  cutsOthers?: boolean
  surfaceContact?: SurfaceContact
  hairSurface?: HairSurface
  /** The tails the package says rear hair is tied in, which trail a turn of her head (hairTails). */
  hairTails?: HairTails | null
  cropBoundary?: CropBoundary
  /** The highlights painted on a piece of jewellery that glint now and then (accessoryGlint). */
  glintSpots?: AccessoryGlintSpot[]
  /** Where a layer drawn from its own texture is opaque, which a touch samples in place of the atlas (editAddition). */
  touchAlpha?: TouchAtlas
}

export interface Anime25DCompiledGpuLayers {
  atlasPatches?: AtlasPixelPatch[]
  layers: Anime25DGpuLayer[]
  collarClip: CollarClipMesh | null
  /** Both sleeves touch: they move as one piece and take no arm gestures. */
  armsLinked?: boolean
  /** A hand rests on the head: the head keeps near its drawn pose. */
  handTouchesHead?: boolean
  /** The face's drawn outline, which the head turns on. */
  headSilhouette?: HeadSilhouette | null
}

export function compileAnime25DGpuLayers(
  gl: WebGL2RenderingContext,
  program: WebGLProgram,
  playback: Readonly<Anime25DPlayback>,
  shellProfile: Readonly<Anime25DShellProfile>,
  current: Anime25DDriver,
  chestWeightField: ChestWeightField | null,
  atlasImage: HTMLImageElement,
): Anime25DCompiledGpuLayers {
  return runSteps(compileAnime25DGpuLayerSteps(gl, program, playback, shellProfile, current, chestWeightField, atlasImage, readAtlasOnPage(atlasImage)))
}

/** compileAnime25DGpuLayers as Steps (steps.ts), reading the atlas's pixels through `reads`. */
export function* compileAnime25DGpuLayerSteps(
  gl: WebGL2RenderingContext,
  program: WebGLProgram,
  playback: Readonly<Anime25DPlayback>,
  shellProfile: Readonly<Anime25DShellProfile>,
  current: Anime25DDriver,
  chestWeightField: ChestWeightField | null,
  atlasImage: HTMLImageElement,
  reads: AtlasReads,
): Steps<Anime25DCompiledGpuLayers> {
  let layers: Anime25DGpuLayer[] = []
  let collarClip: CollarClipMesh | null = null
  try {
    const bindingPixels = new Map<
      Anime25DPlayback['layers'][number],
      CroppedLayerPixels | null
    >()
    const readBindingPixels = (source: Anime25DPlayback['layers'][number]) => {
      if (!bindingPixels.has(source))
        bindingPixels.set(source, reads.layer(source))
      return bindingPixels.get(source) ?? null
    }
    const contentBottom = Math.max(...playback.layers.map((layer) => layer.y + layer.h))
    // Arms whose hands hold each other move as one piece with the torso: no
    // per-side swing, and one shared carry so the seam between them never opens.
    const leftArm = playback.layers.find((layer) => layer.role === 'handwear' && layer.side === 'L')
    const rightArm = playback.layers.find((layer) => layer.role === 'handwear' && layer.side === 'R')
    const armsLinked = Boolean(leftArm && rightArm && anime25DArmsTouch(
      leftArm, readBindingPixels(leftArm), rightArm, readBindingPixels(rightArm)))
    yield
    const handTouchesHead = anime25DHandTouchesHead(
      playback.layers.filter((layer) => layer.role === 'handwear')
        .map((layer) => ({ layer, image: readBindingPixels(layer) })),
      playback.anchors.face,
    )
    yield
    const face = playback.layers.find((layer) => layer.role === 'face')
    const headSilhouette = face ? headSilhouetteFromFace(face, readBindingPixels(face)) : null
    const turnFeatures = headTurnFeatures(playback.layers)
    const linkedArmAnchorX = armsLinked && leftArm && rightArm
      ? (Math.min(leftArm.x, rightArm.x) + Math.max(leftArm.x + leftArm.w, rightArm.x + rightArm.w)) / 2
      : undefined
    const armBinding = (source: Anime25DPlayback['layers'][number], rest: Float32Array) => {
      const arm = source.role === 'handwear' && !armsLinked
        ? bindArmRig(source, readBindingPixels(source), playback.anchors, contentBottom) : null
      return { arm, armMesh: arm ? bindArmRigMesh(arm, rest) : null }
    }
    yield
    const atlasPatches = patchNeckOrnaments(playback, atlasImage, readBindingPixels, bindingPixels)
    const neckLayer = playback.layers.find((layer) => layer.role === 'neck')
    const neckPixels = neckLayer ? readBindingPixels(neckLayer) : null
    const facePixels = face ? readBindingPixels(face) : null
    yield
    // A keyed neck carries what its turns uncover, drawn from the turned
    // pictures; only a computed turn needs the hidden field cut back to the neck.
    const trimmedNeck = !playback.turnKeyforms?.neck && neckLayer && neckPixels && face && facePixels
      ? trimHiddenNeck(neckLayer, neckPixels, face, facePixels)
      : null
    if (neckLayer && trimmedNeck) {
      bindingPixels.set(neckLayer, trimmedNeck)
      atlasPatches.push({
        ...trimmedNeck,
        x: Math.round(neckLayer.atlas.x * atlasImage.width),
        y: Math.round(neckLayer.atlas.y * atlasImage.height),
      })
    }
    yield
    const hairCovers = playback.layers
      .filter((layer) => layer.group === 'head' && (layer.role === 'front-hair' || layer.role === 'headwear'))
      .flatMap((layer) => {
        const image = readBindingPixels(layer)
        return image ? [{ layer, image }] : []
      })
    const backHair = playback.layers.find((layer) => layer.group === 'head' && layer.role === 'back-hair')
    const backHairPixels = backHair ? readBindingPixels(backHair) : null
    const headCovers = playback.layers
      .filter((layer) => layer.role === 'face' || layer.role === 'ears' || layer.role === 'neck')
      .flatMap((layer) => {
        const image = readBindingPixels(layer)
        return image ? [{ layer, image }] : []
      })
    // A keyed head carries the hair its turn uncovers, drawn; the generic shade stands in without it.
    // The face under the hair is plain skin either way, as a rigger paints it.
    const drawnMaterial = Boolean(playback.turnKeyforms)
    yield
    const shadedHair = !drawnMaterial && backHair && backHairPixels ? shadeHiddenBackHair(backHair, backHairPixels, headCovers) : null
    if (backHair && shadedHair) {
      bindingPixels.set(backHair, shadedHair)
      atlasPatches.push({
        ...shadedHair,
        x: Math.round(backHair.atlas.x * atlasImage.width),
        y: Math.round(backHair.atlas.y * atlasImage.height),
      })
    }
    yield
    const filledSkin = face && facePixels ? yield* fillHiddenSkinSteps(face, facePixels, hairCovers) : null
    yield
    // Above the eyes beside them it is hair: what the side locks cover there goes, and the back hair shows.
    const skin = filledSkin ?? facePixels
    const { eyeL, eyeR } = playback.anchors
    const plainSkin = (face && skin && eyeL && eyeR ? clearHiddenTemples(face, skin, hairCovers, eyeL, eyeR) : null) ?? filledSkin
    if (face && plainSkin) {
      bindingPixels.set(face, plainSkin)
      atlasPatches.push({
        ...plainSkin,
        x: Math.round(face.atlas.x * atlasImage.width),
        y: Math.round(face.atlas.y * atlasImage.height),
      })
    }
    yield
    // Hanging pieces drawn into a layer they share swing on layers of their own (partSplit).
    const cuts = yield* splitHangingPartSteps(playback.layers, playback.partProfile, playback.pixelCanvas, readBindingPixels)
    for (const cut of cuts) {
      bindingPixels.set(cut.host, cut.hostPixels)
      bindingPixels.set(cut.source, cut.pixels)
      atlasPatches.push({ ...cut.hostPixels, x: Math.round(cut.host.atlas.x * atlasImage.width), y: Math.round(cut.host.atlas.y * atlasImage.height) })
    }
    yield
    const duplicateAccessories = duplicateAccessoryLayers(
      playback.layers,
      readBindingPixels,
    )
    yield
    const renderSourcesOf = (source: Anime25DPlayback['layers'][number], index: number): Anime25DPlayback['layers'][number][] => {
      if (duplicateAccessories.has(source)) return []
      const parts = splitPairedHeadAccessory(source, readBindingPixels(source), playback.anchors.face.cx)
      const own = parts?.map(part => ({ ...part, z: source.z ?? index })) ?? [source]
      const pieces = cuts.filter((cut) => cut.host === source).map((cut) => cut.source)
      // A piece cut from a pair hangs from the one of the two it lies on.
      for (const piece of parts ? pieces : []) {
        const middle = piece.x + piece.w / 2
        hangCutFrom(piece, (own.find((part) => middle >= part.x && middle < part.x + part.w) ?? own[0]).name)
      }
      for (const drawn of [...own, ...pieces]) drawnFor(drawn, source)
      return [...own, ...pieces]
    }
    const renderSources: Anime25DPlayback['layers'][number][] = []
    for (const [index, source] of playback.layers.entries()) {
      renderSources.push(...renderSourcesOf(source, index))
      yield
    }
    // What was not read ahead (a pair's halves, known only now) is read ahead now, then taken one a slice.
    yield reads.ahead(renderSources)
    for (const source of renderSources) {
      readBindingPixels(source)
      yield
    }
    // The torso: the one top layer, or a split figure's top pieces as one surface, the first standing for them.
    const torsoSurface = wornSurface(playback.layers, 'topwear')
    const torso = torsoSurface?.[0] ?? null
    const torsoPixels =
      torsoSurface && playback.layers.some((layer) => layer.role === 'handwear')
        ? surfacePixels(torsoSurface, readBindingPixels)
        : null
    const neck = playback.layers.find((layer) => layer.role === 'neck')
    const collarContacts = new Map<
      Anime25DPlayback['layers'][number],
      FrontCollarContactModel
    >()
    for (const source of playback.layers) {
      if (source.role !== 'collar-front') continue
      yield
      const cropped = reads.layer(source)
      if (!cropped?.pixels) continue
      const contact = buildFrontCollarContactModel(
        cropped.pixels,
        cropped.width,
        cropped.height,
        source,
        playback.anchors.neckPivot.x,
      )
      if (contact) collarContacts.set(source, contact)
    }
    const clipCollar = collarContacts.entries().next().value as
      [Anime25DPlayback['layers'][number], FrontCollarContactModel] | undefined
    if (neck && clipCollar) {
      collarClip = createCollarClipMesh(
        gl,
        program,
        clipCollar[1],
        neck,
        clipCollar[0],
      )
    }
    yield
    // What the garments have behind the neck is the inside of their collar: plain cloth, read
    // around the neck from them and from the front collar. Through a collar the neck shows only
    // within the clip.
    const neckImage = neckLayer ? bindingPixels.get(neckLayer) ?? neckPixels : null
    if (neckLayer && neckImage) {
      const neckAt = playback.layers.indexOf(neckLayer)
      const collarLayers = playback.layers.filter((layer, index) =>
        layer.role === 'collar-front' || ((layer.role === 'topwear' || layer.role === 'collar-back') && index < neckAt))
      const garments = collarLayers.flatMap((layer) => {
        const image = readBindingPixels(layer)
        return image ? [{ source: layer, layer, image, inFront: layer.role === 'collar-front', backing: layer.role === 'collar-back' }] : []
      })
      for (const [index, plain] of plainHiddenCollars(garments, neckLayer, neckImage, collarClip?.rest)) {
        const garment = garments[index].source
        bindingPixels.set(garment, plain)
        atlasPatches.push({
          ...plain,
          x: Math.round(garment.atlas.x * atlasImage.width),
          y: Math.round(garment.atlas.y * atlasImage.height),
        })
      }
    }

    const bindings = new Map<Anime25DPlayback['layers'][number], Anime25DLayerBinding>()
    const drawing = drawingOf(playback)
    const ownCells = ownFaceCells(drawing)
    const chained = chainedCells(playback.layers, playback.partProfile)
    const ownMouth = drawing?.ownFace?.mouth
    // What a garment is meshed along (garmentMesh.ts): its own pixels, a piece of a split garment's too; none once
    // the figure's garments could pass the vertices such meshes may add (GARMENT_MESH_VERTEX_BUDGET).
    let garmentVertices = 0
    const garmentPixelsOf = (source: Anime25DPlayback['layers'][number]): CroppedLayerPixels | null =>
      GARMENT_MESH_ROLES.has(source.role) && garmentVertices + GARMENT_MESH_MAX_VERTICES <= GARMENT_MESH_VERTEX_BUDGET
        ? readBindingPixels(source)
        : null
    const bindingFor = (source: Anime25DPlayback['layers'][number]) => {
      const cached = bindings.get(source)
      if (cached) return cached
      const collarContact = collarContacts.get(source) ?? null
      const binding = buildAnime25DLayerBinding({
        source,
        canvasWidth: playback.pixelCanvas.width,
        face: playback.anchors.face,
        layerZ:
          typeof source.z === 'number' && Number.isFinite(source.z)
            ? source.z
            : playback.layers.indexOf(source),
        extraGridX: collarContact?.gridX,
        extraGridY: collarContact?.gridY,
        faceShell: shellProfile.enabled && shellProfile.blend > 0 ? shellProfile : undefined,
        figure: figureRestOf(playback.anchors) !== null,
        hairKeyed: turnsAndNodsByKey(playback.turnKeyforms, source),
        garmentPixels: garmentPixelsOf(source),
        leastCells: ownCells.get(source.name) ?? (cutFrom(source) === undefined ? chained.get(packageLayerOf(source).name) : undefined),
      })
      if (ownMouth && (source.name === ownMouth.fill || source.name === ownMouth.line)) layAlongLips(binding, source, ownMouth)
      // Its even cells' vertices come after those drawn: the first of them is how many are drawn.
      if (binding.hostIndices) garmentVertices += binding.hostIndices.reduce((least, index) => Math.min(least, index), binding.rest.length / 2)
      bindings.set(source, binding)
      return binding
    }
    const context: GpuLayerBuildContext = {
      gl,
      program,
      playback,
      ownParts: ownFaceParts(playback),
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
    }
    for (const source of renderSources) {
      yield
      layers.push(buildGpuLayer(source, context))
    }
    for (const layer of layers) {
      const cut = cuts.find((piece) => piece.source.name === layer.source.name)
      // (Its place is a share of the atlas, and as many of its pixels as it has: so the atlas's width.)
      if (cut) layer.cutTexture = layer.ownTexture = createCutTexture(gl, cut.pixels, cut.source, atlasTexelsPerUnit(playback.layers, cut.pixels.width / cut.source.atlas.w))
    }
    yield
    // A piece cut out of a layer it shared draws pixels of its own, which the atlas does not hold: it does not glint.
    for (const layer of layers) {
      if (!GLINT_ROLES.has(layer.source.role) || layer.cutTexture) continue
      const spots = findAccessoryGlintSpots(layer.source, readBindingPixels(layer.source))
      if (spots.length > 0) layer.glintSpots = spots
      yield
    }
    linkCrownOcclusion(layers, playback, readBindingPixels)
    yield
    layers = liftNeckOverBody(layers, playback, readBindingPixels)
    yield
    bindShoulderContacts(layers, torso, torsoPixels, readBindingPixels)
    yield
    bindLayerAttachments(layers, collarClip, playback, chestWeightField, readBindingPixels)
    yield
    fuseShoulderPatch(layers, torsoSurface, torsoPixels, readBindingPixels, atlasImage, atlasPatches)
    yield
    bindCropBoundaries(layers, torso, torsoPixels, readBindingPixels)
    return { layers, collarClip, atlasPatches, armsLinked, handTouchesHead, headSilhouette }
  } catch (error) {
    disposeAnime25DGpuLayers(gl, { layers, collarClip })
    throw error
  }
}

export function disposeAnime25DGpuLayers(
  gl: WebGL2RenderingContext,
  compiled: Readonly<Anime25DCompiledGpuLayers>,
): void {
  for (const layer of compiled.layers) {
    disposeIndexedDeformableMesh(gl, {
      vao: layer.vao,
      positionBuffer: layer.vertexBuffer,
      uvBuffer: layer.uvBuffer,
      indexBuffer: layer.indexBuffer,
    })
    if (layer.cutTexture) gl.deleteTexture(layer.cutTexture.texture)
  }
  if (compiled.collarClip) disposeCollarClipMesh(gl, compiled.collarClip)
}
