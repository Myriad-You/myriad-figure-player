import Foundation

/// player.ts `FigurePlayer` without its canvas: her scene moved on its own by a driving (the basic one unless another is
/// given). Each tick the seconds since the last are caught up on at most a quarter second, in even substeps of at most
/// 50 ms (`RigFrameClock`, stage.ts `tick`); each substep her driving writes her driver (with her closed-eye drawings
/// and her irises), her head and body follow it with their weight (`RigPoseInertia`), her posture and her body's answer
/// to a raised hand are stepped (`RigBodyPosture`) and the scene steps; then the frame is presented once, for
/// `RigSceneRenderer.encode`.
public struct RigFigurePlayer<Driving: RigDriving> {
    public private(set) var scene: RigSceneMotion
    public var driving: Driving
    public private(set) var posture = RigBodyPosture()
    private var inertia = RigPoseInertia()
    private var clock = RigFrameClock()
    /// The thinking sticker, eased to what the driving shows of it (stage.ts `spinnerSticker`).
    private var thinking = RigThinkingSticker()
    /// The frame last presented, and her driver as it was drawn; none before one, nor on a package just taken.
    /// Held apart from her: a frame is large, and she is copied often.
    private var drawn: RigDrawnFrame?
    /// The loop asked for (`setLoop`), seconds; 0 for none.
    private var loopSeconds = 0.0
    /// The seconds she has moved through, which her driver is written for (`animationTime`).
    public var time: Double { clock.time }
    /// The body controls a driving may direct.
    static var directed: [RigDriver.Key] { [.torsoTurn, .bodyLift, .bodyPitch, .armRaiseL, .armRaiseR, .armSwingL, .armSwingR] }

    /// Her scene, `driving` measured and bound to it.
    public init(bindings: RigSceneBindings, outfit: RigMotionEnvelope.Outfit? = nil, driving: Driving) throws {
        scene = try RigSceneMotion(bindings: bindings, outfit: outfit)
        self.driving = driving
        bindDriving()
    }

    /// Takes the package `bindings` (with its `outfit`) in place of hers (player.ts `replaceLivePackage`): how she is
    /// driven (her driving and its driver, her blinks, her clock, the thinking sticker), her head and body's weight,
    /// her head's shell, her torso's turn, her body's lift and pitch and her answer to a raised arm go on as they were
    /// (`RigBodyPosture`, which holds nothing of a package), and so does what her scene keeps (`RigSceneMotion.bind`);
    /// the rest of her starts at rest on the next package, as the web's does. Made before anything of hers is touched: if
    /// it throws, she is left as she was.
    public mutating func replace(bindings: RigSceneBindings, outfit: RigMotionEnvelope.Outfit? = nil) throws {
        try scene.bind(bindings, outfit: outfit)
        drawn = nil
        bindDriving()
    }

    /// `replace` with a read package, its outfit its manifest's.
    public mutating func replace(asset: RigPreviewAsset) throws {
        try replace(bindings: try asset.prepareSceneBindings(), outfit: asset.outfit)
    }

    /// Her driving measured and bound to her scene, then told what of her it can move (playerSwap.ts `measurePackage`,
    /// `measureCapabilities`): her torso as a volume, and a bust's arms swung as modelled meshes when her outfit lets them
    /// move.
    private mutating func bindDriving() {
        driving.bind(driving.measure(scene.document), profile: scene.profile, layers: scene.document.features)
        let document = scene.document, shell = document.shellProfile
        let arms = scene.profile.rigidArm.limit > 0 && document.anchors.groundY == nil
            ? scene.bindings.layers.compactMap { layer -> String? in
                let b = layer.local.secondary
                return b.arm != nil && b.armMesh != nil && (b.handwearSide == "L" || b.handwearSide == "R") ? b.handwearSide : nil
            } : []
        let body = RigBoundBody(torsoVolume: shell.enabled && shell.blend > 0 && (shell.torso.map { $0.enabled && $0.blend > 0 } ?? false), arms: arms)
        driving.bindCapabilities(driving.measureCapabilities(document, body: body))
    }

    /// A read package moved by `driving`, her outfit (its manifest's `outfitProfile`) holding her in as the web's player
    /// has it.
    public init(asset: RigPreviewAsset, driving: Driving) throws {
        try self.init(bindings: try asset.prepareSceneBindings(), outfit: asset.outfit, driving: driving)
    }

    /// Whether her body answers her gesture arms (`RigBodyPosture.answersGestures`): on at first.
    public var answersGestures: Bool {
        get { posture.answersGestures }
        set { posture.answersGestures = newValue }
    }

    /// Moves her on by `delta` seconds (at least a millisecond; a quarter second at most is caught up on, the rest let
    /// go) and presents the frame to draw.
    public mutating func tick(_ delta: Double) throws -> RigSceneMotion.Frame {
        try tick(delta) { _, _, _ in }
    }

