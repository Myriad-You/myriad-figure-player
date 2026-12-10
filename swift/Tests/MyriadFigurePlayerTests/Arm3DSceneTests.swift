import CoreGraphics
import FigureJSONValue
import Foundation
import ImageIO
import Metal
import Testing
import UniformTypeIdentifiers
@testable import MyriadFigurePlayer

// Her modelled gesture arms in her scene and drawn by her renderer (stage.rs, render.rs): a bust made up here, her left
// arm modelled as the oracle's bust model, her right drawn flat.

private let armOracle: JSONValue = {
    let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../rust/fixtures/arm3d-oracle.json").standardizedFileURL
    do { return try JSONDecoder().decode(JSONValue.self, from: Data(contentsOf: url)) } catch { fatalError("\(url.path): \(error)") }
}()

/// Where each of her layers' pixels are in her 64 × 64 atlas, and their colour there: her face's corner skin, her top
/// red, her drawn left arm yellow, her necklace blue, her left gesture arm green, her right arm and its gesture grey.
private let regions: [(name: String, rect: [Double], rgb: [UInt8])] = [
    ("top", [0.5, 0, 0.25, 0.25], [204, 30, 30]), ("armL", [0.75, 0, 0.25, 0.25], [200, 190, 40]),
    ("necklace", [0.5, 0.25, 0.25, 0.25], [30, 40, 220]), ("wave", [0, 0.5, 0.5, 0.5], [30, 160, 60]),
    ("armR", [0.5, 0.5, 0.25, 0.25], [120, 120, 120]), ("point", [0.75, 0.5, 0.25, 0.25], [90, 90, 90]),
]

