import Foundation

/// An RGBA picture, row by row, as the package's expression drawings are made and drawn.
public struct RigBitmap: Codable, Sendable {
    public var width, height: Int, data: Data
    public init(width: Int, height: Int, data: Data) { self.width = width; self.height = height; self.data = data }
    /// Math.round: halves up.
    public static func round(_ value: Double) -> Int { Int(floor(value + 0.5)) }
}
