import Foundation

/// armPendulum.ts: image-plane arm rotation, including the drawing contract's soft limit.
public enum RigArmDynamics {
    public static let openRadians = 14 * Double.pi / 180, swayRadians = 14 * Double.pi / 180, hang = 0.5
    private static let contractLimit: Result<Double,Error> = Result {
        guard case .number(let degrees) = try RigContract.read()["characterAsset"]["profiles"]["bust"]["rig"]["maxRigidArmRotationDegrees"], degrees.isFinite, degrees > 0 else { throw FigureError.invalid("手臂旋转契约无效") }
        return degrees * Double.pi / 180
    }
    public static func maximumRadians() throws -> Double { try contractLimit.get() }
    /// ARM_INERTIA_GAIN: in a bust the shader-only roll moves the arm in depth, and the drawn shoulder's acceleration
    /// under-reads it. FIGURE_ARM_INERTIA_GAIN (armPendulum.ts:28, 5cf8774b5): a figure's bones move its shoulder as far as
    /// the body goes. ARM_PENDULUM_HZ, ARM_PENDULUM_DAMPING (`:24`–`:25`): a bust's pendulum.
    public static let inertiaGain = 4.5, figureInertiaGain = 1.0, pendulumHz = 1.6, pendulumDamping = 0.55
    /// ArmSwing (armPendulum.ts:39, 6b3690273): how a pendulum arm is tuned. A bust's is drawn cropped at the shoulder and
    /// moved by a 2D body; a standing figure's arms hang as in a full-body 2D idle: plumb whatever way the chest leans
    /// (`hang` 1), so one opens off the body as the other closes in; the hand trails the body by about an eighth of a second,
    /// swings past and settles over two or three swings (1.2 Hz, 0.45). Neither swing has a slack (FIGURE_ARM_SLACK gone).
    public struct Swing: Sendable { public let inertiaGain: Double, slack: Double?, hang, hz, damping: Double }
    public static let bustSwing = Swing(inertiaGain: inertiaGain,slack: nil,hang: hang,hz: pendulumHz,damping: pendulumDamping)
    public static let figureSwing = Swing(inertiaGain: figureInertiaGain,slack: nil,hang: 1,hz: 1.2,damping: 0.45)
    public struct Input: Codable, Sendable {
        public var open: Double, sway: Double, bodyRoll: Double, dynamic: Bool
        /// How much the shoulder's acceleration swings the arm (4.5 unset); how far past its target away from the body it swings on its own, softly (unbounded unset).
        public var inertiaGain: Double? = nil, slack: Double? = nil
        /// The share of a chest roll the hanging arm gives back to gravity, its frequency and damping (ARM_HANG, 1.6 Hz, 0.55 unset).
        public var hang: Double? = nil, hz: Double? = nil, damping: Double? = nil
        public init(open: Double, sway: Double, bodyRoll: Double, dynamic: Bool, inertiaGain: Double? = nil, slack: Double? = nil, hang: Double? = nil, hz: Double? = nil, damping: Double? = nil) {
            self.open = open; self.sway = sway; self.bodyRoll = bodyRoll; self.dynamic = dynamic; self.inertiaGain = inertiaGain; self.slack = slack; self.hang = hang; self.hz = hz; self.damping = damping
        }
        /// `{ ...swing, open, sway, bodyRoll, dynamic }`.
        public init(open: Double, sway: Double, bodyRoll: Double, dynamic: Bool, swing: Swing) {
            self.init(open: open,sway: sway,bodyRoll: bodyRoll,dynamic: dynamic,inertiaGain: swing.inertiaGain,slack: swing.slack,hang: swing.hang,hz: swing.hz,damping: swing.damping)
        }
    }
    public struct Support: Codable, Sendable {
        public var x: Double, y: Double, reach: Double
        public init(x: Double, y: Double, reach: Double) { self.x = x; self.y = y; self.reach = reach }
    }
    public static func finite(_ value: Double) -> Double { value.isFinite ? value : 0 }
}
public struct RigArmPendulum: Codable, Sendable {
    public enum Side: Int, Codable, Sendable { case left = 1, right = -1 }
    public private(set) var angle = 0.0
    private var state = 0.0, velocity = 0.0, initialized = false, lastX = 0.0, lastY = 0.0, supportVelocityX = 0.0, supportVelocityY = 0.0, hasSupportVelocity = false
    /// Whether `lastX`/`lastY` is where this shoulder was: not before its first step, nor at the first two after a swap.
    /// (Optional, as `unposed` is, for an arm saved before either: its shoulder starts over.)
    private var hasSupport: Bool?
    /// The next step finds the shoulder of a package just taken, on bones not yet posed.
    private var unposed: Bool?
    private let outward: Side, maximum: Double
    public init(outward: Side) throws { self.outward = outward; maximum = try RigArmDynamics.maximumRadians() }
    /// Another package's shoulder from here on (`changeSupport`): where the last one was says nothing of how this one
    /// moves, so neither it nor its speed is kept. The arm goes on swinging as it was. Nor does where the next step finds
    /// it say anything: a standing figure's hips tilt with her lean only as that step ends (`RigStanding`).
    public mutating func changeSupport() { forget(nil); unposed = true }
    @discardableResult public mutating func step(_ input: RigArmDynamics.Input, support: RigArmDynamics.Support?, elapsed: Double) -> Double {
        let roll = RigArmDynamics.finite(input.bodyRoll)
        let target = Double(outward.rawValue) * RigArmDynamics.finite(input.open) * RigArmDynamics.openRadians - RigArmDynamics.finite(input.sway) * RigArmDynamics.swayRadians - (input.hang ?? RigArmDynamics.hang) * roll
        let dt = elapsed.isFinite ? max(0,elapsed) : 0
        let unposed = self.unposed == true
        self.unposed = nil
        if !initialized || !input.dynamic { initialized = true; velocity = 0; state = target; forget(support); return output(target: target,slack: input.slack) }
        var ax = 0.0, ay = 0.0
        if hasSupport == true, let support, dt > 0, support.x.isFinite, support.y.isFinite {
            let vx = (support.x - lastX) / dt, vy = (support.y - lastY) / dt
            if hasSupportVelocity { ax = min(20000,max(-20000,(vx - supportVelocityX) / dt)); ay = min(20000,max(-20000,(vy - supportVelocityY) / dt)) }
            lastX = support.x; lastY = support.y; supportVelocityX = vx; supportVelocityY = vy; hasSupportVelocity = true
        } else { forget(unposed ? nil : support) }
        let omega = 2 * Double.pi * (input.hz ?? RigArmDynamics.pendulumHz) * (1 + Double(outward.rawValue) * 0.04)
        let reach = support.flatMap { $0.reach > 0 ? $0.reach : nil } ?? .infinity, world = state + roll
        let inertia = (input.inertiaGain ?? RigArmDynamics.inertiaGain) * (ax * cos(world) + ay * sin(world)) / reach
        let acceleration = -omega * omega * (state - target) - 2 * (input.damping ?? RigArmDynamics.pendulumDamping) * omega * velocity + inertia
        velocity += acceleration * dt; state += velocity * dt
        if !state.isFinite || !velocity.isFinite { state = target; velocity = 0 }
        return output(target: target,slack: input.slack)
    }
    private mutating func output(target: Double, slack: Double?) -> Double {
        var value = state
        let outwardSign = Double(outward.rawValue), away = (value - target) * outwardSign
        if let slack, slack > 0, away > 0 { value = target + outwardSign * slack * tanh(away / slack) }
        angle = maximum * tanh(value / maximum); return angle
    }
    private mutating func forget(_ support: RigArmDynamics.Support?) {
        hasSupportVelocity = false; supportVelocityX = 0; supportVelocityY = 0
        hasSupport = support.map { $0.x.isFinite && $0.y.isFinite } ?? false
        if let support, hasSupport == true { lastX = support.x; lastY = support.y }
    }
}
/// Softer than the arm; gravity pulls the sleeve toward vertical while it trails a swing.
public struct RigArmDrape: Codable, Sendable {
    public private(set) var angle = 0.0
    private var state = 0.0, velocity = 0.0, initialized = false
    private let maximum: Double
    public init() throws { maximum = try RigArmDynamics.maximumRadians() }
    @discardableResult public mutating func step(armAngle: Double, bodyRoll: Double, dynamic: Bool, elapsed: Double) -> Double {
        let target = RigArmDynamics.finite(armAngle) * (1 - 0.3) - RigArmDynamics.finite(bodyRoll) * 0.3
        let dt = elapsed.isFinite ? max(0,elapsed) : 0
        if !initialized || !dynamic { initialized = true; state = target; velocity = 0 }
        else {
            let omega = 2 * Double.pi * 0.85
            velocity += (-omega * omega * (state - target) - 2 * 0.35 * omega * velocity) * dt; state += velocity * dt
            if !state.isFinite || !velocity.isFinite { state = target; velocity = 0 }
        }
        angle = maximum * tanh(state / maximum); return angle
    }
}

