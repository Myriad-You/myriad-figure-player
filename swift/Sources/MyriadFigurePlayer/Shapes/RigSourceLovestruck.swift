import Foundation

/// Pure Swift artwork from lovestruckExpression.ts. Blending preserves source operation order.
public enum RigSourceLovestruck {
    public typealias Color = RigSourceEyeBitmap.Color
    public typealias Size = RigSourceEyeBitmap.Size
    public typealias Eye = RigSourceEyeBitmap.Eye
    public typealias Point = SIMD2<Double>
    static let hotPink = Color(red: 244,green: 74,blue: 132), rose = Color(red: 148,green: 49,blue: 91), blush = Color(red: 250,green: 119,blue: 146)
    static let sweatEdge = Color(red: 95,green: 157,blue: 194), sweatFill = Color(red: 213,green: 242,blue: 250), sweatLight = Color(red: 248,green: 254,blue: 255)
    public static func heartSize(_ eye: Eye) -> Size {
        let w = RigSourceEyeBitmap.round(max(max(1,eye.x1 - eye.x0) * 0.29,max(1,eye.y1 - eye.y0) * 0.54),16,112)
        return .init(width: w,height: RigSourceEyeBitmap.round(Double(w) * 0.86,14,104))
    }
    public static func faceSize(_ face: Eye) -> Size {
        .init(width: RigSourceEyeBitmap.round(max(1,face.x1 - face.x0) * 0.94,96,768),height: RigSourceEyeBitmap.round(max(1,face.y1 - face.y0) * 0.72,96,640))
    }
    public static func droolSize(_ mouth: Eye, face: Eye) -> Size {
        let w = RigSourceEyeBitmap.round(max(max(1,mouth.x1 - mouth.x0) * 0.22,max(1,face.x1 - face.x0) * 0.018),8,42)
        return .init(width: w,height: RigSourceEyeBitmap.round(Double(w) * 1.4,12,58))
    }
    public static func heart(_ requested: Size, pink: Color, check: () throws -> Void = { try Task.checkCancellation() }) throws -> RigBitmap {
        let w = RigSourceEyeBitmap.round(Double(requested.width),16,112), h = RigSourceEyeBitmap.round(Double(requested.height),14,104)
        let core = RigSourceSillyEye.mix(pink,hotPink,0.72), edge = RigSourceSillyEye.mix(core,rose,0.38)
        var data = [UInt8](repeating: 0,count: w * h * 4)
        func inside(_ x: Double, _ imageY: Double) -> Bool {
            let y = -imageY + 0.13, sx = x * 1.03, sy = y * 1.08, base = sx * sx + sy * sy - 1
            return base * base * base - sx * sx * sy * sy * sy <= 0
        }
        for y in 0..<h {
            try check()
            for x in 0..<w {
                var outer = 0.0, inner = 0.0
                for (ox,oy) in [(0.2,0.2),(0.8,0.2),(0.2,0.8),(0.8,0.8)] {
                    let nx = ((Double(x) + ox) / Double(w) - 0.5) * 2.12, ny = ((Double(y) + oy) / Double(h) - 0.5) * 2.04
                    if inside(nx,ny) { outer += 0.25 }; if inside(nx / 0.82,(ny + 0.035) / 0.82) { inner += 0.25 }
                }
                if outer <= 0 { continue }; let i = (y * w + x) * 4
                paint(&data,i,edge,outer); if inner > 0 { paint(&data,i,core,inner) }
            }
        }
        return .init(width: w,height: h,data: Data(data))
    }
    public static func face(_ requested: Size, pink: Color, check: () throws -> Void = { try Task.checkCancellation() }) throws -> RigBitmap {
        let w = RigSourceEyeBitmap.round(Double(requested.width),96,768), h = RigSourceEyeBitmap.round(Double(requested.height),96,640)
        let blush = RigSourceSillyEye.mix(pink,blush,0.8), hatch = RigSourceSillyEye.mix(blush,rose,0.3)
        var rails: [(Point,Point)] = [], data = [UInt8](repeating: 0,count: w * h * 4)
        for side in [-1.0,1.0] { for index in 0..<6 {
            let x = side * (0.25 + Double(index) * 0.085), y = 0.46 + Double(index % 2) * 0.028
            rails.append((.init(x - 0.055,y - 0.045),.init(x + 0.035,y + 0.04)))
        } }
        func gaussian(_ x: Double, _ y: Double, _ cx: Double, _ cy: Double, _ rx: Double, _ ry: Double) -> Double {
            let dx = (x - cx) / rx, dy = (y - cy) / ry; return exp(-(dx * dx + dy * dy) * 1.8)
        }
        for y in 0..<h {
            try check()
            for x in 0..<w {
                let nx = ((Double(x) + 0.5) / Double(w) - 0.5) * 2, ny = (Double(y) + 0.5) / Double(h)
                let l = gaussian(nx,ny,-0.48,0.49,0.43,0.18), r = gaussian(nx,ny,0.48,0.49,0.43,0.18), nose = gaussian(nx,ny,0,0.47,0.5,0.15) * 0.62
                let alpha = RigSourceSillyEye.clamp(max(l,r) * 0.42 + nose * 0.24,0,0.5) * RigSourceSillyEye.smooth((ny - 0.24) / 0.11) * (1 - RigSourceSillyEye.smooth((ny - 0.72) / 0.14)), i = (y * w + x) * 4
                if alpha > 0.002 { paint(&data,i,blush,alpha) }
                var distance = Double.infinity
                for (start,end) in rails { distance = min(distance,segment(nx,ny,start,end)) }
                let coverage = RigSourceSillyEye.clamp((0.0095 - distance) * Double(w) * 0.8) * max(l,r) * 0.28
                if coverage > 0 { paint(&data,i,hatch,coverage) }
            }
        }
        for (cx,cy,rx,ry,rotation) in [(0.19,0.12,0.025,0.055,-0.08),(0.12,0.72,0.027,0.059,0.09),(0.88,0.61,0.028,0.062,-0.07)] {
            let pw = rx * Double(w) * 2.8, ph = ry * Double(h) * 2.5
            try drop(&data,canvasWidth: w,canvasHeight: h,left: RigBitmap.round(cx * Double(w) - pw / 2),top: RigBitmap.round(cy * Double(h) - ph / 2),width: max(5,RigBitmap.round(pw)),height: max(8,RigBitmap.round(ph)),rotation: rotation,check: check)
        }
        return .init(width: w,height: h,data: Data(data))
    }
    public static func drool(_ requested: Size, check: () throws -> Void = { try Task.checkCancellation() }) throws -> RigBitmap {
        let w = RigSourceEyeBitmap.round(Double(requested.width),8,42), h = RigSourceEyeBitmap.round(Double(requested.height),12,58)
        var data = [UInt8](repeating: 0,count: w * h * 4)
        try drop(&data,canvasWidth: w,canvasHeight: h,left: 0,top: 0,width: w,height: h,rotation: 0.08,check: check)
        return .init(width: w,height: h,data: Data(data))
    }
    private static func drop(_ data: inout [UInt8], canvasWidth: Int, canvasHeight: Int, left: Int, top: Int, width: Int, height: Int, rotation: Double, check: () throws -> Void) throws {
        let polygon: [Point] = [.init(0.5,0.02),.init(0.68,0.29),.init(0.8,0.55),.init(0.76,0.78),.init(0.59,0.96),.init(0.38,0.94),.init(0.21,0.75),.init(0.2,0.53),.init(0.33,0.27)]
        let cosine = cos(rotation), sine = sin(rotation)
        for ly in 0..<height {
            try check(); let y = top + ly; if y < 0 || y >= canvasHeight { continue }
            for lx in 0..<width {
                let x = left + lx; if x < 0 || x >= canvasWidth { continue }
                var drop = 0.0, fill = 0.0, light = 0.0
                for sy in 0..<4 { for sx in 0..<4 {
                    let px = (Double(lx) + (Double(sx) + 0.5) / 4) / Double(width) - 0.5, py = (Double(ly) + (Double(sy) + 0.5) / 4) / Double(height) - 0.5
                    let rx = px * cosine - py * sine + 0.5, ry = px * sine + py * cosine + 0.5
                    if !insidePolygon(rx,ry,polygon) { continue }; drop += 1
                    var distance = Double.infinity
                    for j in polygon.indices { distance = min(distance,segment(rx,ry,polygon[j],polygon[(j + 1) % polygon.count])) }
                    if distance > 0.055 { fill += 1 }
                    let highlight = hypot((rx - 0.39) / 0.13,(ry - 0.58) / 0.2)
                    if highlight < 1 { light += 1 - highlight }
                } }
                if drop == 0 { continue }
                let i = (y * canvasWidth + x) * 4
                paint(&data,i,sweatEdge,0.5 * drop / 16)
                if fill > 0 { paint(&data,i,sweatFill,0.72 * fill / 16) }
                if light > 0 { paint(&data,i,sweatLight,0.72 * light / 16) }
            }
        }
    }
    public static func insidePolygon(_ x: Double, _ y: Double, _ points: [Point]) -> Bool {
        var inside = false, previous = points.count - 1
        for i in points.indices {
            let p = points[i], q = points[previous], denominator = q.y - p.y
            if (p.y > y) != (q.y > y) && x < ((q.x - p.x) * (y - p.y)) / (abs(denominator) > 1e-8 ? denominator : 1e-8) + p.x { inside.toggle() }
            previous = i
        }
        return inside
    }
    public static func segment(_ x: Double, _ y: Double, _ start: Point, _ end: Point) -> Double {
        let dx = end.x - start.x, dy = end.y - start.y, length = dx * dx + dy * dy
        let t = length > 0 ? RigSourceSillyEye.clamp(((x - start.x) * dx + (y - start.y) * dy) / length) : 0
        return hypot(x - (start.x + dx * t),y - (start.y + dy * t))
    }
    public static func paint(_ data: inout [UInt8], _ i: Int, _ c: Color, _ alpha: Double) {
        let source = RigSourceSillyEye.clamp(alpha), destination = Double(data[i + 3]) / 255, output = source + destination * (1 - source)
        if output <= 0 { return }
        let sw = source / output, dw = (destination * (1 - source)) / output
        for (offset,value) in [c.red,c.green,c.blue].enumerated() { data[i + offset] = UInt8(RigSourceEyeBitmap.round(value * sw + Double(data[i + offset]) * dw,0,255)) }
        data[i + 3] = UInt8(RigSourceEyeBitmap.round(output * 255,0,255))
    }
}
