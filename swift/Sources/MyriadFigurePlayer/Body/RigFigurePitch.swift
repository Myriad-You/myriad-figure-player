import Foundation

/// figurePitch.ts: a standing figure leaning toward the viewer or away, its bones' third dimension. The abdomen turns
/// about the hips and the chest on about the waist, in the plane the figure faces along; what is drawn on the trunk has
/// a depth there (the torso's cylinder) and turns with them, then is seen through one camera that stands still. The head
/// stays upright on the neck and grows about its chin; the arms hang from the shoulders beside the trunk. Below the hips
/// the legs lean the other way from the ankles, keeping the weight over the feet, which stand. A bust has none of this.
public struct RigFigurePitch: Codable, Sendable {
    /// FIGURE_PITCH_FORWARD / FIGURE_PITCH_BACK: the lean at `bodyPitch` = +1 (toward the viewer) and −1, radians.
    public static let forward = 25 * Double.pi / 180, back = 20 * Double.pi / 180
    /// HIP_SHARE: of the lean, the hips take this share; the waist the rest.
    static let hipShare = 0.5
    /// LEG_COUNTER: a standing figure's legs lean the other way from the ankles by this share of the lean.
    static let legCounter = 0.25
    /// CAMERA_DISTANCE: the camera stands this many trunk lengths (hips to the neck's foot) away, level with the waist.
    static let cameraDistance = 4.0
    /// HEAD_NEARNESS / TRUNK_NEARNESS: the head and the trunk show how far they lean out this many times over.
    static let headNearness = 2.35, trunkNearness = 2.3
    /// FRONT_DEPTH: the trunk's front stands this share of its cylinder's depth out from the spine.
    static let frontDepth = 0.6
    /// JOINT_BLEND: bones blend across the hips and the waist over this share of the bones meeting there.
    static let jointBlend = 0.18
    /// SHOULDER_DEPTH: an arm hangs from its shoulder, this share of the chest's front out from the spine.
    static let shoulderDepth = 0.3
    /// HIP_FOLLOW, CHEST_FOLLOW, ARM_FOLLOW, KNEE_FOLLOW: each comes on a soft spring (Hz, damping ratio) after the one before.
    static let hipFollow = Tuning(frequency: 2.6, damping: 0.7), chestFollow = Tuning(frequency: 1.7, damping: 0.34)
    static let armFollow = Tuning(frequency: 1.25, damping: 0.42), kneeFollow = Tuning(frequency: 2.4, damping: 0.6)
    /// KNEE_GIVE, KNEE_GIVE_SPEED: the hips sink by this share of the legs' length while the trunk turns on them at its fastest.
    static let kneeGive = 0.022, kneeGiveSpeed = 1.3
    /// TURN_GIVE, TURN_GIVE_SPEED: turning on its feet, the hips coming round at this speed, they give this share as far.
    static let turnGive = 0.6, turnGiveSpeed = 2.0
    /// HAIR_THROW: the hair is thrown by a lean this many times as far as the head travels in it.
    static let hairThrow = 1.7
    /// FOLLOW_STEP: the springs' longest integration step. FOLLOW_REST: a lean this small, or a spring this near rest, is none.
    static let followStep = 1.0 / 240, followRest = 1e-5
    /// NOD_LEAN: recruited by a nod alone, the trunk leans at most this far, radians.
    static let nodLean = 0.18
    /// NECK_SHORTEST: the neck under a chin come down over it is pressed no shorter than this share of its drawn length.
    static let neckShortest = 0.45

    /// figurePitchAngle: the lean, radians toward the viewer, at a directed `bodyPitch` and a recruited one (−1…1 each).
    public static func angle(directed: Double, recruited: Double) -> Double {
        let angle = directed * (directed >= 0 ? forward : back) + recruited * nodLean
        return max(-back, min(forward, angle))
    }

