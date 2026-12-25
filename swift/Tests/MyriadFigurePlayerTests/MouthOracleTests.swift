import FigureJSONValue
import Foundation
import Testing
@testable import MyriadFigurePlayer

/// Which of her mouths shows as the maniac's comes up over her speaking one, stays half way and goes down, as the
/// TypeScript player has it: rust/fixtures/mouth-oracle.json, from rust/scripts/mouth-oracle.ts; the Rust port holds
/// itself to the same file.
// (On the main thread: in a debug build this test's own frames, players and scenes held by value, leave too little of a
// test thread's stack for hers.)
@Test @MainActor func herMouthUnderTheManiacsIsTheOneTheTypeScriptPlayerShows() throws {
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
    func read(_ path: String) throws -> [String: Any] {
        try #require(JSONSerialization.jsonObject(with: Data(contentsOf: repository.appending(path: path))) as? [String: Any])
    }
    let oracle = try read("rust/fixtures/mouth-oracle.json"), docs = try read("docs/driver.json")
    let playbacks = try #require(oracle["packages"] as? [[String: Any]]), fades = try #require(oracle["mouths"] as? [String])
    let frames = try #require(oracle["frames"] as? [[String: Any]]), dts = try #require(oracle["dts"] as? [Double])
    let packages = try playbacks.map { try RigPreviewAsset(playbackData: JSONSerialization.data(withJSONObject: $0), atlasData: try testFigureAtlas()) }
    // Each mouth's layer is named alike in every package.
    let layers = try #require(playbacks[0]["layers"] as? [[String: Any]])
    let mouths = try fades.map { fade in try #require(layers.first { $0["fade"] as? String == fade }?["name"] as? String) }
    var rest: [String: JSONValue] = [:]
    for field in try #require(docs["numbers"] as? [[String: Any]]) { rest[try #require(field["name"] as? String)] = .number(oracleNumber(field["rest"])) }
    for (name, on) in try #require(oracle["switches"] as? [String: Bool]) { rest[name] = .bool(on) }
    var compared = 0
    // (The one whose package is replaced on the way: drawn and painted mouths both, in one run.)
    for each in try #require(oracle["cases"] as? [[String: Any]]) where each["name"] as? String == "replaced" {
        let name = try #require(each["name"] as? String), of = try #require(each["of"] as? [Int]), shown = try #require(each["shown"] as? [[Double]])
        var player = try RigFigurePlayer(asset: packages[of[0]], random: { 0.5 }), wrong: [String] = []
        for (index, numbers) in frames.enumerated() {
            if index > 0, of[index] != of[index - 1] { try player.replace(asset: packages[of[index]]) }
            var patch = rest
            for (number, value) in numbers { patch[number] = .number(oracleNumber(value)) }
            player.driving.set(patch)
            let frame = try player.tick(dts[index])
            let ids = Dictionary(player.scene.bindings.geometry.layers.map { ($0.entry.source.name, $0.id) }, uniquingKeysWith: { a, _ in a })
            func opacity(_ frame: RigSceneMotion.Frame, _ mouth: String) -> Double { frame.layers.first { $0.id == ids[mouth] }?.opacity ?? 0 }
            for (mouth, theirs) in zip(mouths, shown[index]) {
                let ours = opacity(frame, mouth)
                if !(abs(ours - theirs) < 1e-4) { wrong.append("frame \(index) \(mouth): \(ours) for \(theirs)") }
            }
            // Kept as data and drawn again, she shows the same ones.
            if index % 25 == 0 {
                let kept = try FigurePose(json: try #require(player.getPose()).json()), again = try #require(player.poseFrame(kept))
                for mouth in mouths { #expect(opacity(again, mouth) == opacity(frame, mouth), "\(name) \(index) \(mouth), drawn again") }
            }
        }
        compared += frames.count
        #expect(wrong.isEmpty, "\(name): \(wrong.count) shown otherwise: \(wrong.prefix(20))")
    }
    #expect(compared > 500)
}

/// Her mouth chosen alone, asked step after step where one leads another by about what it must, two are called for alike
/// and a handoff is half done (`steps`).
@Test func herMouthTakesOverFromAnotherWhereTheTypeScriptPlayersDoes() throws {
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
    let oracle = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: repository.appending(path: "rust/fixtures/mouth-oracle.json"))) as? [String: Any])
    let steps = try #require(oracle["steps"] as? [String: Any]), fades = try #require(oracle["mouths"] as? [String])
    let asked = try #require(steps["asked"] as? [[Double]]), times = try #require(steps["times"] as? [Double])
    let docs = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: repository.appending(path: "docs/driver.json"))) as? [String: Any])
    let fields = try #require(docs["numbers"] as? [[String: Any]])
    let keys = try #require(steps["numbers"] as? [String]).map { name in
        try #require(RigDriver.Key(rawValue: fields.first { $0["name"] as? String == name }?["poseV1Key"] as? String ?? name), "\(name)")
    }
    let playback = try #require((oracle["packages"] as? [[String: Any]])?.first)
    let profile = try JSONDecoder().decode(RigMouthProfile.self, from: JSONSerialization.data(withJSONObject: try #require(playback["mouthProfile"])))
    var wrong: [String] = []
    for (how, painted) in [("drawn", false), ("painted", true)] {
        let shown = try #require(steps[how] as? [[Double]])
        var choice = try RigMouthTransition(profile: profile), frame = RigMouthRuntime.OpacityFrame()
        for (i, values) in asked.enumerated() {
            var driver = RigDriver()
            for (key, value) in zip(keys, values) { driver[keyPath: key.path] = value }
            let mouth = driver.mouthRuntimeDriver, sample = choice.sample(mouth.transition, time: times[i])
            frame.update(driver: mouth, active: sample.material, continuousMouth: painted, handoff: sample)
            for (fade, theirs) in zip(fades, shown[i]) {
                let ours = frame.opacity(fade: fade, side: nil)
                if !(abs(ours - theirs) < 1e-4) { wrong.append("\(how) \(i) \(fade): \(ours) for \(theirs)") }
            }
        }
    }
    #expect(asked.count > 1500 && wrong.isEmpty, "\(wrong.count) shown otherwise: \(wrong.prefix(20))")
}

/// Where her mouth is and how large, however little her jaw opens and whatever shape she says (`lips`).
@Test func herMouthIsWhereAndAsLargeAsTheTypeScriptPlayers() throws {
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
    func read(_ path: String) throws -> [String: Any] {
        try #require(JSONSerialization.jsonObject(with: Data(contentsOf: repository.appending(path: path))) as? [String: Any])
    }
    let oracle = try read("rust/fixtures/mouth-oracle.json"), lips = try #require(oracle["lips"] as? [String: Any])
    let fields = try #require(try read("docs/driver.json")["numbers"] as? [[String: Any]])
    let keys = try #require(lips["numbers"] as? [String]).map { name in
        try #require(RigDriver.Key(rawValue: fields.first { $0["name"] as? String == name }?["poseV1Key"] as? String ?? name), "\(name)")
    }
    let boxes = try #require(lips["boxes"] as? [String: [Double]]), asked = try #require(lips["asked"] as? [[Double]])
    let playback = try #require((oracle["packages"] as? [[String: Any]])?.first), anchors = try #require(playback["anchors"] as? [String: Any])
    func decoded<T: Decodable>(_ type: T.Type, _ value: Any?) throws -> T {
        try JSONDecoder().decode(type, from: JSONSerialization.data(withJSONObject: try #require(value)))
    }
    var drawnProfile = try #require(playback["mouthProfile"] as? [String: Any])
    drawnProfile["bridges"] = lips["bridges"]
    let profile = try decoded(RigMouthProfile.self, drawnProfile)
    let mouth = try decoded(RigFacialAnchor.self, anchors["mouth"]), face = try decoded(RigFacialAnchor.self, anchors["face"])
    var wrong: [String] = [], compared = 0
    for drawn in try #require(lips["drawn"] as? [[String: Any]]) {
        let without = try #require(drawn["without"] as? [String]), theirs = try #require(drawn["lips"] as? [[Double]])
        let layers: [RigFeatureLayer] = boxes.filter { !without.contains($0.key) }.map { fade, at in
            RigFeatureLayer(role: fade, fade: fade, side: nil, x: at[0], y: at[1], w: at[2], h: at[3])
        }
        for (values, there) in zip(asked, theirs) {
            var driver = RigDriver()
            for (key, value) in zip(keys, values) { driver[keyPath: key.path] = value }
            var state = try RigMouthRuntime.PlaybackState(profile: profile, layers: layers, mouth: mouth, face: face)
            let m = state.sample(driver: driver.mouthRuntimeDriver).morph
            let ours: [Double] = [m.centerX, m.centerY, m.width, m.height, m.openCenterY, m.openHeight, m.wide, m.round, m.narrow]
            compared += 1
            if zip(ours, there).contains(where: { !(abs($0 - $1) < 1e-4) }) { wrong.append("without \(without), \(values): \(ours) for \(there)") }
        }
    }
    #expect(compared > 700 && wrong.isEmpty, "\(wrong.count) of \(compared) elsewhere: \(wrong.prefix(10))")
}
