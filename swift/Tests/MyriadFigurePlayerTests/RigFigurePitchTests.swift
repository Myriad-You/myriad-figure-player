import Foundation
import Testing
@testable import MyriadFigurePlayer

/// The standing figure's lean and its turn taken part after part, against what the TypeScript player's own runtime gives
/// on the same inputs (rust/scripts/figure-oracle.ts: `rest`, 40 `frames`, `lagged` in rust/fixtures/figure-oracle.json;
/// the Rust port's `a_standing_figures_lean_turn_and_columns_are_the_webs` reads the same).
@Test func aStandingFiguresLeanAndTurnAreTheWebs() throws {
    let oracle = try figureOracle()
    func near(_ a: Double, _ b: Any?, _ what: String) {
        let b = oracleNumber(b)
        #expect(abs(a - b) < 1e-9 * (1 + abs(b)), "\(what): \(a) against \(b)")
    }
    let torso = RigTorsoProfile(enabled: true, blend: 1, centerX: 150, radiusX: 60, radiusZ: 45, yawFollowScale: nil, neckDepth: 0.25)
    let leg = { (ankleY: Double) in RigFigureSkeleton.LegRest(hip: .zero, knee: .zero, ankle: SIMD2(0, ankleY), toe: .zero, inward: 1) }
    let skeleton = RigFigureSkeleton.Rest(hips: SIMD2(150, 200), waist: SIMD2(150, 155), neckBase: SIMD2(150, 100), groundY: 400, legSpan: 200,
                                          legL: leg(370), legR: leg(372))
    let rest = RigFigurePitch.Rest.of(skeleton, torso: torso, face: (y0: 20, y1: 80, cy: 50), chestY: 140, eyes: [48, 50], shoulders: [108, 112])
    let wanted = try #require(oracle["rest"] as? [String: Any])
    for (key, value) in [("centerX", rest.centerX), ("hipsY", rest.hipsY), ("waistY", rest.waistY), ("neckBottom", rest.neckBottom), ("chestY", rest.chestY),
                         ("headY", rest.headY), ("chinY", rest.chinY), ("shoulderY", rest.shoulderY), ("ankleY", rest.ankleY), ("counter", rest.counter),
                         ("focal", rest.focal), ("eyeX", rest.eyeX), ("eyeY", rest.eyeY)] {
        near(value, wanted[key], key)
    }
    let chest = RigFigureSkeleton.Bone(a: cos(0.03), b: sin(0.03), c: -sin(0.03), d: cos(0.03), tx: 2, ty: -1)
    var lean = RigFigurePitch(rest), turn = RigFigureTurn(chestY: 140, hipsY: 200, legSpan: 200)
    let yaw = 0.3 * 0.8
    let frames = try #require(oracle["frames"] as? [[String: Any]])
    #expect(frames.count == 40)
    for (i, frame) in frames.enumerated() {
        turn.follow(1.0 / 60, dynamic: true)
        lean.follow(1.0 / 60, dynamic: true, turning: turn.hipsSpeed * 0.8)
        turn.step(i < 20 ? 0.45 : -0.2)
        let directed = i < 25 ? 1.0 : -0.6
        let angle = RigFigurePitch.angle(directed: directed, recruited: -0.3)
        lean.step(angle, yawSine: yaw, yawCosine: (1 - yaw * yaw).squareRoot(), chest: chest, own: angle - RigFigurePitch.angle(directed: directed, recruited: 0))
        let what = { (name: String) in "frame \(i) \(name)" }
        near(lean.angle, frame["angle"], what("angle"))
        #expect(lean.active == (frame["active"] as? Bool), "\(what("active"))")
        #expect(lean.thrown == (frame["thrown"] as? Bool), "\(what("thrown"))")
        near(lean.hipsAcross, frame["across"], what("across"))
        near(lean.hipsDown, frame["down"], what("down"))
        near(lean.headAhead, frame["ahead"], what("ahead"))
        let points: [(String, RigFigurePitch.Kind, Double, Double)] = [("head", .head, 0, 0), ("neck", .neck, 145, 90), ("trunk", .trunk, 170, 160),
                                                                      ("hem", .trunk, 160, 300), ("foot", .trunk, 130, 390), ("arm", .arm, 100, 150), ("hand", .arm, 100, 195)]
        for (name, kind, x, y) in points {
            let c = lean.carry(kind, x, y), want = try #require(frame[name] as? [Any])
            for (k, v) in [c.scale, c.x, c.y].enumerated() { near(v, want[k], what(name)) }
        }
        let travel = lean.headTravel(SIMD2(140, 30)), wantTravel = try #require(frame["travel"] as? [Any])
        near(travel.x, wantTravel[0], what("travel"))
        near(travel.y, wantTravel[1], what("travel"))
        let trunkLag = try #require(frame["trunkLag"] as? [Any])
        for (k, y) in [120.0, 170, 230].enumerated() { near(turn.trunkLag(y), trunkLag[k], what("trunk lag")) }
        near(turn.legLag, frame["legLag"], what("leg lag"))
        near(turn.armLag(180, shoulderY: 100), frame["armLag"], what("arm lag"))
        near(turn.hipsSpeed, frame["hipsSpeed"], what("hips speed"))
    }
    let lagged = RigTorso.Rotation(yaw: 0.3).lagged(0.12), wantLagged = try #require(oracle["lagged"] as? [String: Any])
    #expect(lagged.active)
    near(lagged.yawSine, wantLagged["yawSine"], "lagged sine")
    near(lagged.yawCosine, wantLagged["yawCosine"], "lagged cosine")
    // Behind by nothing, a rotation is as it was, still if it was (torsoTurn.ts:44); behind by a lag, lagged.
    let still = RigTorso.Rotation(yaw: 0).behind(0), behind = RigTorso.Rotation(yaw: 0.3).behind(0.12)
    #expect(!still.active && still.yawSine == 0 && still.yawCosine == 1)
    #expect(behind.active && behind.yawSine == lagged.yawSine && behind.yawCosine == lagged.yawCosine)
}

