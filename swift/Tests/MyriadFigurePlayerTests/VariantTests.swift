import FigureJSONValue
import Foundation
import Testing
@testable import MyriadFigurePlayer

/// Packages that read otherwise than an import writes them (a chest turned off, as a man's is; a layer, a profile, a
/// skeleton missing; scripts/variants.ts), as the TypeScript player draws them: rust/fixtures/variant-oracle.json, from
/// rust/scripts/variant-oracle.ts; the Rust port holds itself to the same file.
@Test func packagesNoImportWritesAreDrawnAsTheTypeScriptPlayerDrawsThem() throws {
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
    func read(_ path: String) throws -> [String: Any] {
        try #require(JSONSerialization.jsonObject(with: Data(contentsOf: repository.appending(path: path))) as? [String: Any])
    }
    let oracle = try read("rust/fixtures/variant-oracle.json"), docs = try read("docs/driver.json")
    let dt = oracleNumber(oracle["dt"])
    let frames = try #require(oracle["frames"] as? [[String: Any]]), atlas = try testFigureAtlas()
    // Each frame the driver whole, as the oracle's page sets it: every number at rest but those the frame moves.
    var rest: [String: JSONValue] = [:]
    for field in try #require(docs["numbers"] as? [[String: Any]]) { rest[try #require(field["name"] as? String)] = .number(oracleNumber(field["rest"])) }
    for (name, on) in try #require(oracle["switches"] as? [String: Bool]) { rest[name] = .bool(on) }
    for variant in try #require(oracle["variants"] as? [[String: Any]]) {
        let name = try #require(variant["name"] as? String), samples = try #require(variant["samples"] as? [[String: Any]])
        var player: RigFigurePlayer<RigBasicDriving>
        do {
            player = try RigFigurePlayer(asset: RigPreviewAsset(playbackData: JSONSerialization.data(withJSONObject: try #require(variant["playback"])), atlasData: atlas), random: { 0.5 })
        } catch {
            Issue.record(error, "\(name)")
            continue
        }
        // How far anything is from where the TypeScript player has it, in what it may be.
        var worst = (by: 0.0, at: ""), next = 0
        // (No number at all is as far as can be.)
        func see(_ by: Double, _ at: @autoclosure () -> String) {
            let by = by.isNaN ? .infinity : by
            if by > worst.by { worst = (by, at()) }
        }
        for (index, numbers) in (variant["frames"] as? [[String: Any]] ?? frames).enumerated() {
            var patch = rest
            for (number, value) in numbers { patch[number] = .number(oracleNumber(value)) }
            player.driving.set(patch)
            let frame = try player.tick(dt)
            guard next < samples.count, samples[next]["frame"] as? Int == index else { continue }
            let theirs = try #require(samples[next]["layers"] as? [[String: Any]])
            let order = try #require(samples[next]["order"] as? [Int])
            next += 1
            if case .record(let pose)? = player.getPose()?.value, case .u16(let ours)? = pose[RigRawJSON.Key("order")], ours.map(Int.init) == order {} else {
                see(.infinity, "frame \(index): drawn in another order")
            }
            var ours = Dictionary(grouping: verticesDrawn(frame, scene: player.scene), by: { $0["name"] as! String })
            for layer in theirs {
                let named = try #require(layer["name"] as? String), opacity = oracleNumber(layer["opacity"])
                // (Two layers may have one name: in their order.)
                let drawn = ours[named]?.isEmpty == false ? ours[named]!.removeFirst() : nil
                let shown = opacity >= 0.004 || (named.hasPrefix("eyewhite") && opacity > 0)
                let here = drawn.map { oracleNumber($0["opacity"]) } ?? 0
                guard shown else {
                    if !(here < 0.004), !named.hasPrefix("eyewhite") { see(.infinity, "frame \(index) \(named): shown at \(here), hidden there") }
                    continue
                }
                guard let drawn else { see(.infinity, "frame \(index) \(named): not drawn"); continue }
                see(abs(here - opacity) / 1e-3, "frame \(index) \(named): opacity \(here) for \(opacity)")
                let at = try #require(drawn["drawn"] as? [Double]), to = try #require(layer["drawn"] as? [Any]).map(oracleNumber)
                guard at.count / 2 == layer["vertices"] as? Int else { see(.infinity, "frame \(index) \(named): \(at.count / 2) vertices for \(layer["vertices"] ?? 0)"); continue }
                let every = try #require(layer["every"] as? Int)
                for k in 0..<(to.count / 2) {
                    let v = k * every
                    see((abs(at[2 * v] - to[2 * k]) + abs(at[2 * v + 1] - to[2 * k + 1])) / 1e-3, "frame \(index) \(named) vertex \(v): (\(at[2 * v]), \(at[2 * v + 1])) for (\(to[2 * k]), \(to[2 * k + 1]))")
                }
            }
        }
        #expect(next == samples.count, "\(name): every sample reached")
        #expect(worst.by < 1, "\(name): \(worst.at)")
    }
}

/// contracts/figure_package_conformance.json, which the server's and the TypeScript player's validators are held to.
@Test func aPackageIsTakenOrRefusedAsEveryReaderOfTheFormatDoes() throws {
    let contract = try sharedPackageCases()
    let packages = try #require(contract["packages"] as? [String: Any]), cases = try #require(contract["cases"] as? [[String: Any]])
    #expect(cases.count > 40)
    // That file is from before version 10 was defined (docs/format.md §5.15), and names it as one nobody reads.
    let before = cases.filter { $0["name"] as? String == "version 10" }
    #expect(before.count == 1 && before[0]["valid"] as? Bool == false,"once the shared file reads version 10, hold to it here too")
    try agrees(packages,cases.filter { $0["name"] as? String != "version 10" })
}

/// src/fixtures/packageIntake.json: cases the shared copy does not hold yet, on its packages.
@Test func aPackageIsTakenOrRefusedAsTheOtherPlayersDo() throws {
    let packages = try #require(try sharedPackageCases()["packages"] as? [String: Any])
    let intake = try #require(JSONSerialization.jsonObject(with: Data(contentsOf: repositoryRoot().appending(path: "src/fixtures/packageIntake.json"))) as? [String: Any])
    let cases = try #require(intake["cases"] as? [[String: Any]])
    #expect(!cases.isEmpty)
    try agrees(packages.merging(try #require(intake["packages"] as? [String: Any])) { $1 },cases)
}

/// A canvas is 1 to 8192 a side (`isPlaybackCanvas`). No shared case tells 1 from less: her shell and chest, at least a
/// pixel each way, are refused on one under it first. Without them, it is the canvas that is.
@Test func aCanvasIsAtLeastAPixelEitherWay() throws {
    let packages = try #require(try sharedPackageCases()["packages"] as? [String: Any])
    var package = try #require(packages["v8"] as? [String: Any])
    for profile in ["shellProfile", "chestProfile", "mouthProfile"] { package[profile] = nil }
    package["layers"] = try #require(package["layers"] as? [[String: Any]]).map { $0.merging(["x": 0, "y": 0, "w": 1, "h": 1]) { $1 } }
    func read(_ width: Double, _ height: Double) throws -> Bool {
        package["pixelCanvas"] = ["width": width, "height": height]
        return (try? RigPreviewDocument(data: JSONSerialization.data(withJSONObject: package))) != nil
    }
    #expect(try read(100, 120))
    #expect(try !read(0.999, 120))
    #expect(try !read(100, 0.999))
}

private func repositoryRoot() -> URL { URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL }

private func sharedPackageCases() throws -> [String: Any] {
    try #require(JSONSerialization.jsonObject(with: Data(contentsOf: repositoryRoot().appending(path: "contracts/figure_package_conformance.json"))) as? [String: Any])
}

/// Each case's package read as it expects: `set`, then `remove`, on one of `packages`.
private func agrees(_ packages: [String: Any], _ cases: [[String: Any]]) throws {
    /// `value` with what is at `path` made `put`, or taken away.
    func changed(_ value: Any, _ path: ArraySlice<String>, _ put: Any?) -> Any {
        guard let key = path.first else { return put ?? value }
        if var items = value as? [Any], let index = Int(key) {
            items[index] = changed(items[index], path.dropFirst(), put)
            return items
        }
        var fields = value as? [String: Any] ?? [:]
        fields[key] = path.count == 1 ? put : changed(fields[key] ?? [String: Any](), path.dropFirst(), put)
        return fields
    }
    func path(_ pointer: String) -> ArraySlice<String> { pointer.split(separator: "/").map(String.init)[...] }
    for each in cases {
        let name = try #require(each["name"] as? String)
        let of = try #require(each["package"] as? String)
        var package = try #require(packages[of])
        for put in each["set"] as? [[Any]] ?? [] { package = changed(package, path(try #require(put[0] as? String)), put[1]) }
        for pointer in each["remove"] as? [String] ?? [] { package = changed(package, path(pointer), nil) }
        // `"FLOAT:8.0"` is that number, written so.
        let text = String(decoding: try JSONSerialization.data(withJSONObject: package), as: UTF8.self).replacing(/"FLOAT:([^"]*)"/) { $0.1 }
        let read = (try? RigPlaybackDocument(data: Data(text.utf8))) != nil
        #expect(read == each["valid"] as? Bool, "\(name)")
    }
}
