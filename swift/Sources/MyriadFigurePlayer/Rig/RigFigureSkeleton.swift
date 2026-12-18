import Foundation

/// figureSkeleton.ts (upstream e235667a5, d321f5e28, 80ceeb944, 188649d47): a standing figure's bones, as a 2D
/// rig nests its rotation deformers: pelvis, abdomen and chest up the spine, thigh, shin and foot down each leg.
/// Every layer does its own deformation first (a keyed turn, a sleeve's swing, a hem's trail) and the bones then
/// carry it. The soles stay where they were drawn and the figure sways from them as one; a free leg bends its knee
/// towards the viewer and rises onto its toes. A bust has no ground and builds none of this.
public enum RigFigureSkeleton {
    /// A 2D affine transform, column-major like a layer transform: p' = (a x + c y + tx, b x + d y + ty).
    public struct Bone: Codable, Sendable, Equatable {
        public var a = 1.0, b = 0.0, c = 0.0, d = 1.0, tx = 0.0, ty = 0.0
        public init() {}
        public init(a: Double, b: Double, c: Double, d: Double, tx: Double, ty: Double) { self.a = a; self.b = b; self.c = c; self.d = d; self.tx = tx; self.ty = ty }
        public func apply(_ x: Double, _ y: Double) -> SIMD2<Double> { .init(a * x + c * y + tx,b * x + d * y + ty) }
        /// setRotationAbout (figureSkeleton.ts:178).
        public static func rotation(_ angle: Double, about x: Double, _ y: Double) -> Bone {
            let c = cos(angle), s = sin(angle)
            return .init(a: c,b: s,c: -s,d: c,tx: x - (c * x - s * y),ty: y - (s * x + c * y))
        }
        /// compose (`:191`): p ∘ q.
        public static func compose(_ p: Bone, _ q: Bone) -> Bone {
            .init(a: p.a * q.a + p.c * q.b,b: p.b * q.a + p.d * q.b,c: p.a * q.c + p.c * q.d,d: p.b * q.c + p.d * q.d,tx: p.a * q.tx + p.c * q.ty + p.tx,ty: p.b * q.tx + p.d * q.ty + p.ty)
        }
        /// setSegment (`:218`): the drawn segment p→q onto from→to, turned and stretched along its own length only.
        public static func segment(_ p: SIMD2<Double>, _ q: SIMD2<Double>, from: SIMD2<Double>, to: SIMD2<Double>) -> Bone {
            let rx = q.x - p.x, ry = q.y - p.y, restLength = max(1e-6,RigJS.hypot(rx,ry))
            let ux = rx / restLength, uy = ry / restLength
            let length = RigJS.hypot(to.x - from.x,to.y - from.y), k = length / restLength
            let angle = atan2(to.y - from.y,to.x - from.x) - atan2(ry,rx), cosine = cos(angle), sine = sin(angle)
            let s00 = 1 + (k - 1) * ux * ux, s01 = (k - 1) * ux * uy, s11 = 1 + (k - 1) * uy * uy
            var out = Bone(a: cosine * s00 - sine * s01,b: sine * s00 + cosine * s01,c: cosine * s01 - sine * s11,d: sine * s01 + cosine * s11,tx: 0,ty: 0)
            out.tx = from.x - (out.a * p.x + out.c * p.y); out.ty = from.y - (out.b * p.x + out.d * p.y)
            return out
        }
    }
    public struct LegRest: Codable, Sendable, Equatable {
        public let hip, knee, ankle, toe: SIMD2<Double>
        /// Towards the other leg: +1 for the leg on the left of the picture.
        public let inward: Double
    }
    /// The bones' joints as drawn, in canvas pixels (FigureRest).
    public struct Rest: Codable, Sendable, Equatable {
        public let hips, waist, neckBase: SIMD2<Double>
        public let groundY, legSpan: Double
        public let legL, legR: LegRest
        public func leg(_ side: Side) -> LegRest { side == .left ? legL : legR }
    }
    public enum Side: String, Codable, Sendable { case left = "L", right = "R" }
    /// Every bone's world transform this frame (FigurePose).
    public struct Pose: Codable, Sendable, Equatable {
        public var pelvis = Bone(), abdomen = Bone(), chest = Bone(), thighL = Bone(), shinL = Bone(), footL = Bone(), thighR = Bone(), shinR = Bone(), footR = Bone()
        /// The chest's world angle: which way is down for what hangs from it.
        public var chestAngle = 0.0
        public init() {}
        /// partSway.ts boneOf names a bone by its key.
        public subscript(bone: BoneName) -> Bone {
            switch bone {
            case .pelvis: pelvis
            case .abdomen: abdomen
            case .chest: chest
            case .thighL: thighL
            case .shinL: shinL
            case .footL: footL
            case .thighR: thighR
            case .shinR: shinR
            case .footR: footR
            }
        }
    }
    public enum BoneName: String, Codable, Sendable { case pelvis, abdomen, chest, thighL, shinL, footL, thighR, shinR, footR }
    /// How a layer rides the bones (FigureSkin).
    public enum Skin: Codable, Sendable, Equatable {
        case pelvis, torso, chest, leg(Side)
        private enum CodingKeys: String, CodingKey { case kind, side }
        /// The source's `{ kind, side? }`.
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            switch try c.decode(String.self,forKey: .kind) {
            case "pelvis": self = .pelvis
            case "torso": self = .torso
            case "chest": self = .chest
            case "leg": self = .leg(try c.decode(Side.self,forKey: .side))
            default: throw FigureError.invalid(String(localized: "rigAsset.error.skinningType", defaultValue: "骨骼蒙皮类型无效"))
            }
        }
        public func encode(to encoder: Encoder) throws {
            var c = encoder.container(keyedBy: CodingKeys.self)
            switch self {
            case .pelvis: try c.encode("pelvis",forKey: .kind)
            case .torso: try c.encode("torso",forKey: .kind)
            case .chest: try c.encode("chest",forKey: .kind)
            case .leg(let side): try c.encode("leg",forKey: .kind); try c.encode(side,forKey: .side)
            }
        }
    }

    /// The upper body's lean over the hips at `body` = ±1, in radians (FIGURE_LEAN, `:103`); the hip shift then, as a share
    /// of the leg span, the way of the sway (FIGURE_HIP_SHIFT, `:105`): a full-body 2D idle's full range (8632852fd).
    public static let lean = 0.14
    public static let hipShift = 0.2
    /// HEEL_LIFT (`:111`, 8632852fd, 5d8c2bb72): at the rig's full range the free knee comes well in, as a drawn contrapposto
    /// has it. LEG_STRETCH (`:113`, b40f83681): the most a bent leg's thigh and shin are drawn longer, its knee drifting in.
    /// FOOT_STRETCH (`:115`, 7bc21a3ab): the most a free foot is drawn taller, rising onto its toes. KNEE_DRIFT (`:122`,
    /// 512c58b37): the knee stays clear of the other leg; carried in over it, it read as legs twisted round each other.
    static let heelLift = 0.1, legStretch = 1.05, footStretch = 1.2, kneeDrift = 0.25, abdomenShare = 0.45, kneeAt = 0.45, ankleAt = 0.85
    /// KNEE_BLEND (`:140`, 49af12386): wide enough that a bent knee rounds instead of creasing.
    static let kneeRange = 0.25...0.65, ankleRange = 0.7...0.97, hipHalfWidth = 0.09, waistAt = 0.45, jointBlend = 0.18, kneeBlend = 0.21
    /// SWAY_ROOM (`:565`, 8632852fd): of the room beside a figure on its canvas, a full sway may take this much; the rest is
    /// for the arms swinging out past it.
    static let swayRoom = 0.85
    /// Parts that hang from the shoulders and neck, carried whole by the chest (CHEST_ROLES, `:470`).
    static let chestRoles: Set<String> = ["handwear","neckwear","neck","collar_front","collar_back","hair","front-hair","back-hair","earwear","headwear"]
    /// Below this share of the leg span, a loose part is on a leg (LOW_ON_LEG).
    static let lowOnLeg = 0.3

    /// figureRest (`:139`): the figure's rest skeleton from its anchors, or none for a bust.
    public static func rest(_ anchors: RigPlaybackDocument.Anchors) -> Rest? {
        guard let groundY = anchors.groundY else { return nil }
        let hips = SIMD2(anchors.bodyPivot.x,anchors.bodyPivot.y), legSpan = max(1,groundY - hips.y)
        let neckBase = SIMD2(anchors.neckPivot.x,anchors.neckBottom)
        let waist = SIMD2(hips.x + (neckBase.x - hips.x) * waistAt,hips.y + (neckBase.y - hips.y) * waistAt)
        let joints = anchors.skeleton?.joints ?? [:]
        func leg(_ side: Side) -> LegRest {
            let outward = side == .left ? -1.0 : 1.0
            let hip = joints["hip" + side.rawValue].map { SIMD2($0.x,max(hips.y,min($0.y,hips.y + legSpan * 0.2))) } ?? SIMD2(hips.x + outward * hipHalfWidth * legSpan,hips.y)
            func found(_ name: String, _ range: ClosedRange<Double>) -> SIMD2<Double>? {
                guard let joint = joints[name + side.rawValue] else { return nil }
                let at = (joint.y - hips.y) / legSpan
                return at >= range.lowerBound && at <= range.upperBound ? SIMD2(joint.x,joint.y) : nil
            }
            let kneeFound = found("knee",kneeRange), ankleFound = found("ankle",ankleRange), both = kneeFound != nil && ankleFound != nil
            let knee = both ? kneeFound! : SIMD2(hip.x,hips.y + kneeAt * legSpan)
            let ankle = both ? ankleFound! : SIMD2(hip.x,hips.y + ankleAt * legSpan)
            let toe = joints["bigToe" + side.rawValue].flatMap { $0.y > ankle.y ? SIMD2($0.x,$0.y) : nil } ?? SIMD2(ankle.x,groundY)
            return .init(hip: hip,knee: knee,ankle: ankle,toe: toe,inward: side == .left ? 1 : -1)
        }
        return .init(hips: hips,waist: waist,neckBase: neckBase,groundY: groundY,legSpan: legSpan,legL: leg(.left),legR: leg(.right))
    }

    private static func drawnReach(_ leg: LegRest) -> Double { RigJS.hypot(leg.ankle.x - leg.hip.x,leg.ankle.y - leg.hip.y) }
    /// solveKnee (`:276`, 512c58b37): the drawn leg turned onto hip and ankle and shortened to fit, the knee drifting inwards
    /// as it bends; nil when it did not bend.
    private static func solveKnee(_ leg: LegRest, hip: SIMD2<Double>, ankle: SIMD2<Double>) -> (knee: SIMD2<Double>, bent: Bool) {
        let restX = leg.ankle.x - leg.hip.x, restY = leg.ankle.y - leg.hip.y, restReach = max(1e-6,RigJS.hypot(restX,restY))
        let dx = ankle.x - hip.x, dy = ankle.y - hip.y, reach = RigJS.hypot(dx,dy), scale = reach / restReach
        let angle = atan2(dy,dx) - atan2(restY,restX), cosine = cos(angle), sine = sin(angle)
        let kx = (leg.knee.x - leg.hip.x) * scale, ky = (leg.knee.y - leg.hip.y) * scale
        var out = SIMD2(hip.x + kx * cosine - ky * sine,hip.y + kx * sine + ky * cosine)
        let bent = sqrt(max(0,1 - scale * scale))
        if bent > 0 { out.x += leg.inward * kneeDrift * RigJS.hypot(leg.knee.x - leg.hip.x,leg.knee.y - leg.hip.y) * bent }
        return (out,bent > 0)
    }
    /// balanceKnee (`:306`, b40f83681): a bent knee moved along its leg, keeping how far it drifted in, so the thigh and
    /// the shin are shortened alike (one drawn longer than the other reads as a thinner or a thicker leg); neither is drawn
    /// longer than LEG_STRETCH, a knee that drifted too far in for that coming back out to where both are that long.
    private static func balanceKnee(_ leg: LegRest, hip: SIMD2<Double>, ankle: SIMD2<Double>, knee: SIMD2<Double>) -> SIMD2<Double> {
        let thigh = RigJS.hypot(leg.knee.x - leg.hip.x,leg.knee.y - leg.hip.y), shin = RigJS.hypot(leg.ankle.x - leg.knee.x,leg.ankle.y - leg.knee.y)
        let dx = ankle.x - hip.x, dy = ankle.y - hip.y, reach = RigJS.hypot(dx,dy)
        guard thigh > 0 && shin > 0 && reach > 0 else { return knee }
        let ux = dx / reach, uy = dy / reach
        // The knee's drift off the line from the hip to the ankle, kept.
        var off = (knee.x - hip.x) * -uy + (knee.y - hip.y) * ux
        // Along the line, where the thigh and the shin are shortened alike.
        func unequal(_ along: Double) -> Double { RigJS.hypot(along,off) / thigh - RigJS.hypot(reach - along,off) / shin }
        var low = 0.0, high = reach
        for _ in 0..<60 { let mid = (low + high) / 2; if unequal(mid) < 0 { low = mid } else { high = mid } }
        var along = (low + high) / 2
        if RigJS.hypot(along,off) > thigh * legStretch {
            let t = thigh * legStretch, k = shin * legStretch
            along = reach >= t + k ? (reach * t) / (t + k) : (reach * reach + t * t - k * k) / (2 * reach)
            // Math.sign: 0 stays 0.
            off = (off > 0 ? 1 : off < 0 ? -1 : off) * sqrt(max(0,t * t - along * along))
        }
        return SIMD2(hip.x + ux * along - uy * off,hip.y + uy * along + ux * off)
    }
    /// solveFigurePose (`:338`): this frame's bones for a figure standing on its ground.
    public static func solve(_ rest: Rest, body input: Double, pelvisTilt tilt: Double, bendL: Double, bendR: Double) -> Pose {
        var out = Pose()
        let body = max(-1,min(1,input)), shiftX = body * hipShift * rest.legSpan
        let lifts = (left: max(0,bendL) * heelLift * rest.legSpan,right: max(0,bendR) * heelLift * rest.legSpan)
        // The pelvis tilts about the hips and moves over the feet; a leg reaches no further than drawn, so the hips sink.
        out.pelvis = .rotation(tilt,about: rest.hips.x,rest.hips.y); out.pelvis.tx += shiftX
        var sink = 0.0
        for side in [Side.left,.right] {
            let leg = rest.leg(side), hip = out.pelvis.apply(leg.hip.x,leg.hip.y), reach = drawnReach(leg)
            let dx = hip.x - leg.ankle.x, below = leg.ankle.y - hip.y
            sink = max(sink,below - sqrt(max(0,reach * reach - dx * dx)))
        }
        out.pelvis.ty += sink
        // The upper body leans on the way of the sway, less the pelvis' own tilt, so the shoulders take the whole of it.
        let leaning = body * lean
        out.abdomen = .compose(out.pelvis,.rotation(leaning * abdomenShare - tilt,about: rest.hips.x,rest.hips.y))
        out.chest = .compose(out.abdomen,.rotation(leaning * (1 - abdomenShare),about: rest.waist.x,rest.waist.y))
        out.chestAngle = atan2(out.chest.b,out.chest.a)
        for side in [Side.left,.right] {
            let leg = rest.leg(side), left = side == .left
            // A free leg rises onto its toes: seen from the front the foot shows taller from its toes up to the lifted ankle,
            // but a drawn shoe stretched that far reads as a longer shoe, so it stretches FOOT_STRETCH at most; the knee
            // bends for the whole lift (7bc21a3ab).
            let toeToAnkle = RigJS.hypot(leg.ankle.x - leg.toe.x,leg.ankle.y - leg.toe.y)
            let lift = min(left ? lifts.left : lifts.right,toeToAnkle * 0.6), footLift = min(lift,toeToAnkle * (footStretch - 1))
            let foot = footLift > 0 && toeToAnkle > 1 ? Bone.segment(leg.toe,leg.ankle,from: leg.toe,to: SIMD2(leg.ankle.x,leg.ankle.y - footLift)) : Bone()
            let hip = out.pelvis.apply(leg.hip.x,leg.hip.y), ankle = foot.apply(leg.ankle.x,leg.ankle.y)
            let solved = solveKnee(leg,hip: hip,ankle: SIMD2(ankle.x,ankle.y - (lift - footLift)))
            let knee = solved.bent ? balanceKnee(leg,hip: hip,ankle: ankle,knee: solved.knee) : solved.knee
            let thigh = Bone.segment(leg.hip,leg.knee,from: hip,to: knee), shin = Bone.segment(leg.knee,leg.ankle,from: knee,to: ankle)
            if left { out.footL = foot; out.thighL = thigh; out.shinL = shin } else { out.footR = foot; out.thighR = thigh; out.shinR = shin }
        }
        return out
    }
    private static func smoothstep(_ value: Double) -> Double { let t = max(0,min(1,value)); return t * t * (3 - 2 * t) }
    /// How far below the joint at `at` a point is, blended over `band` either side (y grows downwards).
    private static func across(_ y: Double, _ at: Double, _ band: Double) -> Double { smoothstep((y - (at - band)) / max(1e-6,2 * band)) }
    /// bonesAt (`:351`): the bones a rest point rides and their weights, summing to 1 (at most four, none below 1e-6).
    public static func bones(_ skin: Skin, rest: Rest, pose: Pose, y: Double) -> [(Bone,Double)] {
        var w = [(Bone,Double)]()
        func add(_ bone: Bone, _ weight: Double) { if weight > 1e-6 { w.append((bone,weight)) } }
        switch skin {
        case .chest: add(pose.chest,1)
        case .pelvis: add(pose.pelvis,1)
        case .torso:
            // Above the waist the chest, down to the hips the abdomen, below them the pelvis.
            let belowWaist = across(y,rest.waist.y,max(1,(rest.waist.y - rest.neckBase.y) * jointBlend))
            let belowHips = across(y,rest.hips.y,max(1,(rest.hips.y - rest.waist.y) * jointBlend))
            add(pose.chest,1 - belowWaist); add(pose.abdomen,belowWaist * (1 - belowHips)); add(pose.pelvis,belowWaist * belowHips)
        case .leg(let side):
            let leg = rest.leg(side), left = side == .left
            let thighLength = max(1,leg.knee.y - leg.hip.y), shinLength = max(1,leg.ankle.y - leg.knee.y)
            // The top of the leg's drawing, above its hip joint, is still on the pelvis; a knee bends at a point.
            let onLeg = across(y,leg.hip.y,max(1,thighLength * jointBlend * 0.5))
            let belowKnee = across(y,leg.knee.y,min(thighLength,shinLength) * kneeBlend)
            let belowAnkle = across(y,leg.ankle.y,shinLength * jointBlend * 0.5)
            add(pose.pelvis,1 - onLeg)
            add(left ? pose.thighL : pose.thighR,onLeg * (1 - belowKnee))
            add(left ? pose.shinL : pose.shinR,onLeg * belowKnee * (1 - belowAnkle))
            add(left ? pose.footL : pose.footR,onLeg * belowKnee * belowAnkle)
        }
        return w
    }
    /// skinFigurePoint (`:392`): a point done with its own deformation moves with the bones it rides, blended by where it was drawn.
    public static func skin(_ point: SIMD2<Double>, restY: Double, skin: Skin, rest: Rest, pose: Pose) -> SIMD2<Double> {
        var out = SIMD2<Double>.zero
        for (bone,weight) in bones(skin,rest: rest,pose: pose,y: restY) {
            let p = bone.apply(point.x,point.y); out.x += p.x * weight; out.y += p.y * weight
        }
        return out
    }
    /// figureAffineAt (`:418`): the skin at a rest height as one column-major 3×3, accumulated in Float32 storage.
    public static func affine(at restY: Double, skin: Skin, rest: Rest, pose: Pose) -> [Float] {
        var out = [Float](repeating: 0,count: 9)
        for (bone,weight) in bones(skin,rest: rest,pose: pose,y: restY) {
            for (index,value) in [(0,bone.a),(1,bone.b),(3,bone.c),(4,bone.d),(6,bone.tx),(7,bone.ty)] { out[index] = Float(Double(out[index]) + value * weight) }
        }
        out[8] = 1; return out
    }
    /// carryAffine (`:450`): bone · m for a column-major 3×3 `m`, written to Float32 storage.
    public static func carry(_ m: [Float], by bone: Bone) -> [Float] {
        let m0 = Double(m[0]), m1 = Double(m[1]), m3 = Double(m[3]), m4 = Double(m[4]), m6 = Double(m[6]), m7 = Double(m[7])
        return [Float(bone.a * m0 + bone.c * m1),Float(bone.b * m0 + bone.d * m1),0,Float(bone.a * m3 + bone.c * m4),Float(bone.b * m3 + bone.d * m4),0,Float(bone.a * m6 + bone.c * m7 + bone.tx),Float(bone.b * m6 + bone.d * m7 + bone.ty),1]
    }
    /// multiplyAffine (`:445`): a · b, `a` read from its Float32 storage.
    public static func multiply(_ a: [Float], _ b: [Float]) -> [Float] {
        carry(b,by: .init(a: Double(a[0]),b: Double(a[1]),c: Double(a[3]),d: Double(a[4]),tx: Double(a[6]),ty: Double(a[7])))
    }
    /// FigureCanvas (`:555`): what a figure is drawn on, its layers' boxes and the canvas they are on.
    public struct Canvas: Sendable {
        public var layers: [(x: Double, y: Double, w: Double, h: Double)], width: Double
        public init(layers: [(x: Double, y: Double, w: Double, h: Double)], width: Double) { self.layers = layers; self.width = width }
    }
    /// figureSwayReach (`:571`, 8632852fd): the share of the full sway (FIGURE_HIP_SHIFT, FIGURE_LEAN) a figure has room for:
    /// at a full lean, the top of its drawing goes no nearer an edge of its canvas than the room left there allows.
    public static func swayReach(_ rest: Rest, canvas: Canvas) -> Double {
        var left = Double.infinity, right = -Double.infinity, top = Double.infinity
        for layer in canvas.layers where layer.w > 0 && layer.h > 0 {
            left = min(left,layer.x); right = max(right,layer.x + layer.w); top = min(top,layer.y)
        }
        if !left.isFinite { return 1 }
        let room = max(0,min(left,canvas.width - right)) * swayRoom
        let travel = hipShift * rest.legSpan + tan(lean) * max(0,rest.hips.y - top)
        return travel > 0 ? min(1,room / travel) : 1
    }
    /// bindFigureSkin (`:473`): the skirt rides the pelvis, a leg's clothing its own leg, the body's clothing the spine,
    /// and the head, hair, arms and what hangs at the neck the chest they hang from.
    public static func bindSkin(baseRole: String, x: Double, y: Double, w: Double, h: Double, side: String?, group: String?, rest: Rest?) -> Skin? {
        guard let rest else { return nil }
        if group == "head" { return .chest }
        if baseRole == "bottomwear" { return .pelvis }
        if baseRole == "legwear" || baseRole == "footwear" {
            return .leg(side == "L" ? .left : side == "R" ? .right : x + w / 2 < rest.hips.x ? .left : .right)
        }
        if chestRoles.contains(baseRole) { return .chest }
        // A coat hangs from the shoulders however low a piece of it lies (its lining behind the legs, 6f995ec59).
        if baseRole == "topwear" { return .torso }
        // Anything else low on the figure (a buckle, a garter) is on the leg it sits over.
        if (y + h / 2 - rest.hips.y) / rest.legSpan > lowOnLeg { return .leg(x + w / 2 < rest.hips.x ? .left : .right) }
        return .torso
    }
    /// carryOnFigure (`:613`): a hem trails the hips and cloth hanging free in it trails its bone, on their own,
    /// then the bones carry the point, sideways and in depth (as `pitch` binds it); a layer the shader carries whole
    /// rides its bones in its layer transform instead.
    public static func carry(_ input: SIMD2<Double>, standing: RigStanding.Binding?, skin: Skin?, pitch kind: RigFigurePitch.Kind?, sways: [RigPartSway.Binding]?, shaderGlobalTransform: Bool, rest restPoint: SIMD2<Double>, frame f: RigSecondaryDeformation.Frame, figure: RigFigureBody) -> SIMD2<Double> {
        var p = input
        if let standing, let stance = f.standing { p = RigStanding.applySkirtTrail(p,binding: standing,restX: restPoint.x,restY: restPoint.y,frame: stance) }
        // A layer the shader carries whole rides its bones as its middle does, and no part of it sways.
        if let sways, !shaderGlobalTransform { p = RigPartSway.apply(p,rest: restPoint,sways: sways,lags: figure.sways.lags) }
        if let skin, !shaderGlobalTransform {
            p = Self.skin(p,restY: restPoint.y,skin: skin,rest: figure.rest,pose: figure.pose)
            // Then it leans toward the viewer or away with them (figureSkeleton.ts carryOnFigure).
            if let kind, let pitch = figure.pitch, pitch.active { p = pitch.carryPoint(p,kind,restX: restPoint.x,restY: restPoint.y) }
        }
        return p
    }
}

