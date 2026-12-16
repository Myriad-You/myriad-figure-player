import Foundation
import Testing
@testable import MyriadFigurePlayer

// The basic driving and the player's clock against the TypeScript player's: rust/fixtures/driving-oracle.json is what
// its basic driving (`Anime25DBasicDriving`) wrote substep by substep on the test figure bound four ways, driven through
// a script of what a host does (rust/scripts/driving-oracle.ts; the Rust port checks itself against the same file).
// Here `RigFigurePlayer` plays the same script with the same chances, and each substep its clock, how many chances it
// drew, every driver number and switch, her second closed-eye drawings' share and her irises' rebound are set beside
// the TypeScript player's.

/// How far a number may be from the TypeScript player's: both are doubles, but `sin`, `exp` and `pow` here are the
/// platform's, there V8's.
let drivingTolerance = 1e-9

func drivingOracle() throws -> [String: Any] {
    let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../rust/fixtures/driving-oracle.json").standardizedFileURL
    return try #require(try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
}

/// The test figure's atlas, whose pictures every figure of the oracle draws from.
func testFigureAtlas() throws -> Data {
    try Data(contentsOf: URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../../src/fixtures/test-figure/atlas.png").standardizedFileURL)
}

/// The TypeScript player's chances, handed out in order, and how many have been; one more than it drew is NaN, none it
/// would have had.
final class Draws: @unchecked Sendable {
    private let draws: [Double]
    private let lock = NSLock()
    private var taken = 0
    init(_ draws: [Double]) { self.draws = draws }
    var count: Int { lock.withLock { taken } }
    func next() -> Double {
        lock.withLock { taken += 1; return taken <= draws.count ? draws[taken - 1] : .nan }
    }
}

/// The worst difference seen, and where.
struct Worst: CustomStringConvertible {
    var off = 0.0, at = ""
    mutating func see(_ off: Double, _ at: @autoclosure () -> String) { if off > self.off { self.off = off; self.at = at() } }
    var description: String { "\(off) at \(at)" }
}

func playsAsTheTypeScriptPlayer(_ name: String) throws -> (numbers: Worst, eyes: Worst) {
    let oracle = try drivingOracle()
    let figures = try #require(oracle["figures"] as? [[String: Any]])
    let figure = try #require(figures.first { $0["name"] as? String == name })
    // Her playback alone (the test figure's manifest is no full package); her outfit is handed in as the manifest has it.
    let playback = try JSONSerialization.data(withJSONObject: try #require((figure["manifest"] as? [String: Any])?["anime25dPlayback"]))
    let asset = try RigPreviewAsset(playbackData: playback, atlasData: try testFigureAtlas())
    let outfitFields = (figure["manifest"] as? [String: Any])?["outfitProfile"] as? [String: Any]
    let outfit = outfitFields.map { RigMotionEnvelope.Outfit(torsoTwistScale: ($0["torsoTwistScale"] as? NSNumber)?.doubleValue,
                                                            secondaryMotionScale: ($0["secondaryMotionScale"] as? NSNumber)?.doubleValue) }
    let draws = try #require(figure["draws"] as? [Double])
    let drawn = Draws(draws)
    let random: @Sendable () -> Double = { drawn.next() }
    var player = try RigFigurePlayer(bindings: try asset.prepareSceneBindings(), outfit: outfit, random: random)

    // Bound as the TypeScript stage binds her: what the driving measured, and her envelope.
    let measured = try #require(figure["measured"] as? [String: Any])
    #expect(player.driving.figure.standing == (measured["standing"] as? Bool), "\(name): standing")
    #expect(abs(player.driving.figure.headRidesBody - oracleNumber(measured["headRidesBody"])) < 1e-12, "\(name): headRidesBody")
    let envelope = try #require(figure["envelope"] as? [String: Any])
    let profile = player.scene.profile
    #expect(profile.armMotion == (envelope["armMotion"] as? Bool) && profile.highCollar == (envelope["highCollar"] as? Bool), "\(name): envelope")
    for (axis, there) in [(profile.pitch, "pitch"), (profile.torso, "torso"), (profile.rigidArm, "rigidArm"), (profile.headTurn, "headTurn"), (profile.headTilt, "headTilt")] {
        let e = try #require(envelope[there] as? [String: Any])
        #expect(abs(axis.startsAt - oracleNumber(e["startsAt"])) < 1e-12 && abs(axis.limit - oracleNumber(e["limit"])) < 1e-12, "\(name): \(there)")
    }

    let numbers = try #require(figure["numbers"] as? [String]).map { try #require(RigDriver.Key(rawValue: RigDriver.versionOneName($0)), "\($0)") }
    let switches = try #require(figure["switches"] as? [String])
    var worst = (numbers: Worst(), eyes: Worst())
    for (f, frame) in try #require(figure["frames"] as? [[String: Any]]).enumerated() {
        for step in try #require(frame["steps"] as? [[String: Any]]) {
            if let set = step["set"] as? [String: Any] {
                var patch: [String: JSONValue] = [:]
                for (field, value) in set { patch[field] = switches.contains(field) ? .bool(try #require(value as? Bool)) : .number(oracleNumber(value)) }
                player.set(patch)
            } else if let p = step["pointer"] as? [Any] {
                player.setPointer(x: oracleNumber(p[0]), y: oracleNumber(p[1]), inside: try #require(p[2] as? Bool))
            } else {
                #expect(step["blinkNow"] as? Bool == true)
                player.blinkNow()
            }
        }
        let substeps = try #require(frame["substeps"] as? [[String: Any]])
        var seen = 0, before = drawn.count
        _ = try player.tick(oracleNumber(frame["delta"])) { p, dt, time in
            try #require(seen < substeps.count, "\(name) frame \(f): more substeps than the TypeScript player's")
            let s = substeps[seen]
            let at = "\(name) frame \(f) substep \(seen) (t \(oracleNumber(s["time"])))"
            seen += 1
            #expect(dt == oracleNumber(s["dt"]) && time == oracleNumber(s["time"]), "\(at): clock \(dt) \(time)")
            let now = drawn.count
            #expect(now - before == (s["draws"] as? Int), "\(at): chances drawn")
            before = now
            let current = try #require(s["current"] as? [Any])
            for (i, key) in numbers.enumerated() {
                let here = p.driving.current[key], there = oracleNumber(current[i])
                worst.numbers.see(abs(here - there), "\(at) \(key)")
                #expect(abs(here - there) <= drivingTolerance, "\(at): \(key) \(here) against \(there)")
            }
            let flags = try #require(s["switches"] as? [Bool])
            for (i, name) in switches.enumerated() {
                #expect(p.driving.current.flag(name) == flags[i], "\(at): \(name)")
            }
            let r = p.driving.irisRebound
            let here = [p.driving.closedEyes.opacity(for: RigFeatureLayer(role: "eye-close2", fade: "eyeClose", side: "L", x: 0, y: 0, w: 1, h: 1)),
                        p.driving.closedEyes.opacity(for: RigFeatureLayer(role: "eye-close2", fade: "eyeClose", side: "R", x: 0, y: 0, w: 1, h: 1)),
                        r.x, r.y, r.swell, r.highlightX, r.highlightY, r.highlightScale]
            let there = try #require(s["closed"] as? [Any]) + (try #require(s["iris"] as? [Any]))
            for (k, (a, b)) in zip(here, there.map(oracleNumber)).enumerated() {
                worst.eyes.see(abs(a - b), "\(at) eyes \(k)")
                #expect(abs(a - b) <= drivingTolerance, "\(at): eyes \(k) \(a) against \(b)")
            }
        }
        #expect(seen == substeps.count, "\(name) frame \(f): substeps")
    }
    #expect(drawn.count == draws.count, "\(name): chances drawn in all")
    print("\(name): numbers \(worst.numbers); eyes \(worst.eyes)")
    return worst
}

@Test func aBustIsDrivenAsTheTypeScriptPlayerDrivesHer() throws { _ = try playsAsTheTypeScriptPlayer("bust") }
@Test func aStandingFigureIsDrivenAsTheTypeScriptPlayerDrivesHer() throws { _ = try playsAsTheTypeScriptPlayer("standing") }
@Test func aKeyedFigureHeldInByHerOutfitIsDrivenAsTheTypeScriptPlayerDrivesHerAtAnyFrameRate() throws { _ = try playsAsTheTypeScriptPlayer("keyed") }
@Test func aStandingKeyedFigureWhoseHeadRidesAllHerBodyShowsIsDrivenAsTheTypeScriptPlayerDrivesHer() throws { _ = try playsAsTheTypeScriptPlayer("standing-keyed") }

@Test func everyDriverNameDocsDriverJsonGivesAnOlderOneIsKnownByIt() throws {
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
    let manifest = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: repository.appending(path: "docs/driver.json"))) as? [String: Any])
    let fields = try #require(manifest["numbers"] as? [[String: Any]]) + (try #require(manifest["switches"] as? [[String: Any]]))
    var older: [String: String] = [:]
    for field in fields { if let old = field["poseV1Key"] as? String { older[try #require(field["name"] as? String)] = old } }
    #expect(older == RigDriver.versionOneNames)
    // None of them is another field's name, so `set` can leave every one alone.
    #expect(RigDriver.versionOneOnly.count == 22 && RigDriver.versionOneOnly.isDisjoint(with: fields.compactMap { $0["name"] as? String }))
}

/// By the name a version 1 pose wrote a number under `set` moves nothing, as the web's; by its own name each is set. (An
/// app's own driving writes her numbers by her names for them here, `RigDriver.apply`.)
@Test func aDriverNumberIsSetByItsDocsDriverJsonNameAlone() throws {
    for (name, old) in RigDriver.versionOneNames {
        guard let key = RigDriver.Key(rawValue: old) else { continue }
        let rest = RigBasicDriving().target[key], value = rest == key.limits.lowerBound ? key.limits.upperBound : key.limits.lowerBound
        var basic = RigBasicDriving()
        basic.set([old: .number(value)])
        #expect(RigDriver.Key.allCases.allSatisfy { basic.target[$0] == RigBasicDriving().target[$0] }, "\(old)")
        basic.set([name: .number(value)])
        #expect(basic.target[key] == value, "\(name)")
        var driver = RigDriver()
        driver.apply([old: .number(value)])
        #expect(driver[key] == value, "\(old) applied")
    }
}

/// playerSwap.ts: once her scene is bound, a driving is told what of her body it may move (her torso as a volume; a
/// bust's sleeves whose arms swing as modelled meshes, while her outfit lets them move), and takes what it made of that.
@Test func aDrivingIsToldWhatOfHerBodyItMayMove() throws {
    let figures = try #require(try drivingOracle()["figures"] as? [[String: Any]])
    var arms: [String: [String]] = [:]
    for figure in figures {
        let name = try #require(figure["name"] as? String)
        let manifest = try #require(figure["manifest"] as? [String: Any])
        let playback = try JSONSerialization.data(withJSONObject: try #require(manifest["anime25dPlayback"]))
        let fields = manifest["outfitProfile"] as? [String: Any]
        let outfit = fields.map { RigMotionEnvelope.Outfit(torsoTwistScale: ($0["torsoTwistScale"] as? NSNumber)?.doubleValue, secondaryMotionScale: ($0["secondaryMotionScale"] as? NSNumber)?.doubleValue) }
        let bindings = try RigPreviewAsset(playbackData: playback, atlasData: try testFigureAtlas()).prepareSceneBindings()
        // A host's own driving: the basic one inside, keeping what it was told of her body.
        struct Spy: RigDriving, Sendable {
            var inner = RigBasicDriving(random: { 0.5 })
            var current: RigDriver { inner.current }
            var closedEyes: RigClosedEyePresentation { inner.closedEyes }
            var irisRebound: RigIrisRebound { inner.irisRebound }
            var body: RigBoundBody?
            mutating func step(elapsed: Double, time: Double) { inner.step(elapsed: elapsed, time: time) }
            func measure(_ document: RigPlaybackDocument) -> RigBasicFigure { inner.measure(document) }
            mutating func bind(_ measured: RigBasicFigure, profile: RigMotionEnvelope.Profile, layers: [RigFeatureLayer]) { inner.bind(measured, profile: profile, layers: layers) }
            func measureCapabilities(_ document: RigPlaybackDocument, body: RigBoundBody) -> [String] { body.arms + (body.torsoVolume ? ["torso"] : []) }
            mutating func bindCapabilities(_ capabilities: [String]) { body = .init(torsoVolume: capabilities.contains("torso"), arms: capabilities.filter { $0 != "torso" }) }
        }
        let player = try RigFigurePlayer(bindings: bindings, outfit: outfit, driving: Spy())
        let body = try #require(player.driving.body, "\(name): told")
        // The test figure's shell turns her torso as a volume (on, half blended, its torso too).
        #expect(body.torsoVolume, "\(name): torso")
        arms[name] = body.arms
    }
    // Only the keyed bust's outfit lets her sleeves move (`rigidArm.limit` 0.5); standing, no arm of hers is told.
    #expect(arms["bust"] == [] && arms["standing"] == [] && arms["standing-keyed"] == [], "\(arms)")
    #expect(Set(arms["keyed"] ?? []).isSubset(of: ["L", "R"]), "\(arms)")
}

/// Every switch of `docs/driver.json` is one of hers, at rest as it has it; a driver written before `hairWind` was a
/// switch of its own reads it as `idle` (`torsoBreath`), as pose.ts does; set, each is its own, and by the name a version
/// 1 pose wrote it under (`poseV1Key`) it is not set at all, as the web's `set` takes none of those.
@Test func everySwitchDocsDriverJsonNamesIsHersAtItsRest() throws {
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
    let manifest = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: repository.appending(path: "docs/driver.json"))) as? [String: Any])
    var versionOne: [String] = []
    for field in try #require(manifest["switches"] as? [[String: Any]]) {
        let name = try #require(field["name"] as? String)
        #expect(RigDriver().flag(name) == (field["rest"] as? Bool), "\(name)")
        if let v1 = field["poseV1Key"] as? String, v1 != name { versionOne.append(v1) }
    }
    #expect(versionOne.count == 6, "\(versionOne)")
    let switches = try #require(manifest["switches"] as? [[String: Any]]).compactMap { $0["name"] as? String }
    var still = RigBasicDriving()
    still.step(elapsed: 1.0 / 60, time: 1.0 / 60)
    for name in versionOne {
        for on in [false, true] {
            var basic = RigBasicDriving()
            basic.set([name: .bool(on)])
            basic.step(elapsed: 1.0 / 60, time: 1.0 / 60)
            for each in switches {
                #expect(basic.target.flag(each) == still.target.flag(each) && basic.current.flag(each) == still.current.flag(each), "\(name) \(on): \(each)")
            }
        }
    }
    var old = try JSONSerialization.jsonObject(with: JSONEncoder().encode(RigDriver())) as! [String: Any]
    #expect(old["hairWind"] as? Bool == true, "hairWind is written")
    old["hairWind"] = nil
    old["idle"] = false
    let read = try JSONDecoder().decode(RigDriver.self, from: JSONSerialization.data(withJSONObject: old))
    #expect(!read.hairWind && !read.idle)
    old["hairWind"] = true
    let written = try JSONDecoder().decode(RigDriver.self, from: JSONSerialization.data(withJSONObject: old))
    #expect(written.hairWind && !written.idle)
    // Each its own switch, set by its own name, and carried on to what she is drawn from.
    var basic = RigBasicDriving()
    basic.set(["torsoBreath": .bool(false)])
    #expect(basic.target.hairWind && !basic.target.idle)
    basic.set(["torsoBreath": .bool(true), "hairWind": .bool(false)])
    basic.step(elapsed: 1.0 / 60, time: 1.0 / 60)
    #expect(!basic.current.hairWind && basic.current.idle)
}
