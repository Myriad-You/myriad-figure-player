import Foundation

public struct RigBodyAnchors: Decodable, Sendable {
    public struct Point: Codable, Sendable { public let x, y: Double }
    public let bodyPivot: Point
    public let neckBottom: Double
    public var bendHeight: Double { max(1, bodyPivot.y - neckBottom) }
    public func validate(canvasWidth: Double, canvasHeight: Double) throws {
        guard bodyPivot.x.isFinite, bodyPivot.y.isFinite, neckBottom.isFinite,
              bodyPivot.x >= 0, bodyPivot.x <= canvasWidth, bodyPivot.y >= 0, bodyPivot.y <= canvasHeight,
              neckBottom >= 0, neckBottom <= canvasHeight else { throw FigureError.invalid(String(localized: "rigAsset.error.bodyLeanAnchors", defaultValue: "身体倾斜锚点无效")) }
    }
}

/// poseScale.ts / webglRuntime.ts body bend; the canvas cut stays fixed.
public enum RigBodyPose {
    /// poseScale.ts:2, :9, :10 (9619330da): head roll per unit of `angleZ` in everyday motion; the full tilt at
    /// `angleZ` = ±1 (about 24°, a rigger's AngleZ range); below the knee the roll stays linear as before.
    public static let headRollRadians = 0.15, headTiltRadians = 0.42, headTiltKnee = 0.45
    /// headRollRadians (poseScale.ts:13): only a directed tilt goes past the knee, curving up to the full tilt.
    public static func headRoll(_ angleZ: Double) -> Double {
        let amount = abs(angleZ), past = max(0,(min(1,amount) - headTiltKnee) / (1 - headTiltKnee))
        // Math.sign: ±0 and NaN pass through.
        let sign = angleZ > 0 ? 1 : angleZ < 0 ? -1 : angleZ
        return sign * (amount * headRollRadians + past * past * (headTiltRadians - headRollRadians))
    }
    /// angleZForHeadRoll (poseScale.ts:20, 94d99df60): the `angleZ` that rolls the head by `radians`, up to the full tilt.
    public static func angleZ(forHeadRoll radians: Double) -> Double {
        let roll = min(headTiltRadians,abs(radians)), knee = headTiltKnee * headRollRadians
        let sign = radians > 0 ? 1 : radians < 0 ? -1 : radians
        if roll <= knee { return sign * roll / headRollRadians }
        // roll = knee + linear·p + curve·p², p the share of the way past the knee.
        let linear = (1 - headTiltKnee) * headRollRadians, curve = headTiltRadians - headRollRadians
        let past = (-linear + (linear * linear + 4 * curve * (roll - knee)).squareRoot()) / (2 * curve)
        return sign * (headTiltKnee + (1 - headTiltKnee) * past)
    }
    public static func share(y: Double, pivotY: Double, bendHeight: Double) -> Double {
        guard bendHeight > 0 else { return 1 }
        return RigShell.smooth((pivotY - y) / bendHeight)
    }
    public static func project(_ point: SIMD2<Double>, pivot: SIMD2<Double>, bendHeight: Double, body: Double) -> SIMD2<Double> {
        let angle = body * 0.05 * share(y: point.y, pivotY: pivot.y, bendHeight: bendHeight)
        let offset = point - pivot
        return pivot + SIMD2(offset.x * cos(angle) - offset.y * sin(angle), offset.x * sin(angle) + offset.y * cos(angle))
    }
}
