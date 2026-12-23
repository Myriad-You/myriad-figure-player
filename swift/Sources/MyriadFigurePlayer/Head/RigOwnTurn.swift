import Foundation

/// How a package's own eyes and mouth (docs/format.md §5.15.3) take the head's turn (ownTurn.ts; rust/src/head/own_turn.rs).
/// The package's keys say where an eye goes and how wide it is there: its lash and its white. What is inside is this file's
/// alone. A far eye's iris stands upright and narrows with its white, which is seen on both sides of it as it is drawn; its
/// highlight goes along and is never squeezed; the outer end of its lash is heavier.
enum RigOwnTurn {
    private typealias Keys = RigTurnKeyforms
    typealias Bound = RigTurnKeyforms.Bound
    /// The far iris is as high as its key has it, within this; the near one, and either nodding, holds within `near` of its
    /// drawn size.
    private static let farIrisHeight = SIMD2(0.85,1.03), near = SIMD2(0.92,1.06)
    /// However far its keys draw the white and the iris together, the far iris keeps this share of its width.
    private static let leastIrisWidth = 0.05
    /// The far lash's outer end is this much thicker, coming on over the outer half, and hooks down this many lash widths.
    private static let farLash = SIMD2(0.45,0.35)
    /// Shut, it is a line already: a little heavier, and no hook.
    private static let farShut = SIMD2(0.2,0)
    /// Places along a shut line its turn is fitted on.
    private static let shutProbes = 9

    /// A key a layer is bound at, and which way it turns her head: 1 toward the image's right, −1 its left, 0 a nod alone.
    private enum Key: CaseIterable {
        case plus, minus, up, down, plusUp, plusDown, minusUp, minusDown
        /// A turn toward image right (+) takes the picture's right eye to the far side.
        func isFar(_ side: RigOwnFace.Side) -> Bool {
            switch self { case .plus, .plusUp, .plusDown: side == .right; case .minus, .minusUp, .minusDown: side == .left; case .up, .down: false }
        }
    }
    private static func offsets(_ b: Bound, _ key: Key) -> [Float]? {
        switch key {
        case .plus: b.plus; case .minus: b.minus; case .up: b.up; case .down: b.down
        case .plusUp: b.corners?.plusUp; case .plusDown: b.corners?.plusDown; case .minusUp: b.corners?.minusUp; case .minusDown: b.corners?.minusDown
        }
    }
    private static func set(_ b: inout Bound, _ key: Key, _ to: [Float]) {
        switch key {
        case .plus: b.plus = to; case .minus: b.minus = to; case .up: b.up = to; case .down: b.down = to
        case .plusUp: b.corners?.plusUp = to; case .plusDown: b.corners?.plusDown = to; case .minusUp: b.corners?.minusUp = to; case .minusDown: b.corners?.minusDown = to
        }
    }
    private static func white(_ p: RigTurnKeyforms.Part) -> RigTurnKeyforms.Part { .init(group: p.group,role: "eyewhite",side: p.side,name: nil) }
    private static func point(_ x: Double, _ y: Double) -> SIMD2<Float> { .init(Float(x),Float(y)) }

    /// An iris's (or its highlight's) key as a move and a size, the iris upright (`bindOwnIris`). The far one is no wider to
    /// its white than it is drawn, or it would fill the eye and go under the hair beside it, unless its own key has it wider:
    /// narrower to its height than that it would be a bar. What white is left lies either side of it as drawn. `at` are the
    /// points to bind: the layer's own, or its centre alone (the gaze's); `glint` the middle of a highlight.
    static func bindIris(_ keyforms: RigTurnKeyforms.Keyforms?, _ part: RigTurnKeyforms.Part, side: RigOwnFace.Side, iris: RigFeatureLayer, eye: RigEyeAnchor, glint: SIMD2<Double>?, at: [SIMD2<Float>]) -> Bound? {
        let c = iris.center, middle = (eye.y0 + eye.y1) / 2
        guard var bound = Keys.bind(keyforms,part: part,rest: at) else { return nil }
        guard let own = Keys.bind(keyforms,part: .init(group: part.group,role: "irides",side: part.side,name: "irides",mounted: part.mounted,ownKey: part.ownKey),
                                  rest: [point(c.x,c.y),point(iris.x,c.y),point(iris.x + iris.w,c.y),point(c.x,iris.y),point(c.x,iris.y + iris.h)]),
              let corners = Keys.bind(keyforms,part: white(part),rest: [point(eye.x0,middle),point(eye.x1,middle)]) else { return bound }
        let span = max(1,eye.x1 - eye.x0)
        // How the white beside the iris is shared between its two sides.
        let left = max(0,iris.x - eye.x0), right = max(0,eye.x1 - iris.x - iris.w), share = left + right > 0 ? left / (left + right) : 0.5
        for key in Key.allCases {
            guard var out = offsets(bound,key), let k = offsets(own,key)?.map(Double.init), let w = offsets(corners,key)?.map(Double.init) else { continue }
            let far = key.isFar(side), width = 1 + (k[4] - k[2]) / iris.w, height = 1 + (k[9] - k[7]) / iris.h, narrowed = 1 + (w[2] - w[0]) / span
            let sx = far ? min(1,max(leastIrisWidth,narrowed,width)) : RigOwnCurve.clamp(width,near.x,near.y)
            let bounds = far ? farIrisHeight : near, sy = RigOwnCurve.clamp(height,bounds.x,bounds.y)
            let beside = max(0,span * narrowed - iris.w * sx), mx = far ? eye.x0 + w[0] + beside * share + iris.w * sx / 2 - c.x : k[0]
            for (i, p) in at.enumerated() {
                let q = glint ?? .init(Double(p.x),Double(p.y))
                out[i * 2] = Float(mx + (sx - 1) * (q.x - c.x)); out[i * 2 + 1] = Float(k[1] + (sy - 1) * (q.y - c.y))
            }
            set(&bound,key,out)
        }
        return bound
    }