    /// FigurePitchKind: how a layer takes the lean.
    public enum Kind: String, Codable, Sendable {
        /// The head and all on it: upright on the top of the neck.
        case head
        /// The neck and what is worn on it: on the chest, its top going with the head.
        case neck
        /// The trunk, the legs and all worn on them: on the trunk's front, and below the hips on the legs' line.
        case trunk
        /// An arm and its sleeve: hanging from the shoulder, sewn to the trunk at its top.
        case arm
    }

    /// bindFigurePitch, from a layer's base role (`RigPlaybackDocument.Layer.baseRole`, `anime25DLayerBaseName`: `front
    /// hair`) and its group, as TS binds it. (Her front and back hair are put in the head's group as she loads,
    /// anime25dLayerSemantics.ts:107-114, so they are the head's by their group before their role is read.)
    public static func bind(baseRole: String, group: String?) -> Kind {
        if group == "head" { return .head }
        if baseRole == "handwear" { return .arm }
        if neckRoles.contains(baseRole) { return .neck }
        if headRoles.contains(baseRole) { return .head }
        return .trunk
    }
    /// NECK_ROLES: a collar is the chest's; only the neck's skin and what is worn on it go up under the chin with the head.
    static let neckRoles: Set<String> = ["neck", "neckwear"]
    /// HEAD_ROLES: parts of the head a package may list with the body.
    static let headRoles: Set<String> = ["hair", "front hair", "back hair", "earwear", "headwear"]

    /// FigureCarry: where the lean puts a point, p' = scale · p + (x, y).
    public struct Carry: Codable, Sendable, Equatable {
        public var scale = 1.0, x = 0.0, y = 0.0
        public init(scale: Double = 1, x: Double = 0, y: Double = 0) { self.scale = scale; self.x = x; self.y = y }
        mutating func mix(_ to: Carry, _ share: Double) { scale += (to.scale - scale) * share; x += (to.x - x) * share; y += (to.y - y) * share }
    }

    /// FigurePitchRest: a figure's measures for leaning, in canvas pixels.
    public struct Rest: Codable, Sendable {
        public var centerX, hipsY, waistY, neckBottom, chestY: Double
        /// Where the head rides: the skull's foot, level with the eyes.
        public var headY: Double
        /// Where the chin ends: what the head grows about, and above it the neck goes with the head.
        public var chinY: Double
        /// The line the arms hang from.
        public var shoulderY: Double
        /// The ankles: the legs lean from here, and below it the feet stand still.
        public var ankleY: Double
        /// The share of the lean its legs lean the other way: LEG_COUNTER standing, none floating.
        public var counter: Double
        public var torso: RigTorsoProfile
        /// The camera: its distance and the point it looks at.
        public var focal, eyeX, eyeY: Double

        /// figurePitchRest: from her skeleton's rest, her trunk's cylinder, her face (`y0`, `y1`, `cy`), her chest's
        /// height, her eyes' iris heights and her shoulder joints' heights where found, standing or floating.
        public static func of(_ rest: RigFigureSkeleton.Rest, torso: RigTorsoProfile, face: (y0: Double, y1: Double, cy: Double), chestY: Double,
                              eyes: [Double?] = [], shoulders: [Double?] = [], standing: Bool = true) -> Rest {
            let trunk = max(1, rest.hips.y - rest.neckBase.y)
            let seen = eyes.compactMap { $0 }.filter(\.isFinite)
            let eyeY = seen.isEmpty ? face.cy : seen.reduce(0, +) / Double(seen.count)
            let found = shoulders.compactMap { $0 }.filter(\.isFinite)
            let shoulderY = found.isEmpty ? rest.neckBase.y + trunk * 0.12
                : max(rest.neckBase.y, min(rest.neckBase.y + trunk * 0.3, found.reduce(0, +) / Double(found.count)))
            return Rest(centerX: rest.neckBase.x, hipsY: rest.hips.y, waistY: rest.waist.y, neckBottom: rest.neckBase.y,
                        chestY: max(shoulderY + 1, min(rest.waist.y, chestY)), headY: eyeY, chinY: face.y1, shoulderY: shoulderY,
                        ankleY: max(rest.hips.y + 1, min(rest.groundY, (rest.legL.ankle.y + rest.legR.ankle.y) / 2)),
                        counter: standing ? legCounter : 0, torso: torso, focal: trunk * cameraDistance, eyeX: rest.neckBase.x, eyeY: rest.waist.y)
        }
    }

