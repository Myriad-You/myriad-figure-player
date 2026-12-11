import Foundation
import Testing
@testable import MyriadFigurePlayer

// Reference values from the TypeScript player's own runtime (rust/scripts/figure-oracle.ts writes
// rust/fixtures/figure-oracle.json; the Rust port checks itself against the same file).

func figureOracle() throws -> [String: Any] {
    let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../rust/fixtures/figure-oracle.json").standardizedFileURL
    return try #require(try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
}

/// A number of the oracle's; null (a NaN written out) is NaN.
func oracleNumber(_ value: Any?) -> Double { (value as? NSNumber)?.doubleValue ?? .nan }

@Test func blinksKeepTheTypeScriptClock() throws {
    let oracle = try figureOracle()
    for case let c as [Any] in try nonEmpty(oracle["blinkInterval"] as? [Any]) {
        let eyes = RigBlinkMotion.Eyes(eyeOpenL: oracleNumber(c[1]), eyeOpenR: oracleNumber(c[2]), eyeWide: oracleNumber(c[3]))
        let got = RigBlinkMotion.interval(draw: oracleNumber(c[0]), eyes: eyes)
        #expect(abs(got - oracleNumber(c[4])) < 1e-9, "\(c): \(got)")
    }
    let blink = try #require(oracle["blink"] as? [String: Any])
    let draws = try #require(blink["draws"] as? [Double])
    var k = 0
    let random = { () -> Double in k += 1; return draws[(k - 1) % draws.count] }
    var motion = RigBlinkMotion(nextAtSeconds: 1.8)
    for case let frame as [Any] in try nonEmpty(blink["frames"] as? [Any]) {
        let f = frame.map(oracleNumber)
        var eyes = RigBlinkMotion.Eyes(eyeOpenL: f[2], eyeOpenR: f[2] * 0.95, eyeWide: f[3])
        motion.step(target: &eyes, time: f[0], elapsed: f[1], enabled: f[4] == 1, suppressed: f[5] == 1, random: random)
        #expect(abs(eyes.eyeOpenL - f[6]) < 1e-9 && abs(eyes.eyeOpenR - f[7]) < 1e-9, "\(frame)")
        #expect(abs(motion.activeSeconds - f[8]) < 1e-9 && abs(motion.nextAtSeconds - f[9]) < 1e-9, "\(frame)")
    }
}

/// A driver from the TypeScript driver's fields (`docs/driver.json` names them; this player keeps some under their
/// version 1 keys), the rest at rest.
func driverFromTS(_ fields: Any?) throws -> RigDriver {
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
    let manifest = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: repository.appending(path: "docs/driver.json"))) as? [String: Any])
    let numbers = try #require(manifest["numbers"] as? [[String: Any]])
    var d = RigDriver()
    for (name, value) in (fields as? [String: Any]) ?? [:] {
        let field = try #require(numbers.first { $0["name"] as? String == name }, "\(name)")
        let key = try #require(RigDriver.Key(rawValue: field["poseV1Key"] as? String ?? name), "\(name) is not a key here")
        d[keyPath: key.path] = oracleNumber(value)
    }
    return d
}

@Test func irisesReboundAsTheTypeScriptPlayerHasThem() throws {
    // irisRebound.ts: [dt, open, wide, gazeX, gazeY, suppressed, x, y, swell, highlightX, highlightY, highlightScale] a frame.
    var rebound = RigIrisRebound()
    for case let frame as [Any] in try nonEmpty(try figureOracle()["irisRebound"] as? [Any]) {
        let f = frame.map(oracleNumber)
        rebound.step(elapsed: f[0], eyeOpen: f[1], eyeWide: f[2], eyeX: f[3], eyeY: f[4], suppressed: f[5] == 1)
        let got = [rebound.x, rebound.y, rebound.swell, rebound.highlightX, rebound.highlightY, rebound.highlightScale]
        #expect(zip(got, f[6...]).allSatisfy { abs($0 - $1) < 1e-9 }, "\(frame): \(got)")
    }
}

