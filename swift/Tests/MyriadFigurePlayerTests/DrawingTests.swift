import CoreGraphics
import Foundation
import ImageIO
import Metal
import Testing
import UniformTypeIdentifiers
@testable import MyriadFigurePlayer

// Layers that change places as her head turns, and layers cut to others (docs/format.md §5.15; drawSwitches.test.ts, and
// rust/src/stage/draw_switches.rs's tests). What a package may say of them, every reader is held to on
// src/fixtures/packageIntake.json (VariantTests); how they move her, on the pose and host oracles.

private func own(_ past: Double = 0.4, _ back: Double = 0.3, seconds: Double = 0.1) -> RigDrawing.Switch {
    .init(layers: ["bow"], axis: .headYaw, past: past, back: back, to: "hair", over: false, seconds: seconds)
}

@Test func aSwitchMovesPastItsAngleBackShortOfTheOtherAndStaysPutBetween() {
    for side in [1.0, -1.0] {
        var s = RigDrawSwitches()
        let got = [-0.9, 0.35, 0.4, 0.31, 0.399, 0.3, 0.39].map { yaw in
            s.step([own(0.4 * side, 0.3 * side)], yaw: yaw * side, pitch: 0, dt: 1)
            return s.shares[0]
        }
        #expect(got == [0, 0, 1, 1, 1, 0, 0])
    }
}

@Test func aMoveTakesItsSecondsAndTurnsRoundWhereItIs() {
    var s = RigDrawSwitches()
    s.step([own()], yaw: 1, pitch: 0, dt: 1.0 / 60)
    #expect(s.shares == [1], "first seen, at once")
    s.step([own()], yaw: 0, pitch: 0, dt: 0.05)
    #expect(abs(s.shares[0] - 0.5) < 1e-9)
    s.step([own()], yaw: 1, pitch: 0, dt: 0.025)
    #expect(abs(s.shares[0] - 0.75) < 1e-9)
    s.step([own()], yaw: 0, pitch: 0, dt: .infinity)
    #expect(s.shares == [0], "before anything is drawn, at once")
    s.step([own(seconds: 0)], yaw: 1, pitch: 0, dt: 0)
    #expect(s.shares == [1])
}

private func stack(_ order: [Int], _ layers: Set<Int>, under: Set<Int> = [], over: Set<Int> = [], _ share: Double, among: [Int]? = nil) -> [[Double]] {
    let drawing = RigDrawing.Bound(switches: [.init(layers: layers, to: over.isEmpty ? under : over, over: !over.isEmpty)], clips: [], clipOf: [:])
    return drawing.stack(order, shares: [share], among: among).map { [Double($0.id), $0.share] }
}

private func whole(_ ids: [Int]) -> [[Double]] { ids.map { [Double($0), 1] } }

@Test func theMovedLieUnderTheLowestOrOverTheUppermostOfTheirPlace() {
    let order = Array(0...6)
    #expect(stack(order, [4, 6], under: [1, 3], 0) == whole(order))
    #expect(stack(order, [4, 6], under: [1, 3], 1) == whole([0, 4, 6, 1, 2, 3, 5]))
    #expect(stack(order, [0], over: [1, 3], 1) == whole([1, 2, 3, 0, 4, 5, 6]))
    #expect(stack(order, [4], 1) == whole(order), "no such layer drawn")
    // Part way one of the two places is whole.
    #expect(stack([0, 1], [1], under: [0], 0.25) == [[1, 0.5], [0, 1], [1, 1]])
    #expect(stack([0, 1], [1], under: [0], 0.75) == [[1, 1], [0, 1], [1, 0.5]])
    // Drawn again over a raised arm.
    #expect(stack([0, 1, 2, 3], [3], under: [2], 0, among: [2, 3]) == whole([2, 3]))
    #expect(stack([0, 1, 2, 3], [3], under: [2], 1, among: [2, 3]) == whole([3, 2]))
    #expect(stack([0, 1, 2, 3], [3], under: [0], 1, among: [2, 3]) == whole([2]), "gone behind the arm")
    #expect(stack([0, 1, 2, 3], [0], over: [2], 1, among: [2, 3]) == whole([2, 0, 3]), "come in front of it")
}

