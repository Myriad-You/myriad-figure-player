import FigureJSONValue
import Foundation
import Testing
@testable import MyriadFigurePlayer

// Her drawn gesture arms as the TypeScript player raises them (armVariantPresenter.test.ts, run here on the same
// figures), and her body's answer to them against the TypeScript player's own (rust/fixtures/arm3d-oracle.json `carry`).

private let rise = RigGestureArms.riseSeconds

private func source(_ role: String, side: String, variant: JSONValue? = nil) throws -> RigPlaybackDocument.Layer {
    var fields: [String: JSONValue] = ["name": .string(role), "role": .string(role), "group": .string("body"), "side": .string(side), "fade": .null, "phys": .null,
                                       "x": .number(0), "y": .number(0), "w": .number(1), "h": .number(1), "depth": .number(1), "strands": .array([]),
                                       "atlas": .object(["x": .number(0), "y": .number(0), "w": .number(1), "h": .number(1)])]
    if let variant { fields["armVariant"] = variant; fields["fade"] = .string("armVariant") }
    return try JSONDecoder().decode(RigPlaybackDocument.Layer.self, from: JSONEncoder().encode(JSONValue.object(fields)))
}
private func points(_ xy: [Float]) -> [SIMD2<Float>] { stride(from: 0, to: xy.count, by: 2).map { SIMD2(xy[$0], xy[$0 + 1]) } }
private func variant(_ gesture: String, _ lift: String) -> JSONValue { .object(["gesture": .string(gesture), "lift": .string(lift)]) }

/// The portrait's left arm hangs from a shoulder at (300, 600) to y = 1000; a wave raised clear of her, a hand on her chest.
private func arm() throws -> (RigPlaybackDocument.Layer, [SIMD2<Float>]) { (try source("handwear", side: "L"), points([290, 600, 310, 600, 300, 1000])) }
private func wave() throws -> (RigPlaybackDocument.Layer, [SIMD2<Float>]) { (try source("arm-variant", side: "L", variant: variant("wave", "whole")), points([250, 300, 350, 300, 300, 800])) }
private func chest() throws -> (RigPlaybackDocument.Layer, [SIMD2<Float>]) { (try source("arm-variant", side: "L", variant: variant("chest", "shoulder")), points([300, 600, 500, 800])) }

/// Her layers on a canvas 1000 tall, and one frame as the player runs it: the face writes opacity, the gesture arms
/// after it; then the lift. Each layer's opacity and vertices, by its place.
private struct Figure {
    let layers: [(id: Int, source: RigPlaybackDocument.Layer, rest: [SIMD2<Float>])]
    var arms: RigGestureArms
    init(_ layers: [(RigPlaybackDocument.Layer, [SIMD2<Float>])]) {
        self.layers = layers.enumerated().map { ($0.offset, $0.element.0, $0.element.1) }
        arms = RigGestureArms(layers: self.layers, canvasHeight: 1000)
    }
    /// Also the layers whose vertices moved this frame.
    mutating func frame(_ t: Double) -> (opacity: [Double], y: [[Float]], moved: Set<Int>) {
        var opacities = Dictionary(uniqueKeysWithValues: layers.map { ($0.id, $0.source.fade == "armVariant" ? 0.0 : 1) })
        arms.applyOpacity(time: t, &opacities)
        let lifts = arms.lifts(time: t)
        return (layers.map { opacities[$0.id]! }, layers.map { l in lifts[l.id].map { RigGestureArms.lifted(l.rest, by: $0) }.map { $0.map(\.y) } ?? l.rest.map(\.y) },
                Set(lifts.keys))
    }
}

