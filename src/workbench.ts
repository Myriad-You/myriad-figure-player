// For authoring tools (rig workbenches), not for pages that play a figure; no stability promise of any kind.
// What an editor previews of an unsaved edit record over a live stage and picks on it (Anime25DStage.previewEdits()
// and pickPackageLayer(); docs/edit-record.md). What a tool reads of a live stage to place and preview pose
// corrections (Anime25DStage.poseStage() and previewPoseCorrections()), the geometry of authoring them (named regions
// on the face and crown, a new patch's reach, the pose it keys on, the driver that previews it, bounds and
// unsaved-change counts), the driver and the motion envelope probes a workbench poses a figure with, and the credits
// (project, licence, copyright) it shows and records in each package.

export type { Anime25DArmBones } from './arm3d/arm3dArm'
export type { Anime25DWornPoint } from './arm3d/arm3dCarry'
export type { Anime25DPartChains } from './clothes/partChains'
export type { Anime25DEditAddition, Anime25DEditMark, Anime25DEditPreview, Anime25DEditRecolor, Anime25DEditTint } from './edit/editPreview'
export { packageLayerOf } from './edit/editPreview'
export type { PoseCorrectionProblem, PoseCorrectionRegion } from './edit/poseAuthoring'
export {
  appendPoseCorrectionPatch,
  clampPoseCorrectionPatch,
  countPoseCorrectionChanges,
  nearestPoseCorrectionRegion,
  newPoseCorrectionPatch,
  POSE_CORRECTION_REGIONS,
  poseCorrectionCorner,
  poseCorrectionPreviewDriver,
  poseCorrectionRegionPoint,
  poseCorrectionTransitionDriver,
} from './edit/poseAuthoring'
export type { PoseCorrectionAtlas, PoseCorrectionPlayerLayer, PoseCorrectionStageLayer, PoseCorrectionStagePick, PoseCorrectionStageSource, PoseCorrectionSurface } from './edit/poseCorrectionStage'
export {
  clientDeltaToPoseCorrection,
  pickPoseCorrectionAtClient,
  poseCorrectionStageRect,
  projectPoseCorrectionToClient,
} from './edit/poseCorrectionStage'
export type { PoseCorrection, PoseCorrectionAxis, PoseCorrectionAxisV7, PoseCorrectionDriver, PoseCorrectionV7 } from './head/poseCorrections'
export { isPoseCorrections, isPoseCorrectionsV7, poseCorrectionsFromV7, poseCorrectionsToV7 } from './head/poseCorrections'
export { WORKBENCH_DRIVER } from './motion/driver'
export type { Anime25DMotionEnvelopeProbeId } from './motion/motionEnvelope'
export { ANIME25D_MOTION_ENVELOPE_PROBES } from './motion/motionEnvelope'
export { ANIME25D_COPYRIGHT, ANIME25D_LICENSE, ANIME25D_PROJECT_NAME, ANIME25D_PROJECT_URL, CREDITED_AUTHORS } from './package/credit'
export type { FigureFrameClip, FigureFrameOptions, FigureFramesIndex } from './pose/frameRecorder'
export { checkFrameClips, FIGURE_FRAME_CLIPS, recordFigureFrames } from './pose/frameRecorder'
