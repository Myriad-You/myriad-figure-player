// The public surface of this package: an Anime25DStage on a canvas draws a package (Anime25DPlayback; of any version
// it reads, an Anime25DPlaybackDocument, the format in docs/format.md), and an
// Anime25DDriving writes the driver values it draws (Anime25DStageShared: `current`, starting from IDENTITY_DRIVER,
// with a new Anime25DClosedEyePresentation and Anime25DIrisRebound). Anime25DBasicDriving is a driving with no performance:
// idle sway, blinks and easing toward a target; FigurePlayer is a stage moved by it. A drawn frame is an
// Anime25DPose: poseToJSON and poseFromJSON write and read it, blendPoses gives frames between two. What authoring
// tools read of a stage is in ./workbench. Everything else under src/ is internal.
// The types here are those a host names to use these; the package format's and the manifest's parts are in
// ./internals. Unstable: names and shapes here may change in any release before 1.0.

export type { Anime25DArmAim } from './arm3d/arm3dReach'
export type { Anime25DArmSide } from './arms/armVariantPresenter'
export type { Anime25DBodyLiftAnchors } from './body/bodyLift'
export { bodyLiftLimit } from './body/bodyLift'
export { Anime25DClosedEyePresentation } from './face/closedEyePresentation'
export { Anime25DIrisRebound } from './face/irisRebound'
export type { Anime25DStickerFaceMotion } from './face/stickerFaceMotion'
export type { FigureLight, FigureLightColor, FigureLightPreset, ResolvedFigureLight } from './light/light'
export { FIGURE_LIGHT_PRESETS, resolveFigureLight } from './light/light'
export type { FigureLightAtlasLayer } from './light/lightAtlas'
export { makeFigureLightAtlas } from './light/lightAtlas'
export type { Anime25DBasicFigure } from './motion/basicDriving'
export { Anime25DBasicDriving, measureAnime25DBasicFigure } from './motion/basicDriving'
export type { Anime25DDriver } from './motion/driver'
export { IDENTITY_DRIVER } from './motion/driver'
export type {
  Anime25DBodyDriving,
  Anime25DBoundBody,
  Anime25DDirectedBodyControl,
  Anime25DDriving,
  Anime25DFrameSample,
} from './motion/driving'
export type { Anime25DMotionEnvelopeProfile } from './motion/motionEnvelope'
export type { FigureErrorCode, FigureErrorParams } from './package/errors'
export { FIGURE_ERROR_TEXT, FigureError, isFigureErrorCode } from './package/errors'
export { sameLiveFaceRuntime } from './package/manifest/manifestValidation'
export type { Anime25DPlaybackVersion } from './package/packageFormat'
export { ANIME25D_PLAYBACK_VERSIONS_READ, readAnime25DPlayback, writeAnime25DPlayback } from './package/packageFormat'
export type { Anime25DPiece, Anime25DPieceAccent, Anime25DPieceMask, Anime25DPieceMotion, Anime25DPieceRegion, Anime25DPieceTable, Anime25DPlayback, Anime25DPlaybackDocument, Anime25DPlaybackV7, Anime25DPlaybackV8 } from './package/types'
export { isAnime25DPlayback } from './package/types'
export { FigurePlayer } from './player/player'
export type { Anime25DDebugSnapshot } from './player/playerDebug'
export type { Anime25DInspection, Anime25DLayerView, Anime25DPoint } from './player/playerInspection'
export type { Anime25DTouchMeshHit } from './player/touchHitTest'
export type { Anime25DTouchRegion, VisibleTouchHit } from './player/touchVisibility'
export type { Anime25DPose } from './pose/pose'
export { blendPoses, POSE_VERSION, poseFromJSON, poseToJSON } from './pose/pose'
export type { Anime25DStageShared } from './stage/stage'
export { Anime25DStage } from './stage/stage'