@Test func raisingBringsTheArmUpFromBelowThePortraitArmStaysUnderItUntilHalfway() throws {
    var f = Figure([try arm(), try wave()])
    #expect(f.arms.raisable == [["wave"], []])
    var now = f.frame(0)
    #expect(now.opacity == [1, 0])
    f.arms.request(side: 0, "wave")
    now = f.frame(1)
    // Opaque at once, a full drop below: 35% of the way from its top (300) to the floor.
    #expect(now.opacity == [1, 1])
    #expect(now.y[1][0] == Float(300 + 0.35 * 700))
    #expect(f.arms.raised == ["wave", nil])
    #expect(f.frame(1 + rise * 0.4).opacity[0] == 1)
    let fading = f.frame(1 + rise * 0.75).opacity[0]
    #expect(fading > 0.4 && fading < 0.6)
    now = f.frame(1 + rise)
    #expect(now.opacity[0] == 0 && now.y[1][0] == 300)
    // Moved to where it is held that frame, and then left alone.
    #expect(now.moved == [1])
    #expect(f.frame(2).moved.isEmpty)
    #expect(f.frame(5).opacity == [0, 1])
}

@Test func loweringIsTheRisePlayedBackwardsAndEndsHiddenAtRest() throws {
    var f = Figure([try arm(), try wave()])
    f.arms.request(side: 0, "wave")
    _ = f.frame(0); _ = f.frame(1)
    f.arms.request(side: 0, nil)
    #expect(f.frame(2).opacity == [0, 1])
    #expect(f.arms.raised == [nil, nil])
    let fading = f.frame(2 + rise * 0.25).opacity[0]
    #expect(fading > 0.4 && fading < 0.6)
    // Slow first: an eighth of the way down after half the time.
    var now = f.frame(2 + rise * 0.5)
    #expect(now.opacity[0] > 0.999 && now.opacity[1] == 1)
    #expect(abs(now.y[1][0] - Float(300 + 0.125 * 245)) < 1e-3)
    now = f.frame(2 + rise * 1.01)
    #expect(now.opacity == [1, 0])
    #expect(now.y[1] == [300, 300, 800])
    // Moved back to rest that frame (geometryDirty), and then left alone.
    #expect(now.moved == [1])
    #expect(f.frame(3).moved.isEmpty)
}

@Test func anotherGestureOnTheSameSideWaitsForThisOneToGoDownUnknownOnesPutItDown() throws {
    var f = Figure([try arm(), try wave(), try chest()])
    f.arms.request(side: 0, "wave")
    _ = f.frame(0); _ = f.frame(1)
    f.arms.request(side: 0, "chest")
    #expect(f.frame(1.01).opacity[1...] == [1, 0])
    _ = f.frame(1.01 + rise)
    #expect(f.frame(1.02 + rise).opacity[1...] == [0, 1])
    #expect(f.arms.raised == ["chest", nil])
    f.arms.request(side: 0, "shrug")
    _ = f.frame(3)
    #expect(f.arms.raised == [nil, nil])
}

@Test func putDownHalfwayUpTheArmGoesDownFromWhereItIs() throws {
    var f = Figure([try arm(), try wave()])
    f.arms.request(side: 0, "wave")
    _ = f.frame(0)
    let before = f.frame(rise / 2).y[1][0]
    f.arms.request(side: 0, nil)
    #expect(abs(f.frame(rise / 2).y[1][0] - before) < 1e-3)
    // And on down at once, not up first.
    #expect(f.arms.raised == [nil, nil])
    #expect(f.frame(rise * 0.6).y[1][0] > before)
}

@Test func anArmAcrossTheBodyStaysOnItsShoulderAndLiftsMostAtTheHand() throws {
    var f = Figure([try arm(), try chest()])
    f.arms.request(side: 0, "chest")
    // The vertex at the shoulder does not move; the hand, past 60% of the arm away, takes all of it.
    #expect(f.frame(0).y[1] == [600, Float(800 + 0.35 * 400)])
}