/// A red face, a blue patch over its right and a green bow over both, on a version 10 package with `drawing`; the bow's
/// colour on the face, on the patch, and on the face below the patch.
@MainActor private func bow(_ drawing: String, switched: [Double] = []) throws -> (face: [UInt8], patch: [UInt8], below: [UInt8])? {
    guard let device = MTLCreateSystemDefaultDevice() else {
        #expect(ProcessInfo.processInfo.environment["MYRIAD_REQUIRE_GPU"] == nil, "MYRIAD_REQUIRE_GPU is set but there is no Metal device")
        return nil
    }
    var document = try #require(JSONSerialization.jsonObject(with: playback(sampleLayers)) as? [String: Any])
    let like = try #require(document["layers"] as? [[String: Any]])[0]
    document["engine"] = nil; document["kind"] = "myriad-figure"; document["version"] = 10; document["credits"] = [["name": "Anime2.5DRig"]]
    document["layers"] = [("face", "face", [0.0, 0, 300, 400], 0.0), ("patch", "objects", [100.0, 50, 100, 100], 0.25), ("bow", "objects", [50.0, 100, 100, 100], 0.5)].map { name, role, r, x in
        like.merging(["name": name, "role": role, "x": r[0], "y": r[1], "w": r[2], "h": r[3], "atlas": ["x": x, "y": 0, "w": 0.25, "h": 1]]) { $1 }
    }
    document["drawing"] = try JSONSerialization.jsonObject(with: Data(drawing.utf8))
    let context = try #require(CGContext(data: nil, width: 64, height: 16, bitsPerComponent: 8, bytesPerRow: 256, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
    for (i, (red, green, blue)) in [(1.0, 0.0, 0.0), (0, 0, 1), (0, 1, 0)].enumerated() {
        // (In the context's own colour space: a CGColor made of three numbers is of another.)
        context.setFillColor(red: red, green: green, blue: blue, alpha: 1); context.fill(CGRect(x: i * 16, y: 0, width: 16, height: 16))
    }
    let data = NSMutableData(), written = try #require(CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil))
    CGImageDestinationAddImage(written, try #require(context.makeImage()), nil)
    #expect(CGImageDestinationFinalize(written))
    let bindings = try RigPreviewAsset(playbackData: JSONSerialization.data(withJSONObject: document), atlasData: data as Data).prepareSceneBindings()
    var scene = try RigSceneMotion(bindings: bindings)
    let input = RigPhysicalMotion.Input(driver: RigDriver(), time: 0.5)
    try scene.step(input, elapsed: 1.0 / 60)
    let at = try scene.present(physical: input, visible: .init(driver: RigDriver(), time: 0.5, irisRebound: .init(), closedEyes: RigClosedEyePresentation(layers: scene.document.features)))
    let layers = bindings.geometry.layers.map { RigSceneMotion.Layer(id: $0.id, positions: $0.rest, transform: [1, 0, 0, 0, 1, 0, 0, 0, 1], opacity: 1, geometryChanged: true) }
    var frame = RigSceneMotion.Frame(layers: layers, collar: nil, visible: at.visible, evaluated: at.evaluated, deformationChanges: 0, presentation: at.presentation, bodyPivot: at.bodyPivot, bodyBendHeight: at.bodyBendHeight, bodyRoll: 0)
    #expect(at.switched.count == switched.count)
    frame.switched = switched
    let description = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: 300, height: 400, mipmapped: false)
    description.usage = [.renderTarget, .shaderRead]; description.storageMode = .shared
    let target = try #require(device.makeTexture(descriptor: description))
    let renderer = try RigSceneRenderer(bindings: bindings, device: device), commands = try renderer.makeCommandBuffer()
    try renderer.encode(frame, to: target, commandBuffer: commands)
    commands.commit(); commands.waitUntilCompleted()
    func pixel(_ x: Int, _ y: Int) -> [UInt8] {
        var p = [UInt8](repeating: 0, count: 4)
        target.getBytes(&p, bytesPerRow: 1200, from: MTLRegionMake2D(x, y, 1, 1), mipmapLevel: 0)
        return [p[2], p[1], p[0]]
    }
    return (pixel(75, 125), pixel(125, 125), pixel(125, 175))
}

