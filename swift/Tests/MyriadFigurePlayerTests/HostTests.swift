import Foundation
import Testing
@testable import MyriadFigurePlayer

// What a host asks of her (`armVariantGestures`, `raisedArmVariants`, `armGestureAim`, `aimArm`, `hitTestTouch`) held to
// the TypeScript player's: rust/fixtures/host-oracle.json, from rust/scripts/host-oracle.ts. The Rust port holds itself to
// the same file (rust/src/tests/tests_host.rs).

/// An aim as the oracle says it, a number it has none of no number (one JSON cannot hold is written as a text).
private func aim(_ of: JSONValue) -> RigArmAim? {
    guard of != .null else { return nil }
    func n(_ key: String) -> Double { of[key].finiteNumber ?? .nan }
    return RigArmAim(out: n("out"), up: n("up"), forward: n("forward"), swivel: of["swivel"] == .null ? 0 : n("swivel"), hand: of["hand"].string)
}

@Test @MainActor func aHostIsAnsweredAsTheTypeScriptPlayerAnswersIt() throws {
    let oracle = try JSONValue.parse(String(contentsOf: poseRepository.appending(path: "rust/fixtures/host-oracle.json"), encoding: .utf8))
    #expect(RigPackageFormat.Version.allCases.map { Double($0.rawValue) } == oracle["versionsRead"].array.compactMap(\.finiteNumber))
    let sides: [(RigArmChoreography.Side, String)] = [(.left, "L"), (.right, "R")]
    var aimed = 0, found = 0
    for of in oracle["cases"].array {
        let name = of["name"].string ?? ""
        var her = try posedPlayer(of)
        for (i, (side, code)) in sides.enumerated() {
            let gestures = of["gestures"][code].array.compactMap(\.string)
            #expect(her.scene.armGestures[i] == gestures, "\(name) \(code)")
            for (gesture, theirs) in zip(gestures + ["none"], of["aims"][code].array) {
                let ours = her.scene.armGestureAim(side, gesture: gesture), theirs = aim(theirs)
                #expect(ours?.hand == theirs?.hand && (ours == nil) == (theirs == nil), "\(name) \(code) \(gesture)")
                guard let ours, let theirs else { continue }
                for (a, b) in [(ours.out, theirs.out), (ours.up, theirs.up), (ours.forward, theirs.forward), (ours.swivel, theirs.swivel)] {
                    #expect(abs(a - b) < 1e-9, "\(name) \(code) \(gesture): \(a) for \(b)")
                }
                aimed += 1
            }
        }
        let touch = RigSceneTouchSurface(geometry: her.scene.bindings.geometry)
        for (k, (each, after)) in zip(of["stretches"].array, of["after"].array).enumerated() {
            if each["swap"] != .null { try her.replace(bindings: posedPlayer(of).scene.bindings) }
            if let seconds = each.object["loop"] { her.setLoop(seconds.finiteNumber) }
            for (side, code) in sides { if let to = each["aims"].object[code] { her.aimArm(side, aim(to)) } }
            let frame = try movePosed(&her, each), what = "\(name) \(k)"
            for (i, (_, code)) in sides.enumerated() { #expect(her.scene.raisedGestures[i] == after["raised"][code].string, "\(what) \(code)") }
            let theirs = try FigurePose(json: String(decoding: JSONEncoder().encode(JSONValue.object(["version": .number(2), "arms": after["arms"]])), as: UTF8.self))
            nearPose(her.getPose()?.value["arms"], theirs.value["arms"], 1e-4, what)
            for hit in after["hits"].array.map(\.array) {
                let at = SIMD2(try #require(hit[0].finiteNumber), try #require(hit[1].finiteNumber)), ours = touch.hit(at, frame: frame)
                #expect((ours == nil) == (hit.count == 2), "\(what) \(at): \(String(describing: ours)) for \(hit)")
                guard let ours, hit.count > 2 else { continue }
                #expect(ours.region?.rawValue == hit[2].string && Double(ours.layerIndex) == hit[3].finiteNumber && Double(ours.triangle) == hit[4].finiteNumber, "\(what) \(at): \(ours) for \(hit)")
                #expect(abs(ours.u - (hit[5].finiteNumber ?? .nan)) < 1e-6 && abs(ours.v - (hit[6].finiteNumber ?? .nan)) < 1e-6, "\(what) \(at): \(ours) for \(hit)")
                found += 1
            }
        }
    }
    #expect(aimed == 27 && found > 15800)
}
