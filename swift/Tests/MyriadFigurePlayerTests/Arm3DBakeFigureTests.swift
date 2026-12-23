import Foundation
import Testing
@testable import MyriadFigurePlayer

/// FNV-1a, 64 bits, as `rust/fixtures/bake-figure.json` keeps each picture.
private func fnv(_ bytes: [UInt8]) -> String {
    let h = bytes.reduce(UInt64(0xcbf29ce484222325)) { ($0 ^ UInt64($1)) &* 0x100000001b3 }
    return String(format: "%016llx", h)
}

/// Every picture her modelled arms are drawn with, bound from `rust/fixtures/bake-figure/` as the Rust port binds them
/// (`rust/fixtures/bake-figure.json`: each picture's size and FNV-1a of its bytes), to the byte. Her modelled arms on
/// both sides (an elbow baked on each wave), drawn on rows below her atlas so her hands' regions end at its bottom edge
/// (read held there); a gem cut out of her choker at load is read where it was drawn in the choker, from her atlas as it
/// came (as the web reads its image, and the Rust port since #96), and drawn into her waving arm's sleeve and mask.
@MainActor @Test func aModelledArmsPicturesAreBakedAsTheRustPortBakesThemToTheByte() throws {
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
    let dir = repository.appending(path: "rust/fixtures/bake-figure")
    // Her manifest is a playback and its atlas, no more (`src/fixtures/test-figure`'s): no whole package, and taken as it is.
    let asset = try RigPreviewAsset(playbackData: Data(contentsOf: dir.appending(path: "manifest.json")), atlasData: Data(contentsOf: dir.appending(path: "atlas.png")))
    let bindings = try asset.prepareSceneBindings()
    let geometry = bindings.geometry
    #expect(!geometry.artwork.plan.cutPixels.isEmpty, "the gem is cut out")
    // Bound as her scene binds them (her choker patched for her renderer, its gem cut out: her arms read it as it came).
    #expect(!bindings.texturePatches.isEmpty)
    let arms = try RigSceneMotion(bindings: bindings).modelled
    #expect(arms.modelled.left && arms.modelled.right)
    struct Kept: Decodable {
        struct Picture: Decodable { let name: String, width: Int, height: Int, fnv: String }
        let pictures: [Picture]
    }
    let kept = try JSONDecoder().decode(Kept.self, from: Data(contentsOf: repository.appending(path: "rust/fixtures/bake-figure.json"))).pictures
    let baked = arms.namedPictures
    #expect(baked.map(\.name) == kept.map(\.name))
    for (b, k) in zip(baked, kept) {
        #expect(b.picture.width == k.width && b.picture.height == k.height && fnv(b.picture.pixels) == k.fnv, "\(k.name)")
    }
    // Her arms are taken from her atlas as it came, whatever her renderer draws (her cloths aside: she has none): drawn
    // from an atlas cleared, they are the same to the byte.
    let raw = try geometry.artwork.atlas.textureData(patches: [])
    let cleared = try Arm3D.Arms.bind(geometry: geometry, atlas: { (raw, Data(count: raw.count)) }).namedPictures
    #expect(cleared.map(\.name) == baked.map(\.name) && zip(cleared, baked).allSatisfy { $0.picture.pixels == $1.picture.pixels })
}

@MainActor @Test func aGesturesWholeDrawnHandIsWornWithWhatIsMissingOfItWithinItsOutlineMadeGood() throws {
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
    let dir = repository.appending(path: "rust/fixtures/bake-figure")
    var manifest = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: dir.appending(path: "manifest.json"))) as? [String: Any])
    var playback = try #require(manifest["anime25dPlayback"] as? [String: Any])
    var layers = try #require(playback["layers"] as? [[String: Any]])
    for i in layers.indices {
        // Its picture nothing (its atlas's bare corner), 40 square over 300 × 400 at (150, 300) of the gesture's layer.
        if layers[i]["name"] as? String == "arm-variant-hand-wave-left" {
            var atlas = try #require(layers[i]["atlas"] as? [String: Any])
            atlas["x"] = 0
            atlas["y"] = 0
            layers[i]["atlas"] = atlas
        }
        if layers[i]["name"] as? String == "arm-variant-wave-left" {
            var variant = try #require(layers[i]["armVariant"] as? [String: Any])
            var model = try #require(variant["model"] as? [String: Any])
            let outline: [[Int]] = [[210, 360], [330, 360], [330, 480], [210, 480]]
            model["handOutline"] = [outline]
            variant["model"] = model
            layers[i]["armVariant"] = variant
        }
    }
    playback["layers"] = layers
    manifest["anime25dPlayback"] = playback
    let asset = try RigPreviewAsset(playbackData: JSONSerialization.data(withJSONObject: manifest), atlasData: Data(contentsOf: dir.appending(path: "atlas.png")))
    let arms = try RigSceneMotion(bindings: asset.prepareSceneBindings()).modelled
    let full = try #require(arms.namedPictures.first { $0.name == "L:arm-variant-wave-left/full" }).picture
    #expect(full.width == 40 && full.height == 40)
    func at(_ x: Int, _ y: Int) -> [UInt8] {
        let i = (y * 40 + x) * 4
        return Array(full.pixels[i..<(i + 4)])
    }
    #expect(at(16, 16) == [240, 210, 196, 255])
    #expect(at(4, 16)[3] == 0 && at(16, 4)[3] == 0 && at(30, 30)[3] == 0, "beside the hand")
}
