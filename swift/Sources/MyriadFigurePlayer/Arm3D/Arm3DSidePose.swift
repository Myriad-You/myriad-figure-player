import Foundation

/// A drawn arm as its part of a pose, and back (`captureArms`, `drawnFits`, `drawnArm`, poseFrame.ts;
/// rust/src/arm3d/side_pose.rs).
extension Arm3D.Side {
    typealias DrawnArm = (bound: Arm3D.Bound, frame: Arm3D.Frame, twist: Double?)

    /// `captureArms`: the side `code` as its `draws` have it this frame.
    func taken(_ code: String, _ draws: [Arm3D.Draw]) -> PoseValue {
        let now = draws.first { !$0.leaving }
        let corners: ([UInt32]) -> PoseValue = { .u16($0.map { UInt16(truncatingIfNeeded: $0) }) }
        let folds: [PoseValue] = cloths.map { cloth in
            let drawn: Arm3D.ClothDraw? = now?.cloths.first { $0.piece.id == cloth.piece.id }
            return .of(drawn) { .record(["nodes": .places($0.xy), "under": corners($0.under), "front": corners($0.front)]) }
        }
        return .record(["side": .text(code), "now": .of(now, Self.taken), "leaving": .of(draws.first(where: \.leaving), Self.taken), "cloths": .list(folds)])
    }

    /// `captureArm`.
    private static func taken(_ draw: Arm3D.Draw) -> PoseValue {
        let bound = draw.bound, frame = draw.frame, shape = bound.shape
        let point: (Arm3D.V3) -> PoseValue = { .numbers([$0.x, $0.y, $0.z]) }
        let joints: PoseValue = .record(["s": point(frame.pose.s), "e": point(frame.pose.e), "w": point(frame.pose.w), "hand": .list(frame.pose.hand.map(point))])
        let foot: [PoseValue] = frame.foot.map { .numbers([$0.x, $0.y]) }
        let held: PoseValue = .of(frame.held) { .record(["pos": .f32($0.pos), "near": .number($0.near), "exact": .number($0.exact), "toDrawn": .of($0.toDrawn) { .numbers($0) }]) }
        let rest: PoseValue = .of(frame.rest) { .record(["corners": .numbers($0.corners), "alpha": .number($0.much)]) }
        let also: PoseValue = .of(frame.also) { others in
            .list(others.map { (other) -> PoseValue in .record(["gesture": .text(other.bound.gesture), "weight": .number(other.much)]) })
        }
        let taken = PoseValue.record([
            "gesture": .text(bound.gesture),
            "twist": .numberOrNull(draw.twist),
            "cuff": .number(shape.cuff),
            "radius": .numbers(shape.radius),
            "restEnd": .number(shape.restEnd),
            "ink": .numberOrNull(bound.ink),
            "joints": joints,
            "presence": .number(frame.presence),
            "handRest": .number(frame.handRest),
            "hanging": .number(frame.hanging),
            "restNear": .number(frame.restNear),
            "unlined": .number(frame.unlined),
            "foot": .list(foot),
            "sides": .numbers([frame.sides.x, frame.sides.y]),
            "held": held,
            "rest": rest,
            "also": also,
            "switching": .number(frame.switching),
        ])
        // (Only of a sleeve off its bone: any other's pose reads as it did.)
        guard let shift = shape.foreShift, case .record(var fields) = taken else { return taken }
        fields[RigRawJSON.Key("foreShift")] = .numbers(shift)
        return .record(fields)
    }

    /// `armFits` and `poseFrame`'s arms: the side `code` as a pose says (`own`), its gestures' layers at rest in `rest` and
    /// their triangles in `indices`, the cloths off their layers by which they are; none if it is not of this arm.
    func drawn(pose own: PoseValue, _ code: String, rest: [[SIMD2<Float>]], indices: [[UInt32]]) -> (leaving: DrawnArm?, now: DrawnArm?, cloths: [(at: Int, cloth: Arm3D.ClothDraw)])? {
        guard own["side"]?.text == code, let leaving = own["leaving"], let now = own["now"], let folds = own["cloths"]?.list, folds.count == cloths.count else { return nil }
        let (last, arm) = (drawnArm(leaving, rest, indices), drawnArm(now, rest, indices))
        guard leaving.isNull || last != nil, now.isNull || arm != nil else { return nil }
        var off: [(at: Int, cloth: Arm3D.ClothDraw)] = []
        for (i, (cloth, fold)) in zip(cloths, folds).enumerated() where !fold.isNull {
            func corners(_ key: String) -> [UInt32]? {
                guard case .u16(let of) = fold[key], of.count % 3 == 0, of.count <= cloth.idx.count, of.allSatisfy({ Int($0) < cloth.count }) else { return nil }
                return of.map(UInt32.init)
            }
            guard let nodes = fold["nodes"]?.places(cloth.count), let under = corners("under"), let front = corners("front") else { return nil }
            off.append((i, cloth.folded(nodes, under: under, front: front)))
        }
        return (last, arm, off)
    }