    /// A rigid motion in the plane the figure leans in: (height above the hips, depth toward its front).
    struct Sagittal: Codable, Sendable { var hh = 1.0, hd = 0.0, dh = 0.0, dd = 1.0, h = 0.0, d = 0.0 }
    struct Tuning: Sendable { let frequency, damping: Double }
    struct Spring: Codable, Sendable { var value = 0.0, velocity = 0.0 }
    struct Hips: Codable, Sendable { var up = 0.0, forward = 0.0 }

    public let rest: Rest
    /// The lean in radians, positive toward the viewer.
    public private(set) var angle = 0.0
    public private(set) var head = Carry()
    /// What hangs from the shoulders: the arms, at the shoulders.
    public private(set) var hung = Carry()
    /// The same where the arms have got to, coming after the chest: what the hands take.
    private var late = Carry()
    private var abdomen = Sagittal(), chest = Sagittal()
    /// The chest as it would be with the lean the arms have got to.
    private var lateChest = Sagittal()
    /// The lean the hip joint, the chest and the arms have each got to, once they are loose.
    private var hipLean = Spring(), chestLean = Spring(), armLean = Spring()
    /// How far the knees have given, pixels down at the hips (KNEE_GIVE).
    private var give = Spring()
    private var dip = 0.0
    private var loose = false
    /// Of the lean, what they come after: all of it but a body's own answer to a nod, which has its spring already.
    private var asked = 0.0
    /// Of the chest's lean, the share that is such a lean and not the nod's.
    private var askedShare = 0.0
    /// How far toward the viewer the lean has the head (the skull's foot), pixels.
    private var headForward = 0.0
    private var hipAt = 0.0, chestAt = 0.0, armsAt = 0.0
    private var yawSine = 0.0, yawCosine = 1.0
    /// Where the chin is before the lean carries it: what the head grows about.
    private var chin = SIMD2<Double>(0, 0)
    /// Where the middle of the shoulder line is carried to: what the trunk grows about (TRUNK_NEARNESS).
    private var shoulders = SIMD2<Double>(0, 0)
    /// How far the legs' counter-lean has moved the hips (up, forward), and the trunk on them.
    private var hips = Hips()
    /// The arms' scale as the camera alone shows it, before they grow with the trunk.
    private var hungSeen = 1.0, lateSeen = 1.0

    public init(_ rest: Rest) { self.rest = rest }

    public var active: Bool { angle != 0 || hipAt != 0 || chestAt != 0 || armsAt != 0 || dip != 0 }

    /// A lean taken in turn is under way or held (not one a nod alone recruits): what hangs free on the figure is thrown by it.
    public var thrown: Bool { asked != 0 || hipLean.value != 0 || chestLean.value != 0 || armLean.value != 0 || give.value != 0 }

    /// How far across the picture such a lean has the hips: what a skirt's hem trails behind (standing).
    public var hipsAcross: Double { asked == 0 ? 0 : (rest.ankleY - rest.hipsY) * sin(-asked * rest.counter) * yawSine }

    /// How far such a lean has the hips down, pixels: what a skirt's hem is left up over, then falls after (standing).
    public var hipsDown: Double {
        if asked == 0 && dip == 0 { return 0 }
        return (rest.ankleY - rest.hipsY) * (1 - cos(asked * rest.counter)) + dip
    }

    /// How far toward the viewer such a lean has the head, pixels: what an earring swings behind (earwearPhysics).
    public var headAhead: Double { headForward * askedShare }

