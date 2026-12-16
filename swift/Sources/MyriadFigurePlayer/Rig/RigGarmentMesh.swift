import Foundation

/// A garment's mesh laid along what is drawn, not as even cells over its rectangle (garmentMesh.ts, docs/format.md §5.12):
/// cells cut across a hem, a lapel or a ribbon's edge wherever they fall, and the edge bends as a row of straight pieces.
/// Its points: a ring on the outline (a little outside it, so no drawn pixel falls outside the mesh), a second ring just
/// inside the outline's drawn line where the line can be told (so the line bends as one band rather than being cut across
/// by cells), and points on a triangular lattice inside, as far apart as the even cells would be. They are joined by a
/// Delaunay triangulation, and a triangle is kept only where it lies on the drawing.
///
/// Everything is measured in the layer's own pixels, then laid on its canvas rectangle as the even cells are, so a point at
/// the layer's edge lies exactly on its rectangle's edge (the crop edge a bust's garment is cut at). The arithmetic is the
/// reference player's, operation for operation (see `RigGarmentOutline`): the same pixels give the same vertices in the
/// same order and the same triangles, to the bit.
public struct RigGarmentMesh: Sendable, Equatable {
    typealias Point = RigGarmentOutline.Point
    /// The roles whose layers are garments worn on the body, meshed along what is drawn (`GARMENT_MESH_ROLES`).
    static let roles: Set<String> = ["topwear","bottomwear"]
    /// A mesh with more vertices than this is not made (the even cells are used; `GARMENT_MESH_MAX_VERTICES`).
    static let maxVertices = 6000
    /// The vertices a figure's garments may come to along what is drawn, over what their even cells come to: a garment
    /// that could pass it takes its even cells alone (`GARMENT_MESH_VERTEX_BUDGET`).
    static let vertexBudget = 65535
    /// A layer's mesh holds at most this many vertices, its even cells' among them.
    static let layerVertices = 65535
    /// Outline simplification tolerance, layer px.
    static let simplify = 1.2
    /// The drawn line is looked for this far in from the outline, layer px.
    static let strokeLook = 24
    /// The second ring lies at most this far in, layer px.
    static let maxStroke = 14.0
    /// Left-out drawn pixels get a point among each block of this many px a side.
    static let repairBlock = 4

    /// How many vertices a figure's garments have come to along their drawings, as they are bound in turn
    /// (layerGpuBinding.ts `garmentVertices`).
    struct Budget {
        private(set) var along = 0
        /// Whether one more garment may be meshed along its drawing, of up to `maxVertices` (`garmentPixelsOf`).
        var hasRoom: Bool { along + maxVertices <= vertexBudget }
        /// Whether a garment of `along` vertices along its drawing and `cells` of its even cells fits a layer
        /// (`garmentBinding`), counted if it does.
        mutating func admit(_ along: Int, cells: Int) -> Bool {
            guard along + cells <= layerVertices else { return false }
            self.along += along; return true
        }
    }

    /// How a garment is meshed (`GarmentMeshOptions`).
    struct Options {
        /// The interior lattice's spacing, in canvas px: the even cell the layer would otherwise have.
        var cell: Double
        /// Spacing of the outline's points, in canvas px; half the cell when none.
        var edge: Double? = nil
        /// A pixel at least this opaque (of 255) is drawn.
        var alpha = 8.0
        /// The outline ring lies this many layer px outside the drawn pixels.
        var margin = 3.0
        /// Lay the second ring inside the outline's drawn line.
        var strokeRing = true
    }

    /// The even cell a garment's lattice is as far apart as, in canvas px (layerGrid.ts `evenLayerCell` as a top's: a
    /// standing figure's skirt is meshed as finely as her top): 30 px for one that sways, else 42, by her face's width over
    /// 310 when she stands (`figure`), else by her canvas's over 768, never under 0.6 of it.
    static func evenCell(phys: String?, face: Double, canvasWidth: Double, figure: Bool) -> Double {
        ((phys ?? "").isEmpty ? 42 : 30) * max(0.6,figure ? face / RigLayerMesh.figureTorsoFaceWidth : canvasWidth / 768)
    }

    /// Each vertex on the canvas.
    public let rest: [SIMD2<Float>]
    /// Each vertex over the layer's rectangle (0..1), as the even cells' local coordinates.
    public let local: [SIMD2<Float>]
    /// Its triangles, wound as the even cells' are.
    public let indices: [UInt16]
    /// Where the second ring lies, in layer px in from the outline ring (0: none).
    public let stroke: Double
    /// Drawn pixels no triangle covers (they would not be drawn), and drawn pixels.
    public let uncovered, drawn: Int

