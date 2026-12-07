import Foundation

/// continuousMouth.ts: Float32 radial outlines, upright placement and the original cel/lip painters.
enum RigContinuousMouthBitmap {
    public struct Shape: Codable, Sendable { public var wide, round, narrow: Double }
    private struct Profile: Sendable {
        public var radius: [Float]
        var innerY, tongueBase, tongueCurve: Double
    }
    private static let angles = 128
    private static let cosine = (0..<angles).map { Float(cos(-Double.pi + 2 * .pi * (Double($0) + 0.5) / Double(angles))) }
    private static let sine = (0..<angles).map { Float(sin(-Double.pi + 2 * .pi * (Double($0) + 0.5) / Double(angles))) }
    private static let profiles: [Profile] = [profile(.open,0.025,0.24,-0.16),profile(.wide,0.045,0.2,-0.12),profile(.round,0.025,0.3,-0.12)]
    private static func profile(_ kind: RigSourceMouth.Kind, _ offset: Double, _ base: Double, _ curve: Double) -> Profile {
        let path = RigSourceMouth.path(kind)
        let radii = (0..<angles).map { index -> Float in
            let angle = -Double.pi + 2 * .pi * (Double(index) + 0.5) / Double(angles), dx = cos(angle), dy = sin(angle)
            var nearest = Double.infinity
            for i in path.indices {
                let a = path[i], b = path[(i + 1) % path.count], ex = b.x - a.x, ey = b.y - a.y, denominator = dx * ey - dy * ex
                if abs(denominator) < 1e-12 { continue }
                let t = (a.x * ey - a.y * ex) / denominator, u = (a.x * dy - a.y * dx) / denominator
                if t > 0 && u >= 0 && u <= 1 { nearest = min(nearest,t) }
            }
            return Float(nearest.isFinite ? nearest : 0)
        }
        return .init(radius: radii,innerY: offset,tongueBase: base,tongueCurve: curve)
    }
    private struct Outline {
        public var radius = [Float](repeating: 0,count: angles)
        var minRadius = Double.infinity, maxRadius = 0.0, innerX = 0.0, innerY = 0.0, innerOffset = 0.0, tongueBase = 0.0, tongueCurve = 0.0
        init(_ shape: Shape) {
            let w = unit(shape.wide), r = unit(shape.round), scale = w + r > 1 ? 1 / (w + r) : 1, weights = [1 - (w + r) * scale,w * scale,r * scale]
            for (p,weight) in zip(profiles,weights) where weight > 0 {
                for i in radius.indices { radius[i] = Float(Double(radius[i]) + Double(p.radius[i]) * weight) }
                innerX += 0.78 * weight; innerY += 0.75 * weight; innerOffset += p.innerY * weight
                tongueBase += p.tongueBase * weight; tongueCurve += p.tongueCurve * weight
            }
            for r in radius { minRadius = min(minRadius,Double(r)); maxRadius = max(maxRadius,Double(r)) }
        }
        public func inside(_ x: Double, _ y: Double) -> Bool {
            let squared = x * x + y * y
            if squared <= minRadius * minRadius { return true }
            if squared > maxRadius * maxRadius { return false }
            let position = ((atan2(y,x) + .pi) / (2 * .pi)) * Double(angles) - 0.5, index = Int(floor(position)), t = position - floor(position)
            let first = Double(radius[(index % angles + angles) % angles]), second = Double(radius[((index + 1) % angles + angles) % angles])
            return sqrt(squared) <= first + (second - first) * t
        }
    }
    private struct Placement {
        public let c, s, centerX, centerY, unitX, unitY, pixelX, pixelY: Double
        init(_ outline: Outline, width: Int, height: Int, roll: Double, margin: Double) {
            var left = Double.infinity, right = -Double.infinity, top = Double.infinity, bottom = -Double.infinity
            for i in 0..<angles {
                let x = Double(outline.radius[i]) * Double(cosine[i]), y = Double(outline.radius[i]) * Double(sine[i])
                left = min(left,x); right = max(right,x); top = min(top,y); bottom = max(bottom,y)
            }
            c = cos(roll); s = sin(roll); centerX = (left + right) / 2; centerY = (top + bottom) / 2
            let targetW = max(1,Double(width) - 2 * margin), targetH = max(1,Double(height) - 2 * margin)
            var uprightW = targetW, uprightH = targetH, offsetX = 0.0, offsetY = 0.0
            for _ in 0..<6 {
                let ux = (right - left) / uprightW, uy = (bottom - top) / uprightH
                var minX = Double.infinity, maxX = -Double.infinity, minY = Double.infinity, maxY = -Double.infinity
                for i in 0..<angles {
                    let x = (Double(outline.radius[i]) * Double(cosine[i]) - centerX) / ux, y = (Double(outline.radius[i]) * Double(sine[i]) - centerY) / uy
                    let vx = x * c - y * s, vy = x * s + y * c
                    minX = min(minX,vx); maxX = max(maxX,vx); minY = min(minY,vy); maxY = max(maxY,vy)
                }
                offsetX = (minX + maxX) / 2; offsetY = (minY + maxY) / 2
                uprightW *= targetW / max(1e-6,maxX - minX); uprightH *= targetH / max(1e-6,maxY - minY)
            }
            unitX = (right - left) / uprightW; unitY = (bottom - top) / uprightH
            pixelX = Double(width) / 2 - offsetX; pixelY = Double(height) / 2 - offsetY
        }
        public func point(_ x: Double, _ y: Double) -> SIMD2<Double> {
            let vx = x - pixelX, vy = y - pixelY
            return .init(centerX + (vx * c + vy * s) * unitX,centerY + (-vx * s + vy * c) * unitY)
        }
    }
    public static func paint(_ shape: Shape, width: Int, height: Int, roll: Double, palette: RigSourceMouthPalette.Palette,
                      lips: RigSourceLipMouth.Painted? = nil, check: () throws -> Void = { try Task.checkCancellation() }) throws -> Data {
        guard width > 0, height > 0, width <= 8192, height <= 8192, width * height <= 32 * 1024 * 1024, roll.isFinite else { throw FigureError.invalid(String(localized: "rigAsset.error.continuousMouthSize", defaultValue: "连续嘴形尺寸或角度无效")) }
        let outline = Outline(shape), place = Placement(outline,width: width,height: height,roll: roll,margin: lips == nil ? 0 : 1)
        if let lips { return try paintLips(shape,outline: outline,place: place,width: width,height: height,lips: lips,check: check) }
        var data = [UInt8](repeating: 0,count: width * height * 4)
        for y in 0..<height {
            try check()
            for x in 0..<width {
                var outer = 0.0, inner = 0.0, tongue = 0.0
                for offset in [SIMD2(0.25,0.25),SIMD2(0.75,0.25),SIMD2(0.25,0.75),SIMD2(0.75,0.75)] {
                    let p = place.point(Double(x) + offset.x,Double(y) + offset.y)
                    guard outline.inside(p.x,p.y) else { continue }; outer += 0.25
                    guard outline.inside(p.x / outline.innerX,(p.y - outline.innerOffset) / outline.innerY) else { continue }; inner += 0.25
                    if p.y > outline.tongueBase + outline.tongueCurve * (1 - p.x * p.x) { tongue += 0.25 }
                }
                guard outer > 0 else { continue }; let i = (y * width + x) * 4
                RigSourceEyeBitmap.blend(&data,offset: i,color: palette.line,alpha: outer)
                if inner > 0 { RigSourceEyeBitmap.blend(&data,offset: i,color: palette.cavity,alpha: inner) }
                if tongue > 0 { RigSourceEyeBitmap.blend(&data,offset: i,color: palette.fill,alpha: tongue) }
            }
        }
        return Data(data)
    }
    private static func paintLips(_ shape: Shape, outline: Outline, place: Placement, width: Int, height: Int, lips: RigSourceLipMouth.Painted, check: () throws -> Void) throws -> Data {
        let n = unit(shape.narrow), r = min(1 - n,unit(shape.round)), openingX = 0.8 + 0.04 * n, openingY = 0.62 - 0.16 * n, lineX = 0.845 + 0.035 * n, lineY = 0.7 - 0.14 * n
        let ys = (0..<angles).map { Double(outline.radius[$0]) * Double(sine[$0]) }
        let top = -0.06 + ys.min()! * openingY, bottom = -0.06 + ys.max()! * openingY
        let rows = (bottom - top) / place.unitY, teethDepth = min(0.45,max(0.24 + 0.06 * n - 0.08 * r,3.5 / max(1,rows)))
        let lipShade = RigSourceMouth.shade(lips.lips,0.14), lipLight = RigSourceLipMouth.mix(lips.lips,.init(red: 255,green: 236,blue: 236),0.3), line = RigSourceMouth.shade(lips.lips,0.55)
        let cavityTop = RigSourceMouth.shade(RigSourceLipMouth.mix(lips.lips,.init(red: 70,green: 18,blue: 30),0.55),0.35)
        let cavityBottom = RigSourceMouth.shade(RigSourceLipMouth.mix(lips.lips,.init(red: 90,green: 26,blue: 38),0.45),0.18), tongue = RigSourceLipMouth.mix(lips.lips,.init(red: 245,green: 150,blue: 160),0.45)
        var data = [UInt8](repeating: 0,count: width * height * 4)
        for y in 0..<height {
            try check()
            for x in 0..<width {
                var outer = 0.0, lineCoverage = 0.0, opening = 0.0
                for sy in 0..<4 { for sx in 0..<4 {
                    let p = place.point(Double(x) + (Double(sx) + 0.5) / 4,Double(y) + (Double(sy) + 0.5) / 4)
                    guard outline.inside(p.x,p.y) else { continue }; outer += 1
                    guard outline.inside(p.x / lineX,(p.y + 0.06) / lineY) else { continue }; lineCoverage += 1
                    if outline.inside(p.x / openingX,(p.y + 0.06) / openingY) { opening += 1 }
                } }
                guard outer > 0 else { continue }
                let p = place.point(Double(x) + 0.5,Double(y) + 0.5), i = (y * width + x) * 4
                let lower = RigSourceSillyEye.smooth((p.y - top) / max(0.01,bottom - top)), highlight = lower * (1 - RigSourceSillyEye.smooth(abs(p.x) / 0.55)) * RigSourceSillyEye.smooth((p.y - bottom) / 0.2)
                RigSourceEyeBitmap.blend(&data,offset: i,color: RigSourceLipMouth.mix(RigSourceLipMouth.mix(lipShade,lips.lips,lower),lipLight,highlight * 0.7),alpha: outer / 16)
                if lineCoverage > 0 { RigSourceEyeBitmap.blend(&data,offset: i,color: line,alpha: lineCoverage / 16) }
                if opening > 0 {
                    let depth = (p.y - top) / max(0.01,bottom - top), tongueTop = 0.62 + 0.12 * p.x * p.x
                    var color = RigSourceLipMouth.mix(cavityTop,cavityBottom,RigSourceSillyEye.smooth(depth / 0.8))
                    if depth > tongueTop { color = RigSourceLipMouth.mix(color,tongue,RigSourceSillyEye.smooth((depth - tongueTop) / 0.18)) }
                    let teeth = depth < teethDepth && abs(p.x) < 0.5 ? 1 - RigSourceSillyEye.smooth((depth - teethDepth * 0.7) / (teethDepth * 0.3)) : 0
                    if teeth > 0 { color = RigSourceLipMouth.mix(color,RigSourceLipMouth.mix(RigSourceMouth.shade(lips.teeth,0.12),lips.teeth,RigSourceSillyEye.smooth(depth / teethDepth)),teeth) }
                    RigSourceEyeBitmap.blend(&data,offset: i,color: color,alpha: opening / 16)
                }
            }
        }
        return try RigSourceLipMouth.soften(data,width: width,height: height,check: check)
    }
    private static func unit(_ v: Double) -> Double { v.isFinite ? max(0,min(1,v)) : 0 }
}
