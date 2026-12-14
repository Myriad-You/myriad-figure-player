import Foundation
import Metal
import Testing
@testable import MyriadFigurePlayer

// Her canvas as the web's (stage.ts `antialias: true`, drawn by ANGLE on Metal): four samples a pixel, upside down, then
// resolved and turned back the right way up (`RigSceneRenderer.samples`).

/// `f` with its layers as `change` has them, her body neither rolled nor lifted: what is laid is drawn where it is laid.
private func relayered(_ f: RigSceneMotion.Frame, _ change: (RigSceneMotion.Layer) -> RigSceneMotion.Layer) -> RigSceneMotion.Frame {
    RigSceneMotion.Frame(layers: f.layers.map(change), collar: f.collar, visible: f.visible, evaluated: f.evaluated, deformationChanges: f.deformationChanges,
                         presentation: f.presentation, work: f.work, bodyLift: nil, mouthTexture: f.mouthTexture, thinkingSticker: f.thinkingSticker,
                         bodyPivot: f.bodyPivot, bodyBendHeight: f.bodyBendHeight, bodyRoll: 0, order: f.order, browsOverHair: f.browsOverHair,
                         glints: f.glints, arms: f.arms, follows: f.follows, worn: f.worn, armPictures: f.armPictures)
}

/// Her face alone, opaque throughout, laid on a slanted parallelogram: each pixel along its edges is as much of it as
/// the samples it covers, four a pixel at the GPU's own sample positions, mirrored top to bottom within the pixel (her
/// canvas drawn upside down, as ANGLE draws the web's), not as they lie the right way up.
@Test @MainActor func herCanvasIsDrawnWithFourSamplesAPixelUpsideDownAsTheWebsIs() throws {
    guard let device = MTLCreateSystemDefaultDevice() else {
        #expect(ProcessInfo.processInfo.environment["MYRIAD_REQUIRE_GPU"] == nil, "MYRIAD_REQUIRE_GPU is set but there is no Metal device")
        return
    }
    #expect(RigSceneRenderer.samples == 4)
    let bindings = try RigPreviewAsset(playbackData: playback(sampleLayers), atlasData: png(width: 64, height: 64)).prepareSceneBindings()
    var scene = try RigSceneMotion(bindings: bindings)
    let renderer = try RigSceneRenderer(bindings: bindings, device: device)
    let input = RigPhysicalMotion.Input(driver: RigDriver(), time: 0.5)
    try scene.step(input, elapsed: 1.0 / 60)
    let presented = try scene.present(physical: input, visible: .init(driver: RigDriver(), time: 0.5, irisRebound: .init(), closedEyes: RigClosedEyePresentation(layers: scene.document.features)))
    let face = try #require(bindings.geometry.layers.first { $0.entry.source.role == "face" })
    // Her face's rest, corner to corner, onto `origin` + u `across` + v `down`.
    let lo = face.rest.reduce(SIMD2<Float>(1e9, 1e9)) { pointwiseMin($0, $1) }, hi = face.rest.reduce(SIMD2<Float>(-1e9, -1e9)) { pointwiseMax($0, $1) }
    let origin = SIMD2(60.3, 50.7), across = SIMD2(150.1, 37.9), down = SIMD2(-41.3, 270.2)
    let frame = relayered(presented) { l in
        guard l.id == face.id else {
            return RigSceneMotion.Layer(id: l.id, positions: l.positions, transform: l.transform, opacity: 0, geometryChanged: l.geometryChanged)
        }
        let laid = face.rest.map { p -> SIMD2<Float> in
            let u = Double((p.x - lo.x) / (hi.x - lo.x)), v = Double((p.y - lo.y) / (hi.y - lo.y))
            let q = origin + across * u + down * v
            return SIMD2(Float(q.x), Float(q.y))
        }
        return RigSceneMotion.Layer(id: l.id, positions: laid, transform: [1, 0, 0, 0, 1, 0, 0, 0, 1], opacity: 1, geometryChanged: true)
    }
    // Drawn at her canvas's size.
    let (width, height) = (300, 400)
    let description = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: width, height: height, mipmapped: false)
    description.usage = [.renderTarget, .shaderRead]; description.storageMode = .shared
    let target = try #require(device.makeTexture(descriptor: description))
    let commands = try renderer.makeCommandBuffer()
    try renderer.encode(frame, to: target, commandBuffer: commands)
    commands.commit(); commands.waitUntilCompleted()
    #expect(commands.status == .completed)
    var pixels = [UInt8](repeating: 0, count: width * height * 4)
    target.getBytes(&pixels, bytesPerRow: width * 4, from: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0)
    // Where a point is on the parallelogram (u, v), and how far it is from its nearest edge.
    // (Its sides along `down` lie `wide` apart, along `across` `tall` apart.)
    let det = across.x * down.y - across.y * down.x
    let wide = abs(det) / (down.x * down.x + down.y * down.y).squareRoot(), tall = abs(det) / (across.x * across.x + across.y * across.y).squareRoot()
    func place(_ q: SIMD2<Double>) -> (inside: Bool, edge: Double) {
        let d = q - origin
        let u = (d.x * down.y - d.y * down.x) / det, v = (across.x * d.y - across.y * d.x) / det
        return (u > 0 && u < 1 && v > 0 && v < 1, min(min(abs(u), abs(1 - u)) * wide, min(abs(v), abs(1 - v)) * tall))
    }
    let positions = device.getDefaultSamplePositions(sampleCount: 4)
    var edges = 0, apart = 0, wrong: [String] = []
    for y in 0..<height {
        for x in 0..<width {
            // As drawn upside down: a sample at (sx, sy) in a row of her canvas is at (sx, 1 − sy) in her frame's.
            let upsideDown = positions.map { place(SIMD2(Double(x) + Double($0.x), Double(y) + 1 - Double($0.y))) }
            let upright = positions.map { place(SIMD2(Double(x) + Double($0.x), Double(y) + Double($0.y))) }
            // (A sample all but on an edge may fall either way.)
            guard (upsideDown + upright).allSatisfy({ $0.edge > 0.01 }) else { continue }
            let covered = upsideDown.filter(\.inside).count
            if covered != upright.filter(\.inside).count { apart += 1 }
            if covered > 0 && covered < 4 { edges += 1 }
            let alpha = Int(pixels[(y * width + x) * 4 + 3])
            if abs(Double(alpha) - 255 * Double(covered) / 4) > 1 { wrong.append("(\(x), \(y)) \(alpha) for \(covered) of 4") }
        }
    }
    // Her edges are a share of a pixel's four samples, the share as upside down.
    #expect(edges > 300, "\(edges) pixels on her edges")
    #expect(apart > 20, "\(apart) pixels whose share differs the right way up")
    #expect(wrong.isEmpty, "\(wrong.count) pixels: \(wrong.prefix(8))")
}

