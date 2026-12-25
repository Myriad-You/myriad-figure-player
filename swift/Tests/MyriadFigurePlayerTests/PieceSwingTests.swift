import Foundation
import Testing
@testable import MyriadFigurePlayer

/// A garment's pieces swinging each as what it is (`RigPieceSwing`), held to the TypeScript player
/// (`rust/fixtures/piece-oracle.json`, written by `rust/scripts/piece-oracle.ts`; the Rust port checks itself against the
/// same file): how a part is told its kind and material, pieces stepped frame by frame, and a figure that swings one.
private let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
/// How far a vertex may stand from where the TypeScript player put it, in canvas pixels: a few singles' last bits at
/// these sizes. (Here they come out to the bit; `sin`, `cos`, `tanh` and `pow` are the platform's, which may differ from
/// the reference runtime's in their last bit.)
private let place: Float = 1e-4

private func pieceOracle() throws -> [String: Any] {
    try #require(JSONSerialization.jsonObject(with: Data(contentsOf: repository.appending(path: "rust/fixtures/piece-oracle.json"))) as? [String: Any])
}
private func number(_ v: Any?) -> Double { (v as? NSNumber)?.doubleValue ?? .nan }
private func pairs(_ value: Any?) throws -> [SIMD2<Float>] {
    let n = try #require(value as? [Any]).map(number)
    return stride(from: 0, to: n.count, by: 2).map { SIMD2(Float(n[$0]), Float(n[$0 + 1])) }
}
/// A part as the oracle gives one: a version 1 part profile's.
private func part(_ given: Any) throws -> RigPlaybackDocument.Part {
    try JSONDecoder().decode(RigPlaybackDocument.Part.self, from: JSONSerialization.data(withJSONObject: given))
}
private func basePart() -> [String: Any] { ["name": "x", "layer": "topwear", "separate": true, "box": [0, 0, 100, 100], "anchor": [50, 0], "bone": "chest",
                                       "motion": "sway", "material": "", "stiffness": 0.3, "weight": 0.3] }

@Test func aPartIsToldItsKindAndItsMaterialAsTheTypeScriptPlayerTellsThem() throws {
    let oracle = try pieceOracle()
    let kinds = try #require(oracle["kinds"] as? [[String: Any]])
    #expect(kinds.count > 50)
    for c in kinds {
        var given = basePart(); given["motion"] = c["motion"]
        let names = try #require(c["names"] as? [String]), box = try #require(c["box"] as? [String: Any])
        let kind = RigPieceSwing.kind(of: try part(given), names: names, w: number(box["w"]), h: number(box["h"]))
        #expect(kind.rawValue == c["kind"] as? String, "\(names) \(String(describing: c["motion"]))")
    }
    let materials = try #require(oracle["materials"] as? [[String: Any]])
    #expect(materials.count > 500)
    for c in materials {
        var given = basePart()
        for field in ["material", "stiffness", "weight"] { given[field] = c[field] }
        let named = try #require(c["kind"] as? String)
        let ours = RigPieceSwing.material(of: try part(given), kind: try #require(RigPieceSwing.Kind(rawValue: named)))
        let theirs = try #require(c["out"] as? [String: Any])
        // The same arithmetic on the same doubles: the same numbers.
        for (name, value) in [("frequency", ours.frequency), ("damping", ours.damping), ("gravity", ours.gravity), ("bend", ours.bend), ("maxAngle", ours.maxAngle), ("air", ours.air), ("inertia", ours.inertia)] {
            #expect(value == number(theirs[name]), "\(String(describing: c["material"])) \(String(describing: c["kind"])) \(String(describing: c["stiffness"])): \(name)")
        }
    }
    for c in try #require(oracle["softLimit"] as? [[Any]]) {
        let turn = number(c[0]), limit = number(c[1]), ours = RigPieceSwing.softLimit(turn, limit)
        #expect(abs(ours - number(c[2])) <= 1e-15, "\(turn) \(limit)")
        #expect(abs(ours) <= limit || ours == turn)
    }
}

/// A layer as the oracle's run names it.
private func runLayer(_ run: [String: Any]) throws -> RigPlaybackDocument.Layer {
    var given: [String: Any] = ["group": "body", "x": 0, "y": 0, "w": 100, "h": 100, "z": 0, "depth": 1, "fade": NSNull(), "phys": NSNull(), "side": NSNull(),
                                "atlas": ["x": 0, "y": 0, "w": 1, "h": 1], "strands": [Any]()]
    for (key, value) in try #require(run["layer"] as? [String: Any]) where key != "piece" { given[key] = value }
    // (Its role as given: a garment's, or an earring's, none a name resolves otherwise.)
    var layer = try JSONDecoder().decode(RigPlaybackDocument.Layer.self, from: JSONSerialization.data(withJSONObject: given))
    layer.piece = (run["layer"] as? [String: Any])?["piece"] as? String
    return layer
}

