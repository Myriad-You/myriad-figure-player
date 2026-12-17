import FigureJSONValue
import Foundation
import Testing
@testable import MyriadFigurePlayer

/// Which of her mouths shows as the maniac's comes up over her speaking one, stays half way and goes down, as the
/// TypeScript player has it: rust/fixtures/mouth-oracle.json, from rust/scripts/mouth-oracle.ts; the Rust port holds
/// itself to the same file.
// On the main thread: binding a package takes more stack than a test task's thread has, in a debug build.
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
