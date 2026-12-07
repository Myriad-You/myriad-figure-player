import Foundation

/// The upstream rigid-layer affine transform, prior to the shared body bend.
public struct RigLayerTransform: Sendable {
    public struct Input: Decodable, Sendable {
        public let headFollow, headRotationCosine, headRotationSine: Double
        public let neckPivotX, neckPivotY, faceScale, angleX, angleY: Double
        public let depthOffset, faceCenterY, specialOffsetY, breathOffset: Double
    }
    /// Column-major Float32 values, identical to the upstream GPU buffer representation.
    public let matrix: [Float]
    public init(_ input: Input) {
        let follow = input.headFollow, cosine = input.headRotationCosine, sine = input.headRotationSine
        var a = 1 + follow * (cosine - 1), b = follow * sine
        var c = -follow * sine, d = 1 + follow * (cosine - 1)
        var tx = follow * (input.neckPivotX - cosine * input.neckPivotX + sine * input.neckPivotY)
        var ty = follow * (input.neckPivotY - sine * input.neckPivotX - cosine * input.neckPivotY)
        let shear = follow * input.faceScale * input.angleX * 0.028
        let offset = follow * input.faceScale * input.angleX * (14 + 40 * input.depthOffset + input.neckPivotY * 0.028)
        a -= shear * b; c -= shear * d; tx += offset - shear * ty
        let scale = 1 - follow * input.faceScale * input.angleY * input.depthOffset * 0.05
        let vertical = follow * input.faceScale * (-input.angleY * (9 + 30 * input.depthOffset) + input.angleY * input.depthOffset * input.faceCenterY * 0.05)
        b *= scale; d *= scale; ty = ty * scale + vertical
        ty += input.specialOffsetY - input.breathOffset * input.faceScale
        matrix = [Float(a), Float(b), 0, Float(c), Float(d), 0, Float(tx), Float(ty), 1]
    }
    public func project(_ p: SIMD2<Double>) -> SIMD2<Double> {
        SIMD2(Double(matrix[0]) * p.x + Double(matrix[3]) * p.y + Double(matrix[6]),
              Double(matrix[1]) * p.x + Double(matrix[4]) * p.y + Double(matrix[7]))
    }
}
