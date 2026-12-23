import Foundation

/// The figure's own eyes and mouth (docs/format.md §5.15.3) as a package has them, bound once (ownFace.ts;
/// rust/src/face/own_features.rs). (Objects, all of these: what a frame carries of them is a word each.)
final class RigOwnFeatures: Sendable {
    private let left, right: RigOwnEye?, mouth: RigOwnMouth?
    /// Whether the package has another mouth for a maniac's and for a crying face, which the own one gives way to.
    private let maniac, cry: Bool
    private let mouthAt: SIMD2<Double>, faceScale: Double

    /// Nil for a package without an own face.
    init?(_ document: RigPlaybackDocument) {
        guard let own = document.drawing?.ownFace else { return nil }
        let a = document.anchors
        left = own.left.flatMap { eye in a.eyeL.map { RigOwnEye(eye,side: .left,eye: $0) } }
        right = own.right.flatMap { eye in a.eyeR.map { RigOwnEye(eye,side: .right,eye: $0) } }
        mouth = own.mouth.map { RigOwnMouth($0,axes: RigFaceFrame(face: a.face,eyeL: a.eyeL,eyeR: a.eyeR).axes) }
        maniac = document.layers.contains { $0.fade == "mouthManiac" }; cry = document.layers.contains { $0.fade == "mouthCry" }
        mouthAt = .init(a.mouth.cx,a.mouth.cy); faceScale = a.faceScale
    }

    /// The boxes of the mouths the own one speaks as, and a maniac's where the package has no drawing of one: what the
    /// others are placed and sized by.
    var mouthBoxes: [RigMouthMaterial: RigOwnMouth.Box] { mouth.map { $0.boxes.filter { !maniac || $0.key != .mouthManiac } } ?? [:] }

    /// The own face as it is a frame.
    final class Now: Sendable {
        private let own: RigOwnFeatures, left, right: RigOwnEye.Now?, mouth: RigOwnMouth.Now?
        fileprivate init(_ own: RigOwnFeatures, left: RigOwnEye.Now?, right: RigOwnEye.Now?, mouth: RigOwnMouth.Now?) { self.own = own; self.left = left; self.right = right; self.mouth = mouth }
        private func eye(_ side: RigOwnFace.Side) -> RigOwnEye.Now? { side == .left ? left : right }

        /// How much of one of its layers shows, `frame` what other drawings have taken of the eyes or the mouth.
        func opacity(_ part: RigOwnFace.Part, _ frame: RigMouthRuntime.OpacityFrame) -> Double {
            switch part {
            case .eye(let side, let part): return (eye(side)?.opacity(part) ?? 0) * (1 - frame.dizzy) * (1 - frame.squeeze) * (1 - frame.cry) * (1 - frame.silly)
            case .mouth(let part):
                guard let mouth else { return 0 }
                let covered = RigMouthRuntime.OpacityFrame.covered
                return (part == .closed ? mouth.closedShown : mouth.openShown) * covered(frame.sillyMouth) * (own.cry ? covered(frame.mouthCry) : 1) * (own.maniac ? covered(frame.maniac) : 1)
            }
        }
        /// Whether anything of a layer moves this frame.
        func moves(_ part: RigOwnFace.Part) -> Bool { if case .eye(let side, let part) = part { eye(side)?.moves(part) ?? false } else { true } }
        /// How far a turned-away eye's lash and white have come to where its shut line is carried.
        func shutting(_ part: RigOwnFace.Part) -> Double {
            switch part { case .eye(let side, .lash), .eye(let side, .white): eye(side)?.shutting ?? 0; default: 0 }
        }
        /// Where a point of one of its layers, at rest at `p`, is this frame, before the head's own turn.
        func place(_ part: RigOwnFace.Part, _ p: SIMD2<Double>) -> SIMD2<Double> {
            switch part {
            case .eye(let side, let part):
                guard let eye = side == .left ? own.left : own.right, let now = self.eye(side) else { return p }
                return eye.place(now,part,p)
            case .mouth(let part):
                guard let mouth = own.mouth, let now = self.mouth else { return p }
                return mouth.place(now,part,p,about: own.mouthAt)
            }
        }
    }

    /// The face `d` asks for (`poseOwnFace`). `morph` then holds a laughing mouth's place and size.
    func pose(_ d: RigDriver, morph: inout RigMouthMorph, opacity: RigMouthRuntime.OpacityFrame, jawDrop: Double, time: Double) -> Now {
        var now: RigOwnMouth.Now?
        if let mouth {
            let lips = mouth.pose(d,.init(morph: morph,maniac: maniac ? 0 : opacity.maniac,cry: cry ? 0 : RigShell.smooth(d.eyeCry) * (1 - opacity.dizzy),jawDrop: jawDrop,time: time,faceScale: faceScale))
            mouth.read(lips,into: &morph,share: RigOwnMouth.full(d) * (maniac ? 1 - opacity.maniac : 1))
            now = lips
        }
        return Now(self,left: left?.pose(d,faceScale: faceScale),right: right?.pose(d,faceScale: faceScale),mouth: now)
    }
}

/// What a layer is to the own face: a part of it, or, with none, the iris of one of its eyes, which nothing but that eye's
/// own lids closes.
final class RigOwnLayer: Sendable {
    let part: RigOwnFace.Part?
    /// What its key takes on as its eye shuts, turned away; its key's stretch, for a mouth not at the size it is drawn at
    /// (RigOwnTurn).
    private let shutting, stretch: RigTurnKeyforms.Bound?
    init(part: RigOwnFace.Part? = nil, shutting: RigTurnKeyforms.Bound? = nil, stretch: RigTurnKeyforms.Bound? = nil) { self.part = part; self.shutting = shutting; self.stretch = stretch }

    /// The layer this frame, its head turned by `amount` and nodding by `nod`; nil for an iris.
    func placed(_ now: RigOwnFeatures.Now, amount: Double, nod: Double) -> Placed? { part.map { Placed(self,$0,now,amount: amount,nod: nod) } }

    final class Placed: Sendable {
        private let layer: RigOwnLayer, part: RigOwnFace.Part, now: RigOwnFeatures.Now, amount, nod, shutting: Double
        private let moves: Bool, stretch: SIMD2<Double>
        fileprivate init(_ layer: RigOwnLayer, _ part: RigOwnFace.Part, _ now: RigOwnFeatures.Now, amount: Double, nod: Double) {
            self.layer = layer; self.part = part; self.now = now; self.amount = amount; self.nod = nod
            moves = now.moves(part); shutting = layer.shutting == nil ? 0 : now.shutting(part)
            stretch = layer.stretch.map { RigOwnTurn.stretch($0,amount: amount,nod: nod) } ?? .zero
        }
        /// Where its vertex at rest at `rest` is before her head carries it: as the face has it, then an eye turned away on
        /// its way to its shut line, or a mouth not as large as it is drawn stretched by its key as far as it is.
        func place(_ rest: SIMD2<Double>, vertex: Int) -> SIMD2<Double> {
            guard moves else { return rest }
            var p = now.place(part,rest)
            if shutting > 0, let key = layer.shutting { p += RigTurnKeyforms.offset(key,vertex: vertex,amount: amount,nod: nod) * shutting }
            if layer.stretch != nil { p += (p - rest) * stretch }
            return p
        }
    }
}