@Test func aStickerFaceHasHerEyesAsTheTypeScriptPlayerHasIt() {
    // basicDriving.ts:186: [aimed at, drawn now, has her eyes]; each a few of her keys, the rest 0.
    typealias Keys = [WritableKeyPath<RigDriver,Double>: Double]
    func driver(_ keys: Keys) -> RigDriver { var d = RigDriver(); for (k, v) in keys { d[keyPath: k] = v }; return d }
    let cases: [(Keys, Keys, Bool, String)] = [
        ([:], [:], false, "none"),
        ([\.maniac: 0.04], [:], true, "aimed past STICKER_EYES"),
        ([\.silly: 0.03], [:], false, "aimed at STICKER_EYES, not past it"),
        ([\.lovestruck: 0.0305], [:], true, "aimed just past it"),
        ([\.lovestruck: 0.0305, \.eyeDizzy: 0.02], [:], false, "blocked under it by a special eye aimed at (0.0305 × 0.98)"),
        ([\.silly: 0.0305, \.eyeSqueeze: -1], [:], true, "a special eye below 0 blocks nothing"),
        ([\.maniac: 2, \.eyeCry: 0.5], [:], true, "a special eye aimed at has them itself"),
        ([\.eyeSqueeze: 0.04], [:], true, "squeezed eyes aimed at"),
        ([\.maniac: -1, \.silly: .infinity, \.lovestruck: .nan], [:], false, "a face below 0 or not finite as aimed is none"),
        ([:], [\.lovestruck: 0.04], true, "drawn"),
        ([\.eyeDizzy: 0.02], [\.silly: 0.0305], true, "drawn, not blocked by a special eye aimed at"),
        ([:], [\.eyeCry: 0.04], true, "crying drawn"),
        ([:], [\.maniac: 0.03], false, "drawn at STICKER_EYES"),
        ([\.maniac: 1], [\.silly: .nan], false, "a NaN drawn leaves them NaN"),
        ([\.eyeDizzy: .nan], [\.maniac: 1], false, "a NaN special eye aimed at leaves them NaN"),
        ([:], [\.maniac: .infinity], true, "drawn past every bound"),
    ]
    for (aimed, drawn, has, note) in cases {
        #expect(RigIrisRebound.stickerHasEyes(current: driver(drawn), working: driver(aimed)) == has, "\(note)")
    }
}

@Test func eyesDeformAsTheTypeScriptPlayerHasThem() throws {
    // layerDeformation.ts's deformAnime25DEyeFeaturePoint under a range of expressions and rebounds.
    let o = try #require(try figureOracle()["eyePoints"] as? [String: Any])
    let e = try #require(o["eye"] as? [String: Any])
    let eye = RigEyeAnchor(x0: oracleNumber(e["x0"]), y0: oracleNumber(e["y0"]), x1: oracleNumber(e["x1"]), y1: oracleNumber(e["y1"]), icx: oracleNumber(e["icx"]), icy: oracleNumber(e["icy"]), closeY: oracleNumber(e["closeY"]))
    let faceScale = oracleNumber(o["faceScale"])
    var layers = [String: RigFeatureLayer]()
    for case let l as [String: Any] in try nonEmpty(o["layers"] as? [Any]) {
        let name = try #require(l["name"] as? String)
        let role = try #require(l["role"] as? String)
        layers[name] = RigFeatureLayer(role: role, fade: l["fade"] as? String, side: l["side"] as? String,
                                       x: oracleNumber(l["x"]), y: oracleNumber(l["y"]), w: oracleNumber(l["w"]), h: oracleNumber(l["h"]), name: name)
    }
    let points = try #require(o["points"] as? [[Double]])
    var worst = 0.0
    for case let c as [String: Any] in try nonEmpty(o["cases"] as? [Any]) {
        let name = try #require(c["layer"] as? String)
        let layer = try #require(layers[name])
        let binding = try #require(RigFeatureDeformation.Binding(source: layer, eye: eye))
        let driver = try driverFromTS(c["expression"]).featureDriver
        let r = (c["iris"] as? [String: Any]) ?? [:]
        let n = { (k: String, or: Double) in r[k].map(oracleNumber) ?? or }
        let rebound = RigIrisReboundFrame(x: n("x", 1), y: n("y", 1), swell: n("swell", 0), highlightX: n("highlightX", 0), highlightY: n("highlightY", 0), highlightScale: n("highlightScale", 1))
        for (p, want) in zip(points, try #require(c["points"] as? [[Double]])) {
            let got = RigFeatureDeformation.deform(SIMD2(p[0], p[1]), binding: binding, faceScale: faceScale, driver: driver, irisRebound: rebound)
            worst = max(worst, abs(got.x - want[0]), abs(got.y - want[1]))
        }
        #expect(worst < 1e-9, "\(c["layer"] ?? "") \(c["expression"] ?? ""): \(worst)")
    }
}

