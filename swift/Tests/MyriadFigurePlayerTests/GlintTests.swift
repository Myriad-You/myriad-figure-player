import Foundation
import Testing
@testable import MyriadFigurePlayer

// Her jewellery's glints against the reference player's own runtime (rust/fixtures/figure-oracle.json, `glint`:
// accessoryGlintSpots.ts and accessoryGlint.ts).

private func glintOracle() throws -> [String: Any] { try #require(try figureOracle()["glint"] as? [String: Any]) }

private func farthest(_ a: SIMD3<Double>, _ b: SIMD3<Double>) -> Double { max(abs(a.x - b.x), abs(a.y - b.y), abs(a.z - b.z)) }

private func spot(_ v: [String: Any]) -> RigAccessoryGlint.Spot {
    let c = (v["color"] as? [Any] ?? []).map(oracleNumber)
    return .init(x: oracleNumber(v["x"]), y: oracleNumber(v["y"]), radius: oracleNumber(v["radius"]), color: SIMD3(c[0], c[1], c[2]), score: oracleNumber(v["score"]))
}

@Test func theHighlightsOnAPieceOfJewelleryAreFoundAsTheReferenceFindsThem() throws {
    for case let (n, o as [String: Any]) in try #require(try glintOracle()["spots"] as? [Any]).enumerated() {
        let s = try #require(o["source"] as? [String: Any])
        let text = try #require(o["pixels"] as? String)
        let pixels = [UInt8](try #require(Data(base64Encoded: text)))
        let image = RigContactRaster(width: Int(oracleNumber(o["width"])), height: Int(oracleNumber(o["height"])), pixels: pixels)
        let role = try #require(s["role"] as? String)
        let got = RigAccessoryGlint.spots(role: role, rect: (oracleNumber(s["x"]), oracleNumber(s["y"]), oracleNumber(s["w"]), oracleNumber(s["h"])), image: image)
        let want = try #require(o["spots"] as? [[String: Any]]).map(spot)
        #expect(got.count == want.count, "case \(n): \(got)")
        for (g, w) in zip(got, want) {
            #expect(abs(g.x - w.x) < 1e-9 && abs(g.y - w.y) < 1e-9 && abs(g.radius - w.radius) < 1e-12, "case \(n)")
            #expect(farthest(g.color, w.color) < 1e-12 && abs(g.score - w.score) <= w.score * 1e-9, "case \(n): \(g.score) \(w.score)")
        }
    }
}

@Test func aGlintAndItsStarAreTheReferences() throws {
    let o = try glintOracle()
    for case let e as [Any] in try #require(o["envelope"] as? [Any]) {
        let got = RigAccessoryGlint.envelope(oracleNumber(e[0]))
        #expect(abs(got.strength - oracleNumber(e[1])) < 1e-15 && abs(got.size - oracleNumber(e[2])) < 1e-15, "\(e)")
    }
    let starText = try #require(o["star"] as? String)
    let star = RigAccessoryGlint.starPixels(), want = [UInt8](try #require(Data(base64Encoded: starText)))
    #expect(stride(from: 3, to: star.count, by: 4).map { star[$0] } == want)
    // Premultiplied white: every channel its alpha.
    var white = true
    for i in stride(from: 0, to: star.count, by: 4) {
        let a: UInt8 = star[i + 3]
        if star[i] != a || star[i + 1] != a || star[i + 2] != a { white = false }
    }
    #expect(white)
}

@Test func aPointIsHeldInAMeshAsTheReferenceHoldsIt() throws {
    let xs: [Double] = [7, 10.5, 5, 0, -3, 56, 70, 48.5], ys: [Double] = [6, 5, 5, 0, 12, 55, 70, 49.25]
    let points = Array(zip(xs, ys))
    for case let mesh as [String: Any] in try #require(try glintOracle()["places"] as? [Any]) {
        let r = try #require(mesh["rest"] as? [Any]).map(oracleNumber)
        let rest = stride(from: 0, to: r.count, by: 2).map { SIMD2(Float(r[$0]), Float(r[$0 + 1])) }
        let indices = try #require(mesh["indices"] as? [Any]).map { UInt16(oracleNumber($0)) }
        for (p, want) in zip(points, try #require(mesh["places"] as? [Any])) {
            let got = RigAccessoryGlint.place(rest: rest, indices: indices, x: p.0, y: p.1)
            guard let got else { #expect(want is NSNull, "\(p)"); continue }
            let w = try #require(want as? [String: Any])
            #expect(got.triangle == Int(oracleNumber(w["triangle"])), "\(p)")
            let ww = try #require(w["weights"] as? [Any]).map(oracleNumber)
            #expect(farthest(got.weights, SIMD3(ww[0], ww[1], ww[2])) < 1e-12, "\(p)")
        }
    }
}

@Test func aFiguresGlintsComeAndGoAsTheReferencesDo() throws {
    let run = try #require(try glintOracle()["run"] as? [String: Any])
    let four = try #require(run["four"] as? [[String: Any]])
    let square: [SIMD2<Float>] = [SIMD2(0, 0), SIMD2(10, 0), SIMD2(0, 10), SIMD2(10, 10)], indices: [UInt16] = [0, 1, 2, 2, 1, 3]
    let found = four.enumerated().map { i, p in
        (id: i, name: p["name"] as? String ?? "", rest: square, indices: indices, spots: (p["spots"] as? [[String: Any]] ?? []).map(spot))
    }
    #expect(found.allSatisfy { !$0.name.isEmpty && !$0.spots.isEmpty })
    var glints = RigAccessoryGlint.Glints(found: found, faceWidth: oracleNumber(run["faceWidth"]))
    // Each piece's transform as a Float32Array holds it.
    let transforms: [[Float]] = four.map { p in
        let a = oracleNumber(p["angle"]), at = (p["at"] as? [Any] ?? []).map(oracleNumber)
        return [Float(cos(a) * 1.5), Float(sin(a) * 1.5), 0, Float(-sin(a) * 1.5), Float(cos(a) * 1.5), 0, Float(at[0]), Float(at[1]), 1]
    }
    let multiplies: [SIMD3<Float>] = four.map { p in (p["multiply"] as? [Any]).map { m in SIMD3(Float(oracleNumber(m[0])), Float(oracleNumber(m[1])), Float(oracleNumber(m[2]))) } ?? .one }
    var shown = try #require(run["shown"] as? [[String: Any]])[...]
    var matched = 0
    for (step, t) in try #require(run["times"] as? [Any]).enumerated() {
        let time = oracleNumber(t)
        let shift = time > 12 && time <= 40 ? 50 * sin((time - 12) * .pi) : 0
        // Each bent in its own frame (`bend`), as her head's keys bend one.
        let deformed: [[SIMD2<Float>]] = four.map { p in
            let b = (p["bend"] as? [Any])?.map(oracleNumber) ?? [1, 0, 0, 1]
            return square.map { v in
                let x = Double(v.x), y = Double(v.y)
                return SIMD2(Float(b[0] * x + b[2] * y + shift), Float(b[1] * x + b[3] * y))
            }
        }
        let pieces = Dictionary(uniqueKeysWithValues: four.indices.map { i in
            (i, RigAccessoryGlint.Piece(id: i, deformed: deformed[i], transform: transforms[i], opacity: oracleNumber(four[i]["opacity"]), multiply: multiplies[i]))
        })
        let draws = glints.update(time: time, pieces: pieces)
        var want: [[String: Any]] = []
        while let s = shown.first, Int(oracleNumber(s["step"])) == step { want.append(s); shown = shown.dropFirst() }
        try #require(draws.count == want.count, "step \(step) at \(time): \(draws)")
        for (d, w) in zip(draws, want) {
            let i = Int(oracleNumber(w["index"])), m = transforms[i]
            #expect(d.layerID == i)
            #expect(abs(d.opacity - oracleNumber(w["opacity"])) < 1e-12, "step \(step)")
            let mw = (w["multiply"] as? [Any] ?? []).map(oracleNumber)
            #expect(d.multiply == SIMD3(Float(mw[0]), Float(mw[1]), Float(mw[2])), "step \(step)")
            // The reference gives its corners carried by the transform; these are in the piece's own frame.
            let cw = (w["corners"] as? [Any] ?? []).map(oracleNumber)
            for (k, c) in d.corners.enumerated() {
                let x = Double(m[0]) * Double(c.x) + Double(m[3]) * Double(c.y) + Double(m[6]), y = Double(m[1]) * Double(c.x) + Double(m[4]) * Double(c.y) + Double(m[7])
                #expect(abs(x - cw[k * 2]) < 1e-9 && abs(y - cw[k * 2 + 1]) < 1e-9, "step \(step)")
            }
            matched += 1
        }
    }
    #expect(shown.isEmpty && matched == (run["shown"] as? [Any])?.count)
}
