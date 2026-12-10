import FigureJSONValue
import Foundation
import Testing
@testable import MyriadFigurePlayer

// The modelled gesture arm against the TypeScript player's own runtime on the same inputs (rust/scripts/arm3d-oracle.ts
// writes rust/fixtures/arm3d-oracle.json; rust/src/arm3d/tests.rs checks the Rust port against the same file).

private typealias V3 = Arm3D.V3

/// (Read by JSONDecoder, which reads each number to the double written.) One that cannot be read stops the run, saying
/// why, rather than failing every test as a model that does not read.
private let oracle: JSONValue = {
    let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../rust/fixtures/arm3d-oracle.json").standardizedFileURL
    do { return try JSONDecoder().decode(JSONValue.self, from: Data(contentsOf: url)) } catch { fatalError("\(url.path): \(error)") }
}()

private func near(_ a: Double, _ b: JSONValue, _ what: @autoclosure () -> String, sourceLocation: SourceLocation = #_sourceLocation) {
    guard let b = b.finiteNumber else { Issue.record("\(what()): \(b)", sourceLocation: sourceLocation); return }
    #expect(abs(a - b) <= 1e-6 * (1 + abs(b)), "\(what()): \(a) against \(b)", sourceLocation: sourceLocation)
}
private func near3(_ a: V3, _ b: JSONValue, _ what: @autoclosure () -> String, sourceLocation: SourceLocation = #_sourceLocation) {
    for k in 0..<3 { near(a[k], b[k], what(), sourceLocation: sourceLocation) }
}
private func nearPose(_ a: Arm3D.Pose, _ b: JSONValue, _ what: String, sourceLocation: SourceLocation = #_sourceLocation) {
    near3(a.s, b["s"], "\(what) s", sourceLocation: sourceLocation)
    near3(a.e, b["e"], "\(what) e", sourceLocation: sourceLocation)
    near3(a.w, b["w"], "\(what) w", sourceLocation: sourceLocation)
    #expect(a.hand.count == 21, "\(what) hand", sourceLocation: sourceLocation)
    for (j, p) in a.hand.enumerated() { near3(p, b["hand"][j], "\(what) hand \(j)", sourceLocation: sourceLocation) }
}
private extension JSONValue {
    subscript(_ i: Int) -> JSONValue { i < array.count ? array[i] : .null }
}
private func numbers(_ a: [Double]) -> JSONValue { .array(a.map { .number($0) }) }

