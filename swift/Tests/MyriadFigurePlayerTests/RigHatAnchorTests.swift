import FigureJSONValue
import Foundation
import Testing
@testable import MyriadFigurePlayer

// A hat drawn in more than one layer rides one anchor (shareHatAnchor, layerGpuAssembly.ts:694): each piece anchored at
// its own point on the hair under it would go as the hair bends there, and the pieces would part along their seam.

/// The test playback (PlayerTests.swift) with back hair and a fringe, head ornaments and the back hair keyed to turn, and
/// on the back hair a hat's crown, the band that touches it and a feather, drawn first, that touches only the band; a
/// pin worn on the back hair (its mount) touching the crown; a bow off on its own; a clip on the fringe (more on it than
/// on the back hair), touching the crown too; and a veil drawn in two halves the same size, touching each other only.
private func hatKeys() throws -> JSONValue {
    let key = try JSONValue.parse(#"{"box": [0, 0, 300, 200], "grid": 2, "back": [0, 0, -8, 0, 0, 0, -8, 0]}"#)
    return .object(["headwear": .object(["plus": key, "minus": key]), "back-hair": .object(["plus": key, "minus": key])])
}

private func hatted() throws -> RigSceneMotion {
    func layer(_ name: String, _ role: String, _ rect: [Double], mount: String? = nil) -> JSONValue {
        var fields: [String: JSONValue] = ["name": .string(name), "role": .string(role), "group": .string("head"), "side": .null, "fade": .null, "phys": .null,
                 "x": .number(rect[0]), "y": .number(rect[1]), "w": .number(rect[2]), "h": .number(rect[3]), "z": .number(0), "depth": .number(1.2),
                 "atlas": .object(["x": .number(0), "y": .number(0), "w": .number(0.5), "h": .number(0.5)]), "strands": .array([])]
        if let mount { fields["mount"] = .string(mount) }
        return .object(fields)
    }
    let data = try playback(sampleLayers + [
        layer("back-hair", "back-hair", [20, 0, 150, 120]),
        layer("front-hair", "front-hair", [150, 0, 130, 120]),
        layer("feather", "headwear", [130, 65, 15, 15]),
        layer("crown", "headwear", [40, 10, 100, 50]),
        layer("band", "headwear", [130, 40, 40, 30]),
        layer("pin", "headwear", [30, 50, 20, 20], mount: "back-hair"),
        layer("bow", "headwear", [100, 80, 10, 10]),
        layer("clip", "headwear", [138, 15, 70, 20]),
        layer("veil-a", "headwear", [40, 100, 20, 10]),
        layer("veil-b", "headwear", [55, 100, 20, 10]),
    ])
    guard case .object(var document) = try JSONDecoder().decode(JSONValue.self, from: data) else { throw FigureError.invalid("playback") }
    // Keys over the whole head that move its right more than its left (either way: only where they are read matters
    // here): head ornaments take theirs, and the back hair's reads differently at each anchor.
    document["turnKeyforms"] = try hatKeys()
    let asset = try RigPreviewAsset(playbackData: try JSONEncoder().encode(JSONValue.object(document)), atlasData: png(width: 64, height: 64))
    return try RigSceneMotion(bindings: try asset.prepareSceneBindings())
}

@Test func aHatDrawnInSeveralLayersRidesTheAnchorOfItsLargestPiece() throws {
    let scene = try hatted(), entries = scene.bindings.surfaces.attachments.entries, geometry = scene.bindings.geometry.layers
    func at(_ name: String) throws -> Int { try #require(geometry.firstIndex { $0.entry.source.name == name }) }
    func id(_ name: String) throws -> Int { geometry[try at(name)].id }
    func anchor(_ name: String) throws -> RigLayerAttachment { try #require(entries[try at(name)].attachment) }
    func turn(_ name: String) throws -> RigTurnKeyforms.AttachmentTurn { try #require(entries[try at(name)].turn) }
    func inside(_ a: RigLayerAttachment, _ rect: [Double]) -> Bool { a.x > rect[0] && a.x < rect[0] + rect[2] && a.y > rect[1] && a.y < rect[1] + rect[3] }
    func same(_ a: RigLayerAttachment, _ b: RigLayerAttachment) -> Bool {
        a.hostID == b.hostID && a.hostName == b.hostName && a.x == b.x && a.y == b.y && a.meshSamples != nil
            && a.meshSamples?.map(\.indices) == b.meshSamples?.map(\.indices) && a.meshSamples?.map(\.weights) == b.meshSamples?.map(\.weights)
    }
    let crown = try anchor("crown"), band = try anchor("band"), feather = try anchor("feather"), pin = try anchor("pin"), bow = try anchor("bow")
    let clip = try anchor("clip"), veilA = try anchor("veil-a"), veilB = try anchor("veil-b")
    let backHair = try id("back-hair"), fringe = try id("front-hair"), riders: Set = [try id("crown"), try id("band"), try id("feather")]
    #expect(crown.hostID == backHair && clip.hostID == fringe)
    // The crown, the largest piece, keeps its own anchor; the band touching it rides that one, and so does the feather
    // touching only the band.
    #expect(inside(crown, [40, 10, 100, 50]))
    #expect(same(band, crown) && same(feather, crown))
    // Each takes its own key again about the anchor it now rides, its host's key read there.
    let crownTurn = try turn("crown"), bandTurn = try turn("band"), featherTurn = try turn("feather")
    #expect(crownTurn.anchor == SIMD2(crown.x, crown.y) && crownTurn.host != nil)
    #expect(bandTurn.anchor == crownTurn.anchor && featherTurn.anchor == crownTurn.anchor)
    #expect(bandTurn.host == crownTurn.host && featherTurn.host == crownTurn.host)
    #expect(!crown.patchPoints.isEmpty && crownTurn.patch == crown.patchPoints && bandTurn.patch == crown.patchPoints && featherTurn.patch == crown.patchPoints)
    // (Read at the band's own anchor, the back hair's key is another: the key above tells the anchors apart.)
    let keys = try RigTurnKeyforms.decode(try hatKeys()), hair = try #require(geometry.first { $0.id == backHair }?.entry.source)
    let own = RigTurnKeyforms.bindAttachment(keys,part: .init(entries[try at("band")].source),rest: geometry[try at("band")].rest,host: .init(hair),anchor: .init(150,55))
    #expect(own?.host != nil && own?.host != crownTurn.host)
    // What follows what it is worn on keeps its own, as does a piece off on its own and one on other hair.
    #expect(pin.hostID == backHair && inside(pin, [30, 50, 20, 20]))
    #expect(bow.hostID == backHair && inside(bow, [100, 80, 10, 10]))
    #expect(inside(clip, [138, 15, 70, 20]))
    // Of two the same size, the first of their group leads (here the first drawn).
    #expect(veilA.hostID == backHair && inside(veilA, [40, 100, 20, 10]) && same(veilB, veilA))
    // What rides the back hair includes the crown, the band and the feather.
    #expect(Set(scene.bindings.surfaces.attachments.dependents[backHair] ?? []).isSuperset(of: riders))
}
