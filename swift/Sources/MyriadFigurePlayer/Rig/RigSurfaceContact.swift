import Foundation

/// surfaceContact.ts: keep freshly evaluated child geometry separate from its final contact surface.
public struct RigSurfaceContact: Sendable {
    public let samples: [RigAttachmentMesh.Sample?], weights: [Float]
    public private(set) var unconstrained, output: [SIMD2<Float>]
    public init(host: RigAttachmentMesh, rest: [SIMD2<Float>], weights: [Float]) throws {
        guard rest.count == weights.count, rest.allSatisfy({ $0.x.isFinite && $0.y.isFinite }), weights.allSatisfy({ $0.isFinite && $0 >= 0 && $0 <= 1 }) else { throw FigureError.invalid(String(localized: "rigAsset.error.contactWeights", defaultValue: "接触权重必须是逐顶点的有限单位值")) }
        self.weights = weights; unconstrained = rest; output = rest
        samples = try weights.enumerated().map { vertex,weight in
            if weight <= 0 { return nil }
            let x = Double(rest[vertex].x), y = Double(rest[vertex].y)
            if let inside = host.bind(x: x,y: y) { return inside }
            var nearest = 0, distance = Double.infinity
            for index in host.indices {
                let point = host.rest[Int(index)], d = hypot(Double(point.x) - x,Double(point.y) - y)
                if d < distance { distance = d; nearest = Int(index) }
            }
            let point = host.rest[nearest]
            guard let root = host.bind(x: Double(point.x),y: Double(point.y)) else { throw FigureError.invalid(String(localized: "rigAsset.error.contactHostDegenerate", defaultValue: "接触宿主表面退化")) }
            return try host.offset(root,dx: x - root.x,dy: y - root.y)
        }
    }
    /// The caller passes this frame's primary geometry, never the previous corrected output.
    @discardableResult public mutating func apply(unconstrained: [SIMD2<Float>], host: RigAttachmentMesh) throws -> Bool {
        guard unconstrained.count == samples.count, unconstrained.allSatisfy({ $0.x.isFinite && $0.y.isFinite }) else { throw FigureError.invalid(String(localized: "rigAsset.error.contactInputVertices", defaultValue: "接触输入顶点无效")) }
        var next = output, changed = false
        for i in samples.indices {
            var p = SIMD2(Double(unconstrained[i].x),Double(unconstrained[i].y))
            if let sample = samples[i] { p += (try host.sample(sample) - p) * Double(weights[i]) }
            let point = SIMD2(Float(p.x),Float(p.y)); guard point.x.isFinite, point.y.isFinite else { throw FigureError.invalid(String(localized: "rigAsset.error.contactResultVertices", defaultValue: "接触结果顶点无效")) }
            if point != next[i] { next[i] = point; changed = true }
        }
        self.unconstrained = unconstrained; output = next; return changed
    }
}
