import Foundation

/// What a host steps beside her scene each step, as the reference does in its own drawing (bodyFrames.ts stepPosture,
/// stage.rs `step`): her head's shell coming in, her torso following her head's turn and her sway, her body lifting and
/// pitching with her look, and her body's answer to a gesture arm she raised (`RigGestureCarry`).
///
/// One `step` a step, before `RigSceneMotion.step`, with her driver; it gives the scene's input with all of these in it:
///
///     var posture = RigBodyPosture()
///     var input = posture.step(driver, scene: scene, time: t, elapsed: dt)
///     input.jawEmphasis = ...   // what is not hers to give: the jaw's emphasis, the stylized sample and its head share
///     try scene.step(input, elapsed: dt)
///     let frame = try scene.present(physical: input, visible: .init(driver: input.driver, ...))
///
/// It keeps what a host would otherwise have to get right by itself:
/// - the order: the shell first, then her torso, then her posture, all before the scene's own step;
/// - her torso and posture follow her pose as composed (`followed`), without her answer to a raised arm, which only the
///   input's driver carries (the reference takes the answer off before it steps them and puts it back after);
/// - her posture breathes with the weight the scene's breath comes to this step (`RigPhysicalMotion.breath(after:elapsed:)`);
/// - a turn of her torso asked for (`torsoTurn`) is not followed back from her head, and is hers in full; its share of
///   `directedAuthority` is how much of her torso's own following it takes the place of (none without it: given a
///   `torsoTurn`, give its share too, or her torso both follows her head and turns as asked).
public struct RigBodyPosture: Sendable {
    /// Whether her body answers a gesture arm she raised; off, the input's driver is `driver` as given, and her answer
    /// starts again from rest when it is turned back on.
    public var answersGestures = true
    /// How far her head's shell has come in, 0 to 1: all of it an eighth of a second in.
    public private(set) var shellActivation = 0.0
    /// Her torso's turn, as it follows her head and her sway.
    public private(set) var torso = RigTorso.YawState()
    /// Her body's lift and pitch, as they follow her look (the input's `bodyPosture`).
    public private(set) var motion = RigBodyLift.Motion()
    private var carry = RigGestureCarry()
    /// At rest: no shell yet, her torso and body straight, no answer to an arm.
    public init() {}

    /// For a package taken in place of hers (`RigFigurePlayer.replace`, or a host's own `RigSceneMotion.bind`): her body's
    /// lift and pitch start from rest on it, as the web's are measured anew with it (bodyBinding.ts `measureBodyLayers`);
    /// her head's shell, her torso's turn and her answer to a raised arm go on as they were.
    public mutating func rebind() { motion = RigBodyLift.Motion() }

    /// One step of `elapsed` seconds, to `time`, for `scene` as it is before this step.
    ///
    /// `driver`: her pose for the scene to draw her from, without her answer to a raised arm (after the host's pose
    /// inertia, if it has one, `RigPoseInertia`). `followed`: her pose as composed, before that inertia, for her torso and
    /// posture to follow (bodyFrames.ts stepPosture, stage.rs `followed`); without it, `driver`. The two are to agree on
    /// her flags (`breathing`, `idle`, `talk`, `singing`): her breath is the scene's, from `driver`, and her lift's from
    /// `followed`. `directedAuthority`: how
    /// much of each of her body's controls is asked for, as `RigPhysicalMotion.Input` has it. The input it gives is for
    /// `scene.step` and `scene.present`: its driver is `driver` with her answer to the arms the scene has raised; its jaw
    /// emphasis and stylized sample are left for the host to set.
    public mutating func step(_ driver: RigDriver, followed: RigDriver? = nil, scene: RigSceneMotion, time: Double, elapsed: Double, directedAuthority: [RigDriver.Key: Double] = [:]) -> RigPhysicalMotion.Input {
        let own = followed ?? driver
        var carried = driver
        if answersGestures { carry.step(&carried, elapsed: elapsed, raised: scene.raisedGestures) } else { carry = RigGestureCarry() }
        shellActivation = min(1, shellActivation + elapsed * 8)
        // Her head's own turn: what it took from a turn of her torso asked for is not followed back; that turn is her
        // torso's, all of it, in place of its own following by its share.
        let rotation = torso.step(angleX: own.angleX - own.torsoTurn * scene.headRidesBody, body: own.body, deltaSeconds: elapsed,
                                  yawFollowScale: RigTorso.yawFollow(scene.secondary.torsoProfile, bodyYaw: own.bodyYaw),
                                  directedTurn: own.torsoTurn, directedShare: directedAuthority[.torsoTurn] ?? 0, figure: scene.secondary.figure != nil)
        motion.stepAutomatic(current: own, time: time, elapsed: elapsed, breathWeight: scene.physics.breath(after: driver, elapsed: elapsed))
        return RigPhysicalMotion.Input(driver: carried, time: time, shellActivation: shellActivation, torsoRotation: rotation, bodyPosture: motion,
                                       directedAuthority: directedAuthority)
    }
}
