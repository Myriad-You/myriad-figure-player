import Foundation

public struct RigLayerBounds: Codable, Sendable {
    public let x, y, w, h: Double
    public let side: String?
    public var valid: Bool { [x, y, w, h].allSatisfy(\.isFinite) && w > 0 && h > 0 }
}
public struct RigFaceBounds: Codable, Sendable { public let x0, y0, x1, y1: Double }
public struct RigContactAnchors: Codable, Sendable {
    public let face: RigFaceBounds
    public let neckPivot: RigBodyAnchors.Point
    public let neckBottom: Double
    public var skeleton: RigSkeletonPlayback? = nil
}
/// Cropped, top-left-origin, straight RGBA8. Binding predicates must not receive premultiplied color channels.
public struct RigContactRaster: Codable, Sendable {
    public let width, height: Int
    public let pixels: [UInt8]
    public init(width: Int, height: Int, pixels: [UInt8]) { self.width = width; self.height = height; self.pixels = pixels }
    public var valid: Bool { width > 0 && height > 0 && width <= 8192 && height <= 8192 && pixels.count == width * height * 4 }
    public func opaque(_ x: Int, _ y: Int) -> Bool { pixels[(y * width + x) * 4 + 3] >= 128 }
    func eachOpaque(_ layer: RigLayerBounds, _ visit: (Double, Double) -> Void) {
        guard valid, layer.valid else { return }
        let sx = layer.w / Double(width), sy = layer.h / Double(height)
        for y in 0..<height { for x in 0..<width where opaque(x, y) { visit(layer.x + (Double(x) + 0.5) * sx, layer.y + (Double(y) + 0.5) * sy) } }
    }
    public func color(_ layer: RigLayerBounds, x: Double, y: Double) -> [Int]? {
        guard let ix = Int(exactly: floor((x - layer.x) / layer.w * Double(width))), let iy = Int(exactly: floor((y - layer.y) / layer.h * Double(height))), ix >= 0, iy >= 0, ix < width, iy < height else { return nil }
        let i = (iy * width + ix) * 4
        return pixels[i + 3] >= 220 ? [Int(pixels[i]), Int(pixels[i + 1]), Int(pixels[i + 2])] : nil
    }
}
