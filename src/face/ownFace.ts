import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DPlayback, Anime25DPlaybackLayer } from '../package/types'
import type { Anime25DOpacityFrame, MouthMorphState } from './mouthRuntime'
import type { OwnEyeBinding, OwnEyePart } from './ownEye'
import type { OwnMouthBinding, OwnMouthPart } from './ownMouth'
import { drawingOf } from '../package/drawing'
import { resolveAnime25DFaceFrame } from './faceFrame'
import { covered } from './mouthRuntime'
import { smoothstep } from './ownCurve'
import { bindOwnEye, deformOwnEyePoint, poseOwnEye } from './ownEye'
import { bindOwnMouth, deformOwnMouthPoint, ownMouthFull, poseOwnMouth, readOwnMouth } from './ownMouth'

/** Which part of the figure's own face a layer draws. */
export type OwnFacePart =
  | { eye: 'L' | 'R', part: OwnEyePart }
  | { mouth: OwnMouthPart }

/** A package's own face (docs/format.md §5.15.3), and how it is this frame. */
export interface OwnFaceBinding {
  eyes: { L: OwnEyeBinding | null, R: OwnEyeBinding | null }
  mouth: OwnMouthBinding | null
  /** The part each layer draws, by the layer's name. */
  parts: ReadonlyMap<string, OwnFacePart>
  /** The expressions the package has another mouth for, which the own one gives way to. */
  others: { maniac: boolean, cry: boolean }
  mouthAt: { cx: number, cy: number }
}

/** The part each layer of the own face draws; empty without one. */
export function ownFaceParts(playback: Readonly<Anime25DPlayback>): Map<string, OwnFacePart> {
  const parts = new Map<string, OwnFacePart>()
  const face = drawingOf(playback)?.ownFace
  if (!face) return parts
  for (const side of ['L', 'R'] as const) {
    const eye = face.eyes?.[side]
    if (!eye || !playback.anchors[`eye${side}`]) continue
    for (const part of ['lash', 'white', 'shut', 'smile'] as const) {
      for (const name of eye[part] ?? []) parts.set(name, { eye: side, part })
    }
  }
  const { mouth } = face
  if (mouth) {
    for (const name of mouth.closed) parts.set(name, { mouth: 'closed' })
    for (const part of ['fill', 'line', 'tongue', 'teeth'] as const) parts.set(mouth[part], { mouth: part })
  }
  return parts
}

export function bindOwnFace(playback: Readonly<Anime25DPlayback>): OwnFaceBinding | null {
  const face = drawingOf(playback)?.ownFace
  if (!face) return null
  const { anchors } = playback
  const eye = (side: 'L' | 'R') => {
    const own = face.eyes?.[side]
    const anchor = anchors[`eye${side}`]
    return own && anchor ? bindOwnEye(own, side, anchor) : null
  }
  const has = (fade: Anime25DPlaybackLayer['fade']) => playback.layers.some(layer => layer.fade === fade)
  return {
    eyes: { L: eye('L'), R: eye('R') },
    mouth: face.mouth ? bindOwnMouth(face.mouth, resolveAnime25DFaceFrame(anchors)) : null,
    parts: ownFaceParts(playback),
    others: { maniac: has('mouthManiac'), cry: has('mouthCry') },
    mouthAt: { cx: anchors.mouth.cx, cy: anchors.mouth.cy },
  }
}

export interface OwnFaceInput {
  driver: Readonly<Anime25DDriver>
  morph: MouthMorphState
  opacity: Readonly<Anime25DOpacityFrame>
  jawDrop: number
  time: number
  anchors: Anime25DPlayback['anchors']
}

/** Takes the driver's face for this frame; `morph` then holds a laughing mouth's place and size. */
export function poseOwnFace(own: OwnFaceBinding, input: Readonly<OwnFaceInput>): void {
  const { driver, opacity, anchors } = input
  for (const eye of [own.eyes.L, own.eyes.R]) {
    if (eye) poseOwnEye(eye, driver, anchors.faceScale)
  }
  if (!own.mouth) return
  poseOwnMouth(own.mouth, {
    driver,
    morph: input.morph,
    maniac: own.others.maniac ? 0 : opacity.maniac,
    cry: own.others.cry ? 0 : smoothstep(driver.eyeCry) * (1 - opacity.dizzy),
    jawDrop: input.jawDrop,
    time: input.time,
    anchors,
  })
  readOwnMouth(own.mouth, input.morph, ownMouthFull(driver) * (own.others.maniac ? 1 - opacity.maniac : 1))
}

/** How much of one of its layers shows; `frame` says what other drawings have taken the eyes or the mouth. */
export function ownFaceOpacity(own: Readonly<OwnFaceBinding>, part: Readonly<OwnFacePart>, frame: Readonly<Anime25DOpacityFrame>): number {
  if ('eye' in part) {
    const eye = own.eyes[part.eye]
    return eye ? eye.now.opacity[part.part] * (1 - frame.dizzy) * (1 - frame.squeeze) * (1 - frame.cry) * (1 - frame.silly) : 0
  }
  if (!own.mouth) return 0
  const { now } = own.mouth
  return (part.mouth === 'closed' ? now.closedShown : now.openShown) * covered(frame.sillyMouth) *
    (own.others.cry ? covered(frame.mouthCry) : 1) * (own.others.maniac ? covered(frame.maniac) : 1)
}

/** Whether anything of a layer moves this frame: a speaking face's eyes mostly lie as they are drawn. */
export function ownFaceMoves(own: Readonly<OwnFaceBinding>, part: Readonly<OwnFacePart>): boolean {
  return !('eye' in part) || (part.part !== 'lash' && part.part !== 'white') || !own.eyes[part.eye]?.now.asDrawn
}

/** Moves a point of one of its layers from rest to where the face has it this frame, before the head's own turn. */
export function deformOwnFacePoint(own: Readonly<OwnFaceBinding>, part: Readonly<OwnFacePart>, point: { x: number, y: number }): void {
  if ('eye' in part) {
    const eye = own.eyes[part.eye]
    if (eye) deformOwnEyePoint(eye, part.part, point)
  } else if (own.mouth) { deformOwnMouthPoint(own.mouth, part.mouth, point, own.mouthAt)
}
}