@Test @MainActor func aLayerIsDrawnOnlyWhereItsClipLeavesItAndWhereItsSwitchHasIt() throws {
    let (red, green, blue): ([UInt8], [UInt8], [UInt8]) = ([255, 0, 0], [0, 255, 0], [0, 0, 255])
    func drawn(_ drawing: String, switched: [Double] = [], _ face: [UInt8], _ patch: [UInt8], _ below: [UInt8], _ line: String) throws {
        guard let got = try bow(drawing, switched: switched) else { return }
        // (A share of a colour may round either way.)
        let ours: [UInt8] = got.face + got.patch + got.below, theirs: [UInt8] = face + patch + below
        #expect(zip(ours, theirs).allSatisfy { (a: UInt8, b: UInt8) in abs(Int(a) - Int(b)) <= 1 }, "\(line): \(got)")
    }
    try drawn(#"{"version": 1}"#, green, green, green, "whole")
    try drawn(#"{"version": 1, "clips": [{"layers": ["bow"], "inside": ["patch"]}]}"#, red, green, red, "inside the patch")
    try drawn(#"{"version": 1, "clips": [{"layers": ["bow"], "outside": ["patch"]}]}"#, green, blue, green, "outside it")
    try drawn(#"{"version": 1, "clips": [{"layers": ["bow"], "inside": ["face"], "outside": ["patch"]}]}"#, green, blue, green, "inside one and outside another")
    // A third clip lies in a second texture.
    try drawn(#"{"version": 1, "clips": [{"layers": ["face"], "outside": ["bow"]}, {"layers": ["patch"], "inside": ["face"]}, {"layers": ["bow"], "outside": ["patch"]}]}"#, green, blue, green, "in a second texture")
    let move = #"{"version": 1, "switches": [{"layers": ["bow"], "axis": "headYaw", "past": 0.4, "back": 0.3, "under": "patch"}]}"#
    try drawn(move, switched: [0], green, green, green, "in its own place")
    try drawn(move, switched: [1], green, blue, green, "moved under the patch")
    try drawn(move, switched: [0.25], green, green, green, "coming in there, its own still whole")
    try drawn(move, switched: [0.75], green, [0, 128, 128], green, "fading out of its own")
}

@Test @MainActor func aHiddenLayerOthersAreCutToMovesWithTheHead() throws {
    /// How far the closed eye, not shown, is moved by the head's turn.
    func moved(_ drawing: String) throws -> Float {
        var document = try #require(JSONSerialization.jsonObject(with: playback(sampleLayers)) as? [String: Any])
        document["engine"] = nil; document["kind"] = "myriad-figure"; document["version"] = 10; document["credits"] = [["name": "Anime2.5DRig"]]
        document["drawing"] = try JSONSerialization.jsonObject(with: Data(drawing.utf8))
        let asset = try RigPreviewAsset(playbackData: JSONSerialization.data(withJSONObject: document), atlasData: png(width: 64, height: 64))
        let bindings = try asset.prepareSceneBindings()
        let shut = try #require(bindings.geometry.layers.first { $0.entry.source.name == "eye-close-L" }).id
        func placed(_ angle: Double) throws -> [SIMD2<Float>] {
            var scene = try RigSceneMotion(bindings: bindings), driver = RigDriver()
            driver.angleX = angle
            let input = RigPhysicalMotion.Input(driver: driver, time: 0.5)
            try scene.step(input, elapsed: 1.0 / 60)
            let frame = try scene.present(physical: input, visible: .init(driver: driver, time: 0.5, irisRebound: .init(), closedEyes: RigClosedEyePresentation(layers: scene.document.features)))
            let layer = try #require(frame.layers.first { $0.id == shut })
            #expect(layer.opacity == 0)
            return layer.positions
        }
        return try zip(placed(0), placed(1)).map { max(abs($0.x - $1.x), abs($0.y - $1.y)) }.max() ?? 0
    }
    #expect(try moved(#"{"version": 1, "clips": [{"layers": ["mouth-close"], "outside": ["eye-close-L"]}]}"#) > 1)
    // (With none cut to it, one not shown is not worked out.)
    #expect(try moved(#"{"version": 1}"#) == 0)
}
