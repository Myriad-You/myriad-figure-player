import type { PoseCorrection, PoseCorrectionV7 } from '../head/poseCorrections'
import type { Anime25DTurnKeyforms } from '../head/turnKeyforms'
import type { Anime25DDrawing } from './drawing'
import { isPoseCorrections, isPoseCorrectionsV7 } from '../head/poseCorrections'
import { isAnime25DTurnKeyforms } from '../head/turnKeyforms'
import {
  ANIME25D_PLAYBACK_CREDITS_VERSION,
  ANIME25D_PLAYBACK_CURRENT_KIND,
  ANIME25D_PLAYBACK_CURRENT_VERSION,
  ANIME25D_PLAYBACK_DRAWING_VERSION,
  ANIME25D_PLAYBACK_KIND,
  ANIME25D_PLAYBACK_VERSION,
  ANIME25D_PROJECT_NAME,
} from './credit'
import { isDrawing } from './drawing'
import { ownFaceCells } from './ownFace'
import { isPieceContent } from './pieces'
import { isCredits, isEnhancement, isOptionalPartProfile, isPlaybackAnchors, isPlaybackCanvas, isPlaybackLayers, playbackMeshesFit } from './playbackValidation'

export type Anime25DFade =
  | 'eyeOpen'
  | 'eyeClose'
  | 'eyeDizzy'
  | 'eyeSqueeze'
  | 'eyeCry'
  | 'eyeSilly'
  | 'lovestruckHeart'
  | 'lovestruckFace'
  | 'lovestruckDrool'
  | 'maniacEyeShadow'
  | 'maniacMouthShadow'
  | 'angerMark'
  | 'speechlessSweat'
  | 'accentNotes'
  | 'accentQuestion'
  | 'accentSleep'
  | 'accentSparkle'
  | 'accentBlush'
  | 'mouthOpen'
  | 'mouthWide'
  | 'mouthRound'
  | 'mouthNarrow'
  | 'mouthClose'
  | 'mouthCry'
  | 'mouthManiac'
  | 'mouthSilly'
  | 'armVariant'

export type Anime25DGroup = 'head' | 'body'

export interface Anime25DStrand {
  x: number
  rootY: number
  tipY: number
}

/** Hair tied in a tail, canvas pixels: where it is tied, where the middle of its end hangs, and how wide it is at its widest. */
export interface Anime25DTail {
  tie: [number, number]
  tip: [number, number]
  width: number
}

export interface Anime25DPlaybackLayer {
  name: string
  role: string
  z?: number
  depth: number
  group: Anime25DGroup
  phys: 'hair' | null
  fade: Anime25DFade | null
  side: 'L' | 'R' | null
  x: number
  y: number
  w: number
  h: number
  atlas: { x: number; y: number; w: number; h: number }
  strands: Anime25DStrand[]
  /** The tails a layer of rear hair is tied in, which a turn of the head bends besides (docs/format.md §5.3.8; hairTails.ts). */
  tails?: Anime25DTail[]
  /** Drawn by the import tool rather than the artist; the runtime may redraw it. */
  synthetic?: true
  /** An arm-variant layer: the gesture it draws and how it rises in. */
  armVariant?: Anime25DArmVariant
  /**
   * What a piece worn or held is worn on, which it follows instead of taking its role's turn keys
   * (docs/format.md §5.3.7; layerMount.ts): a part of the body (`front-hair`, `ears@l`, `torso`, …) or a piece.
   */
  mount?: string
  /** Version 9 on: the piece the layer is of (docs/format.md §5.14.2); absent, the coarse class its role names. */
  piece?: string
  /** Version 9 on: the pieces a layer holds part of besides its own (a sleeve in an arm's layer). */
  pieces?: string[]
  /** Version 9 on: where each of `pieces` is in the layer. */
  pieceRegions?: Anime25DPieceRegion[]
}

/**
 * Which pixels of a layer are something (docs/format.md §5.14.4): a cut of the atlas, stretched over the layer's
 * rectangle as its own cut is, whose alpha marks them. Never drawn.
 */
export interface Anime25DPieceMask { x: number; y: number; w: number; h: number }

