import Foundation

/// What a host steps beside her scene each step, as the reference does in its own drawing (bodyFrames.ts stepPosture,
/// stage.rs `step`): her head's shell coming in, her torso following her head's turn and her sway, her body lifting and
/// pitching with her look, and her body's answer to a gesture arm she raised (`RigGestureCarry`).
///
/// One `step` a step, before `RigSceneMotion.step`, with her driver as composed; it gives the scene's input whole:
///
///     var posture = RigBodyPosture()
///     let input = posture.step(driver, scene: scene, time: t, elapsed: dt)
///     try scene.step(input, elapsed: dt)
///     let frame = try scene.present(physical: input, visible: .init(driver: input.driver, ...))
///
/// It keeps what a host would otherwise have to get right by itself:
/// - the order: the shell first, then her torso, then her posture, all before the scene's own step;
/// - her torso and posture follow `driver` as given, without her answer to a raised arm, which only the input's driver
///   carries (the reference takes the answer off before it steps them and puts it back after);
/// - her posture breathes with the weight the scene's breath comes to this step (`RigPhysicalMotion.breath(after:elapsed:)`);
/// - a turn of her torso asked for (`torsoTurn`) is not followed back from her head, and takes her torso by its share of
///   `directedAuthority`.
public struct RigBodyPosture: Sendable {
    /// Whether her body answers a gesture arm she raised; off, the input's driver is `driver` as given.
    public var answersGestures = true
    /// How far her head's shell has come in, 0 to 1: all of it an eighth of a second in.
    public private(set) var shellActivation = 0.0
    public private(set) var carry = RigGestureCarry()
    public private(set) var torso = RigTorso.YawState()
    public private(set) var motion = RigBodyLift.Motion()
    public init() {}

    /// One step of `elapsed` seconds, to `time`, of her driver as composed (`driver`, without her answer to a raised
    /// arm), for `scene` as it is before this step. `directedAuthority`: how much of each of her body's controls is
    /// asked for (as `RigPhysicalMotion.Input` has it); her torso turns by its `torsoTurn` share. The input it gives is
    /// for `scene.step` and `scene.present`; its driver carries her answer to the arms the scene has raised.
    public mutating func step(_ driver: RigDriver, scene: RigSceneMotion, time: Double, elapsed: Double, directedAuthority: [RigDriver.Key: Double] = [:]) -> RigPhysicalMotion.Input {
        var carried = driver
        if answersGestures { carry.step(&carried, elapsed: elapsed, raised: scene.raisedGestures) }
        shellActivation = min(1, shellActivation + elapsed * 8)
        // Her head's own turn: what it took from a turn of her torso asked for is not followed back; that turn is her
        // torso's, as much as it is asked for.
        let rotation = torso.step(angleX: driver.angleX - driver.torsoTurn * scene.headRidesBody, body: driver.body, deltaSeconds: elapsed,
                                  yawFollowScale: RigTorso.yawFollow(scene.secondary.torsoProfile, bodyYaw: driver.bodyYaw),
                                  directedTurn: driver.torsoTurn, directedShare: directedAuthority[.torsoTurn] ?? 0, figure: scene.secondary.figure != nil)
        motion.stepAutomatic(current: driver, time: time, elapsed: elapsed, breathWeight: scene.physics.breath(after: driver, elapsed: elapsed))
        return RigPhysicalMotion.Input(driver: carried, time: time, shellActivation: shellActivation, torsoRotation: rotation, bodyPosture: motion,
                                       directedAuthority: directedAuthority)
    }
}
