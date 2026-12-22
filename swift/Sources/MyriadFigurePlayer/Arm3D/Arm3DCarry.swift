import Foundation

/// A piece worn on an arm (`mount` handwear, docs/format.md §5.3.7) while that arm is a modelled one (arm3dCarry.ts): flat,
/// as it is drawn, it goes with the bone of the arm it lies nearest where the portrait's arm hangs.
extension Arm3D {
    /// A bone by its two ends, as places among the arm's points (`point`).
    struct Bone: Equatable, Sendable {
        var a: Int, b: Int
        /// Whether it is the upper arm: what is worn there goes under a forearm folded up in front of it.
        var onUpperArm: Bool { a == 0 }
    }

    /// The upper arm, the forearm, the palm (to the middle finger's root), then each finger's bones from its root.
    private static let bones: [Bone] = [Bone(a: 0, b: 1), Bone(a: 1, b: 2), Bone(a: 2, b: 3 + 9)]
        + [1, 5, 9, 13, 17].flatMap { root in (0..<3).map { Bone(a: 3 + root + $0, b: 4 + root + $0) } }

    /// Seen end on, a bone is all but a point: what is worn on it is drawn no shorter along it than this, of its length
    /// hanging.
    private static let shortest = 0.35

    /// `handAlong`: the hand at `pose` from its wrist, turned in the picture as its forearm is to lie along `along`'s, and
    /// put there.
    private static func handAlong(_ pose: Pose, _ along: Pose) -> [V3] {
        let turn = atan2(along.w.y - along.e.y, along.w.x - along.e.x) - atan2(pose.w.y - pose.e.y, pose.w.x - pose.e.x)
        return pose.hand.map { add(along.w, spin(sub($0, pose.w), turn)) }
    }

    /// Whether a model is a bust's: its arm hangs out of the picture, its hand undrawn.
    private static func isBust(_ shape: Shape) -> Bool { shape.restHand == nil && shape.restFore == nil }

    /// `arm3DWornOn`: the arm as the portrait hangs it, which what it wears is drawn on. A bust's motion keeps its hand as
    /// the gesture is drawn, up over the forearm, out of the picture: for what is worn it is turned down with that.
    static func wornOn(_ motion: Motion, _ shape: Shape) -> Pose {
        var hung = motion.keyPose(0, shape.rest.s)
        if isBust(shape) { hung.hand = handAlong(motion.restPose(shape.rest.s), hung) }
        return hung
    }

    /// `arm3DWornAt`: the arm at `pose` for what it wears, `hanging` as `wornOn` has it: a bust's come to where it hangs
    /// (`atRest`) has its hand down as there, so what is worn stays where it is given.
    static func wornAt(_ pose: Pose, hanging: Pose, _ shape: Shape, atRest: Bool) -> Pose {
        guard atRest, isBust(shape) else { return pose }
        var worn = pose
        worn.hand = handAlong(hanging, pose)
        return worn
    }

    /// Whether the arm is bent enough (past 60°) for its forearm to come in front of its upper arm; less, a band by the
    /// elbow would be cut at it.
    static func folded(_ pose: Pose) -> Bool {
        let u = pose.e - pose.s, f = pose.w - pose.e
        func long(_ v: V3) -> Double { (v.x * v.x + v.y * v.y + v.z * v.z).squareRoot() }
        return u.x * f.x + u.y * f.y + u.z * f.z < 0.5 * long(u) * long(f)
    }

    private static func point(_ pose: Pose, _ at: Int) -> V3 {
        at == 0 ? pose.s : at == 1 ? pose.e : at == 2 ? pose.w : pose.hand[at - 3]
    }

    /// `arm3DBoneAt`: the bone of the arm as it hangs (`hanging`) nearest to (`x`, `y`); of two as near, the one nearer the
    /// shoulder.
    static func bone(x: Double, y: Double, hanging: Pose) -> Bone {
        var best = bones[0], nearest = Double.infinity
        for bone in bones {
            let a = point(hanging, bone.a), b = point(hanging, bone.b)
            let ux = b.x - a.x, uy = b.y - a.y
            let along = Swift.min(1, Swift.max(0, ((x - a.x) * ux + (y - a.y) * uy) / Swift.max(1e-9, ux * ux + uy * uy)))
            let d = hypot(x - a.x - ux * along, y - a.y - uy * along)
            if d < nearest { nearest = d; best = bone }
        }
        return best
    }

    /// `arm3DCarried`: what takes a point beside `bone` as the arm hangs to where it is with the arm at `pose`, as an affine
    /// map (x' = m0 x + m1 y + m2, y' = m3 x + m4 y + m5): turned with the bone, as long along it as the bone is seen, as
    /// wide across it as it was.
    static func carried(_ bone: Bone, hanging: Pose, pose: Pose) -> [Double] {
        let a = point(hanging, bone.a), b = point(hanging, bone.b)
        let c = point(pose, bone.a), d = point(pose, bone.b)
        let before = Swift.max(1e-6, hypot(b.x - a.x, b.y - a.y)), now = hypot(d.x - c.x, d.y - c.y)
        let ux = (b.x - a.x) / before, uy = (b.y - a.y) / before
        // (Seen exactly end on it has no way of its own: kept as it hung.)
        let vx = now > 1e-6 ? (d.x - c.x) / now : ux, vy = now > 1e-6 ? (d.y - c.y) / now : uy
        let k = Swift.max(shortest, now / before)
        // Along the bone u → k v; across it (−uy, ux) → (−vy, vx).
        let m0 = k * vx * ux + vy * uy
        let m1 = k * vx * uy - vy * ux
        let m3 = k * vy * ux - vx * uy
        let m4 = k * vy * uy + vx * ux
        return [m0, m1, c.x - m0 * a.x - m1 * a.y, m3, m4, c.y - m3 * a.x - m4 * a.y]
    }
}
