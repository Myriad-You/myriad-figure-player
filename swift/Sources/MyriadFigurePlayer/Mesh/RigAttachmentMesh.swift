import Foundation

/// Barycentric samples of the actual host mesh (attachmentMesh.ts).
public struct RigAttachmentMesh: Sendable {
    public struct Sample: Sendable {
        fileprivate let owner: UUID
        public let indices: [Int]
        public let weights: [Double]
        public let x, y: Double
    }
    private let identity = UUID()
    func hasSameIdentity(as other: Self) -> Bool { identity == other.identity }
    public let rest: [SIMD2<Float>], indices: [UInt16]
    /// Whether `indices` are triangles of their own to ride, not those drawn (a garment's even cells beside its mesh along its
    /// drawing, layerBinding.ts `hostIndices`): what rides it then rides only their vertices (cropBoundary.ts `ridden`).
    public let ownTriangles: Bool
    public private(set) var deformed: [SIMD2<Float>], transform: [Float]?
    public init(rest: [SIMD2<Float>], indices: [UInt16], ownTriangles: Bool = false) throws {
        guard !rest.isEmpty, rest.count <= 65536, indices.count % 3 == 0,
              indices.allSatisfy({ Int($0) < rest.count }), rest.allSatisfy({ $0.x.isFinite && $0.y.isFinite }) else { throw FigureError.invalid(String(localized: "rigAsset.error.attachmentMesh", defaultValue: "附着网格无效")) }
        self.rest = rest; self.indices = indices; self.ownTriangles = ownTriangles; deformed = rest
    }
    public mutating func update(deformed: [SIMD2<Float>], transform: [Float]? = nil) throws {
        guard deformed.count == rest.count, deformed.allSatisfy({ $0.x.isFinite && $0.y.isFinite }), transform.map({ $0.count == 9 && $0.allSatisfy(\.isFinite) }) ?? true else { throw FigureError.invalid(String(localized: "rigAsset.error.attachmentMeshCoordinates", defaultValue: "附着网格坐标无效")) }
        self.deformed = deformed; self.transform = transform
    }
    public func bind(x: Double, y: Double) -> Sample? {
        guard x.isFinite, y.isFinite else { return nil }
        for t in stride(from: 0,to: indices.count,by: 3) {
            let ids = (0..<3).map { Int(indices[t + $0]) }, a = point(ids[0]), b = point(ids[1]), c = point(ids[2])
            let det = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y)
            if abs(det) < 1e-8 { continue }
            let u = ((b.y - c.y) * (x - c.x) + (c.x - b.x) * (y - c.y)) / det
            let v = ((c.y - a.y) * (x - c.x) + (a.x - c.x) * (y - c.y)) / det, w = 1 - u - v
            if min(u,v,w) < -1e-5 { continue }
            return .init(owner: identity,indices: ids,weights: [u,v,w],x: x,y: y)
        }
        return nil
    }
    public func offset(_ sample: Sample, dx: Double, dy: Double) throws -> Sample {
        guard sample.owner == identity, dx.isFinite, dy.isFinite else { throw FigureError.invalid(String(localized: "rigAsset.error.attachmentSampleOffset", defaultValue: "附着采样不属于此网格或偏移无效")) }
        let a = point(sample.indices[0]), b = point(sample.indices[1]), c = point(sample.indices[2])
        let det = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y)
        let du = ((b.y - c.y) * dx + (c.x - b.x) * dy) / det, dv = ((c.y - a.y) * dx + (a.x - c.x) * dy) / det
        return .init(owner: identity,indices: sample.indices,weights: [sample.weights[0] + du,sample.weights[1] + dv,sample.weights[2] - du - dv],x: sample.x + dx,y: sample.y + dy)
    }
    public func sample(_ sample: Sample) throws -> SIMD2<Double> {
        guard sample.owner == identity else { throw FigureError.invalid(String(localized: "rigAsset.error.attachmentSampleMesh", defaultValue: "附着采样不属于此网格")) }
        var p = SIMD2(sample.x,sample.y)
        for k in 0..<3 { let i = sample.indices[k]; p.x += (Double(deformed[i].x) - Double(rest[i].x)) * sample.weights[k]; p.y += (Double(deformed[i].y) - Double(rest[i].y)) * sample.weights[k] }
        if let m = transform { p = SIMD2(Double(m[0]) * p.x + Double(m[3]) * p.y + Double(m[6]),Double(m[1]) * p.x + Double(m[4]) * p.y + Double(m[7])) }
        return p
    }
    /// turnOf (attachmentMesh.ts): the turn (cosine, sine) that best takes points from where they rest to where they are
    /// (least squares, about their middles); none when they are one point.
    static func turn(_ points: [(rest: SIMD2<Double>, now: SIMD2<Double>)]) -> (cosine: Double, sine: Double) {
        var x = 0.0, y = 0.0, toX = 0.0, toY = 0.0
        for p in points { x += p.rest.x; y += p.rest.y; toX += p.now.x; toY += p.now.y }
        let count = Double(points.count)
        x /= count; y /= count; toX /= count; toY /= count
        var along = 0.0, across = 0.0
        for p in points {
            let dx = p.rest.x - x, dy = p.rest.y - y, tx = p.now.x - toX, ty = p.now.y - toY
            let a = dx * tx, b = dy * ty, c = dx * ty, d = dy * tx
            along += a + b; across += c - d
        }
        let length = hypot(along,across)
        return length > 1e-6 ? (along / length,across / length) : (1,0)
    }
    private func point(_ index: Int) -> SIMD2<Double> { SIMD2(Double(rest[index].x),Double(rest[index].y)) }
}