/** Where one of the pieces a layer holds part of is in it. */
export interface Anime25DPieceRegion {
  piece: string
  mask: Anime25DPieceMask
}

/** A part of a piece in another colour than the piece's own (a button, a print, skin left in a garment's layer). */
export interface Anime25DPieceAccent {
  label: string
  /** The layer of the piece the mask is over. */
  layer: string
  mask: Anime25DPieceMask
}

/** How a piece moves on its own, as a part of the part profile does (§5.10). Canvas pixels. */
export interface Anime25DPieceMotion {
  motion: 'rigid' | 'sway' | 'dangle' | 'flutter'
  anchor: [number, number]
  bone: string
  material: string
  stiffness: number
  weight: number
}

/** One piece of a figure split into pieces (docs/format.md §5.14.3). */
export interface Anime25DPiece {
  id: string
  /** The name people see. */
  label: string
  kind: 'garment' | 'accessory' | 'body'
  side?: 'L' | 'R' | null
  /** What it is worn on: a part of the body or a piece; null or absent for a garment worn on the body itself. */
  host?: string | null
  /** The pieces it lies directly over. */
  over?: string[]
  /** Taking off what lies over it leaves no hole in it. */
  hiddenComplete?: boolean
  /** How it turns with the head: its own key, its host's, or its class's (the default). */
  follow?: 'own' | 'host' | 'family'
  motion?: Anime25DPieceMotion | null
  source: 'ai-vision' | 'human' | 'none'
  /** The fields a person set by hand, which finding the pieces again keeps. */
  humanFields?: string[]
  /** The ids of pieces joined into this one when the figure was split again. */
  mergedFrom?: string[]
  accents?: Anime25DPieceAccent[]
}

/** A version 9 playback's pieces. */
export interface Anime25DPieceTable {
  version: 1
  pieces: Anime25DPiece[]
}

/**
 * How a drawn gesture arm comes in from below the picture: `whole` moves the
 * layer as one (a hand raised clear of the body), `shoulder` holds it at the
 * shoulder and lifts the hand the most (an arm folded across the body, which
 * moved whole would show a second shoulder).
 */
export type Anime25DArmLift = 'whole' | 'shoulder'

export interface Anime25DArmVariant {
  gesture: string
  lift: Anime25DArmLift
  /** The arm as a 3D model, the drawing only its texture; without one it is raised in flat. */
  model?: Anime25DArmModel
  /** Where the gesture holds the hand, off where it is drawn; with a `model` only. Not checked by the validator (docs/format.md §5.3.5). */
  held?: Anime25DArmHeld
}

/** Off where a gesture's hand is drawn: arm lengths (`out` from the body, `up`, `forward` to the viewer) and the elbow's turn (radians). */
export interface Anime25DArmHeld {
  out: number
  up: number
  forward?: number
  swivel?: number
}

export type Anime25DVec3 = [number, number, number]

/** An arm's three joints: x right, y down, z toward the viewer. */
export interface Anime25DArmJoints {
  shoulder: Anime25DVec3
  elbow: Anime25DVec3
  wrist: Anime25DVec3
}

/**
 * A gesture arm measured at import, in the layer's own
 * pixels: from its top-left corner, lengths in the same pixels.
 */