private func atlasPNG() throws -> Data {
    let size = 64
    var rgba = [UInt8](repeating: 0, count: size * size * 4)
    func fill(_ r: [Double], _ c: [UInt8]) {
        for y in Int(r[1] * 64)..<Int((r[1] + r[3]) * 64) { for x in Int(r[0] * 64)..<Int((r[0] + r[2]) * 64) {
            rgba.replaceSubrange((y * size + x) * 4..<(y * size + x) * 4 + 4, with: c + [255])
        } }
    }
    fill([0, 0, 0.5, 0.5], [230, 180, 150])
    for r in regions { fill(r.rect, r.rgb) }
    let context = try #require(CGContext(data: &rgba, width: size, height: size, bitsPerComponent: 8, bytesPerRow: size * 4, space: CGColorSpaceCreateDeviceRGB(),
                                         bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
    let data = NSMutableData()
    let destination = try #require(CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil))
    CGImageDestinationAddImage(destination, try #require(context.makeImage()), nil)
    #expect(CGImageDestinationFinalize(destination))
    return data as Data
}

/// A bust on a canvas 900 × 1300 (the oracle's models are measured on one): her top, her drawn left arm with the
/// oracle's bust model waving for it, a necklace over its upper arm, and her right arm with a point drawn flat for it.
private func armedPlayback() throws -> Data {
    func layer(_ name: String, _ role: String, side: String?, _ rect: [Double], _ extra: [String: JSONValue] = [:]) -> JSONValue {
        let region = regions.first { $0.name == name }!.rect
        return .object(["name": .string(name), "role": .string(role), "group": .string("body"), "side": side.map(JSONValue.string) ?? .null, "fade": .null, "phys": .null,
                        "x": .number(rect[0]), "y": .number(rect[1]), "w": .number(rect[2]), "h": .number(rect[3]), "z": .number(0), "depth": .number(1),
                        "atlas": .object(["x": .number(region[0]), "y": .number(region[1]), "w": .number(region[2]), "h": .number(region[3])]), "strands": .array([])]
            .merging(extra) { $1 })
    }
    let model = armOracle["models"]["bust"]
    let data = try playback(sampleLayers + [
        layer("top", "topwear", side: nil, [200, 500, 500, 800]),
        layer("armL", "handwear", side: "L", [330, 560, 160, 640]),
        layer("armR", "handwear", side: "R", [700, 560, 120, 600]),
        layer("necklace", "neckwear", side: nil, [370, 640, 100, 100]),
        layer("wave", "arm-variant", side: "L", [0, 0, 600, 1200],
              ["fade": .string("armVariant"), "armVariant": .object(["gesture": .string("wave"), "model": model])]),
        layer("point", "arm-variant", side: "R", [650, 300, 200, 500],
              ["fade": .string("armVariant"), "armVariant": .object(["gesture": .string("point"), "lift": .string("whole")])]),
    ])
    var fields = try JSONDecoder().decode(JSONValue.self, from: data).object
    fields["pixelCanvas"] = .object(["width": .number(900), "height": .number(1300)])
    return try JSONEncoder().encode(JSONValue.object(fields))
}

/// Her scene as bound (once: her arm's sleeves are baked as it is bound), and her layers' ids by name.
@MainActor private var armedCache: (scene: RigSceneMotion, ids: [String: Int])?
@MainActor private func armedScene() throws -> (scene: RigSceneMotion, ids: [String: Int]) {
    if let armedCache { return armedCache }
    let asset = try RigPreviewAsset(playbackData: armedPlayback(), atlasData: atlasPNG())
    let scene = try RigSceneMotion(bindings: try asset.prepareSceneBindings())
    let ids = Dictionary(uniqueKeysWithValues: scene.bindings.geometry.layers.map { ($0.entry.source.name, $0.id) })
    armedCache = (scene, ids)
    return (scene, ids)
}

@MainActor private func present(_ scene: inout RigSceneMotion, _ driver: RigDriver, _ i: Int) throws -> RigSceneMotion.Frame {
    let time = Double(i) / 60, input = RigPhysicalMotion.Input(driver: driver, time: time)
    try scene.step(input, elapsed: 1.0 / 60)
    return try scene.present(physical: input, visible: .init(driver: driver, time: time, irisRebound: RigIrisRebound(), closedEyes: RigClosedEyePresentation(layers: scene.document.features)))
}

private func layer(_ f: RigSceneMotion.Frame, _ id: Int?) throws -> RigSceneMotion.Layer { try #require(f.layers.first { $0.id == id }) }

// (On the main thread: a scene's frame is deep for a debug test thread's stack.)
@Test @MainActor func aModelledSideIsPlayedAsItsModelAndTheOtherFlatWhatHerBodyAnswersBoth() throws {
    var (scene, ids) = try armedScene()
    let (armL, wave, point, necklace) = (try #require(ids["armL"]), try #require(ids["wave"]), try #require(ids["point"]), try #require(ids["necklace"]))
    #expect(scene.modelled.modelled.left && !scene.modelled.modelled.right)
    // The modelled side raises nothing flat.
    #expect(scene.gestures.raisable == [[], ["point"]])
    var driver = RigDriver.workbench
    driver.breathing = false
    // At rest her arm hangs as modelled: drawn over her, her drawn arm hidden under it and its gesture layer drawn in its
    // place with a picture of its own; her necklace drawn again over its upper arm.
    var frame = try present(&scene, driver, 1)
    #expect(frame.arms.count == 1 && frame.arms.first?.leaving == false && frame.arms.first?.frame.hanging == 1)
    #expect(frame.arms.first?.front == [necklace])
    #expect(frame.follows.count == 1 && frame.follows.first?.host == armL && frame.follows.first?.layers.map(\.layer) == [wave])
    #expect(try layer(frame, armL).opacity == 0 && layer(frame, wave).opacity == 1 && layer(frame, point).opacity == 0)
    #expect(scene.raisedGestures == [nil, nil])
    // Both raised: the modelled one is not lifted flat (its layer where the scene keeps it), the drawn one is; each side
    // says what it raised, the modelled one as its model has it.
    driver.handWaveL = 1; driver.handPointR = 1
    frame = try present(&scene, driver, 2)
    #expect(try layer(frame, wave).positions == scene.positions[wave])
    #expect(try layer(frame, point).positions != scene.positions[point])
    #expect(scene.raisedGestures == ["wave", "point"] && scene.raisedDrawnGestures == [nil, "point"])
    for i in 3...50 { frame = try present(&scene, driver, i) }
    let raised = try #require(frame.arms.first).frame
    #expect(frame.arms.count == 1 && raised.hanging < 0.05 && raised.pose.w.y < 700, "\(raised.hanging) \(raised.pose.w)")
    #expect(try layer(frame, wave).positions == scene.positions[wave])
    // Her body answers what both sides raised.
    var carry = RigGestureCarry(), carried = driver
    carry.step(&carried, elapsed: 1.0 / 60, raised: scene.raisedGestures)
    var drawnOnly = RigGestureCarry(), flat = driver
    drawnOnly.step(&flat, elapsed: 1.0 / 60, raised: scene.raisedDrawnGestures)
    #expect(carried.angleZ != flat.angleZ || carried.body != flat.body)
    // Put down, the modelled arm hangs again, still drawn.
    driver.handWaveL = 0; driver.handPointR = 0
    for i in 51...150 { frame = try present(&scene, driver, i) }
    #expect(scene.raisedGestures == [nil, nil] && frame.arms.count == 1 && frame.arms.first?.frame.hanging == 1)
}

@Test @MainActor func aModelledArmIsDrawnOverHerAndWhatIsInFrontOfItsUpperArmAgainOverIt() throws {
    guard let device = MTLCreateSystemDefaultDevice() else {
        #expect(ProcessInfo.processInfo.environment["MYRIAD_REQUIRE_GPU"] == nil, "MYRIAD_REQUIRE_GPU is set but there is no Metal device")
        return
    }
    var (scene, _) = try armedScene()
    let renderer = try RigSceneRenderer(bindings: scene.bindings, device: device)
    var driver = RigDriver.workbench
    driver.breathing = false
    let frame = try present(&scene, driver, 1)
    let arm = try #require(frame.arms.first).frame.pose
    // Drawn at a fifth of her canvas.
    let (width, height) = (180, 260)
    func drawn(_ f: RigSceneMotion.Frame) throws -> [UInt8] {
        let description = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: width, height: height, mipmapped: false)
        description.usage = [.renderTarget, .shaderRead]; description.storageMode = .shared
        let target = try #require(device.makeTexture(descriptor: description))
        let commands = try renderer.makeCommandBuffer()
        try renderer.encode(f, to: target, commandBuffer: commands)
        commands.commit(); commands.waitUntilCompleted()
        #expect(commands.status == .completed)
        var pixels = [UInt8](repeating: 0, count: width * height * 4)
        target.getBytes(&pixels, bytesPerRow: width * 4, from: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0)
        return pixels
    }
    let with = try drawn(frame)
    var without = frame
    without.arms = []
    let bare = try drawn(without)
    // (b, g, r, a) at a point of her canvas, a share of the way down her upper arm.
    func at(_ pixels: [UInt8], _ share: Double) -> SIMD4<Int> {
        let x = Int((arm.s.x + (arm.e.x - arm.s.x) * share) / 5), y = Int((arm.s.y + (arm.e.y - arm.s.y) * share) / 5)
        let i = (y * width + x) * 4
        return SIMD4(Int(pixels[i]), Int(pixels[i + 1]), Int(pixels[i + 2]), Int(pixels[i + 3]))
    }
    // Her upper arm below her necklace: its sleeve, cut from her drawn arm's yellow, where without it her gesture layer's
    // green shows (drawn in her drawn arm's place, over her top).
    let sleeve = at(with, 0.75), under = at(bare, 0.75)
    #expect(sleeve[2] > sleeve[0] + 60 && sleeve[1] > sleeve[0] + 60 && sleeve[3] == 255, "\(sleeve)")
    #expect(under[1] > under[2] + 100 && under[1] > under[0] + 60, "\(under)")
    // Over its upper arm her necklace, drawn again where it marked her stencil, as it is without the arm (its sleeve,
    // worn from her portrait, shows it too, but not as sharp).
    let necklace = at(with, 0.3)
    #expect(necklace[0] > necklace[1] + 100, "\(necklace)")
    var off = 0
    for y in 640 / 5..<740 / 5 { for x in 370 / 5..<470 / 5 { for c in 0..<4 { off = max(off, abs(Int(with[(y * width + x) * 4 + c]) - Int(bare[(y * width + x) * 4 + c]))) } } }
    #expect(off <= 6, "\(off)")
    // Its hand, drawn in her skin as the model has it, where without it nothing of her is.
    var changed = 0
    for i in stride(from: 0, to: with.count, by: 4) where abs(Int(with[i]) - Int(bare[i])) + abs(Int(with[i + 1]) - Int(bare[i + 1])) + abs(Int(with[i + 2]) - Int(bare[i + 2])) > 24 { changed += 1 }
    #expect(changed > 400, "\(changed)")
    let hand = SIMD2(Int(arm.hand[9].x / 5), Int(arm.hand[9].y / 5)), h = (hand.y * width + hand.x) * 4
    #expect(with[h + 3] == 255 && with[h + 2] > 180 && with[h + 2] > with[h] + 20, "\(with[h..<h + 4])")
}