    /// `tick`, `each` shown her after each substep with its length and the time it ended at (`time` is the tick's end).
    mutating func tick(_ delta: Double, each: (Self, Double, Double) throws -> Void) throws -> RigSceneMotion.Frame {
        let frame = clock.advance(delta)
        var input: RigPhysicalMotion.Input?
        for time in frame.substepTimes {
            input = try substep(elapsed: frame.stepSeconds, time: time)
            try each(self, frame.stepSeconds, time)
        }
        let last = input!
        var presented = try scene.present(physical: last, visible: .init(driver: last.driver, time: last.time, sillyMouthShare: driving.stickerMouthShare,
                                                                          stylized: driving.stickerFaceMotion, irisRebound: driving.irisRebound, closedEyes: driving.closedEyes))
        // Over the top right of her face, where her head carries it (stage.ts `frameNow`).
        let anchors = scene.document.anchors
        presented.thinkingSticker = thinking.sample(time: last.time, face: anchors.face, angleX: last.driver.angleX, frame: scene.secondary,
                                                    bodyPivot: SIMD2(anchors.bodyPivot.x, anchors.bodyPivot.y))
        // Drawn, then the tick's frame told (stage.ts `draw`, then `frame`): untimed here, so only a late one.
        driving.drawn()
        if frame.dropped { driving.frame(dropped: true, cpuMs: nil) }
        drawn = RigDrawnFrame(presented, last.driver)
        return presented
    }

    /// Her last frame as a pose (player.ts `getPose`): plain data any of the three players draws again on the same package
    /// (`poseFrame`), kept as JSON with `FigurePose.json`. Nil before a frame of hers.
    public func getPose() -> FigurePose? { drawn.flatMap { scene.pose($0.frame, driver: $0.driver, time: time) } }

    /// The frame that draws `pose`, for `RigSceneRenderer.encode` in place of a tick's (player.ts `renderPose`); nil if it
    /// is not of this package. She is not moved by it: the next `tick` goes on from where she was. Her glints are no part
    /// of a pose, and a touch is told by a tick's frame.
    public func poseFrame(_ pose: FigurePose) -> RigSceneMotion.Frame? { scene.frame(of: pose) }

    /// Makes her, held in a pose, come round whole in `seconds`, for a recording that is to loop: the sway of a modelled
    /// arm held up, its wave, and the breeze in her hair and clothes each run at the rate nearest their own that goes a
    /// whole number of times into it; nil, as at first, lets each run at its own (player.ts `setLoop`). Her breath comes
    /// round every 3.4 s: ask for a whole number of those, and before what is recorded, for her hand and the breeze jump
    /// to where the new rates have them. Her idle sway, her crying, her thinking sticker and a light's atmosphere
    /// keep their own rates.
    public mutating func setLoop(_ seconds: Double?) { loopSeconds = RigLoopRate.length(seconds) }

    /// Puts `side`'s hand where `aim` says until told otherwise (`RigSceneMotion.aimArm`); nil lets it follow the driver.
    public mutating func aimArm(_ side: RigArmChoreography.Side, _ aim: RigArmAim?) { scene.aimArm(side, aim) }

    /// One substep (stage.ts `smoothDriver`): her driving, her head and body carried after it with their weight (on a
    /// copy, so the driving goes on from its own), her posture and her answer to a raised hand, and the scene's step.
    private mutating func substep(elapsed dt: Double, time: Double) throws -> RigPhysicalMotion.Input {
        // The thinking sticker follows what the driving showed of it before this step.
        thinking.update(time: time, target: driving.spinnerLevel)
        driving.step(elapsed: dt, time: time)
        var carried = driving.current
        inertia.step(&carried, elapsed: dt, leans: scene.leans)
        var authority: [RigDriver.Key: Double] = [:]
        for key in Self.directed {
            let weight = driving.directedBodyWeight(key)
            if weight != 0 { authority[key] = weight }
        }
        var input = posture.step(carried, followed: driving.current, scene: scene, time: time, elapsed: dt, directedAuthority: authority)
        input.jawEmphasis = driving.jawBoost
        input.loopSeconds = loopSeconds
        input.stylized = driving.stickerFaceMotion
        input.stylizedHeadShare = driving.stickerFaceHeadShare
        try scene.step(input, elapsed: dt)
        return input
    }
}

extension RigFigurePlayer where Driving == RigBasicDriving {
    /// Her scene moved by the basic driving, whose blinks `random` decides (each call a chance, 0 to 1).
    public init(bindings: RigSceneBindings, outfit: RigMotionEnvelope.Outfit? = nil, random: @escaping @Sendable () -> Double = { Double.random(in: 0..<1) }) throws {
        try self.init(bindings: bindings, outfit: outfit, driving: RigBasicDriving(random: random))
    }

    /// A read package moved by the basic driving, her outfit (its manifest's `outfitProfile`) holding her in.
    public init(asset: RigPreviewAsset, random: @escaping @Sendable () -> Double = { Double.random(in: 0..<1) }) throws {
        try self.init(asset: asset, driving: RigBasicDriving(random: random))
    }

    /// Asks for some of the driver's values by their `docs/driver.json` names, each bounded to its range: she eases there.
    public mutating func set(_ patch: [String: JSONValue]) { driving.set(patch) }

    /// What has been asked for, not what is drawn now (`driving.current`).
    public var asked: RigDriver { driving.target }

    /// The pointer over the canvas, −1…1 across and down it; followed while `followPointer` (`mouse`) is on.
    public mutating func setPointer(x: Double, y: Double, inside: Bool) { driving.setPointer(x: x, y: y, inside: inside) }

    /// Blinks now, then goes on blinking at her own pace.
    public mutating func blinkNow() { driving.blinkNow(time: time) }
}

extension RigFigurePlayer: Sendable where Driving: Sendable {}

/// A frame as it was presented, and the driver it was drawn with.
private final class RigDrawnFrame: Sendable {
    let frame: RigSceneMotion.Frame
    let driver: RigDriver
    init(_ frame: RigSceneMotion.Frame, _ driver: RigDriver) { (self.frame, self.driver) = (frame, driver) }
}