/// carryAffine and carryPoint take the carry of the point they are given, as figurePitch.ts's do.
@Test func aLayerCarriedWholeOrByAPointTakesItsCarry() {
    let torso = RigTorsoProfile(enabled: true, blend: 1, centerX: 150, radiusX: 60, radiusZ: 45, yawFollowScale: nil, neckDepth: 0.25)
    let leg = RigFigureSkeleton.LegRest(hip: .zero, knee: .zero, ankle: SIMD2(0, 370), toe: .zero, inward: 1)
    let skeleton = RigFigureSkeleton.Rest(hips: SIMD2(150, 200), waist: SIMD2(150, 155), neckBase: SIMD2(150, 100), groundY: 400, legSpan: 200, legL: leg, legR: leg)
    var lean = RigFigurePitch(.of(skeleton, torso: torso, face: (y0: 20, y1: 80, cy: 50), chestY: 140))
    lean.step(0.3, yawSine: 0, yawCosine: 1, chest: RigFigureSkeleton.Bone())
    let copy = lean
    let c = copy.carry(.trunk, 160, 170)
    #expect(c.scale != 1 && c.y != 0)
    var m: [Float] = [2, 0.5, 0, -0.5, 2, 0, 10, 20, 1]
    lean.carryAffine(&m, .trunk, restX: 160, restY: 170)
    #expect(m == [Float(2 * c.scale), Float(0.5 * c.scale), 0, Float(-0.5 * c.scale), Float(2 * c.scale), 0, Float(10 * c.scale + c.x), Float(20 * c.scale + c.y), 1])
    #expect(lean.carryPoint(SIMD2(3, 4), .trunk, restX: 160, restY: 170) == SIMD2(3 * c.scale + c.x, 4 * c.scale + c.y))
}

/// bindFigurePitch, by her layers' base roles (`front hair`) as TS's tables name them: the head's group and its parts
/// listed with the body are the head's, a hand's wear the arm's, the neck and what is worn on it the neck's, the rest the
/// trunk's.
@Test func eachLayerTakesTheLeanOfWhatItIsOn() {
    #expect(RigFigurePitch.bind(baseRole: "topwear", group: "head") == .head)
    #expect(RigFigurePitch.bind(baseRole: "handwear", group: "body") == .arm)
    #expect(RigFigurePitch.bind(baseRole: "neck", group: "body") == .neck)
    #expect(RigFigurePitch.bind(baseRole: "neckwear", group: "body") == .neck)
    for role in ["hair", "front-hair", "back-hair", "earwear", "headwear"] {
        #expect(RigFigurePitch.bind(baseRole: RigLayerSemantics.baseName(role: role), group: "body") == .head, "\(role)")
    }
    for role in ["topwear", "bottomwear", "legwear", "arm-variant", "objects"] {
        #expect(RigFigurePitch.bind(baseRole: RigLayerSemantics.baseName(role: role), group: "body") == .trunk, "\(role)")
    }
    #expect(RigFigurePitch.angle(directed: 1, recruited: 1) == RigFigurePitch.forward)
    #expect(RigFigurePitch.angle(directed: -1, recruited: -1) == -RigFigurePitch.back)
    #expect(abs(RigFigurePitch.angle(directed: 0, recruited: 0.5) - 0.09) < 1e-12)
}

