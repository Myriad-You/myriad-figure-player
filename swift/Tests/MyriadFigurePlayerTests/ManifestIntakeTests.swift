import Foundation
import Testing
@testable import MyriadFigurePlayer

private let atlas = { try! png(width: 64, height: 64) }()

/// `packaged`'s whole package with what `change` makes of its fields.
private func package(_ change: (inout [String: JSONValue]) throws -> Void = { _ in }) throws -> Data {
    guard case .object(var fields) = try JSONDecoder().decode(JSONValue.self, from: packaged()) else { throw FigureError.invalid("manifest") }
    try change(&fields)
    return try JSONEncoder().encode(JSONValue.object(fields))
}

/// Her layers' points after `frames` of a player turning her with her arms swinging.
private func turned(_ asset: RigPreviewAsset, frames: Int = 40) throws -> [[Double]] {
    var player = try RigFigurePlayer(asset: asset)
    player.set(["headYaw": .number(1), "torsoTurn": .number(1), "idleSway": .bool(false), "autoBlink": .bool(false)])
    var frame = try player.tick(1 / 60)
    for _ in 1..<frames { frame = try player.tick(1 / 60) }
    return verticesDrawn(frame, scene: player.scene).compactMap { $0["drawn"] as? [Double] }
}

/// A manifest without a whole package's fields, or with one that is not as it should be, is played for its playback, as
/// the web's player and the Rust port play it. Its `manifest` is nil; the host's own check still refuses it.
@Test func aManifestThatIsNotAWholePackageIsPlayedForItsPlayback() throws {
    let whole = try RigPreviewAsset(playbackData: package(), atlasData: atlas)
    #expect(whole.manifest != nil)
    let cases: [(String, (inout [String: JSONValue]) -> Void)] = [
        ("no quality", { $0["quality"] = nil }), ("no canvas", { $0["canvas"] = nil }), ("no textures", { $0["textures"] = nil }),
        ("no bones", { $0["bones"] = nil }), ("no parts", { $0["parts"] = nil }), ("no schema version", { $0["schemaVersion"] = nil }),
        ("bones empty", { $0["bones"] = .array([]) }), ("parts empty", { $0["parts"] = .array([]) }), ("bones no list", { $0["bones"] = .number(1) }),
        ("a schema version there is none of", { $0["schemaVersion"] = .number(99) }), ("a schema version that is no number", { $0["schemaVersion"] = .null }),
        ("a quality there is none of", { $0["quality"] = .string("solid") }), ("a canvas of nothing", { $0["canvas"] = .object([:]) }),
        ("an outfit without its topologies", { $0["outfitProfile"] = .object(["torsoTwistScale": .number(0.5)]) }),
        ("only a playback", { $0 = ["anime25dPlayback": $0["anime25dPlayback"]!] })]
    for (name, change) in cases {
        let data = try package { change(&$0) }
        #expect(throws: (any Error).self, "\(name)") { try RigManifestDocument(data: data) }
        let asset = try RigPreviewAsset(playbackData: data, atlasData: atlas)
        #expect(asset.manifest == nil, "\(name)")
        #expect(asset.unvalidatedManifestData == data, "\(name)")
        #expect(asset.playbackData == whole.playbackData, "\(name)")
    }
}

/// A whole package is read as it was: validated, its bytes and its outfit as its manifest has them. A playback alone has
/// no manifest, so no bytes of one and no outfit.
@Test func aWholePackageAndAPlaybackAloneAreReadAsTheyWere() throws {
    let data = try package { $0["outfitProfile"] = .object(["topologies": .array([.string("long-skirt")]), "secondaryPartIds": .array([]), "torsoTwistScale": .number(0.5), "secondaryMotionScale": .number(0.25)]) }
    let asset = try RigPreviewAsset(playbackData: data, atlasData: atlas), manifest = try #require(asset.manifest)
    #expect(manifest.originalData == data && asset.unvalidatedManifestData == data)
    #expect(manifest.outfit?.torsoTwistScale == 0.5 && manifest.outfit?.secondaryMotionScale == 0.25)
    #expect(asset.outfit?.torsoTwistScale == 0.5 && asset.outfit?.secondaryMotionScale == 0.25)
    #expect(asset.playbackData == manifest.playbackData)
    let bare = try RigPreviewAsset(playbackData: asset.playbackData, atlasData: atlas)
    #expect(bare.manifest == nil && bare.unvalidatedManifestData == nil && bare.outfit == nil)
}

