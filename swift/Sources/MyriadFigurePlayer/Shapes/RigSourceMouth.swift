import Foundation

/// The seven source mouth silhouettes, cel painter and maniac shadows from mouthExpression.ts.
public enum RigSourceMouth {
    public enum Kind: String, Codable, CaseIterable, Sendable { case open, wide, round, narrow, cry, maniac, silly }
    public typealias Size = RigSourceEyeBitmap.Size
    public typealias Color = RigSourceEyeBitmap.Color
    public typealias Palette = RigSourceMouthPalette.Palette
    public typealias Point = SIMD2<Double>
    public struct Face: Codable { public var width, height: Double; public var mouthToChin: Double?
        public init(width: Double, height: Double, mouthToChin: Double? = nil) { self.width = width; self.height = height; self.mouthToChin = mouthToChin }
    }
    public static func clamp(_ v: Double, _ lo: Double = 0, _ hi: Double = 1) -> Double { RigSourceEyeBitmap.clamp(v,lo,hi) }
    public static func round(_ v: Double, _ lo: Int, _ hi: Int) -> Int { RigSourceEyeBitmap.round(v,lo,hi) }
    public static func smooth(_ v: Double) -> Double { let t = clamp(v); return pow(t,3) * (t * (t * 6 - 15) + 10) }
    public static func shade(_ c: Color, _ amount: Double) -> Color {
        let kept = 1 - clamp(amount)
        return .init(red: floor(c.red * kept + 0.5),green: floor(c.green * kept + 0.5),blue: floor(c.blue * kept + 0.5))
    }
    public static func sizes(width: Double, height: Double, face: Face?) -> [String: Size] {
        let w = max(1,width - 4), h = max(1,height - 4), fw = max(1,face?.width ?? 1)
        let speaking = face == nil ? w : max(w,fw * 0.12)
        let open = round(speaking * 0.96,24,128), wide = round(speaking * 1.24,28,152), circular = round(speaking * 0.76,20,112)
        let narrow = round(speaking * 1.08,24,136), cry = round(speaking * 1.3,30,160), silly = round(max(w * 1.1,fw * 0.115),26,128)
        let preferred = max(w * 1.62,fw * 0.29), maniac = round(face == nil ? preferred : min(preferred,fw * 0.33),64,280)
        let unbounded = max(h * 2.7,Double(maniac) * 0.64,max(1,face?.height ?? 1) * 0.162)
        let limit: Double
        if let chin = face?.mouthToChin, chin > 0 { limit = max(42,(chin - max(2,(face?.height ?? 1) * 0.01)) / 0.44) } else { limit = 220 }
        return [
            "open": .init(width: open,height: round(max(h * 1.5,Double(open) * 0.62),16,96)),
            "wide": .init(width: wide,height: round(max(h * 1.08,Double(wide) * 0.4),14,72)),
            "round": .init(width: circular,height: round(max(h * 1.62,Double(circular) * 0.94),18,104)),
            "narrow": .init(width: narrow,height: round(max(h * 0.88,Double(narrow) * 0.27),12,52)),
            "cry": .init(width: cry,height: round(max(h * 2,Double(cry) * 0.64),22,120)),
            "maniac": .init(width: maniac,height: round(min(unbounded,limit),42,220)),
            "silly": .init(width: silly,height: round(max(h * 1.6,Double(silly) * 0.72),20,96))
        ]
    }
    public static func bitmap(_ kind: Kind, size: Size, palette: Palette, check: () throws -> Void = { try Task.checkCancellation() }) throws -> RigBitmap {
        let w = round(Double(size.width),16,kind == .maniac ? 360 : 160), h = round(Double(size.height),12,kind == .maniac ? 300 : 120)
        let outer = path(kind), inner = inset(outer,x: kind == .maniac ? 0.985 : kind == .cry ? 0.83 : 0.78,y: kind == .maniac ? 0.975 : kind == .cry ? 0.76 : 0.75,down: kind == .maniac ? 0.006 : kind == .cry ? 0.035 : kind == .wide ? 0.045 : 0.025)
        let tongueShade = RigSourceMouthPalette.mix(palette.cavity,palette.fill,0.48)
        var data = [UInt8](repeating: 0,count: w * h * 4)
        for y in 0..<h {
            try check()
            for x in 0..<w {
                var outerCoverage = 0.0, innerCoverage = 0.0, shadeCoverage = 0.0, tongueCoverage = 0.0
                for (ox,oy) in [(0.25,0.25),(0.75,0.25),(0.25,0.75),(0.75,0.75)] {
                    let px = ((Double(x) + ox) / Double(w) - 0.5) * 2.2, py = ((Double(y) + oy) / Double(h) - 0.5) * 2.2
                    if inside(px,py,outer) { outerCoverage += 0.25 }
                    if inside(px,py,inner) {
                        innerCoverage += 0.25
                        if kind != .cry && py > tongueBoundary(kind,px) {
                            let normalized = clamp(abs(px) / 0.9), depth = 0.17 - normalized * normalized * 0.07
                            if kind == .maniac && py <= tongueBoundary(kind,px) + depth { shadeCoverage += 0.25 } else { tongueCoverage += 0.25 }
                        }
                    }
                }
                if outerCoverage <= 0 { continue }
                let i = (y * w + x) * 4, px = ((Double(x) + 0.5) / Double(w) - 0.5) * 2.2, py = ((Double(y) + 0.5) / Double(h) - 0.5) * 2.2
                RigSourceEyeBitmap.blend(&data,offset: i,color: kind == .maniac ? outlineTone(px,py,palette) : palette.line,alpha: outerCoverage)
                if innerCoverage > 0 { RigSourceEyeBitmap.blend(&data,offset: i,color: kind == .cry ? palette.fill : kind == .maniac ? cavityTone(px,py,palette) : palette.cavity,alpha: innerCoverage) }
                if shadeCoverage > 0 { RigSourceEyeBitmap.blend(&data,offset: i,color: tongueShade,alpha: shadeCoverage) }
                if tongueCoverage > 0 { RigSourceEyeBitmap.blend(&data,offset: i,color: kind == .maniac ? tongueTone(px,py,palette) : palette.fill,alpha: tongueCoverage) }
            }
        }
        return .init(width: w,height: h,data: Data(data))
    }
    public static func shadow(_ size: Size, palette: Palette, check: () throws -> Void = { try Task.checkCancellation() }) throws -> RigBitmap {
        let w = round(Double(size.width),16,360), h = round(Double(size.height),12,300)
        let right: [Point] = [.init(0.728,-0.832),.init(0.976,-0.816),.init(1.078,-0.657),.init(0.976,-0.508),.init(0.874,-0.6),.init(0.965,-0.669),.init(0.758,-0.713)]
        let shadows = [right.map { Point(-$0.x,$0.y) },right]
        let color = RigSourceMouthPalette.mix(palette.cavity,palette.fill,0.2), lip = RigSourceMouthPalette.mix(palette.line,palette.fill,0.38)
        var data = [UInt8](repeating: 0,count: w * h * 4)
        for y in 0..<h {
            try check()
            for x in 0..<w {
                var coverage = 0.0
                for (ox,oy) in [(0.2,0.2),(0.8,0.2),(0.2,0.8),(0.8,0.8)] {
                    let px = ((Double(x) + ox) / Double(w) - 0.5) * 2.2, py = ((Double(y) + oy) / Double(h) - 0.5) * 2.2
                    if shadows.contains(where: { inside(px,py,$0) }) { coverage += 0.25 }
                }
                let px = ((Double(x) + 0.5) / Double(w) - 0.5) * 2.2, py = ((Double(y) + 0.5) / Double(h) - 0.5) * 2.2
                let radius = hypot((px + 0.025) / 0.53,(py - 0.94) / 0.14), lower = radius >= 1 ? 0 : (1 - smooth((radius - 0.45) / 0.55)) * 0.14
                if coverage <= 0 && lower <= 0 { continue }; let i = (y * w + x) * 4
                if lower > 0 { RigSourceEyeBitmap.blend(&data,offset: i,color: lip,alpha: lower) }
                if coverage > 0 { RigSourceEyeBitmap.blend(&data,offset: i,color: color,alpha: coverage * 0.18) }
            }
        }
        return .init(width: w,height: h,data: Data(data))
    }
    private static func tongueBoundary(_ kind: Kind, _ x: Double) -> Double {
        switch kind {
        case .round: return 0.3 - 0.12 * (1 - x * x)
        case .wide: return 0.2 - 0.12 * (1 - x * x)
        case .maniac: let n = clamp(abs(x) / 0.9); return -0.08 - 0.18 * (1 - n * n)
        case .silly: return 0.16 - 0.14 * (1 - x * x)
        default: return 0.24 - 0.16 * (1 - x * x)
        }
    }
    private static let highlightRail: [Point] = [.init(-0.49,0.68),.init(-0.43,0.79),.init(-0.32,0.87),.init(-0.18,0.91)]
    private static func highlightDistance(_ x: Double, _ y: Double) -> Double {
        var d = Double.infinity
        for i in 1..<highlightRail.count { d = min(d,RigSourceLovestruck.segment(x,y,highlightRail[i - 1],highlightRail[i])) }
        return d
    }
    private static func outlineTone(_ x: Double, _ y: Double, _ p: Palette) -> Color {
        let lower = smooth((y - 0.18) / 0.72) * 0.13, rim = (1 - smooth((highlightDistance(x,y) - 0.015) / 0.07)) * 0.075
        return RigSourceMouthPalette.mix(p.line,p.fill,clamp(lower + rim,0,0.19))
    }
    private static func cavityTone(_ x: Double, _ y: Double, _ p: Palette) -> Color {
        let warmth = smooth((y + 0.63) / 0.52) * 0.075, depth = (1 - smooth(abs(x) / 0.82)) * (1 - smooth((y + 0.7) / 0.62)) * 0.055
        return shade(RigSourceMouthPalette.mix(p.cavity,p.fill,warmth),depth)
    }
    private static func tongueTone(_ x: Double, _ y: Double, _ p: Palette) -> Color {
        let depth = smooth((y + 0.1) / 0.95), center = (1 - smooth(abs(x) / 0.74)) * (0.035 + depth * 0.055), edge = smooth((abs(x) - 0.46) / 0.3) * 0.09
        let rim = (1 - smooth((highlightDistance(x,y) - 0.012) / 0.065)) * smooth((y - 0.55) / 0.16) * 0.17
        let lit = RigSourceMouthPalette.mix(p.fill,.init(red: 255,green: 236,blue: 241),clamp(center + rim,0,0.24))
        return RigSourceMouthPalette.mix(lit,p.cavity,edge)
    }
    public static func inset(_ path: [Point], x: Double, y: Double, down: Double) -> [Point] { path.map { Point($0.x * x,$0.y * y + down) } }
    public static func inside(_ x: Double, _ y: Double, _ points: [Point]) -> Bool {
        var inside = false, previous = points.count - 1
        for i in points.indices {
            let p = points[i], q = points[previous]
            if (p.y > y) != (q.y > y) && x < ((q.x - p.x) * (y - p.y)) / (q.y - p.y) + p.x { inside.toggle() }
            previous = i
        }
        return inside
    }
}
