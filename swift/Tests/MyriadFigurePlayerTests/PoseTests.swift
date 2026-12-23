import Foundation
import Metal
import Testing
@testable import MyriadFigurePlayer

// Her poses (pose.ts, poseFrame.ts) held to the TypeScript player's: rust/fixtures/pose-oracle.json, from
// rust/scripts/pose-oracle.ts. Their JSON, what is between two, whose they are, what is taken of a frame and what is drawn
// again. The Rust port holds itself to the same file (rust/src/tests/tests_pose.rs).

let poseRepository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL

func poseOracle() throws -> JSONValue { try JSONValue.parse(String(contentsOf: poseRepository.appending(path: "rust/fixtures/pose-oracle.json"), encoding: .utf8)) }

extension JSONValue {
    fileprivate var flag: Bool? { if case .bool(let on) = self { on } else { nil } }
    fileprivate mutating func put(_ path: ArraySlice<JSONValue>, _ value: JSONValue?) throws {
        let key = try #require(path.first), rest = path.dropFirst()
        if case .array(var list) = self {
            let at = Int(try #require(key.finiteNumber))
            if at == -1 {
                // A layer added on top: a copy of the one named `copy`, with the rest of it.
                var given = try #require(value).object
                let from = given.removeValue(forKey: "copy")
                var layer = try #require(list.first { $0["name"] == from }).object
                layer.merge(given) { _, new in new }
                layer["z"] = .number(Double(list.count))
                list.append(.object(layer))
            } else if rest.isEmpty { list[at] = try #require(value) } else { try list[at].put(rest, value) }
            self = .array(list)
        } else if case .object(var fields) = self {
            let name = try #require(key.string)
            if rest.isEmpty { fields[name] = value } else { var held = fields[name] ?? .null; try held.put(rest, value); fields[name] = held }
            self = .object(fields)
        } else { Issue.record("nothing at \(key)") }
    }
}

/// The basic driving, asking for the thinking sticker as `level` says.
struct Thinking: RigDriving, Sendable {
    var basic = RigBasicDriving(random: { 0.5 })
    var level = 0.0
    var current: RigDriver { basic.current }
    var closedEyes: RigClosedEyePresentation { basic.closedEyes }
    var irisRebound: RigIrisRebound { basic.irisRebound }
    var spinnerLevel: Double { level }
    mutating func step(elapsed: Double, time: Double) { basic.step(elapsed: elapsed, time: time) }
    func measure(_ document: RigPlaybackDocument) -> RigBasicFigure { basic.measure(document) }
    mutating func bind(_ measured: RigBasicFigure, profile: RigMotionEnvelope.Profile, layers: [RigFeatureLayer]) { basic.bind(measured, profile: profile, layers: layers) }
    func measureCapabilities(_ document: RigPlaybackDocument, body: RigBoundBody) -> [String] { basic.measureCapabilities(document, body: body) }
    mutating func bindCapabilities(_ capabilities: [String]) { basic.bindCapabilities(capabilities) }
}

/// The packages' players, as made, by figure and changes: binding a modelled arm bakes its textures, which a debug build is slow at.
@MainActor private var made: [String: RigFigurePlayer<Thinking>] = [:]

/// The case's package: its figure with its `changes` made to it, and its picture.
func posedPackage(_ of: JSONValue) throws -> (playback: Data, atlas: Data) {
    let dir = poseRepository.appending(path: try #require(of["figure"].string))
    var playback = try JSONValue.parse(String(contentsOf: dir.appending(path: "manifest.json"), encoding: .utf8))["anime25dPlayback"]
    for change in of["changes"].array { try playback.put(change.array[0].array[...], change.array.count > 1 ? change.array[1] : nil) }
    return try (JSONEncoder().encode(playback), Data(contentsOf: dir.appending(path: "atlas.png")))
}

/// Her player of the case's package (its figure with its `changes` made to it), held still.
@MainActor func posedPlayer(_ of: JSONValue) throws -> RigFigurePlayer<Thinking> {
    let figure = try #require(of["figure"].string), name = "\(figure) \(of["changes"])"
    if let made = made[name] {
        // (Their elbows' turn is the one thing copies of her share: not yet drawn, they have none.)
        for side in made.scene.modelled.sides { for gesture in side.side.gestures { gesture.bound.elbowTwist.value = nil } }
        return made
    }
    let (playback, atlas) = try posedPackage(of), asset = try RigPreviewAsset(playbackData: playback, atlasData: atlas)
    var player = try RigFigurePlayer(asset: asset, driving: Thinking())
    player.driving.basic.set(Dictionary(uniqueKeysWithValues: ["breathing", "torsoBreath", "hairWind", "idleSway", "autoBlink", "followPointer", "talking"].map { ($0, .bool(false)) }))
    made[name] = player
    return player
}

/// Moves her through one of the case's `stretches`, each frame `seen`; the last one.
@discardableResult @MainActor func movePosed(_ player: inout RigFigurePlayer<Thinking>, _ stretch: JSONValue, _ seen: (RigSceneMotion.Frame) throws -> Void = { _ in }) throws -> RigSceneMotion.Frame {
    player.driving.basic.set(stretch["driver"].object)
    player.driving.level = stretch["spinner"].finiteNumber ?? 0
    var last: RigSceneMotion.Frame?
    let delta = stretch["delta"].finiteNumber ?? 1.0 / 60
    for _ in 0..<Int(try #require(stretch["frames"].finiteNumber)) { last = try player.tick(delta); try seen(last!) }
    return try #require(last)
}

@Test func aPoseReadsAndWritesAsTheTypeScriptPlayerReadsAndWritesIt() throws {
    let oracle = try poseOracle()
    #expect(oracle["read"].array.count > 20)
    for of in oracle["read"].array {
        let given = try #require(of["given"].string)
        do { #expect(try FigurePose(json: given).json() == of["text"].string, "\(given)") } catch FigurePoseError.version(let version) {
            #expect(version == of["version"].string, "\(given)")
        } catch FigurePoseError.unreadable { #expect(of["unreadable"] != .null, "\(given)") }
    }
    #expect(FigurePoseError.version("3").errorDescription == "This pose is of version 3; this player reads versions 1, 2.")
    for pose in oracle["cases"].array.flatMap(\.["poses"].array) {
        let text = try #require(pose.string)
        #expect(try FigurePose(json: text).json() == text, "a pose of the TypeScript player's, written again")
    }
}

/// What the TypeScript player reads of JSON and this port says it cannot (swift/README.md): no player writes any of it.
@Test func jsonThisPortDoesNotReadIsUnreadable() throws {
    func nested(_ deep: Int) -> String { "{\"version\":2,\"a\":" + String(repeating: "[", count: deep - 1) + String(repeating: "]", count: deep - 1) + "}" }
    for text in ["{\"version\":2,\"a\":\"\\ud800\"}", nested(128)] { #expect(throws: FigurePoseError.unreadable, "\(text)") { try FigurePose(json: text) } }
    _ = try FigurePose(json: nested(127))
    #expect(try FigurePose(json: "{\"version\":2,\"a\":1e400}").json() == "{\"a\":{\"number\":\"Infinity\"},\"version\":2}")
}

@Test func aPoseOfVersion1ReadsAsItIsNow() throws {
    let text = try String(contentsOf: poseRepository.appending(path: "src/fixtures/pose-v1.json"), encoding: .utf8)
    let was = try JSONValue.parse(text)["driver"], pose = try FigurePose(json: text)
    #expect(pose.driver("headYaw") == was["angleX"].finiteNumber)
    #expect(pose.driverSwitch("torsoBreath") == was["idle"].flag && pose.driverSwitch("hairWind") == was["idle"].flag && pose.driverSwitch("breathing") == true)
    #expect(pose.driver("angleX") == nil && pose.driverSwitch("idle") == nil)
    #expect(try FigurePose(json: pose.json()).json() == pose.json())
}

/// A text's length in UTF-16 and its FNV-1a over code points, as the oracle tells one too long to keep.
private func digest(_ text: String) -> String {
    var hash: UInt32 = 0x811C_9DC5
    for c in text.unicodeScalars { hash = (hash ^ c.value) &* 0x0100_0193 }
    return "\(text.utf16.count)-\(String(hash, radix: 16))"
}

@Test func betweenTwoPosesIsWhatTheTypeScriptPlayerHasBetweenThem() throws {
    let oracle = try poseOracle()
    for of in oracle["blends"].array {
        let a = try FigurePose(json: try #require(of["a"].string)), b = try FigurePose(json: try #require(of["b"].string))
        #expect(FigurePose.blend(a, b, of["share"].finiteNumber ?? .nan).json() == of["out"].string, "\(of["share"]) of the way")
    }
    #expect(oracle["wholeBlends"].array.count > 5)
    for of in oracle["wholeBlends"].array {
        let poses = oracle["cases"].array[Int(try #require(of["case"].finiteNumber))]["poses"].array, from = Int(try #require(of["from"].finiteNumber))
        let a = try FigurePose(json: try #require(poses[from].string)), b = try FigurePose(json: try #require(poses[from + 1].string))
        #expect(digest(FigurePose.blend(a, b, try #require(of["share"].finiteNumber)).json()) == of["out"].string, "\(of)")
    }
}

/// Every number is written as the TypeScript player writes it, and reads back as itself.
@Test func numbersAreWrittenAsTheTypeScriptPlayerWritesThem() throws {
    let numbers = try poseOracle()["numbers"].array
    #expect(numbers.count > 300)
    for number in numbers {
        let text = try #require(number.string)
        #expect(RigJS.number(try #require(Double(text))) == text)
    }
}

// On the main thread, these: they share the players made, and her renderer is the main thread's.
@Test @MainActor func herPosesAreToldAsTheTypeScriptPlayerTellsThem() throws {
    for of in try poseOracle()["cases"].array {
        var her = try posedPlayer(of)
        #expect(her.getPose() == nil, "none before a frame")
        _ = try her.tick(1.0 / 60)
        #expect(her.getPose()?.figure == of["key"].string, "\(of["name"])")
    }
}

/// How far hers may be from the TypeScript player's, by what it is: pixels of the canvas, or shares and angles.
private let place = 2e-3, share = 1e-4

/// Each number of `ours` near `theirs`, and everything else the same.
func nearPose(_ ours: PoseValue?, _ theirs: PoseValue?, _ within: Double, _ what: String) {
    switch (ours, theirs) {
    case (.null, .null): break
    case (.bool(let a), .bool(let b)): #expect(a == b, "\(what)")
    case (.text(let a), .text(let b)): #expect(a == b, "\(what)")
    case (.u16(let a), .u16(let b)): #expect(a == b, "\(what)")
    case (.number(let a), .number(let b)): #expect(a == b || abs(a - b) <= within, "\(what): \(a) for \(b)")
    case (.f32(let a), .f32(let b)):
        #expect(a.count == b.count, "\(what)")
        let off = zip(a, b).map { Double(abs($0 - $1)) }.max() ?? 0
        #expect(off <= within, "\(what): \(off) off")
    case (.list(let a), .list(let b)):
        #expect(a.count == b.count, "\(what)")
        for (i, (a, b)) in zip(a, b).enumerated() { nearPose(a, b, within, "\(what) \(i)") }
    case (.record(let a), .record(let b)):
        #expect(Set(a.keys) == Set(b.keys), "\(what)")
        for (key, a) in a {
            let within = switch key.string {
            case "joints", "foot", "corners", "pos", "sides", "x", "y", "size", "nodes": place
            // (The map back to the drawing: its shifts are pixels.)
            case "toDrawn": 0.02
            default: within
            }
            // (Only a drawn arm turns its elbow: `drawnPosesAreTheTypeScriptPlayers`.)
            if key.string != "twist" { nearPose(a, b[key], within, "\(what) \(key.string)") }
        }
    default: Issue.record("\(what): not of one kind")
    }
}

/// What is taken of her is what the TypeScript player takes: the same lists of the same lengths, each number near its.
@Test @MainActor func aPoseTakenOfHerIsTheTypeScriptPlayers() throws {
    for of in try poseOracle()["cases"].array where !of["poses"].array.isEmpty {
        var her = try posedPlayer(of)
        for (k, theirs) in of["poses"].array.enumerated() {
            try movePosed(&her, of["stretches"].array[k])
            let ours = try #require(her.getPose()).value, theirs = try FigurePose(json: try #require(theirs.string)), what = "\(of["name"].string ?? "") \(k)"
            for key in ["version", "figure", "time", "driver", "frame", "order", "mouth", "browOverHair", "sticker", "arms"] { nearPose(ours[key], theirs.value[key], share, "\(what) \(key)") }
            nearPose(ours["collar"], theirs.value["collar"], place, "\(what) collar")
            let count = try #require(ours["layers"]?.list).count
            // (Where a hidden layer was when last seen is no part of her.)
            for i in 0..<count {
                let a = ours["layers"]!.list![i], b = try #require(theirs.value["layers"]?.list)[i]
                #expect(a["vertices"]?.isNull == b["vertices"]?.isNull, "\(what) layer \(i)")
                for key in ["opacity", "behindFace", "multiply"] { nearPose(a[key], b[key], share, "\(what) layer \(i) \(key)") }
                if let opacity = b["opacity"]?.number, opacity >= 0.004 {
                    nearPose(a["vertices"], b["vertices"], place, "\(what) layer \(i) vertices")
                    nearPose(a["transform"], b["transform"], place, "\(what) layer \(i) transform")
                }
            }
            #expect(her.poseFrame(theirs) != nil, "\(what): hers too")
        }
    }
}

/// A `value` changed as the oracle's `change` says.
private func changed(_ value: PoseValue, _ change: String) throws -> PoseValue {
    switch (change, value) {
    case ("null", _): .null
    case ("text", _): .text("other")
    case ("list", _): .list([.number(0)])
    case ("endless", _): .number(.infinity)
    case ("nan", .number): .number(.nan)
    case ("nan", .f32(let v)): .f32(v.enumerated().map { $0.offset == 0 ? .nan : $0.element })
    case ("nan", .u16(let v)): .u16(v.enumerated().map { $0.offset == 0 ? .max : $0.element })
    case ("none", .f32): .f32([])
    case ("none", .u16): .u16([])
    case ("none", .list): .list([])
    case ("shorter", .f32(let v)): .f32(v.dropLast())
    case ("shorter", .u16(let v)): .u16(v.dropLast())
    case ("shorter", .list(let v)): .list(v.dropLast())
    case ("longer", .f32(let v)): .f32(v + [0])
    case ("longer", .u16(let v)): .u16(v + [0])
    // (Nothing to say twice: a hole, which is not one of them.)
    case ("longer", .list(let v)): .list(v + [v.last ?? .null])
    default: throw FigureError.invalid("\(change) of \(value)")
    }
}

extension PoseValue {
    fileprivate func changed(at path: ArraySlice<JSONValue>, _ change: String) throws -> PoseValue {
        guard let key = path.first else { return try MyriadFigurePlayerTests.changed(self, change) }
        let rest = path.dropFirst(), gone = rest.isEmpty && change == "missing"
        if case .record(var fields) = self {
            let name = RigRawJSON.Key(try #require(key.string)), held = try #require(fields[name])
            fields[name] = gone ? nil : try held.changed(at: rest, change)
            return .record(fields)
        }
        var list = try #require(self.list)
        let at = Int(try #require(key.finiteNumber))
        if gone { list.remove(at: at) } else { list[at] = try list[at].changed(at: rest, change) }
        return .list(list)
    }
}

/// A pose changed at any place of it is drawn, or not, as the TypeScript player draws it or does not.
@Test @MainActor func aPoseNotOfHerWholeIsNotDrawn() throws {
    var told = 0
    for of in try poseOracle()["cases"].array where !of["refusals"].array.isEmpty {
        var her = try posedPlayer(of)
        _ = try her.tick(1.0 / 60)
        let whole = try FigurePose(json: try #require(of["poses"].array.last?.string))
        #expect(her.poseFrame(whole) != nil, "\(of["name"])")
        for refusal in of["refusals"].array {
            let pose = FigurePose(try whole.value.changed(at: refusal["path"].array[...], try #require(refusal["change"].string)))
            #expect((her.poseFrame(pose) != nil) == refusal["fits"].flag, "\(of["name"]): \(refusal)")
            told += 1
        }
    }
    #expect(told > 500)
}

/// Frames drawn into a target half her canvas's size, read back.
@MainActor private final class Screen {
    let renderer: RigSceneRenderer, target: MTLTexture
    init(_ bindings: RigSceneBindings) throws {
        let device = try #require(MTLCreateSystemDefaultDevice()), canvas = bindings.geometry.artwork.document.pixelCanvas
        renderer = try RigSceneRenderer(bindings: bindings, device: device)
        let description = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: Int(canvas.width / 2), height: Int(canvas.height / 2), mipmapped: false)
        description.usage = [.renderTarget, .shaderRead]; description.storageMode = .shared
        target = try #require(device.makeTexture(descriptor: description))
    }
    @discardableResult func draw(_ frame: RigSceneMotion.Frame) throws -> [UInt8] {
        let commands = try renderer.makeCommandBuffer()
        try renderer.encode(frame, to: target, commandBuffer: commands)
        commands.commit(); commands.waitUntilCompleted()
        var pixels = [UInt8](repeating: 0, count: target.width * target.height * 4)
        target.getBytes(&pixels, bytesPerRow: target.width * 4, from: MTLRegionMake2D(0, 0, target.width, target.height), mipmapLevel: 0)
        return pixels
    }
}

/// A pose written before it said how her brows show through her hair and how far an arm has to go between two gestures is
/// drawn with her brows as they show now, and an arm as one that is there.
@Test @MainActor func aPoseWrittenBeforeItSaidSoIsDrawnAsItWasThen() throws {
    let of = try #require(try poseOracle()["cases"].array.first { $0["name"].string == "a gesture giving way to another on slow frames" })
    var her = try posedPlayer(of)
    let theirs = try FigurePose(json: try #require(of["poses"].array[1].string))
    try movePosed(&her, .object(["driver": .object(["browLift": .number(0.9)]), "frames": .number(30)]))
    func without(_ key: String, _ value: PoseValue) throws -> PoseValue {
        guard case .record(var fields) = value else { return value }
        #expect(fields.removeValue(forKey: RigRawJSON.Key(key)) != nil, "\(key)")
        return .record(fields)
    }
    guard case .record(var fields) = try without("browOverHair", theirs.value) else { return }
    fields[RigRawJSON.Key("arms")] = .list(try #require(theirs.value["arms"]?.list).map { arm in
        guard case .record(var arm) = arm else { return arm }
        for key in ["now", "leaving"] { arm[RigRawJSON.Key(key)] = try without("switching", try #require(arm[RigRawJSON.Key(key)])) }
        return .record(arm)
    })
    let old = try FigurePose(json: FigurePose(.record(fields)).json())
    let new = try #require(her.poseFrame(theirs)), then = try #require(her.poseFrame(old))
    #expect(new.browsOverHair == 0 && then.browsOverHair > 0.2, "her brows as they show now")
    #expect(new.arms.contains { $0.frame.switching > 0.3 } && then.arms.allSatisfy { $0.frame.switching == 0 }, "there")
}

/// A pose kept, written and read again draws the very frame it was taken of, whatever she has been drawn in since; and
/// she goes on as if it had not been drawn.
@Test @MainActor func aPoseDrawnAgainIsTheFrameItWasTakenOfAndLeavesHerAsSheWas() throws {
    for of in try poseOracle()["cases"].array where !of["poses"].array.isEmpty {
        let name = of["name"].string ?? ""
        var her = try posedPlayer(of), beside = try posedPlayer(of)
        let screen = try Screen(her.scene.bindings)
        var kept: [(pose: FigurePose, frame: RigSceneMotion.Frame, picture: [UInt8])] = []
        for stretch in of["stretches"].array {
            var frame = try movePosed(&her, stretch) { try screen.draw($0) }
            frame.glints = []
            kept.append((try FigurePose(json: try #require(her.getPose()).json()), frame, try screen.draw(frame)))
            try movePosed(&beside, stretch)
        }
        let on = JSONValue.object(["driver": .object(["headYaw": .number(-0.7), "jaw": .number(0.9), "mouthRound": .number(0), "handPointR": .number(1), "browLift": .number(-0.9)]), "frames": .number(5)])
        try movePosed(&her, on) { try screen.draw($0) }
        try movePosed(&beside, on)
        for (k, (pose, frame, picture)) in kept.enumerated() {
            let shown = try #require(her.poseFrame(pose), "\(name) \(k)")
            for (a, b) in zip(frame.layers, shown.layers) where a.opacity >= 0.004 { #expect(a.positions == b.positions && a.transform == b.transform && a.multiply == b.multiply, "\(name) \(k) layer \(a.id)") }
            // (What shows of an arm says little of one that rests under another: told again, it is the pose's.)
            func told(_ arms: PoseValue?) -> String { FigurePose(.record(["arms": arms ?? .null])).json() }
            #expect(told(her.scene.modelled.taken(shown.arms)) == told(pose.value["arms"]), "\(name) \(k): her arms")
            #expect(shown.arms.allSatisfy { $0.bound.elbowTwist.value == $0.twist }, "\(name) \(k): an elbow's turn")
            #expect(try screen.draw(shown) == picture, "\(name) \(k): the picture")
        }
        for _ in 0..<3 {
            let a = try her.tick(1.0 / 60), b = try beside.tick(1.0 / 60)
            #expect(a.layers.map(\.positions) == b.layers.map(\.positions) && a.layers.map(\.transform) == b.layers.map(\.transform) && a.mouthTexture?.pixels == b.mouthTexture?.pixels, "\(name): she goes on")
        }
    }
}

/// With every frame drawn, her modelled arms' elbows turn as the TypeScript player's, and a pose says so.
@Test @MainActor func drawnPosesAreTheTypeScriptPlayers() throws {
    let of = try #require(try poseOracle()["cases"].array.first { $0["name"].string == "her modelled arms" })
    var her = try posedPlayer(of)
    let screen = try Screen(her.scene.bindings)
    for (k, theirs) in of["poses"].array.enumerated() {
        try movePosed(&her, of["stretches"].array[k]) { try screen.draw($0) }
        func twists(_ pose: FigurePose) -> [Double] { (pose.value["arms"]?.list ?? []).compactMap { $0["now"]?["twist"]?.number } }
        let ours = twists(try #require(her.getPose())), theirs = twists(try FigurePose(json: try #require(theirs.string)))
        #expect(ours.count == theirs.count && !ours.isEmpty)
        for (a, b) in zip(ours, theirs) { #expect(abs(a - b) < 1e-3, "stretch \(k): an elbow turned \(a) for \(b)") }
    }
}

/// A package taken in place of hers has no frame yet, and draws no pose of the other's.
@Test @MainActor func aPackageTakenInPlaceOfHersHasNoPoseYet() throws {
    let cases = try poseOracle()["cases"].array
    var her = try posedPlayer(cases[0])
    _ = try her.tick(1.0 / 60)
    let pose = try #require(her.getPose())
    try her.replace(bindings: try posedPlayer(cases[2]).scene.bindings)
    #expect(her.getPose() == nil && her.poseFrame(pose) == nil)
}

/// A pose of hers with joints as far off as a number goes is drawn as it can be, and breaks nothing.
@Test @MainActor func aPoseWithJointsFarOffIsDrawnWithoutFailing() throws {
    let of = try #require(try poseOracle()["cases"].array.first { $0["name"].string == "her modelled arms" })
    var her = try posedPlayer(of)
    let screen = try Screen(her.scene.bindings)
    try movePosed(&her, of["stretches"].array[0])
    let whole = try JSONValue.parse(try #require(her.getPose()).json())
    func with(_ value: JSONValue, _ path: ArraySlice<String>, _ to: JSONValue) -> JSONValue {
        guard let key = path.first else { return to }
        if let i = Int(key) { var list = value.array; list[i] = with(list[i], path.dropFirst(), to); return .array(list) }
        var fields = value.object; fields[key] = with(fields[key] ?? .null, path.dropFirst(), to); return .object(fields)
    }
    // Each joint as it is, or as far before her or behind her as a number goes: their distances overflow.
    for far in [1e308, 1e160] {
        for which in 1..<27 {
            var pose = whole
            let joints = ["arms", "0", "now", "joints"]
            for (joint, at) in [("s", which % 3), ("e", which / 3 % 3), ("w", which / 9)] where at > 0 { pose = with(pose, (joints + [joint, "2"])[...], .number(at == 1 ? far : -far)) }
            // (Her wrist over her upper arm, where the forearm is laid in front of it.)
            for axis in 0..<2 { pose = with(pose, (joints + ["w", "\(axis)"])[...], whole["arms"].array[0]["now"]["joints"]["s"].array[axis]) }
            _ = try screen.draw(try #require(her.poseFrame(FigurePose(json: pose.json())), "every number a number"))
        }
    }
}

/// Her layers are drawn in the pose's order (her legs' passing), not in her package's.
@Test @MainActor func aPoseIsDrawnInItsOwnOrder() throws {
    var her = try posedPlayer(try #require(try poseOracle()["cases"].array.first))
    _ = try her.tick(1.0 / 60)
    let pose = try #require(her.getPose()), own = try #require(her.poseFrame(pose)?.order)
    guard case .record(var fields) = pose.value, case .u16(let order)? = fields[RigRawJSON.Key("order")] else { Issue.record("a pose's order"); return }
    fields[RigRawJSON.Key("order")] = .u16(Array(order.dropFirst(3) + order.prefix(3)))
    #expect(her.poseFrame(FigurePose(.record(fields)))?.order == Array(own.dropFirst(3) + own.prefix(3)))
}
