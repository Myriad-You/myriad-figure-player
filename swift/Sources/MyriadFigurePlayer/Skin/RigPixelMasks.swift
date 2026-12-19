import Foundation

/// pixelMasks.ts: masks over a drawing's pixels, one byte per pixel, row by row.
public enum RigPixelMasks {
    /// Chessboard dilation by `radius` pixels, as a separable max over rows then columns.
    public static func dilate(_ mask: [UInt8], width: Int, height: Int, radius: Int) -> [UInt8] { spread(mask,width,height,radius,1) }
    /// Chessboard erosion by `radius` pixels.
    static func erode(_ mask: [UInt8], width: Int, height: Int, radius: Int) -> [UInt8] { spread(mask,width,height,radius,0) }
    private static func spread(_ mask: [UInt8], _ width: Int, _ height: Int, _ radius: Int, _ value: UInt8) -> [UInt8] {
        let far = 1 << 40, other: UInt8 = 1 - value
        var rows = [UInt8](repeating: 0,count: mask.count)
        for y in 0..<height {
            var last = -far
            for x in 0..<width {
                if mask[y * width + x] == value { last = x }
                rows[y * width + x] = x - last <= radius ? value : other
            }
            last = far
            for x in stride(from: width - 1,through: 0,by: -1) {
                if mask[y * width + x] == value { last = x }
                if last - x <= radius { rows[y * width + x] = value }
            }
        }
        var out = [UInt8](repeating: 0,count: mask.count)
        for x in 0..<width {
            var last = -far
            for y in 0..<height {
                if rows[y * width + x] == value { last = y }
                out[y * width + x] = y - last <= radius ? value : other
            }
            last = far
            for y in stride(from: height - 1,through: 0,by: -1) {
                if rows[y * width + x] == value { last = y }
                if last - y <= radius { out[y * width + x] = value }
            }
        }
        return out
    }
    /// Pixels from the nearest pixel outside `mask`, two-pass chamfer, stored as Float32.
    public static func insideDistance(_ mask: [UInt8], width: Int, height: Int) -> [Float] {
        let far = Float(width + height)
        var distance = mask.map { $0 != 0 ? far : 0 }
        for y in 0..<height { for x in 0..<width {
            let p = y * width + x
            if mask[p] == 0 { continue }
            if x > 0 { distance[p] = min(distance[p],distance[p - 1] + 1) }
            if y > 0 { distance[p] = min(distance[p],distance[p - width] + 1) }
        } }
        for y in stride(from: height - 1,through: 0,by: -1) { for x in stride(from: width - 1,through: 0,by: -1) {
            let p = y * width + x
            if mask[p] == 0 { continue }
            if x < width - 1 { distance[p] = min(distance[p],distance[p + 1] + 1) }
            if y < height - 1 { distance[p] = min(distance[p],distance[p + width] + 1) }
        } }
        return distance
    }
    /// Math.round, then a Uint8ClampedArray store.
    public static func byte(_ value: Double) -> UInt8 {
        guard value.isFinite else { return value > 0 ? 255 : 0 }
        return UInt8(max(0,min(255,RigHeadTurn.jsRound(value))))
    }
    /// Which pixels of a drawing other drawings cover with at least `threshold` alpha, sampled at pixel centres.
    public static func covered(_ box: RigLayerBounds, width: Int, height: Int, by covers: [(layer: RigLayerBounds, image: RigContactRaster)], threshold: UInt8) -> [UInt8] {
        let pixelX = box.w / Double(width), pixelY = box.h / Double(height)
        var covered = [UInt8](repeating: 0,count: width * height)
        for cover in covers {
            let art = cover.image, layer = cover.layer
            guard art.pixels.count == art.width * art.height * 4 else { continue }
            for y in 0..<height {
                guard let ay = index((box.y + (Double(y) + 0.5) * pixelY - layer.y) / layer.h * Double(art.height)), ay >= 0, ay < art.height else { continue }
                for x in 0..<width {
                    guard let ax = index((box.x + (Double(x) + 0.5) * pixelX - layer.x) / layer.w * Double(art.width)), ax >= 0, ax < art.width else { continue }
                    if art.pixels[(ay * art.width + ax) * 4 + 3] >= threshold { covered[y * width + x] = 1 }
                }
            }
        }
        return covered
    }
    /// Math.floor as an index; NaN and out-of-range values index nothing.
    public static func index(_ value: Double) -> Int? {
        let f = floor(value)
        return f.isFinite && abs(f) < 1e15 ? Int(f) : nil
    }
    public static func lightness(_ pixels: [UInt8], _ p: Int) -> Double { Double(pixels[p * 4]) * 0.299 + Double(pixels[p * 4 + 1]) * 0.587 + Double(pixels[p * 4 + 2]) * 0.114 }
}
