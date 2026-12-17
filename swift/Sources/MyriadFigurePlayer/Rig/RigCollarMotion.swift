import Foundation

/// collarRuntime.ts geometry and motion. GPU resource allocation belongs to the Metal player.
public enum RigCollarMotion {
    public static let bodyHeadFollow = 0.16, frontHeadFollow = 0.42, frontFlexRegion = 0.78, frontInnerRegion = 0.72
    /// FRONT_COLLAR_SIDE_FADE: beside the neck, a front collar's share of the neck's motion is gone this far out, as a share of the neck's width there.
    public static let frontCollarSideFade = 0.5
    /// frontCollarNeckWeights (collarRuntime.ts, 685546a77): how much of the neck's motion each vertex of a front collar
    /// takes, all of it over the neck, fading out beside it; nil without a neck image. The collar beside the neck joins
    /// the front collar so a turning neck goes behind it, but it is cloth on the shoulders and must not tear from the top.
    public static func frontCollarNeckWeights(rest: [SIMD2<Float>], neck: RigPlaybackDocument.Layer, image: RigContactRaster?) -> [Float]? {
        guard let image else { return nil }
        let width = image.width, height = image.height, pixels = image.pixels
        var weights = [Float](repeating: 1,count: rest.count)
        guard width >= 1, height >= 1, pixels.count == width * height * 4 else { return weights }
        var spans = [(Double, Double)?]()
        for row in 0..<height {
            var left = -1, right = -1
            for x in 0..<width where pixels[(row * width + x) * 4 + 3] >= 128 { if left < 0 { left = x }; right = x }
            spans.append(left < 0 ? nil : (neck.x + Double(left) / Double(width) * neck.w,neck.x + Double(right + 1) / Double(width) * neck.w))
        }
        for (vertex,r) in rest.enumerated() {
            let x = Double(r.x), row = Int(floor((Double(r.y) - neck.y) / neck.h * Double(height)))
            guard let span = spans[max(0,min(height - 1,row))] else { continue }
            let outside = max(span.0 - x,x - span.1,0), fade = max(1,(span.1 - span.0) * frontCollarSideFade)
            weights[vertex] = Float(RigShell.smooth(1 - outside / fade))
        }
        return weights
    }
    public static func neckBlend(y: Double, top: Double, span: Double) -> Double {
        RigShell.smooth(pow(RigShell.clamp((top + span - y) / span), 3))
    }
    public struct Pose: Decodable, Sendable {
        public let neckPivotX, neckPivotY, neckFollowTop, neckFollowSpan, faceCenterY, faceScale, angleX, angleY: Double
        public let headRotationCosine, headRotationSine, bodyBreathOffset, headBreathOffset: Double
        public let torsoProfile: RigTorsoProfile
        public let torsoShellRotation: RigTorso.Rotation
        public let torsoShellBlend, torsoNeckOffsetX: Double
        /// The neck's foot and the chest's middle, between which a figure's front comes out from the neck's depth
        /// (figureFrontDepth, 024e4a7d7). Absent in poses recorded before; a bust's profile has no neck depth either way.
        public var neckBottom: Double? = nil, chestRegionCenterY: Double? = nil
        /// The computed head, which the top of the neck follows at the jaw.
        public var headTurn: RigHeadTurn.State? = nil
        /// A keyed head turns on a still body: the collar takes no part of the turn or the nod.
        public var keyedHead: Bool? = nil
    }
    public struct AtlasRect: Codable, Sendable { public let x, y, w, h: Double }
    public struct Clip: Sendable {
        public let rest, atlasUVs: [SIMD2<Float>]
        public let indices: [UInt16]
        public private(set) var deformed: [SIMD2<Float>]
        public init(model: RigCollarContact, neck: RigLayerBounds, collar: RigLayerBounds, atlas: AtlasRect) throws {
            guard neck.valid, collar.valid, model.handles.count.isMultiple(of: 2), model.handles.allSatisfy(\.isFinite),
                  model.contactPairs.count >= 2, model.contactPairs.count <= 65528, model.contactPairs.count.isMultiple(of: 2),
                  model.contactPairs.allSatisfy({ Int($0) < model.handles.count / 2 }),
                  [atlas.x,atlas.y,atlas.w,atlas.h].allSatisfy(\.isFinite), atlas.w > 0, atlas.h > 0,
                  model.closurePoint.map({ $0.x.isFinite && $0.y.isFinite }) ?? true
            else { throw FigureError.invalid(String(localized: "rigAsset.error.collarCropMesh", defaultValue: "衣领裁切网格参数无效")) }
            let left = Int(model.contactPairs[0]) * 2, right = Int(model.contactPairs[1]) * 2
            let firstY = Double(model.handles[left + 1])
            let height = max(7, min(collar.h * 0.16, neck.h * 0.1)), transition = max(neck.y, firstY - height)
            let margin = collar.w * 0.075, allowance = max(1, min(2.5, collar.w * 0.01))
            var points: [SIMD2<Double>] = [SIMD2(neck.x,neck.y), SIMD2(neck.x + neck.w,neck.y), SIMD2(max(neck.x,Double(model.handles[left]) - margin),transition), SIMD2(min(neck.x + neck.w,Double(model.handles[right]) + margin),transition)]
            for pair in stride(from: 0, to: model.contactPairs.count, by: 2) {
                let l = Int(model.contactPairs[pair]) * 2, r = Int(model.contactPairs[pair + 1]) * 2
                points.append(SIMD2(max(neck.x,Double(model.handles[l]) - allowance), Double(model.handles[l + 1])))
                points.append(SIMD2(min(neck.x + neck.w,Double(model.handles[r]) + allowance), Double(model.handles[r + 1])))
            }
            let lastContactY = points.last!.y
            if let closure = model.closurePoint, closure.y > lastContactY {
                points.append(SIMD2(closure.x - allowance,closure.y)); points.append(SIMD2(closure.x + allowance,closure.y))
            } else if model.closurePoint == nil {
                // The opening goes on below where its contacts and closure are looked for (a deep V, 4dbe5ff0e): the neck
                // shows on down through it, as wide as at the last contact; the collar's sides in front cover the rest.
                let bottom = min(neck.y + neck.h, collar.y + collar.h)
                if bottom > lastContactY { let l = points[points.count - 2].x, r = points[points.count - 1].x; points.append(SIMD2(l,bottom)); points.append(SIMD2(r,bottom)) }
            }
            rest = points.map { SIMD2(Float($0.x),Float($0.y)) }; deformed = rest
            atlasUVs = rest.map { p in
                SIMD2(Float(atlas.x + (Double(p.x) - neck.x) / max(1,neck.w) * atlas.w), Float(atlas.y + (Double(p.y) - neck.y) / max(1,neck.h) * atlas.h))
            }
            var indices: [UInt16] = []
            for row in 0..<(rest.count / 2 - 1) {
                let tl = UInt16(row * 2)
                indices.append(contentsOf: [tl,tl + 1,tl + 2,tl + 1,tl + 3,tl + 2])
            }
            self.indices = indices
        }
        /// Its vertices where a pose has them.
        mutating func place(_ points: [SIMD2<Float>]) { deformed = points }
        /// carryCollarClipOnFigure (collarRuntime.ts, 8274f43ec): a standing figure's bones carry the neck the clip draws
        /// through, so each point goes where they carry the neck from its rest.
        public mutating func carry(_ move: (SIMD2<Double>, SIMD2<Double>) -> SIMD2<Double>) {
            for i in deformed.indices {
                let p = move(SIMD2(Double(deformed[i].x),Double(deformed[i].y)),SIMD2(Double(rest[i].x),Double(rest[i].y)))
                deformed[i] = SIMD2(Float(p.x),Float(p.y))
            }
        }
        public mutating func deform(pose p: Pose, neckDepth: Double) {
            for (i,r) in rest.enumerated() {
                let blend = RigCollarMotion.neckBlend(y: Double(r.y), top: p.neckFollowTop, span: p.neckFollowSpan)
                let follow = bodyHeadFollow + (1 - bodyHeadFollow) * blend
                var x = Double(r.x), y = Double(r.y)
                let rx = x - p.neckPivotX, ry = y - p.neckPivotY
                x += (rx * p.headRotationCosine - ry * p.headRotationSine - rx) * follow
                y += (rx * p.headRotationSine + ry * p.headRotationCosine - ry) * follow
                let depth = (neckDepth - 1) * (1 - blend), turnFollow = p.keyedHead == true ? 0 : follow
                let carryX = turnFollow * p.faceScale * (p.angleX * (14 + 40 * depth) + p.angleX * (p.neckPivotY - y) * 0.028)
                let carryY = turnFollow * p.faceScale * (-p.angleY * (9 + 30 * depth) - p.angleY * depth * (y - p.faceCenterY) * 0.05)
                x += carryX; y += carryY
                // The top of the neck goes with the chin, as the neck's own mesh does.
                if blend > 0, let turn = p.headTurn, turn.active, p.keyedHead != true {
                    let jaw = RigHeadTurn.neckMove(turn,x: Double(r.x),y: Double(r.y))
                    x += (jaw.x - carryX) * blend; y += (jaw.y - carryY) * blend
                }
                let breath = p.bodyBreathOffset + (p.headBreathOffset - p.bodyBreathOffset) * blend
                var out = SIMD2(Float(x), Float(y - breath * p.faceScale))
                // Upstream assigns into Float32Array between both parent translations.
                // The neck the clip draws turns as near the axis as the neck's own mesh does: a figure's neck at its depth,
                // not the whole trunk's, or the opening runs off sideways and the cloth behind shows through it (024e4a7d7).
                let frontDepth = RigTorso.figureFrontDepth(p.torsoProfile, restY: Double(r.y), neckBottom: p.neckBottom ?? 0, chestY: p.chestRegionCenterY ?? 0)
                out.x = Float(Double(out.x) + RigTorso.offsetX(Double(out.x), profile: p.torsoProfile, rotation: p.torsoShellRotation, blend: p.torsoShellBlend * (1 - blend), depthScale: frontDepth))
                out.x = Float(Double(out.x) + p.torsoNeckOffsetX * blend)
                deformed[i] = out
            }
        }
    }
}