    /// `drawnFits` and `drawnArm`: the arm as its gesture binds it, with the sleeve and elbow the pose wears.
    private func drawnArm(_ it: PoseValue, _ rest: [[SIMD2<Float>]], _ indices: [[UInt32]]) -> DrawnArm? {
        func of(_ name: PoseValue?) -> Arm3D.Gesture? { name?.text.flatMap { name in gestures.first { $0.gesture == name } } }
        func n(_ key: String) -> Double? { it[key]?.finite }
        func point(_ at: PoseValue?) -> Arm3D.V3? { at?.numbers(3).map { Arm3D.V3($0[0], $0[1], $0[2]) } }
        guard let g = of(it["gesture"]), let turned = it["twist"], turned.isNull || turned.finite != nil, let ink = it["ink"], ink.isNull || ink.finite != nil,
              let cuff = n("cuff"), let restEnd = n("restEnd"),
              // (A bust's arm between gestures wears the sleeve of another of them.)
              let radius = gestures.lazy.compactMap({ it["radius"]?.numbers($0.own.radius.count) }).first else { return nil }
        guard let joints = it["joints"], let s = point(joints["s"]), let e = point(joints["e"]), let w = point(joints["w"]),
              let hand = joints["hand"]?.list, hand.count == g.bound.shape.hand.count else { return nil }
        let fingers = hand.compactMap(point)
        guard fingers.count == hand.count, let foot = it["foot"]?.list, foot.count <= 16 else { return nil }
        let under = foot.compactMap { $0.numbers(2).map { Arm3D.P2($0[0], $0[1]) } }
        // (No side of the picture cuts her there: infinitely far.)
        guard under.count == foot.count, let sides = it["sides"]?.list, sides.count == 2, let left = sides[0].number, let right = sides[1].number, !left.isNaN, !right.isNaN,
              let presence = n("presence"), let handRest = n("handRest"), let hanging = n("hanging"), let restNear = n("restNear"), let unlined = n("unlined"),
              let holding = it["held"], let laid = it["rest"], let others = it["also"],
              // (Not said in a pose written before it was: there.)
              let switching = it["switching"].map(\.finite) ?? 0 else { return nil }
        var frame = Arm3D.Frame(pose: Arm3D.Pose(s: s, e: e, w: w, hand: fingers), presence: presence, handRest: handRest, hanging: hanging, restNear: restNear, unlined: unlined,
                                view: canvas, foot: under, sides: Arm3D.P2(left, right), switching: switching)
        if !holding.isNull {
            let mesh = rest[g.layer]
            guard let pos = holding["pos"]?.floats(mesh.count * 2), let near = holding["near"]?.finite, let exact = holding["exact"]?.finite, let to = holding["toDrawn"],
                  to.isNull || to.numbers(6) != nil else { return nil }
            frame.held = Arm3D.Held(pos: pos, uv: g.heldUV(mesh), idx: indices[g.layer], near: near, exact: exact, toDrawn: to.numbers(6))
        }
        if !laid.isNull {
            guard let corners = laid["corners"]?.numbers(8), let alpha = laid["alpha"]?.finite else { return nil }
            frame.rest = (corners, alpha)
        }
        if !others.isNull {
            guard let list = others.list, list.count == 2 else { return nil }
            let worn = list.compactMap { other -> (bound: Arm3D.Bound, much: Double)? in
                guard let bound = of(other["gesture"])?.bound, let much = other["weight"]?.finite else { return nil }
                return (bound, much)
            }
            guard worn.count == 2 else { return nil }
            frame.also = worn
        }
        // (Not said by a pose of a sleeve on its bone.)
        let shift = it["foreShift"]?.numbers(radius.count / 2)
        if it["foreShift"] != nil && shift == nil { return nil }
        var parts = g.bound.parts
        parts.shape.foreShift = shift
        parts.shape.cuff = cuff; parts.shape.radius = radius; parts.shape.restEnd = restEnd; parts.ink = ink.finite
        // (Its elbow's turn of its own: drawing the pose leaves hers where it was.)
        parts.elbowTwist = Arm3D.ElbowTwist(turned.finite)
        return (Arm3D.Bound(parts), frame, turned.finite)
    }
}
