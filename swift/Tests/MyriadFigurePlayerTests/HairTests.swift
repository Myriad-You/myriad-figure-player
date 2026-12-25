import Foundation
import Testing
@testable import MyriadFigurePlayer

/// A hair layer 360 wide from x 100, over a face from y 60 to 200 (140 tall), with one strand at x 110 (or one per
/// entry of `strandXs`).
private func hairMesh(role: String, tipY: Double, strandXs: [Double] = [110]) throws -> RigLayerMesh {
    let strands = strandXs.map { #"{"x": \#($0), "rootY": 60, "tipY": \#(tipY)}"# }.joined(separator: ",")
    return try RigLayerMesh(try JSONDecoder().decode(RigLayerMesh.Input.self, from: Data(#"""
        {"source": {"role": "\#(role)", "group": "head", "phys": "hair", "fade": null, "x": 100, "y": 50, "w": 360, "h": 250,
                    "atlas": {"x": 0, "y": 0, "w": 0.5, "h": 0.5}, "strands": [\#(strands)], "name": "\#(role)-1"},
         "canvasWidth": 600, "face": {"cx": 150, "x0": 90, "x1": 210, "y0": 60, "y1": 200}, "layerZ": 0}
        """#.utf8)))
}

/// Each vertex's weight as layerBinding.ts bindHair has it for one strand at x 110 (spacing 120, σ 72): its share of
/// the strand, stored as a Float, times `reach`, then times the strand's `amplitudeScale` (here its length ratio).
private func expectedWeights(_ mesh: RigLayerMesh, ratio: Double, sideLock: Bool) -> [Float] {
    mesh.rest.map { p in
        let w = exp(-pow((Double(p.x) - 110) / 72, 2))
        guard w > 1e-6 else { return sideLock ? 0 : Float(ratio) }
        let share = Double(Float(Double(Float(w)) / w))
        return Float(share * (sideLock ? min(1, w) : 1) * ratio)
    }
}

@Test func aFrontLockLongerThanHerFaceIsASideLockAndHairAwayFromItsStrandGoesWithHerHead() throws {
    // 200 long over a face 140 tall: a side lock (its length ratio 200/140 over 1).
    let side = try hairMesh(role: "front-hair", tipY: 260), ratio = 200.0 / 140
    let weights = try #require(side.strandWeights)
    #expect(weights == expectedWeights(side, ratio: ratio, sideLock: true))
    // Near its strand it swings in full; about a spacing away, a fraction; past the strand's reach, not at all.
    let far = try #require(side.rest.indices.first { Double(side.rest[$0].x) > 380 })
    #expect(Double(try #require(weights.max())) > 0.8 * ratio)
    #expect(weights[far] == 0)
    #expect(side.rest.indices.contains { Double(side.rest[$0].x) > 180 && Double(side.rest[$0].x) < 260 && weights[$0] > 0 && Double(weights[$0]) < ratio / 2 })
}

@Test func aShortFrontLockAndALongRearOneSwingWhole() throws {
    // 90 long: a bang, not a side lock; rear hair never is one. Every vertex swings with its strand in full.
    let bang = try hairMesh(role: "front-hair", tipY: 150), rear = try hairMesh(role: "back-hair", tipY: 260)
    #expect(try #require(bang.strandWeights) == expectedWeights(bang, ratio: max(0.5, 90.0 / 140), sideLock: false))
    #expect(try #require(rear.strandWeights) == expectedWeights(rear, ratio: 200.0 / 140, sideLock: false))
}

@Test func aFrontLayerHoldingTwoLongStrandsIsNoSideLock() throws {
    // Two strands 220 apart, both longer than her face: hair past the outer strand still swings with it in full.
    let mesh = try hairMesh(role: "front-hair", tipY: 260, strandXs: [110, 330]), ratio = Float(200.0 / 140)
    let weights = try #require(mesh.strandWeights)
    #expect(mesh.rest.indices.contains { mesh.rest[$0].x > 440 })
    for vertex in mesh.rest.indices { #expect(abs(weights[vertex * 2] + weights[vertex * 2 + 1] - ratio) < 1e-5) }
}

/// rearStrandCharacters' own cases (hairPhysics.test.ts) over a face 360 wide and 385 tall.
@Test func aPairOfTwinTailsSwingsLooserAndNothingElseDoes() {
    let strand = { (x: Double, rootY: Double) in RigHairPhysics.Strand(x: x,rootY: rootY,tipY: rootY + 300) }
    let tuned = { (strands: [RigHairPhysics.Strand]) in
        RigHairPhysics.rearStrandCharacters(strands,faceLeft: 350,faceRight: 710,faceTop: 215,faceBottom: 600).map { $0.map { [$0.frequencyScale, $0.dampingRatioScale] } }
    }
    let crown = [strand(366, 177), strand(492, 79), strand(876, 248)], tails = [strand(243, 444), strand(999, 420)]
    let tied: [Double]? = [0.85, 0.4]
    #expect(tuned([tails[0]] + crown + [tails[1]]) == [tied, nil, nil, nil, tied])
    // One side alone is a braid; rooted below the chin, hair spreading out; rooted too far apart, not a pair.
    #expect(tuned([tails[0]] + crown) == [nil, nil, nil, nil])
    #expect(tuned([strand(59, 841)] + crown + [strand(1086, 900)]) == [nil, nil, nil, nil, nil])
    #expect(tuned([strand(120, 380), strand(963, 588)]) == [nil, nil])
    // Its edges: beside the face, not on its edge; rooted below 0.3 of the face's height (330.5) and above the chin;
    // its pair within a quarter of the face's height (96.25).
    #expect(tuned([strand(349, 444), strand(711, 444)]) == [tied, tied])
    #expect(tuned([strand(350, 444), strand(999, 444)]) == [nil, nil])
    // A strand on either edge of her face is not beside it, so it is no tail, even with a tail on its own side to pair with.
    #expect(tuned([strand(243, 444), strand(350, 444), strand(710, 444)]) == [nil, nil, nil])
    #expect(tuned([strand(243, 331), strand(999, 331)]) == [tied, tied])
    #expect(tuned([strand(243, 330), strand(999, 330)]) == [nil, nil])
    #expect(tuned([strand(243, 330.5), strand(999, 330.5)]) == [nil, nil])
    #expect(tuned([strand(243, 599), strand(999, 599)]) == [tied, tied])
    #expect(tuned([strand(243, 600), strand(999, 600)]) == [nil, nil])
    #expect(tuned([strand(243, 444), strand(999, 540.25)]) == [tied, tied])
    #expect(tuned([strand(243, 444), strand(999, 541)]) == [nil, nil])
}

/// Bound into a layer: rear hair's twin tails carry their character into their springs; front hair beside her face keeps
/// its lock's own.
@Test func aRearLayersTwinTailsSwingLooserInItsSprings() throws {
    let mesh = { (role: String) throws -> RigLayerMesh in
        try RigLayerMesh(try JSONDecoder().decode(RigLayerMesh.Input.self, from: Data(#"""
            {"source": {"role": "\#(role)", "group": "head", "phys": "hair", "fade": null, "x": 0, "y": 0, "w": 600, "h": 400,
                        "atlas": {"x": 0, "y": 0, "w": 0.5, "h": 0.5}, "name": "\#(role)",
                        "strands": [{"x": 40, "rootY": 150, "tipY": 350}, {"x": 300, "rootY": 20, "tipY": 300}, {"x": 560, "rootY": 160, "tipY": 360}]},
             "canvasWidth": 600, "face": {"cx": 300, "x0": 200, "x1": 400, "y0": 60, "y1": 200}, "layerZ": 0}
            """#.utf8)))
    }
    let rear = try #require(try mesh("back-hair").springs).map { [$0.frequencyScale, $0.dampingRatioScale] }
    #expect(rear == [[0.85, 0.4], [nil, nil], [0.85, 0.4]])
    let front = try #require(try mesh("front-hair").springs).map { [$0.frequencyScale, $0.dampingRatioScale] }
    #expect(front == Array(repeating: [1, 1], count: 3))
}

/// Each layer of hair bound to its strands as the reference player binds it, to the bit (`rust/fixtures/hair-oracle.json`,
/// written by `rust/scripts/hair-oracle.ts` from layerBinding.ts `buildAnime25DLayerBinding`): its vertices, each vertex's
/// weight on each strand and how far along them it lies (`bindHair`); a front lock's hold at her hairline
/// (`sampleAnime25DHairlinePinWeights`, as layerGpuAssembly binds it: on a front lock only); and how far each vertex may be
/// moved back into shape (`bindHairSurface`'s `mobility`), and where it is put when swung inside out (`constrainHairSurface`). Its layers: a side lock, a lock of two strands, back hair of
/// five, back hair with a stray end among longer strands, with one just too long to be one, and short all over, three whose far hair lies past every strand's reach, and two whose hairline there is its nearest strand's root;
/// and one held at a rectangle about her hairline (`mode: 'rectangle'`), in its corners as along its sides; and one
/// under each held nowhere, with no pin at all.
@Test func hairIsBoundToItsStrandsToTheBitAsTheWebBindsIt() throws {
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
    let oracle = try JSONDecoder().decode(JSONValue.self, from: Data(contentsOf: repository.appending(path: "rust/fixtures/hair-oracle.json")))
    guard case .array(let shells) = oracle["shells"] else { Issue.record("no shells"); return }
    #expect(shells.map { $0["layers"].array.count } == [13, 2])
    var unheld: [String] = []
    func bits(_ v: JSONValue) -> [UInt32]? {
        guard case .array(let a) = v else { return nil }
        return a.map { $0.finiteNumber.map { Float($0).bitPattern } ?? UInt32.max }
    }
    func own(_ v: [Float]?) -> [UInt32]? { v?.map(\.bitPattern) }
    for oracleShell in shells {
        let profile = try JSONDecoder().decode(RigShellProfile.self, from: JSONEncoder().encode(oracleShell["shellProfile"]))
        let cases = oracleShell["layers"].array
        for c in cases {
            let layer = c["layer"], name = layer["name"].string ?? "?"
            let input: JSONValue = .object(["source": layer, "canvasWidth": .number(300), "face": oracle["face"], "layerZ": .number(0)])
            let mesh = try RigLayerMesh(try JSONDecoder().decode(RigLayerMesh.Input.self, from: JSONEncoder().encode(input)))
            #expect(own(mesh.rest.flatMap { [$0.x, $0.y] }) == bits(c["rest"]), "\(name): its vertices")
            #expect(own(mesh.strandWeights) == bits(c["weights"]), "\(name): weights")
            #expect(own(mesh.alongStrand) == bits(c["along"]), "\(name): along")
            let source = try JSONDecoder().decode(RigLayerMesh.Source.self, from: JSONEncoder().encode(layer))
            let pins = source.role == "front-hair"
                ? RigShell.pinWeights(rest: mesh.rest, strands: source.strands.map { .init(x: $0.x, rootY: $0.rootY) }, width: source.w, height: source.h, rows: mesh.rows, profile: profile)
                : nil
            #expect(own(pins) == bits(c["pins"]), "\(name): pins")
            // One held nowhere has no pin (not a pin of nothing, nor one holding all of it); every other front lock is
            // held, the oracle's pin being on.
            #expect(source.role == "front-hair" || c["pins"] == .null, "\(name): held only as a front lock")
            if source.role == "front-hair", c["pins"] == .null { unheld.append(name) }
            var surface = try RigHairSurface(rest: mesh.rest, indices: mesh.indices, along: try #require(mesh.alongStrand), pins: pins)
            #expect(own(surface.mobility) == bits(c["mobility"]), "\(name): mobility")
            func points(_ v: JSONValue) -> [SIMD2<Float>] { let n = v.array.map { Float($0.finiteNumber ?? .nan) }; return stride(from: 0, to: n.count, by: 2).map { SIMD2(n[$0], n[$0 + 1]) } }
            let settled = try surface.constrain(base: mesh.rest, candidate: points(c["swung"]))
            #expect(own(settled.flatMap { [$0.x, $0.y] }) == bits(c["settled"]), "\(name): turned back from inside out")
        }
        // And as her scene binds them, from a playback holding the oracle's layers over the oracle's face (the test
        // playback's, 300 wide), its shell the oracle's. A scene's playback must name its pin's mode and its torso:
        // a mode the oracle leaves unnamed is named as the web falls back to it, and the torso is the test playback's.
        guard case .object(var document) = try JSONDecoder().decode(JSONValue.self, from: try playback(cases.map { $0["layer"] })),
              case .object(var shell) = oracleShell["shellProfile"], case .object(var hair) = shell["hair"], case .object(var pin) = hair["hairlinePin"] else {
            Issue.record("no playback"); return
        }
        let made = JSONValue.object(document)
        #expect(made["anchors"]["face"] == oracle["face"] && made["pixelCanvas"]["width"] == .number(300))
        if pin["mode"] == nil { pin["mode"] = .string(profile.source == "anchor-derived" ? "strand-roots" : "rectangle") }
        hair["hairlinePin"] = .object(pin); shell["hair"] = .object(hair)
        shell["torso"] = made["shellProfile"]["torso"]; document["shellProfile"] = .object(shell)
        let asset = try RigPreviewAsset(playbackData: try JSONEncoder().encode(JSONValue.object(document)), atlasData: png(width: 64, height: 64))
        let bindings = try asset.prepareSceneBindings()
        for c in cases {
            let name = c["layer"]["name"].string ?? "?"
            let at = try #require(bindings.geometry.layers.firstIndex { $0.entry.source.name == name }, "\(name) is bound")
            let hair = try #require(bindings.layers[at].hair, "\(name) swings")
            #expect(own(hair.mesh.rest.flatMap { [$0.x, $0.y] }) == bits(c["rest"]), "\(name): her vertices")
            #expect(own(hair.mesh.strandWeights) == bits(c["weights"]) && own(hair.mesh.alongStrand) == bits(c["along"]), "\(name): her weights")
            #expect(own(hair.binding.secondary.input.hairlinePinWeights) == bits(c["pins"]), "\(name): her pins")
            #expect(own(hair.surface?.mobility) == bits(c["mobility"]), "\(name): her mobility")
        }
    }
    #expect(unheld == ["front-hair-8", "front-hair-9"])
}


/// The locks of hair-oracle.json swung as the TypeScript player swings them (`rust/fixtures/hair-motion-oracle.json`,
/// written by `rust/scripts/hair-motion-oracle.ts`): each shell's on a playback of its own, her head turned, nodded and
/// rolled and her body leaning, then held while her hair settles. Her scene is given what the TypeScript stage drew from
/// each frame (`carried`, and `followed` for her posture), so only her scene is held to it: each lock's vertices as
/// placed, at each sampled frame, to the bit.
@Test func locksOfHairSwingAndSettleAsTheTypeScriptPlayerSwingsThem() throws {
    try locksOfHairSwing(as: "rust/fixtures/hair-motion-oracle.json", wind: false)
}

/// The same with a breeze in her hair (`hairWind`) and her breath off (`torsoBreath`, `breathing`): the two are switches
/// of their own (`rust/fixtures/hair-wind-oracle.json`, `hair-motion-oracle.ts wind`).
@Test func aBreezeStirsHerHairWithoutHerBreathAsTheTypeScriptPlayerDoes() throws {
    try locksOfHairSwing(as: "rust/fixtures/hair-wind-oracle.json", wind: true)
}

/// The breeze to come round whole in a loop a recording asks for (`setLoop`; `rust/fixtures/hair-loop-oracle.json`,
/// `hair-motion-oracle.ts loop`).
@Test func aBreezeInALoopStirsHerHairAsTheTypeScriptPlayerDoes() throws {
    #expect(oracleNumber(try hairOracle("rust/fixtures/hair-loop-oracle.json")["loop"]) == 3.4)
    try locksOfHairSwing(as: "rust/fixtures/hair-loop-oracle.json", wind: true, cells: [1])
}

/// The back hair of a standing figure, drawn in finer cells than it swings by where its turn and nod are keyed, and in
/// those it swings by where they are computed (`rust/fixtures/hair-standing-oracle.json`, `hair-motion-oracle.ts standing`).
@Test func aStandingFiguresBackHairIsDrawnBetweenTheCellsItSwingsByAsTheTypeScriptPlayerDrawsIt() throws {
    // (Her bones may carry her a last place off the web's, all over her.)
    try locksOfHairSwing(as: "rust/fixtures/hair-standing-oracle.json", wind: false, cells: [3, 1], place: 1e-3)
    // As the web cuts them (hairBetween.test.ts): hair down to the floor no finer than its vertices allow, a bust's as it was.
    for (width, height, figure, keyed, wanted) in [(736.0, 636.0, true, true, [35, 35, 7]), (1400, 3800, true, true, [30, 84, 3]), (7, 636, true, true, [6, 15, 3]), (736, 636, false, true, [5, 5, 1]), (736, 636, true, false, [5, 5, 1])] {
        let source = RigLayerMesh.Source(role: "back-hair", group: "head", phys: "hair", fade: nil, x: 1373, y: 113, w: width, h: height, atlas: .init(x: 0, y: 0, w: 1, h: 1), strands: [])
        let mesh = try RigLayerMesh(.init(source: source, canvasWidth: 3440, face: .init(cx: 1760, x0: 1562, x1: 1962, y0: 222, y1: 703), layerZ: 0, figure: figure, hairKeyed: keyed))
        #expect([mesh.cols, mesh.rows, mesh.swingCells] == wanted)
    }
}

/// Back hair the package says is tied in tails (`tails`, docs/format.md §5.3.8), beside some that is as long and says
/// nothing: as above; at 20 frames a second, swinging further than by default; standing, in the finer cells; and without
/// her physics (`rust/fixtures/hair-tails-oracle.json`, `hair-motion-oracle.ts tails`).
@Test func hairTiedInTailsTrailsATurnAsTheTypeScriptPlayerHasIt() throws {
    let runs = try nonEmpty(try hairOracle("rust/fixtures/hair-tails-oracle.json")["runs"] as? [Any]).compactMap { $0 as? [String: Any] }
    try #require(runs.count == 4)
    let plays: [(physics: Bool, cells: Int, place: Float)] = [(true, 1, 0), (true, 1, 0), (true, 3, 1e-3), (false, 1, 0)]
    for (run, play) in zip(runs, plays) {
        #expect(try locksSwing(run, played: run, wind: false, physics: play.physics, cells: play.cells, place: play.place) > 20)
    }
}

/// The tails a layer of rear hair is tied in are read within their limits only, wherever they lie; on a layer they do
/// nothing for, all the same.
@Test func aLayersTailsAreReadWithinTheirLimitsOnly() throws {
    var document = try #require(JSONSerialization.jsonObject(with: playback(sampleLayers)) as? [String: Any])
    let layers = try #require(document["layers"] as? [[String: Any]])
    func read(_ tails: Any, _ role: String) -> Bool {
        document["layers"] = layers + [layers[0].merging(["name": "tied", "role": role, "tails": tails]) { $1 }]
        return (try? RigPlaybackDocument(data: JSONSerialization.data(withJSONObject: document))) != nil
    }
    let one: [String: Any] = ["tie": [50, 140], "tip": [50, 240], "width": 60]
    func with(_ key: String, _ value: Any) -> [Any] { [one.merging([key: value]) { $1 }] }
    let good: [Any] = [[one], Array(repeating: one,count: 8), with("tie",[-16_384,16_384]), [["tie": [50, 140], "tip": [51, 140], "width": 1] as [String: Any]], with("name","left")]
    let bad: [Any] = [
        NSNull(), [String: Any](), [Any](), Array(repeating: one,count: 9), [NSNull()], [[Any]()], [[String: Any]()],
        with("tie",[16_385,140]), with("tip",[50,-16_385]), with("width",16_385), with("tie",[NSNull(),140]), with("tie",[50]), with("tie",[50,140,0]),
        with("tip",["x": 50,"y": 240]), with("tip",[50,140]), with("tip",[50.9,140]), with("tip",[50,1e200]), with("width",1e200),
        [["tie": [0, 0], "tip": [0, 1e-200], "width": 60] as [String: Any]], [[[50, 140], [50, 240], 60] as [Any]], with("width",0), with("width",0.999), with("width",-60), with("width","60"), with("width",NSNull()),
    ]
    for role in ["back-hair","face"] {
        for tails in good { #expect(read(tails,role),"\(role): \(tails)") }
        for tails in bad { #expect(!read(tails,role),"\(role): \(tails)") }
    }
}

/// What no package may hold is not bent, and nothing is looked for without end.
@Test func aTailOfNoSizeOrBeyondMeasureIsLeftOut() throws {
    let rest = (0..<150).map { SIMD2<Float>(10 + Float($0 % 15) * 20,60 + Float($0 / 15) * 20) }
    let none: [RigPlaybackDocument.Tail] = [
        .init(tie: [0,0],tip: [0,1e-200],width: 60), .init(tie: [50,140],tip: [50,140],width: 60), .init(tie: [50,140],tip: [50,240],width: 5e-324),
        .init(tie: [50,140],tip: [50,240],width: .nan), .init(tie: [50,140],tip: [50,1e200],width: 60), .init(tie: [50,-1e200],tip: [50,240],width: 60),
        .init(tie: [1e200,140],tip: [1e200,240],width: 60),
    ]
    for tail in none { #expect(RigHairTails(rest: rest,given: [tail],between: nil) == nil,"\(tail)") }
    var wide = try #require(RigHairTails(rest: rest,given: [.init(tie: [50,140],tip: [50,240],width: 1e200)],between: nil))
    wide.step(turn: 0,elapsed: 0.1,swinging: true); wide.step(turn: 1,elapsed: 0.1,swinging: true)
    var bent = rest
    wide.bend(&bent,rest: rest,base: rest,amplitude: 1)
    #expect(bent.allSatisfy { $0.x.isFinite && $0.y.isFinite })
    // Of four vertices to read her turn by, two lie nowhere: it is left out.
    let torn: [SIMD2<Float>] = [SIMD2(50,200),SIMD2(60,220),SIMD2(.nan,0),SIMD2(.nan,0)]
    #expect(RigHairTails(rest: torn,given: [.init(tie: [50,140],tip: [50,240],width: 60)],between: nil) == nil)
}

private func locksOfHairSwing(as fixture: String, wind: Bool, cells: [Int] = [1, 1], place: Float = 0) throws {
    let oracle = try hairOracle(fixture)
    let runs = try nonEmpty(oracle["runs"] as? [Any]).compactMap { $0 as? [String: Any] }
    try #require(runs.count == cells.count)
    var moved: Float = 0
    for (run, cells) in zip(runs, cells) { moved = max(moved,try locksSwing(run, played: oracle, wind: wind, cells: cells, place: place)) }
    // Held to something: her hair swings tens of pixels.
    #expect(moved > 20, "\(moved)")
}

private func hairOracle(_ fixture: String) throws -> [String: Any] {
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
    return try #require(JSONSerialization.jsonObject(with: Data(contentsOf: repository.appending(path: fixture))) as? [String: Any])
}

/// Steps a run as recorded at `played`'s `dt` and `switches`, each lock held to within `place`: how far, at most, one goes
/// from where it rests.
private func locksSwing(_ run: [String: Any], played: [String: Any], wind: Bool, physics: Bool = true, cells: Int, place: Float) throws -> Float {
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
    let switches = try #require(played["switches"] as? [String: Any])
    #expect(switches["hairWind"] as? Bool == wind && switches["torsoBreath"] as? Bool == false && switches["physics"] as? Bool == physics)
    let dt = oracleNumber(played["dt"])
    var moved: Float = 0
    let atlas = try Data(contentsOf: repository.appending(path: "src/fixtures/test-figure/atlas.png"))
    let asset = try RigPreviewAsset(playbackData: JSONSerialization.data(withJSONObject: try #require(run["playback"])), atlasData: atlas)
    let bindings = try asset.prepareSceneBindings()
    #expect(bindings.layers.allSatisfy { ($0.hair?.mesh.swingCells ?? 1) == cells })
    var scene = try RigSceneMotion(bindings: bindings), posture = RigBodyPosture()
    let samples = try nonEmpty(run["samples"] as? [Any]).compactMap { $0 as? [String: Any] }
    var next = 0, time = 0.0
    for (index, drawn) in try nonEmpty(run["drivers"] as? [Any]).enumerated() {
        time += dt
        let numbers = try #require(drawn as? [String: Any])
        func driver(_ key: String) throws -> RigDriver {
            var d = try driverFromTS(numbers[key])
            d.idle = false; d.hairWind = wind; d.blink = false; d.breathing = false; d.talk = false; d.phys = physics
            return d
        }
        var input = posture.step(try driver("carried"), followed: try driver("followed"), scene: scene, time: time, elapsed: dt)
        input.loopSeconds = played["loop"].map { oracleNumber($0) } ?? 0
        try scene.step(input, elapsed: dt)
        let frame = try scene.present(physical: input, visible: .init(driver: input.driver, time: time, irisRebound: .init(), closedEyes: RigClosedEyePresentation(layers: scene.document.features)))
        guard next < samples.count, oracleNumber(samples[next]["frame"]) == Double(index) else { continue }
        for lock in try nonEmpty(samples[next]["layers"] as? [Any]).compactMap({ $0 as? [String: Any] }) {
            let name = try #require(lock["name"] as? String)
            let id = try #require(bindings.geometry.layers.first { $0.entry.source.name == name }?.id, "\(name)")
            let layer = try #require(frame.layers.first { $0.id == id }, "\(name) is drawn")
            #expect(layer.transform.isEmpty || layer.transform == [1, 0, 0, 0, 1, 0, 0, 0, 1], "\(name) has a transform")
            let placed = try nonEmpty(lock["placed"] as? [Any]).map { Float(oracleNumber($0)) }
            try #require(placed.count == 2 * layer.positions.count, "\(name): vertex count")
            let own = layer.positions.flatMap { [$0.x, $0.y] }
            #expect(place > 0 ? zip(own, placed).allSatisfy { abs($0 - $1) < place } : own.map(\.bitPattern) == placed.map(\.bitPattern), "frame \(index) \(name)")
            let rest = try #require(bindings.geometry.layers.first { $0.id == id }).rest.flatMap { [$0.x, $0.y] }
            for (a, b) in zip(rest, placed) { moved = max(moved, abs(a - b)) }
        }
        next += 1
    }
    #expect(next == samples.count, "every sample reached")
    return moved
}

/// writeHairHang (hairHang.ts), its numbers as the web works them out: a bust's side hair from her eyes at 200 down to
/// 900, where the canvas cuts it, her head rolled 0.4 on a body leaning 0.05.
@Test func hairHangsBackFromATiltAsTheWebHasIt() throws {
    let asset = try RigPreviewAsset(playbackData: try playback(sampleLayers),atlasData: png(width: 64,height: 64))
    var frame = try RigSceneMotion(bindings: try asset.prepareSceneBindings()).secondary
    frame.figure = nil; frame.headRoll = 0.4; frame.bodyRotationCosine = cos(0.05); frame.bodyRotationSine = sin(0.05)
    frame.neckPivotY = 350; frame.neckBottom = 360; frame.hairDrapeLength = 400; frame.bodyPivotY = 900; frame.bodyBendHeight = 540
    var hang = try #require(RigHairHang(lengthRatios: [0.6,1.1],frontHair: true,faceCenterY: 200,faceBottom: 300,bottomY: 900))
    hang.write(frame: frame)
    let web: [(y: Double, dx: Double, dy: Double)] = [
        (120,0,0),(200,0,0),(290,7.1720302691833435,2.5003733302413393),(455,33.97034579758201,9.245025598729288),
        (700,27.862733947381724,3.588529009045652),(900,23.774889260691666,0),(950,23.774889260691666,0)]
    for at in web {
        let by = hang.offset(y: at.y)
        #expect(abs(by.x - at.dx) < 1e-9 && abs(by.y - at.dy) < 1e-9,"\(at.y): \(by)")
    }
    // Standing, all of it on her chest.
    hang.write(frame: frame,bodyTilt: 0.05,standing: true)
    let standing: [(y: Double, dx: Double, dy: Double)] = [
        (290,7.0381005169954225,2.85570062950111),(455,33.481068331395306,11.776476087419756),(700,29.253500187733916,12.880598650370676),(950,28.914438062635405,12.93703817045056)]
    for at in standing {
        let by = hang.offset(y: at.y)
        #expect(abs(by.x - at.dx) < 1e-9 && abs(by.y - at.dy) < 1e-9,"standing \(at.y): \(by)")
    }
    // An upright head leaves it as drawn; bangs, and hair wholly above her eyes, go round with her head.
    frame.headRoll = 0; frame.bodyRotationCosine = 1; frame.bodyRotationSine = 0
    hang.write(frame: frame)
    #expect(hang.offset(y: 700) == .zero)
    #expect(RigHairHang(lengthRatios: [0.5],frontHair: true,faceCenterY: 200,faceBottom: 300,bottomY: 260) == nil)
    #expect(RigHairHang(lengthRatios: [2],frontHair: false,faceCenterY: 200,faceBottom: 300,bottomY: 180) == nil)
}