/// Her iris kept to her eye white's mask (drawn into a target of one sample the right way up) while she is drawn into her
/// canvas upside down: read there with its rows turned, it is kept to where her eye white is, not to its mirror image.
@Test @MainActor func herIrisIsKeptToHerEyeWhiteOnHerCanvasDrawnUpsideDown() throws {
    guard let device = MTLCreateSystemDefaultDevice() else {
        #expect(ProcessInfo.processInfo.environment["MYRIAD_REQUIRE_GPU"] == nil, "MYRIAD_REQUIRE_GPU is set but there is no Metal device")
        return
    }
    let bindings = try RigPreviewAsset(playbackData: playback(sampleLayers), atlasData: png(width: 64, height: 64)).prepareSceneBindings()
    var scene = try RigSceneMotion(bindings: bindings)
    let renderer = try RigSceneRenderer(bindings: bindings, device: device)
    let input = RigPhysicalMotion.Input(driver: RigDriver(), time: 0.5)
    try scene.step(input, elapsed: 1.0 / 60)
    let presented = try scene.present(physical: input, visible: .init(driver: RigDriver(), time: 0.5, irisRebound: .init(), closedEyes: RigClosedEyePresentation(layers: scene.document.features)))
    let white = try #require(bindings.geometry.layers.first { $0.entry.source.name == "eyewhite-L" })
    let iris = try #require(bindings.geometry.layers.first { $0.entry.source.name == "irides-L" })
    // A layer's rest, corner to corner, onto the canvas rectangle x0…x1, y0…y1.
    func laid(_ g: RigSceneGeometry.Layer, _ x0: Float, _ y0: Float, _ x1: Float, _ y1: Float) -> [SIMD2<Float>] {
        let lo = g.rest.reduce(SIMD2<Float>(1e9, 1e9)) { pointwiseMin($0, $1) }, hi = g.rest.reduce(SIMD2<Float>(-1e9, -1e9)) { pointwiseMax($0, $1) }
        return g.rest.map { p in SIMD2(x0 + (p.x - lo.x) / (hi.x - lo.x) * (x1 - x0), y0 + (p.y - lo.y) / (hi.y - lo.y) * (y1 - y0)) }
    }
    // Her eye white over the upper fifth of the canvas, her iris down all of it; nothing else of her.
    let frame = relayered(presented) { l in
        let positions = l.id == white.id ? laid(white, 100, 20, 200, 80) : l.id == iris.id ? laid(iris, 120, 10, 180, 390) : l.positions
        return RigSceneMotion.Layer(id: l.id, positions: positions, transform: [1, 0, 0, 0, 1, 0, 0, 0, 1], opacity: l.id == white.id || l.id == iris.id ? 1 : 0, geometryChanged: true)
    }
    let (width, height) = (300, 400)
    let description = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: width, height: height, mipmapped: false)
    description.usage = [.renderTarget, .shaderRead]; description.storageMode = .shared
    let target = try #require(device.makeTexture(descriptor: description))
    let commands = try renderer.makeCommandBuffer()
    try renderer.encode(frame, to: target, commandBuffer: commands)
    commands.commit(); commands.waitUntilCompleted()
    #expect(commands.status == .completed)
    var pixels = [UInt8](repeating: 0, count: width * height * 4)
    target.getBytes(&pixels, bytesPerRow: width * 4, from: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0)
    func alpha(_ x: Int, _ y: Int) -> Int { Int(pixels[(y * width + x) * 4 + 3]) }
    // Within her eye white, her iris over it; below it (its mirror image, rows 320…380, among them), nothing.
    #expect(alpha(150, 50) == 255)
    var shown = 0
    for y in 90..<390 { for x in 120..<180 where alpha(x, y) > 0 { shown += 1 } }
    #expect(shown == 0, "\(shown) pixels of her iris past her eye white")
}

