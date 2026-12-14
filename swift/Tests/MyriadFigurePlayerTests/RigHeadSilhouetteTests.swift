import FigureJSONValue
import Foundation
import Testing
@testable import MyriadFigurePlayer

// The head's outline, which a head without turn keys turns by, is read from the face as drawn: layerGpuBinding.ts
// measures it (headSilhouetteFromFace, :179) before it plains the skin under the hair and clears the temples (:244).

@Test func theHeadTurnsByTheOutlineOfTheFaceAsDrawnNotAsItIsPlainedUnderTheHair() throws {
    // The test playback (PlayerTests.swift) with a lock of the fringe over her temple, beside her left eye and above it:
    // the plan clears the face there, outline and all (clearTemples).
    let lock: JSONValue = .object(["name": .string("front-hair"), "role": .string("front-hair"), "group": .string("head"), "side": .null, "fade": .null,
                                   "phys": .null, "x": .number(0), "y": .number(0), "w": .number(95), "h": .number(125), "z": .number(1), "depth": .number(1.2),
                                   "atlas": .object(["x": .number(0), "y": .number(0), "w": .number(0.5), "h": .number(0.5)]), "strands": .array([])])
    let asset = try RigPreviewAsset(playbackData: try playback(sampleLayers + [lock]), atlasData: png(width: 64, height: 64))
    let geometry = try asset.prepareSceneBindings().geometry, artwork = geometry.artwork
    let face = try #require(artwork.document.layers.firstIndex { $0.role == "face" }), source = artwork.document.layers[face]
    let bounds = RigLayerBounds(x: source.x, y: source.y, w: source.w, h: source.h, side: source.side)
    let drawn = try artwork.atlas.crop(source.atlas), plained = try #require(artwork.images[face])
    // (The plan did clear some of it.)
    #expect(drawn.pixels != plained.pixels)
    let asDrawn = try #require(RigHeadTurn.Silhouette(layer: bounds, image: drawn))
    let asPlained = try #require(RigHeadTurn.Silhouette(layer: bounds, image: plained))
    #expect(asDrawn != asPlained)
    // The head turns by the outline as drawn, and so does every part that turns with it.
    #expect(geometry.headSilhouette == asDrawn)
    #expect(try asset.prepareSceneBindings().makeHeadTurn().silhouette == asDrawn)
}
