import Foundation

/// A fixed-length particle ribbon from hairChain.ts. Particles integrate in Double;
/// the visible displacement samples retain the upstream Float32 storage boundary.
public struct RigHairChain: Codable, Sendable {
    public struct Tuning: Codable, Sendable {
        public var omega, damping, carry, tipStiffness, drag: Double
        /// hairChain.ts:33 `hang` (9619330da): radians the way the lock hangs turns from as drawn. Gravity stays down while
        /// the head tilts, so a lock carried round with the head hangs back toward the vertical, as a 2D rig's physics turns
        /// its gravity by the input angle. Nil hangs as drawn.
        public var hang: Double?
        /// hairChain.ts:39 `limit` (71eb59534): the furthest a link swings from the way the lock hangs, radians, as
        /// A 2D rig's physics output stops at its parameter's range. Nil is π: no limit.
        public var limit: Double?
        public init(omega: Double, damping: Double, carry: Double, tipStiffness: Double, drag: Double, hang: Double? = nil, limit: Double? = nil) {
            self.omega = omega; self.damping = damping; self.carry = carry; self.tipStiffness = tipStiffness; self.drag = drag; self.hang = hang; self.limit = limit
        }
    }
    public let links: Int
    public let linkLength, restX, restY: Double
    public private(set) var x, y, vx, vy: [Double]
    public private(set) var offsetX, offsetY: [Float]
    public private(set) var settled: Bool
    /// Steps left that hang the lock still the way it hangs now, from where they find its root (hairChain.ts `hanging`):
    /// a lock made for a package taken in place of another starts as it would hang there, not as drawn, and its root
    /// found on the first step, on bones not yet posed, is not taken for a swing.
    public internal(set) var hanging = 0

