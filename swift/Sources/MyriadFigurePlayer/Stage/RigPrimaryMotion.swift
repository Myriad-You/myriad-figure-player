import Foundation

/// player.ts prepareHeadDeformationFrame: the same primary pose feeds physics and visible vertices. `recruited`: the
/// body's own pitch with the head's nod (bodyFrames.ts `bodyPitchResponse`), of it the share not directed.
public enum RigPrimaryMotion {
    public static func prepare(_ frame: inout RigSecondaryDeformation.Frame, driver e: RigDriver, time: Double,
                               shellActivation: Double, torsoRotation: RigTorso.Rotation,
                               stylized: RigStylizedSample? = nil, stylizedHeadShare: Double = 1, breathWeight: Double = 1, recruited: Double = 0) {
        frame.expression = e.secondaryMotionInput
        // As much of the breath as `breathing` lets through (bodyFrames.ts `breathWeight`).
        let breath = 0.5 + RigChestPhysics.breathResidual(time) * breathWeight, breathHead = 0.5 + 0.5 * sin((time * .pi * 2) / 3.4 - 0.6) * breathWeight
        // bodyFrames.ts:447 (9619330da): about 24° at a full directed tilt.
        let roll = RigBodyPose.headRoll(e.angleZ)
        frame.headAngleY = e.angleY; frame.headRoll = roll; frame.headRotationCosine = cos(roll); frame.headRotationSine = sin(roll)
        frame.bodyBreathOffset = breath * 2; frame.headBreathOffset = breathHead * 1.6
        frame.specialHeadOffset = stylized.map { ($0.maniacHeadPulse * 80 + $0.sillyHeadPulse * 8 + $0.lovestruckHeadPulse * 5) * stylizedHeadShare * frame.faceScale } ?? 0
        frame.breath = breath; frame.shellBlend = frame.shellProfile.blend * shellActivation; frame.shellActivation = shellActivation
        // A figure turns on the whole cylinder (playbackBodyKeys); a bust's shell is a partial guess (bodyFrames.ts:461, 1196e1684).
        frame.torsoShellBlend = frame.shellProfile.enabled && frame.torsoProfile.enabled ? (frame.figure != nil ? shellActivation : frame.shellBlend * frame.torsoProfile.blend) : 0
        frame.torsoShellRotation = torsoRotation
        // How far through its keyed turn the body is (bodyFrames.ts, 8a73bdb5d: the head keeps its own turn keys).
        if let share = frame.bodyKeyShare { frame.bodyTurn = RigBodyTurnKeyforms.amount(torsoRotation,activation: shellActivation,share: share) }
        frame.torsoNeckOffsetX = RigTorso.neckOffsetX(frame.neckPivotX,profile: frame.torsoProfile,rotation: torsoRotation,blend: frame.torsoShellBlend)
        frame.shellRotation = .init(angleX: e.angleX,angleY: e.angleY)
        frame.headTurn?.update(angleX: e.angleX,angleY: e.angleY,profile: frame.shellProfile,shellActivation: shellActivation)
        // With bones, they sway the figure as each layer's own deformation ends (bodyFrames.ts:471, e235667a5), and lean it
        // in depth: as directed, and a little as its head nods (`recruited`: looking down, in), the way its torso's turn
        // has it facing; and its directed turn is asked of what comes after it (bodyFrames.ts:385).
        frame.figure?.step(body: e.body,stance: frame.standing,bodyPitch: e.bodyPitch,recruited: -recruited,rotation: torsoRotation,blend: frame.torsoShellBlend,directedTurn: e.torsoTurn)
        let lean = frame.figure == nil ? e.body * 0.05 : 0
        frame.bodyRotationCosine = cos(lean); frame.bodyRotationSine = sin(lean)
    }
}
