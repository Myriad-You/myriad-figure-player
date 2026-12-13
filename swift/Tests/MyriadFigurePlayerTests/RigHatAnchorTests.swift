import FigureJSONValue
import Foundation
import Testing
@testable import MyriadFigurePlayer

// A hat drawn in more than one layer rides one anchor (shareHatAnchor, layerGpuAssembly.ts:694): each piece anchored at
// its own point on the hair under it would go as the hair bends there, and the pieces would part along their seam.

/// The test playback (PlayerTests.swift) with back hair and a fringe, and on the back hair a hat's crown and the band
/// that touches it; a pin worn on the back hair (its mount) touching the crown; a bow off on its own; and a clip on the
/// fringe (more on it than on the back hair), touching the crown too.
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
        layer("crown", "headwear", [40, 10, 100, 50]),
        layer("band", "headwear", [130, 40, 40, 30]),
        layer("pin", "headwear", [30, 50, 20, 20], mount: "back-hair"),
        layer("bow", "headwear", [60, 90, 20, 20]),
        layer("clip", "headwear", [138, 15, 70, 20]),
    ])
    let asset = try RigPreviewAsset(playbackData: data, atlasData: png(width: 64, height: 64))
    return try RigSceneMotion(bindings: try asset.prepareSceneBindings())
}

@Test @MainActor func aHatDrawnInSeveralLayersRidesTheAnchorOfItsLargestPiece() throws {
    let scene = try hatted(), entries = scene.bindings.surfaces.attachments.entries, geometry = scene.bindings.geometry.layers
    func at(_ name: String) throws -> Int { try #require(geometry.firstIndex { $0.entry.source.name == name }) }
    func id(_ name: String) throws -> Int { geometry[try at(name)].id }
    func anchor(_ name: String) throws -> RigLayerAttachment { try #require(entries[try at(name)].attachment) }
    func inside(_ a: RigLayerAttachment, _ rect: [Double]) -> Bool { a.x > rect[0] && a.x < rect[0] + rect[2] && a.y > rect[1] && a.y < rect[1] + rect[3] }
    let crown = try anchor("crown"), band = try anchor("band"), pin = try anchor("pin"), bow = try anchor("bow"), clip = try anchor("clip")
    let backHair = try id("back-hair"), fringe = try id("front-hair"), riders: Set = [try id("crown"), try id("band")]
    #expect(crown.hostID == backHair && clip.hostID == fringe)
    // The crown, the largest piece, keeps its own anchor; the band touching it rides that one.
    #expect(inside(crown, [40, 10, 100, 50]))
    #expect(band.hostID == crown.hostID && band.x == crown.x && band.y == crown.y && band.hostName == crown.hostName)
    #expect(band.meshSamples?.count == 2 && band.meshSamples?.first?.indices == crown.meshSamples?.first?.indices && band.meshSamples?.first?.weights == crown.meshSamples?.first?.weights)
    // What follows what it is worn on keeps its own, as does a piece off on its own and one on other hair.
    #expect(pin.hostID == crown.hostID && inside(pin, [30, 50, 20, 20]))
    #expect(bow.hostID == crown.hostID && inside(bow, [60, 90, 20, 20]))
    #expect(inside(clip, [138, 15, 70, 20]))
    // What rides the back hair is the crown and the band, at the one anchor.
    #expect(Set(scene.bindings.surfaces.attachments.dependents[backHair] ?? []).isSuperset(of: riders))
}
