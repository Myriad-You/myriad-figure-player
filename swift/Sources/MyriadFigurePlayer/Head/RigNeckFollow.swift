import Foundation

/// neckFollow.ts: a point below the head (the neck, a collar on it) moves with the head.
public enum RigNeckFollow {
    /// A keyed neck takes the shape measured on the turned pictures, across and up and down; the roll
    /// above and the body below still carry it. Otherwise the point takes the flat carry, and the top
    /// of the neck goes with the chin instead, faded down the neck by `blend`, so the jaw never leaves
    /// it and the shadow drawn under the chin rises and falls with it.
    public static func followHeadBelow(_ point: SIMD2<Double>, keyform: RigTurnKeyforms.Bound? = nil, turn: RigHeadTurn.State?, vertex: Int = 0, x: Double, y: Double, carried: SIMD2<Double>, blend: Double) -> SIMD2<Double> {
        if let keyform, let turn { return point + RigTurnKeyforms.offset(keyform,vertex: vertex,amount: turn.amount,nod: turn.nodAmount) }
        let carry = carried - point
        guard blend > 0, let turn, turn.active else { return carried }
        return carried + (RigHeadTurn.neckMove(turn,x: x,y: y) - carry) * blend
    }
}