export interface Anime25DArmModel {
  /**
   * Document pixels to one of a reference bust's (one drawn 540 wide), which the arm's drawn sizes (outlines, the
   * gaps it fills) are given in: a full body's, cut where its hand is a bust's size. Absent on a bust: its canvas's
   * width over 540.
   */
  trialPixel?: number
  /**
   * A standing figure's: the portrait draws this arm's hand hanging, 21 points (COCO-WholeBody's). The modelled arm
   * hangs with it and is shown only while it gestures: hanging, the drawn arm is the figure's own. Absent on a
   * bust, whose hand hangs off the picture (the gesture's hangs in its place) and whose modelled arm always shows.
   */
  restHand?: Array<[number, number]>
  /**
   * A standing figure's sleeve as wide as it is drawn, where that is wider than `radius` has it (a pauldron, a short
   * sleeve flaring at the elbow, no wider modelled than an arm is): the sleeve's texture is taken from the whole of
   * what is drawn and worn on the narrower arm. Absent where the arm is modelled as wide as drawn.
   */
  drawnRadius?: number[]
  /**
   * Where a standing figure's short sleeve ends along the arm (shoulder 0, elbow 0.5, wrist 1), the forearm drawn
   * bare below it: the elbow of the arm raised is skin, not the sleeve run on round it.
   */
  shortSleeve?: number
  /** A standing figure's forearm as the portrait draws it hanging: the model's runs between it and `fore`. */
  restFore?: number
  /**
   * A standing figure's sleeve as the portrait draws it hanging, along that forearm (elbow 0, wrist 1): where it
   * ends (a cuff worn over the hand ends past the wrist; raised, the sleeve ends at `cuff`) and where its cuff
   * begins, which stays as long as drawn whatever the forearm's length. Absent where the hanging arm does not show it.
   */
  restCuff?: number
  cuffFrom?: number
  /** The bones' lengths, as long as either picture draws them (a figure's forearm, as the gesture draws it). */
  upper: number
  fore: number
  /** The sleeve's radius at evenly spaced places, shoulder to elbow then elbow to cuff. */
  radius: number[]
  /** Where the drawn sleeve ends along the forearm (0 elbow, 1 wrist); bare skin past it. */
  cuff: number
  /** Half the drawn bare forearm's width past the cuff; absent when none shows. */
  bare?: number
  /** How far the drawn bare forearm's middle lies off the elbow–wrist line, across it on screen. */
  bareShift: number
  /**
   * How far the forearm's sleeve lies off the elbow–wrist line at each of `radius`'s places from the elbow to the
   * cuff, across it on screen as `bareShift` is; 0 at the elbow. Absent, it lies on the line.
   */
  foreShift?: number[]
  /** Raised, how far down the upper arm (shoulder 0, elbow 0.5) the portrait's own sleeve is worn. */
  restEnd: number
  /**
   * Where along the portrait's sleeve (shoulder 0, elbow 0.5) a band lies that every gesture of this arm draws
   * at the wrist instead: worn only while the arm hangs. Absent when there is none.
   */
  restBand?: [number, number]
  /** Hanging, how far the drawn arm reaches either side of the bone (+ along (−dy, dx)) at the radius's places; null off it. */
  restReach: Array<[number, number] | null>
  /** The portrait's arm, hanging. */
  rest: Anime25DArmJoints
  /** The gesture's arm. */
  raised: Anime25DArmJoints
  /** The gesture's hand: COCO-WholeBody's 21 points, on the fingers drawn there. */
  hand: Array<[number, number]>
  /** Half each finger's drawn width, thumb first; 0 when not drawn. */
  fingers: number[]
  /** Each finger's drawn half-width at nine places knuckle to tip (inside its lines); empty when not measured. */
  fingerProfile: number[][]
  /** The same with fingers measured past believing (a thumb across the palm) left empty. */
  keyProfile: number[][]
  /**
   * The drawn palm's outline in the palm's own frame: [a, b] for wrist + a·(middle knuckle − wrist) + b·(the
   * same length across the palm, toward the little finger).
   */
  palmOutline: Array<[number, number]> | null
  /** Fingers the drawn hand hides behind itself, thumb 0. */
  hiddenFingers: number[]
  skin: Anime25DVec3
  shade: Anime25DVec3
  line: Anime25DVec3
  /** The hand's own cut (its skin and lines, no sleeve or body), as rings filled even-odd; the wrist fades by geometry. */
  handOutline: Array<Array<[number, number]>>
  /** The gesture's arm within the layer, as rings filled even-odd; the rest of the layer is body the portrait's arm left bare. */
  armOutline: Array<Array<[number, number]>>
  /** The drawing's empty ground about its upper arm and elbow, as rings filled even-odd; absent when not measured. */
  ground?: Array<Array<[number, number]>>
}

export interface Anime25DEyeAnchor {
  x0: number
  y0: number
  x1: number
  y1: number
  icx: number
  icy: number
  closeY: number
}

/** Joints named by side of the picture: `L` is the one on the left as seen. */
export type Anime25DJointName =
  | 'nose'
  | `${'eye' | 'ear' | 'shoulder' | 'elbow' | 'wrist' | 'hip' | 'knee' | 'ankle' | 'bigToe' | 'smallToe' | 'heel'}${'L' | 'R'}`