    /// Lets the trunk, the chest and the arms come after the lean last asked: once each step of the physics. Not
    /// `dynamic`, they are held where it is asked. `turning`: how fast her hips come round in a directed turn
    /// (`RigFigureTurn.hipsSpeed`), radians a second, which the knees give under too.
    public mutating func follow(_ dt: Double, dynamic: Bool, turning: Double = 0) {
        // (An endless step, which TS would never finish, is held as no step is.)
        if !dynamic || !(dt > 0) || !dt.isFinite || !loose {
            hipLean = Spring(value: asked); chestLean = Spring(value: asked); armLean = Spring(value: asked)
            give = Spring()
            loose = dynamic && dt > 0 && dt.isFinite
            return
        }
        let steps = ceil(dt / Self.followStep - 1e-9), h = dt / steps
        // (A floating figure has no weight on its legs to give under.)
        let deepest = rest.counter > 0 ? (rest.ankleY - rest.hipsY) * Self.kneeGive : 0
        for _ in 0..<Int(steps) {
            Self.chase(&hipLean, asked, Self.hipFollow, h)
            Self.chase(&chestLean, hipLean.value, Self.chestFollow, h)
            Self.chase(&armLean, chestLean.value, Self.armFollow, h)
            Self.chase(&give, deepest * min(1, abs(hipLean.velocity) / Self.kneeGiveSpeed + Self.turnGive * abs(turning) / Self.turnGiveSpeed), Self.kneeFollow, h)
        }
        let still = { (s: Spring) in abs(s.value) < Self.followRest && abs(s.velocity) < Self.followRest }
        if asked == 0 && still(hipLean) && still(chestLean) && still(armLean) && still(give) {
            hipLean = Spring(); chestLean = Spring(); armLean = Spring(); give = Spring()
        }
    }

    /// Poses the lean: `angle` radians toward the viewer, the figure turned by the torso's yaw, its head riding the
    /// chest bone where the sway has it. `own`: of that angle, the body's own answer to a nod, taken by the whole trunk.
    public mutating func step(_ angle: Double, yawSine: Double, yawCosine: Double, chest bone: RigFigureSkeleton.Bone, own: Double = 0) {
        let angle = angle.isFinite ? angle : 0, own = own.isFinite ? own : 0
        let hipAt = loose ? hipLean.value + own : angle
        let chestAt = loose ? chestLean.value + own : angle
        let armsAt = loose ? armLean.value + own : angle
        let dip = loose ? max(0, give.value) : 0
        if angle == 0 && hipAt == 0 && chestAt == 0 && armsAt == 0 && dip == 0 && !active { return }
        self.angle = angle
        self.dip = dip
        // (By their sizes, not as a quotient of the lean: that would jump from all to none as a nod against the lean took the chest through upright.)
        let taken = abs(chestAt - own)
        askedShare = taken > 0 ? taken / (taken + abs(own)) : 0
        // (A lean dying away never quite reaches nothing: past where it could be seen, there is none to come after.)
        asked = abs(angle - own) < Self.followRest ? 0 : angle - own
        self.hipAt = hipAt; self.chestAt = chestAt; self.armsAt = armsAt
        self.yawSine = yawSine; self.yawCosine = yawCosine
        // The legs take the lean as it is asked; the trunk turns at the hips, and the chest on about the waist, by what each has got to.
        let counter = -angle * rest.counter, leg = rest.ankleY - rest.hipsY
        hips.forward = leg * sin(counter)
        hips.up = -leg * (1 - cos(counter)) - dip
        let hip = hipAt * Self.hipShare
        abdomen = Sagittal(hh: cos(hip), hd: -sin(hip), dh: sin(hip), dd: cos(hip), h: 0, d: 0)
        chest = turnChest(chestAt - chestAt * Self.hipShare)
        lateChest = turnChest(armsAt - armsAt * Self.hipShare)
        // The head, upright on the skull's foot, which the chest carries: it goes where that goes (seen level) and,
        // nearer, grows about its chin, where it sits on the neck.
        let skull = onChest(rest.hipsY - rest.headY, 0, chest)
        headForward = skull.forward
        head = carryOf(skull.up, skull.forward, eyeY: rest.headY)
        chin = SIMD2(bone.a * rest.centerX + bone.c * rest.chinY + bone.tx, bone.b * rest.centerX + bone.d * rest.chinY + bone.ty)
        let grown = self.grown(head.scale, skull, Self.headNearness)
        let atX = head.scale * chin.x + head.x, atY = head.scale * chin.y + head.y
        head.x = atX + (head.x - atX) * grown
        head.y = atY + (head.y - atY) * grown
        head.scale *= grown
        let line = onTrunk(rest.shoulderY, front(rest.centerX, rest.shoulderY))
        let middle = carryOf(line.up, line.forward)
        // (Where the sway has it, like the head's own point: grown about where it was drawn, a swayed trunk would slide under its head.)
        shoulders = SIMD2(middle.scale * (bone.a * rest.centerX + bone.c * rest.shoulderY + bone.tx) + middle.x,
                          middle.scale * (bone.b * rest.centerX + bone.d * rest.shoulderY + bone.ty) + middle.y)
        let shoulderDepth = front(rest.centerX, rest.chestY) * Self.shoulderDepth
        let shoulder = onChest(rest.hipsY - rest.shoulderY, shoulderDepth, chest)
        hung = carryOf(shoulder.up, shoulder.forward)
        hungSeen = hung.scale
        hung = grow(hung, shoulder)
        let lateShoulder = onChest(rest.hipsY - rest.shoulderY, shoulderDepth, lateChest)
        late = carryOf(lateShoulder.up, lateShoulder.forward)
        lateSeen = late.scale
        late = grow(late, lateShoulder)
    }