    /// The key of one of the own face's layers (`bindOwnPart`). The near eye's closed lines take the turn of the open lash
    /// they are drawn over while they change places; the far eye's are carried whole (`carryShut`), and the lash and the
    /// white come to them as the eye shuts (`bindShutting`). So the two lie together in every pose. The four flats of the
    /// mouth take one move and one size.
    static func bind(_ keyforms: RigTurnKeyforms.Keyforms?, _ part: RigTurnKeyforms.Part, rest: [SIMD2<Float>], own: RigOwnFace.Part, of face: RigOwnFace) -> Bound? {
        guard case .eye(let side, let drawn) = own else {
            if own != .mouth(.closed), let mouth = face.mouth { return Keys.bind(keyforms,part: part,rest: rest,fitted: grid(mouth)) }
            return Keys.bind(keyforms,part: part,rest: rest)
        }
        guard let eye = face.eye(side), drawn != .white else { return Keys.bind(keyforms,part: part,rest: rest) }
        if drawn == .lash {
            guard var bound = Keys.bind(keyforms,part: part,rest: rest) else { return nil }
            thickenFarLash(&bound,side,rest,eye.open,eye.lashWidth,farLash)
            return bound
        }
        let line = drawn == .shut ? eye.shutLine : eye.smileLine, open = eye.open
        let at = rest.map { p in
            let t = (Double(p.x) - line.x0) / (line.x1 - line.x0)
            return point(open.x0 + (open.x1 - open.x0) * t,RigOwnCurve.at(open.y,t) + Double(p.y) - RigOwnCurve.at(line.y,t))
        }
        guard var bound = Keys.bind(keyforms,part: part,rest: at) else { return nil }
        carryShut(keyforms,part,&bound,side,rest,line,eye)
        thickenFarLash(&bound,side,rest,line,eye.lashWidth,farShut)
        return bound
    }

    /// What the far eye's lash and white take on top of their own key as the eye shuts, in full with it shut
    /// (`bindOwnShutting`): from there to where its shut line is carried. Nil where the head has no keys.
    static func bindShutting(_ keyforms: RigTurnKeyforms.Keyforms?, _ part: RigTurnKeyforms.Part, rest: [SIMD2<Float>], own: RigOwnFace.Part, of face: RigOwnFace) -> Bound? {
        guard case .eye(let side, let drawn) = own, drawn == .lash || drawn == .white, let eye = face.eye(side),
              let open = bind(keyforms,part,rest: rest,own: own,of: face), var shut = Keys.bind(keyforms,part: part,rest: rest) else { return nil }
        carryShut(keyforms,part,&shut,side,rest,eye.open,eye)
        if drawn == .lash { thickenFarLash(&shut,side,rest,eye.open,eye.lashWidth,farShut) }
        for key in Key.allCases {
            guard let to = offsets(shut,key), let from = offsets(open,key) else { continue }
            let far = key.isFar(side)
            set(&shut,key,zip(to,from).map { far ? Float(Double($0) - Double($1)) : 0 })
        }
        return shut
    }