/** A joint seen on the master portrait, in frame pixels, with the model's confidence. */
export interface Anime25DJoint {
  x: number
  y: number
  score: number
}

/**
 * The figure's skeleton as a pose model found it on the master portrait. Only
 * joints seen clearly and inside the frame are kept; each one replaces a
 * proportion the rig would otherwise assume.
 */
export interface Anime25DSkeleton {
  model: string
  joints: Partial<Record<Anime25DJointName, Anime25DJoint>>
}

export interface Anime25DPlaybackAnchors {
  face: {
    x0: number
    y0: number
    x1: number
    y1: number
    cx: number
    cy: number
  }
  neckPivot: { x: number; y: number }
  neckTop: number
  neckBottom: number
  bodyPivot: { x: number; y: number }
  /** A standing figure's soles; a bust is cut off above any ground. */
  groundY?: number
  /** Joints found on the master portrait, when the import could see them. */
  skeleton?: Anime25DSkeleton
  mouth: {
    x0: number
    y0: number
    x1: number
    y1: number
    cx: number
    cy: number
  }
  faceScale: number
  eyeL?: Anime25DEyeAnchor
  eyeR?: Anime25DEyeAnchor
}

export type Anime25DChestProfileSource =
  'ai-vision' | 'geometry-fallback' | 'gender-policy'

/** Runtime consumes this without further AI work. */
export interface Anime25DChestProfile {
  version: 2
  enabled: boolean
  source: Anime25DChestProfileSource
  centerX: number
  centerY: number
  radiusX: number
  radiusY: number
  visibleScale: number
  motionScale: number
  frequencyScale: number
  supportScale: number
  garmentMotionScale: number
  confidence: number
}

export interface Anime25DShellCurvePoint {
  v: number
  z: number
}

export interface Anime25DShellEllipsoid {
  centerX: number
  centerY: number
  radiusX: number
  radiusY: number
  radiusZ: number
}

export interface Anime25DHairlinePinProfile {
  enabled: boolean
  mode: 'rectangle' | 'strand-roots'
  centerX: number
  centerY: number
  halfWidth: number
  halfHeight: number
  feather: number
}

export interface Anime25DTorsoShellProfile {
  enabled: boolean
  blend: number
  centerX: number
  radiusX: number
  radiusZ: number
  yawFollowScale?: number
  /** How far out toward the front the neck stands, as a share of the depth there (1 when absent: on the front). */
  neckDepth?: number
}

export interface Anime25DShellProfile<Correction = PoseCorrection> {
  version: 1
  source: 'anchor-derived' | 'authored'
  enabled: boolean
  blend: number
  head: Anime25DShellEllipsoid
  faceProfile: {
    enabled: boolean
    startY: number
    endY: number
    points: Anime25DShellCurvePoint[]
  }
  hair: Anime25DShellEllipsoid & {
    frontGap: number
    frontBulge: number
    backDepth: number
    crownRound: number
    hairlinePin: Anime25DHairlinePinProfile
  }
  torso: Anime25DTorsoShellProfile
  /** Authored residuals; absent means this asset has no combination corrections. */
  poseCorrections?: Correction[]
}

export type Anime25DMouthMaterial =
  | 'mouthClose'
  | 'mouthOpen'
  | 'mouthWide'
  | 'mouthRound'
  | 'mouthNarrow'
  | 'mouthManiac'

export interface Anime25DMouthSilhouette {
  material: Anime25DMouthMaterial
  centerX: number
  centerY: number
  width: number
  height: number
  leftCornerY: number
  rightCornerY: number
  fillRatio: number
  aperture: number
}

export interface Anime25DMouthBridgeTuning {
  first: Anime25DMouthMaterial
  second: Anime25DMouthMaterial
  widthScale: number
  heightScale: number
  neutralization: number
  centerOffsetX: number
  centerOffsetY: number
}

export interface Anime25DMouthProfile {
  version: 1
  source: 'alpha-contour' | 'bounds-fallback'
  silhouettes: Anime25DMouthSilhouette[]
  bridges: Anime25DMouthBridgeTuning[]
}

