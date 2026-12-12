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
    // Her manifest is a playback and its atlas, no more (`src/fixtures/test-figure`'s); her playback is read as it is.
    let manifest = try JSONDecoder().decode(JSONValue.self, from: Data(contentsOf: dir.appending(path: "manifest.json")))
    let asset = try RigPreviewAsset(playbackData: JSONEncoder().encode(manifest["anime25dPlayback"]), atlasData: Data(contentsOf: dir.appending(path: "atlas.png")))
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
