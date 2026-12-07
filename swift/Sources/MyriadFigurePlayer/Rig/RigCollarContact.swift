import Foundation

/// Alpha-derived front collar controls, in asset coordinates. Handles retain upstream Float32 precision.
public struct RigCollarContact: Codable, Sendable {
    public let handles: [Float]
    public let contactPairs: [UInt16]
    public let gridX, gridY: [Double]
    public let closurePoint: RigBodyAnchors.Point?

    public static func build(image: RigContactRaster, layer: RigLayerBounds, neckCenterX: Double? = nil) -> Self? {
        guard image.valid, image.width >= 8, image.height >= 8, layer.valid else { return nil }
        let neck = neckCenterX ?? (layer.x + layer.w / 2)
        guard neck.isFinite else { return nil }
        let w = image.width, h = image.height
        let cx = max(1, min(Double(w - 2), (neck - layer.x) / max(1, layer.w) * Double(w)))
        let maximumY = max(1, Int(floor(Double(h) * 0.62))), gap = max(3, Int((Double(w) * 0.025).rounded()))
        func opaque(_ x: Int, _ y: Int) -> Bool { image.pixels[(y * w + x) * 4 + 3] > 18 }
        struct Row {
            public let y, outerLeft, innerLeft, innerRight, outerRight: Int
        }
        func row(_ y: Int) -> Row? {
            var il = Int(floor(cx)), ir = Int(ceil(cx))
            while il >= 0 && !opaque(il, y) { il -= 1 }
            while ir < w && !opaque(ir, y) { ir += 1 }
            guard il >= 0, ir < w, ir - il - 1 >= gap else { return nil }
            var ol = 0, or = w - 1
            while ol < il && !opaque(ol, y) { ol += 1 }
            while or > ir && !opaque(or, y) { or -= 1 }
            guard ol < il, or > ir else { return nil }
            return Row(y: y, outerLeft: ol, innerLeft: il, innerRight: ir, outerRight: or)
        }
        var rows: [Row] = [], misses = 0
        for y in 0...maximumY {
            if let r = row(y) { rows.append(r); misses = 0 }
            else if !rows.isEmpty {
                misses += 1
                if misses > max(3, Int((Double(h) * 0.035).rounded())) { break }
            }
        }
        guard rows.count >= 5 else { return nil }
        var samples: [Row] = []
        let count = min(6, rows.count)
        for i in 0..<count {
            let target = Double(rows[0].y) + Double((rows.last!.y - rows[0].y) * i) / Double(count - 1)
            var best = rows[0]
            for r in rows where abs(Double(r.y) - target) < abs(Double(best.y) - target) { best = r }
            if samples.last?.y == best.y { continue }
            let nearby = rows.filter { abs($0.y - best.y) <= 2 }
            func median(_ key: KeyPath<Row, Int>) -> Int { nearby.map { $0[keyPath: key] }.sorted()[nearby.count / 2] }
            samples.append(Row(y: best.y, outerLeft: median(\.outerLeft), innerLeft: median(\.innerLeft), innerRight: median(\.innerRight), outerRight: median(\.outerRight)))
        }
        guard samples.count >= 4 else { return nil }
        let sx = layer.w / Double(w), sy = layer.h / Double(h)
        var handles: [Float] = [], pairs: [UInt16] = [], gx: [Double] = [], gy: [Double] = []
        for s in samples {
            let y = layer.y + (Double(s.y) + 0.5) * sy
            let xs = [s.outerLeft, s.innerLeft + 1, s.innerRight, s.outerRight + 1].map { layer.x + Double($0) * sx }
            let first = UInt16(handles.count / 2)
            for x in xs { handles.append(contentsOf: [Float(x), Float(y)]) }
            pairs.append(contentsOf: [first + 1, first + 2]); gx.append(contentsOf: xs); gy.append(y)
        }
        var closure: RigBodyAnchors.Point?
        let end = min(h - 1, Int(ceil(Double(h) * 0.75))), start = rows.last!.y + 1
        if start <= end {
            for y in start...end where opaque(Int(floor(cx)), y) || opaque(Int(ceil(cx)), y) {
                closure = .init(x: layer.x + (cx + 0.5) * sx, y: layer.y + (Double(y) + 0.5) * sy); break
            }
        }
        if let closure { gx.append(closure.x); gy.append(closure.y) }
        let bottom = layer.y + layer.h
        for x in [layer.x, layer.x + layer.w / 2, layer.x + layer.w] {
            handles.append(contentsOf: [Float(x), Float(bottom)]); gx.append(x)
        }
        gy.append(bottom)
        return Self(handles: handles, contactPairs: pairs, gridX: gx, gridY: gy, closurePoint: closure)
    }
}