/** What a package holds whatever its version: all but its identity, and its pose corrections keyed as `Correction`. */
export interface Anime25DPlaybackContent<Correction> {
  pixelCanvas: { width: number; height: number }
  layers: Anime25DPlaybackLayer[]
  anchors: Anime25DPlaybackAnchors
  mouthProfile: Anime25DMouthProfile
  chestProfile: Anime25DChestProfile
  shellProfile: Anime25DShellProfile<Correction>
  /** The head's turn as keyed shapes per part; absent, the turn is computed. */
  turnKeyforms?: Anime25DTurnKeyforms
  /** A standing figure's body turn as keyed shapes per body part (bodyTurnKeyforms); absent, the torso is a cylinder. */
  bodyTurnKeyforms?: Anime25DTurnKeyforms
  /**
   * What generated drawings this rig was enhanced with when imported; absent
   * when not recorded (then turn keys alone tell).
   */
  enhancement?: Anime25DEnhancement
  /** The parts that move on their own, as the import's vision inventory named them; absent when it did not run. */
  partProfile?: Anime25DPartProfile
  /** A full figure stands on its soles (the default) or floats with its legs hanging (figureFloat). */
  figureStance?: 'ground' | 'float'
}

/** A work a package is made with, credited as its licence asks. */
export interface Anime25DCredit {
  name: string
  url?: string
  license?: string
  copyright?: string
}

/**
 * A package of the current version (docs/format.md), and the form the runtime holds every package in; one of version 10,
 * which is that and `drawing`, is held as it is.
 */
export interface Anime25DPlayback extends Anime25DPlaybackContent<PoseCorrection> {
  kind: typeof ANIME25D_PLAYBACK_CURRENT_KIND
  version: typeof ANIME25D_PLAYBACK_CURRENT_VERSION | typeof ANIME25D_PLAYBACK_DRAWING_VERSION
  credits: Anime25DCredit[]
  /** The pieces the figure is split into (docs/format.md §5.14.3); absent, its layers name none but by class. */
  pieces?: Anime25DPieceTable
  /** Version 10 only: how its layers are drawn beyond their array order (docs/format.md §5.15). Read it with drawingOf. */
  drawing?: Anime25DDrawing
}

/** A package of version 8: the current version's kind and credits, without pieces. */
export interface Anime25DPlaybackV8 extends Anime25DPlaybackContent<PoseCorrection> {
  kind: typeof ANIME25D_PLAYBACK_CURRENT_KIND
  version: typeof ANIME25D_PLAYBACK_CREDITS_VERSION
  credits: Anime25DCredit[]
}

/** A package of version 7: its identity names the reference project, and its pose-correction axes have their old keys. */
export interface Anime25DPlaybackV7 extends Anime25DPlaybackContent<PoseCorrectionV7> {
  kind: typeof ANIME25D_PLAYBACK_KIND
  version: typeof ANIME25D_PLAYBACK_VERSION
  engine: typeof ANIME25D_PROJECT_NAME
  engineUrl?: string
  license?: string
  copyright?: string
}

/** A package of any version this player reads. */
export type Anime25DPlaybackDocument = Anime25DPlayback | Anime25DPlaybackV8 | Anime25DPlaybackV7

/**
 * A part that moves on its own (an earring, a charm, a skirt, a ribbon), as a
 * rigger would give it a bone and a swing: where it hangs from, which bone
 * carries it, how it moves and what it is made of. Canvas pixels.
 */
export interface Anime25DPart {
  name: string
  /** The layer it is drawn in, or null when none fits. */
  layer: string | null
  /** That layer is the part alone. */
  separate: boolean
  box: [number, number, number, number]
  /** Where it is fixed and hangs from. */
  anchor: [number, number]
  bone: string
  motion: 'rigid' | 'sway' | 'dangle' | 'flutter'
  material: string
  /** 0 limp … 1 stiff. */
  stiffness: number
  /** 0 very light … 1 heavy. */
  weight: number
  /**
   * The chains of joints it swings by, each from its root to its tip, canvas pixels, in place of those the player works
   * out: for a part drawn alone in its layer, on a piece of a split garment or on what is worn (givenChains.ts).
   */
  chains?: Array<{ joints: Array<[number, number]> }>
}