/// figureSkeleton.ts FigureBody (`:670`): a standing figure's bones in a running player, posed each frame from its
/// sway and stance; with figureFloat.ts (80ceeb944) a floating figure's springs pose them instead. With its trunk's
/// shell and chest it leans in depth too (`pitch`, figurePitch.ts) and comes after a directed turn in turn (`turn`,
/// figureTurn.ts).
public struct RigFigureBody: Codable, Sendable {
    /// What a figure leans in depth by, measured on its package (figurePitchOf): its trunk's cylinder as a figure's
    /// (figureShellProfile), the middle of its chest, its face, eyes and shoulders.
    public struct Lean: Sendable {
        public var torso: RigTorsoProfile, chestY: Double, face: (y0: Double, y1: Double, cy: Double)
        public var eyes: [Double?], shoulders: [Double?]
        public init(torso: RigTorsoProfile, chestY: Double, face: (y0: Double, y1: Double, cy: Double), eyes: [Double?] = [], shoulders: [Double?] = []) {
            self.torso = torso; self.chestY = chestY; self.face = face; self.eyes = eyes; self.shoulders = shoulders
        }
        /// As the package measures it (FigureBody.of: `figurePitchOf(rest, anchors, figureShellProfile(shellProfile).torso, chestY)`).
        public init(anchors: RigPlaybackDocument.Anchors, torso: RigTorsoProfile, chestY: Double) {
            let joints = anchors.skeleton?.joints
            self.init(torso: RigTorso.figureProfile(torso), chestY: chestY, face: (anchors.face.y0, anchors.face.y1, anchors.face.cy),
                      eyes: [anchors.eyeL?.icy, anchors.eyeR?.icy], shoulders: [joints?["shoulderL"]?.y, joints?["shoulderR"]?.y])
        }
    }
    public let rest: RigFigureSkeleton.Rest
    public private(set) var pose = RigFigureSkeleton.Pose()
    /// Cloth hanging free in layers it shares, trailing its bones (partSway.ts).
    public private(set) var sways: RigPartSway.State
    /// A floating figure's springs; a standing one has none.
    public private(set) var float: RigFigureFloat?
    /// The share of the full sway its canvas has room for (figureSwayReach, 8632852fd); 1 without a canvas.
    public let reach: Double
    /// Its lean toward the viewer or away (figurePitch); none without its trunk's shell and chest.
    public private(set) var pitch: RigFigurePitch?
    /// Its directed turn as its hips, arms and hem come after its chest (figureTurn); none without them either.
    public internal(set) var turn: RigFigureTurn?
    /// How much of the torso's turn is shown this frame (its shell's blend): the share of the hips' coming round the
    /// knees give under.
    public private(set) var turnShown = 0.0
    public init?(anchors: RigPlaybackDocument.Anchors, parts: RigPlaybackDocument.PartProfile?, stance: RigPlaybackDocument.FigureStance?, canvas: RigFigureSkeleton.Canvas? = nil, lean: Lean? = nil) {
        guard let rest = RigFigureSkeleton.rest(anchors) else { return nil }
        self.rest = rest; sways = .init(parts); float = stance == .float ? .init(rest: rest) : nil
        reach = canvas.map { RigFigureSkeleton.swayReach(rest,canvas: $0) } ?? 1
        if let lean {
            pitch = RigFigurePitch(.of(rest,torso: lean.torso,face: lean.face,chestY: lean.chestY,eyes: lean.eyes,shoulders: lean.shoulders,standing: stance != .float))
            turn = RigFigureTurn(chestY: lean.chestY,hipsY: rest.hips.y,legSpan: rest.legSpan)
        }
    }
    /// Its hip shift at a full lean, as a share of the leg span.
    public var hipShift: Double { RigFigureSkeleton.hipShift * reach }
    /// For a package taken in place of another: its parts' sways hang where its posed bones hold them (`sways.takeUnposed`).
    public mutating func takeUnposed() { sways.takeUnposed() }
    /// Steps a floating figure's legs and the swaying parts after the bones moved, then lets its turn and lean come
    /// after what was last asked (stepParts): once each step of the physics.
    public mutating func stepParts(elapsed: Double, body: Double, dynamic: Bool) {
        float?.step(elapsed: elapsed,body: body * reach,dynamic: dynamic)
        // What hangs free is thrown by a lean as by a sway: its anchor goes where the trunk's lean has it too.
        let thrown = pitch.flatMap { $0.thrown ? $0 : nil }
        sways.step(elapsed: elapsed,pose: pose,dynamic: dynamic,lean: thrown.map { p in { point, restX, restY in p.carryPoint(point,.trunk,restX: restX,restY: restY) } })
        turn?.follow(elapsed,dynamic: dynamic)
        // (The knees give under a turn as far as it shows: a figure whose trunk does not turn does not dip for one.)
        pitch?.follow(elapsed,dynamic: dynamic,turning: (turn?.hipsSpeed ?? 0) * turnShown)
    }
    /// Poses the bones for a sway of `body`, within the room its canvas has: floating, or standing on the stance's legs.
    /// Then leans them toward the viewer as directed (`bodyPitch`, −1…1) and as its head's nod recruits (`recruited`),
    /// the way the torso's turn has it facing (`rotation`, shown by `blend`). `directedTurn`: the turn it is directed to
    /// make (−1…1, torsoTurn), which is of that rotation what its hips, arms and hem come after (figureTurn).
    public mutating func step(body: Double, stance: RigStanding.Frame?, bodyPitch: Double = 0, recruited: Double = 0, rotation: RigTorso.Rotation? = nil, blend: Double = 0, directedTurn: Double = 0) {
        turnShown = blend.isFinite ? max(0,min(1,blend)) : 0
        // (As asked, not as shown yet: a package coming in on a held turn has nothing to come after.)
        turn?.step(max(-1,min(1,directedTurn.isFinite ? directedTurn : 0)) * RigTorso.headYawShare)
        if let float { pose = float.pose(body: body * reach) }
        else { pose = RigFigureSkeleton.solve(rest,body: body * reach,pelvisTilt: stance?.pelvisTilt ?? 0,bendL: stance?.bendL ?? 0,bendR: stance?.bendR ?? 0) }
        let yaw = rotation?.active == true ? rotation!.yawSine * blend : 0
        let directed = max(-1,min(1,bodyPitch)), lean = RigFigurePitch.angle(directed: directed,recruited: recruited)
        // (What the nod recruits has its own spring: the trunk takes that as it is, and comes after the rest in turn.)
        pitch?.step(lean,yawSine: yaw,yawCosine: sqrt(max(0,1 - yaw * yaw)),chest: pose.chest,own: lean - RigFigurePitch.angle(directed: directed,recruited: 0))
    }
    /// Hangs a head-carry transform (column-major 3×3) from the chest, leaning with it.
    public func carryHead(_ m: [Float]) -> [Float] {
        var out = RigFigureSkeleton.carry(m,by: pose.chest)
        if let pitch, pitch.active { pitch.carryAffine(&out,.head,restX: 0,restY: 0) }
        return out
    }
}

