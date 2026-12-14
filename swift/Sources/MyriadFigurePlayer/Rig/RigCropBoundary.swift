import Foundation

/// cropBoundary.ts. Only a shared, visibly cut canvas edge follows the torso boundary.
public struct RigCropBoundary: Sendable {
    private let hostAtBinding: RigAttachmentMesh
    public let hostID: Int, edge, ownEdge: [Int], weights: [Float], columns: [UInt16]
    public private(set) var deltas: [Float]
    static func hasCutEdge(_ image: RigContactRaster) -> Bool {
        guard image.valid, image.height >= 4 else { return false }
        for y in [image.height - 1,image.height - 3] {
            var run = 0, longest = 0
            for x in 0..<image.width { run = image.pixels[(y * image.width + x) * 4 + 3] >= 128 ? run + 1 : 0; longest = max(longest,run) }
            if Double(longest) < max(24,Double(image.width) * 0.06) { return false }
        }
        return true
    }
    public static func bind(source: RigLayerAttachment.Source, rest: [SIMD2<Float>], hostSource: RigLayerAttachment.Source, host: RigAttachmentMesh, image: RigContactRaster?, hostImage: RigContactRaster?, contentBottom: Double) throws -> Self? {
        guard source.valid, hostSource.valid, contentBottom.isFinite, !rest.isEmpty, rest.count <= 65536, rest.allSatisfy({ $0.x.isFinite && $0.y.isFinite }) else { throw FigureError.invalid(String(localized: "rigAsset.error.cropBoundaryGeometry", defaultValue: "裁切边界几何无效")) }
        let bottom = source.y + source.h
        guard source.id != hostSource.id, ["back-hair","front-hair","handwear"].contains(source.role), abs(bottom - contentBottom) <= 0.5, abs(hostSource.y + hostSource.h - bottom) <= 0.5, let image, let hostImage, hasCutEdge(image), hasCutEdge(hostImage) else { return nil }
        // A host with triangles of its own to ride (a garment's even cells) is ridden at their vertices.
        let ridden = host.ownTriangles ? Set(host.indices.map(Int.init)) : nil
        let edge = host.rest.indices.filter { (ridden?.contains($0) ?? true) && abs(Double(host.rest[$0].y) - bottom) < 0.5 }.sorted { host.rest[$0].x < host.rest[$1].x }
        let ownEdge = rest.indices.filter { abs(Double(rest[$0].y) - bottom) < 0.5 }
        guard edge.count >= 2, ownEdge.count >= 2 else { return nil }
        let band = min(source.h,hostSource.h) * 0.4
        guard band > 0, band.isFinite else { throw FigureError.invalid(String(localized: "rigAsset.error.cropBoundaryBand", defaultValue: "裁切边界混合带无效")) }
        var weights = [Float](), columns = [UInt16]()
        for p in rest {
            let t = max(0,min(1,1 - (bottom - Double(p.y)) / band)); weights.append(Float(t * t * (3 - 2 * t)))
            var distance = Double.infinity, column = 0
            for (j,i) in ownEdge.enumerated() { let d = abs(Double(rest[i].x) - Double(p.x)); if d < distance { distance = d; column = j } }
            columns.append(UInt16(column))
        }
        return .init(hostAtBinding: host,hostID: hostSource.id,edge: edge,ownEdge: ownEdge,weights: weights,columns: columns,deltas: Array(repeating: 0,count: ownEdge.count))
    }
    /// Requires fresh local geometry after contacts and physics, before attached ornaments.
    @discardableResult public mutating func apply(to vertices: inout [SIMD2<Float>], host: RigAttachmentMesh) throws -> Bool {
        guard host.hasSameIdentity(as: hostAtBinding), vertices.count == weights.count, vertices.allSatisfy({ $0.x.isFinite && $0.y.isFinite }) else { throw FigureError.invalid(String(localized: "rigAsset.error.cropHostVertices", defaultValue: "裁切宿主身份或输入顶点无效")) }
        let points = host.deformed
        for j in 1..<edge.count where points[edge[j]].x <= points[edge[j - 1]].x { return false }
        var nextDeltas = deltas
        for (i,index) in ownEdge.enumerated() {
            let x = Double(vertices[index].x); var j = 1
            while j < edge.count - 1 && Double(points[edge[j]].x) < x { j += 1 }
            let a = points[edge[j - 1]], b = points[edge[j]], t = (x - Double(a.x)) / (Double(b.x) - Double(a.x))
            let target = Double(a.y) + t * (Double(b.y) - Double(a.y)); nextDeltas[i] = Float(target - Double(vertices[index].y))
        }
        guard nextDeltas.allSatisfy(\.isFinite) else { throw FigureError.invalid(String(localized: "rigAsset.error.cropBoundaryOffset", defaultValue: "裁切边界偏移不是有限数值")) }
        var next = vertices, changed = false
        for i in weights.indices where weights[i] != 0 {
            let value = Float(Double(vertices[i].y) + Double(nextDeltas[Int(columns[i])]) * Double(weights[i]))
            guard value.isFinite else { throw FigureError.invalid(String(localized: "rigAsset.error.cropBoundaryResult", defaultValue: "裁切边界结果不是有限数值")) }
            if value != vertices[i].y { changed = true; next[i].y = value }
        }
        deltas = nextDeltas; vertices = next; return changed
    }
}
