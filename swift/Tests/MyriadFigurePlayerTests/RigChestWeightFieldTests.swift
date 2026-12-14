import Foundation
import Testing
@testable import MyriadFigurePlayer

/// A package as the pipeline writes it: her playback (`playback`'s, her chest from `source`) inside a manifest whose
/// topwear part is skinned on a 3×3 grid, its weights to the chest bone rising across her from 0 on her right to 1 on her
/// left and falling a little down her (`weights`, row by row, each vertex's remainder on the root bone); `vertices` of
/// them, in that order.
private func packaged(source: String = "geometry-fallback", enabled: Bool = true, vertices count: Int = 9, repeating: Bool = false,
                      chestBone: String = "a25d-chest", topwear: String = "a25d-topwear") throws -> Data {
    let xs = [0.1, 0.5, 0.9], ys = [0.6, 0.9, 1.2]
    let weights: [Double] = [0, 0.5, 1, 0, 0.4, 0.8, 0, 0.25, 0.5]
    func point(_ x: Double, _ y: Double) -> JSONValue { .object(["x": .number(x), "y": .number(y)]) }
    let vertices: [JSONValue] = (0..<count).map { i in
        // (`repeating`: her last point drawn again where the one before it is, so one grid point has none; past nine,
        // her last point again.)
        let i = repeating && i == 8 ? 7 : min(i, 8)
        return .object(["position": point(xs[i % 3], ys[i / 3]), "uv": point(xs[i % 3], ys[i / 3] / 1.2),
                        "joints": .array([1, 0, 0, 0].map { .number($0) }), "weights": .array([weights[i], 1 - weights[i], 0, 0].map(JSONValue.number))])
    }
    let indices: [Double] = [0, 1, 3, 1, 4, 3, 1, 2, 4, 2, 5, 4, 3, 4, 6, 4, 7, 6].filter { $0 < Double(count) }
    func layer(_ name: String, _ role: String, _ rect: [Double]) -> JSONValue {
        .object(["name": .string(name), "role": .string(role), "group": .string("body"), "side": .null, "fade": .null, "phys": .null,
                 "x": .number(rect[0]), "y": .number(rect[1]), "w": .number(rect[2]), "h": .number(rect[3]), "z": .number(0), "depth": .number(1),
                 "atlas": .object(["x": .number(0), "y": .number(0), "w": .number(0.5), "h": .number(0.5)]), "strands": .array([])])
    }
    guard case .object(var document) = try JSONDecoder().decode(JSONValue.self, from: try playback(sampleLayers + [layer("topwear", "topwear", [20, 180, 260, 220])])),
          case .object(var chest) = document["chestProfile"] else { throw FigureError.invalid("playback") }
    chest["source"] = .string(source); chest["enabled"] = .bool(enabled); document["chestProfile"] = .object(chest)
    let manifest: JSONValue = .object([
        "schemaVersion": try RigContract.read()["schemaVersion"], "quality": .string("layered-2d"),
        "canvas": .object(["width": .number(300), "height": .number(400)]),
        "textures": .array([.object(["id": .string("atlas"), "url": .string("/atlas.png"), "width": .number(64), "height": .number(64)])]),
        "bones": .array([.object(["id": .string("a25d-root"), "parent": .null, "pivot": point(150, 400)]),
                         .object(["id": .string(chestBone), "parent": .string("a25d-root"), "pivot": point(150, 320)])]),
        "parts": .array([.object(["id": .string(topwear), "textureId": .string("atlas"), "zIndex": .number(0), "opacity": .number(1),
                                  "vertices": .array(vertices), "indices": .array(indices.map(JSONValue.number))])]),
        "anime25dPlayback": .object(document)])
    return try JSONEncoder().encode(manifest)
}

private func topwearChestWeights(_ bindings: RigSceneBindings) throws -> [Float]? {
    let index = try #require(bindings.geometry.layers.firstIndex { $0.entry.source.name == "topwear" })
    return bindings.layers[index].local.secondary.input.chestWeights
}

/// playerPackage.ts:74: a chest that takes its weights from her geometry is weighted by the package's own skin
/// (buildChestWeightField over the manifest's `bones` and `parts`) without the host handing the field in.
@Test(arguments: ["geometry-fallback", "gender-policy"]) func herTopwearIsWeightedToHerChestByThePackagesOwnSkin(source: String) throws {
    let asset = try RigPreviewAsset(playbackData: try packaged(source: source), atlasData: png(width: 64, height: 64))
    #expect(asset.manifest != nil)
    let bindings = try asset.prepareSceneBindings()
    let field = try #require(bindings.chestWeightField)
    #expect(field.xs == [Float(0.1), 0.5, 0.9] && field.ys == [Float(0.6), 0.9, 1.2])
    #expect(field.weights == [Float(0), 0.5, 1, 0, 0.4, 0.8, 0, 0.25, 0.5])
    // Each topwear point takes the field's weight where it rests (as a share of the canvas's width), not the whole chest's.
    let index = try #require(bindings.geometry.layers.firstIndex { $0.entry.source.name == "topwear" })
    let weights = try #require(try topwearChestWeights(bindings)), rest = bindings.geometry.layers[index].rest
    #expect(weights.count == rest.count)
    #expect(zip(weights, rest).allSatisfy { $0 == Float(field.sample(x: Double($1.x) / 300, y: Double($1.y) / 300)) })
    #expect(weights.contains { $0 < 0.5 } && weights.contains { $0 == 1 })
    // As the field handed in would weight her.
    #expect(try topwearChestWeights(asset.prepareSceneBindings(chestWeights: field)) == weights)
}

/// A chest the vision pass profiled, or one that is off, is not the package's skin's to weight
/// (chestProfileUsesGeometryWeights). Nor is a playback without its manifest, nor a skin without the chest bone or the
/// topwear part, nor one that is not one point to each place on a grid (buildChestWeightField's null: too few, too
/// many, or one place twice and another bare). The whole topwear is the chest's.
@Test func herTopwearIsAllChestWithoutAGridOfHerSkinsWeightsToGoBy() throws {
    for (name, data) in [("vision", try packaged(source: "ai-vision")), ("off", try packaged(enabled: false)),
                         ("no chest bone", try packaged(chestBone: "a25d-spine")), ("no topwear part", try packaged(topwear: "a25d-coat")),
                         ("no grid", try packaged(vertices: 8)), ("a point twice", try packaged(repeating: true)),
                         ("a point too many", try packaged(vertices: 10))] {
        let asset = try RigPreviewAsset(playbackData: data, atlasData: png(width: 64, height: 64))
        #expect(asset.manifest != nil, "\(name)")
        let bindings = try asset.prepareSceneBindings()
        #expect(bindings.chestWeightField == nil, "\(name)")
        #expect(try topwearChestWeights(bindings) == nil, "\(name)")
    }
    let manifest = try JSONDecoder().decode(JSONValue.self, from: try packaged())
    let bare = try RigPreviewAsset(playbackData: try JSONEncoder().encode(manifest["anime25dPlayback"]), atlasData: png(width: 64, height: 64))
    #expect(bare.manifest == nil)
    #expect(try bare.prepareSceneBindings().chestWeightField == nil)
}
