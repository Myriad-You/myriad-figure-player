import Foundation

/// hairHang.ts: how one layer of hair hangs back from a tilt of the head, toward the vertical: gravity stays down while
/// the head tilts. Hair lies on the head down to the eyes and hangs free below the chin, so what hangs back is a
/// height's, the same all across the layer: hair side by side moves together, however high each of its locks starts in
/// the drawing.
public struct RigHairHang: Codable, Sendable {
    /// Heights the hang is worked out at, from where it starts down to the layer's lowest hair.
    private static let steps = 32
    /// The share of a head tilt that the lowest hair still takes.
    private static let drapeRollFloor = 0.2
    /// How much of its tilt hair hanging free gives up, by its longest lock.
    let share: Double
    /// Where it starts to hang (the eyes) and hangs free (the chin).
    let heldY, freeY: Double
    /// Between two of the heights it is worked out at.
    let stepY: Double
    /// This frame's offset at each of them, from the hair carried with the head.
    private(set) var x, y: [Double]

    /// bindHairHang: the hang of a layer whose lowest hair is at `bottomY` and whose locks are `lengthRatios` face heights
    /// long; nil where none hangs.
    public init?(lengthRatios: [Double], frontHair: Bool, faceCenterY: Double, faceBottom: Double, bottomY: Double) {
        share = RigHairPhysics.hangShare(lengthRatio: max(0,lengthRatios.max() ?? 0),frontHair: frontHair)
        guard share > 0, bottomY > faceCenterY else { return nil }
        heldY = faceCenterY; freeY = max(faceCenterY + 1,faceBottom); stepY = (bottomY - faceCenterY) / Double(Self.steps)
        x = .init(repeating: 0,count: Self.steps + 1); y = x
    }
    /// headRollShare: the share of the head's roll the head's layers (`head`), or what follows the head, take at a height.
    static func rollShare(y: Double, frame f: RigSecondaryDeformation.Frame, head: Bool) -> Double {
        guard y > f.neckBottom else { return 1 }
        // Anything the canvas cuts stays on the cut, so a tilt carried below the neck fades out toward it the way the
        // torso's own lean does.
        let share = leanShare(y: y,frame: f)
        // Long hair hangs over the shoulders: it swings with a tilted head near the neck, but its lower length rests on
        // the body.
        guard head, let length = f.hairDrapeLength, length != 0 else { return share }
        return share * (1 - (1 - drapeRollFloor) * RigShell.smooth((y - f.neckBottom) / length))
    }
    private static func leanShare(y: Double, frame f: RigSecondaryDeformation.Frame) -> Double {
        guard let height = f.bodyBendHeight, height != 0 else { return 1 }
        return RigBodyPose.share(y: y,pivotY: f.bodyPivotY ?? y,bendHeight: height)
    }
    /// writeHairHang: works out this frame's hang: down the hair from where it starts, each piece as the head's roll carries
    /// it (it takes less of the roll lower down, `rollShare`) turned back by its share of the tilt it is left with, so it
    /// keeps its length. The body's lean adds `bodyTilt` to the roll: down a bust less and less of it (the shader turns
    /// the layer afterwards), and all of it down a `standing` figure's hair, which its chest has turned already.
    public mutating func write(frame f: RigSecondaryDeformation.Frame) { write(frame: f,bodyTilt: f.bodyTilt,standing: f.figure != nil) }
    mutating func write(frame f: RigSecondaryDeformation.Frame, bodyTilt: Double, standing: Bool) {
        let roll = f.headRoll ?? 0
        if roll == 0 && bodyTilt == 0 {
            for step in x.indices { x[step] = 0; y[step] = 0 }
            return
        }
        func carried(_ y: Double) -> SIMD2<Double> {
            let angle = roll * Self.rollShare(y: y,frame: f,head: true)
            return .init(-(y - f.neckPivotY) * sin(angle),(y - f.neckPivotY) * cos(angle))
        }
        func lean(_ y: Double) -> Double { standing ? 1 : Self.leanShare(y: y,frame: f) }
        var above = carried(heldY), across = 0.0, down = 0.0
        for step in 1...Self.steps {
            let at = heldY + stepY * Double(step), middle = at - stepY / 2, below = carried(at)
            let dx = below.x - above.x, dy = below.y - above.y
            let tilt = atan2(-dx,dy) + bodyTilt * lean(middle)
            let turn = -tilt * share * RigShell.smooth((middle - heldY) / (freeY - heldY)), sine = sin(turn), cosine = cos(turn)
            across += dx * cosine - dy * sine - dx
            down += dx * sine + dy * cosine - dy
            // Upright it reaches lower than it did aslant: hair the canvas cuts still ends on the cut.
            x[step] = standing ? across * cos(bodyTilt) - down * sin(bodyTilt) : across
            y[step] = standing ? across * sin(bodyTilt) + down * cos(bodyTilt) : down * lean(at)
            above = below
        }
    }
    /// hairHangOffset: the hang's offset at rest height `at`.
    public func offset(y at: Double) -> SIMD2<Double> {
        let last = x.count - 1, position = max(0,min(Double(last),(at - heldY) / stepY))
        let index = min(last - 1,Int(floor(position))), t = position - Double(index)
        return .init(x[index] + (x[index + 1] - x[index]) * t,y[index] + (y[index + 1] - y[index]) * t)
    }
}