    /// `image` (straight RGBA, as the web reads a layer's pixels: `asRead`) meshed along what is drawn in it, laid on
    /// `rect` on the canvas. Nil where nothing is drawn or the mesh would pass `maxVertices` (`buildGarmentMesh`).
    static func build(_ image: RigContactRaster, rect: (x: Double, y: Double, w: Double, h: Double), options: Options) -> Self? {
        let w = image.width, h = image.height, pixels = image.pixels
        guard w >= 2, h >= 2, rect.w > 0, rect.h > 0, pixels.count >= w * h * 4 else { return nil }
        let margin = options.margin, fw = Double(w), fh = Double(h)
        // Canvas px per layer px.
        let scale = ((rect.w / fw) * (rect.h / fh)).squareRoot()
        let cell = max(2,options.cell / scale), edge = max(2,(options.edge ?? options.cell / 2) / scale)

        let solid = (0..<(w * h)).map { Double(pixels[$0 * 4 + 3]) >= options.alpha ? UInt8(1) : 0 }
        let drawn = solid.reduce(0) { $0 + Int($1) }
        if drawn == 0 { return nil }
        let fromSolid = RigGarmentOutline.chamfer(solid,w,h,edgeSeeds: false)
        let mask = fromSolid.map { Double($0) <= margin ? UInt8(1) : 0 }
        // Depth inside the mask: to its nearest empty pixel or the layer's edge.
        let depth = RigGarmentOutline.chamfer(mask.map { $0 == 0 ? 1 : 0 },w,h,edgeSeeds: true)

        var xs = [Double](), ys = [Double](), strokeSum = 0.0, strokeCount = 0, rings = [(points: [Point], normals: [Point])]()
        for outline in RigGarmentOutline.traceLoops(mask,w,h) {
            let simplified = RigGarmentOutline.simplifyClosed(outline,tolerance: simplify)
            if simplified.count < 3 { continue }
            let points = RigGarmentOutline.resampleClosed(simplified,spacing: edge,tolerance: max(0.5,margin - simplify))
            if points.count < 3 { continue }
            let normals = inwardNormals(points,mask,w,h)
            rings.append((points,normals))
            if !options.strokeRing { continue }
            for (point,normal) in zip(points,normals) {
                if let run = darkRun(image,solid,point,normal,margin) { strokeSum += Double(run); strokeCount += 1 }
            }
        }
        // One inset for the layer: its drawn line's usual width, beyond the margin.
        let stroke = !options.strokeRing || strokeCount == 0 ? 0 : min(maxStroke,margin + max(2,strokeSum / Double(strokeCount)) + 1)
        for (points,normals) in rings {
            for (p,n) in zip(points,normals) {
                xs.append(p.x); ys.append(p.y)
                if stroke == 0 { continue }
                let qx = p.x + n.x * stroke, qy = p.y + n.y * stroke
                // Only where the garment is thick enough for a band either side of its line.
                if RigGarmentOutline.sampleDepth(depth,w,h,qx,qy) >= stroke * 0.8 { xs.append(qx); ys.append(qy) }
            }
        }
        // The inside, on a triangular lattice, kept clear of the rings.
        let rowStep = cell * 3.0.squareRoot() / 2, clear = stroke + cell * 0.5
        var row = 0, y = cell / 2
        while y < fh {
            var x = row % 2 == 0 ? cell / 2 : cell
            while x < fw {
                if RigGarmentOutline.sampleDepth(depth,w,h,x,y) >= clear { xs.append(x); ys.append(y) }
                x += cell
            }
            row += 1; y += rowStep
        }
        if xs.count < 3 || xs.count > maxVertices { return nil }

        func inside(_ x: Double, _ y: Double, _ slack: Double) -> Bool { RigGarmentOutline.sampleFromSolid(fromSolid,w,h,x,y) <= margin + slack }
        func triangulate() -> [Int] {
            let triangles = delaunay(xs,ys)
            var kept = [Int]()
            for t in stride(from: 0,to: triangles.count,by: 3) {
                let a = triangles[t], b = triangles[t + 1], c = triangles[t + 2]
                let area = (xs[b] - xs[a]) * (ys[c] - ys[a]) - (xs[c] - xs[a]) * (ys[b] - ys[a])
                if abs(area) < 1e-6 { continue }
                let cx = (xs[a] + xs[b] + xs[c]) / 3, cy = (ys[a] + ys[b] + ys[c]) / 3
                if !inside(cx,cy,0.5) || !inside((xs[a] + xs[b]) / 2,(ys[a] + ys[b]) / 2,1.5) || !inside((xs[b] + xs[c]) / 2,(ys[b] + ys[c]) / 2,1.5)
                    || !inside((xs[c] + xs[a]) / 2,(ys[c] + ys[a]) / 2,1.5) { continue }
                // Wound as the even cells' triangles are.
                kept += area > 0 ? [a,b,c] : [a,c,b]
            }
            return kept
        }
        var kept = triangulate(), covered = coverage(w,h,xs,ys,kept)
        // Drawn pixels left out (a thin part the filter dropped a triangle across): a point among each few of them, and the
        // points joined again.
        for _ in 0..<3 {
            let before = xs.count
            for by in stride(from: 0,to: h,by: repairBlock) {
                for bx in stride(from: 0,to: w,by: repairBlock) {
                    var found = -1
                    search: for y in by..<min(h,by + repairBlock) {
                        for x in bx..<min(w,bx + repairBlock) {
                            let i = y * w + x
                            if solid[i] != 0 && !covered[i] { found = i; break search }
                        }
                    }
                    if found >= 0 { xs.append(Double(found % w) + 0.5); ys.append(Double(found / w) + 0.5) }
                }
            }
            if xs.count == before || xs.count > maxVertices { break }
            kept = triangulate(); covered = coverage(w,h,xs,ys,kept)
        }
        // Pixels those points still leave out: along a narrow gap a point set on one pixel can leave the next to a triangle
        // that lies across the gap, which is dropped. Each is laid as a square of its own after the rest, two triangles over
        // its four corners (one corner's vertex for all the squares that meet there). So every drawn pixel is covered,
        // nothing is laid across a gap, and what was joined before stays as it is. No more of them than a mesh may have
        // vertices for, and none when the points before have passed that already: a large drawing may leave millions out.
        if xs.count > maxVertices { return nil }
        var corners = [Int:Int]()
        func corner(_ x: Int, _ y: Int) -> Int {
            let key = y * (w + 1) + x
            if let seen = corners[key] { return seen }
            corners[key] = xs.count
            xs.append(Double(x)); ys.append(Double(y))
            return xs.count - 1
        }
        for i in 0..<(w * h) where solid[i] != 0 && !covered[i] {
            let x = i % w, y = i / w
            let a = corner(x,y), b = corner(x + 1,y), c = corner(x + 1,y + 1), d = corner(x,y + 1)
            kept += [a,b,c,a,c,d]
            if xs.count > maxVertices { return nil }
        }
        if !corners.isEmpty { covered = coverage(w,h,xs,ys,kept) }
        if kept.isEmpty { return nil }
        let uncovered = (0..<(w * h)).reduce(0) { $0 + (solid[$1] != 0 && !covered[$1] ? 1 : 0) }

        // Drop points no triangle uses.
        var remap = [Int](repeating: -1,count: xs.count), count = 0
        for index in kept where remap[index] == -1 { remap[index] = count; count += 1 }
        var rest = [SIMD2<Float>](repeating: .zero,count: count), local = rest
        for (i,j) in remap.enumerated() where j >= 0 {
            let u = xs[i] / fw, v = ys[i] / fh
            local[j] = SIMD2(Float(u),Float(v))
            rest[j] = SIMD2(Float(rect.x + u * rect.w),Float(rect.y + v * rect.h))
        }
        return .init(rest: rest,local: local,indices: kept.map { UInt16(remap[$0]) },stroke: stroke,uncovered: uncovered,drawn: drawn)
    }

