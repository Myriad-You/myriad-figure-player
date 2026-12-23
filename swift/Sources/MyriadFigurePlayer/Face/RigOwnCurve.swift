import Foundation

/// A line of the figure's own face as a frame runs along it (ownCurve.ts; rust/src/face/own_curve.rs): `y` at `steps` even
/// steps from `x0` to `x1`.
struct RigOwnCurve: Sendable, Equatable {
    /// Steps a line is run along at: more than any own layer's mesh has columns.
    static let steps = 48
    /// Past its end a line goes on at this share of the slope it ends with.
    private static let runOn = 0.6
    var x0 = 0.0, x1 = 1.0, y = [Double](repeating: 0,count: steps + 1)

    init(x0: Double, x1: Double) { self.x0 = x0; self.x1 = x1 }
    /// A package's line, read between `x0` and `x1`.
    init(_ curve: RigOwnFace.Curve, _ x0: Double, _ x1: Double) { self.init(curve.y,from: curve.x0,to: curve.x1,x0,x1) }
    init(_ curve: RigOwnFace.Curve) { self.init(curve,curve.x0,curve.x1) }
    /// `samples` at even steps from `from` to `to`, read between `x0` and `x1`.
    init(_ samples: [Double], from: Double, to: Double, _ x0: Double, _ x1: Double) {
        self.init(x0: x0,x1: x1)
        for i in 0...Self.steps { y[i] = Self.at(samples,(x0 + (x1 - x0) * Double(i) / Double(Self.steps) - from) / (to - from)) }
    }

    /// `samples` at `t` (0 at the first, 1 at the last), straight between them and straight on past the ends.
    static func at(_ samples: [Double], _ t: Double) -> Double {
        let last = samples.count - 1, at = t * Double(last)
        if at.isNaN { return .nan }
        if at <= 0 { return samples[0] + (samples[1] - samples[0]) * at * runOn }
        if at >= Double(last) { return samples[last] + (samples[last] - samples[last - 1]) * (at - Double(last)) * runOn }
        let i = Int(at)
        return samples[i] + (samples[i + 1] - samples[i]) * (at - Double(i))
    }
    /// The slope of a line `width` wide, at `t`.
    static func slope(_ samples: [Double], _ width: Double, _ t: Double) -> Double {
        let step = 1.5 / Double(samples.count - 1), from = clamp(t - step,0,1 - 2 * step)
        return (at(samples,from + 2 * step) - at(samples,from)) / (2 * step) / max(1,width)
    }
    /// How much taller a stroke along slope `from` is drawn along slope `to`, to be as thick there.
    static func strokeScale(from: Double, to: Double) -> Double { clamp(((1 + to * to) / (1 + from * from)).squareRoot(),0.6,1.7) }
    /// (`least` where the two cross.)
    static func clamp(_ value: Double, _ least: Double, _ most: Double) -> Double { max(least,min(most,value)) }
    static func mix(_ from: Double, _ to: Double, _ share: Double) -> Double { from + (to - from) * share }
}