@Test func drawnEyesTakeHersAndItsIrisIsMeshedAsTheTypeScriptPlayerHasThem() throws {
    // mouthRuntime.ts's opacity for each eye fade, and layerGrid.ts's iris grid.
    let oracle = try figureOracle()
    let o = try #require(oracle["eyeOpacity"] as? [String: Any])
    let fades = try #require(o["fades"] as? [[Any]])
    for case let c as [String: Any] in try nonEmpty(o["cases"] as? [Any]) {
        let driver = try driverFromTS(c["driver"]).mouthRuntimeDriver
        for (fade, want) in zip(fades, try #require(c["opacity"] as? [Double])) {
            let got = RigMouthRuntime.opacity(fade: fade[0] as? String, side: fade[1] as? String, driver: driver)
            #expect(abs(got - want) < 1e-9, "\(fade) under \(c["driver"] ?? ""): \(got) want \(want)")
        }
    }
    for case let c as [Double] in try nonEmpty(oracle["irisGrid"] as? [Any]) {
        let side = c[2] == 1 ? "\"L\"" : "null"
        let input = try JSONDecoder().decode(RigLayerMesh.Input.self, from: Data(#"""
            {"source": {"role": "irides", "group": "head", "phys": null, "fade": "eyeOpen", "side": \#(side), "x": 110, "y": 100, "w": \#(c[0]), "h": \#(c[1]),
                        "atlas": {"x": 0, "y": 0, "w": 0.5, "h": 0.5}, "strands": [], "name": "irides-L"},
             "canvasWidth": 300, "face": {"cx": 150, "x0": 90, "x1": 210, "y0": 60, "y1": 200}, "layerZ": 0}
            """#.utf8))
        let mesh = try RigLayerMesh(input)
        #expect(mesh.cols == Int(c[3]) && mesh.rows == Int(c[4]), "\(c): \(mesh.cols)×\(mesh.rows)")
    }
}

@Test func browsShowThroughHerHairAsTheTypeScriptPlayerHasThem() throws {
    // faceFrames.ts's browOverHair, eased by browOverHairShown: [time, browLift, browTilt, browTiltL, browTiltR, target, shown].
    var brows = RigBrowsOverHair()
    let frames = try #require(try figureOracle()["browOverHair"] as? [[Double]])
    #expect(!frames.isEmpty)
    for f in frames {
        let target = RigBrowsOverHair.target(try driverFromTS(["browLift": f[1], "browTilt": f[2], "browTiltL": f[3], "browTiltR": f[4]]))
        #expect(abs(target - f[5]) < 1e-9, "\(f): \(target)")
        let shown = brows.step(f[5], time: f[0])
        #expect(abs(shown - f[6]) < 1e-9, "\(f): \(shown)")
    }
}

/// An array the oracle holds, never empty: a fixture that changed shape fails rather than passing on nothing.
func nonEmpty(_ value: [Any]?, sourceLocation: SourceLocation = #_sourceLocation) throws -> [Any] {
    let array = try #require(value, sourceLocation: sourceLocation)
    try #require(!array.isEmpty, sourceLocation: sourceLocation)
    return array
}

@Test func herSceneHandsOnHowFarHerBrowsShowThroughHerHair() throws {
    // RigSceneMotion.present carries RigBrowsOverHair on: a second of brows raised, then two at rest.
    let asset = try RigPreviewAsset(playbackData: playback(sampleLayers), atlasData: png(width: 64, height: 64))
    var scene = try RigSceneMotion(bindings: try asset.prepareSceneBindings())
    var driver = RigDriver(), shown = [Double]()
    driver.brow = 0.8
    for i in 1...180 {
        if i == 61 { driver.brow = 0 }
        let time = Double(i) / 60, input = RigPhysicalMotion.Input(driver: driver, time: time)
        try scene.step(input, elapsed: 1.0 / 60)
        shown.append(try scene.present(physical: input, visible: .init(driver: driver, time: time, irisRebound: .init(), closedEyes: RigClosedEyePresentation(layers: scene.document.features))).browsOverHair)
    }
    #expect(abs(shown[59] - 0.45) < 1e-3, "raised: \(shown[59])")
    #expect(shown[60] > 0.4 && shown[179] < 0.05, "\(shown[60]) \(shown[179])")
}

@Test func herTemplesUnderHerSideLocksClearAsTheReferenceClearsThem() throws {
    func raster(_ v: [String: Any]) throws -> RigContactRaster {
        let text = try #require(v["pixels"] as? String)
        return .init(width: Int(oracleNumber(v["width"])), height: Int(oracleNumber(v["height"])), pixels: [UInt8](try #require(Data(base64Encoded: text))))
    }
    func bounds(_ v: Any?) throws -> RigLayerBounds {
        let b = try #require(v as? [String: Any])
        return .init(x: oracleNumber(b["x"]), y: oracleNumber(b["y"]), w: oracleNumber(b["w"]), h: oracleNumber(b["h"]), side: nil)
    }
    let cases = try #require(try figureOracle()["temples"] as? [[String: Any]])
    #expect(cases.count == 9)
    for (n, c) in cases.enumerated() {
        let covers = try #require(c["covers"] as? [[String: Any]]).map { (try bounds($0["layer"]), try raster($0)) }
        let l = try #require(c["eyeL"] as? [String: Any]), r = try #require(c["eyeR"] as? [String: Any])
        let eyeL = RigEyeAnchor(x0: oracleNumber(l["x0"]), y0: oracleNumber(l["y0"]), x1: 0, y1: 0, icx: 0, icy: 0, closeY: 0)
        let eyeR = RigEyeAnchor(x0: 0, y0: oracleNumber(r["y0"]), x1: oracleNumber(r["x1"]), y1: 0, icx: 0, icy: 0, closeY: 0)
        let got = RigHiddenMaterial.clearTemples(face: try bounds(c["face"]), image: try raster(try #require(c["image"] as? [String: Any])), covers: covers, eyeL: eyeL, eyeR: eyeR)
        let want = (c["out"] as? String).flatMap { Data(base64Encoded: $0) }.map { [UInt8]($0) }
        #expect(got?.pixels == want, "case \(n)")
    }
}