/// What a manifest that is not a whole package says of her clothes and her chest moves her as a whole one's does. A scale
/// that is no number is as if not there.
// On the main thread: binding a package takes more stack than a test task's thread has, in a debug build.
@Test @MainActor func whatTheManifestSaysOfHerMovesHerWholePackageOrNot() throws {
    func outfit(_ twist: JSONValue) -> JSONValue { .object(["topologies": .array([.string("long-skirt")]), "secondaryPartIds": .array([]), "torsoTwistScale": twist, "secondaryMotionScale": .number(0.25)]) }
    let whole = try RigPreviewAsset(playbackData: package { $0["outfitProfile"] = outfit(.number(0.25)) }, atlasData: atlas)
    let part = try RigPreviewAsset(playbackData: package { $0["outfitProfile"] = outfit(.number(0.25)); $0["quality"] = nil }, atlasData: atlas)
    let loose = try RigPreviewAsset(playbackData: package { $0["quality"] = nil }, atlasData: atlas)
    let unread = try RigPreviewAsset(playbackData: package { $0["outfitProfile"] = outfit(.string("0.25")) }, atlasData: atlas)
    #expect(whole.manifest != nil && part.manifest == nil && loose.manifest == nil && unread.manifest == nil)
    #expect(part.outfit?.torsoTwistScale == 0.25 && part.outfit?.secondaryMotionScale == 0.25 && loose.outfit == nil)
    #expect(unread.outfit != nil && unread.outfit?.torsoTwistScale == nil && unread.outfit?.secondaryMotionScale == 0.25)
    let held = try turned(whole)
    #expect(!held.isEmpty)
    #expect(try turned(part) == held)
    #expect(try turned(loose) != held, "the outfit holds her in")
    // `replace` takes it as the first package does.
    var player = try RigFigurePlayer(asset: loose), other = try RigFigurePlayer(asset: loose)
    try player.replace(asset: part); try other.replace(asset: whole)
    for p in [player, other] { #expect(p.scene.outfit?.torsoTwistScale == 0.25) }
    // Her chest is weighted by her skin, and is all her topwear's without it.
    let field = try #require(try whole.prepareSceneBindings().chestWeightField), same = try #require(try part.prepareSceneBindings().chestWeightField)
    #expect(field.xs == same.xs && field.ys == same.ys && field.weights == same.weights)
    for gone in ["bones", "parts"] {
        let asset = try RigPreviewAsset(playbackData: package { $0[gone] = nil }, atlasData: atlas)
        #expect(try asset.prepareSceneBindings().chestWeightField == nil, "\(gone)")
    }
}

/// Kept and read again, a manifest is the one it was to the byte, a whole package or not, with its outfit; a playback
/// alone is kept as one.
@Test func aPackageKeptIsReadAgainAsItCame() throws {
    let root = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString, directoryHint: .isDirectory)
    try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
    defer { try? FileManager.default.removeItem(at: root) }
    // Written with space around it and a field no player knows, so anything that wrote it anew would show.
    let part = Data("\n ".utf8) + (try package { $0["quality"] = nil; $0["notes"] = .string("她"); $0["outfitProfile"] = .object(["torsoTwistScale": .number(0.5)]) }) + Data(" \n".utf8)
    for (name, data, isManifest) in [("part", part, true), ("whole", try package(), true), ("playback", try RigPreviewAsset(playbackData: package(), atlasData: atlas).playbackData, false)] {
        let playback = root.appending(path: "\(name).json"), image = root.appending(path: "\(name).png")
        try data.write(to: playback); try atlas.write(to: image)
        let kept = try RigPreviewAsset.importFiles(playback: playback, atlas: image, root: root)
        #expect(FileManager.default.fileExists(atPath: kept.appending(path: "manifest.json").path) == isManifest, "\(name)")
        if isManifest { #expect(try Data(contentsOf: kept.appending(path: "manifest.json")) == data, "\(name)") }
        let came = try RigPreviewAsset(playbackData: data, atlasData: atlas), read = try RigPreviewAsset.load(directory: kept)
        #expect(read.unvalidatedManifestData == (isManifest ? data : nil), "\(name)")
        #expect(read.playbackData == came.playbackData && read.atlasData == atlas, "\(name)")
        #expect(read.outfit?.torsoTwistScale == came.outfit?.torsoTwistScale && (read.manifest == nil) == (came.manifest == nil), "\(name)")
        #expect(name != "part" || read.outfit?.torsoTwistScale == 0.5)
    }
}

/// What of a manifest has to be sound still has to be: its JSON, its playback to all a whole package's is held to, its
/// size and its atlas, whether the rest of it is a whole package or not.
@Test func aManifestWithoutASoundPlaybackIsRefused() throws {
    func refused(_ data: Data, _ atlasData: Data = atlas) -> Bool { (try? RigPreviewAsset(playbackData: data, atlasData: atlasData)) == nil }
    func played(_ change: @escaping (inout [String: JSONValue]) throws -> Void) -> (inout [String: JSONValue]) throws -> Void {
        { fields in
            guard case .object(var document)? = fields["anime25dPlayback"] else { throw FigureError.invalid("playback") }
            try change(&document); fields["anime25dPlayback"] = .object(document)
        }
    }
    for (name, quality) in [("whole", JSONValue.string("layered-2d") as JSONValue?), ("part", nil)] {
        func manifest(_ change: (inout [String: JSONValue]) throws -> Void) throws -> Data { try package { $0["quality"] = quality; try change(&$0) } }
        #expect(try !refused(manifest { _ in }), "\(name)")
        #expect(try refused(manifest { $0["anime25dPlayback"] = nil }), "\(name)")
        #expect(try refused(manifest { $0["anime25dPlayback"] = .null }), "\(name)")
        #expect(try refused(manifest(played { $0["version"] = .number(6) })), "\(name)")
        #expect(try refused(manifest(played { $0["layers"] = .array([]) })), "\(name)")
        // (A preview needs no layer's depth; a playback does.)
        let shallow = played { document in
            document["layers"] = .array(document["layers"]!.array.map { layer in guard case .object(var l) = layer else { return layer }; l["depth"] = nil; return .object(l) })
        }
        #expect(try refused(manifest(shallow)), "\(name)")
        #expect(try refused(manifest { _ in }.dropLast()), "\(name)")
        #expect(try refused(manifest { _ in }, Data("no picture".utf8)), "\(name)")
        #expect(try refused(manifest { _ in } + Data(repeating: 0x20, count: RigManifestDocument.maximumBytes)), "\(name)")
    }
}
