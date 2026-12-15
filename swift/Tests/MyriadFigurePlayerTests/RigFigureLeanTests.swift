import FigureJSONValue
import Foundation
import Testing
import simd
@testable import MyriadFigurePlayer

// A standing figure's lean toward the viewer or away (figurePitch.ts) and her directed turn taken in turn (figureTurn.ts),
// wired into her scene as the web's player has them (bodyFrames.ts prepareHeadFrame, updateSprings). The pure math is
// pinned by RigFigurePitchTests; here, that her scene leans her on her bones, and her shader does not.

/// The test playback (a face, mouths and an eye on a 300 × 400 canvas, PlayerTests.swift) with a topwear, a sleeve, her
/// neck, a strap on her shoulders, a badge no torso turn moves and a skirt; `standing`: her ground at 600, below her hips at 400,
/// so she stands; else a bust.
private func leaningFigure(standing: Bool = true) throws -> RigSceneMotion {
    func layer(_ name: String, _ role: String, _ rect: [Double], group: String = "body", side: String? = nil) -> JSONValue {
        .object(["name": .string(name), "role": .string(role), "group": .string(group), "side": side.map(JSONValue.string) ?? .null, "fade": .null, "phys": .null,
                 "x": .number(rect[0]), "y": .number(rect[1]), "w": .number(rect[2]), "h": .number(rect[3]), "z": .number(0), "depth": .number(1),
                 "atlas": .object(["x": .number(0), "y": .number(0), "w": .number(0.5), "h": .number(0.5)]), "strands": .array([])])
    }
    let data = try playback(sampleLayers + [
        layer("neck", "neck", [120, 190, 60, 60]),
        layer("topwear", "topwear", [40, 230, 220, 170]),
        layer("handwear-L", "handwear", [40, 240, 50, 160], side: "L"),
        layer("badge", "badge", [180, 300, 30, 30]),
        layer("bottomwear", "bottomwear", [80, 380, 140, 120]),
    ])
    guard case .object(var document) = try JSONDecoder().decode(JSONValue.self, from: data), case .object(var anchors) = document["anchors"] else {
        throw FigureError.invalid("playback")
    }
    if standing { anchors["groundY"] = .number(600); document["anchors"] = .object(anchors) }
    let asset = try RigPreviewAsset(playbackData: try JSONEncoder().encode(JSONValue.object(document)), atlasData: png(width: 64, height: 64))
    return try RigSceneMotion(bindings: try asset.prepareSceneBindings())
}

/// Steps her `frames` sixtieths of a second with `driver`, as a host steps her (`RigBodyPosture`), and draws the last.
@MainActor private func held(_ scene: inout RigSceneMotion, _ driver: RigDriver, frames: Int) throws -> RigSceneMotion.Frame {
    var posture = RigBodyPosture(), frame: RigSceneMotion.Frame?
    for i in 1...frames {
        let input = posture.step(driver, scene: scene, time: Double(i) / 60, elapsed: 1.0 / 60)
        try scene.step(input, elapsed: 1.0 / 60)
        frame = try scene.present(physical: input, visible: .init(driver: input.driver, time: Double(i) / 60, irisRebound: RigIrisRebound(), closedEyes: RigClosedEyePresentation(layers: scene.document.features)))
    }
    return try #require(frame)
}

private func still() -> RigDriver {
    var driver = RigDriver.workbench
    driver.idle = false; driver.hairWind = false; driver.blink = false; driver.breathing = false; driver.talk = false
    return driver
}

private func positions(_ frame: RigSceneMotion.Frame, _ scene: RigSceneMotion, _ name: String) throws -> [SIMD2<Float>] {
    let id = try #require(scene.bindings.geometry.layers.first { $0.entry.source.name == name }?.id)
    return try #require(frame.layers.first { $0.id == id }).positions
}

private func farthest(_ a: [SIMD2<Float>], _ b: [SIMD2<Float>]) -> Float { zip(a, b).map { simd_length($0 - $1) }.max() ?? 0 }

