import CoreGraphics
import Foundation
import ImageIO
import Testing
@testable import MyriadFigurePlayer

/// A garment meshed along what is drawn, held to the TypeScript player (`rust/fixtures/garment-oracle.json`, written by
/// `rust/scripts/garment-oracle.ts`; the Rust port checks itself against the same file): each step on its own, whole
/// drawings, and the garments of the repository's packages as the TypeScript player binds them.
private let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
/// The oracle, its numbers read as doubles to the last bit (JSONSerialization's are not always).
private func garmentOracle() throws -> [String: Any] {
    func plain(_ v: JSONValue) -> Any {
        switch v {
        case .null: NSNull()
        case .bool(let b): b
        case .number(let n): NSNumber(value: n)
        case .integer(let i): NSNumber(value: Double(i)!)
        case .string(let s): s
        case .array(let a): a.map(plain)
        case .object(let o): o.mapValues(plain)
        }
    }
    let value = try JSONDecoder().decode(JSONValue.self, from: Data(contentsOf: repository.appending(path: "rust/fixtures/garment-oracle.json")))
    return try #require(plain(value) as? [String: Any])
}
private func numbers(_ value: Any?) throws -> [Double] { try #require(value as? [Any]).map { oracleNumber($0) } }
private func points(_ value: Any?) throws -> [SIMD2<Double>] { try #require(value as? [Any]).map { p in let p = p as! [Any]; return SIMD2(oracleNumber(p[0]),oracleNumber(p[1])) } }
private func pairs(_ value: Any?) throws -> [SIMD2<Float>] { let n = try numbers(value); return stride(from: 0,to: n.count,by: 2).map { SIMD2(Float(n[$0]),Float(n[$0 + 1])) } }
/// Each number's bits: the same number, not one near it.
private func bits(_ points: [SIMD2<Double>]) -> [UInt64] { points.flatMap { [$0.x.bitPattern,$0.y.bitPattern] } }
private func bits(_ points: [SIMD2<Float>]) -> [UInt32] { points.flatMap { [$0.x.bitPattern,$0.y.bitPattern] } }

/// A PNG's straight RGBA, as it is stored (8-bit RGBA, not premultiplied).
private func straight(_ png: Data) throws -> RigContactRaster {
    let source = try #require(CGImageSourceCreateWithData(png as CFData, nil)), image = try #require(CGImageSourceCreateImageAtIndex(source, 0, nil))
    try #require(image.bitsPerComponent == 8 && image.bitsPerPixel == 32 && image.alphaInfo == .last)
    let data = try #require(image.dataProvider?.data) as Data, w = image.width, h = image.height
    let pixels = (0..<h).flatMap { y in data[(y * image.bytesPerRow)..<(y * image.bytesPerRow + w * 4)] }
    return .init(width: w, height: h, pixels: pixels)
}

@Test func anAngleIsTheOneTheReferenceRuntimeMeasures() throws {
    let cases = try #require(garmentOracle()["atan2"] as? [[Any]])
    #expect(cases.count > 200)
    for c in cases {
        let y = oracleNumber(c[0]), x = oracleNumber(c[1]), angle = oracleNumber(c[2])
        #expect(RigGarmentOutline.jsAtan2(y, x).bitPattern == angle.bitPattern, "atan2(\(y), \(x)): \(RigGarmentOutline.jsAtan2(y, x)) for \(angle)")
    }
    // What a number in JSON cannot say: a zero's sign, and what is no number.
    #expect(RigGarmentOutline.jsAtan2(-0.0, 1).bitPattern == (-0.0).bitPattern)
    #expect(RigGarmentOutline.jsAtan2(0, -1) == .pi && RigGarmentOutline.jsAtan2(-0.0, -1) == -.pi)
    #expect(RigGarmentOutline.jsAtan2(1, .infinity) == 0 && RigGarmentOutline.jsAtan2(.infinity, -.infinity) == 3 * .pi / 4)
    #expect(RigGarmentOutline.jsAtan2(.nan, 1).isNaN && RigGarmentOutline.jsAtan2(1, .nan).isNaN)
}

@Test func aLengthIsTheOneTheReferenceRuntimeMeasures() {
    // `Math.hypot` as V8 computes it (read off node), where a correctly rounded one is a last place off.
    let cases: [(Double, Double, Double)] = [(38.1887309488307, 12.753451286971085, 40.26201300495698), (4.692979338711744, 1.4173738261003155, 4.902346747884074),
                                             (38.1140041228971, 0.10530266755553463, 38.11414958951611), (45.07137288057418, 1.5294991516776768, 45.09731722613598)]
    for (a, b, length) in cases { #expect(RigGarmentOutline.jsHypot(a, b) == length && RigGarmentOutline.jsHypot(-b, a) == length, "\(a), \(b)") }
    #expect(RigGarmentOutline.jsHypot(0, 0) == 0 && RigGarmentOutline.jsHypot(.infinity, .nan) == .infinity && RigGarmentOutline.jsHypot(1, .nan).isNaN)
}

@Test func eachPixelIsAsFarFromTheDrawingAsTheTypeScriptPlayerFindsIt() throws {
    let c = try #require(garmentOracle()["chamfer"] as? [String: Any])
    let w = Int(oracleNumber(c["width"])), h = Int(oracleNumber(c["height"])), mask = try numbers(c["mask"]).map { UInt8($0) }
    for (edgeSeeds, expected) in [(false, "inside"), (true, "edged")] {
        #expect(RigGarmentOutline.chamfer(mask, w, h, edgeSeeds: edgeSeeds) == (try numbers(c[expected]).map { Float($0) }), "\(edgeSeeds)")
    }
    // Off the layer nothing is deep; past its edge by more than a hair the drawing is infinitely far.
    let depth = RigGarmentOutline.chamfer(mask, w, h, edgeSeeds: true), from = RigGarmentOutline.chamfer(mask, w, h, edgeSeeds: false)
    #expect(RigGarmentOutline.sampleDepth(depth, w, h, -0.5, 3) == 0 && RigGarmentOutline.sampleDepth(depth, w, h, 3, Double(h)) == 0)
    #expect(RigGarmentOutline.sampleDepth(depth, w, h, 7.9, 8.2) == Double(depth[8 * w + 7]) && RigGarmentOutline.sampleDepth(depth, w, h, .nan, 1).isNaN)
    #expect(RigGarmentOutline.sampleFromSolid(from, w, h, Double(w), 3.5) == Double(from[3 * w + w - 1]))
    #expect(RigGarmentOutline.sampleFromSolid(from, w, h, -0.005, 3.5) == Double(from[3 * w]))
    #expect(RigGarmentOutline.sampleFromSolid(from, w, h, Double(w) + 0.02, 3.5) == .infinity && RigGarmentOutline.sampleFromSolid(from, w, h, 3.5, -0.02) == .infinity)
}

@Test func outlinesAreTracedAndSimplifiedAsTheTypeScriptPlayerDoes() throws {
    let oracle = try garmentOracle(), c = try #require(oracle["chamfer"] as? [String: Any]), loops = try #require(oracle["loops"] as? [String: Any])
    let w = Int(oracleNumber(c["width"])), h = Int(oracleNumber(c["height"])), mask = try numbers(c["mask"]).map { UInt8($0) }
    let traced = RigGarmentOutline.traceLoops(mask, w, h), expected = try #require(loops["traced"] as? [Any]).map(points)
    // Outlines and holes, and pixels that touch only at a corner each walked round on its own.
    #expect(expected.count > 20 && expected.contains { $0.count > 40 })
    #expect(traced == expected)
    for simplified in try #require(loops["simplified"] as? [[String: Any]]) {
        let tolerance = oracleNumber(simplified["tolerance"]), expected = try #require(simplified["loops"] as? [Any]).map(points)
        #expect(traced.map { RigGarmentOutline.simplifyClosed($0, tolerance: tolerance) } == expected, "\(tolerance)")
    }
    // Fewer than four points are kept as they are.
    #expect(RigGarmentOutline.simplifyClosed([SIMD2(0, 0), SIMD2(4, 0), SIMD2(0, 3)], tolerance: 10).count == 3)
}

@Test func anOutlineIsResampledToTheSamePointsToTheBit() throws {
    let cases = try #require(garmentOracle()["resampled"] as? [[String: Any]])
    var corners = 0, cutCloser = 0
    for c in cases {
        let polygon = try points(c["polygon"]), spacing = oracleNumber(c["spacing"]), tolerance = c["tolerance"].map { oracleNumber($0) } ?? .infinity
        let ours = RigGarmentOutline.resampleClosed(polygon, spacing: spacing, tolerance: tolerance)
        #expect(bits(ours) == bits(try points(c["points"])), "\(polygon.count) points every \(spacing) within \(tolerance)")
        corners += ours.filter { polygon.contains($0) }.count
        if tolerance.isFinite && ours.count > RigGarmentOutline.resampleClosed(polygon, spacing: spacing).count { cutCloser += 1 }
    }
    // (Corners kept on the outline, and pieces cut closer where it bends, are among them.)
    #expect(cases.count >= 20 && corners > 40 && cutCloser >= 3, "\(corners) \(cutCloser)")
    // Nothing to walk: no points.
    #expect(RigGarmentOutline.resampleClosed([], spacing: 5, tolerance: 1).isEmpty)
    #expect(RigGarmentOutline.resampleClosed([SIMD2(2, 2), SIMD2(2, 2), SIMD2(2, 2)], spacing: 5, tolerance: 1).isEmpty)
}

@Test func pointsAreJoinedIntoTheTrianglesTheTypeScriptPlayerJoinsThemInto() throws {
    // The same triangles in the same order, each from the same corner on: a garment's vertices are numbered as its
    // triangles first come to them.
    let d = try #require(garmentOracle()["delaunay"] as? [String: Any])
    let xs = try numbers(d["xs"]), ys = try numbers(d["ys"]), expected = try numbers(d["triangles"]).map { Int($0) }
    #expect(xs.count > 100 && expected.count > 600)
    #expect(RigGarmentMesh.delaunay(xs, ys) == expected)
    // A square lattice: twice as many triangles as cells, none overlapping.
    let lattice = (0...4).flatMap { y in (0...4).map { x in SIMD2(Double(x) * 10, Double(y) * 10) } }
    let triangles = RigGarmentMesh.delaunay(lattice.map(\.x), lattice.map(\.y))
    let area = stride(from: 0, to: triangles.count, by: 3).reduce(0.0) { sum, t in
        let a = lattice[triangles[t]], b = lattice[triangles[t + 1]], c = lattice[triangles[t + 2]]
        return sum + abs((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)) / 2
    }
    #expect(triangles.count / 3 == 32 && abs(area - 1600) < 1e-6)
}

@Test func aDrawingIsMeshedIntoTheVerticesAndTrianglesTheTypeScriptPlayerMeshesItInto() throws {
    let cases = try #require(garmentOracle()["meshes"] as? [[String: Any]])
    var meshed = 0, ringed = 0, plain = 0
    for c in cases {
        let name = try #require(c["name"] as? String), given = try #require(c["options"] as? [String: Any]), rect = try numbers(c["rect"])
        var options = RigGarmentMesh.Options(cell: oracleNumber(given["cell"]))
        if let edge = given["edge"] { options.edge = oracleNumber(edge) }
        if let alpha = given["alpha"] { options.alpha = oracleNumber(alpha) }
        if let margin = given["margin"] { options.margin = oracleNumber(margin) }
        if let ring = given["strokeRing"] as? Bool { options.strokeRing = ring }
        let text = try #require(c["png"] as? String), png = try #require(Data(base64Encoded: text))
        let ours = RigGarmentMesh.build(try straight(png), rect: (rect[0], rect[1], rect[2], rect[3]), options: options)
        guard let expected = c["mesh"] as? [String: Any] else { #expect(ours == nil, "\(name)"); continue }
        let mesh = try #require(ours, "\(name): no mesh")
        #expect(mesh.drawn == Int(oracleNumber(expected["drawn"])) && mesh.uncovered == Int(oracleNumber(expected["uncovered"])), "\(name)")
        #expect(mesh.stroke.bitPattern == oracleNumber(expected["stroke"]).bitPattern, "\(name): second ring \(mesh.stroke) in")
        #expect(mesh.indices == (try numbers(expected["indices"]).map { UInt16($0) }), "\(name): triangles")
        // To the bit: a Float32 is its own number in JSON.
        #expect(bits(mesh.local) == bits(try pairs(expected["local"])), "\(name): over the layer")
        #expect(bits(mesh.rest) == bits(try pairs(expected["rest"])), "\(name): on the canvas")
        meshed += 1; ringed += mesh.stroke > 0 ? 1 : 0; plain += mesh.stroke == 0 ? 1 : 0
    }
    #expect(meshed >= 14 && ringed >= 7 && plain >= 7 && cases.count >= meshed + 2, "\(meshed) \(ringed) \(plain)")
}

/// A package of the repository as the oracle gives it (one of its `figures`): its playback (`from`) as the oracle changed
/// it (`edit`, laid over its playback: `layers` by each layer's name), and its atlas, or the one the oracle painted.
private func garmentFigure(_ figure: [String: Any]) throws -> RigPreviewAsset {
    let dir: URL
    switch figure["from"] as? String {
    case "bake-figure": dir = repository.appending(path: "rust/fixtures/bake-figure")
    case "test-figure": dir = repository.appending(path: "src/fixtures/test-figure")
    default: throw FigureError.invalid("\(String(describing: figure["from"]))")
    }
    func merge(_ into: inout [String: Any], _ from: [String: Any]) {
        for (key, value) in from {
            if let value = value as? [String: Any], var inner = into[key] as? [String: Any] { merge(&inner, value); into[key] = inner } else { into[key] = value }
        }
    }
    let manifest = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: dir.appending(path: "manifest.json"))) as? [String: Any])
    var playback = try #require(manifest["anime25dPlayback"] as? [String: Any])
    for (key, change) in figure["edit"] as? [String: Any] ?? [:] {
        guard key == "layers" else { var inner = playback[key] as? [String: Any] ?? [:]; merge(&inner, try #require(change as? [String: Any])); playback[key] = inner; continue }
        var layers = try #require(playback["layers"] as? [[String: Any]])
        for (name, change) in try #require(change as? [String: Any]) {
            let at = try #require(layers.firstIndex { $0["name"] as? String == name }, "\(name)")
            merge(&layers[at], try #require(change as? [String: Any]))
        }
        playback["layers"] = layers
    }
    let atlas = try (figure["atlas"] as? String).map { try #require(Data(base64Encoded: $0)) } ?? Data(contentsOf: dir.appending(path: "atlas.png"))
    return try RigPreviewAsset(playbackData: JSONSerialization.data(withJSONObject: playback), atlasData: atlas)
}

@Test func aPackagesGarmentsAreBoundAsTheTypeScriptPlayerBindsThem() throws {
    // The TypeScript player on the packages in the repository. The test figure's top, repainted plain where it lies behind
    // her neck (hiddenCollar.ts), is left with one pixel at the layer's edge for a square of its own; as a skirt it is not
    // repainted, nor is the bake figure's top, which her neck does not reach. And packages changed: the bake figure
    // standing, her face's edges of no whole number, her top swaying; on a canvas of no whole width; the test figure's
    // skirt a faint veil on a rectangle of no whole numbers (its pixels as a canvas gives them back, which tell no drawn
    // line here); the bake figure's top swaying by a strand, which keeps its even cells alone.
    let figures = try #require(garmentOracle()["figures"] as? [[String: Any]])
    #expect(figures.map { $0["name"] as? String } == ["test-figure", "test-figure-skirt", "bake-figure", "bake-figure-standing", "bake-figure-wide", "test-figure-veil", "bake-figure-stranded"])
    for figure in figures {
        let name = try #require(figure["name"] as? String), bindings = try garmentFigure(figure).prepareSceneBindings(), geometry = bindings.geometry
        let garments = try #require(figure["garments"] as? [[String: Any]])
        #expect(garments.count == 1, "\(name)")
        for garment in garments {
            let layer = try #require(geometry.layers.first { $0.entry.source.name == garment["name"] as? String }, "\(name)")
            // Its vertices along its drawing and its even cells after them, to the bit; its triangles as drawn.
            #expect(bits(layer.rest) == bits(try pairs(garment["rest"])), "\(name): vertices")
            #expect(layer.indices == (try numbers(garment["indices"]).map { UInt16($0) }), "\(name): triangles")
            #expect((layer.hostIndices != nil) == (name != "bake-figure-stranded"), "\(name)")
            let host = try #require(bindings.hosts[layer.id]?.mesh)
            if let cells = layer.hostIndices {
                // Its even cells follow its vertices along its drawing, and are what rides it finds its place on.
                let drawn = layer.rest.count - layer.grid.rest.count
                #expect(drawn > 0 && Set(cells.map(Int.init)) == Set(drawn..<layer.rest.count) && cells == layer.grid.indices.map { $0 + UInt16(drawn) }, "\(name)")
                #expect(layer.indices.allSatisfy { Int($0) < drawn } && Array(layer.rest[drawn...]) == layer.grid.rest, "\(name)")
                #expect(host.indices == cells && host.ownTriangles, "\(name)")
            } else {
                #expect(layer.rest == layer.grid.rest && host.indices == layer.indices && !host.ownTriangles, "\(name)")
            }
        }
    }
}

@Test func aGarmentAlongItsDrawingIsTexturedWhereItLiesAndOneWithStrandsKeepsItsEvenCells() throws {
    // Each vertex along its drawing reads the atlas where its even cells would read it at that place on her canvas.
    let figures = try #require(garmentOracle()["figures"] as? [[String: Any]]), figure = try #require(figures.first { $0["name"] as? String == "bake-figure" })
    let top = try #require(try garmentFigure(figure).prepareSceneGeometry().layers.first { $0.entry.source.role == "topwear" })
    let s = top.entry.source, drawn = top.rest.count - top.grid.rest.count
    #expect(top.hostIndices != nil && drawn > 100)
    for v in 0..<drawn {
        let u = s.atlas.x + (Double(top.rest[v].x) - s.x) / s.w * s.atlas.w, w = s.atlas.y + (Double(top.rest[v].y) - s.y) / s.h * s.atlas.h
        #expect(abs(Double(top.atlasUvs[v].x) - u) < 1e-6 && abs(Double(top.atlasUvs[v].y) - w) < 1e-6, "vertex \(v)")
    }
    #expect(Array(top.atlasUvs[drawn...]) == top.grid.atlasUvs)
    // (`garmentBinding`: nothing is meshed along its drawing that sways by strands.)
    var stranded = figure
    stranded["edit"] = ["layers": ["topwear": ["strands": [["x": 450, "rootY": 520, "tipY": 1200]]]]]
    let kept = try #require(try garmentFigure(stranded).prepareSceneGeometry().layers.first { $0.entry.source.role == "topwear" })
    #expect(kept.hostIndices == nil && kept.rest == kept.grid.rest && kept.indices == kept.grid.indices)
}

@Test func aGarmentsPixelsAreReadAsACanvasGivesThemBack() {
    // Premultiplied in bytes, then read back straight: an opaque or clear pixel comes back as it was (clear as black), a
    // translucent one rounded twice.
    let image = RigContactRaster(width: 4, height: 1, pixels: [10, 200, 255, 255, 10, 200, 255, 0, 201, 3, 77, 128, 255, 254, 1, 3])
    #expect(RigGarmentMesh.asRead(image).pixels == [10, 200, 255, 255, 0, 0, 0, 0, 201, 4, 78, 128, 255, 255, 0, 3])
}

@Test func garmentsAreMeshedAlongTheirDrawingsWhileTheyStayWithinTheirVertices() {
    // Room for one more is room for `maxVertices` more, to the vertex: after 59 535 there is, after 59 536 not.
    var budget = RigGarmentMesh.Budget()
    #expect(9 * 6000 + 5535 + RigGarmentMesh.maxVertices == RigGarmentMesh.vertexBudget)
    for _ in 0..<9 { #expect(budget.hasRoom && budget.admit(6000, cells: 100)) }
    #expect(budget.admit(5535, cells: 100) && budget.hasRoom && budget.along == 59535)
    // A garment that does not fit a layer with its even cells keeps them alone, and is not counted.
    #expect(!budget.admit(65536 - 100, cells: 100) && budget.along == 59535)
    #expect(budget.admit(1, cells: 100) && !budget.hasRoom && budget.along == 59536)
    var one = RigGarmentMesh.Budget()
    #expect(one.admit(65535 - 7, cells: 7) && !one.admit(0, cells: 65536))
}
