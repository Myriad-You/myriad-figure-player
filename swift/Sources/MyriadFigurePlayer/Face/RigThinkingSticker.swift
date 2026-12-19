import Foundation

/// Procedural thinkingSticker.ts state. The scene clock advances it, never the GPU submission clock.
public struct RigThinkingSticker: Codable, Sendable {
    public private(set) var amount = 0.0
    private var lastTime: Double?
    public init() {}
    public mutating func update(time: Double, target: Double) {
        let dt = lastTime.map { max(0,min(0.1,time - $0)) } ?? 0
        lastTime = time
        amount += (target - amount) * -expm1(-dt * (target > amount ? 10 : 6))
    }
    public struct Sample: Codable, Sendable {
        public var x, y, size, amount, phase: Double
    }
    /// Where its sweep has turned to at `time` seconds.
    static func phase(_ time: Double) -> Double { time * .pi * 1.5 }
    public func sample(time: Double, face: RigFacialAnchor, angleX: Double, frame: RigSecondaryDeformation.Frame, bodyPivot: SIMD2<Double>) -> Sample? {
        guard amount >= 0.002 else { return nil }
        let width = face.x1 - face.x0
        let point = RigHeadWorldPose.project(.init(face.x1 - width * 0.04,face.y0 + (face.y1 - face.y0) * 0.08),angleX: angleX,frame: frame,bodyPivot: bodyPivot)
        return .init(x: point.x,y: point.y,size: width * 0.155,amount: amount,phase: Self.phase(time))
    }
}

/// player.ts writeHeadWorldTransform/headWorldPoint, shared by the head's physical support and sticker.
enum RigHeadWorldPose {
    public static func project(_ point: SIMD2<Double>, angleX: Double, frame: RigSecondaryDeformation.Frame, bodyPivot: SIMD2<Double>) -> SIMD2<Double> {
        var m = RigLayerTransform(.init(headFollow: 1,headRotationCosine: frame.headRotationCosine,headRotationSine: frame.headRotationSine,neckPivotX: frame.neckPivotX,neckPivotY: frame.neckPivotY,faceScale: frame.faceScale,angleX: angleX,angleY: frame.headAngleY,depthOffset: 0.3,faceCenterY: frame.faceCenterY,specialOffsetY: frame.specialHeadOffset,breathOffset: frame.headBreathOffset)).matrix
        m[6] = Float(Double(m[6]) + frame.torsoNeckOffsetX)
        // The head hangs from the chest (bodyFrames.ts:592, e235667a5).
        if let figure = frame.figure { m = figure.carryHead(m) }
        let px = Double(m[0]) * point.x + Double(m[3]) * point.y + Double(m[6]) - bodyPivot.x
        let py = Double(m[1]) * point.x + Double(m[4]) * point.y + Double(m[7]) - bodyPivot.y
        let c = frame.bodyRotationCosine, s = frame.bodyRotationSine
        let p = SIMD2(bodyPivot.x + px * c - py * s,bodyPivot.y + px * s + py * c)
        return frame.bodyLift?.project(p) ?? p
    }
}
