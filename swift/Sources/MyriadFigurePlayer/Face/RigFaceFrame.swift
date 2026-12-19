import Foundation

/// The drawn face's own eye-line axes, from rig/faceFrame.ts:42.
/// Bitmap placement and face-contour extraction belong to asset compilation.
public struct RigFaceFrame: Codable, Sendable {
    public let roll, cos, sin, originX, originY, eyeSpan: Double
    public let landmarks: Bool
    public var axes: RigFaceAxes { .init(cos: cos,sin: sin) }
    public init(face: RigFacialAnchor, eyeL: RigEyeAnchor?, eyeR: RigEyeAnchor?) {
        if let l = eyeL, let r = eyeR, r.icx > l.icx {
            let dx = r.icx - l.icx, dy = r.icy - l.icy, measured = atan2(dy,dx)
            let maximum = (20 * Double.pi) / 180, minimum = (0.5 * Double.pi) / 180
            roll = abs(measured) < minimum ? 0 : max(-maximum,min(maximum,measured))
            cos = Foundation.cos(roll); sin = Foundation.sin(roll)
            originX = (l.icx + r.icx) / 2; originY = (l.icy + r.icy) / 2
            eyeSpan = hypot(dx,dy); landmarks = true
        } else {
            roll = 0; cos = 1; sin = 0; originX = face.cx; originY = face.cy
            eyeSpan = max(1,face.x1 - face.x0) * 0.46; landmarks = false
        }
    }
    public func point(x: Double, y: Double, along: Double, down: Double) -> SIMD2<Double> {
        SIMD2(x + along * cos - down * sin,y + along * sin + down * cos)
    }
}
