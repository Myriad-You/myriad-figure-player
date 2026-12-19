import Foundation

/// Color-only sampling from mouthExpression.ts. Mouth shape generation is a separate stage.
public enum RigSourceMouthPalette {
    public typealias Color = RigSourceEyeBitmap.Color
    public struct Palette: Codable, Sendable { public var line, cavity, fill: Color }
    public static let fallback = Palette(line: .init(red: 104,green: 57,blue: 75),cavity: .init(red: 91,green: 45,blue: 65),fill: .init(red: 232,green: 139,blue: 151))
    public static func sample(_ source: Data?) -> Palette {
        guard let source, source.count >= 4 else { return fallback }; let bytes = [UInt8](source)
        var visible: [(color: Color, luminance: Double, index: Int)] = []
        for i in stride(from: 0,to: bytes.count - 3,by: 4) where bytes[i + 3] >= 40 {
            let c = Color(red: Double(bytes[i]),green: Double(bytes[i + 1]),blue: Double(bytes[i + 2]))
            visible.append((c,luminance(c),i))
        }
        if visible.isEmpty { return fallback }
        visible.sort { $0.luminance == $1.luminance ? $0.index < $1.index : $0.luminance < $1.luminance }
        let dark = max(1,Int(ceil(Double(visible.count) * 0.08))), sampledLine = average(visible.prefix(dark).map(\.color))
        let line = luminance(sampledLine) <= 145 ? mix(sampledLine,fallback.line,0.18) : fallback.line
        let warm = visible.filter { $0.color.red > $0.color.green * 1.04 && $0.color.red > $0.color.blue * 0.96 }
        return .init(line: line,cavity: mix(line,fallback.cavity,0.58),fill: mix(average((warm.isEmpty ? visible : warm).map(\.color)),fallback.fill,0.72))
    }
    private static func luminance(_ c: Color) -> Double { c.red * 0.299 + c.green * 0.587 + c.blue * 0.114 }
    private static func average(_ colors: [Color]) -> Color {
        if colors.isEmpty { return fallback.fill }
        var r = 0.0, g = 0.0, b = 0.0
        for c in colors { r += c.red; g += c.green; b += c.blue }
        let n = Double(colors.count)
        return .init(red: floor(r / n + 0.5),green: floor(g / n + 0.5),blue: floor(b / n + 0.5))
    }
    public static func mix(_ a: Color, _ b: Color, _ t: Double) -> Color {
        .init(red: floor(a.red + (b.red - a.red) * t + 0.5),green: floor(a.green + (b.green - a.green) * t + 0.5),blue: floor(a.blue + (b.blue - a.blue) * t + 0.5))
    }
}
