import FigureJSONValue
import Foundation
import Metal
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
        ("bustCaught", "bust", false, 0, false, false, -1), ("bustHeldLoop", "bust", false, 0, false, false, 1),
        ("bustWaveLoop", "bust", true, 0, false, false, 0), ("figureWaveLoop", "figure", true, 1, true, false, 1),
    ]
    for (name, modelName, wave, side, keep, hang, away) in cases {
        let shape = Arm3D.Shape.of(try model(modelName), x: 100, y: 50)
        let rest = Arm3D.Bones(s: shape.rest.s, e: V3(shape.rest.e.x + 20, shape.rest.e.y - 10, 5), w: V3(shape.rest.w.x + 30, shape.rest.w.y - 30, 10))
        let hung = hang ? Arm3D.Hang(rest: rest, upper: 220, fore: 270) : nil
        var motion = Arm3D.Motion(shape, wave: wave, out: side, keepHand: keep, hang: hung, away: away)
        if name.hasSuffix("Loop") { motion.loop = 3.4 }
        let anchor = shape.rest.s
        let expected = oracle[name]
        #expect(expected != .null, "\(name)")
        nearPose(motion.keyPose(0, anchor), expected["key0"], "\(name) key 0")
        nearPose(motion.keyPose(1, anchor), expected["key1"], "\(name) key 1")
        nearPose(Arm3D.wornOn(motion, shape), expected["worn"], "\(name) worn")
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
            let over = Arm3D.forearmOver(shape.radius, shape.foreShift, pose)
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

@Test func whatAGestureDrawsUnderItsArmFadesAsTheArmIsPutOffIt() {
    // (arm3d.test.ts's own cases.)
    let cases: [(Double, V3, Bool, Double, Double)] = [
        (0, V3(25, 100, 40), true, 0.01, 0),
        (0, V3(25, 105, 40), true, 0.01, 0),
        (0, V3(25, 107, 40), true, 0.01, 0.1),
        (0.45, V3(25, 105, 0), true, 0.01, 0.55),
        (0.45, V3(25, 103, 0), true, 0.01, 0.35),
        (0.95, V3(-30, 100, 0), true, 0.02, 1),
        (0.45, V3(60, 140, 0), false, 0.01, 0.45),
        (0.45, V3(40, 100, 0), false, 0.01, 0.35),
        (0.05, V3(0, 100, 0), false, 0.01, 0),
        (0, V3(60, 140, 0), false, 0.01, 0),
    ]
    for (before, e, put, dt, after) in cases {
        let now = Arm3D.bared(before, elbow: e, hangs: V3(0, 100, 9), drawn: V3(50, 100, -9), upper: 100, put: put, dt: dt)
        #expect(abs(now - after) < 1e-9, "\(before) \(e) \(put): \(now)")
    }
}

@Test func whatAGestureKeepsOfTheHangingSleeveHangsWithTheArm() {
    // (arm3d.test.ts's own cases.) The body leans: a turn and a shift.
    typealias P = Arm3D.P2
    let placed = { (p: V3) in V3(p.x * cos(0.1) - p.y * sin(0.1) + 30, p.x * sin(0.1) + p.y * cos(0.1) - 5, p.z) }
    let rest = [P(100, 90), P(100, 120), P(110, 160), P(90, 200), P(105, 215), P(100, 280)]
    let was = Arm3D.Bones(s: V3(100, 100, 0), e: V3(100, 200, 5), w: V3(90, 300, 9))
    let now = Arm3D.Bones(s: V3(118, 104, 0), e: V3(95, 203, 5), w: V3(70, 300, 9))
    let cases: [(Double, [P])] = [
        (1, [P(120.515, 94.534), P(113.829, 123.861), P(113.941, 165.663), P(85.188, 201.107), P(97.674, 218.54), P(82.906, 281.818)]),
        (0.4, [P(120.515, 94.534), P(116.044, 124.175), P(119.663, 165.375), P(93.825, 202.234), P(106.876, 219.061), P(94.091, 282.878)]),
        (0, [P(120.515, 94.534), P(117.52, 124.384), P(123.477, 165.182), P(99.584, 202.986), P(113.011, 219.408), P(101.547, 283.585)]),
    ]
    for (share, at) in cases {
        for (i, r) in rest.enumerated() {
            let p = Arm3D.hungPoint(r, at: r, was: was, now: now, share: share, placed: placed) ?? r
            let q = placed(V3(p.x, p.y, 0))
            #expect(abs(q.x - at[i].x) < 2e-3 && abs(q.y - at[i].y) < 2e-3, "\(share) \(i): \(q)")
        }
    }
}

@Test func aHeldForearmsCutGoesWithItsOwnBone() {
    // (arm3d.test.ts's own cases.)
    let c = Arm3D.boneCarry(V3(95, 203, 5), V3(70, 300, 9), V3(100, 200, 5), V3(180, 110, 9))
    let carried: [Double] = [-1.069364161849711, -0.5491329479768786, 90.11560693641617, 469.2485549132948]
    for i in 0..<4 { #expect(abs(c[i] - carried[i]) < 1e-9, "\(c)") }
    let s = Arm3D.upperSide(V3(60, 90, 0), V3(100, 200, 5), V3(180, 110, 9))
    #expect(abs(s.x + 0.9822046873332094) < 1e-9 && abs(s.y + 0.18781361021148693) < 1e-9 && abs(s.z - 135.78319077561835) < 1e-9, "\(s)")
    let folded = Arm3D.upperSide(V3(100, 100, 0), V3(100, 200, 5), V3(100, 150, 9))
    #expect(folded.x == 0 && folded.y == 0 && folded.z == 0)
}

@Test func aBustsHeldArmIsCutWhereItsGestureDrawsNone() throws {
    // (arm3d.test.ts's own cases.)
    func picture(_ f: (Int, Int) -> [UInt8]) -> [UInt8] { (0..<100).flatMap { f($0 % 10, $0 / 10) } }
    let on = Arm3D.HeldOn(gesture: picture { x, _ in [90, 90, 90, x < 5 ? 255 : x == 5 ? 60 : 0] },
                          body: picture { x, y in [200, 180, 160, y < 3 && x > 7 ? 0 : 255] },
                          under: [UInt8](repeating: 0, count: 400),
                          portrait: picture { _, y in [y > 7 ? 170 : 200, 180, 160, 255] })
    // Two pixels wide, twenty high: down its left side its line runs down, on the right it comes in halfway.
    let ground = (pixels: (0..<20).flatMap { [10, 20, 0, 255, 30, $0 < 10 ? 5 : 40, 0, 255] as [UInt8] }, rect: Arm3D.Rect(x: 104, y: 203, w: 2, h: 20))
    let places = [[104, 203], [105, 203], [90, 260], [20, 203], [116, 210], [111, 210], [102, 210], [118, 202], [116, 217], [116, 200], [130, 210], [105, 222], [105, 223], [104, 215]]
    let cuts: [[UInt8]] = [[10, 20, 0], [30, 5, 0], [10, 20, 0], [0, 0, 0], [30, 5, 255], [30, 5, 168], [10, 20, 0], [30, 5, 0], [30, 40, 244], [30, 5, 0], [30, 5, 255], [30, 40, 0], [65, 5, 0], [10, 20, 0]]
    // (A forearm that swings off its drawing is not cut by it.)
    for forearm in [(Arm3D.P2(110, 200), Arm3D.P2(110, 220)), nil] {
        let cut = try #require(Arm3D.heldClip(ground, on, (10, 10), Arm3D.Rect(x: 100, y: 200, w: 20, h: 20), forearm: forearm))
        #expect(cut.rect == Arm3D.Rect(x: 20, y: 120, w: 180, h: 180))
        for (at, want) in zip(places, cuts) {
            let o = ((at[1] - 120) * 180 + at[0] - 20) * 4
            #expect(Array(cut.pixels[o..<o + 3]) == [want[0], want[1], forearm == nil ? 0 : want[2]], "\(at)")
        }
    }
    var under = [UInt8](repeating: 0, count: 64)
    under[3] = 200
    Arm3D.bodyOver(&under, Arm3D.Rect(x: 0, y: 0, w: 4, h: 4), [0, 0, 0, 90, 0, 0, 0, 180, 0, 0, 0, 0, 0, 0, 0, 0], (2, 2), Arm3D.Rect(x: 1, y: 0, w: 2, h: 4))
    #expect(stride(from: 3, to: 64, by: 4).map { under[$0] } == [200, 90, 180, 0, 0, 90, 180, 0, 0, 0, 0, 0, 0, 0, 0, 0])
}

@Test func aGestureIsHeldOffWhereItIsDrawnAsTheReferences() throws {
    let a = Arm3D.Shape.of(try model("bust"), x: 0, y: 0)
    let hand = drawnHand(a).map { V3($0.x - 300, $0.y - 470, $0.z) }
    let drawn = (du: Arm3D.norm(V3(-0.6, -0.2, 0.5)), df: Arm3D.norm(V3(0.1, -0.9, 0.3)))
    func off(_ text: String) throws -> JSONValue { try JSONDecoder().decode(JSONValue.self, from: Data(text.utf8)) }
    let offs = [#"{"out":0.1,"up":-0.08,"forward":0.05,"swivel":0.2}"#, #"{"out":-0.2,"up":0.4}"#]
    for (k, text) in offs.enumerated() {
        for (j, side) in [1.0, -1.0].enumerated() {
            let e = oracle["held"][k][j]
            let held = try #require(Arm3D.heldOff(try off(text), drawn: drawn, side: side, upper: 230, fore: 280))
            for (name, value) in [("out", held.aim.out), ("up", held.aim.up), ("forward", held.aim.forward), ("swivel", held.aim.swivel)] {
                near(value, e["aim"][name], "held \(k) \(side) \(name)")
            }
            for (m, modelled) in [false, true].enumerated() {
                for (h, hanging) in [1.0, 0.6, 0.0].enumerated() {
                    let own = Arm3D.Stance(du: drawn.du, df: drawn.df, upper: 230, fore: 280, hand: hand, handRest: 0, hanging: hanging)
                    let now = Arm3D.heldStance(own, held, modelled: modelled)
                    let want = e["stances"][m][h]
                    near3(now.du, want["du"], "held du")
                    near3(now.df, want["df"], "held df")
                    for (i, p) in now.hand.enumerated() { near3(p, want["hand"][i], "held hand") }
                    #expect((now == own) == (hanging == 1), "hanging it is not moved, to the last bit")
                }
            }
        }
    }
    // Nowhere else, or written wrong: as drawn.
    for text in ["{}", #""x""#, #"{"out":0,"up":0.0}"#, #"{"out":0.1}"#, #"{"out":0.1,"up":"0"}"#, #"{"out":0.1,"up":0,"forward":null}"#] {
        #expect(Arm3D.heldOff(try off(text), drawn: drawn, side: 1, upper: 230, fore: 280) == nil, "\(text)")
    }
    #expect(Arm3D.heldOff(nil, drawn: drawn, side: 1, upper: 230, fore: 280) == nil)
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
    let wears = [Arm3D.Wear(radius: [10, 9, 8, 7], foreShift: nil, restEnd: 0.4, ink: 0.2), Arm3D.Wear(radius: [12, 11, 9, 8], foreShift: nil, restEnd: 0.5, ink: 0.4),
                 Arm3D.Wear(radius: [8, 7], foreShift: nil, restEnd: 0.6, ink: 0.1)]
    let mixes: [([Double], Int, Int, Double)] = [([0.3, 0.7, 0.4], 0, 1, 0.25), ([0, 0, 1], 0, 1, 0), ([0.6, 0.4, 0], 1, 0, 1)]
    for (k, (shares, of, lead, hung)) in mixes.enumerated() {
        let w = Arm3D.mixedWear(wears, shares: shares, of: of, lead: lead, hung: hung)
        let e = oracle["mixedWear"][k]
        near(w.restEnd, e["restEnd"], "mixed rest end")
        near(w.ink, e["ink"], "mixed ink")
        #expect(w.radius.count == e["radius"].array.count, "mixed radius \(k)")
        for (i, r) in w.radius.enumerated() { near(r, e["radius"][i], "mixed radius") }
    }
    var aside = wears
    aside[0].foreShift = [0, -6]
    aside[2] = Arm3D.Wear(radius: [13, 12, 9, 7], foreShift: [0, 4], restEnd: 0.3, ink: 0.3)
    let asideMixes: [([Double], Int, Int, Double)] = [([0.3, 0.5, 0.4], 0, 1, 0.25), ([0, 1, 0], 1, 0, 0.6), ([0, 0, 1], 2, 1, 0), ([0, 0, 0], 1, 2, 0.5)]
    for (k, (shares, of, lead, hung)) in asideMixes.enumerated() {
        let w = Arm3D.mixedWear(aside, shares: shares, of: of, lead: lead, hung: hung)
        let e = oracle["mixedAside"][k]
        near(w.restEnd, e["restEnd"], "mixed rest end, a sleeve aside")
        let shift = try #require(w.foreShift, "one of them is off its bone")
        for (i, s) in shift.enumerated() { near(s, e["foreShift"][i], "mixed aside") }
    }
    #expect(Arm3D.mixedWear(wears, shares: [0.5, 0.5, 0], of: 0, lead: 1, hung: 0.4).foreShift == nil, "none of them off its bone")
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
    // Larger: only a flat hand's, as far as one is made so.
    let larger = turned.map { $0 * 1.4 }
    #expect(Arm3D.handExactness(hand, larger, px: 1, full: 1, none: 3) == 0)
    #expect(abs(Arm3D.handExactness(hand, larger, px: 1, full: 1, none: 3, flat: true) - 1) < 1e-12)
    #expect(Arm3D.handExactness(hand, turned.map { $0 * 2.2 }, px: 1, full: 1, none: 3, flat: true) == 0)
    var off = hand; off[1].y += 3; off[2].y -= 3
    let half = Arm3D.handExactness(hand, off, px: 1, full: 1, none: 5)
    #expect(half > 0 && half < 1, "\(half)")
    off[1].y += 30
    #expect(Arm3D.handExactness(hand, off, px: 1, full: 1, none: 5) == 0)
}

/// A mesh as the fixture sums it up: counts, sums weighted `1 + i % 7` and every 211th vertex.
private func sameMesh(_ m: Arm3D.Mesh, _ e: JSONValue, _ what: String, sourceLocation: SourceLocation = #_sourceLocation) {
    func sum(_ a: [Double]) -> Double {
        var s = 0.0
        for (i, x) in a.enumerated() { s += x * Double(1 + i % 7) }
        return s
    }
    func close(_ a: Double, _ b: JSONValue, _ part: String) {
        guard let b = b.finiteNumber else { Issue.record("\(what) \(part): \(b)", sourceLocation: sourceLocation); return }
        #expect(abs(a - b) <= 1e-8 * abs(b) + 1e-6, "\(what) \(part): \(a) against \(b)", sourceLocation: sourceLocation)
    }
    #expect(Double(m.count) == e["n"].finiteNumber, "\(what) vertices", sourceLocation: sourceLocation)
    #expect(Double(m.idx.count) == e["idx"].finiteNumber, "\(what) indices", sourceLocation: sourceLocation)
    close(sum(m.idx.map { Double($0) }), e["idxSum"], "idx")
    close(sum(m.pos), e["pos"], "pos")
    close(sum(m.nrm), e["nrm"], "nrm")
    close(sum(m.uv), e["uv"], "uv")
    for (name, part) in [("along", m.along), ("tip", m.tip), ("part", m.part), ("face", m.face), ("own", m.own)] {
        if let part { close(sum(part), e[name], name) } else { #expect(e[name] == .null, "\(what) \(name)", sourceLocation: sourceLocation) }
    }
    for (name, value) in [("gained", m.gained), ("tubes", m.tubes), ("elbow", m.elbow)] {
        #expect(value.map { Double($0) } == e[name].finiteNumber, "\(what) \(name)", sourceLocation: sourceLocation)
    }
    if let t = m.twist { close(t, e["twist"], "twist") } else { #expect(e["twist"] == .null, "\(what) twist", sourceLocation: sourceLocation) }
    #expect(!e["pick"].array.isEmpty, "\(what) picks", sourceLocation: sourceLocation)
    for (k, p) in e["pick"].array.enumerated() { near3(m.vertex(k * 211), p, "\(what) vertex \(k * 211)", sourceLocation: sourceLocation) }
    for (k, uv) in e["pickUv"].array.enumerated() {
        near(m.uv[k * 211 * 2], uv[0], "\(what) uv \(k * 211)", sourceLocation: sourceLocation)
        near(m.uv[k * 211 * 2 + 1], uv[1], "\(what) uv \(k * 211)", sourceLocation: sourceLocation)
    }
}

@Test func aBareForearmTakesNoColourFromWhereNeitherPictureHasAny() throws {
    let bust = try model("bust")
    let w = 480, h = 760, x = 200, y = 480
    // The gesture drew nothing there, and the portrait ends at the forearm's middle.
    let none = [UInt8](repeating: 0, count: w * h * 4)
    var whole = none
    for i in 0..<(w * h) where i % w >= x {
        whole.replaceSubrange((i * 4)..<(i * 4 + 4), with: [200, 150, 140, i % w == x + 4 ? 128 : 255] as [UInt8])
    }
    let hand = Arm3D.split(none, w, h, bust, 1, Arm3D.PortraitOn(whole: whole, arm: none, near: none), portraitOnly: false).hand
    func at(_ column: Int) -> [UInt8] {
        let i = (y * w + column) * 4
        return Array(hand[i..<(i + 4)])
    }
    #expect(at(x + 6) == [200, 150, 140, 255])
    #expect(at(x + 4) == [200, 150, 140, 128], "half there, half taken")
    #expect(at(x - 4) == [0, 0, 0, 0])
}

@Test func aHandPaintedAwayInItsArmsPictureIsWholeAllTheSameInItsSkin() throws {
    var bust = try model("bust")
    let cx = bust.hand[0].x.rounded(), cy = bust.hand[0].y.rounded()
    bust.handOutline = [[Arm3D.P2(cx - 20, cy - 20), Arm3D.P2(cx + 20, cy - 20), Arm3D.P2(cx + 20, cy + 20), Arm3D.P2(cx - 20, cy + 20)]]
    bust.skin = V3(240, 210, 200)
    let w = 480, h = 760, x = Int(cx), y = Int(cy)
    let none = [UInt8](repeating: 0, count: w * h * 4)
    let on = Arm3D.PortraitOn(whole: none, arm: none, near: none)
    func at(_ from: [UInt8], _ column: Int) -> [UInt8] {
        let i = (y * w + column) * 4
        return Array(from[i..<(i + 4)])
    }
    let made = Arm3D.split(none, w, h, bust, 1, on, portraitOnly: false)
    #expect(at(made.hand, x) == [240, 210, 200, 255])
    #expect(at(made.arm, x) == [0, 0, 0, 0], "no cloth of it")
    // Along its outline, which can take in what is no hand, only what was drawn.
    #expect(at(made.hand, x + 19)[3] == 0)
    // Half drawn, it is that over its skin.
    var drawn = none
    for i in 0..<(w * h) { drawn.replaceSubrange((i * 4)..<(i * 4 + 4), with: [90, 80, 70, 128] as [UInt8]) }
    let half = Arm3D.split(drawn, w, h, bust, 1, on, portraitOnly: false)
    #expect(at(half.hand, x) == [165, 145, 135, 255])
}

@Test func aHandPaintedAwayInItsOwnWholePictureIsMadeGoodInItsSkin() throws {
    var bust = try model("bust")
    bust.handOutline = [[Arm3D.P2(40, 50), Arm3D.P2(80, 50), Arm3D.P2(80, 90), Arm3D.P2(40, 90)]]
    bust.skin = V3(240, 210, 200)
    // The picture's corner at (30, 40) of the gesture's layer, two pixels to a unit.
    let w = 120, h = 120, row = 60 * 120
    let texel: [UInt8] = [90, 80, 70, 255]
    var pixels = [UInt8](repeating: 0, count: w * h * 4)
    for i in pixels.indices { pixels[i] = texel[i % 4] }
    let whole = pixels
    Arm3D.wholeHand(&pixels, w, h, bust, 2, Arm3D.P2(30, 40))
    #expect(pixels == whole)
    pixels[(row + 60) * 4 + 3] = 0
    pixels[(row + 62) * 4 + 3] = 128
    pixels[(row + 24) * 4 + 3] = 0
    pixels[(row + 10) * 4 + 3] = 0
    Arm3D.wholeHand(&pixels, w, h, bust, 2, Arm3D.P2(30, 40))
    func at(_ column: Int) -> [UInt8] {
        let i = (row + column) * 4
        return Array(pixels[i..<(i + 4)])
    }
    #expect(at(60) == [240, 210, 200, 255])
    #expect(at(62) == [165, 145, 135, 255])
    #expect(at(24)[3] == 0, "along its outline, which can take in what is no hand")
    #expect(at(10)[3] == 0, "beside the hand")
}

@Test func whatAHandsOutlineBitOffItIsGivenBackAndWhatOnlyLiesBesideItIsNot() throws {
    var bust = try model("bust")
    bust.skin = V3(240, 210, 200)
    bust.shade = V3(200, 150, 145)
    let w = 100, h = 100, fw = 140, fh = 120
    var full = [UInt8](repeating: 0, count: fw * fh * 4)
    var hand = [UInt8](repeating: 0, count: w * h * 4)
    // The gesture's layer at (20, 10) of the whole hand's picture, both in the layer's places here.
    func paint(_ xs: Range<Int>, _ ys: Range<Int>, _ c: [UInt8]) {
        for y in ys { for x in xs { for i in 0..<4 { full[((y + 10) * fw + x + 20) * 4 + i] = c[i] } } }
    }
    func cut(_ xs: Range<Int>, _ ys: Range<Int>, _ c: [UInt8]) {
        for y in ys { for x in xs { for i in 0..<4 { hand[(y * w + x) * 4 + i] = c[i] } } }
    }
    let skin: [UInt8] = [240, 210, 200, 255]
    let shade: [UInt8] = [200, 150, 145, 255]
    let line: [UInt8] = [110, 60, 55, 255]
    let none: [UInt8] = [0, 0, 0, 0]
    paint(-20..<120, -10..<110, [120, 90, 200, 255])
    paint(20..<80, 20..<80, skin)
    cut(20..<80, 20..<80, skin)
    // A knuckle, its line outside it, and a hole in the palm's shadow.
    paint(80..<82, 28..<40, line)
    cut(70..<80, 30..<38, none)
    paint(40..<48, 50..<58, shade)
    cut(40..<48, 50..<58, none)
    // (The soft edge of the cut, in another colour.)
    cut(69..<70, 33..<34, [90, 90, 90, 200])
    // (A crease of the cloth behind that ends at its line.)
    paint(82..<90, 34..<35, [100, 85, 85, 255])
    // White cloth between the fingers, a neck running off the picture, a cheek the hand touches, and below the wrist.
    paint(55..<60, 50..<55, [252, 252, 252, 255])
    cut(55..<60, 50..<55, none)
    paint(-20..<20, 20..<60, skin)
    paint(80..<90, 45..<55, skin)
    cut(45..<50, 73..<78, none)
    let before = hand
    let map = SIMD4<Double>(20 / Double(fw), 10 / Double(fh), Double(w) / Double(fw), Double(h) / Double(fh))
    Arm3D.mendHand(&hand, w, h, full, fw, fh, map, bust, wrist: Arm3D.P2(50, 75), knuckle: Arm3D.P2(50, 35))
    func at(_ x: Int, _ y: Int) -> [UInt8] {
        let i = (y * w + x) * 4
        return Array(hand[i..<(i + 4)])
    }
    #expect(at(75, 33) == skin)
    #expect(at(81, 33) == line, "its line with it")
    #expect(at(69, 33) == skin, "and the soft edge there was")
    #expect(at(43, 53) == shade)
    var changed = 0
    for p in 0..<(w * h) where hand[(p * 4)..<(p * 4 + 4)] != before[(p * 4)..<(p * 4 + 4)] { changed += 1 }
    let expected = 10 * 8 + 2 * 12 + 1 + 8 * 8
    #expect(changed == expected, "nothing else")
}

@Test func aKnuckleGivenBackAtTheEdgeOfItsDrawingHasTheLightAndTheLineAlongIt() throws {
    var bust = try model("bust")
    bust.skin = V3(240, 210, 200)
    bust.shade = V3(200, 150, 145)
    let w = 100, h = 100
    let skin: [UInt8] = [240, 210, 200, 255]
    let light: [UInt8] = [255, 254, 255, 255]
    let line: [UInt8] = [110, 60, 55, 255]
    func soft(_ a: UInt8) -> [UInt8] { [110, 60, 55, a] }
    let none: [UInt8] = [0, 0, 0, 0]
    func paint(_ on: inout [UInt8], _ xs: Range<Int>, _ ys: Range<Int>, _ c: [UInt8]) {
        for y in ys { for x in xs { for i in 0..<4 { on[(y * w + x) * 4 + i] = c[i] } } }
    }
    var full = [UInt8](repeating: 0, count: w * h * 4)
    paint(&full, 20..<80, 20..<80, skin)
    var hand = full
    paint(&hand, 70..<80, 30..<44, none)
    paint(&full, 80..<82, 28..<38, light)
    paint(&full, 82..<83, 28..<38, line)
    paint(&full, 83..<84, 28..<38, soft(172))
    paint(&full, 84..<85, 28..<38, soft(52))
    paint(&full, 85..<86, 28..<38, [0, 0, 0, 1])
    // White cloth, which runs on a little further; and on her other side a lock of blue hair, and gauze past it.
    paint(&full, 80..<87, 38..<60, light)
    paint(&hand, 20..<30, 30..<44, none)
    paint(&full, 17..<20, 28..<38, [150, 170, 240, 255])
    paint(&full, 10..<20, 38..<46, [255, 254, 255, 200])
    Arm3D.mendHand(&hand, w, h, full, w, h, SIMD4<Double>(0, 0, 1, 1), bust, wrist: Arm3D.P2(50, 75), knuckle: Arm3D.P2(50, 35))
    func at(_ x: Int, _ y: Int) -> [UInt8] {
        let i = (y * w + x) * 4
        return Array(hand[i..<(i + 4)])
    }
    let wanted: [(Int, [UInt8])] = [(75, skin), (80, light), (81, light), (82, line), (83, soft(172)), (84, soft(52)), (85, none)]
    for (x, c) in wanted { #expect(at(x, 33) == c, "\(x)") }
    for x in [80, 82, 85] { #expect(at(x, 42) == none, "the cloth is not the hand's") }
    #expect(at(25, 33) == skin)
    for (x, y) in [(19, 33), (18, 33), (19, 41)] { #expect(at(x, y) == none, "nor the hair and the gauze") }
}

@Test func howSmallHowNearItsColourAndHowFarShutInByTheHandAPatchMustBeToBeTheHands() throws {
    var bust = try model("bust")
    bust.skin = V3(240, 210, 200)
    bust.shade = V3(200, 150, 145)
    let w = 100, h = 100
    let skin: [UInt8] = [240, 210, 200, 255]
    func paint(_ on: inout [UInt8], _ at: [Int], _ c: [UInt8]) {
        for v in at[1]..<(at[1] + at[3]) { for u in at[0]..<(at[0] + at[2]) { for i in 0..<4 { on[(v * w + u) * 4 + i] = c[i] } } }
    }
    var full = [UInt8](repeating: 0, count: w * h * 4)
    var hand = [UInt8](repeating: 0, count: w * h * 4)
    paint(&full, [0, 0, w, h], [120, 90, 200, 255])
    paint(&full, [15, 5, 85, 90], skin)
    paint(&hand, [15, 5, 85, 90], skin)
    // [x, y, w, h], its colour, and whether it is given back. The hand is 40 long: a tenth of its square is 160.
    let patches: [(at: [Int], colour: [UInt8], given: Bool)] = [
        ([20, 10, 12, 13], skin, true),
        ([40, 10, 13, 13], skin, false),
        ([20, 30, 2, 1], skin, true),
        ([30, 30, 1, 1], skin, false),
        // To the picture's edge.
        ([94, 10, 6, 6], skin, false),
        // A yellow, a cold white, and what the picture itself has see-through.
        ([20, 40, 6, 6], [240, 230, 160, 255], false),
        ([30, 40, 6, 6], [225, 205, 222, 255], false),
        ([40, 40, 6, 6], [240, 210, 200, 240], false),
        // Ten square, three deep in the hand (18 of the 44 about it are the hand's) and two deep (16).
        ([8, 50, 10, 10], skin, true),
        ([7, 70, 10, 10], skin, false),
    ]
    for patch in patches {
        paint(&full, patch.at, patch.colour)
        paint(&hand, patch.at, [0, 0, 0, 0])
    }
    let cut = hand
    let nowhere = Double.infinity
    let maps: [SIMD4<Double>] = [SIMD4(-nowhere, 0, nowhere, 1), SIMD4(0, -nowhere, 1, nowhere)]
    for map in maps { Arm3D.mendHand(&hand, w, h, full, w, h, map, bust, wrist: Arm3D.P2(50, 95), knuckle: Arm3D.P2(50, 55)) }
    #expect(hand == cut, "a picture that lies nowhere gives nothing")
    Arm3D.mendHand(&hand, w, h, full, w, h, SIMD4<Double>(0, 0, 1, 1), bust, wrist: Arm3D.P2(50, 95), knuckle: Arm3D.P2(50, 55))
    for patch in patches {
        let alpha: UInt8 = hand[(patch.at[1] * w + patch.at[0]) * 4 + 3]
        #expect((alpha == 255) == patch.given, "\(patch.at)")
    }
}

/// `out.away`: a bust's arm on its way up, by how much of the way it has come, how exactly it is held, how far it hangs and how its hand is
/// turned by itself; a figure's, never.
@Test func howFarAnArmIsFromItsDrawingIsAsTheReferences() throws {
    for (m, name) in ["bust", "figure"].enumerated() {
        let shape = Arm3D.Shape.of(try model(name), x: 100, y: 50)
        let motion = Arm3D.Motion(shape, wave: false, out: 0, keepHand: false, hang: nil, away: 0)
        let hung = motion.keyPose(0, shape.rest.s), raised = motion.keyPose(1, shape.rest.s)
        // How far up, how exactly, how far hanging, the hand's own turn.
        let steps: [[Double]] = [[0, 0, 1, 0], [0.1, 0, 0.95, 0], [0.6, 0, 0, 0], [0.8, 0.1, 0.05, 0.6], [0.8, 0.1, 0, -0.65], [0.9, 0.3, 0, 0.7], [1, 1, 0, 0]]
        for (i, step) in steps.enumerated() {
            let k: Double = step[0]
            func on(_ a: V3, _ b: V3) -> V3 { a + (b - a) * k }
            var pose = hung
            pose.s = on(hung.s, raised.s)
            pose.e = on(hung.e, raised.e)
            pose.w = on(hung.w, raised.w)
            let hand: [V3] = zip(hung.hand, raised.hand).map { on($0, $1) }
            let c: Double = cos(step[3]), s: Double = sin(step[3])
            let at: V3 = hand[0]
            pose.hand = hand.map { (q: V3) -> V3 in
                let x: Double = q.x - at.x, y: Double = q.y - at.y
                return V3(at.x + c * x - s * y, at.y + s * x + c * y, q.z)
            }
            let away = Arm3D.away(shape, drawn: raised.hand, pose, exact: step[1], hanging: step[2])
            near(away.x, oracle["away"][m][i][0], "\(name) \(i) hand")
            near(away.y, oracle["away"][m][i][1], "\(name) \(i) forearm")
        }
    }
}

/// How far off its bone the reference's shifted sleeves lie.
private let sleeveShift: [Double] = [0, -4, -13, -20, -22, -24, -25, -26, -28, -29, -30, -14]

@Test func aSleeveOffItsBoneIsTouchedWhereItLies() throws {
    for (m, name) in ["bust", "shifted", "shiftedBare"].enumerated() {
        let shape = Arm3D.Shape.of(try #require(Arm3D.ArmModel.read(oracle["meshModels"][name])), x: 100, y: 50)
        let pose = Arm3D.Motion(shape, wave: false, out: 0, keepHand: false, hang: nil, away: 0).keyPose(1, shape.rest.s)
        for (k, rest) in [0.0, 0.4].enumerated() {
            let got = (0..<(27 * 23)).map { i -> String in
                let at = Arm3D.P2(220 + Double(i % 27) * 12, 480 + Double(i / 27) * 14)
                switch Arm3D.touched(shape, pose, at: at, rest: rest) {
                case .fore: return "f"
                case .upper: return "u"
                case nil: return "-"
                }
            }
            #expect(got.joined() == oracle["touched"][m][k].string, "\(name) at \(rest)")
        }
    }
}

@Test func aSleeveOffItsBoneIsReadAsTheReferenceChecksIt() throws {
    func reads(_ shift: JSONValue) -> Bool {
        var fields = oracle["meshModels"]["shifted"].object
        fields["foreShift"] = shift
        return Arm3D.ArmModel.read(.object(fields)) != nil
    }
    func list(_ of: [Double]) -> JSONValue { .array(of.map { .number($0) }) }
    #expect(reads(list(sleeveShift)))
    let bad: [JSONValue] = [.null, .array([]), list(Array(sleeveShift.dropLast())), list(sleeveShift.map { $0 + 1 }), .array(sleeveShift.map { .string("\($0)") }), .number(3)]
    for shift in bad { #expect(!reads(shift), "\(shift)") }
    // Of no widths, or one, half as many are none.
    for widths in [[], [20.0]] {
        var fields = oracle["meshModels"]["shifted"].object
        fields["radius"] = list(widths)
        fields["foreShift"] = list([])
        #expect(Arm3D.ArmModel.read(.object(fields)) == nil)
    }
}

@Test func aSleeveDrawnWiderOfOtherLengthsReadsAsNoModel() throws {
    func reads(_ drawn: JSONValue) -> Bool {
        var fields = oracle["meshModels"]["shifted"].object
        fields["drawnRadius"] = drawn
        return Arm3D.ArmModel.read(.object(fields)) != nil
    }
    #expect(reads(oracle["meshModels"]["shifted"]["radius"]))
    for widths in [[], [5.0], [5, 5]] { #expect(!reads(.array(widths.map { .number($0) }))) }
}

@Test func everyKindOfArmIsMeshedAsTheReferences() throws {
    for name in ["bust", "figure", "short", "worn", "bare", "lined", "shifted", "shiftedBare", "shiftedFigure", "palmed"] {
        let model = try #require(Arm3D.ArmModel.read(oracle["meshModels"][name]), "\(name) reads")
        var shape = Arm3D.Shape.of(model, x: 100, y: 50)
        shape.worn = name == "worn"
        let out = shape.restFore == nil ? 0.0 : -1.0
        var motion = Arm3D.Motion(shape, wave: false, out: out, keepHand: false, hang: nil, away: out)
        var poses = [motion.keyPose(0, shape.rest.s), motion.keyPose(1, shape.rest.s)]
        for i in 0..<40 {
            motion.wanted = true
            motion.step(Double(i) / 60)
        }
        poses.append(motion.pose(shape.rest.s))
        near(Arm3D.capReach(shape), oracle["meshes"]["\(name)Cap"], "cap reach")
        // On its way to another gesture's cuff, a bare forearm's place in the picture is where it lies at the drawn pose.
        for cuff in [1.0, 0.59, 0.15] {
            var partWay = shape
            partWay.cuff = cuff
            let raised = poses[1], wrist = Arm3D.wristMesh(partWay, raised, rest: 0), n = wrist.pos.count / 3
            func anew(_ bare: Bool) -> (uv: [Float], wt: [Float]) {
                Arm3D.wristPicAnew(partWay, hand: raised.hand, fore: (raised.e, raised.w), picture: SIMD4(100, 200, 1 / 400, 1 / 500), bare: bare)
            }
            let (uv, wt) = anew(Arm3D.wristBare(partWay, raised, rest: 0))
            try #require(uv.count == n * 2 && wt.count == n && wt.contains { $0 > 0.9 }, "\(name) cuff \(cuff)")
            for i in 0..<n {
                let u: Double = (wrist.pos[i * 3] - 100) / 400, v: Double = (wrist.pos[i * 3 + 1] - 200) / 500
                let off = max(abs(Double(uv[i * 2]) - u), abs(Double(uv[i * 2 + 1]) - v))
                #expect(off < 1e-6, "\(name) cuff \(cuff) at \(i)")
            }
            // Of as many rings as it is told, though it is drawn with others.
            for pose in poses {
                for rest in [0.4, 0.0] {
                    let told = anew(Arm3D.wristBare(partWay, pose, rest: rest)).wt.count, now = Arm3D.wristMesh(partWay, pose, rest: rest).pos.count / 3
                    #expect(told == now, "\(name) cuff \(cuff) at \(rest)")
                }
            }
        }
        for (k, pose) in poses.enumerated() {
            let e = oracle["meshes"][name][k]
            for (j, rest) in [1.0, 0.4, 0.0].enumerated() {
                sameMesh(Arm3D.sleeveMesh(shape, pose, rest: rest, px: 1.3, near: k == 2 ? 0.4 : nil), e["sleeve"][j], "\(name) pose \(k) sleeve at \(rest)")
            }
            for (j, rest) in [1.0, 0.0].enumerated() {
                sameMesh(Arm3D.wristMesh(shape, pose, rest: rest), e["wrist"][j], "\(name) pose \(k) wrist at \(rest)")
            }
            let palm = Arm3D.palmAsModelled(pose.hand, model.palmOutline)
            if let palm {
                #expect(palm.count == e["palm"].array.count, "\(name) palm")
                for (i, p) in palm.enumerated() {
                    near(p.x, e["palm"][i][0], "palm")
                    near(p.y, e["palm"][i][1], "palm")
                }
            } else {
                #expect(e["palm"] == .null, "\(name) palm")
            }
            sameMesh(Arm3D.handMesh(shape, pose, palm: palm, drawn: nil), e["hand"], "\(name) pose \(k) hand")
            // Between gestures, the palm drawn on the raised hand.
            let raised = poses[1].hand
            let drawnPalm = Arm3D.palmAsModelled(raised, model.palmOutline)
            for (j, amount) in [0.4, 1.0].enumerated() {
                sameMesh(Arm3D.handMesh(shape, pose, palm: drawnPalm, drawn: (raised, amount)), e["between"][j], "\(name) pose \(k) hand \(amount) between")
            }
            var squeezedPose = pose
            squeezedPose.hand = squeezed(pose.hand)
            sameMesh(Arm3D.handMesh(shape, squeezedPose, palm: drawnPalm, drawn: (raised, 0.7)), e["squeezed"], "\(name) pose \(k) hand squeezed")
        }
    }
    let w = 40
    var pixels = [UInt8](repeating: 0, count: w * w * 4)
    for y in 0..<w {
        for x in 0..<w where (x > 5 && x < 25 && y > 5 && y < 30) || (x == 35 && y == 35) || (x > 30 && x < 34 && y < 3) {
            pixels[(y * w + x) * 4 + 3] = 255
        }
    }
    Arm3D.keepWhole(&pixels, w, w, 0.05)
    let kept = (0..<(w * w)).map { String(pixels[$0 * 4 + 3]) }.joined()
    #expect(kept == oracle["keepWhole"].string)
    for (k, (cx, cy, r)) in [(15.0, 20.0, 8.0), (15.0, 6.0, 4.0), (3.0, 3.0, 2.0), (30.0, 38.0, 12.0)].enumerated() {
        #expect(Arm3D.shoulderIsBare(pixels, w, w, cx, cy, r) == (oracle["shoulders"][k] == .bool(true)), "shoulder \(k)")
    }
}

private func unhex(_ v: JSONValue) -> [UInt8] {
    let s = Array((v.string ?? "").utf8)
    func nibble(_ c: UInt8) -> UInt8 { c >= 97 ? c - 87 : c >= 65 ? c - 55 : c - 48 }
    return stride(from: 0, to: s.count - 1, by: 2).map { nibble(s[$0]) << 4 | nibble(s[$0 + 1]) }
}

private func samePixels(_ a: [UInt8], _ b: JSONValue, _ what: String, sourceLocation: SourceLocation = #_sourceLocation) {
    let b = unhex(b)
    #expect(!b.isEmpty && a.count == b.count, "\(what) size \(a.count) against \(b.count)", sourceLocation: sourceLocation)
    if let i = zip(a, b).enumerated().first(where: { $0.element.0 != $0.element.1 })?.offset {
        Issue.record("\(what): byte \(i) (pixel \(i / 4), channel \(i % 4)) \(a[i]) against \(b[i])", sourceLocation: sourceLocation)
    }
}

@Test func thePicturesTheArmWearsAreWorkedAsTheReferences() throws {
    let ring = unhex(oracle["ringIn"])
    var filled = ring
    Arm3D.ringFill(&filled, 32, 64, 0)
    samePixels(filled, oracle["ringFill"], "ring fill")
    var inset = ring
    Arm3D.ringFill(&inset, 32, 64, 3)
    samePixels(inset, oracle["ringInset"], "ring fill inset")
    var spread = ring
    Arm3D.spreadFill(&spread, 32, 64)
    samePixels(spread, oracle["spreadFill"], "spread fill")
    var patch = unhex(oracle["patchIn"]), cloth = unhex(oracle["patchCloth"])
    Arm3D.clothFill(&patch, &cloth, 32, 64, 5)
    samePixels(patch, oracle["clothFill"], "cloth fill")
    var bare = unhex(oracle["bareIn"])
    Arm3D.bareBelowSleeve(&bare, 24, 50, 0.3, 0.5, V3(240, 210, 196), V3(210, 170, 160))
    samePixels(bare, oracle["bareBelow"], "bare below the sleeve")
    var cuff = unhex(oracle["cuffIn"])
    Arm3D.clothCuffMouth(&cuff, 20, 50)
    samePixels(cuff, oracle["cuffMouth"], "cuff mouth")
    let aw = 60, ah = 80
    let input = oracle["upperIn"]
    let gesture = unhex(input["gesture"]), portrait = unhex(input["portrait"]), front = unhex(input["front"])
    // (Kept as Float, as the reference keeps them.)
    let arm = input["arm"].array.map { Double(Float($0.finiteNumber ?? .nan)) }
    #expect(arm.count == aw * ah)
    var small = try model("bust")
    small.raised = Arm3D.Joints(shoulder: V3(30, 10, 0), elbow: V3(20, 40, 10), wrist: V3(35, 70, 20))
    small.radius = small.radius.map { $0 / 6 }
    var off = small
    off.raised.wrist.z = 48
    off.foreShift = sleeveShift.map { $0 / 6 }
    for (name, still, small) in [("upper", false, small), ("upperStill", true, small), ("upperAside", false, off), ("upperAsideStill", true, off)] {
        let u = Arm3D.upperArmAlone(gesture, portrait, front, aw, ah, small, 1.3, arm, still: still)
        let e = oracle[name]
        samePixels(u.over, e["over"], "\(name) over")
        samePixels(u.beside, e["beside"], "\(name) beside")
        if let fore = u.fore, let foreFront = u.foreFront {
            samePixels(fore, e["fore"], "\(name) fore")
            samePixels(foreFront, e["foreFront"], "\(name) fore front")
        } else {
            #expect(u.fore == nil && u.foreFront == nil && e["fore"] == .null && e["foreFront"] == .null, "\(name) fore")
        }
    }
    let ground = [[Arm3D.P2(0, 0), Arm3D.P2(60, 0), Arm3D.P2(60, 80), Arm3D.P2(0, 80)]]
    let nothing = { (r: Arm3D.Rect) in [UInt8](repeating: 0, count: Int(r.w * r.h) * 4) }
    let s = Arm3D.P2(30, 10), elbow = Arm3D.P2(20, 40), wrist = Arm3D.P2(35, 70)
    for (k, of) in [small, off].enumerated() {
        let cut = try #require(Arm3D.groundClip(ground, s: s, e: elbow, w: wrist, reach: 40, foreReach: 6, portraitOn: nothing, past: false, sleeve: of))
        samePixels(cut.pixels, oracle["groundAside"][k], "cut away \(k)")
    }
    for (k, name) in ["shifted", "shiftedFigure"].enumerated() {
        let shape = Arm3D.Shape.of(try #require(Arm3D.ArmModel.read(oracle["meshModels"][name])), x: 100, y: 50)
        let raised = Arm3D.Motion(shape, wave: false, out: 1, keepHand: false, hang: nil, away: 1).keyPose(1, shape.rest.s)
        let over = Arm3D.forearmOver(shape.radius, shape.foreShift, raised), e = oracle["overAside"][k]
        near(over.from.x, e["from"][0], "\(name) over"); near(over.from.y, e["from"][1], "\(name) over")
        near(over.to.x, e["to"][0], "\(name) over"); near(over.to.y, e["to"][1], "\(name) over")
        near(over.r, e["r"], "\(name) over")
    }
    let none = [UInt8](repeating: 0, count: portrait.count)
    for (k, of) in [small, off].enumerated() {
        var model = of
        model.hand = model.hand.map { Arm3D.P2($0.x / 6, $0.y / 6) }
        let made = Arm3D.split(gesture, aw, ah, model, 1.3, Arm3D.PortraitOn(whole: portrait, arm: none, near: front), portraitOnly: false)
        samePixels(made.arm, oracle["split"][k], "split \(k)")
    }
    var disk = [UInt8](repeating: 0, count: 200 * 200 * 4)
    for y in 0..<200 {
        for x in 0..<200 {
            let r = hypot(Double(x) - 100, Double(y) - 100)
            guard r < 80 else { continue }
            let c: [UInt8] = r > 74 ? [120, 110, 105] : [200, 180, 170]
            disk[(y * 200 + x) * 4] = c[0]; disk[(y * 200 + x) * 4 + 1] = c[1]; disk[(y * 200 + x) * 4 + 2] = c[2]; disk[(y * 200 + x) * 4 + 3] = 255
        }
    }
    near(Arm3D.ink(disk, 200, 200), oracle["ink"], "ink")
    let sh = Arm3D.Shape.of(try model("bust"), x: 100, y: 50)
    let hand = unhex(oracle["handIn"])
    let toLayer = { (x: Double, y: Double) in Arm3D.P2((x - 270) / 2, (y - 400) / 2) }
    near3(Arm3D.wristTone(hand, aw, ah, sh, toLayer), oracle["wristTone"][0], "wrist tone")
    var figure = sh
    figure.restFore = 200
    near3(Arm3D.wristTone(hand, aw, ah, figure, toLayer), oracle["wristTone"][1], "a figure's wrist tone")
    let a: [SIMD2<Float>] = [SIMD2(0, 10), SIMD2(0, 90), SIMD2(50, 50), SIMD2(99.8, 40)], b: [SIMD2<Float>] = [SIMD2(100, 0), SIMD2(100, 100), SIMD2(3, 3)]
    let drawnArm = Arm3D.Picture(pixels: unhex(oracle["cutEdge"]["alpha"]), width: 12, height: 20, x: 0, y: 0, w: 12, h: 20)
    let asked: [(Double, Double, Float)] = [(-1, 100, 0), (1, 100, 0), (1, 99, 0), (-1, 100, -3), (-1, 100, -4)]
    for (k, (toward, height, body)) in asked.enumerated() {
        let side = Arm3D.cutEdge([a, b], drawnArm, figure: [[SIMD2(body, 50)]], out: toward, height: height)
        let expected = oracle["cutEdge"]["at"][k].array.map { (Int($0[0].finiteNumber ?? -1), Int($0[1].finiteNumber ?? -1)) }
        #expect(side.map(\.layer) == expected.map(\.0) && side.map(\.vertex) == expected.map(\.1), "cut edge \(k)")
    }
    let m = Arm3D.handMesh(sh, drawnPose(sh), palm: nil, drawn: nil)
    let (uv, wt) = Arm3D.project(m) { x, y in Arm3D.P2(x / 300, y / 500) }
    let uvs = oracle["project"]["uv"].array, wts = oracle["project"]["wt"].array
    #expect(uvs.count == (uv.count + 36) / 37 && wts.count == (wt.count + 18) / 19)
    for (k, i) in stride(from: 0, to: uv.count, by: 37).enumerated() { #expect(abs(Double(uv[i]) - (uvs[k].finiteNumber ?? .nan)) < 1e-6, "project uv \(k)") }
    for (k, i) in stride(from: 0, to: wt.count, by: 19).enumerated() { #expect(abs(Double(wt[i]) - (wts[k].finiteNumber ?? .nan)) < 1e-6, "project weight \(k)") }
}

/// The bust's gesture pose as drawn, from the shoulder where the portrait has it.
private func drawnPose(_ shape: Arm3D.Shape) -> Arm3D.Pose {
    Arm3D.Motion(shape, wave: false, out: 0, keepHand: false, hang: nil, away: 0).keyPose(1, shape.rest.s)
}

/// What the oracle reaches only through the view (4d): the textures' bytes, the bake's sampling and its triangles, the
/// outlines' coverage, on cases worked by hand.
@Test func theArmsTexturesAndBakeHoldOnCasesWorkedByHand() throws {
    // Uint8ClampedArray's rounding: half to even, clamped.
    #expect([0.5, 1.5, 2.5, 254.5, -3, 300, .nan].map(Arm3D.clampU8) == [0, 2, 2, 254, 0, 255, 0])
    // A body texture premultiplied, rounded half up; a sleeve mipmapped, repeating round its ring (its levels made on the
    // GPU: `aMipmappedPictureHasTheLevelsTheTypeScriptPlayersBrowserMakes`).
    let body = Arm3D.Tex.body([255, 128, 1, 128], 1, 1)
    #expect(body.pixels == [128, 64, 1, 128] && body.premultiplied && !body.mip)
    var px = [UInt8](repeating: 0, count: 3 * 2 * 4)
    for (i, v) in [11, 21, 99, 40, 50, 7].enumerated() { px[i * 4] = UInt8(v) }
    let sleeve = Arm3D.Tex.sleeve(px, 3, 2)
    #expect(sleeve.mip && sleeve.repeatU && !sleeve.premultiplied)
    #expect(sleeve != Arm3D.Tex.sleeve(px, 3, 2), "each made its own")
    // Bilinear, clamped at the edge.
    let source = Arm3D.BakeSource(pixels: [0, 0, 0, 255, 255, 51, 0, 0], width: 2, height: 1)
    #expect(source.sample(0.5, 0.5, lod: 0) == SIMD4(0.5, Double(Float(0.1)), 0, 0.5) && source.sample(-1, 7, lod: 3) == SIMD4(0, 0, 0, 1))
    // A square ring covers its own pixels whole and no others; softened, it spreads past them.
    let square: [[Arm3D.P2]] = [[Arm3D.P2(1, 1), Arm3D.P2(3, 1), Arm3D.P2(3, 3), Arm3D.P2(1, 3)]]
    let hard = Arm3D.coverage(square, 4, 4, 1, 0)
    #expect(hard == (0..<16).map { [5, 6, 9, 10].contains($0) ? 1 : 0 })
    let soft = Arm3D.coverage(square, 4, 4, 1, 1)
    #expect(soft[0] > 0 && soft[5] < 1)
    // Crossings sorted as `total_cmp` sorts them, NaN last: a ring with a corner at NaN pairs its one real crossing
    // with its NaN, covering nothing, and leaves the square's pair alone.
    let torn: [[Arm3D.P2]] = [[Arm3D.P2(5, 0), Arm3D.P2(.nan, 2), Arm3D.P2(7, 4)]] + square
    #expect(Arm3D.coverage(torn, 8, 4, 1, 0) == (0..<32).map { [9, 10, 17, 18].contains($0) ? 1 : 0 })
    // A sleeve baked from one picture all of one colour wears that colour wherever it was written, and round the ring.
    let shape = Arm3D.Shape.of(try model("bust"), x: 100, y: 50)
    let solid = Arm3D.BakeSource(pixels: [UInt8](repeating: 0, count: 4 * 4 * 4).enumerated().map { [200, 100, 50, 255][$0.offset % 4] }, width: 4, height: 4)
    let pass = Arm3D.BakePass(src: solid, rect: SIMD4(0, 0, 1, 1), pose: drawnPose(shape), rest: 0, minFace: -2, maskFrom: 10, vmax: 10, over: nil, inset: 0)
    let baked = Arm3D.bake(shape, px: 1, view: Arm3D.P2(1000, 1500), passes: [pass], elbow: false)
    // The tubes' triangles counted from 0, past the worn piece's before them in the sleeve.
    var wornShape = shape
    wornShape.worn = true
    wornShape.shortSleeve = 0.3
    wornShape.restFore = wornShape.restFore ?? 0.9
    let sleeveMesh = Arm3D.sleeveMesh(wornShape, drawnPose(wornShape), rest: 0, px: 1, near: nil)
    let tubes = Arm3D.tubeIndices(sleeveMesh), from = try #require(sleeveMesh.tubes)
    #expect(from == 6 && tubes.startIndex == 0 && tubes.count == 2 * (Arm3D.armRings / 2) * Arm3D.armAround * 6)
    #expect(tubes == Array(sleeveMesh.idx[from..<from + tubes.count]))
    #expect(baked.width == 1024 && baked.height == 2048 && baked.written > 100_000)
    let colours = Set(stride(from: 0, to: baked.pixels.count, by: 4).map { i in baked.pixels[i..<i + 4].map { Int($0) } })
    #expect(colours == [[200, 100, 50, 255]], "\(colours.prefix(4))")
}

/// What the oracle's cases leave alone (their reach the same either side, their insides one colour, their runs long):
/// worked by hand, so each is held as the reference has it.
@Test func whatTheOraclesCasesLeaveAloneHoldsOnCasesWorkedByHand() throws {
    let bust = try model("bust")
    let hand = drawnPose(Arm3D.Shape.of(bust, x: 100, y: 50)).hand
    // Hanging, each side of the sleeve reaches as far as the drawn arm does on that side.
    var even = bust, uneven = bust
    even.restReach = bust.restReach.map { _ in Arm3D.P2(60, 60) }
    uneven.restReach = bust.restReach.map { _ in Arm3D.P2(60, 30) }
    let evenShape = Arm3D.Shape.of(even, x: 100, y: 50), unevenShape = Arm3D.Shape.of(uneven, x: 100, y: 50)
    let hung = Arm3D.Pose(s: evenShape.rest.s, e: evenShape.rest.e, w: evenShape.rest.w, hand: hand)
    let a = Arm3D.sleeveMesh(evenShape, hung, rest: 1, px: 1, near: nil), b = Arm3D.sleeveMesh(unevenShape, hung, rest: 1, px: 1, near: nil)
    let way = Arm3D.norm(V3(hung.e.x - hung.s.x, hung.e.y - hung.s.y, 0)), across = Arm3D.P2(-way.y, way.x)
    var plus = 0, minus = 0
    for i in 0...Arm3D.armAround {
        let ca = (a.vertex(i).x - hung.s.x) * across.x + (a.vertex(i).y - hung.s.y) * across.y
        let cb = (b.vertex(i).x - hung.s.x) * across.x + (b.vertex(i).y - hung.s.y) * across.y
        if ca > 1e-6 {
            plus += 1; #expect(abs(cb - ca) < 1e-9 * (1 + abs(ca)), "vertex \(i)")
        } else if ca < -1e-6 {
            minus += 1; #expect(abs(cb - ca * 0.5) < 1e-9 * (1 + abs(ca)), "vertex \(i)")
        }
    }
    #expect(plus > 5 && minus > 5)
    // The elbow's rings keep the last frame's way round while within a sixth of a turn past the half, and no further.
    let shape = Arm3D.Shape.of(bust, x: 100, y: 50)
    var found: (Arm3D.Pose, Double)? = nil
    search: for i in 0..<36 {
        for j in 1..<18 {
            let th = Double(i) / 36 * 2 * Double.pi, ph = Double(j) / 18 * Double.pi
            let df = V3(sin(ph) * cos(th), cos(ph), sin(ph) * sin(th))
            let pose = Arm3D.Pose(s: V3(100, 100, 0), e: V3(100, 200, 0), w: V3(100, 200, 0) + df * 100, hand: hand)
            let direct = try #require(Arm3D.sleeveMesh(shape, pose, rest: 0, px: 1, near: nil).twist)
            if direct > -0.745 * Double.pi && direct < -0.67 * Double.pi { found = (pose, direct); break search }
        }
    }
    let (bent, direct) = try #require(found)
    #expect(Arm3D.sleeveMesh(shape, bent, rest: 0, px: 1, near: direct + 2 * Double.pi).twist.map { abs($0 - direct - 2 * Double.pi) < 1e-9 } == true)
    #expect(Arm3D.sleeveMesh(shape, bent, rest: 0, px: 1, near: direct + 4 * Double.pi).twist == direct)
    // Sorted as `total_cmp` sorts: -0 before +0, NaN last, ties in the order they came; cast as `as i64` casts.
    #expect(Arm3D.stableTotalOrder([.nan, 2, 0.0, -0.0, 2, -.infinity]) == [5, 3, 2, 1, 4, 0])
    #expect([2.7, -2.7, .nan, 1e300, -1e300].map(Arm3D.asInt) == [2, -2, 0, Int.max, Int.min])
    // A worn piece whose hanging arm's length is NaN is still made (Rust's `l0 < 1e-6` is false for NaN), as one with
    // its length is.
    var worn = Arm3D.Shape.of(bust, x: 100, y: 50)
    worn.worn = true
    worn.shortSleeve = 0.3
    worn.restFore = worn.restFore ?? 0.9
    var unmeasured = worn
    unmeasured.rest.e.x = .nan
    var stub = worn
    stub.rest.e = stub.rest.s
    let wornCount = Arm3D.sleeveMesh(worn, hung, rest: 1, px: 1, near: nil).count
    #expect(Arm3D.sleeveMesh(unmeasured, hung, rest: 1, px: 1, near: nil).count == wornCount)
    #expect(Arm3D.sleeveMesh(stub, hung, rest: 1, px: 1, near: nil).count == wornCount - 4, "\(wornCount)")
    // A palm too small for its rim is taken in to 0.3 of the way to its middle, no further.
    let n = Arm3D.norm(Arm3D.cross(hand[5] - hand[0], hand[17] - hand[0]))
    let outline = [Arm3D.P2(0.1, -0.1), Arm3D.P2(0.3, 0), Arm3D.P2(0.1, 0.2), Arm3D.P2(-0.1, 0)]
    let bare = Arm3D.palmRing(hand, n, outline, 0, 0).ring, thick = Arm3D.palmRing(hand, n, outline, 1e6, 0).ring
    let mid = bare.reduce(V3.zero, +) / Double(bare.count)
    for i in bare.indices { #expect(Arm3D.len(thick[i] - (mid + (bare[i] - mid) * 0.3)) < 1e-9, "palm point \(i)") }
    // A row's unwritten texels take the nearest written one round the ring (across the seam too); with an inset, half
    // the written run in at most; a row with none, the nearest row.
    var row = [UInt8](repeating: 0, count: 16 * 2 * 4)
    for x in 0..<6 { row[x * 4] = UInt8(x * 10); row[x * 4 + 3] = 255 }
    var plain = row, inset = row
    Arm3D.ringFill(&plain, 16, 2, 0)
    Arm3D.ringFill(&inset, 16, 2, 3)
    #expect(plain[6 * 4] == 50 && plain[15 * 4] == 0 && inset[6 * 4] == 30 && inset[15 * 4] == 20 && inset[10 * 4] == 30)
    #expect(Array(inset[64...]) == Array(inset[..<64]) && inset.enumerated().allSatisfy { $0.offset % 4 != 3 || $0.element == 255 })
    // A cuff's mouth is taken from the plain cloth above it (a tinted one is not cloth, and is left).
    var cuff = [UInt8](repeating: 0, count: 2 * 50 * 4)
    for y in 38..<50 {
        let colours: [[UInt8]] = y < 44 ? [[100, 80, 73, 255], [120, 110, 108, 255]] : [[90, 90, 90, 255], [90, 90, 90, 255]]
        for x in 0..<2 { for c in 0..<4 { cuff[(y * 2 + x) * 4 + c] = colours[x][c] } }
    }
    Arm3D.clothCuffMouth(&cuff, 2, 50)
    for y in 44..<50 {
        #expect(Array(cuff[(y * 2) * 4..<(y * 2) * 4 + 3]) == [90, 90, 90] && Array(cuff[(y * 2 + 1) * 4..<(y * 2 + 1) * 4 + 3]) == [120, 110, 108], "row \(y)")
    }
    // The line round a drawn arm is measured against the cloth a band in from it (its inside graded here, so which
    // band shows): worked out apart from either player.
    var disk = [UInt8](repeating: 0, count: 200 * 200 * 4)
    for y in 0..<200 {
        for x in 0..<200 {
            let r = hypot(Double(x) - 100, Double(y) - 100)
            guard r < 80 else { continue }
            let g = UInt8(100 + Int(r))
            let c: [UInt8] = r > 74 ? [120, 110, 105] : [g, g, g]
            for k in 0..<3 { disk[(y * 200 + x) * 4 + k] = c[k] }
            disk[(y * 200 + x) * 4 + 3] = 255
        }
    }
    #expect(abs(Arm3D.ink(disk, 200, 200) - 0.6772289156626505) < 1e-12)
    // A layer composed where it lies: its colour where it covers, nothing beside it.
    let atlas = Arm3D.AtlasPixels(pixels: (0..<64).map { [100, 50, 25, 255][$0 % 4] }, width: 4, height: 4)
    let layer = Arm3D.SourceLayer(x: 10, y: 20, w: 4, h: 4, atlas: SIMD4(0, 0, 4, 4))
    let picture = Arm3D.compose(atlas, [layer], Arm3D.Rect(x: 8, y: 20, w: 8, h: 4), size: nil, blurBy: 0)
    #expect(picture.width == 8 && picture.height == 4)
    for p in 0..<32 { #expect(Array(picture.pixels[p * 4..<p * 4 + 4]) == (p % 8 < 2 || p % 8 >= 6 ? [0, 0, 0, 0] : [100, 50, 25, 255]), "pixel \(p)") }
    // A held arm is cut away where its drawing's ground is, about the upper arm, not where the portrait is.
    let ground = [[Arm3D.P2(0, 0), Arm3D.P2(100, 0), Arm3D.P2(100, 100), Arm3D.P2(0, 100)]]
    let clear = { (r: Arm3D.Rect) in [UInt8](repeating: 0, count: Int(r.w * r.h) * 4) }
    let cut = try #require(Arm3D.groundClip(ground, s: Arm3D.P2(50, 10), e: Arm3D.P2(50, 60), w: Arm3D.P2(50, 110), reach: 30, foreReach: 10, portraitOn: clear, past: false))
    #expect(cut.rect == Arm3D.Rect(x: 0, y: 0, w: 100, h: 100))
    #expect(Array(cut.pixels[(30 * 100 + 50) * 4..<(30 * 100 + 50) * 4 + 4]) == [255, 0, 0, 255])
    #expect(Array(cut.pixels[(30 * 100 + 90) * 4..<(30 * 100 + 90) * 4 + 4]) == [0, 0, 0, 255])
    #expect(Array(cut.pixels[(90 * 100 + 50) * 4..<(90 * 100 + 50) * 4 + 2]) == [0, 0], "along the forearm")
    let behind = { (r: Arm3D.Rect) in [UInt8](repeating: 255, count: Int(r.w * r.h) * 4) }
    #expect(Arm3D.groundClip(ground, s: Arm3D.P2(50, 10), e: Arm3D.P2(50, 60), w: Arm3D.P2(50, 110), reach: 30, foreReach: 10, portraitOn: behind, past: false) == nil)
}

/// A held arm is cut away under an elbow drawn a few pixels off the picture's foot, and has no outline along that foot.
@Test func aHeldArmIsCutAwayUnderAnElbowAFewPixelsOffTheFootAndHasNoOutlineAlongIt() throws {
    func cutOf(_ rings: [Arm3D.P2]...) throws -> (pixels: [UInt8], rect: Arm3D.Rect) {
        let clear = { (r: Arm3D.Rect) in [UInt8](repeating: 0, count: Int(r.w * r.h) * 4) }
        let up = Arm3D.P2(30, 20)
        return try #require(Arm3D.groundClip(rings, s: up, e: Arm3D.P2(30, 60), w: up, reach: 40, foreReach: 6, portraitOn: clear, past: false))
    }
    func clip(_ elbow: Double) throws -> (pixels: [UInt8], rect: Arm3D.Rect) {
        try cutOf([Arm3D.P2(0, 0), Arm3D.P2(20, 0), Arm3D.P2(20, elbow), Arm3D.P2(40, elbow), Arm3D.P2(40, 0), Arm3D.P2(60, 0), Arm3D.P2(60, 80), Arm3D.P2(0, 80)])
    }
    let cut = try clip(73)
    func at(_ x: Int, _ y: Int) -> [UInt8] { Array(cut.pixels[(y * 60 + x) * 4..<(y * 60 + x) * 4 + 2]) }
    #expect(cut.rect == Arm3D.Rect(x: 0, y: 0, w: 60, h: 80))
    #expect(at(30, 79)[0] > 200)
    #expect(at(30, 60) == [0, 0], "the arm itself")
    for y in 60..<80 { #expect(at(6, y) == [255, 0], "beside it, \(y)") }
    // Down to the foot, the elbow has no ground under it.
    let whole = try clip(80)
    for y in 60..<80 { #expect(whole.pixels[(y * 60 + 30) * 4] == 0, "\(y)") }
    // What comes to the foot aslant keeps its slant, coming in as going out.
    let slant: [Arm3D.P2] = [Arm3D.P2(0, 0), Arm3D.P2(10, 0), Arm3D.P2(50, 80), Arm3D.P2(0, 80)]
    let out = try cutOf(slant)
    #expect(out.pixels[(60 * 50 + 33) * 4] > 200)
    let round = try cutOf(Array(slant.reversed()))
    #expect(round.pixels == out.pixels, "whichever way round it is drawn")
    let into = try cutOf([Arm3D.P2(0, 0), Arm3D.P2(50, 0), Arm3D.P2(10, 80), Arm3D.P2(0, 80)])
    #expect(Array(into.pixels[(75 * 50 + 17) * 4..<(75 * 50 + 17) * 4 + 2]) == [0, 0])
    // A nick at the foot, its outline as wide as it, is no dark speck.
    let strip: [Arm3D.P2] = [Arm3D.P2(0, 0), Arm3D.P2(20, 0), Arm3D.P2(20, 80), Arm3D.P2(0, 80)]
    let nicked = try cutOf(strip, [Arm3D.P2(34, 70), Arm3D.P2(42, 80), Arm3D.P2(34, 80)], strip.map { Arm3D.P2(70 + $0.x / 2, $0.y) })
    for y in 60..<80 { for x in 32..<46 { #expect(Array(nicked.pixels[(y * 80 + x) * 4..<(y * 80 + x) * 4 + 2]) == [0, 0], "\(x) \(y)") } }
}

// MARK: One side's arm, and her two (4d): bound from her layers, stepped frame by frame.

/// `sleeveLineHeldOff`: the line held off fully near hanging, let go over a fifth of a second once lifted.
@Test func theSleevesLineIsHeldOffNearHangingAndLetGoOverAFifthOfASecond() {
    #expect(Arm3D.lineHeldOff(1, 1, 0) == 1)
    #expect(Arm3D.lineHeldOff(1, 0, 0.05) == 0.75)
    #expect(Arm3D.lineHeldOff(0, 0, 0.05) == 0)
    // Half way into the band near hanging (0.85 to 1) it is held off half, whatever was let go before.
    #expect(abs(Arm3D.lineHeldOff(0.2, 0.925, 0.1) - 0.5) < 1e-12)
    #expect(abs(Arm3D.lineHeldOff(0.9, 0.925, 0.02) - 0.8) < 1e-12)
}

/// `affineFit`, worked by hand: an exact map recovered, a least-squares one on a square, none on a line.
@Test func anAffineMapIsFitByLeastSquaresAndNoneOnALine() throws {
    let square = [0.0, 0, 1, 0, 0, 1, 1, 1]
    func mapped(_ p: [Double]) -> [Double] {
        stride(from: 0, to: p.count, by: 2).flatMap { (i: Int) -> [Double] in
            let x = p[i], y = p[i + 1]
            let u: Double = 2 * x + 0.5 * y + 5
            let v: Double = 3 * y - x - 2
            return [u, v]
        }
    }
    let exact = try #require(Arm3D.affineFit(square, mapped(square)))
    for (a, b) in zip(exact, [2.0, 0.5, 5, -1, 3, -2] as [Double]) { #expect(abs(a - b) < 1e-12, "\(exact)") }
    // Only as many points as both have: three corners fit exactly too.
    let three = try #require(Arm3D.affineFit(square, Array(mapped(square).prefix(6))))
    for (a, b) in zip(three, [2.0, 0.5, 5, -1, 3, -2] as [Double]) { #expect(abs(a - b) < 1e-12, "\(three)") }
    // One corner lifted by 0.4: the plane through the square's four heights least far from them all.
    let fit = try #require(Arm3D.affineFit(square, [0, 0, 1, 0, 0, 1, 1, 1.4]))
    for (a, b) in zip(fit, [1.0, 0, 0, 0.2, 1.2, -0.1] as [Double]) { #expect(abs(a - b) < 1e-12, "\(fit)") }
    #expect(Arm3D.affineFit([0, 0, 1, 1, 2, 2], [0, 0, 1, 1, 2, 2]) == nil)
    #expect(Arm3D.affineFit([], []) == nil)
}

/// `arm3DFootOf`: a bust's foot is her body's, with her arms' outermost beyond it, while a piece swinging on its own rests
/// on it.
@Test func aBustsFootIsHerBodysWithHerArmsOutermostWhileASwingingPieceRestsOnIt() {
    // A bust cut at y = 100: the cardigan's body and a sleeve either side rest on it, and so does a front panel split off
    // the cardigan that swings as it will (`piecePhysics`), and a ribbon hanging from its knot (`earwearPhysics`).
    let sleeve: [SIMD2<Float>] = [.init(0, 0), .init(40, 0), .init(0, 100), .init(20, 100), .init(40, 100)]
    let body: [SIMD2<Float>] = [.init(30, 0), .init(120, 0), .init(30, 100), .init(120, 100)]
    let front: [SIMD2<Float>] = [.init(35, 0), .init(70, 0), .init(35, 100), .init(70, 100)]
    let ribbon: [SIMD2<Float>] = [.init(80, 60), .init(90, 60), .init(80, 100), .init(90, 100)]
    let other: [SIMD2<Float>] = [.init(110, 0), .init(150, 0), .init(110, 100), .init(130, 100), .init(150, 100)]
    let within: [SIMD2<Float>] = [.init(50, 0), .init(60, 0), .init(50, 100), .init(60, 100)]
    let rest = [sleeve, body, front, ribbon, other, within]
    func foot(_ shown: [Int]) -> [[Int]] {
        Arm3D.footOf(rest, shown, footY: 100, swinging: [2, 3], arms: [0, 4, 5]).map { [$0.layer, $0.vertex] }
    }
    #expect(foot([0, 1, 2, 3, 4]) == [[1, 2], [1, 3], [0, 2], [4, 4]])
    // None swinging on it, or no body of hers there: all that rests on it.
    #expect(foot([0, 1, 4]) == [[0, 2], [0, 3], [0, 4], [1, 2], [1, 3], [4, 2], [4, 3], [4, 4]])
    #expect(foot([0, 2]) == [[0, 2], [0, 3], [0, 4], [2, 2], [2, 3]])
    // An arm within her body's width gives it nothing.
    #expect(foot([5, 1, 2]) == [[1, 2], [1, 3]])
}

/// A layer's pixels read from the premultiplied atlas as the Rust port reads them: its corner and size rounded, cut
/// at the atlas's edge, made straight.
@Test func aLayersPixelsAreReadStraightFromTheAtlas() throws {
    let atlas = Arm3D.AtlasPixels(pixels: [100, 50, 0, 128, 0, 0, 0, 0, 255, 255, 255, 255, 9, 9, 9, 9], width: 4, height: 1)
    let layer = try armSource("a", role: "objects", side: nil, at: (0, 0, 4, 1), region: SIMD4(0, 0, 1, 1))
    func figure(_ regions: [SIMD4<Double>], _ atlas: Arm3D.AtlasPixels) -> Arm3D.Figure {
        Arm3D.Figure(layers: regions.map { _ in layer }, regions: regions, rest: regions.map { _ in [] }, indices: regions.map { _ in [] }, atlas: atlas,
                     canvas: Arm3D.P2(4, 1), ordinary: regions.map { _ in true })
    }
    let read = figure([SIMD4(0, 0, 2, 1), SIMD4(0.96, 0, 2, 1), SIMD4(3, 0, 2, 1), SIMD4(4, 0, 2, 1)], atlas)
    let whole = try #require(read.pixels(0))
    // (100 · 255 + 64) / 128 and (50 · 255 + 64) / 128, whole; nothing where nothing covers.
    #expect(whole.width == 2 && whole.height == 1 && whole.pixels == [199, 100, 0, 128, 0, 0, 0, 0])
    #expect(try #require(read.pixels(1)).pixels == [0, 0, 0, 0, 255, 255, 255, 255], "its corner rounded to the next pixel")
    #expect(try #require(read.pixels(2)).pixels == [255, 255, 255, 9], "cut at the atlas's edge")
    #expect(read.pixels(3) == nil, "nothing left of it")
}

private func armSource(_ name: String, role: String, side: String?, at box: (Double, Double, Double, Double), region: SIMD4<Double>,
                       variant: JSONValue? = nil) throws -> RigPlaybackDocument.Layer {
    var fields: [String: JSONValue] = ["name": .string(name), "role": .string(role), "group": .string("body"), "depth": .number(1), "strands": .array([]),
                                       "x": .number(box.0), "y": .number(box.1), "w": .number(box.2), "h": .number(box.3),
                                       "atlas": .object(["x": .number(region[0]), "y": .number(region[1]), "w": .number(region[2]), "h": .number(region[3])])]
    if let side { fields["side"] = .string(side) }
    if let variant { fields["armVariant"] = variant; fields["fade"] = .string("armVariant") }
    return try JSONDecoder().decode(RigPlaybackDocument.Layer.self, from: JSONEncoder().encode(JSONValue.object(fields)))
}

private func corners(_ x: Float, _ y: Float, _ w: Float, _ h: Float) -> [SIMD2<Float>] { [SIMD2(x, y), SIMD2(x + w, y), SIMD2(x, y + h), SIMD2(x + w, y + h)] }

/// A 16 × 16 atlas, opaque, each pixel its own colour.
private let herAtlas = Arm3D.AtlasPixels(pixels: (0..<256).flatMap { p -> [UInt8] in [UInt8(p % 16 * 16), UInt8(p / 16 * 16), 128, 255] }, width: 16, height: 16)
private let herCanvas = Arm3D.P2(900, 1300)

/// A model as the oracle's, its cuff and its upper sleeve's widths changed.
private func reshaped(_ model: JSONValue, cuff: Double, wider: Double) -> JSONValue {
    var o = model.object
    o["cuff"] = .number(cuff)
    let r = model["radius"].array.compactMap(\.finiteNumber)
    o["radius"] = numbers(r.enumerated().map { $0.offset < r.count / 2 ? $0.element + wider : $0.element })
    return .object(o)
}

/// Her layers, ids from 10 in the order she is drawn: a face, her top with a vertex at the oracle's models' shoulder,
/// her drawn left arm (unless `base` is false), a necklace and an eye white in front of it, then her gesture arms on
/// `side`, each a layer as big as the oracle's models are measured in.
private func herLayers(_ gestures: [(String, JSONValue)], side: String = "L", base: Bool = true, region: SIMD4<Double> = SIMD4(0, 0.5, 0.5, 0.5)) throws -> [Arm3D.Arms.Layer] {
    var out: [Arm3D.Arms.Layer] = []
    func add(_ source: RigPlaybackDocument.Layer, _ rest: [SIMD2<Float>]) {
        out.append(Arm3D.Arms.Layer(id: 10 + out.count, source: source, rest: rest, indices: [0, 1, 2, 1, 3, 2]))
    }
    add(try armSource("face", role: "face", side: nil, at: (150, 100, 300, 300), region: SIMD4(0, 0, 0.25, 0.25)), corners(150, 100, 300, 300))
    add(try armSource("topwear", role: "topwear", side: nil, at: (200, 500, 500, 800), region: SIMD4(0.25, 0, 0.25, 0.25)), corners(200, 500, 500, 800) + [SIMD2(420, 620)])
    if base { add(try armSource("handwear-L", role: "handwear", side: "L", at: (330, 560, 160, 640), region: SIMD4(0.5, 0, 0.25, 0.25)), corners(330, 560, 160, 640)) }
    add(try armSource("necklace", role: "neckwear", side: nil, at: (300, 450, 200, 100), region: SIMD4(0.75, 0, 0.25, 0.25)), corners(300, 450, 200, 100))
    add(try armSource("eyewhite-L", role: "eyewhite", side: "L", at: (250, 200, 50, 20), region: SIMD4(0, 0.25, 0.25, 0.25)), corners(250, 200, 50, 20))
    for (i, (gesture, model)) in gestures.enumerated() {
        let at = SIMD4(region[0] + 0.5 * Double(i % 2), region[1], region[2], region[3])
        let variant = JSONValue.object(["gesture": .string(gesture), "model": model])
        add(try armSource("arm-variant-\(gesture)", role: "arm-variant", side: side, at: (0, 0, 600, 1200), region: at, variant: variant), corners(0, 0, 600, 1200))
    }
    return out
}

/// A bust's left arm with two gestures: a wave as the oracle's bust model, and a hand on her chest a little wider in
/// the upper sleeve, with a shorter cuff. (Bound once: three sleeves baked for each.)
@MainActor private var bustCache: (layers: [Arm3D.Arms.Layer], arms: Arm3D.Arms)?
@MainActor private func bust() throws -> (layers: [Arm3D.Arms.Layer], arms: Arm3D.Arms) {
    if let bustCache { return bustCache }
    let model = oracle["models"]["bust"]
    let layers = try herLayers([("wave", model), ("chest", reshaped(model, cuff: 0.3, wider: 10))])
    let made = (layers, Arm3D.Arms.bind(layers, canvas: herCanvas, atlas: herAtlas))
    bustCache = made
    return made
}

/// Her arms played frame by frame as her scene will: her layers' opacities written first, her mesh at rest but for what
/// is moved, her body putting nothing on.
private struct Played {
    var arms: Arm3D.Arms
    var opacities: [Int: Double]
    var positions: [Int: [SIMD2<Float>]]
    var onBody: (Arm3D.V3) -> Arm3D.V3 = { $0 }
    var chest: (turn: Double, near: Double)?
    init(_ arms: Arm3D.Arms, _ layers: [Arm3D.Arms.Layer]) {
        self.arms = arms
        opacities = Dictionary(uniqueKeysWithValues: layers.map { ($0.id, $0.source.role == "arm-variant" ? 0.0 : 1) })
        positions = Dictionary(uniqueKeysWithValues: layers.map { ($0.id, $0.rest) })
    }
    mutating func frame(_ t: Double, _ d: RigDriver) -> [Arm3D.Draw] {
        arms.request([0, 1].map { i in arms.gestures[i].flatMap { RigGestureArms.strongest(d, side: i, among: $0) } })
        arms.applyOpacity(time: t, &opacities)
        arms.applyLift(positions: positions, swing: { _ in nil }, chest: chest, onBody: onBody)
        return arms.draws(positions: positions, onBody: onBody)
    }
}

private func driving(_ key: RigDriver.Key, _ value: Double = 1) -> RigDriver {
    var d = RigDriver()
    d[key] = value
    return d
}

@MainActor @Test func whatIsDrawnOverAModelledArmAgainIsWhatTheWebDrawsAsAnOrdinaryPicture() throws {
    // arm3dArm.ts:616: what lies in front of her drawn arm is drawn over the modelled one again (`front`) only if it is
    // drawn as an ordinary picture (`anime25DRenderKind`, layerGpuAssembly.ts:632): not her neck, nor an eye white or an
    // iris, by its name or by its role alone, with a side or without. (Their near misses are ordinary.)
    var layers = try herLayers([("wave", oracle["models"]["bust"])])
    let over: [(String, String, String?)] = [
        ("throat", "neck", nil), ("neck", "neckwear", nil), ("neck-shadow", "neck-shadow", nil), ("eyewhite-x", "eyewhite", nil), ("irides-x", "irides", nil),
        ("irides-R", "irides", "R"), ("eyewhite", "eye-accent", nil), ("irides", "eye-accent", nil),
        ("silly-white", "eye-silly-white", nil), ("silly", "iris-silly", nil), ("heart", "lovestruck-heart", nil),
        ("silly-white-L", "eye-silly-white", "L"), ("heart-R", "lovestruck-heart", "R"),
        ("my-eyewhite", "eye-accent", nil), ("my-irides", "eye-accent", "L"), ("eyelash-L", "eyelash", "L"), ("eye-close-R", "eye-close", "R"),
        ("iris-shine", "iris", nil), ("heart-sticker", "lovestruck-face-effect", nil),
    ]
    let at = try #require(layers.firstIndex { $0.source.role == "arm-variant" })
    for (k, (name, role, side)) in over.enumerated() {
        let source = try armSource(name, role: role, side: side, at: (250, 200, 50, 20), region: SIMD4(0, 0.25, 0.25, 0.25))
        layers.insert(Arm3D.Arms.Layer(id: 100 + k, source: source, rest: corners(250, 200, 50, 20), indices: [0, 1, 2, 1, 3, 2]), at: at + k)
    }
    let arms = Arm3D.Arms.bind(layers, canvas: herCanvas, atlas: herAtlas)
    #expect(arms.modelled.left && !arms.modelled.right)
    var play = Played(arms, layers)
    let draws = play.frame(0, RigDriver())
    let named = Dictionary(uniqueKeysWithValues: layers.map { ($0.id, $0.source.name) })
    #expect(draws.count == 1 && draws.first?.front.compactMap { named[$0] } == [
        "necklace", "neck", "neck-shadow", "my-eyewhite", "my-irides", "eyelash-L", "eye-close-R", "iris-shine", "heart-sticker",
    ])
}

@MainActor @Test func aSideIsModelledOnlyWhereItsGestureArmsCarryAModelThatBinds() throws {
    let model = oracle["models"]["bust"]
    func modelled(_ layers: [Arm3D.Arms.Layer], atlas: Arm3D.AtlasPixels? = herAtlas) -> Bool {
        let arms = Arm3D.Arms.bind(layers, canvas: herCanvas, atlas: atlas)
        #expect(arms.raised == [nil, nil] && arms.follows().isEmpty)
        return arms.modelled.left || arms.modelled.right
    }
    #expect(!modelled(try herLayers([("wave", model)]), atlas: nil), "no atlas to read it from")
    #expect(!modelled(try herLayers([("wave", model)], base: false)), "no drawn arm on its side")
    #expect(!modelled(try herLayers([("wave", model)], side: "R")), "its drawn arm on the other side")
    #expect(!modelled(try herLayers([("wave", .object(["upper": .number(230)]))])), "a model that does not read")
    #expect(!modelled(try herLayers([("wave", .null)])), "no model")
    #expect(!modelled(try herLayers([("wave", model)], region: SIMD4(0, 0.5, 0, 0.5))), "no pixels to make it of")
}

@MainActor @Test func aBustsArmIsBoundFromHerLayersAndRaisedAsHerDriversAsk() throws {
    let (layers, arms) = try bust()
    #expect(arms.modelled.left && !arms.modelled.right)
    #expect(arms.raised == [nil, nil])
    // Its gesture layers drawn in her drawn arm's place; drawn again over its upper arm, what lies in front of her drawn
    // arm and is drawn as a picture (her necklace, not her eye).
    let follows = arms.follows()
    #expect(follows.count == 1 && follows.first?.host == 12 && follows.first?.layers.map(\.layer) == [15, 16])
    var play = Played(arms, layers)
    #expect(play.arms.draws(positions: play.positions, onBody: { $0 }).isEmpty, "nothing to draw before it is first lifted")
    // Hanging: the shown gesture's body patch shown, the other's not, her drawn arm hidden under the model.
    var t = 0.0
    var draws = play.frame(t, RigDriver())
    #expect(play.opacities == [10: 1, 11: 1, 12: 0, 13: 1, 14: 1, 15: 1, 16: 0])
    #expect(draws.count == 1 && !draws[0].leaving && draws[0].front == [13])
    var frame = try #require(draws.first).frame
    #expect(frame.pose.s == Arm3D.V3(420, 620, 0) && frame.hanging == 1 && frame.presence == 1 && frame.unlined == 1 && frame.switching == 0)
    #expect(frame.view == herCanvas && frame.held == nil)
    // A driver short of a half raises nothing; one for a gesture it does not have, nothing.
    draws = play.frame(1.0 / 60, driving(.handWaveL, 0.4))
    #expect(play.arms.raised == [nil, nil])
    draws = play.frame(2.0 / 60, driving(.handPointL))
    #expect(play.arms.raised == [nil, nil])
    // Waved: raised at once, up within a second and a half, its line let go a fifth of a second after it leaves hanging.
    t = 2.0 / 60
    var unlined = frame.unlined
    for _ in 0..<90 {
        let last = t
        t += 1.0 / 60
        draws = play.frame(t, driving(.handWaveL))
        frame = try #require(draws.first).frame
        unlined = fmax(Arm3D.smoothstep(0.85, 1, frame.restNear), unlined - (t - last) / 0.2)
        #expect(frame.unlined == unlined)
    }
    #expect(play.arms.raised == ["wave", nil])
    #expect(frame.hanging < 0.01 && frame.pose.w.y < 500 && frame.unlined == 0)
    // Held as drawn, its layer's mesh laid on it as it lies.
    let held = try #require(frame.held)
    #expect(held.near > 0.9 && held.pos.count == 8 && held.idx == [0, 1, 2, 1, 3, 2])
    for (a, b) in zip(try #require(held.toDrawn), [1.0, 0, 0, 0, 1, 0]) { #expect(abs(a - b) < 1e-9, "\(held.toDrawn ?? [])") }
    let cuff = try #require(draws.first).bound.shape.cuff
    #expect(cuff == 0.6)
    // Turned to her chest while raised: the wave's picture kept over the chest's coming in, the sleeve turning into
    // the chest's (wider above the elbow) and sliding to its cuff.
    let last = t
    t += 1.0 / 60
    draws = play.frame(t, driving(.handChestL))
    let dt = t - last
    #expect(play.arms.raised == ["chest", nil])
    #expect(play.opacities[15] == 1 && play.opacities[16] == Arm3D.smoothstep(0, 1, dt / 0.14) && play.opacities[12] == 0)
    let drawn = try #require(draws.first)
    let s = dt / 0.35
    #expect(abs(drawn.bound.shape.radius[0] - (50 * (1 - s) + 60 * s)) < 1e-12, "\(drawn.bound.shape.radius[0])")
    let to = 0.6 + (0.3 - 0.6) * (1 - drawn.frame.hanging)
    #expect(abs(drawn.bound.shape.cuff - (0.6 + (to - 0.6) * (dt / 0.1))) < 1e-12, "\(drawn.bound.shape.cuff)")
    #expect(drawn.frame.switching > 0)
    // The wave's picture gone once the switch is.
    for _ in 0..<10 { t += 1.0 / 60; _ = play.frame(t, driving(.handChestL)) }
    #expect(play.opacities[15] == 0 && play.opacities[16] == 1)
    // A layer her scene does not have is not written.
    play.opacities[12] = nil
    _ = play.frame(t + 1.0 / 60, driving(.handChestL))
    #expect(play.opacities[12] == nil && play.opacities[16] == 1)
}

@MainActor @Test func aModelledArmHangsFromHerShoulderAsHerBodyCarriesIt() throws {
    let (layers, arms) = try bust()
    var play = Played(arms, layers)
    // Her top's vertex at the shoulder moved: the arm hangs from where it went.
    play.positions[11]![4] = SIMD2(430, 616)
    var frame = try #require(play.frame(0, RigDriver()).first).frame
    #expect(frame.pose.s == Arm3D.V3(430, 616, 0))
    // Carried by her chest instead (here not turned), and put on her body, moved 5 to the right.
    play.chest = (0, 1)
    play.onBody = { Arm3D.V3($0.x + 5, $0.y, $0.z) }
    frame = try #require(play.frame(1.0 / 60, RigDriver()).first).frame
    #expect(frame.pose.s == Arm3D.V3(435, 616, 0))
    // Turned a quarter by her chest, the elbow below the shoulder goes to its side.
    play.chest = (Double.pi / 2, 1)
    play.onBody = { $0 }
    frame = try #require(play.frame(2.0 / 60, RigDriver()).first).frame
    #expect(frame.pose.s == Arm3D.V3(430, 616, 0) && frame.pose.e.x < 300 && abs(frame.pose.e.y - 616) < 40)
}

/// A standing figure's gesture arm that is not of one look (its hanging hand not measured): it comes in over her drawn
/// arm before it rises, and only then is her drawn arm hidden.
@MainActor @Test func aStandingFiguresModelledArmComesInOverHerDrawnOneBeforeItRises() throws {
    var model = oracle["models"]["figure"].object
    model["restHand"] = nil
    let layers = try herLayers([("wave", .object(model))])
    let arms = Arm3D.Arms.bind(layers, canvas: herCanvas, atlas: herAtlas)
    #expect(arms.modelled.left)
    var play = Played(arms, layers)
    var t = 0.0
    // At rest it is not there: her drawn arm as it was, its gesture layer hidden.
    #expect(play.frame(t, RigDriver()).isEmpty)
    #expect(play.opacities[12] == 1 && play.opacities[15] == 0)
    var presence = 0.0
    for frame in 1...8 {
        let last = t
        t += 1.0 / 60
        let draws = play.frame(t, driving(.handWaveL))
        presence = min(1, presence + (t - last) / 0.12)
        #expect(draws.count == 1 && abs((draws.first?.frame.presence ?? 0) - presence) < 1e-12, "frame \(frame)")
        // (Not raised until wholly in.)
        #expect(play.arms.raised == [presence < 1 ? nil : "wave", nil], "frame \(frame)")
        #expect(play.opacities[12] == (presence < 1 ? 1 : 0) && play.opacities[15] == (presence < 1 ? 0 : 1), "frame \(frame)")
    }
}

/// A standing figure's arm of one look: bound with the one sleeve its gestures wear, hanging in its gesture's hand.
@MainActor @Test func aStandingFiguresArmOfOneLookIsBoundAndRaised() throws {
    let layers = try herLayers([("wave", oracle["models"]["figure"])])
    let arms = Arm3D.Arms.bind(layers, canvas: herCanvas, atlas: herAtlas)
    #expect(arms.modelled.left && arms.follows().first?.host == 12)
    var play = Played(arms, layers)
    var t = 0.0
    var draws = play.frame(t, RigDriver())
    // Its leading gesture's layer drawn, her drawn arm hidden, from the first frame.
    #expect(draws.count == 1 && play.opacities[15] == 1 && play.opacities[12] == 0)
    for _ in 0..<90 { t += 1.0 / 60; draws = play.frame(t, driving(.handWaveL)) }
    #expect(play.arms.raised == ["wave", nil] && (draws.first?.frame.hanging ?? 1) < 0.01)
    #expect(draws.first?.frame.rest == nil, "no copy of the hanging arm beside one of one look")
}

/// A cape off her shoulder lying on her upper arm (rust/src/arm3d/tests.rs): cut out of its layer beside her body, meshed,
/// hung, and moved by the arm rising under it and coming down again, a frame of 0.05 s among them.
@Test func aCapeOnTheUpperArmIsCutMeshedAndMovedAsTheReferences() throws {
    let (cw, ch) = (140, 180)
    var cape = [UInt8](repeating: 0, count: cw * ch * 4)
    for y in 0..<ch {
        for x in 0..<cw {
            let xf = Double(x), yf = Double(y)
            let inCape = y > 20 && y < 120 && xf > 40 + yf * 0.1 && xf < 100 + yf * 0.2
            let inBody = x < 45 && y > 30
            if inCape || inBody { cape[(y * cw + x) * 4 + 3] = inCape ? 255 : 200 }
        }
    }
    let piece = try #require(Arm3D.cutCloth(cape, cw, ch, Arm3D.P2(60, 30), Arm3D.P2(70, 110), 14, 1), "a cape is cut")
    samePixels(piece.piece, oracle["clothCut"]["piece"], "cloth piece")
    samePixels(piece.seam, oracle["clothCut"]["seam"], "cloth seam")
    #expect([piece.x0, piece.y0, piece.x1, piece.y1] == oracle["clothCut"]["box"].array.map { Int($0.finiteNumber ?? -1) })
    let m = try #require(Arm3D.clothMesh(piece, cw, 6), "a cape is meshed")
    let e = oracle["clothMesh"]
    func list(_ v: JSONValue) -> [Double] { v.array.map { $0.finiteNumber ?? .nan } }
    #expect(Double(m.near) == e["near"].finiteNumber)
    #expect(m.pos.map { Double($0) } == list(e["pos"]))
    #expect(m.idx.map { Double($0) } == list(e["idx"]))
    #expect(m.links.map { Double($0) } == list(e["links"]))
    let seams = list(e["fromSeam"])
    #expect(m.fromSeam.count == seams.count)
    for (a, b) in zip(m.fromSeam, seams) { #expect(abs(Double(a) - b) < 1e-6, "from seam \(a) \(b)") }
    for (k, (d, r)) in [(0.0, 10.0), (5, 10), (19, 10), (25, 10)].enumerated() { near(Arm3D.clothOver(d, r), oracle["clothOver"][k], "cloth over") }
    let n = m.pos.count / 2
    var rest = [Float](repeating: 0, count: n * 3)
    var pins = [Float](repeating: 0, count: n)
    for i in 0..<n {
        rest[i * 3] = m.pos[i * 2]
        rest[i * 3 + 1] = m.pos[i * 2 + 1]
        rest[i * 3 + 2] = Float(Arm3D.clothOver(abs(Double(m.pos[i * 2]) - 65), 14))
        pins[i] = Float(Arm3D.clothPin((Double(m.pos[i * 2 + 1]) - 30) / 80, Double(m.fromSeam[i])))
    }
    let pinned = list(oracle["clothPins"])
    #expect(pins.count == pinned.count)
    for (a, b) in zip(pins, pinned) { #expect(abs(Double(a) - b) < 1e-6, "pin \(a) \(b)") }
    var sim = Arm3D.ClothSim(rest: rest, pin: pins, links: m.links, near: m.near, unit: 80, faces: m.idx.map { UInt32($0) })
    var k = 0
    for i in 0..<60 {
        let lift = fmin(Double(i) / 20, 1) * (i < 40 ? 1 : fmax(1 - Double(i - 40) / 15, 0))
        let elbow = V3(70 + 40 * lift, 110 - 60 * lift, 10 * lift)
        var to = rest
        for p in 0..<n where pins[p] >= 1 {
            to[p * 3] = Float(Double(to[p * 3]) + 3 * lift)
            to[p * 3 + 1] = Float(Double(to[p * 3 + 1]) - 2 * lift)
        }
        let limbs = [Arm3D.ClothLimb(a: V3(60, 30, 0), b: elbow, r: 14, worn: true),
                     Arm3D.ClothLimb(a: elbow, b: V3(elbow.x + 50 * lift, elbow.y + 60, 0), r: 11, worn: false)]
        sim.step(to, limbs, active: lift, dt: i == 30 ? 0.05 : 1.0 / 60)
        if i % 6 == 5 {
            let f = oracle["cloth"]["frames"][k]
            k += 1
            near(sim.off(rest), f["off"], "cloth frame \(i) off")
            let xs = list(f["x"])
            #expect(sim.x.count == xs.count)
            for (j, (a, b)) in zip(sim.x, xs).enumerated() where abs(Double(a) - b) > 1e-4 * (1 + abs(b)) {
                Issue.record("cloth frame \(i) node \(j / 3) axis \(j % 3): \(a) against \(b)")
                break
            }
        }
    }
    #expect(k == 10)
    sim.settle(rest, 0.5)
    let settled = list(oracle["cloth"]["settled"])
    #expect(sim.x.count == settled.count)
    for (a, b) in zip(sim.x, settled) where abs(Double(a) - b) > 1e-4 * (1 + abs(b)) {
        Issue.record("settled \(a) against \(b)")
        break
    }
}

/// `DRAWN`: a pixel 16 opaque is drawn, one 15 is not (the oracle's cape has none between clear and 200): a faint edge
/// of the cape is cut with it from 16, and is the cape's soft rim below.
@Test func aClothsFaintEdgeIsCutWithItFromSixteenOpaque() throws {
    let (cw, ch) = (60, 80)
    func cut(_ faint: UInt8) throws -> Arm3D.ClothCut {
        var px = [UInt8](repeating: 0, count: cw * ch * 4)
        for y in 5..<60 { for x in 25...39 { px[(y * cw + x) * 4 + 3] = x == 39 ? faint : 255 } }
        return try #require(Arm3D.cutCloth(px, cw, ch, Arm3D.P2(30, 5), Arm3D.P2(30, 65), 10, 1))
    }
    #expect(try cut(16).piece[30 * cw + 39] == 1 && cut(15).piece[30 * cw + 39] == 3 && cut(15).piece[30 * cw + 38] == 1)
}

/// Two cloths of one layer (each side's arm under its own): the layer wears one's cut at a time, the other staying in
/// it until the first is back; and one put back takes off only its own cut.
@Test func oneLayerWearsOneClothsCutAtATime() throws {
    let host = Arm3D.ClothHost(rect: SIMD4(330, 560, 100, 240), atlasRect: SIMD4(0, 0, 16, 16), uvRect: SIMD4(0, 0, 1, 1),
                               atlas: [UInt8](repeating: 255, count: 16 * 16 * 4), aw: 16, ah: 16, rest: corners(330, 560, 100, 240), indices: [0, 1, 2, 1, 3, 2])
    let arm = Arm3D.ClothArm(s: V3(380, 580, 0), e: V3(385, 800, 0), w: V3(388, 1000, 0), upper: 30, fore: 25, side: -1)
    var a = try #require(Arm3D.ClothLayer.bind(2, host, over: [], arm), "a cloth on the arm")
    var b = try #require(Arm3D.ClothLayer.bind(2, host, over: [], arm))
    #expect(a.piece.id != b.piece.id)
    var worn: [Int: UInt64] = [:]
    let raised = (s: V3(380, 580, 0), e: V3(450, 500, 0), w: V3(470, 380, 0))
    a.step(host.rest, s: raised.s, e: raised.e, w: raised.w, active: 1, dt: 1.0 / 60, worn: &worn)
    b.step(host.rest, s: raised.s, e: raised.e, w: raised.w, active: 1, dt: 1.0 / 60, worn: &worn)
    #expect(a.awake && !b.awake && worn == [2: a.piece.id])
    // Its layer wearing another's cut meanwhile (as it never does here), the first put back leaves it on.
    worn[2] = b.piece.id
    for _ in 0..<120 where a.awake { a.step(host.rest, s: arm.s, e: arm.e, w: arm.w, active: 0, dt: 1.0 / 60, worn: &worn) }
    #expect(!a.awake && worn == [2: b.piece.id])
    // Its own cut taken off once it is back, the other's turn.
    worn = [:]
    a.step(host.rest, s: raised.s, e: raised.e, w: raised.w, active: 1, dt: 1.0 / 60, worn: &worn)
    for _ in 0..<120 where a.awake { a.step(host.rest, s: arm.s, e: arm.e, w: arm.w, active: 0, dt: 1.0 / 60, worn: &worn) }
    #expect(!a.awake && worn.isEmpty)
    b.step(host.rest, s: raised.s, e: raised.e, w: raised.w, active: 1, dt: 1.0 / 60, worn: &worn)
    #expect(b.awake && worn == [2: b.piece.id])
}

/// What a cloth's layer has drawn over it is drawn over the cloth too (`over`, arm3dArm.ts:616): what lies after it and
/// is drawn as an ordinary picture (`renderKind`: not her neck, nor an eye white or an iris, with a side or without),
/// not her arm's own.
@MainActor @Test func whatIsDrawnOverAClothIsWhatTheWebDrawsAsAnOrdinaryPictureAfterItsLayer() throws {
    var layers = try herLayers([("wave", oracle["models"]["figure"])])
    let cape = try armSource("cape", role: "topwear", side: nil, at: (330, 560, 100, 240), region: SIMD4(0.75, 0.25, 0.25, 0.25))
    layers.insert(Arm3D.Arms.Layer(id: 30, source: cape, rest: corners(330, 560, 100, 240), indices: [0, 1, 2, 1, 3, 2]), at: 5)
    let over: [(String, String, String?)] = [
        ("throat", "neck", nil), ("eyewhite-x", "eyewhite", nil), ("silly", "iris-silly", nil), ("heart-R", "lovestruck-heart", "R"),
        ("glove", "handwear", "R"), ("scarf", "neckwear", nil), ("eyelash-L", "eyelash", "L"),
    ]
    for (k, (name, role, side)) in over.enumerated() {
        let source = try armSource(name, role: role, side: side, at: (330, 560, 100, 240), region: SIMD4(0, 0.25, 0.25, 0.25))
        layers.insert(Arm3D.Arms.Layer(id: 40 + k, source: source, rest: corners(330, 560, 100, 240), indices: [0, 1, 2, 1, 3, 2]), at: 6 + k)
    }
    // (Her atlas four times as fine, opaque throughout.)
    let fine = (0..<64 * 64).flatMap { p -> [UInt8] in
        let at = ((p / 64 / 4) * 16 + p % 64 / 4) * 4
        return Array(herAtlas.pixels[at..<at + 4])
    }
    let figure = Arm3D.Figure(layers: layers.map(\.source), regions: layers.map { let a = $0.source.atlas; return Arm3D.Arms.inPixels(SIMD4(a.x, a.y, a.w, a.h), width: 64, height: 64) },
                              rest: layers.map(\.rest), indices: layers.map(\.indices), atlas: Arm3D.AtlasPixels(pixels: fine, width: 64, height: 64),
                              canvas: herCanvas, ordinary: layers.map { Arm3D.ordinary($0.source) })
    let side = try #require(Arm3D.Side.bind(figure, "L"))
    let cloth = try #require(side.cloths.first { layers[$0.host].source.name == "cape" })
    #expect(cloth.over.map { layers[$0].source.name } == ["scarf", "eyelash-L"])
}

/// A cloth is cut from her atlas as her renderer draws it, its patches on (arm3dClothLayer.ts:92 reads the texture),
/// not from her atlas as the package gives it, which her arms are taken from: her cape clear in the one, drawn in the other.
@MainActor @Test func aClothIsCutFromHerAtlasAsDrawn() throws {
    var layers = try herLayers([("wave", oracle["models"]["figure"])])
    let cape = try armSource("cape", role: "topwear", side: nil, at: (330, 560, 100, 240), region: SIMD4(0.75, 0.25, 0.25, 0.25))
    layers.insert(Arm3D.Arms.Layer(id: 30, source: cape, rest: corners(330, 560, 100, 240), indices: [0, 1, 2, 1, 3, 2]), at: 5)
    let fine = (0..<64 * 64).flatMap { p -> [UInt8] in
        let at = ((p / 64 / 4) * 16 + p % 64 / 4) * 4
        return Array(herAtlas.pixels[at..<at + 4])
    }
    // (Her cape's region, x 48–63 and y 16–31, clear in her atlas as the package gives it.)
    var asRead = fine
    for y in 16..<32 { for x in 48..<64 { asRead.replaceSubrange((y * 64 + x) * 4..<(y * 64 + x) * 4 + 4, with: [0, 0, 0, 0]) } }
    func capes(drawn: [UInt8]?) throws -> Int {
        var figure = Arm3D.Figure(layers: layers.map(\.source), regions: layers.map { let a = $0.source.atlas; return Arm3D.Arms.inPixels(SIMD4(a.x, a.y, a.w, a.h), width: 64, height: 64) },
                                  rest: layers.map(\.rest), indices: layers.map(\.indices), atlas: Arm3D.AtlasPixels(pixels: asRead, width: 64, height: 64),
                                  canvas: herCanvas, ordinary: layers.map { Arm3D.ordinary($0.source) })
        figure.drawn = drawn.map { Arm3D.AtlasPixels(pixels: $0, width: 64, height: 64) }
        return try #require(Arm3D.Side.bind(figure, "L")).cloths.filter { layers[$0.host].source.name == "cape" }.count
    }
    #expect(try capes(drawn: fine) == 1)
    #expect(try capes(drawn: nil) == 0)
}

/// A piece cut out of a layer she shared, drawn from a picture of its own, is no cloth (arm3dArm.ts); the layer it is
/// beside, cut the same, is.
@MainActor @Test func aPieceCutOutOfHerLayerIsNoCloth() throws {
    var layers = try herLayers([("wave", oracle["models"]["figure"])])
    for name in ["cape", "cape-piece"] {
        let cape = try armSource(name, role: "topwear", side: nil, at: (330, 560, 100, 240), region: SIMD4(0.75, 0.25, 0.25, 0.25))
        layers.insert(Arm3D.Arms.Layer(id: 30 + layers.count, source: cape, rest: corners(330, 560, 100, 240), indices: [0, 1, 2, 1, 3, 2], cut: name == "cape-piece"), at: 5)
    }
    // (Her atlas four times as fine, opaque throughout.)
    let fine = (0..<64 * 64).flatMap { p -> [UInt8] in
        let at = ((p / 64 / 4) * 16 + p % 64 / 4) * 4
        return Array(herAtlas.pixels[at..<at + 4])
    }
    let figure = Arm3D.Figure(layers: layers.map(\.source), regions: layers.map { let a = $0.source.atlas; return Arm3D.Arms.inPixels(SIMD4(a.x, a.y, a.w, a.h), width: 64, height: 64) },
                              rest: layers.map(\.rest), indices: layers.map(\.indices), atlas: Arm3D.AtlasPixels(pixels: fine, width: 64, height: 64),
                              canvas: herCanvas, ordinary: layers.map { Arm3D.ordinary($0.source) }, cutPieces: Set(layers.indices.filter { layers[$0].cut }))
    let side = try #require(Arm3D.Side.bind(figure, "L"))
    #expect(side.cloths.map { layers[$0.host].source.name } == ["cape"])
}

/// A layer given twice: the second suppressed as a duplicate, only the other's piece is cut out and drawn.
@Test func aDuplicatesPieceIsNotDrawnTheOthersIs() throws {
    // A choker 80 × 40 (as `rust/fixtures/bake-figure`'s): its band, a string, a gem hanging below; twice, the second
    // the same (a duplicate), the inventory naming its gem first.
    var art = [UInt8](repeating: 0, count: 80 * 40 * 4)
    for y in 0..<40 {
        for x in 0..<80 {
            let c: [UInt8]? = y < 6 ? [30, 30, 40, 255] : (x == 40 && y < 12) ? [220, 200, 80, 255] : ((34..<47).contains(x) && (12..<30).contains(y)) ? [200, 30, 60, 255] : nil
            if let c { art.replaceSubrange((y * 80 + x) * 4..<(y * 80 + x) * 4 + 4, with: c) }
        }
    }
    let choker = RigContactRaster(width: 80, height: 40, pixels: art)
    let layers = try ["neckwear", "neckwear-again"].enumerated().map { i, name in
        RigAccessoryArtwork.Layer(id: i, source: try armSource(name, role: "neckwear", side: nil, at: (370, 640, 100, 100), region: SIMD4(0, 0, 1, 1)))
    }
    let gem = { (layer: String) in
        RigPlaybackDocument.Part(name: "gem", layer: layer, separate: false, box: [412.5, 670, 428.75, 715], anchor: [420, 655], bone: "neck",
                                 motion: .dangle, material: "metal", stiffness: 0.6, weight: 0.5)
    }
    let plan = try RigArtworkPlan(layers: layers, images: [0: choker, 1: choker], neckTop: 0, faceCenterX: 450,
                                  parts: RigPlaybackDocument.PartProfile(source: "ai-vision", parts: [gem("neckwear-again"), gem("neckwear")]),
                                  canvas: RigPlaybackDocument.Size(width: 900, height: 1300))
    #expect(plan.suppressedIDs == [1])
    #expect(plan.cutPixels.count == 1 && plan.renderSources.contains { $0.source.name == "part:1:gem" } && !plan.renderSources.contains { $0.source.name == "part:0:gem" })
}

/// rust/fixtures/arm-picture-levels.json (rust/scripts/arm-picture-levels.ts): a picture and its levels as Chromium makes
/// them. (Read by JSONDecoder.)
private struct PictureLevels: Decodable {
    let width: Int, height: Int
    let pixels: [UInt8]
    let levels: [[UInt8]]
}

@Test func aMipmappedPictureHasTheLevelsTheTypeScriptPlayersBrowserMakes() throws {
    // A 21 × 11 picture of random bytes uploaded straight, `generateMipmap`ped and each level read back, in Chromium on
    // ANGLE on Metal, as the parity runs draw. Odd across, a level there is not a 2 × 2 mean of the one above (that drifts
    // a texel by its far side); the hand's edges are read from these levels.
    guard let device = MTLCreateSystemDefaultDevice(), let queue = device.makeCommandQueue() else {
        #expect(ProcessInfo.processInfo.environment["MYRIAD_REQUIRE_GPU"] == nil, "MYRIAD_REQUIRE_GPU is set but there is no Metal device")
        return
    }
    let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../rust/fixtures/arm-picture-levels.json").standardizedFileURL
    let seen = try JSONDecoder().decode(PictureLevels.self, from: Data(contentsOf: url))
    try #require(seen.pixels.count == seen.width * seen.height * 4)
    func picture(_ mip: Bool) throws -> MTLTexture {
        try #require(Arm3D.View.upload(Arm3D.Tex(pixels: seen.pixels, width: seen.width, height: seen.height, mip: mip), device: device, queue: queue))
    }
    func read(_ t: MTLTexture, _ level: Int) -> [UInt8] {
        let w = max(t.width >> level, 1), h = max(t.height >> level, 1)
        var out = [UInt8](repeating: 0, count: w * h * 4)
        t.getBytes(&out, bytesPerRow: w * 4, from: MTLRegionMake2D(0, 0, w, h), mipmapLevel: level)
        return out
    }
    // (Not mipmapped, `LINEAR`: its pixels alone.)
    let plain = try picture(false)
    #expect(plain.mipmapLevelCount == 1 && read(plain, 0) == seen.pixels)
    let texture = try picture(true)
    #expect(texture.mipmapLevelCount == seen.levels.count + 1)
    #expect(read(texture, 0) == seen.pixels)
    // Where it was measured, on an Apple GPU, to the byte. A virtual machine's GPU (CI's macOS runners: "Apple
    // Paravirtual device") rounds a weight between texels its own way: a level off at each step, made from the one above
    // as it came out (rust/src/arm3d/tests.rs allows the same off Metal).
    let virtual = device.name.localizedCaseInsensitiveContains("paravirtual")
    for (i, want) in seen.levels.enumerated() where i + 1 < texture.mipmapLevelCount {
        let level = i + 1, got = read(texture, level), far = virtual ? level : 0
        let off = zip(got, want).enumerated().filter { abs(Int($0.element.0) - Int($0.element.1)) > far }.map { "\($0.offset): \($0.element.0) not \($0.element.1)" }
        #expect(got.count == want.count && off.isEmpty, "level \(level) (\(max(seen.width >> level, 1)) × \(max(seen.height >> level, 1))) on \(device.name): \(off)")
    }
}

@Test func aBakedPicturesLevelsAreThoseTheTypeScriptPlayersBrowserMakes() throws {
    // The same levels made on the CPU, each from the one above, to the byte.
    let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../rust/fixtures/arm-picture-levels.json").standardizedFileURL
    let seen = try JSONDecoder().decode(PictureLevels.self, from: Data(contentsOf: url))
    let got = Arm3D.BakeSource(pixels: seen.pixels, width: seen.width, height: seen.height, mip: true).levels
    try #require(got.count == seen.levels.count + 1)
    #expect(got[0].pixels == seen.pixels)
    for (level, want) in seen.levels.enumerated() { #expect(got[level + 1].pixels == want, "level \(level + 1)") }
    // Of the pictures an arm is baked from, the portrait's arm alone has them (`view.picture(…, true)`, arm3dArm.ts).
    let from = Arm3D.BakePictures(whole: [UInt8](repeating: 0, count: 32), arm: [UInt8](repeating: 0, count: 32), 4, 2, key: [UInt8](repeating: 0, count: 16), 2, 2)
    #expect([from.whole, from.arm, from.key].map(\.levels.count) == [1, 3, 1])
}

/// rust/fixtures/arm-bake-oracle.json (rust/scripts/arm-bake-oracle.ts): the web's own bake program drawing small meshes
/// from a picture of noise, in Chromium on ANGLE on Metal. (Read by JSONDecoder.)
private struct BakeOracle: Decodable {
    struct Picture: Decodable { let width: Int, height: Int, pixels: [UInt8] }
    struct Pass: Decodable { let mip: Bool, rect: [Double], minFace: Double, maskFrom: Double, vmax: Double, over: [Double]?, inset: Double, at: [Double] }
    struct Job: Decodable { let uv: [Double], idx: [UInt32], view: [Double], overRows: [Double], passes: [Pass], baked: [UInt8] }
    let width: Int, height: Int
    let picture: Picture
    let jobs: [Job]
}

@Test func aSleevesTextureIsBakedAsTheTypeScriptPlayersGpuDrawsIt() throws {
    // Larger and smaller than its pixels, with its mipmaps and without, over edges texels' middles lie on, one pass after
    // another, and only so far inside its outline.
    let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../rust/fixtures/arm-bake-oracle.json").standardizedFileURL
    let oracle = try JSONDecoder().decode(BakeOracle.self, from: Data(contentsOf: url))
    let (w, h, picture) = (oracle.width, oracle.height, oracle.picture)
    func source(_ mip: Bool) -> Arm3D.BakeSource { Arm3D.BakeSource(pixels: picture.pixels, width: picture.width, height: picture.height, mip: mip) }
    let plain = source(false), mipmapped = source(true)
    // (`lay` reads no pose: its mesh is made already.)
    let pose = drawnPose(Arm3D.Shape.of(try model("bust"), x: 0, y: 0))
    #expect(oracle.jobs.count == 12)
    var near = 0
    for (i, job) in oracle.jobs.enumerated() {
        let uv = stride(from: 0, to: job.uv.count, by: 2).map { Arm3D.P2(job.uv[$0], job.uv[$0 + 1]) }
        var out = [Double](repeating: 0, count: w * h * 4)
        for pass in job.passes {
            let vary = uv.indices.map { Arm3D.Vary(src: Arm3D.P2(pass.at[$0 * 3], pass.at[$0 * 3 + 1]), face: pass.at[$0 * 3 + 2], v: uv[$0].y) }
            let over = pass.over.map { (from: Arm3D.P2($0[0], $0[1]), to: Arm3D.P2($0[2], $0[3]), r: $0[4]) }
            let made = Arm3D.BakePass(src: pass.mip ? mipmapped : plain, rect: SIMD4(pass.rect[0], pass.rect[1], pass.rect[2], pass.rect[3]), pose: pose, rest: 0,
                                      minFace: pass.minFace, maskFrom: pass.maskFrom, vmax: pass.vmax, over: over, inset: pass.inset)
            Arm3D.lay(&out, w, h, uv: uv, vary: vary, idx: job.idx, made, Arm3D.P2(job.view[0], job.view[1]), (job.overRows[0], job.overRows[1]))
        }
        let got = out.map { UInt8(($0 * 255).rounded()) }
        try #require(got.count == job.baked.count)
        // The texels a picture wrote, each one; their colours to the byte (one texel of the inset's a level off), but for
        // some read between two levels (a GPU's level is its own log2), a level off. Job 0, larger than its pixels, reads
        // the first level alone.
        var other: [Int] = [], off: [Int] = [], written = 0
        for at in stride(from: 0, to: got.count, by: 4) {
            if got[at + 3] != job.baked[at + 3] { other.append(at / 4) }
            if got[at + 3] > 0 { written += 1 }
            var far = 0
            for c in at..<(at + 3) { far = max(far, abs(Int(got[c]) - Int(job.baked[c]))) }
            if far > 0 { off.append(far) }
        }
        #expect(other.isEmpty, "job \(i): written by one alone \(other)")
        let between = i != 0 && job.passes.contains { $0.mip }
        let allowed = between ? written * 9 / 20 : 1
        #expect(off.count <= allowed && off.allSatisfy { $0 == 1 }, "job \(i): \(off.count) of \(written) texels off, by up to \(off.max() ?? 0)")
        near += off.count
    }
    #expect(near <= 360, "\(near) texels a level off")
}

@Test func theHandIsDepthTestedAsTheWebDrawsItWhileItMarksTheStencil() {
    // `drawHand` turns the stencil test on for the hand, its depth test left on as `draw` set it (`LEQUAL`): of a
    // finger's near and far side the near is drawn, whichever comes last (of two as near, the last). No other pass
    // reads depth.
    #expect(Arm3D.View.depthTest(.markHand) == (.lessEqual, true))
    #expect(Arm3D.View.depthTest(.depth) == (.lessEqual, true))
    for ds in [Arm3D.View.Ds.off, .notHand, .markArm, .onArm] { #expect(Arm3D.View.depthTest(ds) == (.always, false), "\(ds)") }
}

// arm3d.test.ts「what a bust wears about its forearm goes with the forearm, not with a hand held up over it out of the
// picture」.
@Test func whatABustWearsAboutItsForearmGoesWithTheForearm() throws {
    let shape = Arm3D.Shape.of(try model("bust"), x: 100, y: 50)
    let hanging = Arm3D.wornOn(Arm3D.Motion(shape, wave: false, out: 0, keepHand: false, hang: nil, away: 0), shape)
    let e = hanging.e, along = hanging.w - e, long = hypot(along.x, along.y)
    for part in [0.15, 0.4, 0.6, 0.8] {
        for off in [-60.0, -30, 0, 30, 60] {
            let bone = Arm3D.bone(x: e.x + along.x * part - along.y / long * off, y: e.y + along.y * part + along.x / long * off, hanging: hanging)
            #expect(bone == Arm3D.Bone(a: 1, b: 2), "\(part) \(off)")
        }
    }
    // Come to rest, its hand is down as well; raised, where it is.
    let up = Arm3D.Motion(shape, wave: false, out: 0, keepHand: false, hang: nil, away: 0).keyPose(0, shape.rest.s)
    for (a, b) in zip(Arm3D.wornAt(up, hanging: hanging, shape, atRest: true).hand, hanging.hand) {
        #expect(hypot(a.x - b.x, a.y - b.y) < 1e-9 && abs(a.z - b.z) < 1e-9)
    }
    #expect(Arm3D.wornAt(up, hanging: hanging, shape, atRest: false).hand == up.hand)
    // A standing figure's as its motion hangs it, its hand drawn hanging or not.
    var standing = shape
    standing.restFore = 260
    let motion = Arm3D.Motion(standing, wave: false, out: 0, keepHand: false, hang: nil, away: 0)
    #expect(Arm3D.wornOn(motion, standing).hand == motion.keyPose(0, standing.rest.s).hand)
}

@Test func aBustsPlainSleeveGoesOverIntoItsGesturesAndOneTrimmedThereDoesNot() {
    #expect([0.49, 0.4, 0.34, 0.33, 0.3].map { Arm3D.plainLifted($0) } == [true, true, true, false, false])
    #expect(Arm3D.band(nil, over: false) == .zero)
    #expect(Arm3D.band(Arm3D.P2(0.3, 0.62), over: true) == V3(0.3, 0.62, 2))
    #expect(Arm3D.band(Arm3D.P2(0.3, 0.62), over: false) == V3(0.3, 0.62, 1))
}