    /// A layer's pixels as the web reads them (`readLayerPixels`): drawn on a canvas, which keeps them premultiplied in
    /// bytes, and read back straight, so the colour of a pixel not fully opaque comes back rounded twice.
    static func asRead(_ image: RigContactRaster) -> RigContactRaster {
        var pixels = image.pixels
        let k: Float = 1 / 255
        for i in stride(from: 0,to: pixels.count,by: 4) {
            let a = Int(pixels[i + 3])
            if a == 0 { pixels[i] = 0; pixels[i + 1] = 0; pixels[i + 2] = 0; continue }
            let inverse = 1 / (Float(a) * k)
            for c in 0..<3 {
                let premultiplied = (Int(pixels[i + c]) * a + 127) / 255
                pixels[i + c] = UInt8(min(255,((Float(premultiplied) * k * inverse) * 255).rounded(.toNearestOrEven)))
            }
        }
        return .init(width: image.width,height: image.height,pixels: pixels)
    }

    /// Each point's unit normal pointing into the mask.
    static func inwardNormals(_ points: [Point], _ mask: [UInt8], _ w: Int, _ h: Int) -> [Point] {
        let n = points.count
        func at(_ x: Double, _ y: Double) -> Bool {
            let px = floor(x), py = floor(y)
            return px >= 0 && py >= 0 && px < Double(w) && py < Double(h) && mask[Int(py) * w + Int(px)] == 1
        }
        return (0..<n).map { i in
            let a = points[(i + n - 1) % n], c = points[(i + 1) % n]
            var tx = c.x - a.x, ty = c.y - a.y
            let hypot = RigGarmentOutline.jsHypot(tx,ty), length = hypot != 0 && !hypot.isNaN ? hypot : 1
            tx /= length; ty /= length
            var nx = -ty, ny = tx
            let p = points[i]
            // Whichever side the mask is on, a couple of px off the outline.
            var votes = 0
            for step in [1.5,3,5] { votes += (at(p.x + nx * step,p.y + ny * step) ? 1 : 0) - (at(p.x - nx * step,p.y - ny * step) ? 1 : 0) }
            if votes < 0 { nx = -nx; ny = -ny }
            return Point(nx,ny)
        }
    }