@Test func aPieceSwingsStepByStepAsTheTypeScriptPlayerSwingsIt() throws {
    let oracle = try pieceOracle()
    var worst: Float = 0, compared = 0, swung = 0
    for run in try #require(oracle["runs"] as? [[String: Any]]) {
        let name = try #require(run["name"] as? String)
        let rest = try pairs(run["rest"]), indices = try #require(run["indices"] as? [Int]).map(UInt16.init)
        let profile = try run["parts"].map { try RigPlaybackDocument.PartProfile(source: "ai-vision", parts: try #require($0 as? [Any]).map(part)) }
        guard var physics = RigPieceSwing.forLayer(try runLayer(run), profile: profile, label: run["label"] as? String, rest: rest, indices: indices, face: (number(run["faceY1"]) - number(run["faceHeight"]), number(run["faceY1"]))) else {
            #expect(run["kind"] is NSNull, "\(name): swings in the TypeScript player")
            continue
        }
        #expect(physics.kind.rawValue == run["kind"] as? String, "\(name)")
        #expect(physics.material.maxAngle == number((run["material"] as? [String: Any])?["maxAngle"]), "\(name)")
        let samples = try #require(run["samples"] as? [[String: Any]])
        var next = 0
        for (index, step) in try #require(run["steps"] as? [[String: Any]]).enumerated() {
            let dx = number(step["dx"]), dy = number(step["dy"]), shear = number(step["shear"])
            var deformed = rest.map { SIMD2(Float(Double($0.x) + dx + shear * Double($0.y)), Float(Double($0.y) + dy)) }
            let transform = try #require(step["transform"] as? [Any]).map { Float(number($0)) }
            let moved = physics.apply(time: number(step["time"]), physics: try #require(step["physics"] as? Bool), wind: try #require(step["wind"] as? Bool), rest: rest, deformed: &deformed, transform: transform, loop: step["loop"].map(number) ?? 0)
            guard next < samples.count, samples[next]["step"] as? Int == index else { continue }
            let sample = samples[next]; next += 1
            #expect(moved == sample["moved"] as? Bool, "\(name) step \(index): moved")
            let theirs = try pairs(sample["deformed"])
            for v in deformed.indices {
                let error = max(abs(deformed[v].x - theirs[v].x), abs(deformed[v].y - theirs[v].y))
                worst = max(worst, error)
                #expect(error < place, "\(name) step \(index) vertex \(v): \(deformed[v]) for \(theirs[v])")
                if abs(theirs[v].x - rest[v].x - Float(dx)) > 1 { swung += 1 }
            }
            compared += 1
        }
        #expect(next == samples.count, "\(name): every sample reached")
    }
    // (It swings: many a vertex stood a pixel or more off where its garment carried it.)
    #expect(compared > 200 && swung > 1000, "\(compared) samples, \(swung) swung")
    print("worst place \(worst) px over \(compared) samples")
}

@Test func anEarringAndACharmSwingStepByStepAsTheTypeScriptPlayerSwingsThem() throws {
    let oracle = try pieceOracle()
    var worst = 0.0, compared = 0, swung = 0
    for run in try #require(oracle["hangs"] as? [[String: Any]]) {
        let name = try #require(run["name"] as? String), length = number(run["length"])
        let tuning = run["part"] is NSNull ? RigPartPhysics.pendulumDefault : RigPartPhysics.pendulumTuning(try part(try #require(run["part"])))
        var physics = RigEarwearPhysics(length: length, faceHeight: number(run["faceHeight"]), side: number(run["side"]), tuning: tuning, settles: try #require(run["settles"] as? Bool))
        let at = try #require(run["anchor"] as? [Any]).map(number), anchor = SIMD2(at[0], at[1])
        // Its foot, `length` below where it hangs.
        func foot(_ m: [Double]) -> SIMD2<Double> { SIMD2(m[0] * anchor.x + m[2] * (anchor.y + length) + m[4], m[1] * anchor.x + m[3] * (anchor.y + length) + m[5]) }
        for (index, step) in try #require(run["steps"] as? [[String: Any]]).enumerated() {
            let h = try #require(step["host"] as? [Any]).map { Float(number($0)) }
            var m: [Float] = [h[0], h[1], 0, h[2], h[3], 0, h[4], h[5], 1]
            physics.apply(anchor: anchor, matrix: &m, time: number(step["time"]), yaw: number(step["yaw"]), nod: number(step["nod"]), enabled: true)
            let ours = foot([0, 1, 3, 4, 6, 7].map { Double(m[$0]) }), theirs = foot(try #require(step["m"] as? [Any]).map(number))
            let error = max(abs(ours.x - theirs.x), abs(ours.y - theirs.y))
            worst = max(worst, error)
            #expect(error < Double(place), "\(name) step \(index): \(ours) for \(theirs)")
            compared += 1
            if abs(theirs.x - Double(h[0]) * anchor.x - Double(h[2]) * anchor.y - Double(h[4])) > 3 { swung += 1 }
        }
    }
    #expect(compared > 2000 && swung > 200, "\(compared) steps, \(swung) swung")
    print("worst foot \(worst) px over \(compared) steps")
}

@Test func aPieceWithItsPhysicsOffGoesAsItsGarmentCarriesIt() throws {
    let rest = (0...20).flatMap { i in [SIMD2<Float>(45, Float(i) * 10), SIMD2<Float>(55, Float(i) * 10)] }
    var given = basePart(); given["box"] = [40, 0, 60, 200]; given["motion"] = "dangle"; given["material"] = "silk"
    let p = try part(given)
    var physics = RigPieceSwing(kind: .rope, material: RigPieceSwing.material(of: p, kind: .rope), rest: rest, drawn: Array(rest.indices), anchor: SIMD2(50, 0), faceHeight: 300)
    for f in 0..<10 {
        var deformed = rest.map { SIMD2($0.x + Float(f) * 10, $0.y) }
        let carried = deformed
        #expect(!physics.apply(time: Double(f) / 30, physics: false, wind: false, rest: rest, deformed: &deformed, transform: [1, 0, 0, 0, 1, 0, 0, 0, 1], loop: 0))
        #expect(deformed == carried)
    }
}

/// The test figure as a package of version 9 whose top is the piece the oracle's figure made it (`playback`), as
/// rust/scripts/piece-oracle.ts makes it; `swinging` false leaves its part out.
private func pieceFigure(_ figure: [String: Any], swinging: Bool) throws -> RigSceneBindings {
    let dir = repository.appending(path: "src/fixtures/test-figure")
    let manifest = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: dir.appending(path: "manifest.json"))) as? [String: Any])
    var p = try #require(manifest["anime25dPlayback"] as? [String: Any])
    let given = try #require(figure["playback"] as? [String: Any])
    // Version 8's identity (rust/src/tests/tests.rs `as_eight`; the test figure has no pose corrections to rename), then 9.
    for gone in ["engine", "engineUrl", "license", "copyright"] { p[gone] = nil }
    p["kind"] = "myriad-figure"; p["version"] = 9
    p["credits"] = [["name": "Anime2.5DRig", "url": "https://github.com/852wa/Anime2.5DRig", "license": "MIT", "copyright": "Copyright (c) 2026 hakoniwa"]]
    var layers = try #require(p["layers"] as? [[String: Any]])
    let top = try #require(layers.firstIndex { $0["role"] as? String == "topwear" })
    layers[top]["role"] = given["role"]; layers[top]["piece"] = given["piece"]
    p["layers"] = layers; p["pieces"] = given["pieces"]
    if swinging { p["partProfile"] = given["partProfile"] }
    if let ground = given["groundY"] { var anchors = try #require(p["anchors"] as? [String: Any]); anchors["groundY"] = ground; p["anchors"] = anchors }
    let asset = try RigPreviewAsset(playbackData: JSONSerialization.data(withJSONObject: p), atlasData: Data(contentsOf: dir.appending(path: "atlas.png")))
    return try asset.prepareSceneBindings()
}

@Test func aFiguresPieceSwingsFromWhereHerBodyCarriesItEveryFrame() throws {
    // The oracle's figures (a collar told by its label, a skirt meshed along its drawing, a bow on her as she stands),
    // turning, leaning and rising in a breeze: each frame her top is where her garment carried it (as drawn without its
    // part) swung by its piece's physics at her physical time, with her physics and breeze, on its own screen. (The
    // oracle's frames of the TypeScript player are driven through its driving, which the Swift stage leaves to its host
    // (swift/README.md); the swing is held to the TypeScript player step by step above, and whole frames by the parity
    // renders.)
    let oracle = try pieceOracle()
    // (Only these three: the oracle's others, its skirt carried whole and its collars fading in, hold where a piece swings
    // at all, which the stage works out as the reference player does, by `localDynamic` and what is shown, and which this
    // test, swinging every frame, does not.)
    let figures = try #require(oracle["figures"] as? [[String: Any]]).filter { ["test-figure-collar", "test-figure-skirt", "test-figure-bow-standing"].contains($0["name"] as? String) }
    #expect(figures.count == 3)
    for figure in figures {
        let name = try #require(figure["name"] as? String)
        let swinging = try pieceFigure(figure, swinging: true), still = try pieceFigure(figure, swinging: false)
        let top = try #require(swinging.layers.firstIndex { $0.pieceSwing != nil }, "\(name)")
        let id = swinging.layers[top].id, g = try #require(swinging.geometry.layers.first { $0.id == id })
        #expect(still.layers.allSatisfy { $0.pieceSwing == nil })
        let kind = name == "test-figure-collar" ? RigPieceSwing.Kind.collar : name == "test-figure-skirt" ? .skirt : .bow
        #expect(swinging.layers[top].pieceSwing?.kind == kind, "\(name)")
        var physics = try #require(swinging.layers[top].pieceSwing)
        var a = try RigSceneMotion(bindings: swinging), b = try RigSceneMotion(bindings: still)
        var off: Float = 0
        for i in 1...90 {
            let time = Double(i) / 60, u = min(1, Double(i) / 30)
            var driver = RigDriver()
            driver.torsoTurn = 0.6 * u * u * (3 - 2 * u); driver.body = 0.4 * u; driver.idle = i <= 45; driver.hairWind = i > 45; driver.phys = i < 70 || i > 80
            var input = RigPhysicalMotion.Input(driver: driver, time: time)
            // (The breeze at its own rates, then in a loop.)
            input.loopSeconds = i > 65 ? 3.4 : 0
            try a.step(input, elapsed: 1.0 / 60); try b.step(input, elapsed: 1.0 / 60)
            // (Her visible clock a little ahead of her physical one: the swing goes by the physical.)
            let visible = RigVisibleMotion.Input(driver: driver, time: time + 0.25, irisRebound: RigIrisRebound(), closedEyes: RigClosedEyePresentation(layers: a.document.features))
            let swung = try #require(try a.present(physical: input, visible: visible).layers.first { $0.id == id })
            let carried = try #require(try b.present(physical: input, visible: visible).layers.first { $0.id == id })
            #expect(swung.transform == carried.transform)
            var expected = carried.positions
            physics.apply(time: time, physics: driver.phys, wind: driver.hairWind, rest: g.rest, deformed: &expected, transform: carried.transform, loop: input.loopSeconds)
            #expect(swung.positions == expected, "\(name) frame \(i)")
            off = max(off, zip(swung.positions, carried.positions).map { max(abs($0.x - $1.x), abs($0.y - $1.y)) }.max() ?? 0)
        }
        // (It swung.)
        #expect(off > 1, "\(name): \(off) px")
        print("\(name): swung up to \(off) px")
    }
}

@Test func aPieceIsToldItsKindByItsLabelInTheTable() throws {
    // The table's label of a piece whose id tells nothing: the first of that id.
    let figure = try #require(try pieceOracle()["figures"] as? [[String: Any]]).first { $0["name"] as? String == "test-figure-collar" }
    let bindings = try pieceFigure(try #require(figure), swinging: true)
    #expect(bindings.geometry.artwork.document.pieces?.first?.label == "Sailor collar")
    #expect(bindings.layers.compactMap(\.pieceSwing).map(\.kind) == [.collar])
}

@Test func aPartsChainsAreReadWithinTheirLimitsOnly() throws {
    func read(_ chains: Any) -> Bool { var given = basePart(); given["chains"] = chains; return (try? part(given))?.valid == true }
    func chains(_ count: Int, _ joints: Int) -> [Any] { Array(repeating: ["joints": (0..<joints).map { [$0, 16_384] }],count: count) }
    #expect(read(chains(1,2)) && read(chains(8,16)))
    let bad: [Any] = [NSNull(), [Any](), chains(9,2), chains(1,1), chains(1,17), [["joints": [[0,0],[0,16_385]]]], [["joints": [[0,0],[1]]]], [[[0,0],[1,1]]], [[String: Any]()]]
    for given in bad { #expect(!read(given),"\(given)") }
}
