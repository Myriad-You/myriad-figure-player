import CoreGraphics
import FigureJSONValue
import Foundation
import ImageIO
import Testing
import UniformTypeIdentifiers
@testable import MyriadFigurePlayer

// Whether her hands hold each other and whether a hand is at her face are told from her sleeves as drawn
// (layerGpuBinding.ts:176, :179), read before anything hanging from them is cut out to a layer of its own.

private let pink: [UInt8] = [240, 170, 190, 255], gold: [UInt8] = [210, 160, 40, 255]

/// A sleeve drawn as partSplit.test.ts draws its choker, larger: 120×80, its top 32 rows pink cloth and a gold charm
/// (20×32 at 30, 28) hanging from it into the open below; `whole`: pink all over, nothing hanging.
private func sleeve(whole: Bool = false) -> [UInt8] {
    (0..<80).flatMap { y in (0..<120).flatMap { x -> [UInt8] in
        if whole || (x >= 30 && x < 50 && y >= 28 && y < 60) { return whole ? pink : gold }
        return y < 32 ? pink : [0, 0, 0, 0]
    } }
}

/// The test playback (PlayerTests.swift) with `sleeves` (name, side, where on the canvas, what is drawn) on a 512²
/// atlas at its bottom right, each at one atlas pixel to a canvas pixel, and the inventory's charm on the first sleeve.
private func dressed(_ sleeves: [(name: String, side: String, at: (Double, Double), pixels: [UInt8])]) throws -> RigSceneGeometry {
    var atlas = [UInt8](repeating: 0, count: 512 * 512 * 4)
    var layers = sampleLayers
    for (i, s) in sleeves.enumerated() {
        let ax = 256, ay = 256 + i * 128
        for y in 0..<80 { atlas.replaceSubrange(((ay + y) * 512 + ax) * 4..<((ay + y) * 512 + ax + 120) * 4, with: s.pixels[(y * 120 * 4)..<((y + 1) * 120 * 4)]) }
        layers.append(.object(["name": .string(s.name), "role": .string("handwear"), "group": .string("body"), "side": .string(s.side), "fade": .null, "phys": .null,
                               "x": .number(s.at.0), "y": .number(s.at.1), "w": .number(120), "h": .number(80), "z": .number(0), "depth": .number(1),
                               "atlas": .object(["x": .number(Double(ax) / 512), "y": .number(Double(ay) / 512), "w": .number(120.0 / 512), "h": .number(80.0 / 512)]),
                               "strands": .array([])]))
    }
    guard case .object(var document) = try JSONDecoder().decode(JSONValue.self, from: try playback(layers)) else { throw FigureError.invalid("playback") }
    let (x, y) = sleeves[0].at
    document["partProfile"] = .object(["version": .number(1), "source": .string("ai-vision"), "parts": .array([.object([
        "name": .string("charm"), "layer": .string(sleeves[0].name), "separate": .bool(false),
        "box": .array([x + 26, y + 24, x + 54, y + 64].map(JSONValue.number)), "anchor": .array([x + 40, y + 24].map(JSONValue.number)),
        "bone": .string("handL"), "motion": .string("dangle"), "material": .string("metal"), "stiffness": .number(0.5), "weight": .number(0.5)])])])
    let provider = try #require(CGDataProvider(data: Data(atlas) as CFData))
    let image = try #require(CGImage(width: 512, height: 512, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: 512 * 4, space: CGColorSpaceCreateDeviceRGB(),
                                     bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue), provider: provider,
                                     decode: nil, shouldInterpolate: false, intent: .defaultIntent))
    let png = NSMutableData()
    let destination = try #require(CGImageDestinationCreateWithData(png, UTType.png.identifier as CFString, 1, nil))
    CGImageDestinationAddImage(destination, image, nil); try #require(CGImageDestinationFinalize(destination))
    let asset = try RigPreviewAsset(playbackData: try JSONEncoder().encode(JSONValue.object(document)), atlasData: png as Data)
    return try asset.prepareSceneGeometry()
}

private func bounds(_ l: RigPlaybackDocument.Layer) -> RigLayerBounds { .init(x: l.x, y: l.y, w: l.w, h: l.h, side: l.side) }

/// Her left sleeve's charm hangs onto her right sleeve below it, and nothing else of the two meets: as drawn, her hands
/// hold each other; with the charm cut out to swing on its own, the sleeves would be apart.
@Test func herHandsHoldEachOtherAsHerSleevesAreDrawnBeforeWhatHangsFromThemIsCutOut() throws {
    let geometry = try dressed([("handwear-L", "L", (90, 250), sleeve()), ("handwear-R", "R", (110, 310), sleeve(whole: true))])
    let sources = geometry.artwork.document.layers
    let left = try #require(sources.firstIndex { $0.name == "handwear-L" }), right = try #require(sources.firstIndex { $0.name == "handwear-R" })
    #expect(geometry.artwork.plan.renderSources.contains { $0.cut && $0.source.name.hasPrefix("part:0:") }, "the charm is cut out")
    #expect(geometry.armsLinked)
    #expect(geometry.linkedArmAnchorX == 160, "midway across the two, 90 to 230")
    // (Read with the charm out, as they are bound, they would not be.)
    #expect(!RigArm.touching(first: bounds(sources[left]), firstImage: geometry.artwork.images[left], second: bounds(sources[right]), secondImage: geometry.artwork.images[right]))
}

/// Her sleeve is held above her face and its charm hangs into it: as drawn, her hand is at her face; with the charm cut
/// out, only cloth above her face would be left.
@Test func herHandIsAtHerFaceAsHerSleeveIsDrawnBeforeWhatHangsFromItIsCutOut() throws {
    let geometry = try dressed([("handwear-L", "L", (90, 10), sleeve())])
    let sources = geometry.artwork.document.layers, left = try #require(sources.firstIndex { $0.name == "handwear-L" })
    #expect(geometry.artwork.plan.renderSources.contains { $0.cut && $0.source.name.hasPrefix("part:0:") }, "the charm is cut out")
    #expect(geometry.handTouchesHead)
    let face = geometry.artwork.document.anchors.face
    #expect(!RigArm.handTouchesHead(arms: [(bounds(sources[left]), geometry.artwork.images[left])], face: .init(x0: face.x0, y0: face.y0, x1: face.x1, y1: face.y1)))
}

@Test func theLargestPatchOfSkinIsOneThatHoldsTogether() {
    // Corners do not join, nor a row's end the next one's start. (arm.rs's own cases.)
    func of(_ rows: String...) -> Int { RigArm.largestPatch(rows.joined().map { $0 == "#" }, width: 6) }
    #expect(of("#.#.##", ".#.#..", "#.#.#.", "......") == 2)
    #expect(of(".....#", "#.....", ".....#", "#.....") == 1)
    #expect(of("###...", "#.#..#", "###..#", "..####") == 14)
    #expect(of("......", "......", "......", "......") == 0)
}