    /// How wide the drawn line is at an outline point: walking in, the run of drawn pixels much darker than the fill beyond
    /// them. Nil where no such run is found (a garment drawn without a dark line there, or too thin to tell).
    static func darkRun(_ image: RigContactRaster, _ solid: [UInt8], _ p: Point, _ n: Point, _ margin: Double) -> Int? {
        let w = image.width, h = image.height, pixels = image.pixels
        // Luminance at each step in; not a number off the drawing (a point that is no number is off it too).
        let lum = (0...strokeLook).map { t -> Double in
            let x = floor(p.x + n.x * (margin + Double(t))), y = floor(p.y + n.y * (margin + Double(t)))
            guard x >= 0, y >= 0, x < Double(w), y < Double(h), solid[Int(y) * w + Int(x)] != 0 else { return .nan }
            let i = (Int(y) * w + Int(x)) * 4
            return 0.299 * Double(pixels[i]) + 0.587 * Double(pixels[i + 1]) + 0.114 * Double(pixels[i + 2])
        }
        let tail = lum[(strokeLook - 6)...].filter(\.isFinite).sorted()
        if tail.count < 3 { return nil }
        let fill = tail[tail.count >> 1]
        var start = -1
        for (t,l) in lum.enumerated() where l.isFinite {
            if l < fill * 0.65 { start = t; break }
            if t > 6 { return nil }
        }
        if start < 0 { return nil }
        var end = start
        while end + 1 < lum.count && lum[end + 1].isFinite && lum[end + 1] < fill * 0.65 { end += 1 }
        let run = end - start + 1
        return Double(run) <= maxStroke ? start + run : nil
    }

