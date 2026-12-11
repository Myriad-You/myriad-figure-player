import Foundation
import Testing
@testable import MyriadFigurePlayer

/// `composeArm3DPicture` as Chromium itself draws it (`rust/scripts/canvas-oracle.ts`, `rust/fixtures/canvas-oracle.json`):
/// an atlas of noise, opaque and translucent, and 58 pictures of it: rectangles between pixels, scaled draws, layers past
/// the picture's edges, reading past their regions, and blurred.
private struct CanvasOracle: Decodable {
    struct Atlas: Decodable { let width: Int, height: Int, rgba: [UInt8] }
    struct Region: Decodable { let x: Double, y: Double, w: Double, h: Double }
    struct Layer: Decodable { let x: Double, y: Double, w: Double, h: Double, atlas: Region }
    struct Job: Decodable { let rect: [Double], size: [Double]?, blur: Double?, layers: [Layer], pixels: [UInt8] }
    let atlas: Atlas
    let jobs: [Job]
}

private func canvasOracle() throws -> CanvasOracle {
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
    // (JSONDecoder: JSONSerialization may read a long decimal a last bit off.)
    return try JSONDecoder().decode(CanvasOracle.self, from: Data(contentsOf: repository.appending(path: "rust/fixtures/canvas-oracle.json")))
}

@Test func layersAreComposedAsChromiumComposesThemToTheBit() throws {
    let oracle = try canvasOracle()
    let (width, height) = (oracle.atlas.width, oracle.atlas.height)
    let atlas = Arm3D.AtlasPixels(pixels: [UInt8](RigAtlasPixels.premultiply(oracle.atlas.rgba)), width: width, height: height)
    #expect(oracle.jobs.count == 58)
    #expect(oracle.jobs.filter { ($0.blur ?? 0) > 0 }.count == 8)
    var wrong: [String] = []
    for (i, job) in oracle.jobs.enumerated() {
        // Where the web reads each layer: its share of the atlas times the atlas's size, in doubles.
        let layers = job.layers.map { l in
            Arm3D.SourceLayer(x: l.x, y: l.y, w: l.w, h: l.h,
                              atlas: SIMD4(l.atlas.x * Double(width), l.atlas.y * Double(height), l.atlas.w * Double(width), l.atlas.h * Double(height)))
        }
        let picture = Arm3D.compose(atlas, layers, Arm3D.Rect(x: job.rect[0], y: job.rect[1], w: job.rect[2], h: job.rect[3]),
                                    size: job.size.map { ($0[0], $0[1]) }, blurBy: job.blur ?? 0)
        try #require(picture.pixels.count == job.pixels.count, "job \(i)")
        let differ = stride(from: 0, to: job.pixels.count, by: 4).filter { picture.pixels[$0..<$0 + 4] != job.pixels[$0..<$0 + 4] }.count
        if differ > 0 {
            let most = zip(picture.pixels, job.pixels).map { abs(Int($0) - Int($1)) }.max() ?? 0
            wrong.append("job \(i): \(differ) pixels differ, by up to \(most)")
        }
    }
    #expect(wrong.isEmpty, "\(wrong)")
}

@Test func aBlurIsAsWideAsSkiaMakesItOfItsDeviationAsAFloat() {
    // 1.329807600338109 as a double makes boxes 2 pixels wide (2, 2, 3: 5 pixels in all); as the float Skia holds it, 3
    // (3, 3, 3: 7).
    let (w, h) = (15, 15)
    var px = [UInt8](repeating: 0, count: w * h * 4)
    px[(7 * w + 7) * 4 + 3] = 255
    Arm3D.Canvas.blur(&px, width: w, height: h, deviation: 1.329807600338109)
    func reached(_ at: (Int) -> Int) -> Int { (0..<15).filter { px[at($0) * 4 + 3] > 0 }.count }
    #expect(reached { 7 * w + $0 } == 7 && reached { $0 * w + 7 } == 7)
}

@Test func aBlurTheWebDoesNotTakeOrSkiaTakesAnotherWayLeavesALayerUnblurred() throws {
    let oracle = try canvasOracle()
    let (width, height) = (oracle.atlas.width, oracle.atlas.height)
    let atlas = Arm3D.AtlasPixels(pixels: [UInt8](RigAtlasPixels.premultiply(oracle.atlas.rgba)), width: width, height: height)
    let layer = Arm3D.SourceLayer(x: 2, y: 2, w: 10, h: 8, atlas: SIMD4(3, 4, 10, 8))
    let rect = Arm3D.Rect(x: 0, y: 0, w: 14, h: 12)
    let plain = Arm3D.compose(atlas, [layer], rect, size: nil, blurBy: 0).pixels
    for blur in [Double.nan, .infinity, 500.5] { #expect(Arm3D.compose(atlas, [layer], rect, size: nil, blurBy: blur).pixels == plain, "\(blur)") }
    #expect(Arm3D.compose(atlas, [layer], rect, size: nil, blurBy: 500).pixels != plain)
}

@Test func aLayerReadFromTheAtlasAsItCameHoldsAtItsBottomRow() {
    // Two rows of an atlas as it came, a third laid below it since; each pixel its row (green, 10 a row). A layer of the
    // two drawn twice as high reads past its second row; the web's picture ends there, so the sampler holds at it.
    let atlas = Arm3D.AtlasPixels(pixels: (0..<3).flatMap { y in (0..<4).flatMap { _ in [0, UInt8(10 * y), 0, 255] } }, width: 4, height: 3)
    let layer = Arm3D.SourceLayer(x: 0, y: 0, w: 4, h: 1, atlas: SIMD4(0, 1, 4, 1))
    func green(_ rows: Int) -> [UInt8] {
        var l = layer
        l.rows = rows
        let p = Arm3D.compose(atlas, [l], Arm3D.Rect(x: 0, y: 0, w: 4, h: 1), size: (4, 2), blurBy: 0).pixels
        return stride(from: 1, to: p.count, by: 4).map { p[$0] }
    }
    #expect(green(2) == [7, 7, 7, 7, 10, 10, 10, 10])
    // The whole atlas its own: the row below read.
    #expect(green(3) == [7, 7, 7, 7, 12, 12, 12, 12])
}