// (On the main thread: a scene's frame is deep for a debug test thread's stack.)
@Test @MainActor func aStandingFigureLeansOnHerBonesNotByHerShader() throws {
    var leaning = still(); leaning.bodyPitch = 0.8
    // Standing: her lean is in her bones and her pose inertia carries it; her shader's posture does not pitch her.
    var upright = try leaningFigure(), scene = try leaningFigure()
    #expect(scene.leans)
    let rest = try held(&upright, still(), frames: 60), frame = try held(&scene, leaning, frames: 60)
    #expect(frame.bodyLift?.pitch == 0)
    #expect(scene.secondary.figure?.pitch?.active == true)
    // Her vertices themselves lean: her trunk, her neck, her sleeve, her head.
    for name in ["topwear", "neck", "handwear-L", "face"] {
        #expect(try farthest(positions(frame, scene, name), positions(rest, upright, name)) > 1, "\(name)")
    }
    // A bust leans by her shader's posture alone, and her inertia lets a lean go.
    var bust = try leaningFigure(standing: false)
    #expect(!bust.leans)
    let pitched = try held(&bust, leaning, frames: 60)
    #expect(bust.secondary.figure == nil)
    #expect(try #require(pitched.bodyLift?.pitch) > 0.1)
}

@Test @MainActor func aLayerHerShaderCarriesWholeLeansAtItsMiddle() throws {
    var leaning = still(); leaning.bodyPitch = 0.8
    var upright = try leaningFigure(), scene = try leaningFigure()
    let i = try #require(scene.bindings.geometry.layers.firstIndex { $0.entry.source.name == "badge" })
    let id = scene.bindings.geometry.layers[i].id
    try #require(scene.bindings.layers[i].policy.shaderGlobalTransform && scene.bindings.surfaces.attachments.entries[i].attachment == nil)
    let rest = try held(&upright, still(), frames: 60), frame = try held(&scene, leaning, frames: 60)
    let m = try #require(frame.layers.first { $0.id == id }).transform, m0 = try #require(rest.layers.first { $0.id == id }).transform
    // Nearer the camera as she leans in, it shows larger, about where its middle has gone.
    let pitch = try #require(scene.secondary.figure?.pitch), carry = pitch.carry(.trunk, 195, 315)
    #expect(carry.scale > 1.001)
    #expect(abs(Double(m[0]) / Double(m0[0]) - carry.scale) < 1e-3)
    // (Her bones stand as they did, so all that moved it is the lean: grown, then carried where its middle went.)
    #expect(abs(Double(m[6]) - (Double(m0[6]) * carry.scale + carry.x)) < 1e-2)
    #expect(abs(Double(m[7]) - (Double(m0[7]) * carry.scale + carry.y)) < 1e-2)
}

@Test @MainActor func herHeadHangsFromHerLeanAsItDoesFromHerChest() throws {
    var leaning = still(); leaning.bodyPitch = 0.8
    var scene = try leaningFigure()
    _ = try held(&scene, leaning, frames: 60)
    let figure = try #require(scene.secondary.figure), pitch = try #require(figure.pitch)
    let identity: [Float] = [1, 0, 0, 0, 1, 0, 0, 0, 1]
    // What her head's jelly is anchored by and her thinking sticker drawn at (headPointNow): the chest's carry, then
    // the head's lean, which grows it about her chin as she leans in.
    let chest = RigFigureSkeleton.carry(identity, by: figure.pose.chest), head = figure.carryHead(identity)
    #expect(pitch.head.scale > 1.001)
    #expect(abs(Double(head[0]) - Double(chest[0]) * pitch.head.scale) < 1e-5)
    #expect(abs(Double(head[6]) - (Double(chest[6]) * pitch.head.scale + pitch.head.x)) < 1e-3)
}

@Test @MainActor func herNodRecruitsHerLeanTheWayTheWebHasIt() throws {
    // Looking down (her head's pitch), her body's own pitch follows it, and her trunk leans by the opposite of that.
    var nodding = still(); nodding.angleY = 1
    var scene = try leaningFigure(), posture = RigBodyPosture()
    for i in 1...60 {
        let input = posture.step(nodding, scene: scene, time: Double(i) / 60, elapsed: 1.0 / 60)
        try scene.step(input, elapsed: 1.0 / 60)
    }
    let recruited = posture.motion.pitch.value, pitch = try #require(scene.secondary.figure?.pitch)
    #expect(recruited > 0.1)
    #expect(abs(pitch.angle - RigFigurePitch.angle(directed: 0, recruited: -recruited)) < 1e-9)
    #expect(pitch.angle < 0)
}