/// Her thinking sticker drawn into her canvas upside down, as she is: turned back with her, it is where it is placed (high
/// on the canvas), not at its mirror image.
@Test @MainActor func herThinkingStickerIsWhereItIsPlacedOnHerCanvasDrawnUpsideDown() throws {
    guard let device = MTLCreateSystemDefaultDevice() else {
        #expect(ProcessInfo.processInfo.environment["MYRIAD_REQUIRE_GPU"] == nil, "MYRIAD_REQUIRE_GPU is set but there is no Metal device")
        return
    }
    let bindings = try RigPreviewAsset(playbackData: playback(sampleLayers), atlasData: png(width: 64, height: 64)).prepareSceneBindings()
    var scene = try RigSceneMotion(bindings: bindings)
    let renderer = try RigSceneRenderer(bindings: bindings, device: device)
    let input = RigPhysicalMotion.Input(driver: RigDriver(), time: 0.5)
    try scene.step(input, elapsed: 1.0 / 60)
    let presented = try scene.present(physical: input, visible: .init(driver: RigDriver(), time: 0.5, irisRebound: .init(), closedEyes: RigClosedEyePresentation(layers: scene.document.features)))
    // Nothing of her but the sticker, its ring 0.39…0.90 of its size out from (150, 80).
    var frame = relayered(presented) { l in RigSceneMotion.Layer(id: l.id, positions: l.positions, transform: l.transform, opacity: 0, geometryChanged: l.geometryChanged) }
    frame.thinkingSticker = RigThinkingSticker.Sample(x: 150, y: 80, size: 40, amount: 1, phase: 0)
    let (width, height) = (300, 400)
    let description = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: width, height: height, mipmapped: false)
    description.usage = [.renderTarget, .shaderRead]; description.storageMode = .shared
    let target = try #require(device.makeTexture(descriptor: description))
    let commands = try renderer.makeCommandBuffer()
    try renderer.encode(frame, to: target, commandBuffer: commands)
    commands.commit(); commands.waitUntilCompleted()
    #expect(commands.status == .completed)
    var pixels = [UInt8](repeating: 0, count: width * height * 4)
    target.getBytes(&pixels, bytesPerRow: width * 4, from: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0)
    func alpha(_ x: Int, _ y: Int) -> Int { Int(pixels[(y * width + x) * 4 + 3]) }
    // On its ring, 26 out from its middle (0.65 of its size), above and below; at its mirror image (150, 320), nothing.
    #expect(alpha(150, 80 - 26) == 255 && alpha(150, 80 + 26) == 255, "\(alpha(150, 54)) \(alpha(150, 106))")
    var mirrored = 0
    for y in 270..<370 { for x in 100..<200 where alpha(x, y) > 0 { mirrored += 1 } }
    #expect(mirrored == 0, "\(mirrored) pixels at its mirror image")
}
