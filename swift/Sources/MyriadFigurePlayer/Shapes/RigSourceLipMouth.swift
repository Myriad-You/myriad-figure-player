import Foundation

/// lipMouth.ts: detect painted lips and preserve their color identity in speaking mouths.
public enum RigSourceLipMouth {
    public typealias Color = RigSourceEyeBitmap.Color
    public typealias Size = RigSourceEyeBitmap.Size
    public typealias Kind = RigSourceMouth.Kind
    public struct Painted: Codable, Sendable { public var lips, teeth: Color }
    public static let kinds: Set<Kind> = [.open,.wide,.round,.narrow,.cry,.maniac,.silly]
    public static func detect(_ image: RigBitmap, check: () throws -> Void = { try Task.checkCancellation() }) throws -> Painted? {
        try check()
        let width = image.width, height = image.height
        guard width >= 8, height >= 4, width <= Int.max / height / 4, image.data.count == width * height * 4 else { return nil }
        let data = [UInt8](image.data)
        var visible = 0, minX = width, maxX = -1, minY = height, maxY = -1, lips: [Color] = [], teeth: [Color] = []
        for y in 0..<height {
            try check()
            for x in 0..<width {
                let i = (y * width + x) * 4; if data[i + 3] < 128 { continue }
                visible += 1; minX = min(minX,x); maxX = max(maxX,x); minY = min(minY,y); maxY = max(maxY,y)
                let c = Color(red: Double(data[i]),green: Double(data[i + 1]),blue: Double(data[i + 2])), light = c.red * 0.299 + c.green * 0.587 + c.blue * 0.114
                let maximum = max(c.red,c.green,c.blue), minimum = min(c.red,c.green,c.blue), saturation = maximum <= 0 ? 0 : (maximum - minimum) / maximum
                if c.red > c.green * 1.3 && c.red > c.blue * 1.05 && light > 45 && light < 215 && saturation > 0.3 { lips.append(c) }
                else if light > 195 && saturation < 0.22 { teeth.append(c) }
            }
        }
        if visible < 80 || maxX < minX { return nil }
        let aspect = Double(maxY - minY + 1) / Double(maxX - minX + 1)
        if Double(lips.count) / Double(visible) < 0.25 || aspect < 0.22 { return nil }
        func average(_ colors: [Color]) -> Color {
            var r = 0.0, g = 0.0, b = 0.0
            for c in colors { r += c.red; g += c.green; b += c.blue }
            let n = Double(max(1,colors.count)); return .init(red: floor(r / n + 0.5),green: floor(g / n + 0.5),blue: floor(b / n + 0.5))
        }
        return .init(lips: average(lips),teeth: Double(teeth.count) >= Double(visible) * 0.03 ? average(teeth) : .init(red: 246,green: 240,blue: 238))
    }
    public static func size(_ kind: Kind, _ source: Size) -> Size {
        let share: Double
        switch kind { case .open: share = 0.5; case .wide: share = 0.3; case .round: share = 0.78; case .narrow: share = 0.2; default: return source }
        return .init(width: source.width,height: max(10,RigBitmap.round(Double(source.width) * share)))
    }
    public static func mix(_ a: Color, _ b: Color, _ amount: Double) -> Color { RigSourceMouthPalette.mix(a,b,RigSourceMouth.clamp(amount)) }
    public static func bitmap(_ kind: Kind, size: Size, painted: Painted, check: () throws -> Void = { try Task.checkCancellation() }) throws -> RigBitmap {
        let w = RigSourceMouth.round(Double(size.width),16,kind == .maniac ? 360 : 200), h = RigSourceMouth.round(Double(size.height),10,kind == .maniac ? 300 : 160), outer = RigSourceMouth.path(kind)
        let cut: (x: Double,y: Double,lineX: Double,lineY: Double,teeth: Double)
        switch kind {
        case .cry: cut = (0.8,0.72,0.86,0.8,0.16)
        case .maniac: cut = (0.88,0.84,0.92,0.89,0.2)
        case .silly: cut = (0.76,0.66,0.83,0.74,0)
        default:
            let n = kind == .narrow ? 1.0 : 0, r = kind == .round ? 1.0 : 0
            cut = (0.8 + 0.04 * n,0.62 - 0.16 * n,0.845 + 0.035 * n,0.7 - 0.14 * n,0.24 + 0.06 * n - 0.08 * r)
        }
        let opening = RigSourceMouth.inset(outer,x: cut.x,y: cut.y,down: -0.06)
        let line = RigSourceMouth.inset(outer,x: cut.lineX,y: cut.lineY,down: -0.06)
        let top = opening.map(\.y).min() ?? 0, bottom = opening.map(\.y).max() ?? 0, rows = ((bottom - top) / 2.2) * Double(h)
        let teethDepth = cut.teeth > 0 ? min(0.45,max(cut.teeth,3.5 / max(1,rows))) : 0
        let followsLip = kind == .cry || kind == .maniac || kind == .silly
        let lipShade = RigSourceMouth.shade(painted.lips,0.14), lipLight = mix(painted.lips,.init(red: 255,green: 236,blue: 236),0.3), lineColor = RigSourceMouth.shade(painted.lips,0.55)
        let cavityTop = RigSourceMouth.shade(mix(painted.lips,.init(red: 70,green: 18,blue: 30),0.55),0.35)
        let cavityBottom = RigSourceMouth.shade(mix(painted.lips,.init(red: 90,green: 26,blue: 38),0.45),0.18), tongue = mix(painted.lips,.init(red: 245,green: 150,blue: 160),0.45)
        var data = [UInt8](repeating: 0,count: w * h * 4)
        for y in 0..<h {
            try check()
            for x in 0..<w {
                var outerCoverage = 0.0, lineCoverage = 0.0, openCoverage = 0.0
                for sy in 0..<4 { for sx in 0..<4 {
                    let px = ((Double(x) + (Double(sx) + 0.5) / 4) / Double(w) - 0.5) * 2.2, py = ((Double(y) + (Double(sy) + 0.5) / 4) / Double(h) - 0.5) * 2.2
                    if !RigSourceMouth.inside(px,py,outer) { continue }; outerCoverage += 1
                    if !RigSourceMouth.inside(px,py,line) { continue }; lineCoverage += 1
                    if RigSourceMouth.inside(px,py,opening) { openCoverage += 1 }
                } }
                if outerCoverage == 0 { continue }
                let px = ((Double(x) + 0.5) / Double(w) - 0.5) * 2.2, py = ((Double(y) + 0.5) / Double(h) - 0.5) * 2.2, i = (y * w + x) * 4
                let lower = RigSourceSillyEye.smooth((py - top) / max(0.01,bottom - top)), highlight = lower * (1 - RigSourceSillyEye.smooth(abs(px) / 0.55)) * RigSourceSillyEye.smooth((py - bottom) / 0.2)
                RigSourceEyeBitmap.blend(&data,offset: i,color: mix(mix(lipShade,painted.lips,lower),lipLight,highlight * 0.7),alpha: outerCoverage / 16)
                if lineCoverage > 0 { RigSourceEyeBitmap.blend(&data,offset: i,color: lineColor,alpha: lineCoverage / 16) }
                if openCoverage > 0 {
                    let depth = (py - top) / max(0.01,bottom - top), tongueTop = 0.62 + 0.12 * px * px
                    var color = mix(cavityTop,cavityBottom,RigSourceSillyEye.smooth(depth / 0.8))
                    if depth > tongueTop { color = mix(color,tongue,RigSourceSillyEye.smooth((depth - tongueTop) / 0.18)) }
                    var teethFrom = top
                    if followsLip {
                        let step = (bottom - top) / 64
                        teethFrom = py
                        while teethFrom - step >= top && RigSourceMouth.inside(px,teethFrom - step,opening) { teethFrom -= step }
                    }
                    let toothDepth = (py - teethFrom) / max(0.01,bottom - top)
                    let teeth = teethDepth > 0 && toothDepth < teethDepth && abs(px) < 0.5 ? 1 - RigSourceSillyEye.smooth((toothDepth - teethDepth * 0.7) / (teethDepth * 0.3)) : 0
                    if teeth > 0 { color = mix(color,mix(RigSourceMouth.shade(painted.teeth,0.12),painted.teeth,RigSourceSillyEye.smooth(toothDepth / teethDepth)),teeth) }
                    RigSourceEyeBitmap.blend(&data,offset: i,color: color,alpha: openCoverage / 16)
                }
            }
        }
        return .init(width: w,height: h,data: try soften(data,width: w,height: h,check: check))
    }
    static func soften(_ data: [UInt8], width: Int, height: Int, check: () throws -> Void = { try Task.checkCancellation() }) throws -> Data {
        var output = [UInt8](repeating: 0,count: data.count); let kernel = [1,2,1]
        for y in 0..<height {
            try check()
            for x in 0..<width {
                var alpha = 0.0, red = 0.0, green = 0.0, blue = 0.0, total = 0.0
                for dy in -1...1 { for dx in -1...1 {
                    let nx = x + dx, ny = y + dy
                    if nx < 0 || ny < 0 || nx >= width || ny >= height { continue }
                    let weight = Double(kernel[dx + 1] * kernel[dy + 1]), i = (ny * width + nx) * 4, a = (Double(data[i + 3]) / 255) * weight
                    red += Double(data[i]) * a; green += Double(data[i + 1]) * a; blue += Double(data[i + 2]) * a; alpha += a; total += weight
                } }
                if alpha <= 0 { continue }; let i = (y * width + x) * 4
                output[i] = UInt8(RigSourceMouth.round(red / alpha,0,255)); output[i + 1] = UInt8(RigSourceMouth.round(green / alpha,0,255)); output[i + 2] = UInt8(RigSourceMouth.round(blue / alpha,0,255)); output[i + 3] = UInt8(RigSourceMouth.round((alpha / total) * 255,0,255))
            }
        }
        return Data(output)
    }
}