export interface Anime25DPartProfile {
  version: 1
  /** `human` from version 9 on: a person changed the parts. */
  source: 'ai-vision' | 'none' | 'human'
  parts: Anime25DPart[]
}

export interface Anime25DEnhancement {
  /** Turn keys fitted to generated turned drawings (about 30°). */
  turn: boolean
  /** Expressions redrawn by the image model. */
  expressions: boolean
  /** A standing figure's body turn keys, fitted to generated drawings. */
  body?: boolean
  /** Gesture arms drawn by the image model (armVariantPresenter). */
  arms?: boolean
}

/** Whose work it is made with, as it was credited when it was made: any words, so many. */
function isCredit(value: unknown): boolean {
  return value === undefined || (typeof value === 'string' && value.length <= 512)
}

/** A package of a version this player reads, whole and within bounds; its `version` says which checks apply. */
export function isAnime25DPlayback(value: unknown): value is Anime25DPlaybackDocument {
  if (!value || typeof value !== 'object') return false
  const record = value as Record<string, unknown>
  switch (record.version) {
    case ANIME25D_PLAYBACK_VERSION:
      return record.kind === ANIME25D_PLAYBACK_KIND &&
        record.engine === ANIME25D_PROJECT_NAME &&
        [record.engineUrl, record.license, record.copyright].every(isCredit) &&
        isPlaybackContent(record, isPoseCorrectionsV7)
    case ANIME25D_PLAYBACK_CREDITS_VERSION:
    case ANIME25D_PLAYBACK_CURRENT_VERSION:
    case ANIME25D_PLAYBACK_DRAWING_VERSION:
      return record.kind === ANIME25D_PLAYBACK_CURRENT_KIND &&
        isCredits(record.credits) &&
        isPlaybackContent(record, isPoseCorrections, record.version !== ANIME25D_PLAYBACK_CREDITS_VERSION) &&
        (record.version !== ANIME25D_PLAYBACK_DRAWING_VERSION || record.drawing === undefined || isDrawingOf(record as unknown as Anime25DPlayback))
    default:
      return false
  }
}

/** A version 10 package's drawing, the rest of the package having passed: what it names is there, and the meshes it asks for fit. */
function isDrawingOf(playback: Anime25DPlayback): boolean {
  const { drawing, layers, shellProfile } = playback
  return isDrawing(drawing, layers) && (!drawing.ownFace || playbackMeshesFit(playback, shellProfile, ownFaceCells(drawing)))
}

function isPlaybackContent(record: Record<string, unknown>, isCorrections: (value: unknown) => boolean, pieces = false): boolean {
  const { pixelCanvas: canvas, layers, anchors, chestProfile, shellProfile, mouthProfile } = record
  return (
    isPlaybackCanvas(canvas) &&
    isPlaybackLayers(layers) &&
    isPlaybackAnchors(anchors) &&
    isAnime25DMouthProfile(mouthProfile, canvas.width, canvas.height) &&
    isAnime25DChestProfile(chestProfile, canvas.width, canvas.height) &&
    isAnime25DShellProfile(shellProfile, canvas.width, canvas.height, isCorrections) &&
    (record.turnKeyforms === undefined || isAnime25DTurnKeyforms(record.turnKeyforms)) &&
    (record.bodyTurnKeyforms === undefined || isAnime25DTurnKeyforms(record.bodyTurnKeyforms)) &&
    (record.enhancement === undefined || isEnhancement(record.enhancement)) &&
    isOptionalPartProfile(record.partProfile, pieces) &&
    (!pieces || isPieceContent(record.pieces, layers)) &&
    playbackMeshesFit({ layers, anchors, pixelCanvas: canvas, partProfile: record.partProfile, turnKeyforms: record.turnKeyforms }, shellProfile) &&
    (record.figureStance === undefined || record.figureStance === 'ground' || record.figureStance === 'float')
  )
}

