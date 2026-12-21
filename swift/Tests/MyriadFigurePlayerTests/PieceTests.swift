import Foundation
import Testing
@testable import MyriadFigurePlayer

// A figure split into pieces as the player plays it (docs/format.md §5.14.5; piecePlay.ts, wornSurface.ts).

private func piece(_ name: String, _ role: String, side: String? = nil, group: String = "head", _ rect: [Double], _ extra: [String: JSONValue] = [:]) -> JSONValue {
    var fields: [String: JSONValue] = ["name": .string(name), "role": .string(role), "group": .string(group), "side": side.map(JSONValue.string) ?? .null,
                                       "fade": .null, "phys": .null, "x": .number(rect[0]), "y": .number(rect[1]), "w": .number(rect[2]), "h": .number(rect[3]),
                                       "z": .number(0), "depth": .number(1), "atlas": .object(["x": .number(0), "y": .number(0), "w": .number(0.5), "h": .number(0.5)]), "strands": .array([])]
    for (k, v) in extra { fields[k] = v }
    return .object(fields)
}

/// The playback of `layers` written in `version`, with the table `pieces`.
private func written(_ layers: [JSONValue], pieces: [JSONValue]?, version: Int = 9) throws -> RigPlaybackDocument {
    try RigPlaybackDocument(data: writtenData(layers, pieces: pieces, version: version))
}
private func writtenData(_ layers: [JSONValue], pieces: [JSONValue]?, version: Int = 9) throws -> Data {
    var document = try #require(JSONSerialization.jsonObject(with: playback(layers)) as? [String: Any])
    document["engine"] = nil
    document["kind"] = "myriad-figure"
    document["version"] = version
    document["credits"] = [["name": "Anime2.5DRig"]]
    if let pieces { document["pieces"] = ["version": 1, "pieces": try JSONSerialization.jsonObject(with: JSONEncoder().encode(JSONValue.array(pieces)))] }
    return try JSONSerialization.data(withJSONObject: document)
}

private func entry(_ id: String, _ fields: [String: JSONValue] = [:]) -> JSONValue {
    var all = fields; all["id"] = .string(id); all["label"] = .string(id); all["kind"] = .string("garment"); all["source"] = .string("ai-vision")
    return .object(all)
}

private let splitLayers = [
    piece("face", "face", [0, 0, 300, 400]),
    piece("neck", "neck", group: "body", [120, 180, 60, 80]),
    piece("topwear", "topwear", group: "body", [0, 220, 300, 180], ["piece": .string("topwear:shirt")]),
    piece("topwear:cardigan", "topwear", group: "body", [0, 220, 300, 180], ["piece": .string("topwear:cardigan")]),
    piece("choker", "neckwear", group: "body", [130, 230, 40, 20], ["piece": .string("neckwear:choker")]),
    piece("brooch", "neckwear", group: "body", [130, 260, 20, 20], ["piece": .string("neckwear:brooch"), "mount": .string("topwear:shirt")]),
    piece("ring-l", "earwear", side: "L", [80, 150, 20, 40], ["piece": .string("earwear:ring@l")]),
    piece("ring-r", "earwear", side: "R", [200, 150, 20, 40], ["piece": .string("earwear:ring@r")]),
    piece("clip", "headwear", [100, 40, 30, 20]),
]
private let splitTable = [
    entry("topwear:shirt", ["follow": .string("own")]),
    entry("topwear:cardigan", ["follow": .string("own")]),
    entry("neckwear:choker", ["host": .string("neck"), "follow": .string("host")]),
    entry("neckwear:brooch", ["host": .string("neck"), "follow": .string("host")]),
    entry("earwear:ring@l", ["side": .string("L"), "host": .string("ears@l"), "follow": .string("own")]),
    entry("earwear:ring@r", ["side": .string("R"), "follow": .string("host")]),
    entry("headwear", ["host": .string("front-hair"), "follow": .string("host")]),
]