/// A lean and a turn let go settle: once the springs come to rest with nothing asked they snap to it, and nothing is
/// active or thrown, the hips not down, the turn not coming round (what lets a sway go, figureSkeleton.ts:719).
@Test func aLeanAndATurnLetGoComeToRest() {
    let torso = RigTorsoProfile(enabled: true, blend: 1, centerX: 150, radiusX: 60, radiusZ: 45, yawFollowScale: nil, neckDepth: 0.25)
    let leg = RigFigureSkeleton.LegRest(hip: .zero, knee: .zero, ankle: SIMD2(0, 370), toe: .zero, inward: 1)
    let skeleton = RigFigureSkeleton.Rest(hips: SIMD2(150, 200), waist: SIMD2(150, 155), neckBase: SIMD2(150, 100), groundY: 400, legSpan: 200, legL: leg, legR: leg)
    var lean = RigFigurePitch(.of(skeleton, torso: torso, face: (y0: 20, y1: 80, cy: 50), chestY: 140))
    var turn = RigFigureTurn(chestY: 140, hipsY: 200, legSpan: 200)
    var settled = -1
    for i in 0..<1200 {
        let asked = i < 30 ? 0.4 : 0.0
        turn.follow(1.0 / 30, dynamic: true)
        lean.follow(1.0 / 30, dynamic: true, turning: turn.hipsSpeed)
        turn.step(asked)
        lean.step(asked, yawSine: 0.2, yawCosine: (1 - 0.04).squareRoot(), chest: RigFigureSkeleton.Bone())
        if i == 31 { #expect(lean.thrown && lean.active && turn.active && turn.hipsSpeed != 0) }
        if i > 30 && !lean.thrown && !lean.active && !turn.active && settled < 0 { settled = i }
    }
    #expect(settled > 31, "settled at \(settled)")
    #expect(!lean.thrown && !lean.active && lean.hipsDown == 0 && lean.hipsAcross == 0 && lean.headAhead == 0)
    #expect(!turn.active && turn.hipsSpeed == 0 && turn.trunkLag(230) == 0)
    #expect(lean.carry(.trunk, 170, 160) == RigFigurePitch.Carry())
}

/// Physics off (`follow` not `dynamic`), the lean and the turn are held where they are asked, each frame's as it is
/// asked: nothing comes after the last frame's.
@Test func physicsOffHoldsTheLeanAndTheTurnWhereTheyAreAsked() {
    let torso = RigTorsoProfile(enabled: true, blend: 1, centerX: 150, radiusX: 60, radiusZ: 45, yawFollowScale: nil, neckDepth: 0.25)
    let leg = RigFigureSkeleton.LegRest(hip: .zero, knee: .zero, ankle: SIMD2(0, 370), toe: .zero, inward: 1)
    let skeleton = RigFigureSkeleton.Rest(hips: SIMD2(150, 200), waist: SIMD2(150, 155), neckBase: SIMD2(150, 100), groundY: 400, legSpan: 200, legL: leg, legR: leg)
    let rest = RigFigurePitch.Rest.of(skeleton, torso: torso, face: (y0: 20, y1: 80, cy: 50), chestY: 140)
    var held = RigFigurePitch(rest), fresh = RigFigurePitch(rest)
    var turn = RigFigureTurn(chestY: 140, hipsY: 200, legSpan: 200)
    for angle in [0.1, 0.3] {
        held.follow(1.0 / 60, dynamic: false)
        held.step(angle, yawSine: 0.2, yawCosine: (1 - 0.04).squareRoot(), chest: RigFigureSkeleton.Bone())
        turn.follow(1.0 / 60, dynamic: false)
        turn.step(angle)
    }
    fresh.step(0.3, yawSine: 0.2, yawCosine: (1 - 0.04).squareRoot(), chest: RigFigureSkeleton.Bone())
    for (kind, x, y) in [(RigFigurePitch.Kind.trunk, 170.0, 160.0), (.arm, 100, 195), (.neck, 145, 90)] {
        #expect(held.carry(kind, x, y) == fresh.carry(kind, x, y), "\(kind)")
    }
    #expect(!turn.active && turn.hipsSpeed == 0 && turn.trunkLag(230) == 0)
}