export function isAnime25DShellProfile(
  value: unknown,
  canvasWidth: number,
  canvasHeight: number,
  isCorrections: (value: unknown) => boolean = isPoseCorrections,
): value is Anime25DShellProfile<unknown> {
  if (!value || typeof value !== 'object') return false
  const profile = value as Record<string, unknown>
  const head = profile.head as Record<string, unknown> | undefined
  const faceProfile = profile.faceProfile as Record<string, unknown> | undefined
  const hair = profile.hair as Record<string, unknown> | undefined
  const pin = hair?.hairlinePin as Record<string, unknown> | undefined
  const torso = profile.torso as Record<string, unknown> | undefined
  const points = faceProfile?.points
  if (
    profile.version !== 1 ||
    (profile.source !== 'anchor-derived' && profile.source !== 'authored') ||
    typeof profile.enabled !== 'boolean' ||
    !numberInRange(profile.blend, 0, 1) ||
    !isShellEllipsoid(head, canvasWidth, canvasHeight) ||
    typeof faceProfile?.enabled !== 'boolean' ||
    !numberInRange(faceProfile.startY, 0, canvasHeight) ||
    !numberInRange(faceProfile.endY, 0, canvasHeight * 1.2) ||
    (faceProfile.endY as number) <= (faceProfile.startY as number) ||
    !Array.isArray(points) ||
    points.length !== 5 ||
    !isShellEllipsoid(hair, canvasWidth, canvasHeight) ||
    !numberInRange(hair?.frontGap, 0, 0.6) ||
    !numberInRange(hair?.frontBulge, 0, 1.5) ||
    !numberInRange(hair?.backDepth, 0, 1) ||
    !numberInRange(hair?.crownRound, 0, 1) ||
    typeof pin?.enabled !== 'boolean' ||
    (pin.mode !== 'rectangle' && pin.mode !== 'strand-roots') ||
    !numberInRange(pin.centerX, -1.5, 1.5) ||
    !numberInRange(pin.centerY, -1.5, 1.5) ||
    !numberInRange(pin.halfWidth, 0.01, 2) ||
    !numberInRange(pin.halfHeight, 0.01, 2) ||
    !numberInRange(pin.feather, 0, 0.5) ||
    typeof torso?.enabled !== 'boolean' ||
    !numberInRange(torso?.blend, 0, 1) ||
    !numberInRange(torso?.centerX, 0, canvasWidth) ||
    !numberInRange(torso?.radiusX, 1, canvasWidth) ||
    !numberInRange(torso?.radiusZ, 1, canvasWidth) ||
    (torso?.yawFollowScale !== undefined &&
      !numberInRange(torso.yawFollowScale, 0, 1)) ||
    (torso?.neckDepth !== undefined && !numberInRange(torso.neckDepth, 0, 1)) ||
    (profile.poseCorrections !== undefined && !isCorrections(profile.poseCorrections))
  ) {
    return false
  }
  let previousV = -1
  for (const point of points) {
    if (!point || typeof point !== 'object') return false
    const curvePoint = point as Record<string, unknown>
    if (
      !numberInRange(curvePoint.v, 0, 1) ||
      !numberInRange(curvePoint.z, -0.4, 0.8) ||
      (curvePoint.v as number) <= previousV
    ) {
      return false
    }
    previousV = curvePoint.v as number
  }
  return true
}

function isShellEllipsoid(
  value: Record<string, unknown> | undefined,
  canvasWidth: number,
  canvasHeight: number,
): boolean {
  return Boolean(
    value &&
    numberInRange(value.centerX, 0, canvasWidth) &&
    numberInRange(value.centerY, 0, canvasHeight) &&
    numberInRange(value.radiusX, 1, canvasWidth) &&
    numberInRange(value.radiusY, 1, canvasHeight) &&
    numberInRange(value.radiusZ, 1, canvasWidth),
  )
}

const MOUTH_MATERIALS: readonly Anime25DMouthMaterial[] = [
  'mouthClose',
  'mouthOpen',
  'mouthWide',
  'mouthRound',
  'mouthNarrow',
  'mouthManiac',
]