/// armPendulum.ts::ArmSegment. The result is relative to the segment above it.
public struct RigArmSegment: Codable, Sendable {
    public struct Tuning: Codable, Sendable {
        public let hz, damping, sag, maxBend: Double
        public static let forearm = Self(hz: 1.6,damping: 0.4,sag: 0.3,maxBend: 0.35)
        public static let hand = Self(hz: 2.4,damping: 0.45,sag: 0.25,maxBend: 0.22)
        /// A forearm coming forward is lifted, not swung; driven by its `bend` target, 0 to 1.
        public static let reach = Self(hz: 1.4,damping: 0.8,sag: 0,maxBend: 1)
    }
    private var state = 0.0, velocity = 0.0, initialized = false
    private let tuning: Tuning
    public init(tuning: Tuning) { self.tuning = tuning }
    @discardableResult public mutating func step(aboveAngle: Double, bodyRoll: Double, dynamic: Bool, elapsed: Double, bend: Double = 0) -> Double {
        let above = RigArmDynamics.finite(aboveAngle)
        let target = above * (1 - tuning.sag) - RigArmDynamics.finite(bodyRoll) * tuning.sag + RigArmDynamics.finite(bend)
        let dt = elapsed.isFinite ? max(0,elapsed) : 0
        if !initialized || !dynamic { initialized = true; state = target; velocity = 0 }
        else {
            let omega = 2 * Double.pi * tuning.hz
            velocity += (-omega * omega * (state - target) - 2 * tuning.damping * omega * velocity) * dt
            state += velocity * dt
            if !state.isFinite || !velocity.isFinite { state = target; velocity = 0 }
        }
        return min(tuning.maxBend,max(-tuning.maxBend,state - above))
    }
}