    /// The chest turned on about the waist by `waist` radians, then going with the abdomen.
    private func turnChest(_ waist: Double) -> Sagittal {
        let a = abdomen, c = cos(waist), s = sin(waist), at = rest.hipsY - rest.waistY
        let th = at * (1 - c), td = -s * at
        return Sagittal(hh: a.hh * c + a.hd * s, hd: -a.hh * s + a.hd * c, dh: a.dh * c + a.dd * s, dd: -a.dh * s + a.dd * c,
                        h: a.hh * th + a.hd * td, d: a.dh * th + a.dd * td)
    }

    /// The trunk's front at a rest point: how far it stands out from the spine.
    private func front(_ x: Double, _ y: Double) -> Double {
        let torso = rest.torso, across = (x - torso.centerX) / max(1, torso.radiusX)
        return sqrt(max(0, 1 - min(1, across * across))) * torso.radiusZ * Self.frontDepth
            * RigTorso.figureFrontDepth(torso, restY: y, neckBottom: rest.neckBottom, chestY: rest.chestY)
    }

    /// How far a point is moved (`up`, `forward`), and of `forward` what the legs under it gave it (`stood`; the rest is
    /// its lean out over them): TS's `moved` and `stood`, which it keeps between its calls, handed on here instead.
    struct Travel: Sendable { var up, forward, stood: Double }

    /// How far the chest (`k`: as it is, or as the arms have it) moves a point on it, at height `h` over the hips and depth `d`.
    private func onChest(_ h: Double, _ d: Double, _ k: Sagittal) -> Travel {
        Travel(up: k.hh * h + k.hd * d + k.h - h + hips.up, forward: k.dh * h + k.dd * d + k.d - d + hips.forward, stood: hips.forward)
    }

    /// How far a point drawn at height `y`, `d` out from the spine, is moved: by the trunk's bones over the hips, and
    /// by the legs under it (all of that at the hips and above, less down the leg, none below the ankle).
    private func onTrunk(_ y: Double, _ d: Double) -> Travel {
        let h = rest.hipsY - y
        let legs = max(0, min(1, (rest.ankleY - y) / (rest.ankleY - rest.hipsY)))
        let belowWaist = Self.across(y, rest.waistY, max(1, (rest.waistY - rest.neckBottom) * Self.jointBlend))
        let belowHips = Self.across(y, rest.hipsY, max(1, (rest.hipsY - rest.waistY) * Self.jointBlend))
        let onChest = 1 - belowWaist, onAbdomen = belowWaist * (1 - belowHips)
        let k = chest, a = abdomen, stood = hips.forward * legs
        return Travel(up: onChest * (k.hh * h + k.hd * d + k.h - h) + onAbdomen * (a.hh * h + a.hd * d - h) + hips.up * legs,
                      forward: onChest * (k.dh * h + k.dd * d + k.d - d) + onAbdomen * (a.dh * h + a.dd * d - d) + stood, stood: stood)
    }

