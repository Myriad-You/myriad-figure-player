import Foundation
import Testing
@testable import MyriadFigurePlayer

/// As `src/arms/armCarried.test.ts` has them.
@Suite struct CarriedPieceTests {
    private func piece(_ name: String, _ role: String, _ x: Double, side: String? = nil, mount: String? = nil) throws -> RigPlaybackDocument.Layer {
        var fields: [String: Any] = ["name": name, "role": role, "group": "body", "depth": 1.0, "strands": [], "x": x, "y": 100, "w": 10, "h": 20, "atlas": ["x": 0, "y": 0, "w": 0, "h": 0]]
        if let side { fields["side"] = side }
        if let mount { fields["mount"] = mount }
        return try JSONDecoder().decode(RigPlaybackDocument.Layer.self, from: JSONSerialization.data(withJSONObject: fields))
    }

    @Test func whatAnArmWearsGoesWithIt() throws {
        let layers = [
            try piece("handwear-L", "handwear", 200, side: "L"), try piece("handwear-R", "handwear", 0, side: "R"),
            try piece("objects:charm", "objects", 230, mount: "objects:band"), try piece("objects:band", "objects", 205, mount: "handwear@l"),
            try piece("objects:ring", "objects", 20, mount: "handwear"), try piece("objects:brooch", "objects", 100, mount: "torso"),
            try piece("objects:loose", "objects", 210), try piece("objects:tag", "objects", 210, mount: "objects"),
        ]
        let worn = RigCarriedPiece.of(layers)
        #expect(worn[0] == [RigCarriedPiece(layer: 2, x: 210, y: 110), RigCarriedPiece(layer: 3, x: 210, y: 110)])
        #expect(worn[1].map(\.layer) == [4])
        #expect(RigCarriedPiece.of(Array(layers[2...])) == [[], []])
    }

    @Test func aPieceTurnsWithTheBoneItLiesOn() {
        func hand(_ x: Double, _ y: Double, _ ux: Double, _ uy: Double) -> [Arm3D.V3] { (0..<21).map { Arm3D.V3(x + ux * Double($0), y + uy * Double($0), 0) } }
        let hanging = Arm3D.Pose(s: Arm3D.V3(0, 0, 0), e: Arm3D.V3(0, 100, 0), w: Arm3D.V3(0, 200, 0), hand: hand(0, 200, 0, 2))
        let raised = Arm3D.Pose(s: Arm3D.V3(0, 0, 0), e: Arm3D.V3(0, 100, 0), w: Arm3D.V3(50, 100, 80), hand: hand(50, 100, 2, 0))
        let upper = Arm3D.bone(x: 5, y: 40, hanging: hanging), fore = Arm3D.bone(x: 5, y: 190, hanging: hanging)
        #expect(upper == Arm3D.Bone(a: 0, b: 1) && fore == Arm3D.Bone(a: 1, b: 2))
        #expect(upper.onUpperArm && !fore.onUpperArm)
        func at(_ m: [Double], _ x: Double, _ y: Double) -> [Double] { [m[0] * x + m[1] * y + m[2], m[3] * x + m[4] * y + m[5]].map { ($0 * 1e6).rounded() / 1e6 } }
        let m = Arm3D.carried(fore, hanging: hanging, pose: raised)
        #expect(at(m, 0, 100) == [0, 100] && at(m, 0, 200) == [50, 100] && at(m, 10, 100) == [0, 90])
        var end = raised
        end.w = Arm3D.V3(0, 100, 100)
        #expect(at(Arm3D.carried(fore, hanging: hanging, pose: end), 0, 200) == [0, 135])
        #expect(!Arm3D.folded(hanging) && Arm3D.folded(raised))
    }
}