@Test func piecesPlayTheirHostsAndOwnKeysAsSection5_14_5Says() throws {
    let document = try written(splitLayers, pieces: splitTable)
    func named(_ name: String) throws -> RigPlaybackDocument.Layer { try #require(document.layers.first { $0.name == name }) }
    // A rigid piece that follows its host is worn on it; its own `mount` comes first.
    #expect(try named("choker").layerMount?.name == "neck")
    #expect(try named("brooch").layerMount?.name == "topwear:shirt")
    // A layer of no piece of its own is of its role's class, which the table may list.
    #expect(try named("clip").layerMount?.name == "front-hair")
    // One that follows its own key is marked to take it; one with no host follows its family.
    #expect(try named("ring-l").ownKey == "earwear:ring@l")
    #expect(try named("ring-r").layerMount == nil && named("ring-r").ownKey == nil)
    // The worn top takes no key or host of a piece's own, and is one surface of two layers.
    #expect(document.layers.filter { $0.role == "topwear" }.allSatisfy { $0.ownKey == nil && $0.layerMount == nil })
    let surface = try #require(RigPieces.wornSurface(document.layers))
    #expect(surface.map { document.layers[$0].name } == ["topwear", "topwear:cardigan"])
    #expect(try RigPieces.isSplit(named("topwear")) && !RigPieces.isSplit(named("clip")))
    // Tops of a figure not split (no piece named), or not on one rectangle, are no surface.
    var loose = splitLayers
    if case .object(var fields) = loose[3] { fields["y"] = .number(221); loose[3] = .object(fields) }
    #expect(RigPieces.wornSurface(try written(loose, pieces: splitTable).layers) == nil)
    #expect(RigPieces.wornSurface(try written(splitLayers, pieces: splitTable, version: 8).layers) == nil)

    // The left ring turns by its own key where one was measured, else by its family's.
    func key(_ v: Double) throws -> RigTurnKeyforms.Key {
        let lattice: JSONValue = .object(["box": .array([0, 0, 300, 400].map(JSONValue.number)), "grid": .number(2), "back": .array(Array(repeating: .number(v), count: 8))])
        return try #require(RigTurnKeyforms.decode(.object(["earwear": .object(["plus": lattice, "minus": lattice])]))["earwear"])
    }
    var keys: RigTurnKeyforms.Keyforms = ["earwear": try key(1)]
    #expect(RigTurnKeyforms.key(keys, .init(try named("ring-l"))) == (try key(1)))
    keys["earwear:ring@l"] = try key(2)
    #expect(RigTurnKeyforms.key(keys, .init(try named("ring-l"))) == (try key(2)))
    #expect(RigTurnKeyforms.key(keys, .init(try named("ring-r"))) == (try key(1)))

    // Without a table, and in version 8, nothing is played as a piece.
    for bare in [try written(splitLayers, pieces: []), try written(splitLayers, pieces: splitTable, version: 8)] {
        #expect(bare.layers.allSatisfy { $0.ownKey == nil })
        #expect(bare.layers.first { $0.name == "choker" }?.layerMount == nil)
    }
    #expect(try written(splitLayers, pieces: splitTable, version: 8).layers.allSatisfy { $0.piece == nil })
    // A table with a piece's `follow` not a string does not read.
    #expect(try written(splitLayers, pieces: splitTable + [entry("objects:bad", ["follow": .number(1)])]).layers.allSatisfy { $0.ownKey == nil })

    // A half of a pair keeps its piece and own key.
    let half = try named("ring-l").earwearPart(side: "L", start: 0, end: 0.5, fallbackZ: nil)
    #expect(half.ownKey == "earwear:ring@l" && half.piece == "earwear:ring@l")
    // A shoe takes its piece's own body key where one was measured, else its own side's.
    let rest: [SIMD2<Float>] = [.init(10, 10)]
    let body: RigTurnKeyforms.Keyforms = ["footwear:L": try key(1), "footwear:boot@l": try key(2)]
    func shoe(_ own: String?) -> RigTurnKeyforms.Part { .init(group: "body", role: "footwear", side: "L", name: "shoe", ownKey: own) }
    #expect(RigBodyTurnKeyforms.bind(body, part: shoe(nil), rest: rest) == RigTurnKeyforms.bind(try key(1), rest: rest))
    #expect(RigBodyTurnKeyforms.bind(body, part: shoe("footwear:boot@l"), rest: rest) == RigTurnKeyforms.bind(try key(2), rest: rest))
    #expect(RigBodyTurnKeyforms.bind(body, part: shoe("footwear:none@l"), rest: rest) == RigTurnKeyforms.bind(try key(1), rest: rest))
}

@Test func aSplitTopsFirstPieceHoldsWhatIsWornOnAnyOfThemAndThePiecesRideNothing() throws {
    let layers = [
        piece("face", "face", [90, 60, 120, 140]),
        piece("neck", "neck", group: "body", [120, 180, 60, 80]),
        piece("topwear", "topwear", group: "body", [0, 220, 300, 180], ["piece": .string("topwear:shirt")]),
        piece("topwear:cardigan", "topwear", group: "body", [0, 220, 300, 180], ["piece": .string("topwear:cardigan")]),
        // A head's piece, so that only its mount takes it to her top.
        piece("brooch", "headwear", [60, 300, 20, 20], ["mount": .string("topwear:cardigan")]),
        piece("badge", "objects", group: "body", [200, 330, 20, 20]),
    ]
    let asset = try RigPreviewAsset(playbackData: writtenData(layers, pieces: [entry("topwear:shirt"), entry("topwear:cardigan")]), atlasData: png(width: 64, height: 64))
    let entries = try asset.prepareSceneBindings().surfaces.attachments.entries
    func host(_ name: String) -> Int? { entries.first { $0.source.name == name }?.attachment?.hostID }
    // The brooch is worn on the cardigan, which the first piece, the shirt, stands for; the badge is held by it, by its role.
    #expect(host("brooch") == 2)
    #expect(host("badge") == 2)
    // The pieces themselves ride nothing, and nothing rides the second.
    #expect(entries.filter { [2, 3].contains($0.source.id) }.allSatisfy { $0.attachment == nil && $0.bridge == nil })
    #expect(!entries.contains { $0.attachment?.hostID == 3 })
}

@Test func aSurfaceIsItsLayersDrawnOverOneAnotherAndAPatchGoesToTheTopmostThere() throws {
    // Two 2 × 2 layers: red on the top row of the first, the second half covering its first and third pixels.
    let under = RigContactRaster(width: 2, height: 2, pixels: [200, 0, 0, 255, 200, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0])
    let over = RigContactRaster(width: 2, height: 2, pixels: [0, 0, 101, 128, 0, 0, 0, 0, 0, 0, 101, 128, 0, 0, 0, 0])
    let read = { (id: Int) in id == 0 ? under : over }
    let drawn = try #require(RigPieces.surfacePixels([0, 1], read: read))
    // Over opaque red: 200 · 0.498 = 99.6 → 100, blue 101 · 0.502 = 50.7 → 51; over nothing, its own.
    #expect(drawn.pixels == [100, 0, 51, 255, 200, 0, 0, 255, 0, 0, 101, 128, 0, 0, 0, 0])
    // One layer's surface is its own drawing; a second read at another size is sampled at its nearest pixel.
    #expect(RigPieces.surfacePixels([0], read: read)?.pixels == under.pixels)
    let small = RigContactRaster(width: 1, height: 1, pixels: [0, 0, 101, 128])
    #expect(RigPieces.surfacePixels([0, 1], read: { $0 == 0 ? under : small })?.pixels[8..<12] == [0, 0, 101, 128])

    // A repainted pixel goes to the topmost layer drawn there, else the first.
    var after = drawn.pixels
    after[0] = 7; after[4 * 3] = 9
    let shares = RigPieces.sharePatch([0, 1], before: drawn, after: .init(width: 2, height: 2, pixels: after), read: read)
    #expect(shares.map(\.id) == [1, 0])
    #expect(shares[0].image.pixels == [7, 0, 51, 255, 0, 0, 0, 0, 0, 0, 101, 128, 0, 0, 0, 0])
    #expect(shares[1].image.pixels == under.pixels.enumerated().map { $0.offset == 12 ? 9 : $0.element })
}

@Test func aLayerReadAtAnotherSizeTakesItsShareAtItsNearestPixel() throws {
    // The first 4 × 2; the second 2 × 1 over the same rectangle, drawn on its left half.
    let first = RigContactRaster(width: 4, height: 2, pixels: Array([[UInt8]](repeating: [9, 9, 9, 255], count: 8).joined()))
    let upper = RigContactRaster(width: 2, height: 1, pixels: [0, 0, 200, 255, 0, 0, 0, 0])
    let read = { (id: Int) in id == 0 ? first : upper }
    let before = try #require(RigPieces.surfacePixels([0, 1], read: read))
    #expect(before.pixels[4..<8] == [0, 0, 200, 255] && before.pixels[8..<12] == [9, 9, 9, 255])
    var after = before.pixels
    after.replaceSubrange(4..<8, with: [1, 1, 1, 255]); after.replaceSubrange(28..<32, with: [2, 2, 2, 255])
    let shares = RigPieces.sharePatch([0, 1], before: before, after: .init(width: 4, height: 2, pixels: after), read: read)
    #expect(shares.map(\.id) == [1, 0])
    #expect(shares[0].image.width == 2 && shares[0].image.pixels[0..<4] == [1, 1, 1, 255])
    #expect(shares[1].image.pixels[28..<32] == [2, 2, 2, 255])
}

@Test func aPieceFoundOutsideWhereItsPartMayBeStaysOnALayerDrawnCoarserOneWay() throws {
    // A wide gold block hanging from a band of her hair; the part is a thin strip of it (`partSplit.test.ts`).
    var pixels = [UInt8]()
    for y in 0..<120 { for x in 0..<120 {
        pixels += (30..<90).contains(x) && (30..<100).contains(y) ? [210, 160, 40, 255] : [240, 170, 190, y >= 34 ? 0 : 255]
    } }
    let art = RigContactRaster(width: 120, height: 120, pixels: pixels)
    func cutAt(_ scale: Double, _ half: Double) throws -> Int {
        let json = #"{"name":"hair","role":"back-hair","group":"head","phys":"hair","x":0,"y":0,"w":\#(120 * scale),"h":120,"z":0,"depth":1,"atlas":{"x":0,"y":0,"w":1,"h":1},"strands":[]}"#
        let hair = try JSONDecoder().decode(RigPlaybackDocument.Layer.self, from: Data(json.utf8))
        let part = RigPlaybackDocument.Part(name: "block", layer: "hair", separate: false, box: [(60 - half) * scale, 30, (60 + half) * scale, 100], anchor: [60 * scale, 30], bone: "head", motion: .dangle, material: "metal", stiffness: 0.2, weight: 0.5)
        return RigPartSplit.split(layers: [(id: 0, layer: hair)], profile: .init(version: 1, source: "ai-vision", parts: [part]), canvas: .init(width: 8192, height: 8192), read: { _ in art }).count
    }
    #expect(try cutAt(1, 30) == 1, "one to one, it is cut")
    #expect(try cutAt(20, 30) == 1, "stretched, it is cut where its box is")
    #expect(try cutAt(20, 9) == 0, "found past its window, it is not the part")
}

@Test func aLayerThatIsAPieceAlreadyIsNotCutAgain() throws {
    let base = try written(splitLayers, pieces: splitTable)
    let part = RigPlaybackDocument.Part(name: "gem", layer: "choker", separate: false, box: [140, 235, 150, 245], anchor: [145, 235], bone: "neck", motion: .dangle, material: "metal", stiffness: 0.5, weight: 0.5)
    let opaque = RigContactRaster(width: 4, height: 4, pixels: [UInt8](repeating: 255, count: 64))
    let choker = try #require(base.layers.firstIndex { $0.name == "choker" })
    let layers = [(id: choker, layer: base.layers[choker])]
    // Named or found by its pixels, a layer whose piece names more than a class is not cut.
    #expect(RigPartSplit.host(part, layers: layers, read: { _ in opaque }) == nil)
    let found = RigPlaybackDocument.Part(name: "gem", layer: nil, separate: false, box: part.box, anchor: part.anchor, bone: "neck", motion: .dangle, material: "metal", stiffness: 0.5, weight: 0.5)
    #expect(RigPartSplit.host(found, layers: layers, read: { _ in opaque }) == nil)
    // Of a class only, it is.
    let plain = try written(splitLayers.map { l in
        guard case .object(var f) = l, f["name"] == .string("choker") else { return l }
        f["piece"] = .string("neckwear"); return .object(f)
    }, pieces: splitTable)
    #expect(RigPartSplit.host(found, layers: [(id: choker, layer: plain.layers[choker])], read: { _ in opaque })?.id == choker)
}

/// Her neck is drawn over her top only under her face (RigNeckSurface.bodies; neckSurface.ts `neckBodies`): a top, or a
/// piece of a split one, that an `order` step put over her hair is over her neck too.
@Test func herNeckIsNotLiftedOverATopDrawnOverHerFace() throws {
    let skin: [UInt8] = [235, 196, 178, 255], cloth: [UInt8] = [60, 80, 200, 255], gold: [UInt8] = [210, 170, 60, 255], none: [UInt8] = [0, 0, 0, 0]
    func art(_ rect: [Double], _ paint: (Double, Double) -> [UInt8]) -> RigContactRaster {
        let w = Int(rect[2]), h = Int(rect[3])
        var pixels = [UInt8]()
        for y in 0..<h { for x in 0..<w { pixels += paint(rect[0] + Double(x) + 0.5, rect[1] + Double(y) + 0.5) } }
        return .init(width: w, height: h, pixels: pixels)
    }
    let neck: [Double] = [40, 30, 20, 70], top: [Double] = [20, 70, 60, 130], choker: [Double] = [42, 72, 16, 12]
    func cut(_ name: String) -> JSONValue { piece(name, "topwear", group: "body", top, ["piece": .string(name)]) }
    // Her top open at the throat, its neckline drawn as her skin; a collar and a bow that cover none of her neck; a
    // cardigan drawn over the foot of her neck in its own colour; a choker at the foot of her neck.
    let parts: [String: (layer: JSONValue, art: RigContactRaster)] = [
        "neck": (piece("neck", "neck", group: "body", neck), art(neck) { _, _ in skin }),
        "face": (piece("face", "face", [30, 0, 40, 40]), art([30, 0, 40, 40]) { _, _ in skin }),
        "topwear": (piece("topwear", "topwear", group: "body", top), art(top) { x, y in (40..<60).contains(x) && y < 100 ? skin : cloth }),
        "topwear:collar": (cut("topwear:collar"), art(top) { _, _ in none }),
        "topwear:bow": (cut("topwear:bow"), art(top) { _, _ in none }),
        "topwear:cardigan": (cut("topwear:cardigan"), art(top) { _, y in y < 100 ? cloth : none }),
        "neckwear": (piece("neckwear", "neckwear", group: "body", choker), art(choker) { _, _ in gold }),
    ]
    func order(_ names: [String]) throws -> (bodies: [String], drawn: [String]?) {
        let document = try written(names.map { parts[$0]!.layer }, pieces: nil)
        let layers = document.layers.enumerated().map { RigAccessoryArtwork.Layer(id: $0.offset, source: $0.element) }
        let images = Dictionary(uniqueKeysWithValues: names.enumerated().map { ($0.offset, parts[$0.element]!.art) })
        let layout = try RigNeckSurfaceLayout(original: layers, render: layers, images: images, faceBottom: 40, neckBottom: 80)
        return (RigNeckSurface.bodies(layers, neckID: names.firstIndex(of: "neck")!).map(\.source.name), layout.surface == nil ? nil : layout.drawOrder.map { names[$0] })
    }
    // Her one top: under her face the neck is drawn over it; over her face it is over her neck too.
    var got = try order(["neck", "topwear", "face"])
    #expect(got.bodies == ["topwear"] && got.drawn == ["topwear", "neck", "face"])
    got = try order(["neck", "face", "topwear"])
    #expect(got.bodies == [] && got.drawn == nil)
    // A neck her package draws over her face is lifted over her top as ever: her face is not between them.
    got = try order(["face", "neck", "topwear"])
    #expect(got.bodies == ["topwear"] && got.drawn == ["face", "topwear", "neck"])
    // A piece that covers none of her neck, moved over her face: the neck is drawn over the pieces left under her face,
    // and does not follow the moved one there.
    got = try order(["neck", "topwear", "topwear:collar", "topwear:bow", "face"])
    #expect(got.bodies == ["topwear:bow"] && got.drawn == ["topwear", "topwear:collar", "topwear:bow", "neck", "face"])
    got = try order(["neck", "topwear", "topwear:collar", "face", "topwear:bow"])
    #expect(got.bodies == ["topwear:collar"] && got.drawn == ["topwear", "topwear:collar", "neck", "face", "topwear:bow"])
    // What hangs at her neck is lifted over it as before the piece was moved.
    got = try order(["neck", "topwear", "neckwear", "topwear:collar", "topwear:bow", "face"])
    #expect(got.bodies == ["topwear:bow"] && got.drawn == ["topwear", "topwear:collar", "topwear:bow", "neck", "neckwear", "face"])
    got = try order(["neck", "topwear", "neckwear", "topwear:collar", "face", "topwear:bow"])
    #expect(got.bodies == ["topwear:collar"] && got.drawn == ["topwear", "topwear:collar", "neck", "neckwear", "face", "topwear:bow"])
    // A piece drawn over the foot of her neck keeps the neck where it was, under her face or moved over it: the surface
    // is read with it either way, so the step changes nothing but where that piece is drawn.
    got = try order(["neck", "topwear", "topwear:collar", "topwear:cardigan", "face"])
    #expect(got.bodies == ["topwear:cardigan"] && got.drawn == nil)
    got = try order(["neck", "topwear", "topwear:collar", "face", "topwear:cardigan"])
    #expect(got.bodies == ["topwear:collar"] && got.drawn == nil)
    // Every piece over her face: nothing under it for the neck to be drawn over.
    got = try order(["neck", "face", "topwear", "topwear:collar"])
    #expect(got.bodies == [] && got.drawn == nil)
}
