import Foundation

/// keyedGaze.ts (e14bf7b8c): the gaze of a keyed head. The turned drawings already look somewhere (at
/// the viewer, so a turned or lowered head's irises sit toward a corner of the white): that look is
/// the key's, and the runtime gaze adds to it. Both together reach no further across the white than
/// the gaze does at rest, and the gaze travels as far as the white is wide this frame (a far eye
/// foreshortened to half its width moves its iris half as far).
public enum RigKeyedGaze {
    /// How far a full `eyeX` / `eyeY` moves the iris at rest, in face-scale px (GAZE_REACH_X/Y).
    public static let reachX = 11.0, reachY = 6.0
    public struct Binding: Sendable {
        /// The eye's key at the white's centre, left, right, top and bottom (rest points).
        public let white: RigTurnKeyforms.Bound
        /// The iris's key (its own, else the eye's) at the iris centre.
        public internal(set) var iris: RigTurnKeyforms.Bound
        public let cx, cy, hx, hy, ix, iy: Double
    }
    /// bindKeyedGaze: nil when the head has no key for this eye.
    public static func bind(_ keyforms: RigTurnKeyforms.Keyforms?, source: RigTurnKeyforms.Part, eye: RigEyeAnchor) -> Binding? {
        let cx = (eye.x0 + eye.x1) / 2, cy = (eye.y0 + eye.y1) / 2
        let whiteRest = [SIMD2<Float>(Float(cx),Float(cy)),.init(Float(eye.x0),Float(cy)),.init(Float(eye.x1),Float(cy)),.init(Float(cx),Float(eye.y0)),.init(Float(cx),Float(eye.y1))]
        guard let white = RigTurnKeyforms.bind(keyforms,part: .init(group: source.group,role: "eyewhite",side: source.side,name: nil),rest: whiteRest),
              let iris = RigTurnKeyforms.bind(keyforms,part: source,rest: [.init(Float(eye.icx),Float(eye.icy))]) else { return nil }
        return .init(white: white,iris: iris,cx: cx,cy: cy,hx: RigTurnKeyforms.jsMax(1,(eye.x1 - eye.x0) / 2),hy: RigTurnKeyforms.jsMax(1,(eye.y1 - eye.y0) / 2),ix: eye.icx,iy: eye.icy)
    }
    /// keyedGazeShift: the iris's move for `eyeX` / `eyeY` at this turn and nod.
    public static func shift(_ g: Binding, amount: Double, nod: Double, eyeX: Double, eyeY: Double, faceScale: Double) -> SIMD2<Double> {
        func keyed(_ bound: RigTurnKeyforms.Bound, _ vertex: Int, _ x: Double, _ y: Double) -> SIMD2<Double> {
            SIMD2(x,y) + RigTurnKeyforms.offset(bound,vertex: vertex,amount: amount,nod: nod)
        }
        let center = keyed(g.white,0,g.cx,g.cy), left = keyed(g.white,1,g.cx - g.hx,g.cy), right = keyed(g.white,2,g.cx + g.hx,g.cy)
        let top = keyed(g.white,3,g.cx,g.cy - g.hy), bottom = keyed(g.white,4,g.cx,g.cy + g.hy), iris = keyed(g.iris,0,g.ix,g.iy)
        // The white's size this frame over its size at rest, per axis (Math.max: NaN stays NaN).
        let sx = RigTurnKeyforms.jsMax(0.05,abs(right.x - left.x) / (2 * g.hx)), sy = RigTurnKeyforms.jsMax(0.05,abs(bottom.y - top.y) / (2 * g.hy))
        // Where the iris sits in the white, in rest px: at rest, and as keyed.
        let lookX = (iris.x - center.x) / sx, lookY = (iris.y - center.y) / sy
        let x = room(g.ix - g.cx,lookX,eyeX * reachX * faceScale,reachX * faceScale)
        let y = room(g.iy - g.cy,lookY,eyeY * reachY * faceScale,reachY * faceScale)
        return .init(x * sx,y * sy)
    }
    /// The gaze move along one axis, in rest px: the key's look plus `wanted`, kept within ±reach of the
    /// rest look. The key's own look is never undone; the gaze only cannot push past it.
    public static func room(_ restLook: Double, _ keyLook: Double, _ wanted: Double, _ reach: Double) -> Double {
        let lo = RigTurnKeyforms.jsMin(0,restLook - reach - keyLook), hi = RigTurnKeyforms.jsMax(0,restLook + reach - keyLook)
        return RigTurnKeyforms.jsMax(lo,RigTurnKeyforms.jsMin(hi,wanted))
    }
}