@Test func anArmAcrossTheBodyLiftsBetweenByHowFarItIsFromTheShoulder() throws {
    // 100 px below the shoulder (300, 600) of an arm 400 long: 100 / (0.6 × 400) of the way, eased.
    let across = (try source("arm-variant", side: "L", variant: variant("chest", "shoulder")), points([300, 700]))
    var f = Figure([try arm(), across])
    f.arms.request(side: 0, "chest")
    let x = 100.0 / 240, w = Double(Float(x * x * (3 - 2 * x)))
    #expect(f.frame(0).y[1] == [Float(700 + 0.35 * 300 * w)])
}

@Test func aShouldersLiftWeightIsKeptAsAFloatAsTheReferenceKeepsIt() throws {
    // 51 px below the shoulder: its weight kept as a Float (armVariantPresenter.ts liftWeights, a Float32Array) and the
    // lifted y rounded once (`fround(rest + shift * w)`) puts the vertex at 665.20331; its weight kept as a Double, at
    // 665.20325, a Float lower. (rust/src/arms/gesture.rs keeps it as a Double and rounds the shift to f32 before adding it,
    // which comes to 665.20325 with either weight: it differs from the reference in both.)
    let across = (try source("arm-variant", side: "L", variant: variant("chest", "shoulder")), points([300, 651]))
    var f = Figure([try arm(), across])
    f.arms.request(side: 0, "chest")
    let x = 51.0 / 240, w = x * x * (3 - 2 * x), shift = 0.35 * (1000 - 651)
    #expect(Float(651 + shift * Double(Float(w))) != Float(651 + shift * w))
    let y = f.frame(0).y[1]
    #expect(y == [Float(651 + shift * Double(Float(w)))])
    #expect(y == [665.2033081054688])
}

@Test func aGestureDriverAtHalfRaisesItAndOfTwoAsStrongTheLaterWins() throws {
    var f = Figure([try arm(), try wave(), try chest()])
    var d = RigDriver()
    d.handWaveL = 0.5
    f.arms.follow(d)
    _ = f.frame(0)
    #expect(f.arms.raised == ["wave", nil])
    var g = Figure([try arm(), try wave(), try chest()])
    d.handChestL = 0.5
    g.arms.follow(d)
    _ = g.frame(0)
    #expect(g.arms.raised == ["chest", nil])
}

@Test func theGestureDriversRaiseTheStrongestGesturePastHalfOnEachSide() throws {
    var f = Figure([try arm(), try wave(), try chest()])
    var d = RigDriver()
    d.handWaveL = 0.4; d.handChestL = 0.45
    f.arms.follow(d)
    _ = f.frame(0)
    #expect(f.arms.raised == [nil, nil])
    d.handWaveL = 0.6; d.handChestL = 0.9; d.handWaveR = 1
    f.arms.follow(d)
    #expect(f.frame(0.1).opacity[1...] == [0, 1])
    #expect(f.arms.raised == ["chest", nil])
}

@Test func aGestureArmThatCannotBeReadIsNone() throws {
    #expect(try source("arm-variant", side: "L", variant: variant("wave", "whole")).armVariant?.value == .init(gesture: "wave", lift: "whole", model: nil, held: nil))
    for unread: JSONValue in [.object(["lift": .string("whole")]), .object(["gesture": .number(1)]), .object(["gesture": .string("wave"), "lift": .number(1)]), .string("wave"), .array([])] {
        #expect(try source("arm-variant", side: "L", variant: unread).armVariant?.value == nil, "\(unread)")
    }
    // Without a model it is raised flat; with one, the model is kept as it came.
    let model: JSONValue = .object(["gesture": .string("chin"), "lift": .string("shoulder"), "model": .object(["restFore": .array([])])])
    #expect(try source("arm-variant", side: "R", variant: model).armVariant?.value?.model == .object(["restFore": .array([])]))
}

