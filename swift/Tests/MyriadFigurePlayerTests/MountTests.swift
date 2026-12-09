import Foundation
import Testing
@testable import MyriadFigurePlayer

// What a piece is worn on against the reference player's own runtime (rust/fixtures/figure-oracle.json, `mount`:
// layerMount.ts).

@Test func aPieceIsWornOnWhatTheReferenceSays() throws {
    let mount = try #require(try figureOracle()["mount"] as? [String: Any])
    for case let p as [Any] in try #require(mount["pieces"] as? [Any]) {
        let value = try #require(p[0] as? String)
        #expect(RigLayerMount.isPieceID(value) == (p[1] as? Bool), "\(value)")
    }
    let hosts = try #require(mount["hosts"] as? [[String: Any]])
    for case let read as [String: Any] in try #require(mount["reads"] as? [Any]) {
        var fields: [String: Any] = ["name": "piece", "group": "head", "depth": 1, "x": 0, "y": 0, "w": 1, "h": 1, "atlas": ["x": 0, "y": 0, "w": 0, "h": 0], "strands": []]
        for (k, v) in try #require(read["layer"] as? [String: Any]) { fields[k] = v }
        let layer = try JSONDecoder().decode(RigPlaybackDocument.Layer.self,from: JSONSerialization.data(withJSONObject: fields))
        let got = layer.layerMount
        guard let want = read["mount"] as? [String: Any] else { #expect(got == nil, "\(read)"); continue }
        let mounted = try #require(got, "\(read)")
        #expect(mounted.name == want["name"] as? String, "\(read)")
        #expect(mounted.roles == want["roles"] as? [String], "\(read)")
        for (h, held) in zip(hosts, try #require(want["holds"] as? [Bool])) {
            #expect(mounted.holds(name: h["name"] as? String ?? "",role: h["role"] as? String ?? "",side: h["side"] as? String) == held, "\(read) \(h)")
        }
    }
}
