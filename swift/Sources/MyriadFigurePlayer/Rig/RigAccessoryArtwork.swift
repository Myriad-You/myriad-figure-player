import Foundation

/// accessoryComponents.ts and accessoryDuplicate.ts; straight RGBA is required for colour evidence.
public enum RigAccessoryArtwork {
    public struct Layer: Decodable, Sendable {
        public let id: Int, source: RigPlaybackDocument.Layer
        public init(id: Int, source: RigPlaybackDocument.Layer) { self.id = id; self.source = source }
    }
    public struct Target: Sendable {
        public let layer: RigPlaybackDocument.Layer, image: RigContactRaster
        public init(layer: RigPlaybackDocument.Layer, image: RigContactRaster) { self.layer = layer; self.image = image }
    }
    /// splitPairedHeadAccessory (accessoryComponents.ts:14, ccad8ac89): a pair either side of the face in one layer (two
    /// earrings, two hair clips) as two layers, one each side: each then hangs from what it is on (an ear, the lock it is
    /// clipped to) instead of both from a point between them. Only across a clear transparent gap about the face's middle;
    /// a band or a hat that goes across stays whole.
    public static func splitPairedHeadAccessory(_ source: RigPlaybackDocument.Layer, image: RigContactRaster?, faceCenterX: Double, fallbackZ: Double? = nil) -> [RigPlaybackDocument.Layer]? {
        guard ["earwear","headwear"].contains(source.role), source.group == "head", (source.side ?? "").isEmpty, (source.phys ?? "").isEmpty, (source.fade ?? "").isEmpty, source.layerMount == nil, let image, image.valid, image.width >= 4,
              let center = Int(exactly: floor((faceCenterX - source.x) / source.w * Double(image.width))), center > 0, center < image.width - 1 else { return nil }
        var columns = Array(repeating: 0,count: image.width)
        for y in 0..<image.height { for x in 0..<image.width where image.pixels[(y * image.width + x) * 4 + 3] > 0 { columns[x] += 1 } }
        guard columns[center] == 0 else { return nil }
        var left = center, right = center
        while left > 0 && columns[left - 1] == 0 { left -= 1 }
        while right + 1 < image.width && columns[right + 1] == 0 { right += 1 }
        guard Double(right - left + 1) >= max(2,Double(image.width) * 0.12), columns[..<left].reduce(0,+) >= 16, columns[(right + 1)...].reduce(0,+) >= 16 else { return nil }
        let cut = floor(Double(left + right + 1) / 2) / Double(image.width)
        return [source.earwearPart(side: "L",start: 0,end: cut,fallbackZ: fallbackZ),source.earwearPart(side: "R",start: cut,end: 1,fallbackZ: fallbackZ)]
    }
    public static func removeNeckComponents(_ source: RigPlaybackDocument.Layer, image art: RigContactRaster, targets: [Target], neckTop: Double) -> RigContactRaster? {
        guard source.role == "headwear", (source.fade ?? "").isEmpty, (source.phys ?? "").isEmpty, art.valid, !targets.isEmpty, neckTop.isFinite else { return nil }
        let n = art.width * art.height
        var visited = Array(repeating: false,count: n), components = [[Int]]()
        for start in 0..<n {
            if visited[start] || art.pixels[start * 4 + 3] == 0 { continue }
            var queue = [start], k = 0; visited[start] = true
            while k < queue.count {
                let p = queue[k], x = p % art.width, y = p / art.width; k += 1
                for dy in -1...1 { for dx in -1...1 {
                    let nx = x + dx, ny = y + dy
                    if nx < 0 || ny < 0 || nx >= art.width || ny >= art.height { continue }
                    let q = ny * art.width + nx
                    if visited[q] || art.pixels[q * 4 + 3] == 0 { continue }
                    visited[q] = true; queue.append(q)
                } }
            }
            components.append(queue)
        }
        guard components.count >= 2 else { return nil }
        var output: [UInt8]?
        for component in components {
            let solid = component.filter { art.pixels[$0 * 4 + 3] >= 220 }
            if solid.count < 32 || Double(component.count) > Double(n) * 0.5 { continue }
            func world(_ p: Int) -> SIMD2<Double> { SIMD2(source.x + (Double(p % art.width) + 0.5) / Double(art.width) * source.w,source.y + (Double(p / art.width) + 0.5) / Double(art.height) * source.h) }
            if solid.contains(where: { world($0).y < neckTop }) { continue }
            let matched = targets.contains { target in
                let b = target.layer, image = target.image
                guard b.role == "neckwear", (b.fade ?? "").isEmpty, (b.phys ?? "").isEmpty, image.valid else { return false }
                for dy in -1...1 { for dx in -1...1 {
                    var covered = 0.0, close = 0.0, errorSum = 0.0, sa = 0.0, sb = 0.0, saa = 0.0, sbb = 0.0, sab = 0.0
                    for p in solid {
                        let point = world(p)
                        guard let bx0 = Int(exactly: floor((point.x - b.x) / b.w * Double(image.width))), let by0 = Int(exactly: floor((point.y - b.y) / b.h * Double(image.height))), bx0 >= -1, by0 >= -1, bx0 <= image.width, by0 <= image.height else { continue }
                        let bx = bx0 + dx, by = by0 + dy
                        if bx < 0 || by < 0 || bx >= image.width || by >= image.height { continue }
                        let q = (by * image.width + bx) * 4
                        if image.pixels[q + 3] < 220 { continue }
                        covered += 1
                        let error = (0..<3).map { abs(Double(art.pixels[p * 4 + $0]) - Double(image.pixels[q + $0])) }.max()!
                        if error <= 24 { close += 1 }; errorSum += error
                        let a = (0..<3).reduce(0.0) { $0 + Double(art.pixels[p * 4 + $1]) } / 3, v = (0..<3).reduce(0.0) { $0 + Double(image.pixels[q + $1]) } / 3
                        sa += a; sb += v; saa += a * a; sbb += v * v; sab += a * v
                    }
                    if covered / Double(solid.count) < 0.97 || close / Double(solid.count) < 0.75 || errorSum / covered > 16 { continue }
                    let va = saa - sa * sa / covered, vb = sbb - sb * sb / covered
                    if va / covered < 100 || vb / covered < 100 { continue }
                    if (sab - sa * sb / covered) / sqrt(va * vb) >= 0.75 { return true }
                } }
                return false
            }
            if matched {
                if output == nil { output = art.pixels }
                for p in component { output![p * 4 + 3] = 0 }
            }
        }
        return output.map { .init(width: art.width,height: art.height,pixels: $0) }
    }
    public static func duplicates(_ layers: [Layer], read: (Layer) -> RigContactRaster?) -> Set<Int> {
        var duplicates = Set<Int>(); let accessories: Set<String> = ["neckwear","headwear","earwear","eyewear"]
        for i in layers.indices {
            let a = layers[i].source; if !accessories.contains(a.role) { continue }
            for j in 0..<i {
                let b = layers[j].source
                if layers[(j + 1)..<i].contains(where: { overlaps($0.source,a) }) { continue }
                if (a.fade ?? "").isEmpty, (a.phys ?? "").isEmpty, ["neck","topwear","front-hair","back-hair"].contains(b.role), a.group == b.group,
                   embedded(a,b,art: read(layers[i]),base: read(layers[j])) { duplicates.insert(layers[i].id); break }
                if duplicates.contains(layers[j].id) || a.role != b.role || a.side != b.side || a.group != b.group || a.depth != b.depth || a.fade != b.fade || a.x != b.x || a.y != b.y || a.w != b.w || a.h != b.h { continue }
                if let pa = read(layers[i]), let pb = read(layers[j]), pa.valid, pb.valid, pa.width == pb.width, pa.height == pb.height, pa.pixels == pb.pixels { duplicates.insert(layers[i].id); break }
            }
        }
        return duplicates
    }
    public static func overlaps(_ a: RigPlaybackDocument.Layer, _ b: RigPlaybackDocument.Layer) -> Bool { a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y }
    private static func embedded(_ a: RigPlaybackDocument.Layer, _ b: RigPlaybackDocument.Layer, art: RigContactRaster?, base: RigContactRaster?) -> Bool {
        guard a.x >= b.x, a.y >= b.y, a.x + a.w <= b.x + b.w, a.y + a.h <= b.y + b.h, let art, let base, art.valid, base.valid else { return false }
        var count = 0, low = 255, high = 0
        for y in 0..<art.height { for x in 0..<art.width {
            let p = (y * art.width + x) * 4; if art.pixels[p + 3] < 16 { continue }
            let wx = a.x + (Double(x) + 0.5) / Double(art.width) * a.w, wy = a.y + (Double(y) + 0.5) / Double(art.height) * a.h
            guard let bx = Int(exactly: floor((wx - b.x) / b.w * Double(base.width))), let by = Int(exactly: floor((wy - b.y) / b.h * Double(base.height))), bx >= 0, by >= 0, bx < base.width, by < base.height else { return false }
            let q = (by * base.width + bx) * 4
            if base.pixels[q + 3] != 255 || (0..<3).contains(where: { art.pixels[p + $0] != base.pixels[q + $0] }) { return false }
            low = min(low,Int(art.pixels[p])); high = max(high,Int(art.pixels[p])); count += 1
        } }
        return count >= 16 && high - low >= 30
    }
}
