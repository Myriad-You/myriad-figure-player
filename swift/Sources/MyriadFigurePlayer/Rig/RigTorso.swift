import Foundation

public struct RigTorsoProfile: Codable, Sendable {
    public var enabled: Bool
    public var blend, centerX, radiusX, radiusZ: Double
    public var yawFollowScale: Double?
    /// types.ts:177 (a50933b8a): how far out toward the front the neck stands, as a share of the depth there (1 absent: on
    /// the front). Set only for a standing figure's trunk (RigTorso.figureProfile); set, it also makes the trunk a
    /// figure's, whose cylinder falls away at its edge by `RigTorso.figureRound` rather than as a circle.
    public var neckDepth: Double? = nil
    public func validate(canvasWidth: Double) throws {
        let fields = [(blend, 0.0, 1.0), (centerX, 0, canvasWidth), (radiusX, 1, canvasWidth), (radiusZ, 1, canvasWidth)]
        guard fields.allSatisfy({ $0.0.isFinite && $0.0 >= $0.1 && $0.0 <= $0.2 }), yawFollowScale.map({ $0.isFinite && $0 >= 0 && $0 <= 1 }) ?? true,
              // (types.ts:623: a neck stands no further out than the front, nor behind the axis.)
              neckDepth.map({ $0.isFinite && $0 >= 0 && $0 <= 1 }) ?? true else { throw FigureError.invalid(String(localized: "rigAsset.error.torsoSurface", defaultValue: "躯干曲面参数无效")) }
    }
}

