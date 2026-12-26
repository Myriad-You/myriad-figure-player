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

/// The atlas, and over it `patches` (atlas pixels: x, y, w, h, and their colour).
private func atlasPNG(patches: [(rect: [Int], rgb: [UInt8])] = []) throws -> Data {
    let size = 64
    var rgba = [UInt8](repeating: 0, count: size * size * 4)
    func fill(_ r: [Double], _ c: [UInt8]) {
        for y in Int(r[1] * 64)..<Int((r[1] + r[3]) * 64) { for x in Int(r[0] * 64)..<Int((r[0] + r[2]) * 64) {
            rgba.replaceSubrange((y * size + x) * 4..<(y * size + x) * 4 + 4, with: c + [255])
        } }
    }
    fill([0, 0, 0.5, 0.5], [230, 180, 150])
    for r in regions { fill(r.rect, r.rgb) }
    for p in patches { fill(p.rect.map { Double($0) / 64 }, p.rgb) }
    let context = try #require(CGContext(data: &rgba, width: size, height: size, bitsPerComponent: 8, bytesPerRow: size * 4, space: CGColorSpaceCreateDeviceRGB(),
                                         bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
    let data = NSMutableData()
    let destination = try #require(CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil))
    CGImageDestinationAddImage(destination, try #require(context.makeImage()), nil)
    #expect(CGImageDestinationFinalize(destination))
    return data as Data
}

/// One of her body's layers, its pixels at `regions`' `name` (or `region`).
private func layer(_ name: String, _ role: String, side: String?, _ rect: [Double], region: [Double]? = nil, _ extra: [String: JSONValue] = [:]) -> JSONValue {
    let region = region ?? regions.first { $0.name == name }!.rect
    return .object(["name": .string(name), "role": .string(role), "group": .string("body"), "side": side.map(JSONValue.string) ?? .null, "fade": .null, "phys": .null,
                    "x": .number(rect[0]), "y": .number(rect[1]), "w": .number(rect[2]), "h": .number(rect[3]), "z": .number(0), "depth": .number(1),
                    "atlas": .object(["x": .number(region[0]), "y": .number(region[1]), "w": .number(region[2]), "h": .number(region[3])]), "strands": .array([])]
        .merging(extra) { $1 })
}

/// `layers` (with the sample's face) as a playback on a canvas 900 × 1300, the oracle's models' (its anchors' neck
/// ending at `neckBottom`).
private func playback900(_ layers: [JSONValue], neckBottom: Double? = nil) throws -> Data {
    var fields = try JSONDecoder().decode(JSONValue.self, from: playback(sampleLayers + layers)).object
    fields["pixelCanvas"] = .object(["width": .number(900), "height": .number(1300)])
    if let neckBottom {
        var anchors = fields["anchors"]!.object
        anchors["neckBottom"] = .number(neckBottom)
        fields["anchors"] = .object(anchors)
    }
    return try JSONEncoder().encode(JSONValue.object(fields))
}

private let wave: [String: JSONValue] = ["fade": .string("armVariant"), "armVariant": .object(["gesture": .string("wave"), "model": armOracle["models"]["bust"]])]

/// A bust on a canvas 900 × 1300 (the oracle's models are measured on one): her top, her drawn left arm with the
/// oracle's bust model waving for it, a necklace over its upper arm, and her right arm with a point drawn flat for it.
private func armedPlayback(_ extra: [JSONValue] = [], armL: [Double] = [330, 560, 160, 640]) throws -> Data {
    try playback900(extra + [
        layer("top", "topwear", side: nil, [200, 500, 500, 800]),
        layer("armL", "handwear", side: "L", armL),
        layer("armR", "handwear", side: "R", [700, 560, 120, 600]),
        layer("necklace", "neckwear", side: nil, [370, 640, 100, 100]),
        layer("wave", "arm-variant", side: "L", [0, 0, 600, 1200], wave),
        layer("point", "arm-variant", side: "R", [650, 300, 200, 500],
              ["fade": .string("armVariant"), "armVariant": .object(["gesture": .string("point"), "lift": .string("whole")])]),
    ])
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

/// `f` with its layers as `change` has them.
private func relayered(_ f: RigSceneMotion.Frame, _ change: (RigSceneMotion.Layer) -> RigSceneMotion.Layer) -> RigSceneMotion.Frame {
    RigSceneMotion.Frame(layers: f.layers.map(change), collar: f.collar, visible: f.visible, evaluated: f.evaluated, deformationChanges: f.deformationChanges,
                         presentation: f.presentation, work: f.work, bodyLift: f.bodyLift, mouthTexture: f.mouthTexture, thinkingSticker: f.thinkingSticker,
                         bodyPivot: f.bodyPivot, bodyBendHeight: f.bodyBendHeight, bodyRoll: f.bodyRoll, order: f.order, browsOverHair: f.browsOverHair,
                         glints: f.glints, arms: f.arms, follows: f.follows, worn: f.worn, armPictures: f.armPictures)
}

@MainActor private func present(_ scene: inout RigSceneMotion, _ driver: RigDriver, _ i: Int) throws -> RigSceneMotion.Frame {
    let time = Double(i) / 60, input = RigPhysicalMotion.Input(driver: driver, time: time)
    try scene.step(input, elapsed: 1.0 / 60)
    return try scene.present(physical: input, visible: .init(driver: driver, time: time, irisRebound: RigIrisRebound(), closedEyes: RigClosedEyePresentation(layers: scene.document.features)))
}

private func layer(_ f: RigSceneMotion.Frame, _ id: Int?) throws -> RigSceneMotion.Layer { try #require(f.layers.first { $0.id == id }) }

/// How far up or down any vertex of `l` is from where the scene keeps it.
private func lifted(_ l: RigSceneMotion.Layer, _ kept: [SIMD2<Float>]?) -> Float {
    zip(l.positions, kept ?? []).map { (a: SIMD2<Float>, b: SIMD2<Float>) -> Float in abs(a.y - b.y) }.max() ?? .infinity
}

@Test @MainActor func aGestureWithNoModelComesUpFlatOnceTheModelledArmIsDownAndOut() throws {
    // Her left arm with a second gesture drawn for it, a point with no model.
    let flat = layer("flat", "arm-variant", side: "L", [250, 300, 200, 500], region: [0.75, 0.5, 0.25, 0.25],
                     ["fade": .string("armVariant"), "armVariant": .object(["gesture": .string("point"), "lift": .string("whole")])])
    let asset = try RigPreviewAsset(playbackData: armedPlayback([flat]), atlasData: atlasPNG())
    var scene = try RigSceneMotion(bindings: try asset.prepareSceneBindings())
    let ids = Dictionary(uniqueKeysWithValues: scene.bindings.geometry.layers.map { ($0.entry.source.name, $0.id) })
    let (portrait, point) = (try #require(ids["armL"]), try #require(ids["flat"]))
    #expect(scene.armGestures == [["wave", "point"], ["point"]] && scene.gestures.raisable == [["point"], ["point"]])
    var i = 0
    // Each frame: how far her modelled arm shows and her flat gesture's opacity.
    func run(wave: Double, point asked: Double, _ frames: Int) throws -> [SIMD2<Double>] {
        var driver = RigDriver.workbench
        driver.breathing = false; driver.handWaveL = wave; driver.handPointL = asked
        return try (0..<frames).map { _ in
            i += 1
            let frame = try present(&scene, driver, i), arm = frame.arms.first { !$0.leaving }?.frame
            let shown = arm?.presence ?? 0, flat = Double(try layer(frame, point).opacity), drawn = try layer(frame, portrait).opacity
            #expect(flat == 0 || shown == 0, "never both: \(shown) \(flat)")
            #expect(shown == 1 || (arm?.hanging ?? 1) > 0.999, "it goes where it hangs: \(shown)")
            #expect(shown == 1 || flat == 1 || drawn == 1, "one of them is whole: \(shown) \(flat) \(drawn)")
            return SIMD2(shown, flat)
        }
    }
    #expect(try run(wave: 1, point: 0, 120).last == SIMD2(1, 0) && scene.raisedGestures == ["wave", nil])
    let over = try run(wave: 0, point: 1, 150)
    #expect(over.last == SIMD2(0, 1) && scene.raisedGestures == ["point", nil] && scene.raisedDrawnGestures == ["point", nil])
    #expect(try #require(over.firstIndex { $0.y == 1 }) < 90)
    #expect(try run(wave: 1, point: 0, 150).last == SIMD2(1, 0) && scene.raisedGestures == ["wave", nil])
    #expect(try run(wave: 0, point: 0, 150).last == SIMD2(1, 0) && scene.raisedGestures == [nil, nil])
}

@Test @MainActor func askedForAnotherModelledGestureAsItMakesWayTheArmStaysWhereItHangsTillItIsWhollyIn() throws {
    // Her left arm waves and lays its hand on her chest, as modelled, and points, drawn alone.
    let chest: [String: JSONValue] = ["fade": .string("armVariant"), "armVariant": .object(["gesture": .string("chest"), "model": armOracle["models"]["bust"]])]
    let flat = layer("flat", "arm-variant", side: "L", [250, 300, 200, 500], region: [0.75, 0.5, 0.25, 0.25],
                     ["fade": .string("armVariant"), "armVariant": .object(["gesture": .string("point"), "lift": .string("whole")])])
    let asset = try RigPreviewAsset(playbackData: armedPlayback([layer("chest", "arm-variant", side: "L", [0, 0, 600, 1200], region: [0, 0.5, 0.5, 0.5], chest), flat]), atlasData: atlasPNG())
    var scene = try RigSceneMotion(bindings: try asset.prepareSceneBindings())
    var i = 0
    func run(wave: Double = 0, chest: Double = 0, point: Double = 0, _ frames: Int) throws {
        var driver = RigDriver.workbench
        driver.breathing = false; driver.handWaveL = wave; driver.handChestL = chest; driver.handPointL = point
        for frame in 0..<frames {
            i += 1
            guard let arm = try present(&scene, driver, i).arms.first(where: { !$0.leaving })?.frame, arm.presence < 1 else { continue }
            #expect(arm.hanging > 0.999, "frame \(frame): half in at \(arm.hanging)")
        }
    }
    for gap in stride(from: 60, through: 80, by: 4) {
        try run(wave: 1, 120)
        #expect(scene.raisedGestures == ["wave", nil])
        try run(point: 1, gap)
        try run(chest: 1, 150)
        #expect(scene.raisedGestures == ["chest", nil], "after \(gap) frames")
    }
}

// (On the main thread, as the scene they share is, bound once.)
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
    // Both raised: the modelled one is not lifted flat (its layer only hangs with the arm, `hangSleeves`), the drawn one is; each side
    // says what it raised, the modelled one as its model has it.
    driver.handWaveL = 1; driver.handPointR = 1
    frame = try present(&scene, driver, 2)
    let waved = lifted(try layer(frame, wave), scene.positions[wave]), pointed = lifted(try layer(frame, point), scene.positions[point])
    #expect(waved < 3 && pointed > 30, "\(waved) \(pointed)")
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

// A rigid layer hidden this frame is carried all the same (deformLayers): a mark on her head, rigid, hidden, riding nothing,
// is carried by her head's turn every frame as a twin of it always shown is: as her head turns, while her right arm's
// gesture is raised and put down with it turned, and as it turns back. And her modelled arm, whose drawn one the picture's
// left edge cuts, is cut where that one, hidden, is drawn now, and on no other side. A charm riding the mark, hidden too, is carried as one riding the twin is.
// (Her gesture arm rides her top, and is carried as what it rides is: the simulated switch only exercises the frames.)
@Test @MainActor func aRigidLayerHiddenThisFrameIsCarriedAllTheSameAndHerModelledArmsCutFollowsIt() throws {
    let marks = [layer("mark", "ears", side: nil, [700, 300, 200, 500], region: regions.first { $0.name == "point" }!.rect, ["fade": .string("angerMark"), "group": .string("head")]),
                 layer("twin", "ears", side: nil, [300, 300, 200, 500], region: regions.first { $0.name == "point" }!.rect, ["group": .string("head")]),
                 // (Hidden as a gesture's layer is, so that it still rides rigid; no gesture: only an arm variant's role is one.
                 // Each charm is held by the ears it lies on.)
                 layer("charm", "objects", side: nil, [760, 500, 40, 40], region: regions.first { $0.name == "point" }!.rect,
                       ["fade": .string("armVariant"), "group": .string("head"), "mount": .string("ears@r")]),
                 layer("twinCharm", "objects", side: nil, [360, 500, 40, 40], region: regions.first { $0.name == "point" }!.rect,
                       ["group": .string("head"), "mount": .string("ears@r")])]
    // (Her head's shell off: a layer on her head is then carried whole, rigid, as an older package's is; and no soft body
    // there, so that the twins, apart across her, are carried alike.)
    var document = try JSONDecoder().decode(JSONValue.self, from: armedPlayback(marks, armL: [0, 560, 490, 640])).object, shell = try #require(document["shellProfile"]).object
    shell["enabled"] = .bool(false)
    document["shellProfile"] = .object(shell)
    var scene = try RigSceneMotion(bindings: try RigPreviewAsset(playbackData: JSONEncoder().encode(JSONValue.object(document)), atlasData: atlasPNG()).prepareSceneBindings())
    let ids = Dictionary(uniqueKeysWithValues: scene.bindings.geometry.layers.map { ($0.entry.source.name, $0.id) })
    let (mark, shown, point) = (try #require(ids["mark"]), try #require(ids["twin"]), try #require(ids["point"]))
    let (charm, twinCharm, armL) = (try #require(ids["charm"]), try #require(ids["twinCharm"]), try #require(ids["armL"]))
    // (The mark and its twin are rigid and ride nothing, each charm rides its own, and her gesture arm rides her top.)
    let surfaces = scene.bindings.surfaces, top = try #require(ids["top"])
    let rigid = { (id: Int) in scene.bindings.layers.first { $0.id == id }?.policy.shaderGlobalTransform == true }
    let rides = { (id: Int) in surfaces.attachments.entries.first { $0.source.id == id }?.attachment?.hostID }
    #expect(rigid(mark) && rigid(shown))
    #expect(rides(mark) == nil && rides(shown) == nil && rides(charm) == mark && rides(twinCharm) == shown && rides(point) == top)
    let g = try #require(scene.bindings.geometry.layers.first { $0.id == armL })
    let edge = try #require(g.rest.map(\.x).min())
    let cut = g.rest.indices.filter { g.rest[$0].x <= edge + 0.5 }
    #expect(cut.count >= 2)
    var driver = RigDriver.workbench
    driver.breathing = false
    driver.phys = false
    var i = 0, cuts: Set<Double> = []
    // Each frame: the mark's transform, and whether her gesture arm is hidden.
    func step(_ angleX: Double, _ raise: Double) throws -> (mark: [Float], down: Bool) {
        i += 1
        driver.angleX = angleX
        driver.handPointR = raise
        let frame = try present(&scene, driver, i)
        let l = try layer(frame, mark), twin = try layer(frame, shown)
        #expect(l.opacity == 0 && twin.opacity == 1)
        let m = l.transform
        #expect(m == twin.transform, "frame \(i)")
        let c = try layer(frame, charm), d = try layer(frame, twinCharm)
        #expect(c.opacity == 0 && d.opacity == 1 && zip(c.transform, d.transform).allSatisfy { abs($0 - $1) < 1e-3 }, "frame \(i): \(c.transform) \(d.transform)")
        let arm = try layer(frame, armL), a = arm.transform
        #expect(arm.opacity == 0)
        var at = Double.infinity
        for k in cut {
            let p = arm.positions[k]
            let x: Float = a[0] * p.x + a[3] * p.y + a[6]
            at = min(at, Double(x))
        }
        let sides = try #require(frame.arms.first).frame.sides
        #expect(sides.x == at && sides.y == .infinity, "frame \(i): cut at \(sides), drawn at \(at)")
        cuts.insert(at)
        return (m, try layer(frame, point).opacity == 0)
    }
    // Her head turning.
    var turning: [[Float]] = []
    for k in 1...30 { turning.append(try step(Double(k), 0).mark) }
    #expect(turning.first != turning.last && turning.last != [1, 0, 0, 0, 1, 0, 0, 0, 1])
    // Her right arm's gesture raised and put down, her head turned; then her head turning back.
    var raised = false
    for _ in 1...60 { raised = try !step(30, 1).down || raised }
    #expect(raised)
    for _ in 1...90 { _ = try step(30, 0) }
    var back: [(mark: [Float], down: Bool)] = []
    for k in 1...30 { back.append(try step(Double(30 - k), 0)) }
    #expect(back.first?.mark != back.last?.mark)
    #expect(back.allSatisfy { $0.down })
    #expect(cuts.count > 1, "her arm's edge moves with her: \(cuts)")
}

// What her modelled arm follows is worked out every frame, shown or not (#127, `worked`, deformLayers): her drawn left
// arm, reaching the picture's foot beside her top, is hidden under the modelled one from the first frame, yet its
// vertices are those of the same arm drawn in her twin without a model (shown there), frame by frame as she breathes and
// leans and turns and her arm swings: lain on her top and cut at the picture's foot as when shown.
@Test @MainActor func whatHerModelledArmFollowsIsWorkedOutEveryFrameShownOrNot() throws {
    func scene(modelled: Bool) throws -> RigSceneMotion {
        let layers = [
            layer("top", "topwear", side: nil, [200, 500, 500, 800]),
            layer("armL", "handwear", side: "L", [330, 560, 160, 740]),
            layer("armR", "handwear", side: "R", [700, 560, 120, 600]),
            layer("necklace", "neckwear", side: nil, [370, 640, 100, 100]),
            // (A mark on her head that nothing follows: hidden where she has a model, shown in her twin.)
            layer("mark", "ears", side: nil, [400, 250, 100, 100], region: regions.first { $0.name == "point" }!.rect,
                  ["fade": modelled ? .string("angerMark") : .null, "group": .string("head")]),
        ] + (modelled ? [layer("wave", "arm-variant", side: "L", [0, 0, 600, 1200], wave)] : [])
        // (An atlas large enough that her top's and her drawn arm's pictures show their cut at the picture's foot.)
        return try RigSceneMotion(bindings: try RigPreviewAsset(playbackData: playback900(layers), atlasData: png(width: 256, height: 256)).prepareSceneBindings())
    }
    var armed = try scene(modelled: true), twin = try scene(modelled: false)
    let ids = Dictionary(uniqueKeysWithValues: armed.bindings.geometry.layers.map { ($0.entry.source.name, $0.id) })
    let twinIDs = Dictionary(uniqueKeysWithValues: twin.bindings.geometry.layers.map { ($0.entry.source.name, $0.id) })
    let (arm, top, mark) = (try #require(ids["armL"]), try #require(ids["top"]), try #require(ids["mark"]))
    #expect(armed.modelled.modelled.left && !twin.modelled.modelled.left)
    // It follows her top and her drawn arm, both at the picture's foot.
    #expect(armed.modelled.followed.isSuperset(of: [arm, top]) && !armed.modelled.followed.contains(mark))
    // (The mark is deformed point by point, not carried rigid: worked out, its vertices would move as her head turns.)
    #expect(armed.bindings.layers.first { $0.id == mark }?.policy.shaderGlobalTransform == false)
    // (Her drawn arm lies on her top and is cut at the picture's foot as her top is there.)
    #expect(armed.bindings.surfaces.crops[arm]?.hostID == top && armed.bindings.surfaces.contactHosts[arm] == top)
    // (Her top is meshed along its drawing: her arm is cut at the vertices of its even cells, not of its drawing.)
    let topLayer = try #require(armed.bindings.geometry.layers.first { $0.id == top }), drawn = topLayer.rest.count - topLayer.grid.rest.count
    #expect(topLayer.hostIndices != nil && drawn > 0)
    #expect(armed.bindings.surfaces.crops[arm].map { $0.edge.count >= 2 && $0.edge.allSatisfy { $0 >= drawn } } == true)
    // (And her arm lying on it is laid on those cells, as what rides her top is: layerGpuAssembly.ts hostMesh.)
    let armLayer = try #require(armed.bindings.geometry.layers.first { $0.id == arm }), armSource = armLayer.entry.source
    let cells = try #require(topLayer.hostIndices)
    let onCells = try #require(RigContactSurfaceMesh.build(host: topLayer.rest, indices: cells, source: .init(x: armSource.x, y: armSource.y, w: armSource.w, h: armSource.h, side: armSource.side), atlas: armSource.atlas))
    #expect(armLayer.conformedToTorso && armLayer.rest == onCells.rest && armLayer.indices == onCells.indices)
    #expect(twin.modelled.followed.isEmpty)
    var driver = RigDriver.workbench
    var moved = false, first: [SIMD2<Float>]?, marks: [[SIMD2<Float>]] = [], shownMarks: [[SIMD2<Float>]] = []
    for i in 1...90 {
        driver.body = 0.6 * sin(Double(i) / 12)
        driver.armSwingL = 0.8 * sin(Double(i) / 7)
        driver.angleX = 25 * sin(Double(i) / 10)
        let a = try present(&armed, driver, i), b = try present(&twin, driver, i)
        let hidden = try layer(a, arm), shown = try #require(b.layers.first { $0.id == twinIDs["armL"] })
        #expect(hidden.opacity == 0 && shown.opacity > 0, "frame \(i)")
        #expect(hidden.positions == shown.positions && hidden.transform == shown.transform, "frame \(i)")
        first = first ?? hidden.positions
        marks.append(try layer(a, mark).positions)
        shownMarks.append(try #require(b.layers.first { $0.id == twinIDs["mark"] }).positions)
        moved = moved || hidden.positions != first
    }
    #expect(moved)
    // What nothing follows, hidden, is left as last drawn (never, here), while shown in her twin it moves as her head
    // turns: the work is only for what is followed.
    #expect(Set(marks.map { $0.map { [$0.x, $0.y] } }).count == 1 && Set(shownMarks.map { $0.map { [$0.x, $0.y] } }).count > 1)
}

@Test @MainActor func aModelledArmIsDrawnOverHerAndWhatIsInFrontOfItsUpperArmAgainOverIt() throws {
    guard let device = MTLCreateSystemDefaultDevice() else {
        #expect(ProcessInfo.processInfo.environment["MYRIAD_REQUIRE_GPU"] == nil, "MYRIAD_REQUIRE_GPU is set but there is no Metal device")
        return
    }
    var (scene, ids) = try armedScene()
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
    let uploaded = renderer.armPicturesUploaded, uploads = renderer.armPictureUploads
    #expect(uploaded > 1 && uploads == uploaded && frame.armPictures.count >= uploaded, "\(uploaded) \(uploads) \(frame.armPictures.count)")
    var without = frame
    without.arms = []
    let bare = try drawn(without)
    // A frame without her arm lets none of its pictures go: drawn again, none is made anew.
    _ = try drawn(frame)
    #expect(renderer.armPicturesUploaded == uploaded && renderer.armPictureUploads == uploads, "\(renderer.armPicturesUploaded) \(renderer.armPictureUploads)")
    // No glint on what her gesture layer follows (render.rs): one there draws nothing; on her necklace, it shows.
    let necklaceID = try #require(ids["necklace"]), armLID = try #require(ids["armL"])
    let square = [SIMD2<Float>(540, 900), SIMD2(640, 900), SIMD2(540, 1000), SIMD2(640, 1000)]
    func glinting(_ id: Int) -> RigSceneMotion.Frame {
        var f = without
        f.glints = [RigAccessoryGlint.Draw(layerID: id, corners: square, opacity: 1, multiply: SIMD3(1, 1, 1))]
        return f
    }
    #expect(try drawn(glinting(armLID)) == bare)
    let shone = try drawn(glinting(necklaceID))
    var lit = 0
    for y in 900 / 5..<1000 / 5 { for x in 540 / 5..<640 / 5 where shone[(y * width + x) * 4 + 1] > bare[(y * width + x) * 4 + 1] { lit += 1 } }
    #expect(lit > 20, "\(lit)")
    // Her gesture layer's picture made anew, as a new outfit's arms are: the last one is let go, the new one kept.
    var renewed = frame
    let old = try #require(renewed.follows.first?.layers.first).picture
    let new = Arm3D.Tex.body(old.pixels, old.width, old.height)
    renewed.follows[0].layers[0].picture = new
    renewed.armPictures.remove(old.id); renewed.armPictures.insert(new.id)
    _ = try drawn(renewed)
    _ = try drawn(renewed)
    #expect(renderer.armPicturesUploaded == uploaded && renderer.armPictureUploads == uploads + 1, "\(renderer.armPicturesUploaded) \(renderer.armPictureUploads)")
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
    // (Within its edges: drawn with four samples a pixel, a pixel its edge crosses is as much of what lies under it,
    // the arm or not, as the samples it leaves.)
    for y in 640 / 5 + 1..<740 / 5 - 1 { for x in 370 / 5 + 1..<470 / 5 - 1 { for c in 0..<4 { off = max(off, abs(Int(with[(y * width + x) * 4 + c]) - Int(bare[(y * width + x) * 4 + c]))) } } }
    #expect(off <= 6, "\(off)")
    // Its hand, drawn in her skin as the model has it, where without it nothing of her is.
    var changed = 0
    for i in stride(from: 0, to: with.count, by: 4) where abs(Int(with[i]) - Int(bare[i])) + abs(Int(with[i + 1]) - Int(bare[i + 1])) + abs(Int(with[i + 2]) - Int(bare[i + 2])) > 24 { changed += 1 }
    #expect(changed > 400, "\(changed)")
    let hand = SIMD2(Int(arm.hand[9].x / 5), Int(arm.hand[9].y / 5)), h = (hand.y * width + hand.x) * 4
    #expect(with[h + 3] == 255 && with[h + 2] > 180 && with[h + 2] > with[h] + 20, "\(with[h..<h + 4])")
}

/// Her arms' pictures stay uploaded while she wears them, whatever is raised or drawn: one gesture after another and back,
/// her arm put down, a frame without it. Her left arm both waves and lays its hand on her chest, as modelled.
@Test @MainActor func herArmsPicturesStayUploadedWhileSheWearsThemWhicheverGestureIsRaisedOrNone() throws {
    guard let device = MTLCreateSystemDefaultDevice() else {
        #expect(ProcessInfo.processInfo.environment["MYRIAD_REQUIRE_GPU"] == nil, "MYRIAD_REQUIRE_GPU is set but there is no Metal device")
        return
    }
    let chest: [String: JSONValue] = ["fade": .string("armVariant"), "armVariant": .object(["gesture": .string("chest"), "model": armOracle["models"]["bust"]])]
    let playback = try playback900([
        layer("top", "topwear", side: nil, [200, 500, 500, 800]),
        layer("armL", "handwear", side: "L", [330, 560, 160, 640]),
        layer("necklace", "neckwear", side: nil, [370, 640, 100, 100]),
        layer("wave", "arm-variant", side: "L", [0, 0, 600, 1200], wave),
        layer("chest", "arm-variant", side: "L", [0, 0, 600, 1200], region: regions.first { $0.name == "wave" }!.rect, chest),
    ])
    var scene = try RigSceneMotion(bindings: try RigPreviewAsset(playbackData: playback, atlasData: atlasPNG()).prepareSceneBindings())
    #expect(scene.modelled.modelled.left)
    let renderer = try RigSceneRenderer(bindings: scene.bindings, device: device)
    let description = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: 90, height: 130, mipmapped: false)
    description.usage = [.renderTarget, .shaderRead]
    let target = try #require(device.makeTexture(descriptor: description))
    func draw(_ f: RigSceneMotion.Frame) throws {
        let commands = try renderer.makeCommandBuffer()
        try renderer.encode(f, to: target, commandBuffer: commands)
        commands.commit(); commands.waitUntilCompleted()
        #expect(commands.status == .completed)
    }
    var driver = RigDriver.workbench
    driver.breathing = false
    var i = 0, raised: [String?] = []
    // Wave, lay the hand on her chest, wave again, put it down; drawn every few frames, once more without her arm.
    for (waving, onChest) in [(1.0, 0.0), (0, 1), (1, 0), (0, 0)] {
        driver.handWaveL = waving; driver.handChestL = onChest
        for _ in 0..<60 {
            i += 1
            var frame = try present(&scene, driver, i)
            if i % 4 == 0 { try draw(frame) }
            if i % 20 == 0 { frame.arms = []; try draw(frame) }
            #expect(renderer.armPicturesUploaded <= frame.armPictures.count)
        }
        raised.append(scene.raisedGestures[0])
    }
    #expect(raised == ["wave", "chest", "wave", nil], "\(raised)")
    // Each picture uploaded once, and kept.
    #expect(renderer.armPicturesUploaded > 1 && renderer.armPictureUploads == renderer.armPicturesUploaded, "\(renderer.armPicturesUploaded) \(renderer.armPictureUploads)")
}

/// Her surface for the light: her modelled arm laid on it flat, at an arm's height and at its hand a hand's, and what
/// she draws in front of its upper arm drawn there again from her light atlas.
@Test @MainActor func aModelledArmIsLaidOnHerSurfaceForTheLightAndHerNecklaceAgainOverIt() throws {
    guard let device = MTLCreateSystemDefaultDevice() else {
        #expect(ProcessInfo.processInfo.environment["MYRIAD_REQUIRE_GPU"] == nil, "MYRIAD_REQUIRE_GPU is set but there is no Metal device")
        return
    }
    var (scene, ids) = try armedScene()
    let renderer = try RigSceneRenderer(bindings: scene.bindings, device: device)
    renderer.lighting.set(.object(["key": .object(["strength": .number(0.8)])]), immediate: true)
    // Her light atlas one colour throughout, her necklace's another.
    let (aw, ah) = (scene.bindings.geometry.artwork.atlas.straight.width, scene.bindings.geometry.artwork.atlas.straight.height)
    var light = [UInt8](repeating: 0, count: aw * ah * 4)
    let necklaceAt = regions.first { $0.name == "necklace" }!.rect.map { Int($0 * 64) }
    for y in 0..<ah { for x in 0..<aw {
        let mine = x >= necklaceAt[0] && x < necklaceAt[0] + necklaceAt[2] && y >= necklaceAt[1] && y < necklaceAt[1] + necklaceAt[3]
        light.replaceSubrange((y * aw + x) * 4..<(y * aw + x) * 4 + 4, with: mine ? [40, 200, 90, 255] : [100, 60, 20, 255])
    } }
    try renderer.setLightAtlas((aw, ah, light))
    var driver = RigDriver.workbench
    driver.breathing = false
    let frame = try present(&scene, driver, 1)
    #expect(frame.arms.first?.front == [try #require(ids["necklace"])])
    let arm = try #require(frame.arms.first).frame.pose
    let (width, height) = (180, 260)
    // Her surface as drawn, BGRA.
    func surface(_ f: RigSceneMotion.Frame) throws -> [UInt8] {
        let description = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: width, height: height, mipmapped: false)
        description.usage = [.renderTarget, .shaderRead]; description.storageMode = .private
        let target = try #require(device.makeTexture(descriptor: description))
        let commands = try renderer.makeCommandBuffer()
        try renderer.encode(f, to: target, commandBuffer: commands)
        let drawn = try #require(renderer.lightSurfaceTexture)
        let copy = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: drawn.pixelFormat, width: width, height: height, mipmapped: false)
        copy.storageMode = .shared
        let read = try #require(device.makeTexture(descriptor: copy))
        let blit = try #require(commands.makeBlitCommandEncoder())
        blit.copy(from: drawn, sourceSlice: 0, sourceLevel: 0, sourceOrigin: MTLOrigin(), sourceSize: MTLSize(width: width, height: height, depth: 1),
                  to: read, destinationSlice: 0, destinationLevel: 0, destinationOrigin: MTLOrigin())
        blit.endEncoding()
        commands.commit(); commands.waitUntilCompleted()
        #expect(commands.status == .completed)
        var pixels = [UInt8](repeating: 0, count: width * height * 4)
        read.getBytes(&pixels, bytesPerRow: width * 4, from: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0)
        return pixels
    }
    let with = try surface(frame)
    var without = frame
    without.arms = []
    let bare = try surface(without)
    func at(_ pixels: [UInt8], _ x: Double, _ y: Double) -> SIMD4<Int> {
        let i = (Int(y / 5) * width + Int(x / 5)) * 4
        return SIMD4(Int(pixels[i]), Int(pixels[i + 1]), Int(pixels[i + 2]), Int(pixels[i + 3]))
    }
    // Its upper arm below her necklace at an arm's height (0.9 in blue, flat), where without it her top is.
    let upper = at(with, arm.s.x + (arm.e.x - arm.s.x) * 0.75, arm.s.y + (arm.e.y - arm.s.y) * 0.75)
    #expect(abs(upper[0] - 230) <= 3 && abs(upper[1] - 128) <= 3 && abs(upper[2] - 128) <= 3 && upper[3] == 255, "\(upper)")
    let under = at(bare, arm.s.x + (arm.e.x - arm.s.x) * 0.75, arm.s.y + (arm.e.y - arm.s.y) * 0.75)
    #expect(abs(under[0] - 230) > 20, "\(under)")
    // Its hand at a hand's (1).
    let hand = at(with, arm.hand[9].x, arm.hand[9].y)
    #expect(hand[0] >= 252 && abs(hand[1] - 128) <= 3 && abs(hand[2] - 128) <= 3, "\(hand)")
    // Her necklace over its upper arm from her light atlas, as without it.
    var off = 0
    // (Within its edges: drawn with four samples a pixel, a pixel its edge crosses is as much of what lies under it,
    // the arm or not, as the samples it leaves.)
    for y in 640 / 5 + 1..<740 / 5 - 1 { for x in 370 / 5 + 1..<470 / 5 - 1 { for c in 0..<4 { off = max(off, abs(Int(with[(y * width + x) * 4 + c]) - Int(bare[(y * width + x) * 4 + c]))) } } }
    #expect(off <= 6, "\(off)")
}

/// Her neck drawn behind her top in her package, its skin carried on into her top's: her scene draws it after her top
/// (`RigNeckSurfaceLayout`), past her drawn left arm, which her package has between them. What her modelled arm draws
/// again over its upper arm is read in her package's order, as the Rust port reads it: her top, not her neck.
@Test func aModelledArmsFrontIsReadInHerPackagesOrderNotAsHerNeckIsDrawn() throws {
    let asset = try RigPreviewAsset(playbackData: playback900([
        layer("neck", "neck", side: nil, [380, 200, 80, 500], region: [0.25, 0, 0.25, 0.25]),
        layer("armL", "handwear", side: "L", [330, 560, 160, 640]),
        layer("top", "topwear", side: nil, [200, 500, 500, 800]),
        layer("wave", "arm-variant", side: "L", [0, 0, 600, 1200], wave),
    ], neckBottom: 640), atlasData: atlasPNG(patches: [(rect: [37, 0, 4, 4], rgb: [230, 180, 150])]))
    let bindings = try asset.prepareSceneBindings()
    let geometry = bindings.geometry
    let ids = Dictionary(uniqueKeysWithValues: geometry.layers.map { ($0.entry.source.name, $0.id) })
    let (neck, armL, top) = (try #require(ids["neck"]), try #require(ids["armL"]), try #require(ids["top"]))
    let drawn = geometry.layers.map(\.id)
    #expect(geometry.artwork.neckLayout.surface != nil)
    let (neckDrawn, armDrawn) = (try #require(drawn.firstIndex(of: neck)), try #require(drawn.firstIndex(of: armL)))
    #expect(neck < armL && neckDrawn > armDrawn, "\(drawn)")
    var arms = try Arm3D.Arms.bind(geometry: geometry, atlas: { (try geometry.artwork.atlas.textureData(patches: []), try geometry.artwork.atlas.textureData(patches: bindings.texturePatches)) })
    #expect(arms.modelled.left)
    let positions = Dictionary(uniqueKeysWithValues: geometry.layers.map { ($0.id, $0.rest) })
    var opacities = Dictionary(uniqueKeysWithValues: geometry.layers.map { ($0.id, 1.0) })
    arms.applyOpacity(time: 0, &opacities)
    arms.applyLift(positions: positions, swing: { _ in nil }, chest: nil, onBody: { $0 })
    let draws = arms.draws(positions: positions, onBody: { $0 })
    #expect(draws.count == 1 && draws.first?.front == [top], "\(draws.map(\.front)), neck \(neck)")
}

/// A standing figure's modelled arm is taken from her atlas as the package gives it, her cloths cut from it as her
/// renderer draws it: her top clear in the one (its region, x 32–47 and y 0–15, emptied) and drawn in the other, it is her cloth all the same.
@Test func herClothIsCutFromHerAtlasAsHerRendererDrawsIt() throws {
    let asset = try RigPreviewAsset(playbackData: playback900([
        layer("armL", "handwear", side: "L", [330, 560, 160, 640]),
        layer("top", "topwear", side: nil, [330, 560, 100, 240]),
        layer("wave", "arm-variant", side: "L", [0, 0, 600, 1200], ["fade": .string("armVariant"), "armVariant": .object(["gesture": .string("wave"), "model": armOracle["models"]["figure"]])]),
    ]), atlasData: atlasPNG())
    let geometry = try asset.prepareSceneBindings().geometry
    let top = try #require(geometry.layers.first { $0.entry.source.name == "top" }).id
    let atlas = try geometry.artwork.atlas.textureData(patches: [])
    var cleared = atlas
    for y in 0..<16 { for x in 32..<48 { cleared.replaceSubrange((y * 64 + x) * 4..<(y * 64 + x) * 4 + 4, with: [0, 0, 0, 0]) } }
    func cloths(_ asRead: Data, _ drawn: Data) -> [Int] { Arm3D.Arms.bind(geometry: geometry, atlas: { (asRead, drawn) }).clothHosts }
    #expect(cloths(atlas, atlas) == [top])
    #expect(cloths(cleared, atlas) == [top])
    #expect(cloths(atlas, cleared).isEmpty)
}

/// Without a gesture arm that carries a model, her atlas is not read for one.
@Test func withoutAModelledArmHerAtlasIsNotReadForOne() throws {
    let geometry = try RigPreviewAsset(playbackData: playback900([layer("armL", "handwear", side: "L", [330, 560, 160, 640])]), atlasData: atlasPNG()).prepareSceneGeometry()
    var read = false
    let arms = Arm3D.Arms.bind(geometry: geometry, atlas: { read = true; return (Data(), Data()) })
    #expect(!read && !arms.modelled.left && !arms.modelled.right)
}

/// A standing figure's left arm of one look (the oracle's figure model) under a pink cape off her shoulder, its own layer
/// in front of her drawn arm, a blue brooch on it: raised, the cape is cut off her layer and goes with the arm, drawn from
/// its own vertices and picture (the brooch drawn again over it), while her layer is drawn in its place without it; put
/// down and come to rest, it is her layer's again.
@Test @MainActor func aCapeIsLiftedOffHerLayerWithAStandingFiguresArmAndHerLayerDrawnWithoutIt() throws {
    let figure: [String: JSONValue] = ["fade": .string("armVariant"), "armVariant": .object(["gesture": .string("wave"), "model": armOracle["models"]["figure"]])]
    let playback = try playback900([
        layer("top", "topwear", side: nil, [200, 500, 500, 800]),
        layer("armL", "handwear", side: "L", [330, 560, 160, 640]),
        layer("cape", "topwear", side: nil, [330, 560, 100, 240], region: [0.75, 0.25, 0.25, 0.25]),
        layer("necklace", "neckwear", side: nil, [345, 595, 30, 30]),
        layer("wave", "arm-variant", side: "L", [0, 0, 600, 1200], figure),
    ])
    var scene = try RigSceneMotion(bindings: try RigPreviewAsset(playbackData: playback, atlasData: atlasPNG(patches: [(rect: [48, 16, 16, 16], rgb: [250, 140, 200])])).prepareSceneBindings())
    let ids = Dictionary(uniqueKeysWithValues: scene.bindings.geometry.layers.map { ($0.entry.source.name, $0.id) })
    let (cape, brooch, top) = (try #require(ids["cape"]), try #require(ids["necklace"]), try #require(ids["top"]))
    #expect(scene.modelled.modelled.left)
    var driver = RigDriver.workbench
    driver.breathing = false
    // Hanging, nothing is lifted: her cape is her layer's.
    var frame = try present(&scene, driver, 1)
    #expect(frame.arms.count == 1 && frame.worn.isEmpty && frame.arms.first?.cloths.isEmpty == true)
    driver.handWaveL = 1
    for i in 2...45 { frame = try present(&scene, driver, i) }
    // Raised: her cape's layer wears its picture without the cape (but for a corner above the cut), the cape goes with
    // the arm, under the brooch drawn over her layer.
    #expect(frame.worn.map(\.layer) == [cape])
    let without = try #require(frame.worn.first).picture
    let left = stride(from: 3, to: without.pixels.count, by: 4).filter { without.pixels[$0] > 0 }.count
    #expect(without.premultiplied && without.pixels.count == without.width * without.height * 4 && left * 10 < without.width * without.height, "\(left)")
    let cloth = try #require(frame.arms.first?.cloths.first)
    #expect(frame.arms.first?.cloths.count == 1 && cloth.host == cape && cloth.over == [brooch])
    #expect(cloth.xy.count == cloth.uv.count && cloth.xy.count >= 9 && !cloth.under.isEmpty && !cloth.front.isEmpty)
    let rest = try #require(scene.bindings.geometry.layers.first { $0.id == cape }).rest
    let (lo, hi) = (rest.reduce(SIMD2<Float>(1e9, 1e9)) { pointwiseMin($0, $1) }, rest.reduce(SIMD2<Float>(-1e9, -1e9)) { pointwiseMax($0, $1) })
    var moved: Float = 0
    for p in cloth.xy { moved = max(moved, lo.x - p.x, p.x - hi.x, lo.y - p.y, p.y - hi.y) }
    #expect(moved > 5, "the cape out of its layer's place by \(moved)")
    if let device = MTLCreateSystemDefaultDevice() {
        let renderer = try RigSceneRenderer(bindings: scene.bindings, device: device)
        // Drawn at a quarter of her canvas.
        let (width, height) = (225, 325)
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
        func pixel(_ p: [UInt8], _ at: SIMD2<Float>) -> SIMD4<Int> {
            let i = (Int(at.y / 4) * width + Int(at.x / 4)) * 4
            return SIMD4(Int(p[i]), Int(p[i + 1]), Int(p[i + 2]), Int(p[i + 3]))
        }
        func isPink(_ c: SIMD4<Int>) -> Bool { abs(c[0] - 200) < 24 && abs(c[1] - 140) < 24 && abs(c[2] - 250) < 24 }
        // (Her cape's place: x 330–430, y 560–800.)
        func pinkInItsPlace(_ p: [UInt8]) -> Int {
            var n = 0
            for y in stride(from: 560, to: 800, by: 4) { for x in stride(from: 330, to: 430, by: 4) where isPink(pixel(p, SIMD2(Float(x), Float(y)))) { n += 1 } }
            return n
        }
        let with = try drawn(frame)
        // As 4d drew her: her cape in her layer, nothing lifted.
        var before = frame
        before.worn = []
        before.arms[0].cloths = []
        let unlifted = try drawn(before)
        // Her layer without the cape, and no cape: next to nothing of it.
        var bare = frame
        bare.arms[0].cloths = []
        let cut = try drawn(bare)
        #expect(pinkInItsPlace(unlifted) > 600, "\(pinkInItsPlace(unlifted))")
        #expect(pinkInItsPlace(cut) * 10 < pinkInItsPlace(unlifted), "her layer drawn without the cape: \(pinkInItsPlace(cut))")
        // Seen from behind her face (her top not drawn over it): there too, and past it, her layer is drawn without the cape
        // (renderer.ts drawBehindFace).
        func behind(_ f: RigSceneMotion.Frame, _ opacity: Double = 1) -> RigSceneMotion.Frame {
            relayered(f) { l in
                RigSceneMotion.Layer(id: l.id, positions: l.positions, transform: l.transform, opacity: l.id == top ? 0 : l.id == cape ? opacity : l.opacity,
                                     geometryChanged: l.geometryChanged, multiply: l.multiply, behindFace: l.id == cape ? 1 : l.behindFace)
            }
        }
        let unseen = try drawn(behind(bare, 0))
        func seen(_ p: [UInt8]) -> Int {
            var n = 0
            for y in stride(from: 560, to: 800, by: 4) {
                for x in stride(from: 330, to: 430, by: 4) where pixel(p, SIMD2(Float(x), Float(y))) != pixel(unseen, SIMD2(Float(x), Float(y))) { n += 1 }
            }
            return n
        }
        let (seenWhole, seenCut) = (seen(try drawn(behind(before))), seen(try drawn(behind(bare))))
        #expect(seenWhole > 600 && seenCut * 10 < seenWhole, "\(seenWhole) \(seenCut)")
        // The cape where its own vertices are: in each of its triangles, well inside its picture, under the forearm or
        // over it.
        let s = try #require(scene.bindings.geometry.layers.first { $0.id == cape }).entry.source.atlas
        func middles(_ idx: [UInt32]) -> [SIMD2<Float>] {
            stride(from: 0, to: idx.count, by: 3).compactMap { t in
                let v = (0..<3).map { Int(idx[t + $0]) }
                let uv = v.reduce(SIMD2<Float>.zero) { $0 + cloth.uv[$1] } / 3
                let local = SIMD2((Double(uv.x) - s.x) / s.w, (Double(uv.y) - s.y) / s.h)
                guard local.x > 0.2 && local.x < 0.8 && local.y > 0.2 && local.y < 0.8 else { return nil }
                return v.reduce(SIMD2<Float>.zero) { $0 + cloth.xy[$1] } / 3
            }
        }
        // (Away from her brooch.)
        let shown = (middles(cloth.front) + middles(cloth.under)).filter { !((340...380).contains($0.x) && (590...630).contains($0.y)) }
        #expect(shown.count > 6 && shown.allSatisfy { isPink(pixel(with, $0)) }, "\(shown.map { pixel(with, $0) })")
        // Her brooch over it, where it is drawn over her layer, as without it.
        let middle = SIMD2<Float>(360, 610)
        #expect(cloth.front.count + cloth.under.count > 0 && pixel(with, middle) == pixel(unlifted, middle), "\(pixel(with, middle)) \(pixel(unlifted, middle))")
        // Laid all under the forearm, where the forearm crosses it the arm shows; elsewhere the cape.
        let pose = try #require(frame.arms.first).frame.pose
        let fore = SIMD2<Float>(Float(pose.e.x + pose.w.x) / 2, Float(pose.e.y + pose.w.y) / 2)
        let centre = cloth.xy.reduce(SIMD2<Float>.zero, +) / Float(cloth.xy.count)
        var crossed = frame
        crossed.arms[0].cloths[0].xy = cloth.xy.map { $0 + fore - centre }
        crossed.arms[0].cloths[0].under = cloth.under + cloth.front
        crossed.arms[0].cloths[0].front = []
        crossed.arms[0].cloths[0].over = []
        let laid = try drawn(crossed)
        #expect(!isPink(pixel(laid, fore)) && pixel(laid, fore) == pixel(cut, fore), "\(pixel(laid, fore)) \(pixel(cut, fore))")
        #expect(middles(cloth.front + cloth.under).map { $0 + fore - centre }.contains { isPink(pixel(laid, $0)) })
        // Drawn again, its pictures are not made anew.
        let uploads = renderer.armPictureUploads
        _ = try drawn(frame)
        #expect(renderer.armPictureUploads == uploads && frame.armPictures.contains(without.id) && frame.armPictures.contains(cloth.piece.id))
    } else {
        #expect(ProcessInfo.processInfo.environment["MYRIAD_REQUIRE_GPU"] == nil, "MYRIAD_REQUIRE_GPU is set but there is no Metal device")
    }
    // Put down and come to rest, her cape is her layer's again.
    driver.handWaveL = 0
    var rested = false
    for i in 46...260 {
        frame = try present(&scene, driver, i)
        if frame.worn.isEmpty && frame.arms.first?.cloths.isEmpty == true { rested = true; break }
    }
    #expect(rested && frame.arms.count == 1)
}

/// An earring half over the edge of her face, drawn after it: seen from behind her face, her face hides it where it is, and
/// past her face it is drawn as ever; behind by a part, as an older pose may say, is behind.
@Test @MainActor func herFaceHidesWhatItCoversOfAnEarringSeenFromBehindItAndNoMore() throws {
    guard let device = MTLCreateSystemDefaultDevice() else {
        #expect(ProcessInfo.processInfo.environment["MYRIAD_REQUIRE_GPU"] == nil, "MYRIAD_REQUIRE_GPU is set but there is no Metal device")
        return
    }
    let asset = try RigPreviewAsset(playbackData: playback900([layer("drop", "earwear", side: nil, [250, 150, 100, 100], region: [0.75, 0.25, 0.25, 0.25])]),
                                    atlasData: atlasPNG(patches: [(rect: [48, 16, 16, 16], rgb: [250, 140, 200])]))
    var scene = try RigSceneMotion(bindings: try asset.prepareSceneBindings())
    let drop = try #require(scene.bindings.geometry.layers.first { $0.entry.source.name == "drop" }).id
    let face = try #require(scene.bindings.geometry.layers.first { $0.entry.source.role == "face" }).id
    var driver = RigDriver.workbench
    driver.breathing = false
    let frame = try present(&scene, driver, 1)
    let renderer = try RigSceneRenderer(bindings: scene.bindings, device: device)
    let (width, height) = (225, 325)
    func drawn(_ behind: Double, _ opacity: Double = 1, face faceOpacity: Double = 1) throws -> [UInt8] {
        let description = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: width, height: height, mipmapped: false)
        description.usage = [.renderTarget, .shaderRead]; description.storageMode = .shared
        let target = try #require(device.makeTexture(descriptor: description)), commands = try renderer.makeCommandBuffer()
        let shown = relayered(frame) { l in
            RigSceneMotion.Layer(id: l.id, positions: l.positions, transform: l.transform, opacity: l.id == drop ? opacity : l.id == face ? faceOpacity : l.opacity, geometryChanged: l.geometryChanged,
                                 multiply: l.multiply, behindFace: l.id == drop ? behind : l.behindFace)
        }
        try renderer.encode(shown, to: target, commandBuffer: commands)
        commands.commit(); commands.waitUntilCompleted()
        var pixels = [UInt8](repeating: 0, count: width * height * 4)
        target.getBytes(&pixels, bytesPerRow: width * 4, from: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0)
        return pixels
    }
    func at(_ p: [UInt8], _ x: Int, _ y: Int) -> [UInt8] { let i = (y / 4 * width + x / 4) * 4; return Array(p[i..<i + 4]) }
    let (none, front, behind) = (try drawn(0, 0), try drawn(0), try drawn(1))
    // (Her face reaches x 300: one point of the earring on it, one past it.)
    #expect(at(front, 275, 200) != at(none, 275, 200) && at(front, 330, 200) != at(none, 330, 200))
    #expect(at(behind, 275, 200) == at(none, 275, 200) && at(behind, 330, 200) == at(front, 330, 200), "\(at(behind, 275, 200)) \(at(behind, 330, 200))")
    #expect(try drawn(0.5) == behind)
    // Her face too faint to hide anything, or gone: drawn whole, as if it were not behind her face.
    for shown in [0.03, 0] {
        let whole = try drawn(1, face: shown)
        #expect(try whole == drawn(0, face: shown) && at(whole, 275, 200) != at(drawn(0, 0, face: shown), 275, 200))
    }
}

/// Her modelled arm, drawn into its own target (upside down there, its rows up from the bottom as GL's go) and laid on her
/// frame (rows down from the top), lies on her frame where it is posed, its hand where its hand is: turned over the same
/// way going into its target as coming out of it (not drawn one way and read back the other), and not lost (its rows left
/// unset, flat). Her canvas is fitted into a frame of another shape, so it lies at a scale and off the frame's corner, and
/// her left arm is posed both waving over her head and hanging, low on the canvas (far from its middle, where turned over
/// it would lie high). What she draws again over its upper arm (her necklace), marked on her frame, is drawn again there,
/// below where its mark turned over would reach. Judged by what drawing the arm changes of her frame.
@Test @MainActor func herModelledArmTurnedOverIntoItsOwnTargetAndBackLiesOnHerFrameWhereItIsPosed() throws {
    guard let device = MTLCreateSystemDefaultDevice() else {
        #expect(ProcessInfo.processInfo.environment["MYRIAD_REQUIRE_GPU"] == nil, "MYRIAD_REQUIRE_GPU is set but there is no Metal device")
        return
    }
    var scene = try armedScene().scene
    let renderer = try RigSceneRenderer(bindings: scene.bindings, device: device)
    // A fifth of her canvas across, in a frame 40 rows taller: fitted at a fifth, 20 rows down.
    let (width, height) = (180, 300)
    let viewport = RigSceneRenderer.fit(width: width, height: height, canvasWidth: 900, canvasHeight: 1300)
    let (x0, y0, scale) = (viewport.originX, viewport.originY, viewport.width / 900)
    #expect(abs(y0 - 20) < 1e-6 && abs(scale - 0.2) < 1e-9, "\(viewport)")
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
    // Where two frames differ (by more than an edge's faint rounding), by pixel centre on her canvas.
    func apart(_ a: [UInt8], _ b: [UInt8]) -> [SIMD2<Double>] {
        var out: [SIMD2<Double>] = []
        for i in 0..<width * height {
            var differs = false
            for c in 0..<4 where abs(Int(a[i * 4 + c]) - Int(b[i * 4 + c])) > 8 { differs = true }
            guard differs else { continue }
            let x: Double = (Double(i % width) + 0.5 - x0) / scale, y: Double = (Double(i / width) + 0.5 - y0) / scale
            out.append(SIMD2(x, y))
        }
        return out
    }
    var hanging = RigDriver.workbench
    hanging.breathing = false
    var waving = hanging
    waving.handWaveL = 1
    var seen = 0
    for (what, driver) in [("waving", waving), ("hanging", hanging)] {
        scene = try armedScene().scene
        var frame = try present(&scene, driver, 1)
        for i in 2...90 { frame = try present(&scene, driver, i) }
        guard let arm = frame.arms.first?.frame.pose else { continue }
        seen += 1
        var without = frame
        without.arms = []
        let with = try drawn(frame)
        let changed = apart(with, try drawn(without))
        // What she draws again over its upper arm (her necklace), marked on her frame: left out, it is gone from there alone.
        var unmarked = frame
        let d0 = frame.arms[0]
        unmarked.arms[0] = Arm3D.Draw(bound: d0.bound, frame: d0.frame, front: [], leaving: d0.leaving, cloths: d0.cloths)
        let again = apart(with, try drawn(unmarked))
        func d(_ a: SIMD3<Double>, _ b: SIMD3<Double>) -> Double { hypot(a.x - b.x, a.y - b.y) }
        let reach = (d(arm.s, arm.e) + d(arm.e, arm.w)) / 2
        // The box round points as posed, out by `pad`, and its area in the frame's pixels.
        func boxed(_ points: [SIMD3<Double>], _ pad: Double) -> (inside: (SIMD2<Double>) -> Bool, area: Double) {
            let bx0 = points.map(\.x).min()! - pad, bx1 = points.map(\.x).max()! + pad
            let by0 = points.map(\.y).min()! - pad, by1 = points.map(\.y).max()! + pad
            let across: Double = max(0, min(bx1, 900) - max(bx0, 0)), down: Double = max(0, min(by1, 1300) - max(by0, 0))
            let area = across * down * scale * scale
            return ({ $0.x >= bx0 && $0.x <= bx1 && $0.y >= by0 && $0.y <= by1 }, area)
        }
        let all = boxed([arm.s, arm.e, arm.w] + arm.hand, reach * 0.4), hand = boxed(arm.hand, 0)
        let inside = changed.filter(all.inside).count, onHand = changed.filter(hand.inside).count
        let upper = again.filter(boxed([arm.s, arm.e], reach * 0.25).inside).count
        #expect(hand.area > 40, "\(what): her hand on the frame, \(hand.area) px")
        #expect(Double(changed.count) > all.area * 0.05, "\(what): \(changed.count) pixels of her frame changed by it (box \(all.area))")
        #expect(Double(inside) >= Double(changed.count) * 0.95, "\(what): \(inside) of \(changed.count) changed where it is posed")
        #expect(Double(onHand) >= hand.area * 0.15, "\(what): \(onHand) of the \(hand.area) pixels round its hand changed")
        // Drawn again over it: within its upper arm's box (a sanity check only: her necklace lies wholly in it here).
        #expect(Double(upper) >= Double(again.count) * 0.95, "\(what): \(upper) of the \(again.count) drawn again over its upper arm there")
        // Hanging, her shoulder above her canvas's middle: a mark turned over (drawn in the arm's target's rows) would reach
        // no lower than its shoulder's mirror there, and what is drawn again lies below that too.
        let middle = (Double(height) / 2 - y0) / scale, beyond = again.filter { $0.y > 2 * middle - arm.s.y + reach * 0.1 }.count
        if what == "hanging" {
            #expect(arm.s.y < middle, "\(what): her shoulder at \(arm.s.y), her canvas's middle at \(middle)")
            // (31 here; none with the marks drawn in the arm's target's rows.)
            #expect(beyond > 10, "\(what): \(beyond) drawn again past where a mark turned over would reach")
        }
    }
    #expect(seen == 2)
}

/// The hand's box on the arm's target is `drawGap`'s, its rows counted up from the bottom as GL's framebuffer counts them
/// (`arm3dGap.ts`), to the pixel: one high on the canvas lies high in the target's rows, clamped to it.
@Test @MainActor func theHandsBoxOnTheArmsTargetCountsItsRowsUpFromTheBottomAsGLDoes() {
    // `box` in `drawArm3DGap`, as written there.
    func web(_ x0: Double, _ y0: Double, _ x1: Double, _ y1: Double, _ pad: Double, _ toBuffer: Double, _ w: Double, _ h: Double) -> MTLScissorRect? {
        let bx0 = max(0, ((x0 - pad) * toBuffer).rounded(.down)), bx1 = min(w, ((x1 + pad) * toBuffer).rounded(.up))
        let by0 = max(0, (h - (y1 + pad) * toBuffer).rounded(.down)), by1 = min(h, (h - (y0 - pad) * toBuffer).rounded(.up))
        return bx1 > bx0 && by1 > by0 ? MTLScissorRect(x: Int(bx0), y: Int(by0), width: Int(bx1 - bx0), height: Int(by1 - by0)) : nil
    }
    func same(_ a: MTLScissorRect?, _ b: MTLScissorRect?) -> Bool {
        a.map { [$0.x, $0.y, $0.width, $0.height] } == b.map { [$0.x, $0.y, $0.width, $0.height] }
    }
    var seen = 0
    for (x0, y0, x1, y1) in [(120.3, 40.7, 260.2, 180.9), (10.0, 700.25, 90.5, 905.0), (-30.0, -12.0, 40.0, 30.0), (600.0, 850.0, 720.0, 990.0), (300.0, 2000.0, 320.0, 2100.0)] {
        for pad in [0.0, 7.5, 31.25] {
            for toBuffer in [1.0, 1.093, 0.5] {
                let got = Arm3D.View.handBox(x0: x0, y0: y0, x1: x1, y1: y1, pad: pad, toBuffer: toBuffer, width: 686, height: 915)
                #expect(same(got, web(x0, y0, x1, y1, pad, toBuffer, 686, 915)), "\(x0) \(y0) \(x1) \(y1) out by \(pad), × \(toBuffer)")
                if got != nil { seen += 1 }
            }
        }
    }
    #expect(seen > 30, "\(seen) boxes on the target")
    // High on the canvas, high in the rows: its last row the target's top.
    #expect(same(Arm3D.View.handBox(x0: 100, y0: 0, x1: 200, y1: 50, pad: 0, toBuffer: 1, width: 686, height: 915), MTLScissorRect(x: 100, y: 865, width: 100, height: 50)))
}

/// Drawn into the arm's own target its rows go up from the bottom (`targetRows`, as GL's do), into her frame down from the
/// top, into her canvas up from the bottom again (`rows(.canvas)`, as ANGLE draws the web's canvas); a triangle faces the
/// same way into each, so the faces each pass culls (the outline's back faces pushed out) and the sleeve's `front_facing`
/// are the web's.
@Test @MainActor func aFaceDrawnUpsideDownIntoTheArmsTargetFacesAsItDoesOnHerFrame() {
    #expect(Arm3D.View.targetRows == -1 && Arm3D.View.frameRows == 1)
    // Front facing as the pipeline has it: wound counter-clockwise in clip space (y up) when front faces wind so.
    func faces(_ tri: [SIMD2<Double>], _ rows: Double, _ into: Arm3D.View.Into) -> Bool {
        let clip = tri.map { SIMD2($0.x / 400 * 2 - 1, (1 - $0.y / 300 * 2) * rows) }
        let area = (clip[1].x - clip[0].x) * (clip[2].y - clip[0].y) - (clip[2].x - clip[0].x) * (clip[1].y - clip[0].y)
        return (area > 0) == (Arm3D.View.frontFace(into) == .counterClockwise)
    }
    for tri in [[SIMD2(10.0, 10.0), SIMD2(10, 200), SIMD2(300, 10)], [SIMD2(10.0, 10.0), SIMD2(300, 10), SIMD2(10, 200)]] {
        let onFrame = faces(tri, Arm3D.View.frameRows, .frame)
        #expect(faces(tri, Arm3D.View.targetRows, .msaa) == onFrame, "\(tri) into the four-sample target")
        #expect(faces(tri, Arm3D.View.targetRows, .plain) == onFrame, "\(tri) into a one-sample one")
        #expect(faces(tri, Arm3D.View.rows(.canvas), .canvas) == onFrame, "\(tri) into her canvas, upside down")
    }
    #expect(Arm3D.View.rows(.canvas) == Arm3D.View.targetRows && Arm3D.View.rows(.frame) == Arm3D.View.frameRows)
    // (Her frame's own: wound counter-clockwise on the canvas as seen, rows down, it faces front.)
    #expect(faces([SIMD2(10, 10), SIMD2(10, 200), SIMD2(300, 10)], Arm3D.View.frameRows, .frame))
}

/// The arm's shaders are taken by the device, and none reads a picture at a level worked out from derivatives taken apart
/// (`gradient2d`): what GL's `texture` reads, the GPU's own level, as the web's is.
@Test func theArmsShadersAreTakenAndNoneReadsAPictureAtALevelFromDerivativesTakenApart() throws {
    #expect(!Arm3D.Shaders.source.contains("gradient2d") && !Arm3D.Shaders.source.contains("dfdx") && !Arm3D.Shaders.source.contains("dfdy"))
    guard let device = MTLCreateSystemDefaultDevice() else {
        #expect(ProcessInfo.processInfo.environment["MYRIAD_REQUIRE_GPU"] == nil, "MYRIAD_REQUIRE_GPU is set but there is no Metal device")
        return
    }
    _ = try device.makeLibrary(source: Arm3D.Shaders.source, options: nil)
}