private func model(_ name: String) throws -> Arm3D.ArmModel { try #require(Arm3D.ArmModel.read(oracle["models"][name]), "\(name) reads") }

/// The bust's gesture as drawn, from the shoulder where the portrait has it.
private func drawnHand(_ shape: Arm3D.Shape) -> [V3] {
    Arm3D.Motion(shape, wave: false, out: 0, keepHand: false, hang: nil, away: 0).keyPose(1, shape.rest.s).hand
}

@Test func theArmRisesHoldsAndComesDownAsTheReferences() throws {
    let cases: [(String, String, Bool, Double, Bool, Bool, Double)] = [
        ("bustWave", "bust", true, 0, false, false, 0), ("figureChin", "figure", false, -1, false, false, -1),
        ("figureKept", "figure", true, 1, true, false, 1), ("bustHung", "bust", false, 0, false, true, 0),
        ("bustHeld", "bust", false, 0, false, false, 1), ("bustWaveAway", "bust", true, 0, false, true, -1),
        ("bustCaught", "bust", false, 0, false, false, -1),
    ]
    for (name, modelName, wave, side, keep, hang, away) in cases {
        let shape = Arm3D.Shape.of(try model(modelName), x: 100, y: 50)
        let rest = Arm3D.Bones(s: shape.rest.s, e: V3(shape.rest.e.x + 20, shape.rest.e.y - 10, 5), w: V3(shape.rest.w.x + 30, shape.rest.w.y - 30, 10))
        let hung = hang ? Arm3D.Hang(rest: rest, upper: 220, fore: 270) : nil
        var motion = Arm3D.Motion(shape, wave: wave, out: side, keepHand: keep, hang: hung, away: away)
        let anchor = shape.rest.s
        let expected = oracle[name]
        #expect(expected != .null, "\(name)")
        nearPose(motion.keyPose(0, anchor), expected["key0"], "\(name) key 0")
        nearPose(motion.keyPose(1, anchor), expected["key1"], "\(name) key 1")
        var t = 0.0, k = 0
        for i in 0..<150 {
            // (Caught: let go early on its way up, raised again on its way down, let go again from near the top.)
            motion.wanted = name == "bustCaught" ? i < 4 || (20..<50).contains(i) : i < 90
            t += 1.0 / 60
            motion.step(t)
            if i % 5 != 4 { continue }
            let f = expected["frames"][k]
            k += 1
            let what = "\(name) frame \(i)"
            let pose = motion.pose(anchor)
            nearPose(pose, f["pose"], what)
            near(motion.progress, f["progress"], "\(what) progress")
            near(motion.handRest(), f["handRest"], "\(what) hand rest")
            near(motion.handTurned(), f["handTurned"], "\(what) hand turned")
            near(motion.hanging(), f["hanging"], "\(what) hanging")
            near(motion.upper, f["upper"], "\(what) upper")
            #expect(motion.resting == (f["resting"] == .bool(true)), "\(what) resting")
            nearPose(Arm3D.liftForearm(shape, pose), f["lifted"], "\(what) lifted")
            let over = Arm3D.forearmOver(shape.radius, pose)
            near(over.from.x, f["over"]["from"][0], what)
            near(over.from.y, f["over"]["from"][1], what)
            near(over.to.x, f["over"]["to"][0], what)
            near(over.to.y, f["over"]["to"][1], what)
            near(over.r, f["over"]["r"], what)
        }
        #expect(k == 30, "\(name) frames")
        for (j, p) in motion.hangHand.enumerated() { near3(p, expected["hang"][j], "\(name) hang \(j)") }
    }
    let a = Arm3D.Shape.of(try model("bust"), x: 0, y: 0)
    let still = Arm3D.Motion(a, wave: false, out: 0, keepHand: false, hang: nil, away: 0)
    let (rest, raised) = (still.keyPose(0, a.rest.s), still.keyPose(1, a.rest.s))
    for (j, p) in Arm3D.blendHands(rest.hand, raised.hand, 0.37).enumerated() { near3(p, oracle["blend"][j], "blend \(j)") }
}

@Test func aHandIsAimedCarriedAndTakenBetweenStancesAsTheReferences() throws {
    let aims: [(Double, Double, Double, Double)] = [(0.3, 0.4, 0.2, 0), (-0.2, -0.9, 0.1, 0.6), (0, 0, 0, 0), (0.9, 0.5, 0.6, -1.2)]
    for (k, (out, up, forward, swivel)) in aims.enumerated() {
        for (j, side) in [1.0, -1.0].enumerated() {
            let e = oracle["aims"][k][j]
            let (du, df) = Arm3D.aimBones(Arm3D.Aim(out: out, up: up, forward: forward, swivel: swivel, hand: nil), side: side, upper: 230, fore: 280)
            near3(du, e["du"], "aim du")
            near3(df, e["df"], "aim df")
            let back = Arm3D.aimOf(du, df, side: side, upper: 230, fore: 280)
            for (name, value) in [("out", back.out), ("up", back.up), ("forward", back.forward), ("swivel", back.swivel)] {
                near(value, e["back"][name], "aim \(k) \(side) \(name)")
            }
        }
    }
    let a = Arm3D.Shape.of(try model("bust"), x: 0, y: 0)
    let hand = drawnHand(a).map { V3($0.x - 300, $0.y - 470, $0.z) }
    let cases: [(V3, V3, Double, Double)] = [(V3(0.2, -0.9, 0.1), V3(0.7, 0.1, 0.3), 0.4, 0), (V3(0.2, -0.9, 0.1), V3(-0.3, 0.8, -0.2), -0.3, 5.9),
                                             (V3(0, 0, 1), V3(0, 0, 1), 0.2, 0.3)]
    for (k, (drawn, df, depth, turned)) in cases.enumerated() {
        let (h, t) = Arm3D.aimHand(hand, drawn: drawn, df: df, depth: depth, turned: turned)
        near(t, oracle["aimHand"][k]["turned"], "aim hand turn")
        for (j, p) in h.enumerated() { near3(p, oracle["aimHand"][k]["hand"][j], "aim hand") }
    }
    for (j, p) in Arm3D.carryHand(hand, drawn: V3(0.2, -0.9, 0.1), df: V3(-0.6, 0.5, 0.4), depth: 0.5).enumerated() {
        near3(p, oracle["carryHand"][j], "carry hand")
    }
    func stance(_ du: V3, _ df: V3, _ hanging: Double, _ handRest: Double) -> Arm3D.Stance {
        Arm3D.Stance(du: Arm3D.norm(du), df: Arm3D.norm(df), upper: 230 + hanging * 10, fore: 280 - hanging * 20,
                     hand: hand.map { V3($0.x * (1 + hanging), $0.y, $0.z) }, handRest: handRest, hanging: hanging)
    }
    let stances = [stance(V3(0.1, 1, 0.05), V3(0, 1, 0.1), 1, 1), stance(V3(-0.6, -0.2, 0.5), V3(0.1, -0.9, 0.3), 0, 0),
                   stance(V3(0.7, 0.3, -0.2), V3(-0.2, -0.7, 0.6), 0, 0.2)]
    for (n, handInTime) in [false, true].enumerated() {
        var transit = Arm3D.Transit()
        transit.handInTime = handInTime
        var wanted = stances[0]
        for i in 0..<120 {
            for (at, to) in [(10, 1), (30, 2), (70, 0)] where i == at {
                wanted = stances[to]
                transit.retarget(wanted)
            }
            let now = transit.pose(wanted, 1.0 / 60)
            if i % 3 != 0 { continue }
            let e = oracle["transit"][n][i / 3]
            let what = "transit \(handInTime) \(i)"
            near3(now.du, e["du"], what)
            near3(now.df, e["df"], what)
            near(now.upper, e["upper"], what)
            near(now.fore, e["fore"], what)
            near(now.handRest, e["handRest"], what)
            near(now.hanging, e["hanging"], what)
            near(transit.left(), e["left"], what)
            #expect(transit.idle == (e["idle"] == .bool(true)), "\(what)")
            for (j, p) in now.hand.enumerated() { near3(p, e["hand"][j], what) }
        }
    }
}

@Test func oneLookWearsAndSwingsAreTheReferences() throws {
    let bust = try model("bust"), figure = try model("figure")
    var third = bust
    third.radius = bust.radius.map { $0 + 3 }
    third.fingers = [0, 9, 7, 8, 6]
    third.hiddenFingers = [0, 2]
    third.fingerProfile = [[1], [2], [3], [4], [5]]
    third.keyProfile = [[6], [7]]
    third.restEnd = 0.5
    third.cuff = 0.7
    var point = bust
    point.hiddenFingers = [0]
    var wave = figure
    wave.cuff = 0.3
    wave.keyProfile = [[1, 2]]
    let looks = [Arm3D.oneLook([("chin", third), ("chest", bust), ("point", point)]), Arm3D.oneLook([("chin", figure), ("wave", wave)]),
                 Arm3D.oneLook([("chin", figure), ("wave", bust)])]
    for (k, look) in looks.enumerated() {
        let e = oracle["looks"][k]
        guard let found = look else { #expect(e == .null, "look \(k)"); continue }
        let (lead, look, isBust) = found
        #expect(Double(lead) == e["lead"].finiteNumber && isBust == (e["bust"] == .bool(true)), "look \(k)")
        let l = e["look"]
        #expect(numbers(look.fingers) == l["fingers"], "look \(k) fingers")
        #expect(.array(look.fingerProfile.map(numbers)) == l["fingerProfile"], "look \(k) finger profile")
        #expect(.array(look.keyProfile.map { $0.map(numbers) ?? .null }) == l["keyProfile"], "look \(k) key profile")
        #expect(numbers(look.hiddenFingers.map(Double.init)) == l["hiddenFingers"], "look \(k) hidden")
        near(look.cuff, l["cuff"], "look cuff")
        near(look.restEnd, l["restEnd"], "look rest end")
    }
    var drawn = bust
    drawn.drawnRadius = bust.radius
    drawn.shortSleeve = 0.3
    drawn.restBand = Arm3D.P2(0.1, 0.2)
    let shaped = Arm3D.Shape.of(drawn, x: 5, y: 7)
    let worn = Arm3D.inLook(shaped, try #require(looks[0]).look)
    let e = oracle["inLook"]
    #expect(worn.drawnRadius == nil && worn.shortSleeve == nil && worn.restBand == nil && e["drawnRadius"] == .null && e["shortSleeve"] == .null)
    near3(worn.rest.s, e["rest"]["s"], "in look keeps its bones")
    #expect(numbers(worn.fingers) == e["fingers"])
    let turns: [([Double], Int, Double)] = [([0.2, 0.5, 0.3], 0, 0.3), ([1, 0, 0], 2, 0.5), ([0.2, 0.8], 1, 0.9)]
    for (k, (shares, to, step)) in turns.enumerated() {
        let got = Arm3D.turnWear(shares, to: to, step: step)
        #expect(got.count == oracle["turnWear"][k].array.count, "turn wear \(k)")
        for (i, s) in got.enumerated() { near(s, oracle["turnWear"][k][i], "turn wear") }
    }
    let wears = [Arm3D.Wear(radius: [10, 9, 8, 7], restEnd: 0.4, ink: 0.2), Arm3D.Wear(radius: [12, 11, 9, 8], restEnd: 0.5, ink: 0.4),
                 Arm3D.Wear(radius: [8, 7], restEnd: 0.6, ink: 0.1)]
    let mixes: [([Double], Int, Int, Double)] = [([0.3, 0.7, 0.4], 0, 1, 0.25), ([0, 0, 1], 0, 1, 0), ([0.6, 0.4, 0], 1, 0, 1)]
    for (k, (shares, of, lead, hung)) in mixes.enumerated() {
        let w = Arm3D.mixedWear(wears, shares: shares, of: of, lead: lead, hung: hung)
        let e = oracle["mixedWear"][k]
        near(w.restEnd, e["restEnd"], "mixed rest end")
        near(w.ink, e["ink"], "mixed ink")
        #expect(w.radius.count == e["radius"].array.count, "mixed radius \(k)")
        for (i, r) in w.radius.enumerated() { near(r, e["radius"][i], "mixed radius") }
    }
    let drawnCases: [([Double], Int, Int, Double)] = [([0.5, 0.5, 0], 0, 1, 0.3), ([0.45, 0.55, 0], 1, 0, 0), ([0.1, 0.3, 0.6], 2, 0, 0.5),
                                                      ([0, 1, 0], 0, -1, 1), ([1, 0, 0], 0, 0, 0.4), ([0.2, 0.2, 0.6], 1, 2, 0)]
    for (k, (shares, drawn, lead, hung)) in drawnCases.enumerated() {
        let (other, led) = Arm3D.wearDrawn(shares, drawn: drawn, lead: lead >= 0 ? lead : nil, hung: hung)
        let e = oracle["wearDrawn"][k]
        near(led, e["lead"], "wear drawn lead")
        if let other {
            #expect(Double(other.of) == e["other"][0].finiteNumber, "wear drawn \(k)")
            near(other.much, e["other"][1], "wear drawn much")
        } else {
            #expect(e["other"] == .null, "wear drawn \(k)")
        }
    }
    var shaved = bust
    shaved.radius = bust.radius.enumerated().map { i, r in r - Double(i % 3) }
    for (k, m) in Arm3D.oneSleeve([bust, third, shaved]).enumerated() {
        #expect(m.radius.count == oracle["oneSleeve"][k].array.count, "one sleeve \(k)")
        for (i, r) in m.radius.enumerated() { near(r, oracle["oneSleeve"][k][i], "one sleeve") }
    }
    let a = Arm3D.Shape.of(bust, x: 0, y: 0)
    let posed = Arm3D.Motion(a, wave: false, out: 0, keepHand: false, hang: nil, away: 0).keyPose(1, a.rest.s)
    nearPose(Arm3D.swung(posed, arm: 0.2, forearm: -0.4, hand: 0.3), oracle["swung"], "swung")
    nearPose(Arm3D.draped(posed, atElbow: 0.1, atWrist: -0.25), oracle["draped"], "draped")
}

/// Three fingers drawn most of the way in to the middle one.
private func squeezed(_ hand: [V3]) -> [V3] {
    var h = hand
    for j in [5, 13, 17] {
        for k in 0..<4 { h[j + k] = h[j + k] + (h[9 + k] - h[j + k]) * 0.6 }
    }
    return h
}

@Test func handsShowTheSameFaceAsTheReferences() throws {
    let h = drawnHand(Arm3D.Shape.of(try model("bust"), x: 100, y: 50))
    let hands = [h, h.map { V3(2 * h[0].x - $0.x, $0.y, $0.z) }, squeezed(h), h.map { V3($0.x, 2 * h[0].y - $0.y, -$0.z) }]
    for (i, a) in hands.enumerated() {
        for (j, b) in hands.enumerated() {
            #expect(Arm3D.sameFace(a, b) == (oracle["sameFace"][i][j] == .bool(true)), "hands \(i) and \(j)")
        }
    }
    // A hand seen edge on, its knuckle line through the wrist, shows neither face.
    // (Made about a wrist at the origin, in small whole numbers, so its turn is exactly none.)
    let at0 = h.map { $0 - h[0] }
    var edge = at0
    edge[5] = V3(1, 2, 0); edge[17] = V3(2, 4, 0)
    #expect(!Arm3D.sameFace(edge, edge) && !Arm3D.sameFace(at0, edge) && Arm3D.sameFace(at0, at0))
}

@Test func anArmTakesTheNextGesturesPictureOnlyOnceOffTheLastAndShowingItsFace() throws {
    let h = drawnHand(Arm3D.Shape.of(try model("bust"), x: 100, y: 50))
    let mirrored = h.map { V3(2 * h[0].x - $0.x, $0.y, $0.z) }
    #expect(Arm3D.takesPicture(near: 0, off: { 0 }, drawn: h, hand: h))
    #expect(!Arm3D.takesPicture(near: 0, off: { 0 }, drawn: h, hand: mirrored), "the other face still showing")
    #expect(!Arm3D.takesPicture(near: 0.01, off: { 0 }, drawn: h, hand: h), "near the last one's drawing")
    #expect(!Arm3D.takesPicture(near: 0, off: { 0.01 }, drawn: h, hand: h), "its hand still the last one's")
}

@Test func betweenGesturesAnArmIsSwitchingByWhatIsLeftOfTheWayNotAtRestNorAiming() {
    func stance(_ du: V3, _ df: V3) -> Arm3D.Stance {
        Arm3D.Stance(du: Arm3D.norm(du), df: Arm3D.norm(df), upper: 230, fore: 280, hand: Array(repeating: .zero, count: 21), handRest: 0, hanging: 0)
    }
    let a = stance(V3(0.1, 1, 0.05), V3(0, 1, 0.1)), b = stance(V3(-0.6, -0.2, 0.5), V3(0.1, -0.9, 0.3))
    var transit = Arm3D.Transit()
    _ = transit.pose(a, 1.0 / 60)
    #expect(Arm3D.switching(transit, aiming: false) == 0)
    transit.retarget(b)
    _ = transit.pose(b, 1.0 / 60)
    let left = Arm3D.switching(transit, aiming: false)
    #expect(left > 0.5 && left == transit.left(), "\(left)")
    #expect(Arm3D.switching(transit, aiming: true) == 0, "aiming")
    for _ in 0..<240 { _ = transit.pose(b, 1.0 / 60) }
    #expect(Arm3D.switching(transit, aiming: false) == 0, "arrived")
}

@Test func snappedWhileItIsLoweredAnArmIsLoweredAfreshAsTheReferences() throws {
    let shape = Arm3D.Shape.of(try model("bust"), x: 100, y: 50)
    var motion = Arm3D.Motion(shape, wave: false, out: 0, keepHand: false, hang: nil, away: 1)
    var t = 0.0
    for i in 0..<90 {
        motion.wanted = i < 30
        if i == 40 { motion.snap(false) }
        if i == 55 { motion.snap(true) }
        if i == 56 { motion.wanted = false }
        t += 1.0 / 60
        motion.step(t)
        near(motion.progress, oracle["snapped"][i], "frame \(i)")
    }
}

@Test func aModelReadsOnlyWhole() throws {
    let bust = oracle["models"]["bust"]
    #expect(Arm3D.ArmModel.read(bust) != nil)
    func without(_ key: String) -> JSONValue { var o = bust.object; o[key] = nil; return .object(o) }
    func with(_ key: String, _ v: JSONValue) -> JSONValue { var o = bust.object; o[key] = v; return .object(o) }
    // Optional fields may be missing or null; a required one may not, nor anything of the wrong kind or length.
    #expect(Arm3D.ArmModel.read(without("palmOutline")) != nil && Arm3D.ArmModel.read(with("restFore", .null)) != nil)
    #expect(Arm3D.ArmModel.read(without("handOutline")) == nil)
    #expect(Arm3D.ArmModel.read(with("upper", .string("230"))) == nil)
    #expect(Arm3D.ArmModel.read(with("skin", numbers([1, 2]))) == nil)
    #expect(Arm3D.ArmModel.read(with("hiddenFingers", numbers([-1]))) == nil)
    // Whole: 21 points to each hand, an even sleeve of at least four with its reach, bones of some length.
    #expect(Arm3D.ArmModel.read(with("hand", .array(Array(bust["hand"].array.prefix(20))))) == nil)
    #expect(Arm3D.ArmModel.read(with("radius", numbers([50, 49]))) == nil)
    let five = Array(bust["restReach"].array.prefix(5))
    #expect(Arm3D.ArmModel.read(with("restReach", .array(five))) == nil, "a reach to each ring")
    var odd = bust.object
    odd["radius"] = numbers([50, 49, 48, 47, 46]); odd["restReach"] = .array(five)
    #expect(Arm3D.ArmModel.read(.object(odd)) == nil, "a sleeve of an odd count")
    odd["radius"] = numbers([50, 49, 48, 47]); odd["restReach"] = .array(Array(five.prefix(4)))
    #expect(Arm3D.ArmModel.read(.object(odd)) != nil)
    #expect(Arm3D.ArmModel.read(with("fore", .number(0))) == nil)
    let figure = try model("figure")
    #expect(figure.restHand?.count == 21 && figure.restFore == 260 && figure.palmOutline == nil)
}

/// Near half a turn, a bone is taken the way round that passes toward you; short of `turnBetween`'s 2.2 radians, the
/// least way, whichever side that passes.
@Test func nearHalfATurnABoneTurnsByWayOfTowardYou() {
    for (angle, long) in [(2.5, true), (2.0, false)] {
        let a = V3(1, 0, 0), b = V3(cos(angle), 0, -sin(angle))
        let r = Arm3D.turnBetween(a, b)
        let to = Arm3D.rotate(a, r), mid = Arm3D.rotate(a, Arm3D.mul(r, 0.5))
        #expect(Arm3D.len(Arm3D.sub(to, b)) < 1e-9, "\(angle) arrives")
        #expect(abs(Arm3D.len(r) - (long ? Arm3D.tau - angle : angle)) < 1e-9, "\(angle) how far")
        #expect(long ? mid.z > 0 : mid.z < 0, "\(angle) by way of \(mid)")
    }
}

/// The helpers the oracle reaches only through meshes and views (4c, 4d), on cases worked by hand.
@Test func theMathHelpersHoldOnCasesWorkedByHand() throws {
    // hypot3 as V8's Math.hypot: an infinity wins over NaN, in any order; NaN otherwise; scaled, so no overflow.
    #expect(Arm3D.hypot3(.nan, .infinity, 0) == .infinity && Arm3D.hypot3(0, .nan, -.infinity) == .infinity)
    #expect(Arm3D.hypot3(.nan, 1, 0).isNaN && Arm3D.hypot3(0, 0, 0) == 0)
    #expect(Arm3D.hypot3(3e300, 4e300, 0) == 5e300 && abs(Arm3D.hypot3(2, 3, 6) - 7) < 1e-12)
    // Catmull–Rom passes through its middle two points.
    let p = [V3(0, 0, 0), V3(1, 2, 3), V3(4, 1, -2), V3(5, 5, 5)]
    #expect(Arm3D.catmull(p[0], p[1], p[2], p[3], 0) == p[1] && Arm3D.catmull(p[0], p[1], p[2], p[3], 1) == p[2])
    // similarity2D finds a quarter turn, doubled, shifted by (10, -5); none for points all in one place.
    let from = [V3(0, 0, 0), V3(1, 0, 0), V3(0, 1, 0), V3(1, 1, 0)]
    let to = from.map { V3(10 - 2 * $0.y, -5 + 2 * $0.x, 0) }
    let (r0, r1) = try #require(Arm3D.similarity2D(from, to))
    for (got, want) in [(r0, V3(0, -2, 10)), (r1, V3(2, 0, -5))] { for k in 0..<3 { #expect(abs(got[k] - want[k]) < 1e-12, "\(got)") } }
    #expect(Arm3D.similarity2D(Array(repeating: V3(3, 4, 0), count: 3), to) == nil)
    // handExactness: a hand turned whole is exact; one off by 3 px of a full 1 and none 5 is half exact; past none, 0.
    let hand = [V3(0, 0, 0), V3(10, 0, 0), V3(0, 10, 0)]
    let turned = hand.map { V3(-$0.y, $0.x, 0) }
    #expect(abs(Arm3D.handExactness(hand, turned, px: 1, full: 1, none: 5) - 1) < 1e-12)
    var off = hand; off[1].y += 3; off[2].y -= 3
    let half = Arm3D.handExactness(hand, off, px: 1, full: 1, none: 5)
    #expect(half > 0 && half < 1, "\(half)")
    off[1].y += 30
    #expect(Arm3D.handExactness(hand, off, px: 1, full: 1, none: 5) == 0)
}