    public init(rootX: Double, rootY: Double, tipX: Double, tipY: Double, links: Double) throws {
        guard [rootX,rootY,tipX,tipY,links].allSatisfy(\.isFinite), links <= 4096 else { throw FigureError.invalid(String(localized: "rigAsset.error.hairChainParameters", defaultValue: "发束链参数无效")) }
        let count = links < 1 ? 1 : Int(floor(links + 0.5)), length = Self.hypot(tipX - rootX,tipY - rootY)
        guard length.isFinite else { throw FigureError.invalid(String(localized: "rigAsset.error.hairChainLength", defaultValue: "发束链长度无效")) }
        self.links = count; linkLength = (length > 1e-6 ? length : 1) / Double(count)
        restX = length > 1e-6 ? (tipX - rootX) / length : 0
        restY = length > 1e-6 ? (tipY - rootY) / length : 1
        x = .init(repeating: 0,count: count + 1); y = x; vx = x; vy = x
        offsetX = .init(repeating: 0,count: count + 1); offsetY = offsetX; settled = false
    }
    public var valid: Bool {
        links > 0 && links <= 4096 && linkLength.isFinite && linkLength > 0 && restX.isFinite && restY.isFinite &&
        [x,y,vx,vy].allSatisfy { $0.count == links + 1 && $0.allSatisfy(\.isFinite) } &&
        [offsetX,offsetY].allSatisfy { $0.count == links + 1 && $0.allSatisfy(\.isFinite) }
    }
    /// How fast the tip moves against the root, in canvas pixels per second: 0 for a lock at rest or
    /// carried rigidly with the head. Native frame pacing reads it (`RigFramePacing`); motion does not.
    public var swing: Double {
        guard links > 0, vx.count == links + 1, vy.count == links + 1 else { return 0 }
        let speed = Self.hypot(vx[links] - vx[0],vy[links] - vy[0])
        return speed.isFinite ? speed : 0
    }
    private enum CodingKeys: String, CodingKey { case links, linkLength, restX, restY, x, y, vx, vy, offsetX, offsetY, settled, hanging }
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        links = try c.decode(Int.self,forKey: .links); linkLength = try c.decode(Double.self,forKey: .linkLength)
        restX = try c.decode(Double.self,forKey: .restX); restY = try c.decode(Double.self,forKey: .restY)
        x = try c.decode([Double].self,forKey: .x); y = try c.decode([Double].self,forKey: .y)
        vx = try c.decode([Double].self,forKey: .vx); vy = try c.decode([Double].self,forKey: .vy)
        offsetX = try c.decode([Float].self,forKey: .offsetX); offsetY = try c.decode([Float].self,forKey: .offsetY)
        settled = try c.decode(Bool.self,forKey: .settled)
        // (A chain stored before it hangs as ever.)
        hanging = try c.decodeIfPresent(Int.self,forKey: .hanging) ?? 0
        guard valid else { throw FigureError.invalid(String(localized: "rigAsset.error.hairChainStorage", defaultValue: "发束链存储无效")) }
    }
    public mutating func reset(rootX: Double, rootY: Double) {
        guard rootX.isFinite, rootY.isFinite else { return }
        for i in 0...links {
            x[i] = rootX + restX * linkLength * Double(i); y[i] = rootY + restY * linkLength * Double(i)
            vx[i] = 0; vy[i] = 0; offsetX[i] = 0; offsetY[i] = 0
        }
        settled = true
    }
    public mutating func step(rootX: Double, rootY: Double, tuning: Tuning, windX: Double, elapsed: Double) {
        guard rootX.isFinite, rootY.isFinite else { return }
        // The lock hangs along its drawn direction turned by the hang (`hang ? … : …`: 0 and NaN hang as drawn).
        let hang = tuning.hang ?? 0, hangs = hang != 0 && !hang.isNaN
        let restX = hangs ? self.restX * cos(hang) - self.restY * sin(hang) : self.restX
        let restY = hangs ? self.restX * sin(hang) + self.restY * cos(hang) : self.restY
        if hanging > 0 {
            hanging -= 1
            for i in 0...links {
                x[i] = rootX + restX * linkLength * Double(i); y[i] = rootY + restY * linkLength * Double(i); vx[i] = 0; vy[i] = 0
            }
            settled = true; writeOffsets(); return
        }
        if !settled || Self.hypot(rootX - x[0],rootY - y[0]) > linkLength * Double(links) * 0.5 { reset(rootX: rootX,rootY: rootY); return }
        guard elapsed.isFinite, elapsed > 0 else { return }
        let bounded = min(elapsed,0.05), steps = max(1,Int(ceil(bounded / (1 / 240.0)))), h = bounded / Double(steps)
        let limit = tuning.limit ?? .pi
        let startX = x[0], startY = y[0]
        // Preserve JavaScript Math.max/min propagation of NaN, so poisoned tuning
        // reaches the final reset check instead of silently changing its meaning.
        let omega = tuning.omega.isNaN ? Double.nan : max(0,tuning.omega)
        let carry = tuning.carry.isNaN ? Double.nan : max(0,min(1,tuning.carry))
        for step in 1...steps {
            let t = Double(step) / Double(steps), nextRootX = startX + (rootX - startX) * t, nextRootY = startY + (rootY - startY) * t
            vx[0] = (nextRootX - x[0]) / h; vy[0] = (nextRootY - y[0]) / h; x[0] = nextRootX; y[0] = nextRootY
            var parentX = restX, parentY = restY
            for index in 1...links {
                let share = links > 1 ? Double(index - 1) / Double(links - 1) : 0
                let stiffness = omega * omega * (1 + (tuning.tipStiffness - 1) * share)
                let damping = 2 * tuning.damping * sqrt(stiffness.isNaN ? .nan : max(0,stiffness))
                let bend = atan2(parentY,parentX) - atan2(restY,restX), turn = Self.wrap(bend) * carry
                let cosine = cos(turn), sine = sin(turn), wantX = restX * cosine - restY * sine, wantY = restX * sine + restY * cosine
                let targetX = x[index - 1] + wantX * linkLength, targetY = y[index - 1] + wantY * linkLength
                let ax = stiffness * (targetX - x[index]) - damping * (vx[index] - vx[index - 1]) - tuning.drag * (vx[index] - vx[0]) + windX * (Double(index) / Double(links))
                let ay = stiffness * (targetY - y[index]) - damping * (vy[index] - vy[index - 1]) - tuning.drag * (vy[index] - vy[0])
                let beforeX = x[index], beforeY = y[index]
                vx[index] += ax * h; vy[index] += ay * h
                var nextX = beforeX + vx[index] * h, nextY = beforeY + vy[index] * h
                let dx = nextX - x[index - 1], dy = nextY - y[index - 1], distance = Self.hypot(dx,dy)
                if distance > 1e-9 {
                    // The link keeps its length, and swings no further than the limit.
                    var ux = dx / distance, uy = dy / distance
                    if limit < .pi {
                        let swing = atan2(restX * uy - restY * ux,restX * ux + restY * uy)
                        if abs(swing) > limit {
                            let held = (swing > 0 ? 1.0 : -1.0) * limit
                            ux = restX * cos(held) - restY * sin(held); uy = restX * sin(held) + restY * cos(held)
                        }
                    }
                    nextX = x[index - 1] + ux * linkLength; nextY = y[index - 1] + uy * linkLength
                }
                else { nextX = x[index - 1] + wantX * linkLength; nextY = y[index - 1] + wantY * linkLength }
                vx[index] = (nextX - beforeX) / h; vy[index] = (nextY - beforeY) / h; x[index] = nextX; y[index] = nextY
                parentX = (nextX - x[index - 1]) / linkLength; parentY = (nextY - y[index - 1]) / linkLength
            }
        }
        if !writeOffsets() { reset(rootX: rootX,rootY: rootY) }
    }
    /// writeHairChainOffsets: each particle's offset from the lock as drawn, carried rigidly (its hang shows); false if one
    /// is not finite.
    @discardableResult private mutating func writeOffsets() -> Bool {
        var finite = true
        for index in 0...links {
            let ox = x[index] - (x[0] + restX * linkLength * Double(index)), oy = y[index] - (y[0] + restY * linkLength * Double(index))
            if !ox.isFinite || !oy.isFinite { finite = false }
            offsetX[index] = Float(ox); offsetY[index] = Float(oy)
        }
        return finite
    }
    public func offset(along: Double) -> SIMD2<Double> {
        if along.isNaN { return .init(.nan,.nan) }
        let position = max(0,min(1,along)) * Double(links), index = min(links - 1,Int(floor(position))), t = position - Double(index)
        return .init(Double(offsetX[index]) + (Double(offsetX[index + 1]) - Double(offsetX[index])) * t,
                     Double(offsetY[index]) + (Double(offsetY[index + 1]) - Double(offsetY[index])) * t)
    }
    public func turn(along: Double) -> Double {
        if along.isNaN { return .nan }
        let position = max(0,min(1,along)) * Double(links) - 0.5
        let first = max(0,min(links - 1,Int(floor(position)))), second = min(links - 1,first + 1), t = max(0,min(1,position - Double(first)))
        let turn = linkTurn(first); return turn + Self.wrap(linkTurn(second) - turn) * t
    }
    private func linkTurn(_ link: Int) -> Double {
        let dx = x[link + 1] - x[link], dy = y[link + 1] - y[link]
        return dx == 0 && dy == 0 ? 0 : Self.wrap(atan2(dy,dx) - atan2(restY,restX))
    }
    private static func wrap(_ angle: Double) -> Double {
        if angle > .pi { return angle - 2 * .pi }; if angle < -.pi { return angle + 2 * .pi }; return angle
    }
    /// Match the current source runtime's two-argument Math.hypot operation order.
    /// Darwin hypot can differ by a Double ulp; subtracting the carried rest pose
    /// then exposes that difference in the chain's tiny Float32 displacements.
    private static func hypot(_ x: Double, _ y: Double) -> Double {
        let ax = abs(x), ay = abs(y)
        if ax.isInfinite || ay.isInfinite { return .infinity }
        if ax.isNaN || ay.isNaN { return .nan }
        let maximum = max(ax,ay)
        if maximum == 0 { return 0 }
        let a = ax / maximum, b = ay / maximum
        return sqrt(a * a + b * b) * maximum
    }
}
