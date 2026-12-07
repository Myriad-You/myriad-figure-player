import Foundation

public enum RigMouthMaterial: String, Codable, CaseIterable, Sendable {
    case mouthClose, mouthOpen, mouthWide, mouthRound, mouthNarrow, mouthManiac
    public var index: Int { Self.allCases.firstIndex(of: self)! }
    public var role: String { "mouth-" + rawValue.dropFirst(5).lowercased() }
}
public struct RigMouthProfile: Codable, Sendable {
    public enum Source: String, Codable, Sendable { case alphaContour = "alpha-contour", boundsFallback = "bounds-fallback" }
    public struct Silhouette: Codable, Sendable {
        public let material: RigMouthMaterial
        public let centerX, centerY, width, height, leftCornerY, rightCornerY, fillRatio, aperture: Double
    }
    public struct Bridge: Codable, Sendable {
        public let first, second: RigMouthMaterial
        public let widthScale, heightScale, neutralization, centerOffsetX, centerOffsetY: Double
    }
    public let version: Int
    public let source: Source
    public let silhouettes: [Silhouette]
    public let bridges: [Bridge]
    public func validate(canvasWidth w: Double, canvasHeight h: Double) throws {
        func range(_ x: Double, _ lo: Double, _ hi: Double) -> Bool { x.isFinite && x >= lo && x <= hi }
        guard version == 1, silhouettes.count == 6, bridges.count == 15 else { throw FigureError.invalid(String(localized: "rigAsset.error.mouthProfileVersion", defaultValue: "嘴形配置版本或数量无效")) }
        var materials = Set<RigMouthMaterial>(), pairs = Set<String>()
        for s in silhouettes {
            guard materials.insert(s.material).inserted, range(s.centerX,-w,w * 2), range(s.centerY,-h,h * 2), range(s.width,0.25,w), range(s.height,0.25,h), range(s.leftCornerY,-h,h * 2), range(s.rightCornerY,-h,h * 2), range(s.fillRatio,0,1), range(s.aperture,0,4) else { throw FigureError.invalid(String(localized: "rigAsset.error.mouthSilhouette", defaultValue: "嘴形轮廓参数无效")) }
        }
        for b in bridges {
            let key = [b.first.rawValue,b.second.rawValue].sorted().joined(separator: ":")
            guard b.first != b.second, pairs.insert(key).inserted, range(b.widthScale,0.75,1), range(b.heightScale,0.65,1), range(b.neutralization,0,1), range(b.centerOffsetX,-w / 4,w / 4), range(b.centerOffsetY,-h / 4,h / 4) else { throw FigureError.invalid(String(localized: "rigAsset.error.mouthBridge", defaultValue: "嘴形过渡参数无效")) }
        }
    }
    public struct RasterLayer: Codable, Sendable {
        public init(role: String, left: Double, top: Double, width: Int, height: Int, data: [UInt8]) { self.role = role; self.left = left; self.top = top; self.width = width; self.height = height; self.data = data }
        public let role: String
        public let left, top: Double
        public let width, height: Int
        public let data: [UInt8]
    }
    public struct AnalysisFrame: Codable, Sendable { public let x, y, width, height: Double
        public init(x: Double, y: Double, width: Double, height: Double) { self.x = x; self.y = y; self.width = width; self.height = height }
    }
    private struct Analyzed { let silhouette: Silhouette; let boxX, boxY: Double }
    /// Alpha quantiles, corner slopes and pair tuning from mouthProfile.ts.
    public static func analyze(layers: [RasterLayer], frame: AnalysisFrame, fallback: RigFacialAnchor) -> Self {
        analyze(layers: layers,frame: frame,fallback: fallback,checkCancellation: {})
    }
    public static func analyze(layers: [RasterLayer], frame: AnalysisFrame, fallback: RigFacialAnchor, checkCancellation check: () throws -> Void) rethrows -> Self {
        var analyzed: [Analyzed] = [], usedFallback = false
        for material in RigMouthMaterial.allCases {
            try check()
            if let layer = layers.first(where: { $0.role == material.role }), let result = try silhouette(layer, material: material, frame: frame,check: check) { analyzed.append(result) }
            else { usedFallback = true; analyzed.append(fallbackSilhouette(material, fallback)) }
        }
        var bridges: [Bridge] = []
        for a in 0..<analyzed.count { for b in (a + 1)..<analyzed.count { bridges.append(bridge(analyzed[a],analyzed[b])) } }
        return Self(version: 1, source: usedFallback ? .boundsFallback : .alphaContour, silhouettes: analyzed.map(\.silhouette), bridges: bridges)
    }
    private static func silhouette(_ layer: RasterLayer, material: RigMouthMaterial, frame: AnalysisFrame, check: () throws -> Void) rethrows -> Analyzed? {
        let w = layer.width, h = layer.height
        guard w > 0, h > 0, w <= 8192, h <= 8192, layer.data.count == w * h * 4 else { return nil }
        var columns = Array(repeating: 0.0, count: w), rows = Array(repeating: 0.0, count: h), total = 0.0
        for y in 0..<h { try check(); for x in 0..<w {
            let alpha = layer.data[(y * w + x) * 4 + 3]
            if alpha <= 8 { continue }
            let weight = Double(alpha) / 255
            columns[x] += weight; rows[y] += weight; total += weight
        } }
        guard total > 0 else { return nil }
        func quantile(_ values: [Double], _ fraction: Double) -> Int {
            var sum = 0.0
            for (i,v) in values.enumerated() { sum += v; if sum >= total * fraction { return i } }
            return max(0,values.count - 1)
        }
        let minX = quantile(columns,0.015), maxX = quantile(columns,0.985), minY = quantile(rows,0.015), maxY = quantile(rows,0.985)
        let width = max(1,maxX - minX + 1), height = max(1,maxY - minY + 1), edge = max(1,Int((Double(width) * 0.22).rounded()))
        var visible = 0.0, sumX = 0.0, sumY = 0.0, leftWeight = 0.0, leftY = 0.0, rightWeight = 0.0, rightY = 0.0
        for y in minY...maxY { try check(); for x in minX...maxX {
            let alpha = layer.data[(y * w + x) * 4 + 3]
            if alpha <= 8 { continue }
            let weight = Double(alpha) / 255
            visible += weight; sumX += Double(x) * weight; sumY += Double(y) * weight
            if x < minX + edge { leftWeight += weight; leftY += Double(y) * weight }
            if x > maxX - edge { rightWeight += weight; rightY += Double(y) * weight }
        } }
        guard visible > 0 else { return nil }
        let cx = sumX / visible, cy = sumY / visible
        let s = Silhouette(material: material, centerX: layer.left - frame.x + cx, centerY: layer.top - frame.y + cy, width: Double(width), height: Double(height), leftCornerY: layer.top - frame.y + (leftWeight > 0 ? leftY / leftWeight : cy), rightCornerY: layer.top - frame.y + (rightWeight > 0 ? rightY / rightWeight : cy), fillRatio: RigShell.clamp(visible / Double(width * height)), aperture: RigShell.clamp(Double(height) / Double(width),0,4))
        return Analyzed(silhouette: s, boxX: layer.left - frame.x + Double(w) / 2, boxY: layer.top - frame.y + Double(h) / 2)
    }
    private static func fallbackSilhouette(_ material: RigMouthMaterial, _ mouth: RigFacialAnchor) -> Analyzed {
        let scale: SIMD2<Double>
        switch material {
        case .mouthOpen: scale = SIMD2(0.96,2)
        case .mouthWide: scale = SIMD2(1.24,1.35)
        case .mouthRound: scale = SIMD2(0.76,2.2)
        case .mouthNarrow: scale = SIMD2(1.08,0.9)
        case .mouthManiac: scale = SIMD2(3.2,4.2)
        case .mouthClose: scale = SIMD2(1,1)
        }
        let width = max(1,mouth.x1 - mouth.x0) * scale.x, height = max(1,mouth.y1 - mouth.y0) * scale.y
        return Analyzed(silhouette: .init(material: material, centerX: mouth.cx, centerY: mouth.cy, width: width, height: height, leftCornerY: mouth.cy, rightCornerY: mouth.cy, fillRatio: material == .mouthClose ? 0.35 : 0.72, aperture: RigShell.clamp(height / width,0,4)), boxX: mouth.cx, boxY: mouth.cy)
    }
    private static func bridge(_ first: Analyzed, _ second: Analyzed) -> Bridge {
        let a = first.silhouette, b = second.silhouette
        let base: [Double] // width, height, neutralization, expected width/height similarity, expected difference
        if a.material == .mouthManiac || b.material == .mouthManiac { base = [0.9,0.76,0.66,0.4,0.32,0.5] }
        else if a.material == .mouthClose || b.material == .mouthClose { base = [0.97,0.82,0.5,0.9,0.22,0.42] }
        else if Set([a.material,b.material]) == Set([.mouthWide,.mouthRound]) { base = [0.9,0.88,0.72,0.62,0.72,0.34] }
        else if a.material == .mouthRound || b.material == .mouthRound { base = [0.93,0.9,0.58,0.75,0.72,0.29] }
        else if a.material == .mouthNarrow || b.material == .mouthNarrow { base = [0.95,0.9,0.44,0.82,0.58,0.29] }
        else { base = [0.98,0.94,0.3,0.85,0.78,0.19] }
        func ratio(_ x: Double, _ y: Double) -> Double { min(x,y) / max(1e-5,max(x,y)) }
        let ws = ratio(a.width,b.width), hs = ratio(a.height,b.height)
        let aperture = min(1,abs(a.aperture - b.aperture) / max(0.05,max(a.aperture,b.aperture)))
        let corner = min(1,abs((a.rightCornerY - a.leftCornerY) / a.height - (b.rightCornerY - b.leftCornerY) / b.height))
        let difference = (1 - ws) * 0.36 + (1 - hs) * 0.36 + aperture * 0.14 + abs(a.fillRatio - b.fillRatio) * 0.08 + corner * 0.06
        let ox = ((a.centerX - first.boxX + (b.centerX - second.boxX)) / 2) * 0.65, oy = ((a.centerY - first.boxY + (b.centerY - second.boxY)) / 2) * 0.65
        let mx = max(0.5,min(a.width,b.width) * 0.08), my = max(0.5,min(a.height,b.height) * 0.1)
        return Bridge(first: a.material, second: b.material, widthScale: RigShell.clamp(base[0] + (ws - base[3]) * 0.1,base[0] - 0.035,min(1,base[0] + 0.025)), heightScale: RigShell.clamp(base[1] + (hs - base[4]) * 0.1,base[1] - 0.045,min(1,base[1] + 0.03)), neutralization: RigShell.clamp(base[2] + (difference - base[5]) * 0.45,max(0,base[2] - 0.13),min(1,base[2] + 0.13)), centerOffsetX: RigShell.clamp(ox,-mx,mx), centerOffsetY: RigShell.clamp(oy,-my,my))
    }
}
