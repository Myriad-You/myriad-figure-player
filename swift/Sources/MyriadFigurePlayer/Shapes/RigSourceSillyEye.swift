import Foundation

/// Source sillyEye.ts: generated sclera, authored iris resampling and fallback iris artwork.
public enum RigSourceSillyEye {
    public typealias Color = RigSourceEyeBitmap.Color
    public typealias Eye = RigSourceEyeBitmap.Eye
    public typealias Side = RigSourceEyeBitmap.Side
    public struct Size: Codable, Equatable { public var width, height, iris: Int }
    public struct Palette: Codable { public var outline, sclera, scleraShade, iris, irisLight, irisDark, pupil: Color }
    static let fallbackSclera = Color(red: 250,green: 247,blue: 249)
    static let fallbackIris = Color(red: 102,green: 78,blue: 188)
    public static func clamp(_ value: Double, _ lo: Double = 0, _ hi: Double = 1) -> Double { RigSourceEyeBitmap.clamp(value,lo,hi) }
    public static func round(_ value: Double, _ lo: Int, _ hi: Int) -> Int { RigSourceEyeBitmap.round(value,lo,hi) }
    public static func smooth(_ value: Double) -> Double { let t = clamp(value); return t * t * (3 - 2 * t) }
    public static func mix(_ a: Color, _ b: Color, _ amount: Double) -> Color {
        let t = clamp(amount)
        return .init(red: a.red + (b.red - a.red) * t,green: a.green + (b.green - a.green) * t,blue: a.blue + (b.blue - a.blue) * t)
    }
    public static func size(_ eye: Eye) -> Size {
        let width = round(max(1,eye.x1 - eye.x0) * 1.12,28,240)
        let preferred = max(max(1,eye.y1 - eye.y0) * 1.72,Double(width) * 0.82)
        let height = round(min(preferred,Double(width) * 1.04),28,240)
        return .init(width: width,height: height,iris: round(Double(min(width,height)) * 0.54,18,168))
    }
    public static func room(_ size: Size) -> SIMD2<Double> {
        let half = Double(size.iris) / 2
        return .init(max(0,Double(size.width) * 0.94 / 2 - 3.2 - half),max(0,Double(size.height) * 0.985 / 2 - 3.2 - half))
    }
    public static func palette(outline: Color, irisPixels: Data?, scleraPixels: Data?) -> Palette {
        let iris = mix(sample(irisPixels,neutral: false) ?? fallbackIris,fallbackIris,0.14)
        let sclera = mix(sample(scleraPixels,neutral: true) ?? fallbackSclera,fallbackSclera,0.16)
        return .init(outline: outline,sclera: sclera,scleraShade: mix(sclera,iris,0.1),iris: iris,irisLight: mix(iris,sclera,0.34),irisDark: mix(iris,outline,0.58),pupil: mix(outline,.init(red: 6,green: 5,blue: 12),0.46))
    }
    private static func sample(_ pixels: Data?, neutral: Bool) -> Color? {
        guard let pixels, pixels.count >= 4 else { return nil }; let data = [UInt8](pixels)
        var red = 0.0, green = 0.0, blue = 0.0, total = 0.0
        for i in stride(from: 0,to: data.count - 3,by: 4) {
            let a = Double(data[i + 3]) / 255; if a < 0.1 { continue }
            let r = Double(data[i]), g = Double(data[i + 1]), b = Double(data[i + 2])
            let chroma = max(r,g,b) - min(r,g,b), luminance = r * 0.299 + g * 0.587 + b * 0.114
            let weight: Double
            if neutral {
                if luminance < 150 || chroma > 72 { continue }
                weight = a * (0.3 + luminance / 255)
            } else {
                if chroma < 14 { continue }
                weight = a * pow(chroma / 255,1.35) * (0.3 + (1 - luminance / 255) * 0.7)
            }
            red += r * weight; green += g * weight; blue += b * weight; total += weight
        }
        return total > 0.001 ? .init(red: red / total,green: green / total,blue: blue / total) : nil
    }
    public static func white(_ requested: Size, palette: Palette, side: Side, check: () throws -> Void = { try Task.checkCancellation() }) throws -> RigBitmap {
        let width = round(Double(requested.width),28,240), height = round(Double(requested.height),28,240)
        let span = Double(max(1,min(width,height))), rotation = side == .left ? -0.035 : 0.028, cosine = cos(rotation), sine = sin(rotation)
        var data = [UInt8](repeating: 0,count: width * height * 4)
        for y in 0..<height {
            try check()
            for x in 0..<width {
                var outline = 0.0, fill = 0.0
                for (ox,oy) in [(0.25,0.25),(0.75,0.25),(0.25,0.75),(0.75,0.75)] {
                    let nx = ((Double(x) + ox) / Double(width) - 0.5) * 2, ny = ((Double(y) + oy) / Double(height) - 0.5) * 2
                    let rx = nx * cosine - ny * sine, ry = nx * sine + ny * cosine
                    let edge = sin(rx * 5.1 + ry * 3.3 + (side == .left ? 0.4 : 1.5)) * 0.009
                    let radius = hypot(rx / 0.94,ry / (0.985 + edge)), inside = (1 - radius) * span * 0.5
                    outline += clamp(inside + 0.65) * 0.25
                    fill += clamp(inside - (ry < -0.15 ? 3.2 : 2.35) + 0.65) * 0.25
                }
                if outline <= 0 { continue }; let offset = (y * width + x) * 4
                RigSourceEyeBitmap.blend(&data,offset: offset,color: palette.outline,alpha: outline)
                if fill > 0 {
                    let shade = smooth(((Double(y) + 0.5) / Double(height) - 0.58) / 0.34) * 0.62
                    RigSourceEyeBitmap.blend(&data,offset: offset,color: mix(palette.sclera,palette.scleraShade,shade),alpha: fill)
                }
            }
        }
        return .init(width: width,height: height,data: Data(data))
    }
    public static func artwork(_ source: RigBitmap, size requested: Double, check: () throws -> Void = { try Task.checkCancellation() }) throws -> RigBitmap? {
        try check(); let bytes = [UInt8](source.data)
        var x0 = source.width, y0 = source.height, x1 = -1, y1 = -1
        for y in 0..<source.height {
            try check()
            for x in 0..<source.width where bytes[(y * source.width + x) * 4 + 3] >= 12 {
                x0 = min(x0,x); x1 = max(x1,x); y0 = min(y0,y); y1 = max(y1,y)
            }
        }
        if x1 < x0 || y1 < y0 { return nil }
        let edge = round(requested,18,168), w = x1 - x0 + 1, h = y1 - y0 + 1, span = Double(max(w,h))
        let originX = Double(x0) + (Double(w) - span) / 2, originY = Double(y0) + (Double(h) - span) / 2
        var data = [UInt8](repeating: 0,count: edge * edge * 4)
        for y in 0..<edge {
            try check()
            for x in 0..<edge {
                let sx = originX + ((Double(x) + 0.5) / Double(edge)) * span - 0.5, sy = originY + ((Double(y) + 0.5) / Double(edge)) * span - 0.5
                let bx = Int(floor(sx)), by = Int(floor(sy)), fx = sx - Double(bx), fy = sy - Double(by)
                var red = 0.0, green = 0.0, blue = 0.0, alpha = 0.0
                for dy in 0...1 { for dx in 0...1 {
                    let weight = (dx == 1 ? fx : 1 - fx) * (dy == 1 ? fy : 1 - fy)
                    if weight <= 0 { continue }
                    let px = max(0,min(source.width - 1,bx + dx)), py = max(0,min(source.height - 1,by + dy)), i = (py * source.width + px) * 4
                    let a = (Double(bytes[i + 3]) / 255) * weight
                    red += Double(bytes[i]) * a; green += Double(bytes[i + 1]) * a; blue += Double(bytes[i + 2]) * a; alpha += a
                } }
                if alpha <= 0.0001 { continue }; let i = (y * edge + x) * 4
                data[i] = UInt8(round(red / alpha,0,255)); data[i + 1] = UInt8(round(green / alpha,0,255)); data[i + 2] = UInt8(round(blue / alpha,0,255)); data[i + 3] = UInt8(round(alpha * 255,0,255))
            }
        }
        return .init(width: edge,height: edge,data: Data(data))
    }
    public static func iris(_ requested: Double, palette: Palette, side: Side, check: () throws -> Void = { try Task.checkCancellation() }) throws -> RigBitmap {
        let edge = round(requested,18,168), center = Double(edge - 1) / 2, radius = Double(edge) * 0.48
        var data = [UInt8](repeating: 0,count: edge * edge * 4)
        func ellipse(_ x: Double, _ y: Double, _ cx: Double, _ cy: Double, _ rx: Double, _ ry: Double) -> Double {
            clamp((1 - hypot((x - cx) / rx,(y - cy) / ry)) * radius * min(rx,ry) + 0.7)
        }
        for y in 0..<edge {
            try check()
            for x in 0..<edge {
                let nx = (Double(x) + 0.5 - center) / radius, ny = (Double(y) + 0.5 - center) / radius, distance = hypot(nx,ny)
                let coverage = clamp((1 - distance) * radius + 0.7); if coverage <= 0 { continue }
                let offset = (y * edge + x) * 4, edgeMix = smooth((distance - 0.75) / 0.22), light = 1 - smooth((ny + 0.45) / 1.18)
                let tone = mix(mix(palette.irisDark,palette.irisLight,light * 0.82),palette.outline,edgeMix * 0.76)
                RigSourceEyeBitmap.blend(&data,offset: offset,color: tone,alpha: coverage)
                let px = nx + (side == .left ? 0.025 : -0.02), py = ny - 0.06
                let pupil = clamp((1 - hypot(px / 0.52,py / 0.58)) * radius + 0.7)
                if pupil > 0 { RigSourceEyeBitmap.blend(&data,offset: offset,color: palette.pupil,alpha: pupil * coverage) }
                let rim = smooth((distance - 0.66) / 0.18) * (1 - smooth((distance - 0.92) / 0.08)) * smooth((ny - 0.12) / 0.48)
                if rim > 0 { RigSourceEyeBitmap.blend(&data,offset: offset,color: palette.irisLight,alpha: rim * coverage * 0.74) }
                let highlight = max(ellipse(nx,ny,side == .left ? -0.27 : -0.22,-0.34,0.16,0.2),ellipse(nx,ny,0.11,-0.48,0.075,0.095))
                if highlight > 0 { RigSourceEyeBitmap.blend(&data,offset: offset,color: palette.sclera,alpha: highlight * coverage * 0.9) }
            }
        }
        return .init(width: edge,height: edge,data: Data(data))
    }
}
