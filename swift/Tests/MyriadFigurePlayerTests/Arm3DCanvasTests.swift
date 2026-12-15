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

/// `coverage` under `filter = blur()` as Chromium itself fills and blurs (`rust/scripts/coverage-oracle.ts`,
/// `rust/fixtures/coverage-oracle.json`): outlines on whole pixels (so filled alike), inside the grid and past its edges,
/// a hole, scaled, odd and even boxes, a blur too small to run, and none.
private struct CoverageOracle: Decodable {
    struct Case: Decodable { let w: Int, h: Int, scale: Double, blur: Double, rings: [[[Double]]], alpha: [UInt8] }
    let cases: [Case]
}

@Test func outlinesAreSoftenedAsChromiumBlursAFilledPathToTheBit() throws {
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
    let oracle = try JSONDecoder().decode(CoverageOracle.self, from: Data(contentsOf: repository.appending(path: "rust/fixtures/coverage-oracle.json")))
    #expect(oracle.cases.count == 8)
    var wrong: [String] = []
    for (i, c) in oracle.cases.enumerated() {
        let rings = c.rings.map { $0.map { Arm3D.P2($0[0], $0[1]) } }
        let got = Arm3D.coverage(rings, c.w, c.h, c.scale, c.blur).map { UInt8(($0 * 255).rounded()) }
        try #require(got.count == c.alpha.count, "case \(i)")
        let differ = zip(got, c.alpha).filter { $0 != $1 }.count
        if differ > 0 { wrong.append("case \(i): \(differ) pixels differ, by up to \(zip(got, c.alpha).map { abs(Int($0) - Int($1)) }.max() ?? 0)") }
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

@Test func aLayerReadPastTheAtlassLastRowHoldsAtIt() {
    // Two rows of an atlas, each pixel its row (green, 10 a row). A layer of its second row drawn twice as high reads
    // past it; the picture ends there, so the sampler holds at it.
    let atlas = Arm3D.AtlasPixels(pixels: (0..<2).flatMap { y in (0..<4).flatMap { _ in [0, UInt8(10 * y), 0, 255] } }, width: 4, height: 2)
    let layer = Arm3D.SourceLayer(x: 0, y: 0, w: 4, h: 1, atlas: SIMD4(0, 1, 4, 1))
    let p = Arm3D.compose(atlas, [layer], Arm3D.Rect(x: 0, y: 0, w: 4, h: 1), size: (4, 2), blurBy: 0).pixels
    #expect(stride(from: 1, to: p.count, by: 4).map { p[$0] } == [7, 7, 7, 7, 10, 10, 10, 10])
}

@Test func aBlurOfWhereALayerIsDrawnIsTheBlurOfAllOfIt() {
    // Only `within` taken into the sums, the rest clear: the same bytes as the whole, at its edges too.
    var seed: UInt64 = 7
    func next() -> Int { seed = seed &* 6364136223846793005 &+ 1442695040888963407; return Int(seed >> 33) }
    let (w, h) = (23, 17)
    for (x0, y0, x1, y1, deviation) in [(0, 0, 5, 4, 1.7), (18, 12, 23, 17, 2.0), (6, 3, 14, 11, 3.5), (0, 8, 23, 9, 0.9), (2, 2, 3, 3, 5.5)] {
        var px = [UInt8](repeating: 0, count: w * h * 4)
        for y in y0..<y1 { for x in x0..<x1 { for c in 0..<4 { px[(y * w + x) * 4 + c] = UInt8(next() % 256) } } }
        var whole = px, part = px
        Arm3D.Canvas.blur(&whole, width: w, height: h, deviation: deviation)
        let (a0, b0, a1, b1) = Arm3D.Canvas.blur(&part, width: w, height: h, deviation: deviation, within: (x0, y0, x1, y1))
        #expect(part == whole, "\((x0, y0, x1, y1)) σ \(deviation)")
        // Nothing past where it says it may be other than clear.
        for y in 0..<h { for x in 0..<w where !(x >= a0 && x < a1 && y >= b0 && y < b1) { #expect(whole[(y * w + x) * 4 ..< (y * w + x) * 4 + 4].allSatisfy { $0 == 0 }) } }
    }
}