    /// How much more than the camera's `scale` a part gone as far as `travel` grows to show its lean `times` over: the
    /// lean out over the legs (its `forward` less what they `stood` it).
    private func grown(_ scale: Double, _ travel: Travel, _ times: Double) -> Double {
        let out = rest.focal / max(rest.focal * 0.25, rest.focal - (travel.forward - travel.stood) * yawCosine)
        return (scale + (times - 1) * (out - 1)) / scale
    }

    /// Where the trunk's bones and the camera put its front at a rest point, grown as it nears (TRUNK_NEARNESS), and
    /// how far that point went.
    private func onFront(_ x: Double, _ y: Double) -> (Carry, Travel) {
        let travel = onTrunk(y, front(x, y))
        return (grow(carryOf(travel.up, travel.forward), travel), travel)
    }

    /// Grows a carry of the trunk (of a point gone as far as `travel`) about the carried middle of the shoulder line.
    private func grow(_ c: Carry, _ travel: Travel) -> Carry {
        let grown = self.grown(c.scale, travel, Self.trunkNearness)
        return Carry(scale: c.scale * grown, x: c.x * grown + shoulders.x * (1 - grown), y: c.y * grown + shoulders.y * (1 - grown))
    }

    /// A point moved `up` and `forward` in the figure's own plane, as the camera (level with `eyeY`) then sees it.
    private func carryOf(_ up: Double, _ forward: Double, eyeY: Double? = nil) -> Carry {
        let scale = rest.focal / max(rest.focal * 0.25, rest.focal - forward * yawCosine)
        return Carry(scale: scale, x: rest.eyeX * (1 - scale) + forward * yawSine * scale, y: (eyeY ?? rest.eyeY) * (1 - scale) - up * scale)
    }

    /// carryAt: where the lean puts what was drawn at (`x`, `y`) of a layer bound as `kind`.
    public func carry(_ kind: Kind, _ x: Double, _ y: Double) -> Carry {
        if kind == .head { return head }
        let (first, travel) = onFront(x, y)
        var out = first
        switch kind {
        case .neck:
            // Under the chin the neck is the head's; at its foot the chest's. How far the chin comes down on that foot,
            // in this column, against how short the neck may be pressed (NECK_SHORTEST).
            let foot = onFront(x, rest.neckBottom).0
            let pressed = (head.scale * rest.chinY + head.y) - rest.chinY - ((foot.scale * rest.neckBottom + foot.y) - rest.neckBottom)
            let most = (1 - Self.neckShortest) * max(1, rest.neckBottom - rest.chinY)
            let share = pressed > most ? most / pressed : 1
            out.mix(head, share * RigShell.smooth((rest.neckBottom - y) / max(1, rest.neckBottom - rest.chinY)))
        case .arm:
            // It drops and grows with its shoulder but stays beside the trunk at every height; down its length it comes
            // after its shoulder (ARM_FOLLOW): the hand, by the hips, is last into a lean.
            let after = RigShell.smooth((y - rest.chestY) / max(1, rest.hipsY - rest.chestY))
            let seen = hungSeen + (lateSeen - hungSeen) * after
            var hung = Carry(scale: self.hung.scale + (late.scale - self.hung.scale) * after, x: 0, y: self.hung.y + (late.y - self.hung.y) * after)
            // (Across, the trunk's travel at this height as the arm's own camera scale shows it, then grown as the arm is.)
            let grown = hung.scale / seen
            hung.x = (rest.eyeX * (1 - seen) + travel.forward * yawSine * seen) * grown + shoulders.x * (1 - grown)
            out.mix(hung, RigShell.smooth((y - rest.shoulderY) / max(1, rest.chestY - rest.shoulderY)))
        case .head, .trunk: break
        }
        return out
    }

