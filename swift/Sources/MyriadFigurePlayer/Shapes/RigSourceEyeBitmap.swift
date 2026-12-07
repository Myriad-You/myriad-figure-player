import Foundation

/// Pure pixel generators from dizzyEye.ts, squeezeEye.ts and cryEye.ts.
/// Uses the source's explicit pixel coverage and rounding instead of platform drawing primitives.
public enum RigSourceEyeBitmap {
    public struct Color: Codable, Sendable { public var red, green, blue: Double
        public init(red: Double, green: Double, blue: Double) { self.red = red; self.green = green; self.blue = blue }
    }
    public struct Size: Codable, Equatable { public var width, height: Int
        public init(width: Int, height: Int) { self.width = width; self.height = height }
    }
    public struct Eye: Codable { public var x0, x1, y0, y1: Double
        public init(x0: Double, x1: Double, y0: Double, y1: Double) { self.x0 = x0; self.x1 = x1; self.y0 = y0; self.y1 = y1 }
    }
    public enum Side: String, Codable { case left, right }
    private struct Node { var x, y, radius: Double }
    public static func clamp(_ v: Double, _ lo: Double, _ hi: Double) -> Double { max(lo,min(hi,v)) }
    public static func round(_ v: Double, _ lo: Int, _ hi: Int) -> Int { Int(floor(clamp(v,Double(lo),Double(hi)) + 0.5)) }
    public static func dizzySize(_ eye: Eye) -> Int { round(max(eye.x1 - eye.x0,eye.y1 - eye.y0) * 0.92,18,192) }
    public static func squeezeSize(_ eye: Eye) -> Size {
        let width = round(max(1,eye.x1 - eye.x0) * 1.04,18,192)
        return .init(width: width,height: round(max(max(1,eye.y1 - eye.y0) * 0.82,Double(width) * 0.5),14,128))
    }
    public static func crySize(_ eye: Eye) -> Size {
        let w = max(1,eye.x1 - eye.x0), h = max(1,eye.y1 - eye.y0)
        return .init(width: round(w * 1.1,24,224),height: round(max(w * 1.64,h * 1.55),32,288))
    }
    public static func tint(_ rgba: Data?) -> Color {
        let fallback = Color(red: 54,green: 47,blue: 72)
        guard let rgba else { return fallback }; let bytes = [UInt8](rgba)
        var red = 0.0, green = 0.0, blue = 0.0, total = 0.0
        if bytes.count < 4 { return fallback }
        for i in stride(from: 0,to: bytes.count - 3,by: 4) {
            let a = Double(bytes[i + 3]); if a < 24 { continue }
            let l = Double(Int(bytes[i]) + Int(bytes[i + 1]) + Int(bytes[i + 2])) / 3, dark = 1 - l / 255, weight = a * dark * dark
            red += Double(bytes[i]) * weight; green += Double(bytes[i + 1]) * weight; blue += Double(bytes[i + 2]) * weight; total += weight
        }
        return total <= 0.001 ? fallback : .init(red: red / total,green: green / total,blue: blue / total)
    }
    public static func dizzy(_ size: Double, tint: Color, side: Side, check: () throws -> Void = { try Task.checkCancellation() }) throws -> RigBitmap {
        let edge = round(size,18,192), center = Double(edge - 1) / 2, radius = Double(edge) * 0.46, stroke = max(1.25,Double(edge) * 0.05)
        var points: [Node] = []
        for sample in 0...128 {
            let progress = Double(sample) / 128, radians = progress * 2.35 * .pi * 2, r = radius * (0.08 + progress * 0.92)
            points.append(.init(x: center + cos(radians) * r,y: center + sin(radians) * r * (side == .left ? 1 : -1),radius: 0))
        }
        var data = [UInt8](repeating: 0,count: edge * edge * 4)
        for y in 0..<edge {
            try check()
            for x in 0..<edge {
                var distance = Double.infinity
                for p in 1..<points.count { distance = min(distance,segment(Double(x) + 0.5,Double(y) + 0.5,points[p - 1],points[p]).distance) }
                let coverage = clamp(stroke + 0.75 - distance,0,1)
                if coverage > 0 { paint(&data,offset: (y * edge + x) * 4,tint: tint,coverage: coverage) }
            }
        }
        return .init(width: edge,height: edge,data: Data(data))
    }
    public static func squeeze(_ requested: Size, tint: Color, side: Side, check: () throws -> Void = { try Task.checkCancellation() }) throws -> RigBitmap {
        let width = round(Double(requested.width),18,192), height = round(Double(requested.height),14,128), radius = max(2,Double(min(width,height)) * 0.105)
        let layout: [[[Double]]] = side == .left ? [
            [[0.08,0.17,0.9],[0.23,0.19,1.11],[0.4,0.28,0.94],[0.55,0.39,1.08],[0.69,0.43,0.96],[0.83,0.51,1.06]],
            [[0.15,0.87,1.09],[0.3,0.82,0.91],[0.47,0.73,1.13],[0.63,0.61,0.96],[0.83,0.51,1.04]]
        ] : [
            [[0.9,0.14,1.06],[0.73,0.18,0.92],[0.58,0.3,1.12],[0.39,0.37,0.94],[0.18,0.52,1.04]],
            [[0.83,0.85,0.92],[0.68,0.79,1.13],[0.54,0.7,0.95],[0.38,0.65,1.1],[0.18,0.52,1.07]]
        ]
        let strokes = layout.map { stroke in stroke.map { Node(x: $0[0] * Double(width - 1),y: $0[1] * Double(height - 1),radius: $0[2] * radius) } }
        var data = [UInt8](repeating: 0,count: width * height * 4)
        for y in 0..<height {
            try check()
            for x in 0..<width {
                var coverage = 0.0
                for (strokeIndex,stroke) in strokes.enumerated() { for i in 1..<stroke.count {
                    let s = stroke[i - 1], e = stroke[i], segment = segment(Double(x),Double(y),s,e), phase = Double(strokeIndex * 7 + i)
                    let r = s.radius + (e.radius - s.radius) * segment.progress
                    let roughness = sin(Double(x) * 0.83 + Double(y) * 0.29 + phase * 1.7) * 0.24 + sin(Double(x) * 0.21 - Double(y) * 0.67 + phase * 0.9) * 0.16
                    coverage = max(coverage,clamp(r + 0.8 + roughness - segment.distance,0,1))
                } }
                if coverage > 0 { paint(&data,offset: (y * width + x) * 4,tint: tint,coverage: coverage) }
            }
        }
        return .init(width: width,height: height,data: Data(data))
    }
    public static func cry(_ requested: Size, tint: Color, side: Side, check: () throws -> Void = { try Task.checkCancellation() }) throws -> RigBitmap {
        let w = round(Double(requested.width),24,224), h = round(Double(requested.height),32,288)
        let body: [[Double]] = side == .left ? [[0.23,0.29,0.038],[0.27,0.39,0.068],[0.24,0.52,0.061],[0.3,0.7,0.076],[0.27,0.89,0.057]] : [[0.77,0.3,0.041],[0.73,0.4,0.071],[0.76,0.53,0.061],[0.7,0.71,0.079],[0.73,0.9,0.055]]
        let highlight: [[Double]] = side == .left ? [[0.25,0.36,0.012],[0.27,0.46,0.016],[0.27,0.61,0.013]] : [[0.75,0.37,0.013],[0.73,0.47,0.016],[0.73,0.62,0.012]]
        let nodes = body.map { Node(x: $0[0],y: $0[1],radius: $0[2]) }, shineNodes = highlight.map { Node(x: $0[0],y: $0[1],radius: $0[2]) }
        var data = [UInt8](repeating: 0,count: w * h * 4)
        for y in 0..<h {
            try check()
            for x in 0..<w {
                let px = Double(x) / Double(max(1,w - 1)), py = Double(y) / Double(max(1,h - 1)), rough = sin(Double(x) * 0.37 + Double(y) * 0.19 + (side == .left ? 0.4 : 1.7)) * 0.004
                let outline = coverage(px,py,nodes,extra: rough + 0.022), fill = coverage(px,py,nodes,extra: rough), shine = coverage(px,py,shineNodes,extra: 0), offset = (y * w + x) * 4
                if outline > 0 { blend(&data,offset: offset,color: .init(red: 76,green: 161,blue: 224),alpha: outline * 0.72) }
                if fill > 0 { blend(&data,offset: offset,color: .init(red: 157,green: 220,blue: 250),alpha: fill * 0.66) }
                if shine > 0 { blend(&data,offset: offset,color: .init(red: 239,green: 251,blue: 255),alpha: shine * 0.82) }
            }
        }
        let sw = RigBitmap.round(Double(w) * 0.94), eye = try squeeze(.init(width: sw,height: RigBitmap.round(Double(sw) * 0.5)),tint: tint,side: side,check: check), eyeData = [UInt8](eye.data)
        let ox = RigBitmap.round(Double(w - eye.width) / 2), oy = RigBitmap.round(Double(h) * 0.025)
        for y in 0..<eye.height {
            try check(); let dy = y + oy; if dy < 0 || dy >= h { continue }
            for x in 0..<eye.width {
                let dx = x + ox; if dx < 0 || dx >= w { continue }; let offset = (y * eye.width + x) * 4, alpha = Double(eyeData[offset + 3]) / 255
                if alpha > 0 { blend(&data,offset: (dy * w + dx) * 4,color: .init(red: Double(eyeData[offset]),green: Double(eyeData[offset + 1]),blue: Double(eyeData[offset + 2])),alpha: alpha) }
            }
        }
        return .init(width: w,height: h,data: Data(data))
    }
    private static func segment(_ x: Double, _ y: Double, _ start: Node, _ end: Node) -> (progress: Double, distance: Double) {
        let dx = end.x - start.x, dy = end.y - start.y, length = dx * dx + dy * dy
        let progress = length > 0 ? clamp(((x - start.x) * dx + (y - start.y) * dy) / length,0,1) : 0
        return (progress,hypot(x - (start.x + dx * progress),y - (start.y + dy * progress)))
    }
    private static func coverage(_ x: Double, _ y: Double, _ nodes: [Node], extra: Double) -> Double {
        var coverage = 0.0
        for i in 1..<nodes.count {
            let start = nodes[i - 1], end = nodes[i], s = segment(x,y,start,end), radius = start.radius + (end.radius - start.radius) * s.progress + extra
            coverage = max(coverage,clamp((radius - s.distance) * 120,0,1))
        }
        return coverage
    }
    private static func paint(_ data: inout [UInt8], offset: Int, tint: Color, coverage: Double) {
        data[offset] = UInt8(round(tint.red,0,255)); data[offset + 1] = UInt8(round(tint.green,0,255)); data[offset + 2] = UInt8(round(tint.blue,0,255)); data[offset + 3] = UInt8(round(coverage * 255,0,255))
    }
    public static func blend(_ data: inout [UInt8], offset: Int, color: Color, alpha: Double) {
        let source = clamp(alpha,0,1), destination = Double(data[offset + 3]) / 255, output = source + destination * (1 - source)
        if output <= 0 { return }; let retained = destination * (1 - source)
        for (c,value) in [color.red,color.green,color.blue].enumerated() { data[offset + c] = UInt8(round((value * source + Double(data[offset + c]) * retained) / output,0,255)) }
        data[offset + 3] = UInt8(round(output * 255,0,255))
    }
}