function isAnime25DMouthProfile(
  value: unknown,
  canvasWidth: number,
  canvasHeight: number,
): value is Anime25DMouthProfile {
  if (!value || typeof value !== 'object') return false
  const profile = value as Record<string, unknown>
  if (
    profile.version !== 1 ||
    (profile.source !== 'alpha-contour' &&
      profile.source !== 'bounds-fallback') ||
    !Array.isArray(profile.silhouettes) ||
    profile.silhouettes.length !== MOUTH_MATERIALS.length ||
    !Array.isArray(profile.bridges) ||
    profile.bridges.length !== 15
  ) {
    return false
  }
  const materials = new Set<Anime25DMouthMaterial>()
  for (const value of profile.silhouettes) {
    if (!value || typeof value !== 'object') return false
    const silhouette = value as Record<string, unknown>
    if (
      !MOUTH_MATERIALS.includes(silhouette.material as Anime25DMouthMaterial) ||
      materials.has(silhouette.material as Anime25DMouthMaterial) ||
      !numberInRange(silhouette.centerX, -canvasWidth, canvasWidth * 2) ||
      !numberInRange(silhouette.centerY, -canvasHeight, canvasHeight * 2) ||
      !numberInRange(silhouette.width, 0.25, canvasWidth) ||
      !numberInRange(silhouette.height, 0.25, canvasHeight) ||
      !numberInRange(silhouette.leftCornerY, -canvasHeight, canvasHeight * 2) ||
      !numberInRange(
        silhouette.rightCornerY,
        -canvasHeight,
        canvasHeight * 2,
      ) ||
      !numberInRange(silhouette.fillRatio, 0, 1) ||
      !numberInRange(silhouette.aperture, 0, 4)
    ) {
      return false
    }
    materials.add(silhouette.material as Anime25DMouthMaterial)
  }
  const pairs = new Set<string>()
  for (const value of profile.bridges) {
    if (!value || typeof value !== 'object') return false
    const bridge = value as Record<string, unknown>
    const first = bridge.first as Anime25DMouthMaterial
    const second = bridge.second as Anime25DMouthMaterial
    if (
      !MOUTH_MATERIALS.includes(first) ||
      !MOUTH_MATERIALS.includes(second) ||
      first === second
    ) {
      return false
    }
    const pair = [first, second].toSorted().join(':')
    if (
      pairs.has(pair) ||
      !numberInRange(bridge.widthScale, 0.75, 1) ||
      !numberInRange(bridge.heightScale, 0.65, 1) ||
      !numberInRange(bridge.neutralization, 0, 1) ||
      !numberInRange(bridge.centerOffsetX, -canvasWidth / 4, canvasWidth / 4) ||
      !numberInRange(bridge.centerOffsetY, -canvasHeight / 4, canvasHeight / 4)
    ) {
      return false
    }
    pairs.add(pair)
  }
  return materials.size === MOUTH_MATERIALS.length && pairs.size === 15
}

function isAnime25DChestProfile(
  value: unknown,
  canvasWidth: number,
  canvasHeight: number,
): value is Anime25DChestProfile {
  if (!value || typeof value !== 'object') return false
  const profile = value as Record<string, unknown>
  const sources: Anime25DChestProfileSource[] = [
    'ai-vision',
    'geometry-fallback',
    'gender-policy',
  ]
  return (
    profile.version === 2 &&
    typeof profile.enabled === 'boolean' &&
    typeof profile.source === 'string' &&
    sources.includes(profile.source as Anime25DChestProfileSource) &&
    numberInRange(profile.centerX, 0, canvasWidth) &&
    numberInRange(profile.centerY, 0, canvasHeight) &&
    numberInRange(profile.radiusX, 1, canvasWidth / 2) &&
    numberInRange(profile.radiusY, 1, canvasHeight / 2) &&
    numberInRange(profile.visibleScale, 0, 1) &&
    numberInRange(profile.motionScale, 0, 1.25) &&
    numberInRange(profile.frequencyScale, 0.75, 1.25) &&
    numberInRange(profile.supportScale, 0, 1) &&
    numberInRange(profile.garmentMotionScale, 0, 1) &&
    numberInRange(profile.confidence, 0, 1)
  )
}

function numberInRange(
  value: unknown,
  minimum: number,
  maximum: number,
): boolean {
  return (
    typeof value === 'number' &&
    Number.isFinite(value) &&
    value >= minimum &&
    value <= maximum
  )
}
