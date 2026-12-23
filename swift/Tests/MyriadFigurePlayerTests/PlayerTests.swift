import CoreGraphics
import Foundation
import ImageIO
import Metal
import Testing
import UniformTypeIdentifiers
@testable import MyriadFigurePlayer

// Every playback here is made up in the test: a face, two mouths and one eye on a 300 × 400 canvas. A whole
// package's bones and meshes are an app's compiler's to make; the player reads the playback it carries.

private func layer(_ name: String, _ role: String, side: String? = nil, fade: String? = nil, _ rect: [Double]) -> JSONValue {
    .object(["name": .string(name), "role": .string(role), "group": .string("head"), "side": side.map(JSONValue.string) ?? .null,
             "fade": fade.map(JSONValue.string) ?? .null, "phys": .null, "x": .number(rect[0]), "y": .number(rect[1]), "w": .number(rect[2]), "h": .number(rect[3]),
             "z": .number(0), "depth": .number(1), "atlas": .object(["x": .number(0), "y": .number(0), "w": .number(0.5), "h": .number(0.5)]), "strands": .array([])])
}

func playback(_ layers: [JSONValue], version: Double = 7) throws -> Data {
    func point(_ x: Double, _ y: Double) -> JSONValue { .object(["x": .number(x), "y": .number(y)]) }
    func numbers(_ fields: [String: Double]) -> JSONValue { .object(fields.mapValues(JSONValue.number)) }
    let anchors: JSONValue = .object([
        "bodyPivot": point(150,400), "neckPivot": point(150,220), "neckBottom": .number(240), "neckTop": .number(200), "faceScale": .number(1),
        "face": numbers(["x0": 90, "x1": 210, "y0": 60, "y1": 200, "cx": 150, "cy": 130]),
        "mouth": numbers(["x0": 140, "x1": 160, "y0": 170, "y1": 180, "cx": 150, "cy": 175]),
        "eyeL": numbers(["x0": 100, "x1": 140, "y0": 100, "y1": 120, "icx": 120, "icy": 110, "closeY": 114]),
        "eyeR": numbers(["x0": 160, "x1": 200, "y0": 100, "y1": 120, "icx": 180, "icy": 110, "closeY": 114])])
    // The mouth as its anchor's bounds (no drawn mouth to measure), the chest as a guess from the canvas, and the
    // head's and torso's volumes as the anchors would derive them.
    func json<T: Encodable>(_ value: T) throws -> JSONValue { try JSONDecoder().decode(JSONValue.self, from: JSONEncoder().encode(value)) }
    let mouth = RigMouthProfile.analyze(layers: [], frame: .init(x: 0, y: 0, width: 300, height: 400),
                                        fallback: try JSONDecoder().decode(RigFacialAnchor.self, from: JSONEncoder().encode(anchors["mouth"])))
    let shell = try JSONValue.parse(#"""
        {"version": 1, "source": "anchor-derived", "enabled": true, "blend": 0.5,
         "head": {"centerX": 150, "centerY": 130, "radiusX": 110, "radiusY": 120, "radiusZ": 90},
         "hair": {"centerX": 150, "centerY": 120, "radiusX": 125, "radiusY": 135, "radiusZ": 95, "frontGap": 0.18, "frontBulge": 1, "backDepth": 0.35, "crownRound": 0.22,
                  "hairlinePin": {"enabled": false, "mode": "rectangle", "centerX": 0, "centerY": -0.45, "halfWidth": 1.1, "halfHeight": 0.32, "feather": 0.06}},
         "faceProfile": {"enabled": true, "startY": 60, "endY": 200,
                         "points": [{"v": 0.06, "z": 0.1}, {"v": 0.45, "z": 0.02}, {"v": 0.6, "z": 0.3}, {"v": 0.7, "z": 0.06}, {"v": 0.9, "z": 0.14}]},
         "torso": {"enabled": true, "blend": 0.5, "centerX": 150, "radiusX": 80, "radiusZ": 50}}
        """#)
    return try JSONEncoder().encode(JSONValue.object(["kind": .string("anime-2.5d-rig"), "version": .number(version), "engine": .string("Anime2.5DRig"),
                                                     "pixelCanvas": .object(["width": .number(300), "height": .number(400)]), "anchors": anchors, "layers": .array(layers),
                                                     "mouthProfile": try json(mouth), "chestProfile": try json(RigChestProfile(centerX: 150, centerY: 320, radiusX: 60, radiusY: 40)),
                                                     "shellProfile": shell]))
}

let sampleLayers = [
    layer("face","face",[0,0,300,400]),
    layer("mouth-close","mouth-close",fade: "mouthClose",[140,170,20,10]),
    layer("mouth-open","mouth-open",fade: "mouthOpen",[140,170,20,10]),
    layer("eyewhite-L","eyewhite",side: "L",fade: "eyeOpen",[100,100,40,20]),
    layer("irides-L","irides",side: "L",fade: "eyeOpen",[110,100,20,20]),
    layer("eye-close-L","eye-close",side: "L",fade: "eyeClose",[100,100,40,20]),
]

func png(width: Int, height: Int) throws -> Data {
    let context = try #require(CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                                         space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
    context.setFillColor(CGColor(red: 0.9, green: 0.7, blue: 0.6, alpha: 1)); context.fill(CGRect(x: 0, y: 0, width: width, height: height))
    let data = NSMutableData()
    let destination = try #require(CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil))
    CGImageDestinationAddImage(destination, try #require(context.makeImage()), nil)
    #expect(CGImageDestinationFinalize(destination))
    return data as Data
}

@Test func theContractIsTheRepositorysOwn() throws {
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    let shipped = try Data(contentsOf: RigContract.url()), upstream = try Data(contentsOf: repository.appendingPathComponent("contracts/merope_rig_contract.json"))
    #expect(shipped == upstream)
    #expect(try RigContract.read()["characterAsset"]["profiles"]["bust"]["rig"]["maxRigidArmRotationDegrees"].finiteNumber != nil)
}

@Test func jsonNumbersPast2To53KeepTheirDigits() throws {
    #expect(try JSONValue.parse("9007199254740992") == .number(9_007_199_254_740_992))
    #expect(try JSONValue.parse("9007199254740993") == .integer("9007199254740993"))
    #expect(try JSONValue.parse("-9007199254740993").json() == "-9007199254740993")
    #expect(try JSONValue.parse("1.5").finiteNumber == 1.5)
    #expect(throws: EncodingError.self) { try JSONValue.integer("123456789012345678901234567890").json() }
    #expect(try JSONValue.parse(#"{"a":[1,"b",null,true]}"#)["a"].array.count == 4)
}

@Test func numbersAreWrittenAndMeasuredAsJavaScriptDoes() {
    for (value,text) in [(0.0,"0"),(-0.0,"0"),(1.0,"1"),(-2.5,"-2.5"),(1e21,"1e+21"),(1e-7,"1e-7"),(123456.789,"123456.789"),(0.000001,"0.000001"),(.nan,"NaN"),(-.infinity,"-Infinity")] {
        #expect(RigJS.number(value) == text)
    }
    #expect(RigJS.hypot(3,4) == 5)
    #expect(RigJS.hypot(.infinity,.nan) == .infinity)
    #expect(RigJS.hypot(.nan,1).isNaN)
    #expect(RigJS.hypot() == 0)
    #expect(RigJS.trim("\u{feff}\u{3000} a b \u{2028}") == "a b")
    #expect(RigDriverMath.unit(.nan) == 0 && RigDriverMath.unit(2) == 1 && RigDriverMath.bounded(-3,-1,1) == -1)
    #expect(RigBitmap.round(-0.5) == 0 && RigBitmap.round(2.5) == 3)
}

@Test func aSkeletonNamesOnlyItsOwnJoints() {
    let joint = RigSkeletonPlayback.Joint(x: 1, y: 2, score: 0.9)
    #expect(RigSkeletonPlayback(model: "pose", joints: ["nose": joint, "wristL": joint, "heelR": joint]).valid)
    #expect(!RigSkeletonPlayback(model: "pose", joints: ["tail": joint]).valid)
    #expect(!RigSkeletonPlayback(model: "", joints: [:]).valid)
    #expect(!RigSkeletonPlayback(model: "pose", joints: ["nose": .init(x: .nan, y: 0, score: 1)]).valid)
}

@Test func whatAPackageShowsIsReadFromItsLayers() {
    let layers = [RigAssetCapabilities.Layer(id: "a25d-eye-left-closed", slot: "eye-left", variant: "closed"),
                  .init(id: "a25d-eye-right-closed", slot: "eye-right", variant: "closed"),
                  .init(id: "accent-blush-1"), .init(id: "glove", role: "handwear", side: "left")]
    #expect(RigAssetCapabilities.has("blink", layers: layers))
    #expect(RigAssetCapabilities.has("blush", layers: layers))
    #expect(RigAssetCapabilities.has("rigid-left-arm-fragment", layers: layers))
    #expect(!RigAssetCapabilities.has("rigid-right-arm-fragment", layers: layers))
    #expect(!RigAssetCapabilities.has("mouth-shapes", layers: layers))
}

@Test func onlyAVersion7PlaybackIsRead() throws {
    let atlas = try png(width: 64, height: 64)
    let asset = try RigPreviewAsset(playbackData: playback(sampleLayers), atlasData: atlas)
    #expect(asset.document.layers.count == sampleLayers.count)
    #expect(throws: (any Error).self) { try RigPreviewAsset(playbackData: playback(sampleLayers, version: 6), atlasData: atlas) }
    #expect(throws: (any Error).self) { try RigPreviewAsset(playbackData: playback([layer("face","face",[0,0,-1,1])]), atlasData: atlas) }
    #expect(throws: (any Error).self) { try RigPreviewAsset(playbackData: Data(#"{"schemaVersion":1}"#.utf8), atlasData: atlas) }
}

/// Version 9 has version 8's identity, and pieces (format.md §5.14), played as §5.14.5 says (PieceTests): the same layers
/// again, each with its piece; version 8 carries no piece the player reads.
@Test func aVersion9PlaybackIsReadAsItsLayers() throws {
    let atlas = try png(width: 64, height: 64)
    func written(_ version: Int) throws -> Data {
        var document = try #require(JSONSerialization.jsonObject(with: playback(sampleLayers)) as? [String: Any])
        document["engine"] = nil
        document["kind"] = "myriad-figure"
        document["version"] = version
        document["credits"] = [["name": "Anime2.5DRig"]]
        document["pieces"] = ["version": 1, "pieces": [["id": "skin", "label": "皮肤", "kind": "body", "source": "ai-vision"]]]
        var layers = try #require(document["layers"] as? [[String: Any]])
        layers[0]["piece"] = "skin"
        document["layers"] = layers
        return try JSONSerialization.data(withJSONObject: document)
    }
    let asset = try RigPreviewAsset(playbackData: written(9), atlasData: atlas)
    #expect(asset.document.version == .v9)
    #expect(asset.document.layers.count == sampleLayers.count)
    #expect(try asset.runtimeDocument().layers[0].piece == "skin")
    #expect(try RigPreviewAsset(playbackData: written(8), atlasData: atlas).runtimeDocument().layers[0].piece == nil)
    #expect(try RigPreviewAsset(playbackData: written(10), atlasData: atlas).runtimeDocument().layers[0].piece == "skin")
    #expect(throws: (any Error).self) { try RigPreviewAsset(playbackData: written(11), atlasData: atlas) }
}

@Test @MainActor func herFigureStepsAndIsDrawnFromAFrameOfDriving() throws {
    let asset = try RigPreviewAsset(playbackData: playback(sampleLayers), atlasData: png(width: 64, height: 64))
    var scene = try RigSceneMotion(bindings: asset.prepareSceneBindings())
    var driver = RigDriver(), time = 0.0
    let closed = RigClosedEyePresentation(layers: scene.document.features)
    var first: [SIMD2<Float>]? = nil, moved = false
    for i in 0..<30 {
        time += 1.0 / 30; driver.angleX = sin(Double(i) / 5); driver.mouthOpen = Double(i % 10) / 10
        let input = RigPhysicalMotion.Input(driver: driver, time: time)
        try scene.step(input, elapsed: 1.0 / 30)
        let frame = try scene.present(physical: input, visible: .init(driver: driver, time: time, irisRebound: .init(), closedEyes: closed))
        #expect(frame.layers.allSatisfy { $0.positions.allSatisfy { $0.x.isFinite && $0.y.isFinite } })
        let face = try #require(frame.layers.first?.positions)
        if let first { moved = moved || face != first } else { first = face }
    }
    #expect(moved)
}

@Test @MainActor func notBreathingSheHoldsAtMidBreathAndEasesBackIn() throws {
    // bodyFrames.ts `breathWeight`: a figure made with `breathing` off starts still at mid-breath; switched on, the breath
    // eases in at 3 a second, and the head and body bob as much of it as has come through.
    let asset = try RigPreviewAsset(playbackData: playback(sampleLayers), atlasData: png(width: 64, height: 64))
    var scene = try RigSceneMotion(bindings: asset.prepareSceneBindings())
    var driver = RigDriver(), time = 0.0
    driver.breathing = false
    for _ in 0..<40 {
        time += 1.0 / 60
        try scene.step(RigPhysicalMotion.Input(driver: driver, time: time), elapsed: 1.0 / 60)
        #expect(scene.physics.breathWeight == 0)
        #expect(scene.secondary.bodyBreathOffset == 1 && abs(scene.secondary.headBreathOffset - 0.8) < 1e-12)
    }
    driver.breathing = true
    time += 1.0 / 60
    try scene.step(RigPhysicalMotion.Input(driver: driver, time: time), elapsed: 1.0 / 60)
    let w = try #require(scene.physics.breathWeight)
    #expect(abs(w - (1 - exp(-3.0 / 60))) < 1e-12)
    #expect(abs(scene.secondary.bodyBreathOffset - 2 * (0.5 + 0.5 * sin(time * .pi * 2 / 3.4) * w)) < 1e-12)
    for _ in 0..<600 { time += 1.0 / 60; try scene.step(RigPhysicalMotion.Input(driver: driver, time: time), elapsed: 1.0 / 60) }
    #expect(scene.physics.breathWeight == 1)
    // A host steps her posture before her physics, with the weight that step comes to (the reference's same substep).
    driver.breathing = false
    let next = scene.physics.breath(after: driver, elapsed: 1.0 / 60)
    time += 1.0 / 60; try scene.step(RigPhysicalMotion.Input(driver: driver, time: time), elapsed: 1.0 / 60)
    #expect(scene.physics.breathWeight == next && abs(next - exp(-3.0 / 60)) < 1e-12)
    for _ in 0..<600 { time += 1.0 / 60; try scene.step(RigPhysicalMotion.Input(driver: driver, time: time), elapsed: 1.0 / 60) }
    #expect(scene.physics.breathWeight == 0)
    // Set as any switch is: by a patch, and carried to the driver as followed.
    var patched = RigDriver()
    patched.apply(["breathing": .bool(false)])
    #expect(!patched.breathing && RigDriver.sanitize(["breathing": .bool(false)])["breathing"] == .bool(false))
    var followed = RigDriver()
    followed.copyAutomation(from: patched)
    #expect(!followed.breathing)
}

@Test @MainActor func herFrameIsDrawnIntoATexture() throws {
    guard let device = MTLCreateSystemDefaultDevice() else {
        // No GPU here: nothing to draw with. CI sets MYRIAD_REQUIRE_GPU so a runner without one fails instead.
        #expect(ProcessInfo.processInfo.environment["MYRIAD_REQUIRE_GPU"] == nil, "MYRIAD_REQUIRE_GPU is set but there is no Metal device")
        return
    }
    let asset = try RigPreviewAsset(playbackData: playback(sampleLayers), atlasData: png(width: 64, height: 64))
    let bindings = try asset.prepareSceneBindings()
    var scene = try RigSceneMotion(bindings: bindings)
    let renderer = try RigSceneRenderer(bindings: bindings, device: device)
    let input = RigPhysicalMotion.Input(driver: RigDriver(), time: 0.5)
    try scene.step(input, elapsed: 1.0 / 60)
    let frame = try scene.present(physical: input, visible: .init(driver: RigDriver(), time: 0.5, irisRebound: .init(), closedEyes: RigClosedEyePresentation(layers: scene.document.features)))
    let description = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: 150, height: 200, mipmapped: false)
    description.usage = [.renderTarget, .shaderRead]; description.storageMode = .shared
    let target = try #require(device.makeTexture(descriptor: description))
    let commands = try renderer.makeCommandBuffer()
    try renderer.encode(frame, to: target, commandBuffer: commands)
    commands.commit(); commands.waitUntilCompleted()
    #expect(commands.status == .completed)
    var pixels = [UInt8](repeating: 0, count: 150 * 200 * 4)
    target.getBytes(&pixels, bytesPerRow: 150 * 4, from: MTLRegionMake2D(0, 0, 150, 200), mipmapLevel: 0)
    #expect(pixels.contains { $0 != 0 })   // Her face covers the canvas: something is drawn.
}

// docs/driver.json is the TypeScript driver written out (driverManifest()); this player keeps some fields under their
// version 1 keys, which the manifest gives as `poseV1Key`: a key is matched on those first, then on a name among the
// fields that keep theirs.
@Test func everyDriverKeyRestsAndRangesAsTheDriverManifestSays() throws {
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    let manifest = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: repository.appending(path: "docs/driver.json"))) as? [String: Any])
    let numbers = try #require(manifest["numbers"] as? [[String: Any]])
    let rest = RigDriver()
    var matched = Set<String>()
    for key in RigDriver.Key.allCases {
        let field = try #require(numbers.first { $0["poseV1Key"] as? String == key.rawValue }
            ?? numbers.first { $0["poseV1Key"] == nil && $0["name"] as? String == key.rawValue }, "\(key.rawValue) is not in docs/driver.json")
        let value = { (what: String) in (field[what] as? NSNumber)?.doubleValue }
        #expect(rest[keyPath: key.path] == value("rest"), "\(key.rawValue) rest")
        #expect(key.limits.lowerBound == value("min") && key.limits.upperBound == value("max"), "\(key.rawValue) range")
        matched.insert(try #require(field["name"] as? String))
    }
    // And the other way: every number in it is one key here, so it is the whole list (docs/engine-export.md §3).
    let lacking = Set(numbers.compactMap { $0["name"] as? String }).subtracting(matched)
    #expect(lacking.isEmpty, "docs/driver.json has numbers this player has no key for: \(lacking)")
}

@Test func armVariantIsRigidAttachmentUnlessSwayingOrOtherFade() throws {
    #expect(RigLayerSemantics.rigidAttachment(role: "arm-variant", fade: "armVariant", phys: nil))
    #expect(RigLayerSemantics.rigidAttachment(role: "arm-variant", fade: "", phys: ""))
    #expect(RigLayerSemantics.rigidAttachment(role: "objects", fade: "armVariant", phys: ""))
    #expect(!RigLayerSemantics.rigidAttachment(role: "arm-variant", fade: "eyeOpen", phys: nil))
    #expect(!RigLayerSemantics.rigidAttachment(role: "topwear", fade: "armVariant", phys: nil))
    #expect(!RigLayerSemantics.rigidAttachment(role: "arm-variant", fade: "armVariant", phys: "hair"))
    #expect(RigLayerSemantics.resolved(name: "arm-variant", role: "arm-variant", group: "head") == (role: "arm-variant", group: "body"))
    #expect(RigLayerSemantics.resolved(name: "arm-variant-hand", role: "arm-variant-hand", group: "body") == (role: "arm-variant-hand", group: "head"))
    #expect(RigLayerMount.of(role: "arm-variant", fade: "armVariant", phys: nil, mount: "torso")?.roles == ["topwear"])
    #expect(RigLayerMount.of(role: "topwear", fade: "armVariant", phys: nil, mount: "torso") == nil)
    let docData = try playback(sampleLayers + [
        layer("topwear", "topwear", [20, 180, 260, 220]),
        layer("arm-wave-L", "arm-variant", side: "L", fade: "armVariant", [40, 190, 40, 80]),
    ])
    let asset = try RigPreviewAsset(playbackData: docData, atlasData: png(width: 64, height: 64))
    let bindings = try asset.prepareSceneBindings()
    let armIndex = try #require(bindings.geometry.layers.firstIndex { $0.entry.source.role == "arm-variant" })
    #expect(bindings.geometry.layers[armIndex].entry.source.group == "body")
    #expect(bindings.geometry.layers[armIndex].entry.source.rigidAttachment)
    #expect(bindings.layers[armIndex].policy.deformationExtensions.contains("rigid-surface-attachment"))
    #expect(!bindings.layers[armIndex].policy.localDynamic)
    #expect(bindings.layers[armIndex].local.secondary.poseCorrections == nil)
}

/// deformationDependencies.test.ts: a head turned or nodded is a change, of its turn alone; a keyed iris depends on it.
@Test func aHeadTurnedOrNoddedIsAChangeOfItsTurnAlone() throws {
    let morph = RigMouthMorph(centerX: 10,centerY: 20,width: 30,height: 12,openMix: 0,wide: 0,round: 0,narrow: 0,openCenterY: 20,openHeight: 12)
    var changes = RigDeformationCache.Changes()
    func capture(_ turn: (amount: Double, nod: Double)?) throws -> Int { try changes.capture(driver: RigDriver(),morph: morph,jawDrop: 0,jawOpen: 0,stylized: nil,headTurn: turn) }
    let (turn, time) = (RigDeformationCache.turn, RigDeformationCache.time)
    #expect(try capture(nil) == RigDeformationCache.all)
    #expect(try capture((0,0)) == time, "no turn is as none")
    #expect(try capture((0.4,0)) == turn | time)
    #expect(try capture((0.4,0)) == time)
    #expect(try capture((0.4,-0.2)) == turn | time)
    #expect(try capture(nil) == turn | time)
    let iris = RigDeformationCache.Input(baseRole: "eye",fade: nil,shaderGlobalTransform: true,localDynamic: true,upstreamFeatureKind: .iris,expressionDeformationKind: nil,mouthDeformationKind: nil,keyedGaze: true)
    #expect(RigDeformationCache.dependencies(iris) == RigDeformationCache.eye | turn)
    let unkeyed = RigDeformationCache.Input(baseRole: "eye",fade: nil,shaderGlobalTransform: true,localDynamic: true,upstreamFeatureKind: .iris,expressionDeformationKind: nil,mouthDeformationKind: nil,keyedGaze: false)
    #expect(RigDeformationCache.dependencies(unkeyed) == RigDeformationCache.eye)
    let notCarried = RigDeformationCache.Input(baseRole: "eye",fade: nil,shaderGlobalTransform: false,localDynamic: true,upstreamFeatureKind: .iris,expressionDeformationKind: nil,mouthDeformationKind: nil,keyedGaze: true)
    #expect(RigDeformationCache.dependencies(notCarried) == 0, "worked out every frame")
}

/// deformationDependencies.test.ts: all a drawn eye takes hers by (eyeTakeover) moves her eyes.
@Test func allADrawnEyeTakesHersByMovesHerEyes() throws {
    let morph = RigMouthMorph(centerX: 10,centerY: 20,width: 30,height: 12,openMix: 0,wide: 0,round: 0,narrow: 0,openCenterY: 20,openHeight: 12)
    for key in [\RigDriver.eyeDizzy, \.eyeCry, \.eyeSqueeze, \.silly, \.maniac] {
        var changes = RigDeformationCache.Changes(), d = RigDriver()
        d.silly = 0.6
        _ = try changes.capture(driver: d,morph: morph,jawDrop: 0,jawOpen: 0,stylized: nil)
        d[keyPath: key] = 0.8
        #expect(try changes.capture(driver: d,morph: morph,jawDrop: 0,jawOpen: 0,stylized: nil) & RigDeformationCache.eye != 0, "\(key)")
    }
}