@Test @MainActor func aLeanDirectedTakesThePlaceOfTheOneHerNodRecruits() throws {
    // Her lean directed (all its authority), her nod recruits none of it (bodyFrames.ts:345, `1 - directedBodyWeight`).
    var nodding = still(); nodding.angleY = 1; nodding.bodyPitch = 0.5
    var scene = try leaningFigure(), posture = RigBodyPosture()
    for i in 1...60 {
        let input = posture.step(nodding, scene: scene, time: Double(i) / 60, elapsed: 1.0 / 60, directedAuthority: [.bodyPitch: 1])
        try scene.step(input, elapsed: 1.0 / 60)
    }
    let pitch = try #require(scene.secondary.figure?.pitch)
    #expect(abs(pitch.angle - RigFigurePitch.angle(directed: 0.5, recruited: 0)) < 1e-6)
    #expect(pitch.angle > 0)
}

@Test @MainActor func herTrunkComesRoundAfterHerChestInADirectedTurn() throws {
    // Turning as asked, her chest leads and her hips come after it: her topwear below her chest is not as far round yet.
    // Held (no physics), nothing comes after anything: all of her is where her chest's turn has it.
    func turned(physics: Bool) throws -> (RigSceneMotion, RigFigureTurn) {
        var turning = still(); turning.phys = physics
        var scene = try leaningFigure(), posture = RigBodyPosture()
        for i in 1...12 {
            // (Coming round, as her driving eases into a turn asked for: one asked all at once has nothing to come after.)
            turning.torsoTurn = 0.8 * Double(i) / 12
            let input = posture.step(turning, scene: scene, time: Double(i) / 60, elapsed: 1.0 / 60, directedAuthority: [.torsoTurn: 1])
            try scene.step(input, elapsed: 1.0 / 60)
        }
        return (scene, try #require(scene.secondary.figure?.turn))
    }
    let (loose, turn) = try turned(physics: true), (stiff, held) = try turned(physics: false)
    #expect(turn.active && !held.active)
    #expect(turn.trunkLag(395) != 0 && turn.trunkLag(250) == 0)
    let i = try #require(loose.bindings.geometry.layers.firstIndex { $0.entry.source.name == "topwear" })
    let binding = loose.bindings.layers[i].local.secondary
    func point(_ scene: RigSceneMotion, _ y: Double) -> SIMD2<Double> {
        let p = SIMD2(200.0, y)
        return RigSecondaryDeformation.deform(p, rest: p, vertex: 0, binding: binding, frame: scene.secondary)
    }
    #expect(abs(point(loose, 395).x - point(stiff, 395).x) > 0.01)
    #expect(abs(point(loose, 250).x - point(stiff, 250).x) < 1e-9)
}

@Test @MainActor func herSkirtIsLeftUpOverHerHipsAsSheLeansThenFallsAfter() throws {
    // Leaning in, her hips drop under her (figurePitch hipsDown): her hem is left up over them, then falls after
    // (standing.ts:246); held, it hangs as it did. Held without physics, it is where her hips are at once.
    var leaning = still(); leaning.bodyPitch = 0.8
    var scene = try leaningFigure(), posture = RigBodyPosture(), most = 0.0, highest: RigSecondaryDeformation.Frame?
    for i in 1...240 {
        let input = posture.step(leaning, scene: scene, time: Double(i) / 60, elapsed: 1.0 / 60)
        try scene.step(input, elapsed: 1.0 / 60)
        let lift = try #require(scene.secondary.standing).skirtLift
        if lift > most { most = lift; highest = scene.secondary }
    }
    // Her hem itself is up then, and out from the middle (standing.ts:358, through her bones' carry, figureSkeleton.ts:626).
    let i = try #require(scene.bindings.geometry.layers.firstIndex { $0.entry.source.name == "bottomwear" })
    let binding = scene.bindings.layers[i].local.secondary
    let up = try #require(highest); var down = up
    down.standing?.skirtLift = 0
    let hem = SIMD2(210.0, 500.0)
    let lifted = RigSecondaryDeformation.deform(hem, rest: hem, vertex: 0, binding: binding, frame: up) - RigSecondaryDeformation.deform(hem, rest: hem, vertex: 0, binding: binding, frame: down)
    #expect(lifted.y < -0.01 && lifted.x > 0)
    let pitch = try #require(scene.secondary.figure?.pitch)
    #expect(pitch.hipsDown > 0.1)
    #expect(most > 0.05)
    #expect(abs(try #require(scene.secondary.standing).skirtLift) < 1e-3)
    var stilled = still(); stilled.bodyPitch = 0.8; stilled.phys = false
    var stiff = try leaningFigure(), stiffPosture = RigBodyPosture()
    for i in 1...12 {
        let input = stiffPosture.step(stilled, scene: stiff, time: Double(i) / 60, elapsed: 1.0 / 60)
        try stiff.step(input, elapsed: 1.0 / 60)
        #expect(try #require(stiff.secondary.standing).skirtLift == 0)
    }
}

@Test @MainActor func herSkirtTrailsHerHipsAcrossAsSheLeansTurned() throws {
    // Turned, her lean takes her hips across the picture as well (figurePitch hipsAcross): her hem trails them
    // (standing.ts:226), though she shifts her weight to neither leg.
    var leaning = still(); leaning.bodyPitch = 0.6
    var scene = try leaningFigure(), posture = RigBodyPosture(), most = 0.0, across = 0.0
    for i in 1...60 {
        leaning.torsoTurn = 0.5 * min(1, Double(i) / 12)
        let input = posture.step(leaning, scene: scene, time: Double(i) / 60, elapsed: 1.0 / 60, directedAuthority: [.torsoTurn: 1])
        try scene.step(input, elapsed: 1.0 / 60)
        let swing = try #require(scene.secondary.standing).skirtSwing
        if abs(swing) > abs(most) { most = swing; across = try #require(scene.secondary.figure?.pitch).hipsAcross }
    }
    #expect(abs(try #require(scene.secondary.figure?.pitch).hipsAcross) > 0.1)
    // Behind them: the other way from where they have gone (standing.ts:244).
    #expect(abs(most) > 0.05 && most * across < 0)
}

@Test func aStandingFiguresCylinderFallsAwayNoSteeperThanAtItsEdgeAsTheTypeScriptPlayersDoes() {
    // A standing figure's trunk (neckDepth set): past 0.86 of its half-width the depth falls on at that slope, not as a
    // circle's upright side (figureRound, torsoDeformation.ts:381). Values from the TypeScript player's
    // deformAnime25DTorsoShellPoint on the same profile, turned 0.45 rad.
    let figure = RigTorsoProfile(enabled: true, blend: 1, centerX: 500, radiusX: 100, radiusZ: 75, yawFollowScale: nil, neckDepth: 0.25)
    let rotation = RigTorso.Rotation(yaw: 0.45)
    let seen: [(Double, Double)] = [(0, 535.2688963519498), (-0.5, 485.4771940527819), (0.5, 572.5033809070896), (-0.86, 437.7523458621496), (0.86, 589.9590711889283),
        (-0.9, 431.3223266213642), (0.9, 591.0690905075503), (-0.95, 423.2831367207676), (0.95, 592.5014560145182), (-1, 415.242667598301), (1, 593.9827011747178),
        (-1.05, 407.2015061776124), (1.05, 595.5118399079826), (-1.2, 385.2939223396327), (1.2, 602.130549733784)]
    for (across, x) in seen {
        let drawn = RigTorso.project(SIMD2(500 + across * 100, 300), profile: figure, rotation: rotation, blend: 1)
        #expect(abs(drawn.x - x) < 1e-9, "\(across) across: \(drawn.x) not \(x)")
    }
    // Its depth there is the trunk's scaled by the front's (figureFrontDepth): figureRound's, times radiusZ × depthScale.
    for (across, x) in [(-0.9, 424.7646590816198), (0.9, 585.6062307672413), (1, 590.7103075381663), (1.05, 593.2821847846164)] {
        let drawn = RigTorso.project(SIMD2(500 + across * 100, 300), profile: figure, rotation: rotation, blend: 1, depthScale: 0.6)
        #expect(abs(drawn.x - x) < 1e-9, "\(across) across, 0.6 deep: \(drawn.x) not \(x)")
    }
    // A bust's (no neckDepth) is still the circle, upright at its edge.
    var bust = figure; bust.neckDepth = nil
    for (across, x) in [(0.9, 590.8508697897452), (0.95, 591.0858870899392), (1, 585.8935190793729), (1.05, 589.9807828328246)] {
        let drawn = RigTorso.project(SIMD2(500 + across * 100, 300), profile: bust, rotation: rotation, blend: 1)
        #expect(abs(drawn.x - x) < 1e-9, "a bust's, \(across) across: \(drawn.x) not \(x)")
    }
}