@Test func herBodyAnswersARaisedHandAsTheTypeScriptPlayerHasIt() throws {
    let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../rust/fixtures/arm3d-oracle.json").standardizedFileURL
    // (Read by JSONDecoder, which reads each number to the double written; JSONSerialization can miss its last bit.)
    struct Oracle: Decodable { struct Carry: Decodable { let from: [Double], frames: [[Double]] }; let carry: Carry }
    let e = try JSONDecoder().decode(Oracle.self, from: Data(contentsOf: url)).carry
    let (from, frames) = (e.from, e.frames)
    #expect(frames.count == 150)
    var carry = RigGestureCarry(), pose = RigDriver()
    (pose.angleZ, pose.angleY, pose.body) = (from[0], from[1], from[2])
    for (i, want) in frames.enumerated() {
        let raised: [String?] = [i >= 40 && i < 80 ? "chin" : nil, i < 60 ? "wave" : i < 70 ? "point" : nil]
        carry.release(&pose)
        carry.step(&pose, elapsed: i % 3 == 0 ? 1.0 / 30 : 1.0 / 60, raised: raised)
        #expect([pose.angleZ, pose.angleY, pose.body] == want, "frame \(i)")
    }
    // Let go, the answer settles exactly back to nothing: a pose stepped afresh is left as it was.
    for _ in 0..<600 { carry.release(&pose); carry.step(&pose, elapsed: 1.0 / 60, raised: [nil, nil]) }
    carry.release(&pose)
    var own = RigDriver()
    (own.angleZ, own.angleY, own.body) = (from[0], from[1], from[2])
    var stepped = own
    carry.step(&stepped, elapsed: 1.0 / 60, raised: [nil, nil])
    #expect([stepped.angleZ, stepped.angleY, stepped.body] == from)
}

@Test func withNoGestureEverRaisedHerPoseIsLeftExactlyAsItWas() {
    var carry = RigGestureCarry(), pose = RigDriver()
    pose.angleZ = 0.1234; pose.body = -0.25
    for _ in 0..<60 { carry.release(&pose); carry.step(&pose, elapsed: 1.0 / 30, raised: [nil, nil]) }
    #expect(pose.angleZ == 0.1234 && pose.angleY == 0 && pose.body == -0.25)
    // Nor one it has no answer for (an object's own method's name included).
    for _ in 0..<30 { carry.release(&pose); carry.step(&pose, elapsed: 1.0 / 30, raised: ["toString", "fist"]) }
    #expect(pose.angleZ == 0.1234 && pose.angleY == 0 && pose.body == -0.25)
}

/// A figure with her left arm drawn and a wave drawn for it, the wave's top at y 190 of a canvas 400 tall.
/// `keyed`: her head and body keyed to turn (`turnKeyforms`, `bodyTurnKeyforms`; none of their parts moved), so her head
/// rides a turn of her torso asked for (`headRidesBody`). `standing`: a standing figure (her ground below her hips).
private func wavingFigure(keyed: Bool = false, standing: Bool = false) throws -> RigSceneMotion {
    func layer(_ name: String, _ role: String, _ rect: [Double], _ extra: [String: JSONValue] = [:]) -> JSONValue {
        .object(["name": .string(name), "role": .string(role), "group": .string("body"), "side": .string("L"), "fade": .null, "phys": .null,
                 "x": .number(rect[0]), "y": .number(rect[1]), "w": .number(rect[2]), "h": .number(rect[3]), "z": .number(0), "depth": .number(1),
                 "atlas": .object(["x": .number(0), "y": .number(0), "w": .number(0.5), "h": .number(0.5)]), "strands": .array([])].merging(extra) { $1 })
    }
    let data = try playback(sampleLayers + [
        layer("topwear", "topwear", [20, 180, 260, 220]),
        layer("handwear-L", "handwear", [30, 240, 50, 160]),
        layer("arm-wave-L", "arm-variant", [40, 190, 40, 80], ["fade": .string("armVariant"), "armVariant": variant("wave", "whole")]),
    ])
    guard case .object(var document) = try JSONDecoder().decode(JSONValue.self, from: data), case .object(var anchors) = document["anchors"] else {
        throw FigureError.invalid("playback")
    }
    if keyed { document["turnKeyforms"] = .object([:]); document["bodyTurnKeyforms"] = .object([:]) }
    if standing { anchors["groundY"] = .number(600); document["anchors"] = .object(anchors) }
    let asset = try RigPreviewAsset(playbackData: try JSONEncoder().encode(JSONValue.object(document)), atlasData: png(width: 64, height: 64))
    return try RigSceneMotion(bindings: try asset.prepareSceneBindings())
}