    /// Delaunay triangulation (Bowyer–Watson), deterministic: points are nudged by a fixed sub-pixel pattern so that
    /// lattice points on one circle do not tie. Triangles as index triples.
    static func delaunay(_ xs: [Double], _ ys: [Double]) -> [Int] {
        let n = xs.count
        var px = [Double](repeating: 0,count: n + 3), py = px
        var minX = Double.infinity, minY = Double.infinity, maxX = -Double.infinity, maxY = -Double.infinity
        for i in 0..<n {
            // A fixed nudge per point, 1e-4 px at most (`Math.imul`: the product's low 32 bits).
            let hash = UInt32(truncatingIfNeeded: i + 1) &* 2_654_435_761
            px[i] = xs[i] + (Double(hash & 0xFFFF) / 65535 - 0.5) * 2e-4
            py[i] = ys[i] + (Double(hash >> 16) / 65535 - 0.5) * 2e-4
            minX = min(minX,px[i]); minY = min(minY,py[i]); maxX = max(maxX,px[i]); maxY = max(maxY,py[i])
        }
        let span = max(maxX - minX,maxY - minY,1), midX = (minX + maxX) / 2, midY = (minY + maxY) / 2
        px[n] = midX - 20 * span; py[n] = midY - span
        px[n + 1] = midX; py[n + 1] = midY + 20 * span
        px[n + 2] = midX + 20 * span; py[n + 2] = midY - span
        // A triangle's corners and its circle: its centre and its radius squared.
        struct Triangle { let a, b, c: Int, x, y, r2: Double }
        func triangle(_ a: Int, _ b: Int, _ c: Int) -> Triangle {
            let ax = px[a], ay = py[a], bx = px[b], by = py[b], cx = px[c], cy = py[c]
            let d = 2 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by))
            if abs(d) < 1e-18 { return .init(a: a,b: b,c: c,x: midX,y: midY,r2: .infinity) }
            let a2 = ax * ax + ay * ay, b2 = bx * bx + by * by, c2 = cx * cx + cy * cy
            let ux = (a2 * (by - cy) + b2 * (cy - ay) + c2 * (ay - by)) / d
            let uy = (a2 * (cx - bx) + b2 * (ax - cx) + c2 * (bx - ax)) / d
            return .init(a: a,b: b,c: c,x: ux,y: uy,r2: (ax - ux) * (ax - ux) + (ay - uy) * (ay - uy))
        }
        var triangles = [triangle(n,n + 1,n + 2)]
        // Insert in a spread order (by a fixed shuffle), which keeps the bad cavity small.
        var order = Array(0..<n)
        for i in stride(from: n - 1,to: 0,by: -1) {
            let j = Int((UInt32(truncatingIfNeeded: i + 7) &* 2_246_822_519) % UInt32(i + 1))
            order.swapAt(i,j)
        }
        // The edges of the triangles a point takes out, in the order met, and how many of them each is of.
        var keep = [Triangle](), edges = [(u: Int, v: Int, times: Int)](), seen = [Int:Int]()
        for p in order {
            let x = px[p], y = py[p]
            keep.removeAll(keepingCapacity: true); edges.removeAll(keepingCapacity: true); seen.removeAll(keepingCapacity: true)
            for t in triangles {
                let dx = x - t.x, dy = y - t.y
                if dx * dx + dy * dy < t.r2 {
                    for (u,v) in [(t.a,t.b),(t.b,t.c),(t.c,t.a)] {
                        let key = min(u,v) * (n + 3) + max(u,v)
                        if let at = seen[key] { edges[at].times += 1 } else { seen[key] = edges.count; edges.append((u,v,1)) }
                    }
                } else { keep.append(t) }
            }
            for edge in edges where edge.times == 1 { keep.append(triangle(edge.u,edge.v,p)) }
            swap(&triangles,&keep)
        }
        return triangles.filter { $0.a < n && $0.b < n && $0.c < n }.flatMap { [$0.a,$0.b,$0.c] }
    }

    /// Which pixels' centres some triangle covers.
    static func coverage(_ w: Int, _ h: Int, _ xs: [Double], _ ys: [Double], _ triangles: [Int]) -> [Bool] {
        var covered = [Bool](repeating: false,count: w * h)
        for t in stride(from: 0,to: triangles.count,by: 3) {
            let a = triangles[t], b = triangles[t + 1], c = triangles[t + 2]
            let x0 = Int(max(0,floor(min(xs[a],xs[b],xs[c]) - 0.5))), x1 = Int(min(Double(w - 1),ceil(max(xs[a],xs[b],xs[c]))))
            let y0 = Int(max(0,floor(min(ys[a],ys[b],ys[c]) - 0.5))), y1 = Int(min(Double(h - 1),ceil(max(ys[a],ys[b],ys[c]))))
            let det = (ys[b] - ys[c]) * (xs[a] - xs[c]) + (xs[c] - xs[b]) * (ys[a] - ys[c])
            if abs(det) < 1e-12 || x0 > x1 || y0 > y1 { continue }
            for y in y0...y1 {
                for x in x0...x1 {
                    let cx = Double(x) + 0.5, cy = Double(y) + 0.5
                    let u = ((ys[b] - ys[c]) * (cx - xs[c]) + (xs[c] - xs[b]) * (cy - ys[c])) / det
                    let v = ((ys[c] - ys[a]) * (cx - xs[c]) + (xs[a] - xs[c]) * (cy - ys[c])) / det
                    if u >= -1e-6 && v >= -1e-6 && 1 - u - v >= -1e-6 { covered[y * w + x] = true }
                }
            }
        }
        return covered
    }
}
