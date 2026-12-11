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
