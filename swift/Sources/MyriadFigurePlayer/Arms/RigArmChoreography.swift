import Foundation

/// armChoreography.ts: one arm leads; the other follows, with a share of a lift at the elbow.
public struct RigArmChoreography: Codable, Sendable {
    public enum Side: String, Codable, Sendable { case left = "L", right = "R" }
    public struct Intent: Codable, Sendable {
        public var open, sway, headTurn: Double
        public var dynamic: Bool
        public init(open: Double, sway: Double, headTurn: Double, dynamic: Bool) {
            self.open = open; self.sway = sway; self.headTurn = headTurn; self.dynamic = dynamic
        }
        public init(driver: RigDriver) {
            self.init(open: driver.armY,sway: driver.armPos,headTurn: driver.angleX,dynamic: driver.phys)
        }
    }
    /// `reach`: how far the forearm comes up toward the viewer, 0 hanging to 1.
    public struct SideIntent: Codable, Sendable { public var open = 0.0, bend = 0.0, reach = 0.0 }
    public struct DirectedIntent: Sendable { public let open, bend, reach, sway: Double }
    /// HANGING_ARM (armChoreography.ts:42, 8e7eab307): what a standing figure's arm is asked to do: hang at its side and go
    /// as the body carries it. A full-body 2D idle never lifts, swings or reaches its arms on their own, and a lifted
    /// sleeve on a figure reads as flailing.
    public static let hanging = DirectedIntent(open: 0,bend: 0,reach: 0,sway: 0)
    /// With an elbow, 40% of a lift leaves the shoulder; the forearm turns out this far and mostly comes forward.
    public static let elbowFlex = 0.18, elbowReach = 0.8
    /// Current armChoreography.ts:44: replace shoulder and elbow recruitment together.
    public static func directed(automatic: SideIntent,automaticSway: Double,raise: Double,swing: Double,raiseShare: Double,swingShare: Double,elbow: Bool) -> DirectedIntent {
        let directedOpen = raise * (elbow ? 0.6 : 1),directedBend = elbow ? raise * elbowFlex : 0,directedReach = elbow ? forwardReach(raise) : 0
        return .init(open: automatic.open * (1 - raiseShare) + directedOpen,bend: automatic.bend * (1 - raiseShare) + directedBend,
                     reach: min(1,automatic.reach * (1 - raiseShare) + directedReach),sway: automaticSway * (1 - swingShare) + swing)
    }
    /// A lift brings the forearm forward; drawing the arms in does not push it back.
    private static func forwardReach(_ lift: Double) -> Double { max(0,min(1,RigArmDynamics.finite(lift) * elbowReach)) }
    public private(set) var left = SideIntent(), right = SideIntent()
    private var lead: Side?, follower = Side.left, followed = 0.0, initialized = false, nextLead = Side.right
    public init() {}
    public mutating func step(_ intent: Intent, elbowLeft: Bool, elbowRight: Bool, elapsed: Double) {
        let open = RigArmDynamics.finite(intent.open), size = abs(open)
        if lead == nil, size >= 0.08 {
            lead = chooseLead(intent); follower = lead == .left ? .right : .left
        } else if lead != nil, size < 0.03 { lead = nil }
        let followTarget = lead == nil ? open : open * 0.4
        let dt = elapsed.isFinite ? max(0,elapsed) : 0
        if !initialized || !intent.dynamic { initialized = true; followed = followTarget }
        else { followed += (followTarget - followed) * (1 - exp(-dt / 0.25)) }
        for side in [Side.left,.right] {
            let lift = side == follower ? followed : open
            let elbow = side == .left ? elbowLeft : elbowRight
            let out = SideIntent(open: lift * (elbow ? 0.6 : 1),bend: elbow ? lift * Self.elbowFlex : 0,reach: elbow ? Self.forwardReach(lift) : 0)
            if side == .left { left = out } else { right = out }
        }
    }
    private mutating func chooseLead(_ intent: Intent) -> Side {
        let head = RigArmDynamics.finite(intent.headTurn), sway = RigArmDynamics.finite(intent.sway)
        let chosen = abs(head) >= 0.05 ? (head > 0 ? Side.right : .left) : abs(sway) >= 0.1 ? (sway > 0 ? .right : .left) : nextLead
        nextLead = chosen == .left ? .right : .left
        return chosen
    }
}
