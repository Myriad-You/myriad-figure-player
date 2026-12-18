import Foundation
import Testing
@testable import MyriadFigurePlayer

// A package taken in place of hers (`RigFigurePlayer.replace`) against the TypeScript player's `replaceLivePackage`:
// rust/fixtures/swap-oracle.json (rust/scripts/swap-oracle.ts) is the test figure, given a sleeve, driven two seconds
// and one second in replaced by the same figure given a torso standing off her neck and turn keys of her face and front
// hair, every layer as drawn at frames before the swap and after it, and the thinking sticker its driving asked for
// across it, every frame. `-standing` has both packages standing; `-from-bare` and `-from-standing` have a bust taken
// after one with no sleeve or one that stood, and only its sleeve; `-from-smaller` and `-from-larger` after one drawn
// smaller or larger, and her sleeve, a brow and her top; `-from-man` and `-to-man` the same
// where a chest is off, as a man's is, in the first or the next. The Rust port holds itself to the same files.

private func swapOracle(_ name: String = "swap-oracle") throws -> [String: Any] {
    let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../rust/fixtures/\(name).json").standardizedFileURL
    return try #require(try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
}

/// The two packages the oracle played (their playbacks): as `packages` has them whole, or the test figure given its
/// `sleeve`, then that given its `neckDepth`, `turnKeyforms` and the layer `added`; the first alone without it or
/// standing, as `first` has it.
private func swapPackages(_ oracle: [String: Any]) throws -> (first: RigPreviewAsset, next: RigPreviewAsset) {
    if let whole = oracle["packages"] as? [String: Any] {
        func asset(_ which: String) throws -> RigPreviewAsset {
            try RigPreviewAsset(playbackData: JSONSerialization.data(withJSONObject: try #require(whole[which])), atlasData: try testFigureAtlas())
        }
        return (try asset("first"), try asset("next"))
    }
    let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../src/fixtures/test-figure/manifest.json").standardizedFileURL
    let manifest = try #require(try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
    var playback = try #require(manifest["anime25dPlayback"] as? [String: Any])
    // A layer added on top as `given` says: a copy of its layer `from`, with the rest of `given`.
    func add(_ given: Any?) throws {
        var layers = try #require(playback["layers"] as? [[String: Any]]), given = try #require(given as? [String: Any])
        let from = try #require(given.removeValue(forKey: "from") as? String)
        var layer = try #require(layers.first { $0["name"] as? String == from })
        layer.merge(given) { _, new in new }
        layer["z"] = layers.count
        layers.append(layer)
        playback["layers"] = layers
    }
    try add(oracle["sleeve"])
    // Standing, with both packages on the canvas's bottom.
    if let ground = oracle["groundY"] {
        var anchors = try #require(playback["anchors"] as? [String: Any])
        anchors["groundY"] = ground
        playback["anchors"] = anchors
    }
    var alone = playback
    if let how = oracle["first"] as? [String: Any] {
        if let ground = how["groundY"] {
            var anchors = try #require(alone["anchors"] as? [String: Any])
            anchors["groundY"] = ground
            alone["anchors"] = anchors
        } else {
            alone["layers"] = Array(try #require(alone["layers"] as? [[String: Any]]).dropLast())
        }
    }
    let first = try RigPreviewAsset(playbackData: JSONSerialization.data(withJSONObject: alone), atlasData: try testFigureAtlas())
    var shell = try #require(playback["shellProfile"] as? [String: Any]), torso = try #require(shell["torso"] as? [String: Any])
    torso["neckDepth"] = oracle["neckDepth"]
    shell["torso"] = torso
    playback["shellProfile"] = shell
    playback["turnKeyforms"] = oracle["turnKeyforms"]
    try add(oracle["added"])
    let next = try RigPreviewAsset(playbackData: JSONSerialization.data(withJSONObject: playback), atlasData: try testFigureAtlas())
    return (first, next)
}

/// The basic driving, asking for the thinking sticker as `level` says (the basic driving's own never does).
private struct Spinning: RigDriving, Sendable {
    var basic: RigBasicDriving
    var level = 0.0
    var current: RigDriver { basic.current }
    var closedEyes: RigClosedEyePresentation { basic.closedEyes }
    var irisRebound: RigIrisRebound { basic.irisRebound }
    var spinnerLevel: Double { level }
    mutating func step(elapsed: Double, time: Double) { basic.step(elapsed: elapsed, time: time) }
    func measure(_ document: RigPlaybackDocument) -> RigBasicFigure { basic.measure(document) }
    mutating func bind(_ measured: RigBasicFigure, profile: RigMotionEnvelope.Profile, layers: [RigFeatureLayer]) { basic.bind(measured, profile: profile, layers: layers) }
}

/// How far a drawn vertex may be from the TypeScript player's, px: both are doubles, written to 1e-4 here
/// (`verticesDrawn`) and 1e-5 there (seen: 5e-5).
private let placeTolerance = 2e-4

// On the main thread: binding a package takes more stack than a test task's thread has, in a debug build.
@Test @MainActor func aPackageReplacedMidMotionGoesOnAsTheTypeScriptPlayerGoesOn() throws {
    try replacedMidMotion(try swapOracle())
}

/// The same with both packages standing (`swap-oracle-standing.json`): her arms hang from her bones.
@Test @MainActor func aStandingPackageReplacedMidMotionSwingsHerArmsOnAsTheTypeScriptPlayerDoes() throws {
    try replacedMidMotion(try swapOracle("swap-oracle-standing"))
}

/// Each side's pendulum and the lead and follow of her lift go on in a package that shows nothing of them, and the next
/// package's sleeve from there: from a bust with no sleeve, and from her standing, her arm only hanging.
@Test(arguments: ["swap-oracle-from-bare", "swap-oracle-from-standing"]) @MainActor func aSleeveGoesOnFromAPackageThatHadNoneOrStood(_ name: String) throws {
    try replacedMidMotion(try swapOracle(name))
}

/// From where her shoulders, chest and chin were on a package drawn smaller or larger, nothing of her is flung.
@Test(arguments: ["swap-oracle-from-smaller", "swap-oracle-from-larger"]) @MainActor func aPackageAfterOneDrawnSmallerOrLargerGoesOnAsTheTypeScriptPlayerGoesOn(_ name: String) throws {
    try replacedMidMotion(try swapOracle(name))
}

/// A chest that did not move says nothing of how the next one moves, and one that is not to takes nothing on.
@Test(arguments: ["swap-oracle-from-man", "swap-oracle-to-man"]) @MainActor func aPackageWhoseChestIsOffTakesHerPlaceAndGivesItUpAsTheTypeScriptPlayerHasIt(_ name: String) throws {
    try replacedMidMotion(try swapOracle(name))
}

/// A chest off between two that are on takes none of the first's motion to the last (`carryChestSpring` with no scale): her
/// top goes as after one that never moved. After a chest that was on, it goes on as that was moving.
@Test @MainActor func aChestOffBetweenTwoThatAreOnLeavesTheNextAtRest() throws {
    let oracle = try swapOracle("swap-oracle-from-man"), (man, woman) = try swapPackages(oracle)
    /// Her top in the frames after the second of two swaps, the packages taken in turn while her head and body go.
    func top(_ first: RigPreviewAsset, _ second: RigPreviewAsset) throws -> [[Double]] {
        var player = try RigFigurePlayer(asset: first, random: { 0.5 }), seen: [[Double]] = []
        player.driving.set(["headYaw": .number(0.9), "headPitch": .number(0.8), "bodyLean": .number(0.6)])
        for frame in 0..<40 {
            if frame == 20 { player.driving.set(["headYaw": .number(-0.9), "headPitch": .number(-0.8), "bodyLean": .number(-0.6)]) }
            if frame == 26 { try player.replace(asset: second) }
            if frame == 32 { try player.replace(asset: woman) }
            let drawn = try verticesDrawn(player.tick(1.0 / 60), scene: player.scene)
            if frame >= 32 { seen.append(try #require(drawn.first { $0["name"] as? String == "topwear" }?["drawn"] as? [Double])) }
        }
        return seen
    }
    func apart(_ a: [[Double]], _ b: [[Double]]) -> Double { zip(a.joined(), b.joined()).map { abs($0 - $1) }.max() ?? .infinity }
    let between = try top(woman, man), still = try top(man, man), moving = try top(woman, woman)
    #expect(apart(between, still) == 0, "\(apart(between, still)) px from one that never moved")
    #expect(apart(moving, still) > 0.1, "\(apart(moving, still)) px: her chest was to be moving")
}

@MainActor private func replacedMidMotion(_ oracle: [String: Any]) throws {
    let swapAt = try #require(oracle["swapAt"] as? Int), dt = oracleNumber(oracle["dt"])
    let (first, next) = try swapPackages(oracle)
    // Nothing in it is random; seeded as the oracle's all the same.
    final class Seed: @unchecked Sendable { var value = 1.0 }
    let seed = Seed()
    let random: @Sendable () -> Double = { seed.value = (seed.value * 16807).truncatingRemainder(dividingBy: 2147483647); return seed.value / 2147483647 }
    var player = try RigFigurePlayer(asset: first, driving: Spinning(basic: RigBasicDriving(random: random)))
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
    let docs = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: repository.appending(path: "docs/driver.json"))) as? [String: Any])
    // Each frame the driver whole, as the oracle's page sets it: every number at rest but those the frame moves.
    var rest: [String: JSONValue] = [:]
    for field in try #require(docs["numbers"] as? [[String: Any]]) { rest[try #require(field["name"] as? String)] = .number(oracleNumber(field["rest"])) }
    for (name, on) in try #require(oracle["switches"] as? [String: Bool]) { rest[name] = .bool(on) }
    let frames = try #require(oracle["frames"] as? [[String: Any]]), spinner = try #require(oracle["spinner"] as? [Double])
    let samples = try #require(oracle["samples"] as? [[String: Any]]), stickers = try #require(oracle["stickers"] as? [Any])
    let brows = try #require(oracle["brows"] as? [Double]), dts = try #require(oracle["dts"] as? [Double])
    var next_ = 0, before = Worst(), after = Worst(), sticker = Worst(), shown = 0, raised = 0.0
    for (index, numbers) in frames.enumerated() {
        if index == swapAt { try player.replace(asset: next) }
        // A frame may set a switch besides, for it alone.
        var patch = rest
        for (name, value) in numbers {
            // JSON's true and false, not a number that is 0 or 1.
            let flag = CFGetTypeID(value as CFTypeRef) == CFBooleanGetTypeID()
            patch[name] = flag ? .bool(try #require(value as? Bool)) : .number(oracleNumber(value))
        }
        player.driving.basic.set(patch)
        player.driving.level = spinner[index]
        let frame = try player.tick(dts[index])
        // How far her brows show through her hair.
        raised = max(raised, brows[index])
        #expect(abs(frame.browsOverHair - brows[index]) < 1e-4, "frame \(index): her brows show \(frame.browsOverHair) for \(brows[index])")
        // The thinking sticker, every frame: how far it shows, and where on the canvas.
        if let theirs = stickers[index] as? [String: Any] {
            let ours = try #require(frame.thinkingSticker, "frame \(index): no sticker for \(theirs)")
            shown += 1
            for (what, here, there, within) in [("amount", ours.amount, oracleNumber(theirs["amount"]), 1e-4), ("x", ours.x, oracleNumber(theirs["x"]), placeTolerance),
                                                ("y", ours.y, oracleNumber(theirs["y"]), placeTolerance), ("size", ours.size, oracleNumber(theirs["size"]), 1e-4)] {
                sticker.see(abs(here - there) / within, "frame \(index) \(what)")
                #expect(abs(here - there) < within, "frame \(index): its \(what) \(here) for \(there)")
            }
        } else {
            #expect(frame.thinkingSticker == nil, "frame \(index): a sticker of \(frame.thinkingSticker?.amount ?? 0) for none")
        }
        guard next_ < samples.count, samples[next_]["frame"] as? Int == index else { continue }
        let sample = samples[next_]
        next_ += 1
        let drawn = Dictionary(verticesDrawn(frame, scene: player.scene).map { ($0["name"] as! String, $0) }, uniquingKeysWith: { a, _ in a })
        let theirs = try #require(sample["layers"] as? [[String: Any]])
        // Every layer shown here is one shown there (of those it reports, when it reports only some: `lone`).
        let shownThere = Set(theirs.filter { oracleNumber($0["opacity"]) >= 0.004 }.compactMap { $0["name"] as? String })
        for (name, ours) in drawn where oracle["lone"] == nil && oracleNumber(ours["opacity"]) >= 0.004 && !name.hasPrefix("eyewhite") {
            #expect(shownThere.contains(name), "frame \(index): \(name) shown at \(oracleNumber(ours["opacity"])), hidden there")
        }
        for layer in theirs {
            let name = try #require(layer["name"] as? String), opacity = oracleNumber(layer["opacity"])
            // Not drawn there, so not placed anew: where it stands does not show; hidden here too.
            guard opacity >= 0.004 || name.hasPrefix("eyewhite") else {
                #expect(drawn[name].map { oracleNumber($0["opacity"]) < 0.004 } ?? true, "frame \(index): \(name) shown here, hidden there")
                continue
            }
            let ours = try #require(drawn[name], "frame \(index): \(name) is drawn")
            #expect(abs(oracleNumber(ours["opacity"]) - opacity) < 1e-3, "frame \(index) \(name): opacity \(oracleNumber(ours["opacity"])) for \(opacity)")
            guard opacity > 0 else { continue }
            let here = try #require(ours["drawn"] as? [Double]), there = try #require(layer["drawn"] as? [Any]).map(oracleNumber)
            try #require(here.count == there.count, "frame \(index) \(name): vertex count")
            for k in stride(from: 0, to: here.count, by: 2) {
                let off = max(abs(here[k] - there[k]), abs(here[k + 1] - there[k + 1]))
                if index < swapAt { before.see(off, "frame \(index) \(name) vertex \(k / 2)") } else { after.see(off, "frame \(index) \(name) vertex \(k / 2)") }
                #expect(off < placeTolerance, "frame \(index) \(name) vertex \(k / 2): (\(here[k]), \(here[k + 1])) for (\(there[k]), \(there[k + 1]))")
            }
        }
    }
    #expect(next_ == samples.count, "every sample reached")
    #expect(shown > 60 && raised > 0.3, "\(shown) frames with a sticker, her brows shown \(raised) at most")
    print("swap: worst before \(before), after \(after); sticker \(sticker) of its bound")
}

/// Her driving is measured anew on the package she takes (`measurePackage`): a bust replaced by a standing figure is
/// driven as one.
@Test @MainActor func herDrivingTakesTheNextPackageAsItIs() throws {
    let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../src/fixtures/test-figure/manifest.json").standardizedFileURL
    let manifest = try #require(try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
    var playback = try #require(manifest["anime25dPlayback"] as? [String: Any])
    let bust = try RigPreviewAsset(playbackData: JSONSerialization.data(withJSONObject: playback), atlasData: try testFigureAtlas())
    var anchors = try #require(playback["anchors"] as? [String: Any])
    anchors["groundY"] = (playback["pixelCanvas"] as? [String: Any])?["height"]
    playback["anchors"] = anchors
    let standing = try RigPreviewAsset(playbackData: JSONSerialization.data(withJSONObject: playback), atlasData: try testFigureAtlas())
    var player = try RigFigurePlayer(asset: bust, random: { 0.5 })
    #expect(!player.driving.figure.standing && player.scene.standing == nil)
    try player.replace(asset: standing)
    #expect(player.driving.figure.standing)
    #expect(player.scene.standing != nil)
}

/// An arm or a soft volume (an iris's, `RigIrisRebound`) saved before either knew of a swap still reads, and goes on.
@Test func anArmOrAVolumeSavedBeforeSwapsWereKnownStillReads() throws {
    func old<T: Codable>(_ value: T) throws -> T {
        var saved = try #require(JSONSerialization.jsonObject(with: JSONEncoder().encode(value)) as? [String: Any])
        for key in T.self == RigArmPendulum.self ? ["hasSupport", "unposed"] : ["unposed"] { #expect(saved.removeValue(forKey: key) != nil) }
        return try JSONDecoder().decode(T.self, from: JSONSerialization.data(withJSONObject: saved))
    }
    var arm = try RigArmPendulum(outward: .left), volume = RigJellyVolume(tuning: .sleeve)
    for i in 0..<20 {
        let x = Double(i * i)
        arm.step(.init(open: 0.5, sway: 0, bodyRoll: 0, dynamic: true), support: .init(x: x, y: 0, reach: 400), elapsed: 1 / 60)
        volume.step(anchorX: 0, anchorY: x, axisX: 0, axisY: 1, length: 200, elapsed: 1 / 60, dynamic: true)
    }
    arm.changeSupport()
    volume.changeElement(from: 200, to: 300)
    var oldArm = try old(arm), oldVolume = try old(volume)
    #expect(oldArm.angle == arm.angle && arm.angle != 0)
    #expect(oldVolume.stretch == volume.stretch && volume.stretch != 0)
    // Held still from here on, each moves as the one that was never saved does: neither takes its new place for a move.
    for _ in 0..<60 {
        for k in 0..<2 {
            var (a, v) = k == 0 ? (arm, volume) : (oldArm, oldVolume)
            a.step(.init(open: 0.5, sway: 0, bodyRoll: 0, dynamic: true), support: .init(x: 900, y: 0, reach: 400), elapsed: 1 / 60)
            v.step(anchorX: 0, anchorY: 900, axisX: 0, axisY: 1, length: 300, elapsed: 1 / 60, dynamic: true)
            if k == 0 { (arm, volume) = (a, v) } else { (oldArm, oldVolume) = (a, v) }
        }
        #expect(oldArm.angle == arm.angle && oldVolume.stretch == volume.stretch)
    }
}

// A package taken in place of another (bodyFrames.ts `bind`, `moved`): what of her is made anew starts where the pose
// she is taken in holds it, not at rest or as drawn to be flung toward it. Her first package starts as ever.

/// hairChain.test.ts: a lock made to hang still hangs the way it hangs now from where its first steps find its root, and
/// is not swung by the jump.
@Test func aLockMadeToHangStillHangsTheWayItHangsNowFromWhereItsFirstStepsFindItsRoot() throws {
    let hung = RigHairChain.Tuning(omega: 12, damping: 0.9, carry: 0.55, tipStiffness: 0.6, drag: 3, hang: 0.3, limit: 0.79)
    var settled = try RigHairChain(rootX: 10, rootY: 20, tipX: 10, tipY: 320, links: 5)
    for _ in 0..<600 { settled.step(rootX: 40, rootY: 50, tuning: hung, windX: 0, elapsed: 1.0 / 60) }
    var chain = try RigHairChain(rootX: 10, rootY: 20, tipX: 10, tipY: 320, links: 5)
    chain.hanging = 2
    // Its first step finds the root where bones not yet posed have it; its second, where they put it.
    chain.step(rootX: 10, rootY: 20, tuning: hung, windX: 0, elapsed: 1.0 / 60)
    chain.step(rootX: 40, rootY: 50, tuning: hung, windX: 0, elapsed: 1.0 / 60)
    #expect(chain.hanging == 0)
    for _ in 0..<60 {
        chain.step(rootX: 40, rootY: 50, tuning: hung, windX: 0, elapsed: 1.0 / 60)
        for i in 0...5 {
            #expect(abs(chain.x[i] - settled.x[i]) < 1e-6 && abs(chain.y[i] - settled.y[i]) < 1e-6, "x\(i) \(chain.x[i]) \(settled.x[i])")
            #expect(abs(chain.offsetX[i] - settled.offsetX[i]) < 1e-5)
        }
    }
    // Left to itself, a new lock hangs as drawn and swings toward that.
    var drawn = try RigHairChain(rootX: 10, rootY: 20, tipX: 10, tipY: 320, links: 5)
    drawn.step(rootX: 10, rootY: 20, tuning: hung, windX: 0, elapsed: 1.0 / 60)
    drawn.step(rootX: 40, rootY: 50, tuning: hung, windX: 0, elapsed: 1.0 / 60)
    drawn.step(rootX: 40, rootY: 50, tuning: hung, windX: 0, elapsed: 1.0 / 60)
    #expect(abs(drawn.x[5] - settled.x[5]) > 20)
    // (A chain stored before it hangs as ever.)
    var saved = try #require(JSONSerialization.jsonObject(with: JSONEncoder().encode(chain)) as? [String: Any])
    #expect(saved.removeValue(forKey: "hanging") != nil)
    #expect(try JSONDecoder().decode(RigHairChain.self, from: JSONSerialization.data(withJSONObject: saved)).hanging == 0)
}

/// earwearPhysics.test.ts: an earring made to hang still hangs as it rests from where its first two frames find its
/// host, not swung by the jump; a repeat of a frame does not count.
@Test func anEarringMadeToHangStillHangsAsItRestsFromWhereItsFirstTwoFramesFindItsHost() {
    let anchor = SIMD2(10.0, 5.0)
    func matrix(_ tx: Float = 0, _ roll: Float = 0) -> [Float] { [cos(roll), sin(roll), 0, -sin(roll), cos(roll), 0, tx, 0, 1] }
    var settled = RigEarwearPhysics(length: 100, faceHeight: 450, side: 1), rest = matrix(20, 0.4)
    for i in 0..<600 { rest = matrix(20, 0.4); settled.apply(anchor: anchor, matrix: &rest, time: Double(i) / 60, yaw: 0, nod: 0, enabled: true) }
    var p = RigEarwearPhysics(length: 100, faceHeight: 450, side: 1)
    p.hangStill()
    var m = matrix()
    p.apply(anchor: anchor, matrix: &m, time: 0, yaw: 0, nod: 0, enabled: true)
    m = matrix()
    p.apply(anchor: anchor, matrix: &m, time: 0, yaw: 0, nod: 0, enabled: true)
    #expect(p.hanging == 1)
    for i in 1..<60 {
        m = matrix(20, 0.4)
        p.apply(anchor: anchor, matrix: &m, time: Double(i) / 60, yaw: 0, nod: 0, enabled: true)
        // Where the spring below rests: a share of the host's roll, and no pitch.
        if i == 1 { #expect(abs(p.roll - 0.4 * 0.15) < 1e-6 && p.pitch == 0 && p.hanging == 0) }
        for k in 0..<9 { #expect(abs(m[k] - rest[k]) < 1e-5, "frame \(i) m\(k) \(m[k]) \(rest[k])") }
    }
    // Left to itself, it starts carried as drawn and swings.
    var q = RigEarwearPhysics(length: 100, faceHeight: 450, side: 1)
    m = matrix()
    q.apply(anchor: anchor, matrix: &m, time: 0, yaw: 0, nod: 0, enabled: true)
    m = matrix(20, 0.4)
    q.apply(anchor: anchor, matrix: &m, time: 1.0 / 60, yaw: 0, nod: 0, enabled: true)
    #expect(abs(m[3] - rest[3]) > 0.05)
    // Without physics it is not held: it rests on its host as ever.
    var off = RigEarwearPhysics(length: 100, faceHeight: 450, side: 1)
    off.hangStill()
    m = matrix(20, 0.4)
    off.apply(anchor: anchor, matrix: &m, time: 0, yaw: 0, nod: 0, enabled: false)
    #expect(off.hanging == 2 && abs(off.roll - Double(Float(0.4))) < 1e-6)
}

/// partSway.test.ts, bodySwap.test.ts: taken in place of another, a region hangs where the posed bones hold it, not
/// trailing their first pose; her skirt and knees start where her lean holds them. Two steps, the first on bones not
/// yet posed.
@Test func takenInPlaceOfAnotherHerSwaysSkirtAndKneesSettleForTwoSteps() throws {
    let part = RigPlaybackDocument.Part(name: "hem", layer: "topwear", separate: false, box: [0, 100, 100, 300], anchor: [50, 100], bone: "chest", motion: .sway, material: "fabric", stiffness: 0.3, weight: 0.5)
    let profile = RigPlaybackDocument.PartProfile(source: "ai-vision", parts: [part])
    var sways = RigPartSway.State(profile), pose = RigFigureSkeleton.Pose()
    sways.takeUnposed()
    sways.step(elapsed: 1.0 / 60, pose: pose, dynamic: true)
    #expect(sways.settling == 1)
    pose.chest.tx = 30
    sways.step(elapsed: 1.0 / 60, pose: pose, dynamic: true)
    #expect(sways.settling == 0)
    for _ in 0..<10 {
        sways.step(elapsed: 1.0 / 60, pose: pose, dynamic: true)
        #expect(sways.lags[0] == 0)
    }
    // Left to itself, it trails the bones from their first pose.
    var own = RigPartSway.State(profile)
    pose.chest.tx = 0
    own.step(elapsed: 1.0 / 60, pose: pose, dynamic: true)
    pose.chest.tx = 30
    own.step(elapsed: 1.0 / 60, pose: pose, dynamic: true)
    #expect(own.lags[0] < -1, "\(own.lags[0])")

    // Her stance, long held at a lean, and taken anew at it.
    var held = RigStanding(groundY: 1300, hipsY: 500, withLean: true)
    for _ in 0..<600 { held.step(elapsed: 1.0 / 60, body: 0.6, physics: true) }
    var next = RigStanding(groundY: 1300, hipsY: 500, withLean: true)
    next.settleNext()
    next.step(elapsed: 1.0 / 60, body: 0, physics: true)
    #expect(next.settling == 1)
    for _ in 0..<10 {
        let f = next.step(elapsed: 1.0 / 60, body: 0.6, physics: true)
        #expect(abs(f.skirtSwing - held.frame.skirtSwing) < 1e-4 && abs(f.bendL - held.frame.bendL) < 1e-4 && abs(f.bendR - held.frame.bendR) < 1e-4, "\(f) \(held.frame)")
    }
    var first = RigStanding(groundY: 1300, hipsY: 500, withLean: true)
    first.step(elapsed: 1.0 / 60, body: 0, physics: true)
    let f = first.step(elapsed: 1.0 / 60, body: 0.6, physics: true)
    #expect(abs(f.bendL - held.frame.bendL) > 0.3 && abs(f.skirtSwing - held.frame.skirtSwing) > 1, "\(f)")
}

/// The test figure standing, her back hair in a lock and a charm hanging by her face that swings by its part, her top
/// swaying: `next` given a neck depth besides, as another package.
private func hangingFigure(next: Bool) throws -> RigPreviewAsset {
    let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../src/fixtures/test-figure/manifest.json").standardizedFileURL
    let manifest = try #require(try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
    var playback = try #require(manifest["anime25dPlayback"] as? [String: Any])
    var layers = try #require(playback["layers"] as? [[String: Any]])
    let hair = try #require(layers.firstIndex { $0["name"] as? String == "back-hair" })
    layers[hair]["phys"] = "hair"
    layers[hair]["strands"] = [["x": 150, "rootY": 40, "tipY": 290]]
    var charm = try #require(layers.first { $0["name"] as? String == "nose" })
    charm.merge(["name": "charm", "role": "earwear", "group": "head", "x": 70, "y": 170, "w": 12, "h": 40, "z": layers.count]) { _, new in new }
    layers.append(charm)
    playback["layers"] = layers
    var anchors = try #require(playback["anchors"] as? [String: Any])
    anchors["groundY"] = 360
    playback["anchors"] = anchors
    playback["partProfile"] = ["version": 1, "source": "ai-vision", "parts": [
        ["name": "hem", "layer": "topwear", "separate": false, "box": [28, 300, 272, 360], "anchor": [150, 300], "bone": "hips", "motion": "sway", "material": "fabric", "stiffness": 0.3, "weight": 0.5],
        ["name": "charm", "layer": "charm", "separate": true, "box": [70, 170, 82, 210], "anchor": [76, 170], "bone": "head", "motion": "dangle", "material": "metal", "stiffness": 0.6, "weight": 0.5],
    ]]
    if next {
        var shell = try #require(playback["shellProfile"] as? [String: Any]), torso = try #require(shell["torso"] as? [String: Any])
        torso["neckDepth"] = 0.4; shell["torso"] = torso; playback["shellProfile"] = shell
    }
    return try RigPreviewAsset(playbackData: JSONSerialization.data(withJSONObject: playback), atlasData: try testFigureAtlas())
}

/// What a scene settles and hangs still: her stance's and her parts' sways' steps left, each lock's, each pendulum's.
private func settling(_ scene: RigSceneMotion) -> [Int] {
    let locks = scene.bindings.layers.flatMap { $0.hair?.springs ?? [] }.map(\.chain.hanging)
    let hung = scene.bindings.surfaces.attachments.entries.compactMap(\.earwear).map { $0.hanging ?? 0 }
    return [scene.standing?.settling ?? 0, scene.secondary.figure?.sways.settling ?? 0] + locks + hung
}

/// bodySwap.test.ts: a package taken in place of another has her stance and sways settle for two steps, and on her first
/// step after it, with her physics, her locks hang still for two steps and what hangs from her for two frames; not her
/// first package, nor one taken with her physics off.
@Test @MainActor func herHairAndWhatHangsFromHerHangStillAfterASwapNotOnHerFirstPackage() throws {
    var player = try RigFigurePlayer(asset: try hangingFigure(next: false), random: { 0.5 })
    #expect(player.scene.secondary.figure != nil && player.scene.standing != nil)
    try #require(settling(player.scene).count == 4, "a lock and a pendulum: \(settling(player.scene))")
    #expect(settling(player.scene) == [0, 0, 0, 0] && !player.scene.hangsStill)
    for _ in 0..<3 { _ = try player.tick(1.0 / 60) }
    #expect(settling(player.scene) == [0, 0, 0, 0], "her first package's")
    try player.replace(asset: try hangingFigure(next: true))
    #expect(settling(player.scene) == [2, 2, 0, 0] && player.scene.hangsStill)
    // One substep, then drawn: her lock has one step left, her charm one frame.
    _ = try player.tick(1.0 / 60)
    #expect(settling(player.scene) == [1, 1, 1, 1] && !player.scene.hangsStill)
    _ = try player.tick(1.0 / 60)
    #expect(settling(player.scene) == [0, 0, 0, 0])
    // Taken with her physics off, nothing is left to hang still once it is on.
    player.set(["physics": .bool(false)])
    _ = try player.tick(1.0 / 60)
    try player.replace(asset: try hangingFigure(next: false))
    _ = try player.tick(1.0 / 60)
    #expect(settling(player.scene) == [1, 1, 0, 0], "physics off")
    player.set(["physics": .bool(true)])
    _ = try player.tick(1.0 / 60)
    #expect(settling(player.scene) == [0, 0, 0, 0])
}