    /// headTravel: a point of the head as carried, put back where it would be had the head moved as far and not grown
    /// (what swings from the head is thrown by how it travels, not by its showing larger), then on by HAIR_THROW for a
    /// lean taken in turn.
    public func headTravel(_ point: SIMD2<Double>) -> SIMD2<Double> {
        var p = point
        let (scale, x, y) = (head.scale, head.x, head.y)
        if scale != 1 {
            let grown = (scale - 1) / scale
            p.x -= grown * (p.x - x - scale * chin.x)
            p.y -= grown * (p.y - y - scale * chin.y)
        }
        let more = (Self.hairThrow - 1) * askedShare
        if more > 0 {
            p.x += more * (scale * chin.x + x - chin.x)
            p.y += more * (scale * chin.y + y - chin.y)
        }
        return p
    }

    /// carryPoint: moves a point done with everything else, drawn at (`restX`, `restY`).
    public func carryPoint(_ point: SIMD2<Double>, _ kind: Kind, restX: Double, restY: Double) -> SIMD2<Double> {
        let c = carry(kind, restX, restY)
        return SIMD2(c.scale * point.x + c.x, c.scale * point.y + c.y)
    }

    /// carryAffine: the same for a layer carried whole (column-major 3×3), as drawn at its middle.
    public func carryAffine(_ m: inout [Float], _ kind: Kind, restX: Double, restY: Double) {
        let c = carry(kind, restX, restY)
        m[0] = Float(Double(m[0]) * c.scale); m[1] = Float(Double(m[1]) * c.scale)
        m[3] = Float(Double(m[3]) * c.scale); m[4] = Float(Double(m[4]) * c.scale)
        m[6] = Float(Double(m[6]) * c.scale + c.x)
        m[7] = Float(Double(m[7]) * c.scale + c.y)
    }

    /// One step of a damped spring toward `goal`.
    static func chase(_ spring: inout Spring, _ goal: Double, _ tuning: Tuning, _ h: Double) {
        let omega = 2 * Double.pi * tuning.frequency
        spring.velocity += (-omega * omega * (spring.value - goal) - 2 * tuning.damping * omega * spring.velocity) * h
        spring.value += spring.velocity * h
    }

    static func across(_ y: Double, _ at: Double, _ band: Double) -> Double { RigShell.smooth((y - (at - band)) / max(1e-6, 2 * band)) }
}

/// figureTurn.ts: a standing figure's directed turn, taken in turn. Its chest and shoulders lead, the hips come round
/// on the legs after them, the arms after the shoulders, and a skirt's hem last, past where its hips stopped, and back;
/// each on a soft spring after what carries it. The turn a figure makes of itself, with its sway, goes round whole.
public struct RigFigureTurn: Codable, Sendable {
    static let hipsFollow = RigFigurePitch.Tuning(frequency: 2, damping: 0.5)
    static let armsFollow = RigFigurePitch.Tuning(frequency: 1.35, damping: 0.36)
    static let hemFollow = RigFigurePitch.Tuning(frequency: 1.45, damping: 0.3)
    static let followStep = 1.0 / 240, followRest = 1e-5
    /// HEM_BELOW: a skirt's hem is this share of the legs' length below the hips.
    static let hemBelow = 0.3

    /// Where the chest is at its fullest, the hips, and how long the legs are: canvas y.
    public let chestY, hipsY, legSpan: Double
    private var hips = RigFigurePitch.Spring(), arms = RigFigurePitch.Spring(), hem = RigFigurePitch.Spring()
    private var asked = 0.0
    private var loose = false
    /// How far behind the chest's turn the hips, the hands and a hem at HEM_BELOW are this frame, radians.
    private var hipsLag = 0.0, armsLag = 0.0, hemLag = 0.0

