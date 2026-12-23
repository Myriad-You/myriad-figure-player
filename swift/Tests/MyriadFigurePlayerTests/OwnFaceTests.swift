import Foundation
import Testing
@testable import MyriadFigurePlayer

// Eyes and a mouth of her own (docs/format.md §5.15.3; ownTurn.test.ts, and rust/src/head/own_turn.rs's tests). What a
// package may say of them, every reader is held to on src/fixtures/packageIntake.json (VariantTests); how they move her,
// on the pose oracle (PoseTests).

/// Keys that draw an eye about x = 80 and its iris to `width` of theirs, either way (ownTurn.test.ts `key`).
private func keys(_ width: Double) -> RigTurnKeyforms.Keyforms {
    let squeeze = 1 / width - 1
    var back = [Double](repeating: 0, count: 21 * 21 * 2)
    for i in stride(from: 0, to: back.count, by: 2) { back[i] = (Double(i / 2 % 21) * 25 - 330) * squeeze }
    let side = RigTurnKeyforms.Lattice(box: [-250, -150, 250, 250], grid: 21, back: back)
    return ["eye:R": .init(plus: side, minus: side), "iris:R": .init(plus: side, minus: side)]
}

@Test func aFarIrisIsNeverDrawnToNothingHoweverThinItsKeysHaveIt() throws {
    let iris = RigFeatureLayer(role: "irides", fade: "eyeOpen", side: "R", x: 60, y: -26, w: 40, h: 52)
    let eye = RigEyeAnchor(x0: 30, y0: -30, x1: 130, y1: 30, icx: 80, icy: 0, closeY: 12)
    func width(_ keys: RigTurnKeyforms.Keyforms) throws -> Double {
        let bound = try #require(RigOwnTurn.bindIris(keys, .init(group: "head", role: "irides", side: "R", name: "irides-R"), side: .right, iris: iris, eye: eye, glint: nil, at: [.init(60, 0), .init(100, 0)]))
        return 1 + Double(bound.plus[2] - bound.plus[0]) / 40
    }
    #expect(try abs(width(keys(0.01)) - 0.05) < 1e-4)
    #expect(try abs(width(keys(0.6)) - 0.6) < 0.01)
}