    /// The far eye's shut line, turned: as wide to the eye as it is drawn and reaching as far past its inner corner, which is
    /// all that is seen of it where hair hangs over the outer half; and down, its key where the line lies, as a move and a
    /// lean. An open eye's key folds its outer end down round the ball; a shut one is a single arc, drawn whole however
    /// narrow, and that fold in it would leave a hook at one end and a stub at the other. `line` is the one `rest` lies along.
    private static func carryShut(_ keyforms: RigTurnKeyforms.Keyforms?, _ part: RigTurnKeyforms.Part, _ bound: inout Bound, _ side: RigOwnFace.Side, _ rest: [SIMD2<Float>], _ line: RigOwnFace.Curve, _ eye: RigOwnFace.Eye) {
        func along(_ i: Int) -> Double { Double(i % shutProbes) / Double(shutProbes - 1) }
        let shut = eye.shutLine, smile = eye.smileLine, lower = eye.lower, count = shutProbes * 2
        let probes = (0..<count).map { i in let c = i < shutProbes ? shut : smile; return point(c.x0 + (c.x1 - c.x0) * along(i),RigOwnCurve.at(c.y,along(i))) }
        guard let skin = Keys.bind(keyforms,part: white(part),rest: probes),
              let corners = Keys.bind(keyforms,part: white(part),rest: [point(lower.x0,lower.y[0]),point(lower.x1,lower.y[lower.y.count - 1])]) else { return }
        // The two lines lie nearly one over the other, and what goes to them goes to either: between them.
        let x0 = (shut.x0 + smile.x0) / 2, x1 = (shut.x1 + smile.x1) / 2, inner = side == .right ? lower.x0 : lower.x1
        for key in Key.allCases where key.isFar(side) {
            guard var out = offsets(bound,key), let k = offsets(skin,key), let corner = offsets(corners,key) else { continue }
            let first = Double(corner[0]), last = Double(corner[2]), narrowing = (last - first) / (lower.x1 - lower.x0), aside = side == .right ? first : last
            var down = 0.0, lean = 0.0, spread = 0.0
            for i in 0..<count {
                let from = along(i) - 0.5, y = Double(k[i * 2 + 1])
                down += y / Double(count); lean += from * y; spread += from * from
            }
            for (i, p) in rest.enumerated() {
                let t = (Double(p.x) - line.x0) / (line.x1 - line.x0)
                out[i * 2] = Float(aside + narrowing * (x0 + (x1 - x0) * t - inner)); out[i * 2 + 1] = Float(down + lean / spread * (t - 0.5))
            }
            set(&bound,key,out)
        }
    }

    /// The far lash's outer end, as a drawn one is: `by.x` thicker over the lid line, and with the eye open hooking down past
    /// it by `by.y` widths.
    private static func thickenFarLash(_ bound: inout Bound, _ side: RigOwnFace.Side, _ rest: [SIMD2<Float>], _ line: RigOwnFace.Curve, _ lashWidth: Double, _ by: SIMD2<Double>) {
        let width = line.x1 - line.x0
        for key in Key.allCases where key.isFar(side) {
            guard var out = offsets(bound,key) else { continue }
            for (i, p) in rest.enumerated() {
                let t = (Double(p.x) - line.x0) / width, outer = side == .right ? t : 1 - t
                if outer < 0.45 { continue }
                let above = RigOwnCurve.at(line.y,t) - Double(p.y), slope = RigOwnCurve.slope(line.y,width,t), steep = (1 + slope * slope).squareRoot()
                let over = RigOwnCurve.clamp(above,0,lashWidth * 1.5 * steep), hooked = RigOwnCurve.clamp((outer - 0.7) / 0.3,0,1.3)
                out[i * 2 + 1] = Float(Double(out[i * 2 + 1]) + (by.y * lashWidth * hooked * hooked - by.x * over * RigShell.smooth((outer - 0.45) / 0.5)))
            }
            set(&bound,key,out)
        }
    }

    /// The two places a mouth's stretch is read between, px apart.
    private static let stretchSpan = 100.0
    /// What a mouth's layer takes beside its key (`bindOwnMouthStretch`): the key's stretch alone, read by `stretch`. The key
    /// holds what each point goes at rest, where the mouth lies as large as it is drawn; lips drawn in to a speaking size
    /// would be narrowed by all the pixels the whole drawing is.
    static func bindStretch(_ keyforms: RigTurnKeyforms.Keyforms?, _ part: RigTurnKeyforms.Part, x: Double, y: Double, rest: [SIMD2<Float>], own: RigOwnFace.Part, of face: RigOwnFace) -> Bound? {
        guard case .mouth(let drawn) = own, let mouth = face.mouth else { return nil }
        return Keys.bind(keyforms,part: part,rest: [point(x,y),point(x + stretchSpan,y + stretchSpan)],fitted: drawn == .closed ? rest : grid(mouth))
    }
    /// How much of a point's way from its rest the turned mouth adds to it, along each axis.
    static func stretch(_ bound: Bound, amount: Double, nod: Double) -> SIMD2<Double> {
        (Keys.offset(bound,vertex: 1,amount: amount,nod: nod) - Keys.offset(bound,vertex: 0,amount: amount,nod: nod)) / stretchSpan
    }
    /// Points over the whole mouth as drawn, which all its flats' keys are fitted on alike.
    private static func grid(_ mouth: RigOwnFace.Mouth) -> [SIMD2<Float>] {
        let ah = mouth.ah, top = ah.upper.min()!, bottom = ah.lower.max()!
        return (0..<25).map { point(ah.x0 + (ah.x1 - ah.x0) * Double($0 % 5) / 4,top + (bottom - top) * Double($0 / 5) / 4) }
    }
}
