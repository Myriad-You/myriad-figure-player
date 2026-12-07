import Foundation

/// surfaceMesh.ts: triangulate a fully covered drawing on its host without cutting protruding art.
public struct RigContactSurfaceMesh: Sendable {
    public let rest, atlasUvs: [SIMD2<Float>], indices: [UInt16]
    public static func build(host: [SIMD2<Float>], indices: [UInt16], source: RigLayerBounds, atlas: RigCollarMotion.AtlasRect) -> Self? {
        guard source.valid, (source.x + source.w).isFinite, (source.y + source.h).isFinite, indices.count.isMultiple(of: 3),
              host.allSatisfy({ $0.x.isFinite && $0.y.isFinite }), indices.allSatisfy({ Int($0) < host.count }),
              [atlas.x,atlas.y,atlas.w,atlas.h].allSatisfy(\.isFinite) else { return nil }
        typealias Point = SIMD2<Double>
        func clip(_ input: [Point], axis: Int, bound: Double, above: Bool) -> [Point] {
            var output = [Point]()
            for i in input.indices {
                let a = input[i], b = input[(i + 1) % input.count], insideA = above ? a[axis] >= bound : a[axis] <= bound, insideB = above ? b[axis] >= bound : b[axis] <= bound
                if insideA { output.append(a) }
                if insideA != insideB { let t = (bound - a[axis]) / (b[axis] - a[axis]); var point = a + (b - a) * t; point[axis] = bound; output.append(point) }
            }
            return output
        }
        var triangles = [[Point]](), coveredArea = 0.0, largestEdge = 0.0
        for i in stride(from: 0,to: indices.count,by: 3) {
            var polygon = indices[i..<(i + 3)].map { Point(Double(host[Int($0)].x),Double(host[Int($0)].y)) }
            polygon = clip(polygon,axis: 0,bound: source.x,above: true); polygon = clip(polygon,axis: 0,bound: source.x + source.w,above: false)
            polygon = clip(polygon,axis: 1,bound: source.y,above: true); polygon = clip(polygon,axis: 1,bound: source.y + source.h,above: false)
            guard polygon.count >= 3 else { continue }
            for n in 1..<(polygon.count - 1) {
                var triangle = [polygon[0],polygon[n],polygon[n + 1]]
                let a = triangle[0], b = triangle[1], c = triangle[2], area = ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)) / 2
                if abs(area) < 1e-7 { continue }; if area < 0 { triangle.swapAt(1,2) }; coveredArea += abs(area)
                for edge in 0..<3 { let p = triangle[edge] - triangle[(edge + 1) % 3]; largestEdge = max(largestEdge,hypot(p.x,p.y)) }
                triangles.append(triangle)
            }
        }
        let fullArea = source.w * source.h
        guard fullArea > 0, fullArea.isFinite, abs(coveredArea - fullArea) <= fullArea * 1e-5, largestEdge > 0 else { return nil }
        let levels = max(0,ceil(log2(largestEdge / max(1,source.w * 0.12))))
        guard levels.isFinite, Double(triangles.count) * pow(4,levels) * 3 <= 65535 else { return nil }
        var vertices = [SIMD2<Float>](), resultIndices = [UInt16](), ids = [SIMD2<Float>:UInt16]()
        func append(_ t: [Point], remaining: Int) {
            if remaining > 0 {
                let a = t[0], b = t[1], c = t[2], ab = (a + b) / 2, bc = (b + c) / 2, ca = (c + a) / 2
                append([a,ab,ca],remaining: remaining - 1); append([ab,b,bc],remaining: remaining - 1); append([ca,bc,c],remaining: remaining - 1); append([ab,bc,ca],remaining: remaining - 1)
            } else { for p in t { let point = SIMD2(Float(p.x),Float(p.y)); if ids[point] == nil { ids[point] = UInt16(vertices.count); vertices.append(point) }; resultIndices.append(ids[point]!) } }
        }
        for triangle in triangles { append(triangle,remaining: Int(levels)) }
        let uvs = vertices.map { p in SIMD2(Float(atlas.x + (Double(p.x) - source.x) / source.w * atlas.w),Float(atlas.y + (Double(p.y) - source.y) / source.h * atlas.h)) }
        guard vertices.allSatisfy({ $0.x.isFinite && $0.y.isFinite }), uvs.allSatisfy({ $0.x.isFinite && $0.y.isFinite }) else { return nil }
        return .init(rest: vertices,atlasUvs: uvs,indices: resultIndices)
    }
}
