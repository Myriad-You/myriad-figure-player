import Foundation

/// Rest-space evidence for an open neck. Explicit collar topology always wins.
public enum RigNeckSurface {
    public struct Bounds: Codable, Sendable, Equatable { public let left, top, right, bottom: Int }
    public struct Contour: Codable, Sendable, Equatable { public let left, right: Double, bands: [Float] }
    public struct Plan: Codable, Sendable, Equatable {
        public let neckID, bodyID: Int, fadeStart, fadeEnd: Double, contour: Contour
    }
    public static func opaqueBounds(_ image: RigContactRaster) -> Bounds? {
        guard image.valid else { return nil }
        var left = image.width, right = 0, top = image.height, bottom = 0
        for y in 0..<image.height { for x in 0..<image.width where image.pixels[(y * image.width + x) * 4 + 3] >= 16 {
            left = min(left,x); right = max(right,x + 1); top = min(top,y); bottom = max(bottom,y + 1)
        } }
        return right > left && bottom > top ? .init(left: left,top: top,right: right,bottom: bottom) : nil
    }
    public static func contour(width: Int, height: Int, bounds: Bounds, agreement: [UInt8], start: Int, end: Int) throws -> Contour {
        guard width > 0, height > 0, width <= 8192, height <= 8192, agreement.count == width * height,
              bounds.left >= 0, bounds.right <= width, bounds.left < bounds.right, bounds.top >= 0, bounds.bottom <= height,
              bounds.top <= start, start <= end, end < bounds.bottom else { throw FigureError.invalid(String(localized: "rigAsset.error.neckFadeRange", defaultValue: "颈部渐隐轮廓范围无效")) }
        var bands = [Float](repeating: 0,count: 32)
        let radius = max(1,Int(floor(Double(bounds.right - bounds.left) * 0.06 + 0.5))), minimumRun = max(3,Int(ceil(Double(bounds.bottom - bounds.top) * 0.04)))
        for column in 0..<16 {
            let center = Double(bounds.left) + Double(column) / 15 * Double(bounds.right - bounds.left - 1)
            let left = max(bounds.left,Int(floor(center - Double(radius)))), right = min(bounds.right,Int(ceil(center + Double(radius) + 1)))
            var run = 0, bestStart = start, bestEnd = end, bestLength = 0
            for y in start...end {
                var valid = 0, matches = 0
                for x in left..<right { let value = agreement[y * width + x]; if value != 0 { valid += 1; if value == 2 { matches += 1 } } }
                run = Double(valid) >= Double(right - left) * 0.5 && Double(matches) / Double(valid) >= 0.85 ? run + 1 : 0
                if run >= minimumRun && run > bestLength { bestLength = run; bestStart = y - run + 1; bestEnd = y }
            }
            bands[column * 2] = Float((Double(bestStart) + 0.5) / Double(height)); bands[column * 2 + 1] = Float((Double(bestEnd) + 0.5) / Double(height))
        }
        // JS reads Float32 values, computes in double precision, then stores Float32 again.
        for _ in 0..<2 { let previous = bands; for column in 1..<15 { for edge in 0..<2 {
            let i = column * 2 + edge; bands[i] = Float((Double(previous[i - 2]) + 2 * Double(previous[i]) + Double(previous[i + 2])) / 4)
        } } }
        return .init(left: (Double(bounds.left) + 0.5) / Double(width),right: (Double(bounds.right) - 0.5) / Double(width),bands: bands)
    }
    /// neckBodies: her top where her neck can be drawn on it, the layers of it drawn under her face. A top, or a piece of
    /// a split one, drawn over her face (an edit can put a piece over her hair) is over her neck too: the neck is not
    /// lifted over it, nor read against it. `split` is the ids of a split figure's pieces among them, read as the one
    /// surface they draw (docs/format.md §5.14.5; nil for a figure not split); `bodies` the layers the neck may meet: the
    /// topmost of those pieces, standing for them all, or each top of a figure not split.
    public static func bodies(_ layers: [RigAccessoryArtwork.Layer]) -> (bodies: [RigAccessoryArtwork.Layer], split: [Int]?) {
        let tops = layers.prefix(layers.firstIndex { $0.source.role == "face" } ?? layers.count)
        guard let surface = RigPieces.splitTop(layers.map { ($0.id,$0.source) }) else {
            return (tops.filter { $0.source.role == "topwear" && !RigLayerSemantics.isLiningPiece($0.source.name) },nil)
        }
        let split = tops.filter { surface.contains($0.id) }
        return (Array(split.suffix(1)),split.map(\.id))
    }
    public static func resolve(layers: [RigAccessoryArtwork.Layer], images: [Int:RigContactRaster], faceBottom: Double, neckBottom: Double) -> Plan? {
        guard !layers.contains(where: { ["collar-front","collar-back"].contains($0.source.role) }), faceBottom.isFinite, neckBottom.isFinite,
              Set(layers.map(\.id)).count == layers.count else { return nil }
        let necks = layers.filter { $0.source.role == "neck" }
        guard necks.count == 1, let entry = necks.first, valid(entry.source), let art = images[entry.id], art.height >= 8, let bounds = opaqueBounds(art) else { return nil }
        let neck = entry.source, visibleHeight = Double(bounds.bottom - bounds.top), visibleWidth = Double(bounds.right - bounds.left)
        var candidates = [Plan]()
        // A lining tucked behind the neck is no body the neck meets (53aaeb640). A split figure's top is one body, its
        // topmost piece under her face standing for it (`images` give the surface's pixels, RigNeckSurfaceLayout;
        // docs/format.md §5.14.5).
        for target in bodies(layers).bodies {
            let body = target.source
            guard valid(body), body.x < neck.x + neck.w, body.x + body.w > neck.x, body.y < neck.y + neck.h, let image = images[target.id], image.valid else { continue }
            let top = max(neck.y,faceBottom), upperEnd = top + max(0,neckBottom - top) * 0.35
            var upper = 0, covered = 0, openRows = 0, openRun = 0
            var matching = [UInt8](repeating: 0,count: art.height), blending = matching, supported = matching, agreement = [UInt8](repeating: 0,count: art.width * art.height)
            for y in bounds.top..<bounds.bottom {
                let wy = neck.y + (Double(y) + 0.5) / Double(art.height) * neck.h
                var rowPixels = 0, opaquePixels = 0, matches = 0, blendMatches = 0, unsupported = 0, rowCovered = 0
                for x in bounds.left..<bounds.right {
                    let n = (y * art.width + x) * 4; if art.pixels[n + 3] < 16 { continue }
                    let wx = neck.x + (Double(x) + 0.5) / Double(art.width) * neck.w, b = pixel(image,body,wx,wy), alpha = b.map { Int(image.pixels[$0 + 3]) } ?? 0
                    if wy >= top && wy <= upperEnd { upper += 1; if alpha >= 16 { covered += 1 } }
                    rowPixels += 1; if alpha >= 16 { rowCovered += 1 }; if alpha < 250 { unsupported += 1 }
                    guard art.pixels[n + 3] >= 240, alpha >= 250, let b else { continue }
                    opaquePixels += 1
                    let r = Int(art.pixels[n]) - Int(image.pixels[b]), g = Int(art.pixels[n + 1]) - Int(image.pixels[b + 1]), blue = Int(art.pixels[n + 2]) - Int(image.pixels[b + 2]), error = r * r * 2 + g * g * 4 + blue * blue
                    let match = error <= 12 * 12 * 7
                    if error <= 24 * 24 * 7 { blendMatches += 1 }; agreement[y * art.width + x] = match ? 2 : 1; if match { matches += 1 }
                }
                supported[y] = rowPixels == 0 || unsupported == 0 ? 1 : 0
                if wy >= top && wy <= upperEnd && rowPixels >= 4 { openRun = Double(rowCovered) / Double(rowPixels) < 0.2 ? openRun + 1 : 0; openRows = max(openRows,openRun) }
                let usable = supported[y] != 0 && Double(opaquePixels) >= max(4,visibleWidth * 0.2)
                matching[y] = usable && Double(matches) / Double(opaquePixels) >= 0.85 ? 1 : 0
                blending[y] = usable && Double(blendMatches) / Double(opaquePixels) >= 0.7 ? 1 : 0
            }
            let exposedRows = max(0,neckBottom - top) / neck.h * Double(art.height), openAperture = Double(openRows) >= max(3,exposedRows * 0.12)
            if upper < 24 || (Double(covered) / Double(upper) >= 0.5 && (!openAperture || Double(covered) / Double(upper) >= 0.65)) { continue }
            var end = bounds.bottom - 1; while end >= 0 && matching[end] == 0 { end -= 1 }
            if Double(end) < Double(bounds.top) + visibleHeight * 0.85 { continue }
            var start = end
            while Double(start) > Double(bounds.top) + visibleHeight * 0.5 && blending[start - 1] != 0 { start -= 1 }
            while end + 1 < bounds.bottom && blending[end + 1] != 0 { end += 1 }
            if supported[start..<bounds.bottom].contains(0) { continue }
            let strongRows = matching[start...end].reduce(0) { $0 + Int($1) }
            guard strongRows >= 3, Double(end - start + 1) >= max(4,visibleHeight * 0.08), let contour = try? contour(width: art.width,height: art.height,bounds: bounds,agreement: agreement,start: start,end: end) else { continue }
            candidates.append(.init(neckID: entry.id,bodyID: target.id,fadeStart: (Double(start) + 0.5) / Double(art.height),fadeEnd: (Double(end) + 0.5) / Double(art.height),contour: contour))
        }
        return candidates.count == 1 ? candidates[0] : nil
    }
    public static func valid(_ layer: RigPlaybackDocument.Layer) -> Bool { [layer.x,layer.y,layer.w,layer.h].allSatisfy(\.isFinite) && layer.w > 0 && layer.h > 0 }
    public static func pixel(_ image: RigContactRaster, _ layer: RigPlaybackDocument.Layer, _ x: Double, _ y: Double) -> Int? {
        guard let px = Int(exactly: floor((x - layer.x) / layer.w * Double(image.width))), let py = Int(exactly: floor((y - layer.y) / layer.h * Double(image.height))), px >= 0, py >= 0, px < image.width, py < image.height else { return nil }
        return (py * image.width + px) * 4
    }
}