/// Native torsoDeformation.ts kernels. Rotation state carries velocity when its target changes.
public enum RigTorso {
    public enum Mode: String, Codable, Sendable { case full, collar, sleeve, neck }
    /// torsoDeformation.ts HEAD_YAW_SHARE: the torso follows this share of the head's turn (exported in aa341cc52).
    public static let headYawShare = 0.45
    /// FIGURE_BODY_YAW, FIGURE_LOOK_SHARE, FIGURE_MAX_YAW (torsoDeformation.ts:21–23; 1196e1684, 373980dce): at its rig's
    /// full range (`body` = ±1) a standing figure is turned about 20° toward the leg it goes over, legs and all, rather than
    /// sliding sideways. A look carries its torso round by a share of a bust's follow: its whole cylinder shows the turn,
    /// where a bust's shows a quarter of it.
    public static let figureBodyYaw = 0.35, figureLookShare = 0.2, figureMaxYaw = 0.45
    /// FIGURE_TORSO_DEPTH, FIGURE_NECK_DEPTH, FIGURE_BODY_EDGE, FIGURE_BODY_EDGE_FADE (torsoDeformation.ts:41–45): a
    /// standing figure's trunk, as a drawn turn shows it: the front of the chest and skirt travels across while the head,
    /// the arms and the legs hold near the turn's axis. Its cylinder is this deep for its half-width; the neck stands this
    /// share of the way out to the chest's front; a sleeve lies over the body out to this many half-widths, letting go over
    /// the last share of it.
    static let figureTorsoDepth = 0.75, figureNeckDepth = 0.25, figureBodyEdge = 1.25, figureBodyEdgeFade = 0.3
    public struct Rotation: Codable, Sendable {
        public let active: Bool
        public let yawCosine, yawSine: Double
        public init(yaw: Double) { active = abs(yaw) > 1e-7; yawCosine = cos(yaw); yawSine = sin(yaw) }
    }
    public struct YawState: Codable, Sendable {
        public private(set) var value = 0.0, velocity = 0.0
        public init() {}
        /// stepAnime25DTorsoShellRotation; `figure` (bodyShare FIGURE_BODY_YAW, 1196e1684/373980dce): a standing figure
        /// turns with its sway, a look carrying its torso round by FIGURE_LOOK_SHARE of a bust's follow, its automatic
        /// turn within FIGURE_MAX_YAW.
        public mutating func step(angleX: Double, body: Double, deltaSeconds: Double, yawFollowScale: Double = 1, directedTurn: Double = 0, directedShare: Double = 0, figure: Bool = false) -> Rotation {
            let follow = yawFollowScale.isFinite ? RigShell.clamp(yawFollowScale) : 1
            let share = directedShare.isFinite ? RigShell.clamp(directedShare) : 0
            let raw = angleX * RigTorso.headYawShare * follow * (figure ? RigTorso.figureLookShare : 1) + body * (figure ? RigTorso.figureBodyYaw : 0.1)
            let target = figure ? max(-RigTorso.figureMaxYaw,min(RigTorso.figureMaxYaw,raw)) : raw
            if deltaSeconds.isFinite, deltaSeconds > 0, target.isFinite {
                let displacement = value - target, coefficient = velocity + 12 * displacement, decay = exp(-12 * deltaSeconds)
                value = target + (displacement + coefficient * deltaSeconds) * decay
                velocity = (velocity - 12 * coefficient * deltaSeconds) * decay
            }
            return Rotation(yaw: value * (1 - share) + RigShell.clamp(directedTurn.isFinite ? directedTurn : 0,-1,1) * RigTorso.headYawShare)
        }
    }
    public struct ChestShape: Codable, Sendable {
        public var centerX, centerY, radiusX, radiusY, scale: Double
        public let field: RigChestPhysics.SpatialField
        public static func resolve(_ profile: RigChestProfile, field explicit: RigChestPhysics.SpatialField? = nil) -> Self? {
            guard profile.enabled else { return nil }
            let visible = RigShell.smooth(RigShell.clamp(profile.visibleScale))
            let garment = 0.4 + (1 - 0.4) * sqrt(RigShell.clamp(profile.garmentMotionScale))
            let scale = visible * garment
            guard scale > 1e-6 else { return nil }
            return Self(centerX: profile.centerX, centerY: profile.centerY, radiusX: max(1, profile.radiusX), radiusY: max(1, profile.radiusY), scale: scale, field: explicit ?? RigChestPhysics.spatialField(profile))
        }
    }
    public static func mode(group: String, role: String) -> Mode? {
        guard group == "body" else { return nil }
        switch role {
        case "neck": return .neck
        case "collar-front", "collar-back": return .collar
        case "topwear", "bottomwear": return .full
        case "handwear": return .sleeve
        default: return nil
        }
    }
    public static func yawFollow(_ profile: RigTorsoProfile, bodyYaw: Double) -> Double {
        let authored = profile.yawFollowScale ?? 1
        return RigShell.clamp(authored.isFinite ? authored : 1) * RigShell.clamp(bodyYaw.isFinite ? bodyYaw : 1)
    }
    public static let sleeveTransmission = 0.85
    public static func sleeveAnchor(_ x: Double, profile: RigTorsoProfile) -> Double {
        let radius = max(1, profile.radiusX)
        return profile.centerX + RigShell.clamp((x - profile.centerX) / radius, -0.8, 0.8) * radius
    }
    public static func offsetX(_ x: Double, profile: RigTorsoProfile, rotation: Rotation, blend: Double, depthScale: Double = 1) -> Double {
        offset(SIMD2(x, 0), profile: profile, rotation: rotation, blend: blend, chest: nil, skinWeight: 1, volumeScale: 1, depthScale: depthScale)
    }
    /// figureFrontDepth (torsoDeformation.ts:207, 37fdfc310): how far out a standing figure's front stands at `restY`,
    /// as a share of its trunk's depth: at the neck's foot only as far as the neck (neckDepth), so the neck, the choker
    /// on it and the collar round it turn together; down to the chest's middle the whole depth. 1 for a bust.
    public static func figureFrontDepth(_ profile: RigTorsoProfile, restY: Double, neckBottom: Double, chestY: Double) -> Double {
        guard let neck = profile.neckDepth else { return 1 }
        return neck + (1 - neck) * RigShell.smooth((restY - neckBottom) / max(1, chestY - neckBottom))
    }
    /// addTorsoShellShare (torsoDeformation.ts:224, d834dc22a): moves a point `share` of the way the torso's cylinder takes
    /// it, as a standing figure's (its front standing out by figureFrontDepth); returns the share. For a part turned by its
    /// key that gives way to the cylinder where it meets the torso.
    static func addShellShare(_ point: inout SIMD2<Double>, share: Double, frame f: RigSecondaryDeformation.Frame, restY: Double) -> Double {
        if share <= 0 { return 0 }
        let x = point.x, y = point.y
        let moved = project(point, profile: f.torsoProfile, rotation: f.torsoShellRotation, blend: f.torsoShellBlend, chest: nil, skinWeight: 1, volumeScale: f.chestVolumeScale,
                            depthScale: figureFrontDepth(f.torsoProfile, restY: restY, neckBottom: f.neckBottom, chestY: f.chestRegionCenterY))
        point.x = x + (moved.x - x) * share
        point.y = y + (moved.y - y) * share
        return share
    }
    /// figureShellProfile (torsoDeformation.ts:183): a standing figure's trunk FIGURE_TORSO_DEPTH deep, its neck near the axis.
    public static func figureProfile(_ profile: RigTorsoProfile) -> RigTorsoProfile {
        var torso = profile; torso.radiusZ = profile.radiusX * figureTorsoDepth; torso.neckDepth = figureNeckDepth; return torso
    }
    /// anime25DTorsoNeckOffsetX (`:189`): how far the turn carries the neck, and the head on it, across.
    /// Since 37fdfc310 the neck's depth scales the cylinder's depth only, as figureFrontDepth does at the neck's foot.
    public static func neckOffsetX(_ x: Double, profile: RigTorsoProfile, rotation: Rotation, blend: Double) -> Double {
        offsetX(x, profile: profile, rotation: rotation, blend: blend, depthScale: profile.neckDepth ?? 1)
    }
    /// FIGURE_SLEEVE_BEHIND (torsoDeformation.ts:241): a sleeve drawn behind the body's clothing gives up the body's surface for its
    /// own column over this much of the turn's sine.
    static let figureSleeveBehind = 0.12
    /// figureSleeveOffsetX (torsoDeformation.ts:254): a standing figure's sleeve, horizontally: clear of the body it is the
    /// arm's own column going round with its shoulder (`column`, how far that takes this point: RigFigureColumns). Over the
    /// body it lies on the cylinder like the garment under it, so their seam holds and nothing never drawn shows at its
    /// inner edge. But drawn behind the body's clothing (`behindAt`: the middle of such an arm, which says the side it is
    /// on), it does so only on the side turned toward the viewer, where the body's front draws away from it: on the far side
    /// the front comes over it, and held to that the sleeve would be squeezed to half its width instead of going behind.
    public static func figureSleeveOffsetX(_ restX: Double, column: Double, profile: RigTorsoProfile, rotation: Rotation, blend: Double, depthScale: Double = 1, behindAt: Double? = nil) -> Double {
        let out = abs(restX - profile.centerX) / max(1, profile.radiusX)
        let clear = RigShell.clamp((out - (figureBodyEdge - figureBodyEdgeFade)) / figureBodyEdgeFade)
        // (The whole arm by the side it is on, not each point by its own: a sleeve reaching across the middle would be torn
        // there. And eased in with the turn, so nothing snaps as the figure turns through the front.)
        let behind = behindAt.map { RigShell.smooth(jsSign($0 - profile.centerX) * rotation.yawSine / figureSleeveBehind) } ?? 0
        let own = max(clear, behind)
        if own >= 1 { return column }
        let onBody = offsetX(restX, profile: profile, rotation: rotation, blend: blend, depthScale: depthScale)
        return onBody + (column - onBody) * own
    }
    /// Math.sign: −1, 0 or 1 (and NaN for NaN).
    static func jsSign(_ x: Double) -> Double { x > 0 ? 1 : x < 0 ? -1 : x }
    public static func project(_ point: SIMD2<Double>, profile: RigTorsoProfile, rotation: Rotation, blend: Double, chest: ChestShape? = nil, skinWeight: Double = 1, volumeScale: Double = 1, depthScale: Double = 1) -> SIMD2<Double> {
        SIMD2(point.x + offset(point, profile: profile, rotation: rotation, blend: blend, chest: chest, skinWeight: skinWeight, volumeScale: volumeScale, depthScale: depthScale), point.y)
    }
    /// A standing figure's cylinder falls away to its edge no steeper than it does at `figureEdgeFrom` of its half-width,
    /// and on at that slope a little past the edge. A circle's side is upright at its edge: turned the full way of a
    /// figure's turn, the clothing drawn there on the far side would be carried across faster than it is wide, and fold
    /// over itself (figureRound, torsoDeformation.ts:381).
    static let figureEdgeFrom = 0.86
    static func figureRound(_ across: Double) -> Double {
        let height = (1 - figureEdgeFrom * figureEdgeFrom).squareRoot()
        if across <= figureEdgeFrom { return (1 - across * across).squareRoot() }
        return max(0, height - (across - figureEdgeFrom) * (figureEdgeFrom / height))
    }
    private static func offset(_ point: SIMD2<Double>, profile p: RigTorsoProfile, rotation r: Rotation, blend: Double, chest: ChestShape?, skinWeight: Double, volumeScale: Double, depthScale: Double = 1) -> Double {
        guard p.enabled, blend > 0, r.active else { return 0 }
        let x = point.x - p.centerX, normalized = x / p.radiusX
        var z = (p.neckDepth == nil ? sqrt(max(0, 1 - min(1, normalized * normalized))) : figureRound(abs(normalized))) * p.radiusZ * depthScale, silhouette = 0.0
        if let chest {
            let nx = (point.x - chest.centerX) / chest.radiusX, ny = (point.y - chest.centerY) / chest.radiusY
            let distance = max(abs(nx), abs(ny))
            if distance < 1.5 {
                let direction = RigShell.clamp(r.yawSine * 4, -1, 1), side = nx < 0 ? -1.0 : 1.0
                let sideDirection = side * direction, fade = RigShell.smooth((1.5 - distance) / 0.28)
                let paired = RigChestPhysics.deformationWeight(chest.field, x: nx, y: ny, skinWeight: skinWeight) * fade
                let gain = 1 + chest.field.nearDepthGain * max(0, sideDirection) + chest.field.farDepthGain * max(0, -sideDirection)
                z += p.radiusZ * chest.field.depthRatio * chest.scale * RigShell.clamp(volumeScale, 0.9, 1.1) * paired * gain
                let edge = RigShell.smooth((abs(normalized) - 0.2) / 0.5) * RigShell.smooth((1.18 - abs(normalized)) / 0.35)
                silhouette = side * p.radiusX * chest.field.silhouetteRatio * chest.scale * paired * fade * max(0, sideDirection) * edge
            }
        }
        return (turnedX(x, z: z, profile: p, rotation: r) + silhouette) * blend
    }
    /// turnedX (torsoDeformation.ts:388): how far across a point `x` from the turn's axis and `z` out toward the viewer
    /// shows once turned.
    static func turnedX(_ x: Double, z: Double, profile p: RigTorsoProfile, rotation r: Rotation) -> Double {
        let rotatedX = x * r.yawCosine + z * r.yawSine, rotatedZ = -x * r.yawSine + z * r.yawCosine
        let focal = max(1, p.radiusZ * 6), rotatedScale = focal / max(1, focal - rotatedZ * 0.5), restScale = focal / max(1, focal - z * 0.5)
        return rotatedX * rotatedScale - x * restScale
    }
    /// anime25DTurnedScale (`:398`): how much larger (or smaller) what is `x` from the turn's axis shows once turned, for
    /// being nearer (or further).
    public static func turnedScale(_ x: Double, profile p: RigTorsoProfile, rotation r: Rotation) -> Double {
        guard p.enabled, r.active else { return 1 }
        let focal = max(1, p.radiusZ * 6)
        return focal / max(1, focal + x * r.yawSine * 0.5)
    }
    /// anime25DTurnedOffsetX (`:408`): the same for what is not on the torso's cylinder but turns about its axis with it
    /// (a limb's column, RigFigureColumns): `x` from the axis, standing `z` out toward the viewer.
    public static func turnedOffsetX(_ x: Double, z: Double, profile p: RigTorsoProfile, rotation r: Rotation, blend: Double) -> Double {
        guard p.enabled, blend > 0, r.active else { return 0 }
        return turnedX(x, z: z, profile: p, rotation: r) * blend
    }
}