    public init(chestY: Double, hipsY: Double, legSpan: Double) { self.chestY = chestY; self.hipsY = hipsY; self.legSpan = legSpan }

    /// Some part of it is not where the chest's turn has it.
    public var active: Bool { hipsLag != 0 || armsLag != 0 || hemLag != 0 }

    /// How fast the hips are coming round, radians a second: the knees give under them (`RigFigurePitch.follow`).
    public var hipsSpeed: Double { loose ? hips.velocity : 0 }

    /// Poses it for a directed turn of `asked` radians (the chest's, which leads).
    public mutating func step(_ asked: Double) {
        self.asked = asked.isFinite && abs(asked) >= Self.followRest ? asked : 0
        hipsLag = loose ? hips.value - self.asked : 0
        armsLag = loose ? arms.value - self.asked : 0
        hemLag = loose ? hem.value - self.asked : 0
    }

    /// Lets the hips, the arms and the hem come after the turn last asked: once each step of the physics. Not
    /// `dynamic`, they are held where it is asked.
    public mutating func follow(_ dt: Double, dynamic: Bool) {
        // (An endless step, which TS would never finish, is held as no step is.)
        if !dynamic || !(dt > 0) || !dt.isFinite || !loose {
            hips = .init(value: asked); arms = .init(value: asked); hem = .init(value: asked)
            loose = dynamic && dt > 0 && dt.isFinite
            return
        }
        let steps = ceil(dt / Self.followStep - 1e-9), h = dt / steps
        for _ in 0..<Int(steps) {
            RigFigurePitch.chase(&hips, asked, Self.hipsFollow, h)
            RigFigurePitch.chase(&arms, asked, Self.armsFollow, h)
            RigFigurePitch.chase(&hem, hips.value, Self.hemFollow, h)
        }
        if [hips, arms, hem].allSatisfy({ abs($0.value - asked) < Self.followRest && abs($0.velocity) < Self.followRest }) {
            hips = .init(value: asked); arms = .init(value: asked); hem = .init(value: asked)
        }
    }

    /// How far behind the chest's turn a point of the trunk drawn at height `restY` is, radians: none down to the
    /// chest, the hips' by the hips, and on toward the hem's below them.
    public func trunkLag(_ restY: Double) -> Double {
        if restY <= chestY { return 0 }
        if restY <= hipsY { return hipsLag * RigShell.smooth((restY - chestY) / max(1, hipsY - chestY)) }
        return hipsLag + (hemLag - hipsLag) * RigShell.smooth((restY - hipsY) / max(1, legSpan * Self.hemBelow))
    }

    /// The same for a leg or a shoe, which stands under the hips.
    public var legLag: Double { hipsLag }

    /// The same for a point of an arm: none at the shoulder (`shoulderY`), the arms' by the hand, hanging by the hips.
    public func armLag(_ restY: Double, shoulderY: Double) -> Double {
        armsLag * RigShell.smooth((restY - shoulderY) / max(1, hipsY - shoulderY))
    }
}

extension RigTorso.Rotation {
    init(active: Bool, yawSine: Double, yawCosine: Double) { self.active = active; self.yawSine = yawSine; self.yawCosine = yawCosine }

    /// laggedTurn: this rotation `lag` radians further round (to the second order: a lag is a fraction of a radian).
    public func lagged(_ lag: Double) -> RigTorso.Rotation {
        let sine = lag - lag * lag * lag / 6, cosine = 1 - lag * lag / 2
        return .init(active: true, yawSine: yawSine * cosine + yawCosine * sine, yawCosine: yawCosine * cosine - yawSine * sine)
    }

    /// Lagged when there is a lag, else as it is (torsoTurn.ts:44: `lag === 0 ? rotation : laggedTurn(…)`). Not for
    /// torsoTurn.ts:64, which lags whenever her turn is active, by nothing too, and so has the rotation active.
    public func behind(_ lag: Double) -> RigTorso.Rotation { lag == 0 ? self : lagged(lag) }
}