/// figureFloat.ts (80ceeb944): the upper body leads, swaying as the chest goes, and what is below hangs from it.
/// The hips trail the chest on a spring and overshoot; each leg is a pendulum on its hip; the knee of the leg
/// the sway leaves behind bends, its shin seen shorter and its foot drawn up. Nothing is planted.
public struct RigFigureFloat: Codable, Sendable {
    public struct Spring: Codable, Sendable {
        public var value = 0.0, velocity = 0.0
        /// stepSpring: towards `target` with an extra push; returns its acceleration.
        @discardableResult mutating func step(_ target: Double, push: Double, elapsed: Double, frequency: Double, damping: Double) -> Double {
            let omega = 2 * Double.pi * frequency, acceleration = -omega * omega * (value - target) - 2 * damping * omega * velocity + push
            velocity += acceleration * elapsed; value += velocity * elapsed
            return acceleration
        }
    }
    public static let sway = 0.05, hipFrequency = 1.0, hipDamping = 0.4, legFrequency = 0.9, legDamping = 0.3, legReach = 0.3
    static let kneeFold = 0.35, kneeTurn = 0.15, kneeFrequency = 1.6, kneeDamping = 0.6
    public let rest: RigFigureSkeleton.Rest
    public var hips = Spring(), legL = Spring(), legR = Spring(), kneeL = Spring(), kneeR = Spring(), settled = false
    public init(rest: RigFigureSkeleton.Rest) { self.rest = rest }
    private func chestX(_ body: Double) -> Double { max(-1,min(1,body)) * Self.sway * rest.legSpan }
    /// Steps the hips, legs and knees after the chest moved to its sway at `body`.
    public mutating func step(elapsed dt: Double, body: Double, dynamic: Bool) {
        let chest = chestX(body), sway = max(-1,min(1,body))
        // The leg the sway leaves behind folds back at the knee.
        let foldL = max(0,sway), foldR = max(0,-sway)
        if !dynamic || !settled || !(dt > 0) {
            hips = .init(value: chest,velocity: 0)
            legL = .init(); legR = .init(); kneeL = .init(value: foldL,velocity: 0); kneeR = .init(value: foldR,velocity: 0)
            settled = true; return
        }
        let hipAcceleration = hips.step(chest,push: 0,elapsed: dt,frequency: Self.hipFrequency,damping: Self.hipDamping)
        let legLength = max(1,rest.legSpan)
        // A pendulum on a moving pivot: the hips' acceleration swings it the other way.
        legL.step(0,push: -hipAcceleration / legLength,elapsed: dt,frequency: Self.legFrequency,damping: Self.legDamping); legL.value = max(-Self.legReach,min(Self.legReach,legL.value))
        kneeL.step(foldL,push: 0,elapsed: dt,frequency: Self.kneeFrequency,damping: Self.kneeDamping)
        legR.step(0,push: -hipAcceleration / legLength,elapsed: dt,frequency: Self.legFrequency,damping: Self.legDamping); legR.value = max(-Self.legReach,min(Self.legReach,legR.value))
        kneeR.step(foldR,push: 0,elapsed: dt,frequency: Self.kneeFrequency,damping: Self.kneeDamping)
    }
    /// The bones of the floating figure at a sway of `body`.
    public func pose(body: Double) -> RigFigureSkeleton.Pose {
        var out = RigFigureSkeleton.Pose()
        let chestX = chestX(body), lean = max(-1,min(1,body)) * RigFigureSkeleton.lean
        // The chest sways and leans; the spine below bends to where the hips trail: at rest, plumb under the chest.
        out.chest = .rotation(lean,about: rest.neckBase.x,rest.neckBase.y); out.chest.tx += chestX
        let spine = max(1,rest.hips.y - rest.waist.y), leanedHips = chestX - (rest.hips.y - rest.neckBase.y) * sin(lean)
        let bend = -(hips.value - leanedHips) / spine
        out.abdomen = .compose(out.chest,.rotation(bend,about: rest.waist.x,rest.waist.y)); out.pelvis = out.abdomen
        out.chestAngle = atan2(out.chest.b,out.chest.a)
        for side in [RigFigureSkeleton.Side.left,.right] {
            let leg = rest.leg(side), left = side == .left
            let thigh = RigFigureSkeleton.Bone.compose(out.pelvis,.rotation((left ? legL : legR).value,about: leg.hip.x,leg.hip.y))
            // The shin folds back: seen shorter from the knee, its foot turned out a little.
            let fold = max(0,min(1,(left ? kneeL : kneeR).value)), outward = left ? -1.0 : 1.0
            let dx = (leg.ankle.x - leg.knee.x) * (1 - Self.kneeFold * fold), dy = (leg.ankle.y - leg.knee.y) * (1 - Self.kneeFold * fold)
            let turn = outward * Self.kneeTurn * fold
            let ankleAt = SIMD2(leg.knee.x + dx * cos(turn) - dy * sin(turn),leg.knee.y + dx * sin(turn) + dy * cos(turn))
            let shin = RigFigureSkeleton.Bone.compose(thigh,.segment(leg.knee,leg.ankle,from: leg.knee,to: ankleAt))
            if left { out.thighL = thigh; out.shinL = shin; out.footL = shin } else { out.thighR = thigh; out.shinR = shin; out.footR = shin }
        }
        return out
    }
}
