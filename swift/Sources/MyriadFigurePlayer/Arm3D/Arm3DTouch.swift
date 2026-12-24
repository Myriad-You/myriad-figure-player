import Foundation

/// Whether a modelled arm, up or put somewhere, is under a touch (arm3dTouch.ts): told by its bones and how thick it is
/// about them, as seen. (Where it is drawn exactly is known only to the GPU; a finger on a screen asks for no more.)
extension Arm3D {
    /// What of an arm a touch is on: its forearm or hand, or its upper arm alone.
    enum Part: Equatable, Sendable { case fore, upper }

    /// The layers an arm stands for to a touch, by id: each gesture's it carries a model of, the portrait's own of it, and
    /// the gesture's it is `on` now.
    struct Touch: Equatable, Sendable {
        var gestures: [Int], portrait: [Int], on: Int
    }

    /// The hand's bones by its points: the thumb from the wrist, the fingers from their roots.
    private static let fingers = [[0, 1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11, 12], [13, 14, 15, 16], [17, 18, 19, 20]]
    /// The palm's outline: the wrist, then the fingers' roots across.
    private static let palmRing = [0, 1, 5, 9, 13, 17]
    /// A finger is this thick (its half), and the palm's rim, shares of the palm's length (the wrist to the middle
    /// finger's root).
    private static let fingerWidth = 0.085, palmRim = 0.12

    /// `Anime25DArmVariants.touchedAt`: how her modelled arms (`draws`, as last drawn) are touched at `p` of her canvas.
    /// Their gestures' layers never are (`opacity`, in place of these layers' own); the portrait's are while the arm hangs
    /// as those draw it. Over all of these, her arms that are `up`, the uppermost first: its gesture's layer where the
    /// touch is on it, and the layers over it, the uppermost first.
    static func touched(_ draws: [Draw], at p: P2) -> (opacity: [Int: Double], up: [(on: Int?, over: [[Int]])]) {
        var opacity: [Int: Double] = [:], up: [(on: Int?, over: [[Int]])] = []
        for draw in draws.reversed() {
            guard let touch = draw.touch else { continue }
            for id in touch.gestures { opacity[id] = 0 }
            if draw.frame.hanging > 0.5 {
                for id in touch.portrait { opacity[id] = 1 }
                continue
            }
            let part = inPicture(foot: draw.frame.foot, sides: draw.frame.sides, p) ? touched(draw.bound.shape, draw.frame.pose, at: p, rest: draw.frame.hanging) : nil
            up.append((part.map { _ in touch.on }, [part == .upper ? draw.front : [], draw.carried.lower, part == .fore && folded(draw.frame.pose) ? [] : draw.carried.upper]))
        }
        return (opacity, up)
    }

    /// How far `p` is from the line between `a` and `b` as seen, and how far along that it is nearest (0–1).
    private static func toLine(_ p: P2, _ a: V3, _ b: V3) -> (far: Double, along: Double) {
        let ux = b.x - a.x, uy = b.y - a.y
        let along = Swift.min(1, Swift.max(0, ((p.x - a.x) * ux + (p.y - a.y) * uy) / Swift.max(1e-9, ux * ux + uy * uy)))
        return (hypot(p.x - a.x - ux * along, p.y - a.y - uy * along), along)
    }

    /// `arm3DTouched`: what of the arm of `shape` at `pose` (`rest`, how much of it hangs) is at `p` of the canvas; none for none.
    static func touched(_ shape: Shape, _ pose: Pose, at p: P2, rest: Double) -> Part? {
        let radius = shape.radius, last = radius.count - 1, hand = pose.hand
        // The sleeve's radius at `v` (the shoulder 0, the elbow 0.5, its end 1).
        func sleeve(_ v: Double) -> Double {
            let at = Swift.min(1, Swift.max(0, v)) * Double(last), i = Swift.min(last - 1, Int(floor(at)))
            return radius[i] + (radius[i + 1] - radius[i]) * (at - Double(i))
        }
        let palm = hypot(hypot(hand[9].x - hand[0].x, hand[9].y - hand[0].y), hand[9].z - hand[0].z)
        var fore = toLine(p, pose.e, pose.w)
        let down = 0.5 + 0.5 * fore.along / Swift.max(1e-6, shape.cuff)
        if shape.foreShift != nil && fore.along <= shape.cuff {
            let aside = sleeveAside(shape, pose.e, pose.w, down, rest)
            fore.far = toLine(P2(p.x - aside.x, p.y - aside.y), pose.e, pose.w).far
        }
        if fore.far <= (fore.along <= shape.cuff ? sleeve(down) : Swift.min(palm * wristWidth, radius[last])) { return .fore }
        if fingers.contains(where: { chain in zip(chain, chain.dropFirst()).contains { toLine(p, hand[$0], hand[$1]).far <= palm * fingerWidth } }) { return .fore }
        var inside = false
        for i in palmRing.indices {
            let a = hand[palmRing[i]], b = hand[palmRing[(i + palmRing.count - 1) % palmRing.count]]
            if toLine(p, a, b).far <= palm * palmRim { return .fore }
            if (a.y > p.y) != (b.y > p.y), p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x { inside.toggle() }
        }
        if inside { return .fore }
        let upper = toLine(p, pose.s, pose.e)
        return upper.far <= sleeve(upper.along * 0.5) ? .upper : nil
    }

    /// `arm3DInPicture`: whether `p` is within the picture an arm is cut by, above its foot (left to right), between its
    /// sides.
    static func inPicture(foot: [P2], sides: P2, _ p: P2) -> Bool {
        if p.x < sides.x || p.x > sides.y { return false }
        guard let end = foot.last else { return true }
        guard let next = foot.firstIndex(where: { $0.x >= p.x }) else { return p.y < end.y }
        if next == 0 { return p.y < foot[0].y }
        let a = foot[next - 1], b = foot[next]
        return p.y < a.y + (b.y - a.y) * (p.x - a.x) / Swift.max(1e-9, b.x - a.x)
    }
}
