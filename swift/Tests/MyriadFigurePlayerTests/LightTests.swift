import FigureJSONValue
import Foundation
import Metal
import Testing
@testable import MyriadFigurePlayer

// Her light against the conformance cases every port is held to (src/fixtures/lightConformance.json, docs/light.md),
// and her light atlas against the TypeScript player's, byte for byte.

private func conformance() throws -> JSONValue {
    let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../src/fixtures/lightConformance.json").standardizedFileURL
    return try JSONDecoder().decode(JSONValue.self, from: Data(contentsOf: url))
}

private func n(_ v: JSONValue) -> Double { v.finiteNumber ?? .nan }
private func v2(_ v: JSONValue) -> SIMD2<Double> { SIMD2(n(v.array[0]), n(v.array[1])) }
private func v3(_ v: JSONValue) -> SIMD3<Double> { SIMD3(n(v.array[0]), n(v.array[1]), n(v.array[2])) }
private func v4(_ v: JSONValue) -> SIMD4<Double> { SIMD4(n(v.array[0]), n(v.array[1]), n(v.array[2]), n(v.array[3])) }

private func same(_ got: RigFigureLight, _ want: JSONValue, _ what: String) {
    func close(_ g: Double, _ w: JSONValue, _ name: String) { #expect(abs(g - n(w)) < 1e-6, "\(what) \(name): \(g) want \(w)") }
    close(got.toward.x, want["towardX"], "towardX"); close(got.toward.y, want["towardY"], "towardY")
    let values: [(Double, String)] = [(got.keyStrength, "keyStrength"), (got.keyShadow, "keyShadow"), (got.keySpread, "keySpread"), (got.keyRound, "keyRound"),
                                      (got.keyCel, "keyCel"), (got.castStrength, "castStrength"), (got.castReach, "castReach"), (got.castRise, "castRise"),
                                      (got.castHair, "castHair"), (got.castHairReach, "castHairReach"), (got.rimStrength, "rimStrength"), (got.rimWidth, "rimWidth"),
                                      (got.rimWrap, "rimWrap"), (got.glowStrength, "glowStrength"), (got.glowRadius, "glowRadius"), (got.gradeAmount, "gradeAmount"),
                                      (got.bokeh, "bokeh"), (got.dust, "dust")]
    for (g, name) in values { close(g, want[name], name) }
    let colors: [(SIMD3<Double>, String)] = [(got.keyColor, "keyColor"), (got.keyShadowColor, "keyShadowColor"), (got.castHairColor, "castHairColor"),
                                             (got.rimColor, "rimColor"), (got.glowColor, "glowColor"), (got.gradeColor, "gradeColor"),
                                             (got.atmosphereColor, "atmosphereColor"), (got.atmosphereAccent, "atmosphereAccent")]
    for (g, name) in colors { for i in 0..<3 { close(g[i], want[name].array[i], name) } }
    #expect(Double(got.seed) == n(want["seed"]), "\(what) seed")
}

func lightSample(_ v: JSONValue) -> RigFigureLight.Sample {
    let s = v["surface"]
    let surface = s == .null ? nil : RigFigureLight.Surface(normal: v2(s["normal"]), height: n(s["height"]), ahead: s["ahead"].array.map(n),
                                                             hairAhead: s["hairAhead"] == .null ? nil : v2(s["hairAhead"]), about: s["about"] == .null ? nil : n(s["about"]),
                                                             aheadMost: s["aheadMost"] == .null ? nil : s["aheadMost"].array.map(n),
                                                             hairAheadMost: s["hairAheadMost"] == .null ? nil : v2(s["hairAheadMost"]))
    return .init(figure: v4(v["figure"]), place: v["place"] == .null ? SIMD2(0.5, 0.5) : v2(v["place"]), slope: v["slope"] == .null ? .zero : v2(v["slope"]),
                 surface: surface, toward: n(v["toward"]), near: n(v["near"]), far: n(v["far"]), wide: n(v["wide"]), behind: v4(v["behind"]))
}

@Test func herLightResolvesAndEasesAsEveryPortDoes() throws {
    let c = try conformance()
    #expect(!c["resolved"].array.isEmpty && !c["eased"].array.isEmpty)
    for case_ in c["resolved"].array { same(RigFigureLight.resolve(case_["light"]), case_["resolved"], try case_["light"].json()) }
    for case_ in c["eased"].array {
        var current = RigFigureLight.resolve(case_["from"])
        let target = RigFigureLight.resolve(case_["to"])
        for dt in case_["seconds"].array { current.ease(toward: target, seconds: n(dt)) }
        same(current, case_["after"], "\(try case_["from"].json()) → \(try case_["to"].json())")
    }
}

// rust/fixtures/light-presets.json is the TypeScript player's `FIGURE_LIGHT_PRESETS` (rust/scripts/light-presets.ts).
@Test func everyPresetIsTheTypeScriptPlayers() throws {
    let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../rust/fixtures/light-presets.json").standardizedFileURL
    let text = try String(contentsOf: url, encoding: .utf8), written = try JSONValue.parse(text).object
    #expect(Set(written.keys) == Set(RigFigureLight.Preset.allCases.map(\.rawValue)))
    let places = RigFigureLight.Preset.allCases.compactMap { text.range(of: "\n  \"\($0.rawValue)\": {")?.lowerBound }
    #expect(places.count == written.count && places == places.sorted(), "in the order they are written in")
    for preset in RigFigureLight.Preset.allCases {
        #expect(preset.light == written[preset.rawValue], "\(preset)")
        #expect(!RigFigureLight.resolve(preset.light).isOff, "\(preset)")
    }
}

@Test func herAtmosphereLiesWhereEveryPortHasIt() throws {
    let c = try conformance()
    #expect(!c["atmosphere"].array.isEmpty && !c["behind"].array.isEmpty)
    for case_ in c["atmosphere"].array {
        let got = RigFigureLight.atmosphere(seed: Int32(n(case_["seed"])), time: n(case_["time"]))
        for (spots, want) in [(got.bokeh, case_["bokeh"].array), (got.dust, case_["dust"].array)] {
            #expect(spots.count == want.count)
            for (g, w) in zip(spots, want) {
                for (value, name) in [(g.x, "x"), (g.y, "y"), (g.radius, "radius"), (g.alpha, "alpha"), (g.hue, "hue")] {
                    #expect(abs(value - n(w[name])) < 1e-6, "\(name): \(value) want \(w[name])")
                }
            }
        }
    }
    for case_ in c["behind"].array {
        let light = RigFigureLight.resolve(case_["light"])
        let got = light.behind(RigFigureLight.atmosphere(seed: Int32(n(case_["seed"])), time: n(case_["time"])), x: n(case_["x"]), y: n(case_["y"]),
                               width: n(case_["width"]), height: n(case_["height"]))
        for i in 0..<4 { #expect(abs(got[i] - n(case_["behind"].array[i])) < 1e-6) }
    }
}

@Test func herPixelsAreLitAsEveryPortLightsThem() throws {
    let pixels = try conformance()["pixels"].array
    #expect(pixels.count > 100)
    for case_ in pixels {
        let got = RigFigureLight.resolve(case_["light"]).pixel(lightSample(case_["sample"]))
        let what = "\(try case_["light"].json()) \(try case_["sample"].json())"
        for i in 0..<4 { #expect(abs(got[i] - n(case_["lit"].array[i])) < 1e-6, "\(what)") }
    }
}

@Test func herLightAtlasIsTheTypeScriptPlayersToTheByte() throws {
    let o = try #require(try figureOracle()["lightAtlas"] as? [String: Any])
    let width = Int(oracleNumber(o["width"])), height = Int(oracleNumber(o["height"]))
    let pixelText = try #require(o["pixels"] as? String), wantText = try #require(o["out"] as? String)
    let pixels = [UInt8](try #require(Data(base64Encoded: pixelText))), want = [UInt8](try #require(Data(base64Encoded: wantText)))
    let layers = try nonEmpty(o["layers"] as? [Any]).map { item -> RigFigureLightAtlas.Layer in
        let l = try #require(item as? [String: Any])
        let rect = (l["atlas"] as? [String: Any]).map { SIMD4(oracleNumber($0["x"]), oracleNumber($0["y"]), oracleNumber($0["w"]), oracleNumber($0["h"])) }
        let role = try #require(l["role"] as? String)
        return .init(atlas: rect, role: role, depth: l["depth"].map(oracleNumber))
    }
    let got = RigFigureLightAtlas.make(pixels: pixels, width: width, height: height, layers: layers)
    #expect(stride(from: 3, to: want.count, by: 4).filter { want[$0] > 0 }.count > 1000)
    #expect(got.count == want.count)
    #expect(zip(got, want).filter { $0 != $1 }.count == 0)
}

@Test func herLightShaderLightsPixelsAsEveryPortDoes() throws {
    // RigLightShaders' `lit` on the GPU, each conformance pixel in its own thread.
    guard let device = MTLCreateSystemDefaultDevice() else {
        #expect(ProcessInfo.processInfo.environment["MYRIAD_REQUIRE_GPU"] == nil, "MYRIAD_REQUIRE_GPU is set but there is no Metal device")
        return
    }
    let cases = try conformance()["pixels"].array
    var reads = [Float](), uniforms = [Float]()
    for case_ in cases {
        let s = lightSample(case_["sample"]), g = s.surface
        let twelve = { (v: [Double]?) in (0..<12).map { i in v.map { i < $0.count ? $0[i] : 0 } ?? 0 } }
        let ahead = twelve(g?.ahead) + twelve(g?.aheadMost ?? g?.ahead), hair = g?.hairAhead ?? .zero, most = g?.hairAheadMost ?? hair
        let height = g?.height ?? 0
        let read: [Double] = [s.figure.x, s.figure.y, s.figure.z, s.figure.w, s.place.x, s.place.y, s.slope.x, s.slope.y,
                              g == nil ? 0 : 1, height, g?.about ?? height, s.toward, s.near, s.far, s.wide, 0,
                              g?.normal.x ?? 0, g?.normal.y ?? 0, hair.x, hair.y] + ahead + [s.behind.x, s.behind.y, s.behind.z, s.behind.w, most.x, most.y, 0, 0]
        reads += read.map { Float($0) }
        uniforms += RigFigureLight.resolve(case_["light"]).uniforms(width: 1000, height: 1400, surface: g != nil, time: 0)
    }
    let library = try device.makeLibrary(source: RigLightShaders.source, options: nil)
    let pipeline = try device.makeComputePipelineState(function: try #require(library.makeFunction(name: "lightConformance")))
    let queue = try #require(device.makeCommandQueue())
    let input = try #require(device.makeBuffer(bytes: reads, length: reads.count * 4))
    let constants = try #require(device.makeBuffer(bytes: uniforms, length: uniforms.count * 4))
    let output = try #require(device.makeBuffer(length: cases.count * 16, options: .storageModeShared))
    let command = try #require(queue.makeCommandBuffer()), encoder = try #require(command.makeComputeCommandEncoder())
    encoder.setComputePipelineState(pipeline)
    encoder.setBuffer(input, offset: 0, index: 0); encoder.setBuffer(constants, offset: 0, index: 1); encoder.setBuffer(output, offset: 0, index: 2)
    encoder.dispatchThreads(MTLSize(width: cases.count, height: 1, depth: 1), threadsPerThreadgroup: MTLSize(width: 1, height: 1, depth: 1))
    encoder.endEncoding(); command.commit(); command.waitUntilCompleted()
    let got = output.contents().bindMemory(to: Float.self, capacity: cases.count * 4)
    var worst = 0.0
    for (i, case_) in cases.enumerated() {
        for k in 0..<4 {
            let d = abs(Double(got[i * 4 + k]) - n(case_["lit"].array[k]))
            worst = max(worst, d)
            #expect(d <= 1.0 / 255, "case \(i) channel \(k): \(got[i * 4 + k]) want \(case_["lit"].array[k])")
        }
    }
    print("light shader: worst \(worst) over \(cases.count) pixels")
}

@Test func aLayerWhoseRectangleIsMissingAPartOrLiesOffTheAtlasIsPassedOver() {
    // As makeFigureLightAtlas does in doubles: NaN anywhere, or a rectangle off the atlas, draws nothing (and nothing traps).
    let pixels = [UInt8](repeating: 255, count: 16 * 16 * 4)
    let layer = { (a: SIMD4<Double>) in RigFigureLightAtlas.Layer(atlas: a, role: "body", depth: nil) }
    for a in [SIMD4(.nan, 0, 0.5, 0.5), SIMD4(0, .nan, 0.5, 0.5), SIMD4(0, 0, 0.5, .nan), SIMD4(1e300, 0, 0.5, 0.5), SIMD4(.infinity, 0, 0.5, 0.5), SIMD4(0, 0, 1e300, 1e300)] {
        let out = RigFigureLightAtlas.make(pixels: pixels, width: 16, height: 16, layers: [layer(a)])
        #expect(a.z == 1e300 ? out.contains { $0 != 0 } : out.allSatisfy { $0 == 0 }, "\(a)")
    }
    #expect(RigFigureLightAtlas.make(pixels: pixels, width: 16, height: 16, layers: [layer(SIMD4(0, 0, 0.5, 0.5))]).contains { $0 != 0 })
}

@Test func aSeedPastTwoToThe53IsClampedAsANumber() throws {
    // JSON's integers past 2^53 are numbers in TypeScript too: clamped to the largest seed, not taken as none.
    #expect(RigFigureLight.resolve(try JSONValue.parse(#"{"atmosphere":{"seed":100000000000000000000}}"#)).seed == Int32.max)
}

@Test func theAtlasIsReadAsTheTypeScriptPlayerReadsItForHowLargeItIsDrawn() {
    // atlasSampling.test.ts: Catmull-Rom only drawn larger, a LOD bias only drawn smaller than 2^−0.4, at most half a level.
    let plan = RigAtlasSampling.plan(magnification:)
    #expect(plan(2) == (1, 0) && plan(1.2) == (1, 0))
    for m in [1.05, 1, 0.8, pow(2, -0.4)] { #expect(plan(m) == (0, 0), "m \(m)") }
    #expect(plan(0.65).variant == 2 && abs(Double(plan(0.65).bias) + (log2(1 / 0.65) - 0.4)) < 1e-6)
    #expect(plan(0.53) == (2, -0.5) && plan(0.31) == (2, -0.5))
    for nonsense in [0, -1, Double.nan, .infinity] { #expect(plan(nonsense).bias == 0) }
    // atlasTexelsPerUnit: from the widest drawing.
    let layers: [(w: Double, atlasW: Double)] = [(0, 0), (10, 0.0101), (400, 0.4)]
    #expect(RigAtlasSampling.texelsPerUnit(layers: layers, atlasWidth: 2000) == 2)
    #expect(RigAtlasSampling.texelsPerUnit(layers: layers, atlasWidth: 1000) == 1)
    #expect(RigAtlasSampling.texelsPerUnit(layers: [], atlasWidth: 1000) == 1)
    #expect(RigAtlasSampling.texelsPerUnit(layers: layers, atlasWidth: 0) == 1)
    // A finer layer: from 1.9 times the rest's density, both ways; a level down, and little by little finer as it is drawn larger.
    let finer = { (across: Double, down: Double, texels: Double) in RigAtlasSampling.isFiner(width: 100, height: 50, atlasW: across * 100 / 1000, atlasH: down * 50 / 500, atlas: (1000, 500), texelsPerUnit: texels) }
    #expect([finer(1, 1, 1), finer(1.7, 1.7, 1), finer(2, 1, 1), finer(1, 2, 1), finer(2, 2, 1), finer(2, 2, 2)] == [false, false, false, false, true, false])
    #expect([finer(1.89, 1.89, 1), finer(1.91, 1.89, 1), finer(1.89, 1.91, 1), finer(1.91, 1.91, 1)] == [false, false, false, true])
    #expect(RigAtlasSampling.finerLevel(magnification: 1.2) == 1 && RigAtlasSampling.finerLevel(magnification: RigAtlasSampling.finerMixFrom) == 1)
    #expect(RigAtlasSampling.finerLevel(magnification: RigAtlasSampling.finerFullFrom) == 0 && RigAtlasSampling.finerLevel(magnification: 2) == 0)
    #expect(abs(RigAtlasSampling.finerLevel(magnification: 1.65) - 0.50415) < 1e-4)
}

@Test @MainActor func aPieceCutOutOfAFinerLayerHasLevels() throws {
    // createCutTexture: a cut piece's picture is as it always was; one of a finer layer has levels, of an even picture.
    guard let device = MTLCreateSystemDefaultDevice() else {
        #expect(ProcessInfo.processInfo.environment["MYRIAD_REQUIRE_GPU"] == nil, "MYRIAD_REQUIRE_GPU is set but there is no Metal device")
        return
    }
    let queue = try #require(device.makeCommandQueue())
    var pixels = [UInt8]()
    for i in 0..<15 {
        let alpha: UInt8 = i % 4 == 0 ? 128 : 255
        pixels += [UInt8(i * 17), 200, UInt8(255 - i * 17), alpha]
    }
    let image = RigContactRaster(width: 5, height: 3, pixels: pixels)
    let bytes = { (texture: MTLTexture, level: Int, width: Int, height: Int) in
        var read = [UInt8](repeating: 0, count: width * height * 4)
        read.withUnsafeMutableBytes { texture.getBytes($0.baseAddress!, bytesPerRow: width * 4, from: MTLRegionMake2D(0, 0, width, height), mipmapLevel: level) }
        return read
    }
    let own = [UInt8](RigAtlasPixels.premultiply(image.pixels))
    let plain = try RigSceneRenderer.cutTexture(image, finer: false, device: device, queue: queue)
    #expect(plain.texture.width == 5 && plain.texture.height == 3 && plain.texture.mipmapLevelCount == 1 && plain.uv == SIMD4(0, 0, 1, 1))
    #expect(bytes(plain.texture, 0, 5, 3) == own)
    let levelled = try RigSceneRenderer.cutTexture(image, finer: true, device: device, queue: queue)
    #expect(levelled.texture.width == 6 && levelled.texture.height == 4 && levelled.texture.mipmapLevelCount > 1 && levelled.uv == SIMD4(0, 0, 5.0 / 6, 3.0 / 4))
    let read = bytes(levelled.texture, 0, 6, 4)
    for y in 0..<4 { for x in 0..<6 { for c in 0..<4 {
        let want: UInt8 = x < 5 && y < 3 ? own[(y * 5 + x) * 4 + c] : 0
        #expect(read[(y * 6 + x) * 4 + c] == want, "\(x), \(y), \(c)")
    } } }
    // Each pixel a level down is the four it is made of, on average.
    let half = bytes(levelled.texture, 1, 3, 2)
    for y in 0..<2 { for x in 0..<3 { for c in 0..<4 {
        var sum = 0
        for v in 0..<2 { for u in 0..<2 {
            let at = (y * 2 + v) * 6 + x * 2 + u
            sum += Int(read[at * 4 + c])
        } }
        let got = Int(half[(y * 3 + x) * 4 + c])
        #expect(abs(got * 4 - sum) <= 4, "\(x), \(y), \(c)")
    } } }
}

@Test func aTargetTheReferenceWouldMakeIsFilledAndAnyOtherFitted() {
    for scale in [0.2, 0.6053, 0.6055, 1.0, 1.23, 1.6] {
        let w = Int((1133.25 * scale).rounded()), h = Int((1511 * scale).rounded())
        let v = RigSceneRenderer.fit(width: w, height: h, canvasWidth: 1133.25, canvasHeight: 1511)
        #expect(v.originX == 0 && v.originY == 0 && v.width == Double(w) && v.height == Double(h), "\(w)×\(h)")
    }
    let v = RigSceneRenderer.fit(width: 800, height: 800, canvasWidth: 1133.25, canvasHeight: 1511)
    #expect(v.height == 800 && abs(v.width - 800 * 1133.25 / 1511) < 1e-9 && abs(v.originX - (800 - v.width) / 2) < 1e-9 && v.originY == 0)
}

@Test func aTouchFindsTheCanvasWhereTheSceneDrawsIt() throws {
    let canvas = SIMD2(1133.25, 1511.0)
    // A view whose drawable the canvas fills: its corners are the canvas's, each axis at its own scale.
    let bounds = SIMD2(343.0, 457.5), size = (bounds * 2).rounded(.toNearestOrAwayFromZero)
    let corner = try #require(RigTouchPicking.aspectFitPoint(bounds - 1e-6, bounds: bounds, canvas: canvas, scale: 2))
    #expect(abs(corner.x - canvas.x) < 1e-3 && abs(corner.y - canvas.y) < 1e-3, "\(corner) \(size)")
    let origin = try #require(RigTouchPicking.aspectFitPoint(SIMD2(0, 0), bounds: bounds, canvas: canvas, scale: 2))
    #expect(origin == SIMD2(0, 0))
    // Any other is fitted whole and centred: its margin is not the canvas.
    #expect(RigTouchPicking.aspectFitPoint(SIMD2(1, 400), bounds: SIMD2(800, 800), canvas: canvas) == nil)
    let middle = try #require(RigTouchPicking.aspectFitPoint(SIMD2(400, 400), bounds: SIMD2(800, 800), canvas: canvas))
    #expect(abs(middle.x - canvas.x / 2) < 1e-9 && abs(middle.y - canvas.y / 2) < 1e-9)
}
