import Foundation

/// jellyVolume.ts: inertial soft volume, integrated independently of render frequency.
public struct RigJellyVolume: Codable, Sendable {
    public struct Tuning: Codable, Sendable {
        public var hz: Double, damping: Double, gain: Double, stretchLimit: Double, swayLimit: Double
        public init(hz: Double, damping: Double, gain: Double, stretchLimit: Double, swayLimit: Double) {
            self.hz = hz; self.damping = damping; self.gain = gain; self.stretchLimit = stretchLimit; self.swayLimit = swayLimit
        }
        public static let head = Self(hz: 3.4,damping: 0.22,gain: 1.6,stretchLimit: 0.03,swayLimit: 0)
        public static let sleeve = Self(hz: 3,damping: 0.22,gain: 4.5,stretchLimit: 0.07,swayLimit: 0)
    }
    public struct Element: Codable, Sendable {
        public var anchorX: Double, anchorY: Double, axisX: Double, axisY: Double, length: Double, cutY: Double?, softReach: Double?
        public init(anchorX: Double, anchorY: Double, axisX: Double, axisY: Double, length: Double, cutY: Double? = nil, softReach: Double? = nil) {
            self.anchorX = anchorX; self.anchorY = anchorY; self.axisX = axisX; self.axisY = axisY; self.length = length; self.cutY = cutY; self.softReach = softReach
        }
    }
    public private(set) var stretch = 0.0, sway = 0.0
    private let tuning: Tuning
    private var along = 0.0, across = 0.0, alongVelocity = 0.0, acrossVelocity = 0.0
    private var lastX = 0.0, lastY = 0.0, velocityX = 0.0, velocityY = 0.0, accelerationX = 0.0, accelerationY = 0.0, samples = 0
    /// The next step finds the anchor of a package just taken, on bones not yet posed. (Optional for
    /// a volume saved before it.)
    private var unposed: Bool?
    public init(tuning: Tuning) { self.tuning = tuning }
    /// Another package's element from here on (`changeElement`), `to` long where the last was `from`. Where the last one's
    /// anchor was says nothing of how this one's moves, so neither it, its speed nor its acceleration is kept. The volume
    /// goes on giving as it was, by the same share of its length; without a length to go by, it starts at rest. Nor does
    /// where the next step finds the anchor say anything: a standing figure's hips tilt with her lean only as that step
    /// ends (`RigStanding`).
    public mutating func changeElement(from: Double?, to: Double?) {
        guard let from, let to, from > 0, to > 0, (to / from).isFinite else { reset(.nan,.nan); return }
        let scale = to / from
        along *= scale; across *= scale; alongVelocity *= scale; acrossVelocity *= scale
        samples = 0; accelerationX = 0; accelerationY = 0; unposed = true
    }
    /// A volume made for a package just taken in place of another (`takeUnposed`): where the first step finds its anchor
    /// says nothing, a standing figure's hips tilting with her lean only as that step ends. It starts at rest, from where
    /// the step after finds it.
    public mutating func takeUnposed() { unposed = true }
    public mutating func step(anchorX: Double, anchorY: Double, axisX: Double, axisY: Double, length: Double, elapsed: Double, dynamic: Bool) {
        let dt = elapsed.isFinite ? max(0,elapsed) : 0
        guard dynamic, anchorX.isFinite, anchorY.isFinite, length > 0 else { reset(anchorX,anchorY); return }
        guard dt > 0 else { return }
        var ax = 0.0, ay = 0.0
        if unposed == true { unposed = nil } else {
            let vx = (anchorX - lastX) / dt, vy = (anchorY - lastY) / dt
            if samples >= 2 {
                let blend = 1 - exp(-2 * Double.pi * 8 * dt)
                accelerationX += (min(30000,max(-30000,(vx - velocityX) / dt)) - accelerationX) * blend
                accelerationY += (min(30000,max(-30000,(vy - velocityY) / dt)) - accelerationY) * blend
                ax = accelerationX; ay = accelerationY
            }
            if samples >= 1 { velocityX = vx; velocityY = vy }
            samples = min(2,samples + 1); lastX = anchorX; lastY = anchorY
        }
        let driveAlong = -tuning.gain * (ax * axisX + ay * axisY), driveAcross = -tuning.gain * (-ax * axisY + ay * axisX)
        let omega = 2 * Double.pi * tuning.hz, damping = 2 * tuning.damping * omega
        let steps = max(1,ceil(dt / (1 / 240.0))), h = dt / steps
        // The player supplies <= 50 ms. Avoid a trapping integer conversion for impossible external intervals.
        guard steps < Double(Int.max) else { reset(anchorX,anchorY); return }
        for _ in 0..<Int(steps) {
            alongVelocity += (driveAlong - omega * omega * along - damping * alongVelocity) * h; along += alongVelocity * h
            acrossVelocity += (driveAcross - omega * omega * across - damping * acrossVelocity) * h; across += acrossVelocity * h
        }
        guard [along,across,alongVelocity,acrossVelocity].allSatisfy(\.isFinite) else { reset(anchorX,anchorY); return }
        stretch = Self.softLimit(along / length,tuning.stretchLimit); sway = Self.softLimit(across / length,tuning.swayLimit)
    }
    private mutating func reset(_ x: Double, _ y: Double) {
        along = 0; across = 0; alongVelocity = 0; acrossVelocity = 0; velocityX = 0; velocityY = 0; accelerationX = 0; accelerationY = 0
        samples = x.isFinite && y.isFinite ? 1 : 0; lastX = x.isFinite ? x : 0; lastY = y.isFinite ? y : 0; stretch = 0; sway = 0; unposed = nil
    }
    public static func chestStretch(lagY: Double, radiusY: Double) -> Double {
        guard lagY.isFinite, radiusY > 0 else { return 0 }; return softLimit(0.45 * lagY / radiusY,0.06)
    }
    public static func displacement(rest: SIMD2<Double>, element e: Element, stretch: Double, sway: Double) -> SIMD2<Double> {
        guard stretch != 0 || sway != 0, e.length > 0 else { return .zero }
        let dx = rest.x - e.anchorX, dy = rest.y - e.anchorY, along = dx * e.axisX + dy * e.axisY, across = -dx * e.axisY + dy * e.axisX
        let reach = e.softReach ?? 1
        var weight: Double
        if reach < 1 { let t = along / (e.length * reach); weight = t > 0 && t < 1 ? pow(sin(Double.pi * t),2) : 0 }
        else { weight = RigShell.smooth(along / e.length) }
        if let cut = e.cutY { weight *= RigShell.smooth((cut - rest.y) / (e.length * 0.35)) }
        guard weight > 0 else { return .zero }
        let scale = 1 + stretch * weight, shiftAlong = along * (scale - 1), shiftAcross = across * (1 / scale - 1) + sway * weight * e.length
        return SIMD2(shiftAlong * e.axisX - shiftAcross * e.axisY,shiftAlong * e.axisY + shiftAcross * e.axisX)
    }
    private static func softLimit(_ value: Double, _ limit: Double) -> Double { limit > 0 ? limit * tanh(value / limit) : 0 }
}