// (On the main thread: in a debug build this test's own frames, players and scenes held by value, leave too little of a
// test thread's stack for hers.)
@Test @MainActor func theSceneRaisesADrawnGestureArmItsDriverAsksForAndHerBodyAnswersIt() throws {
    var scene = try wavingFigure()
    let ids = Dictionary(uniqueKeysWithValues: scene.bindings.geometry.layers.map { ($0.entry.source.name, $0.id) })
    let (arm, wave) = (try #require(ids["handwear-L"]), try #require(ids["arm-wave-L"]))
    #expect(scene.gestures.raisable == [["wave"], []])
    var driver = RigDriver.workbench, carry = RigGestureCarry()
    driver.breathing = false
    func present(_ i: Int) throws -> RigSceneMotion.Frame {
        var carried = driver
        carry.step(&carried, elapsed: 1.0 / 60, raised: scene.raisedGestures)
        let time = Double(i) / 60, input = RigPhysicalMotion.Input(driver: carried, time: time)
        try scene.step(input, elapsed: 1.0 / 60)
        return try scene.present(physical: input, visible: .init(driver: carried, time: time, irisRebound: RigIrisRebound(), closedEyes: RigClosedEyePresentation(layers: scene.document.features)))
    }
    func layer(_ f: RigSceneMotion.Frame, _ id: Int) throws -> RigSceneMotion.Layer { try #require(f.layers.first { $0.id == id }) }
    var frame = try present(1)
    #expect(try layer(frame, wave).opacity == 0 && layer(frame, arm).opacity == 1)
    #expect(scene.raisedGestures == [nil, nil])
    driver.handWaveL = 1
    frame = try present(2)
    // Up at once, from 35% of the drop from its top to the canvas floor below where it is worn.
    #expect(try layer(frame, wave).opacity == 1 && layer(frame, arm).opacity == 1)
    // (Down from where it is worn this frame, which the scene keeps unshifted.)
    let low = try layer(frame, wave), worn = try #require(scene.positions[wave])
    let top = try #require(scene.bindings.geometry.layers.first { $0.id == wave }).rest.map { Double($0.y) }.min()!
    #expect(low.geometryChanged)
    #expect(zip(low.positions, worn).allSatisfy { $0.x == $1.x && $0.y == Float(Double($1.y) + 0.35 * (400 - top)) }, "\(low.positions) \(worn)")
    #expect(scene.raisedGestures == ["wave", nil])
    // Risen, her drawn arm gone under it; her head tipped toward it, and her body leaning that way.
    for i in 3...40 { frame = try present(i) }
    #expect(try layer(frame, wave).opacity == 1 && layer(frame, arm).opacity == 0)
    #expect(try layer(frame, wave).positions == scene.positions[wave])
    // Nothing modelled: no arm drawn as a model, raised or at rest, and her body answers the drawn one.
    #expect(frame.arms.isEmpty && frame.follows.isEmpty && scene.raisedDrawnGestures == scene.raisedGestures)
    var carried = driver
    carry.step(&carried, elapsed: 1.0 / 60, raised: scene.raisedGestures)
    #expect(carried.angleZ < -0.05 && carried.body < -0.03 && carried.angleY > 0)
    // Let go, it goes down and hides, her drawn arm back, and her body comes back to exactly its own pose.
    driver.handWaveL = 0
    for i in 41...400 { frame = try present(i) }
    #expect(try layer(frame, wave).opacity == 0 && layer(frame, arm).opacity == 1)
    #expect(scene.raisedGestures == [nil, nil])
    carry.release(&carried)
    carried = driver
    carry.step(&carried, elapsed: 1.0 / 60, raised: scene.raisedGestures)
    #expect(carried.angleZ == driver.angleZ && carried.body == driver.body && carried.angleY == driver.angleY)
    // Raised again and her outfit bound afresh, she starts again with her arms down (adopt).
    driver.handWaveL = 1
    _ = try present(401)
    #expect(scene.raisedGestures == ["wave", nil])
    try scene.bind(scene.bindings)
    #expect(scene.raisedGestures == [nil, nil])
}

@Test func aDriverWrittenWithoutTheGestureArmsNumbersReadsThemAtRest() throws {
    var d = RigDriver()
    d.handChinR = 0.7
    var fields = try #require(try JSONSerialization.jsonObject(with: JSONEncoder().encode(d)) as? [String: Any])
    #expect(fields["handChinR"] as? Double == 0.7)
    let back = try JSONDecoder().decode(RigDriver.self, from: JSONSerialization.data(withJSONObject: fields))
    #expect(back.handChinR == 0.7)
    for key in RigDriver.handKeys { fields[key.rawValue] = nil }
    let old = try JSONDecoder().decode(RigDriver.self, from: JSONSerialization.data(withJSONObject: fields))
    #expect(RigDriver.handKeys.allSatisfy { old[$0] == 0 })
    // And a patch past its range is held to it.
    var patched = RigDriver()
    patched.apply(["handWaveL": .number(3), "handPointR": .number(-1)])
    #expect(patched.handWaveL == 1 && patched.handPointR == 0)
}

/// A bust, a bust whose head rides a turn of her torso asked for, and a standing figure (whose torso turns as a figure's).
enum PostureFigure: CaseIterable, Sendable { case bust, keyedBust, standing }

// RigBodyPosture: what a host steps beside her scene, as stage.rs `step` and bodyFrames.ts stepPosture do it by hand.
// (On the main thread: in a debug build this test's own frames, players and scenes held by value, leave too little of a
// test thread's stack for hers.)
@Test(arguments: PostureFigure.allCases) @MainActor func herPostureStepsHerShellTorsoAndBodyFromHerOwnPoseAndHerAnswerOnlyRidesTheInput(_ kind: PostureFigure) throws {
    var scene = try wavingFigure(keyed: kind != .bust, standing: kind == .standing)
    // (Each takes a part of the step the others do not: her head's own turn less what rides her torso's, and a figure's torso.)
    #expect((scene.headRidesBody > 0) == (kind != .bust))
    #expect((scene.secondary.figure != nil) == (kind == .standing))
    var driver = RigDriver.workbench
    driver.idle = true; driver.breathing = false; driver.handWaveL = 1
    driver.angleX = 0.3; driver.angleY = 0.2; driver.body = 0.1; driver.torsoTurn = 0.2; driver.bodyYaw = 0.8
    let authority: [RigDriver.Key: Double] = [.torsoTurn: 0.5]
    var posture = RigBodyPosture()
    // By hand, as the reference has it: her torso and posture from her own pose, her answer to the arm on the input only.
    var carry = RigGestureCarry(), torso = RigTorso.YawState(), motion = RigBodyLift.Motion(), activation = 0.0
    var sawAnswer = false, sawBreathEase = false
    for i in 1...60 {
        let time = Double(i) / 60, dt = 1.0 / 60
        // Her breath comes on partway, for her posture to take it as it eases in this step, not as it was.
        driver.breathing = i > 20
        var carried = driver
        carry.step(&carried, elapsed: dt, raised: scene.raisedGestures)
        activation = min(1, activation + dt * 8)
        let rotation = torso.step(angleX: driver.angleX - driver.torsoTurn * scene.headRidesBody, body: driver.body, deltaSeconds: dt,
                                  yawFollowScale: RigTorso.yawFollow(scene.secondary.torsoProfile, bodyYaw: driver.bodyYaw),
                                  directedTurn: driver.torsoTurn, directedShare: 0.5, figure: scene.secondary.figure != nil)
        let breath = scene.physics.breath(after: driver, elapsed: dt)
        if breath != scene.physics.breath(driver) { sawBreathEase = true }
        motion.stepAutomatic(current: driver, time: time, elapsed: dt, breathWeight: breath)
        let input = posture.step(driver, scene: scene, time: time, elapsed: dt, directedAuthority: authority)
        #expect(input.time == time && input.shellActivation == activation && posture.shellActivation == activation)
        #expect(input.torsoRotation.yawSine == rotation.yawSine && input.torsoRotation.yawCosine == rotation.yawCosine)
        #expect(input.bodyPosture.lift.value == motion.lift.value && input.bodyPosture.pitch.value == motion.pitch.value)
        #expect(input.driver.angleZ == carried.angleZ && input.driver.angleY == carried.angleY && input.driver.body == carried.body)
        #expect(input.directedAuthority == authority)
        if carried.body != driver.body && carried.angleY != driver.angleY { sawAnswer = true }
        try scene.step(input, elapsed: dt)
        _ = try scene.present(physical: input, visible: .init(driver: input.driver, time: time, irisRebound: RigIrisRebound(), closedEyes: RigClosedEyePresentation(layers: scene.document.features)))
    }
    // (The arm was up and answered, and the breath eased in, so taking either from the wrong pose would have shown.)
    #expect(sawAnswer)
    #expect(sawBreathEase)
    // Its shell all the way in an eighth of a second on, and not before.
    var fresh = RigBodyPosture()
    for i in 1...8 {
        _ = fresh.step(driver, scene: scene, time: Double(i) / 60, elapsed: 1.0 / 60)
        #expect((fresh.shellActivation == 1) == (i == 8))
    }
    // Not answering, the input's driver is hers as given.
    var still = RigBodyPosture()
    still.answersGestures = false
    let input = still.step(driver, scene: scene, time: 1, elapsed: 1.0 / 60)
    #expect(input.driver.angleZ == driver.angleZ && input.driver.angleY == driver.angleY && input.driver.body == driver.body)
    // Her pose before a host's inertia (`followed`) is what her torso and posture follow; the scene draws her from hers after.
    var followed = driver, inertial = RigBodyPosture(), torsoAlone = RigTorso.YawState(), motionAlone = RigBodyLift.Motion()
    followed.angleX = 0.5; followed.angleY = -0.1; followed.body = -0.2; followed.torsoTurn = -0.3; followed.bodyYaw = 0.1
    inertial.answersGestures = false
    for i in 1...10 {
        let time = Double(i) / 60, dt = 1.0 / 60
        let rotation = torsoAlone.step(angleX: followed.angleX - followed.torsoTurn * scene.headRidesBody, body: followed.body, deltaSeconds: dt,
                                       yawFollowScale: RigTorso.yawFollow(scene.secondary.torsoProfile, bodyYaw: followed.bodyYaw),
                                       directedTurn: followed.torsoTurn, figure: scene.secondary.figure != nil)
        motionAlone.stepAutomatic(current: followed, time: time, elapsed: dt, breathWeight: scene.physics.breath(after: driver, elapsed: dt))
        let given = inertial.step(driver, followed: followed, scene: scene, time: time, elapsed: dt)
        #expect(given.torsoRotation.yawSine == rotation.yawSine && given.bodyPosture.pitch.value == motionAlone.pitch.value && given.bodyPosture.lift.value == motionAlone.lift.value)
        #expect(given.driver.angleX == driver.angleX && given.driver.angleY == driver.angleY && given.driver.body == driver.body)
    }
}
