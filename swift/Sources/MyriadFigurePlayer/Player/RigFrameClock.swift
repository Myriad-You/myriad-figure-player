import Foundation

/// frameClock.ts and player.ts tick: elapsed time advances fully, physics catches up at most 0.25 s.
public struct RigFrameClock: Codable, Sendable {
    public private(set) var time = 0.0
    public init() {}
    public struct Frame: Codable, Sendable {
        public let elapsed, catchup, stepSeconds: Double
        public let substepTimes: [Double]
        public var dropped: Bool { elapsed > 0.05 }
    }
    public mutating func advance(_ delta: Double) -> Frame {
        let elapsed = delta.isFinite ? max(0.001,delta) : 0.001
        let catchup = min(max(0.001,elapsed),0.25), count = max(1,Int(ceil(catchup / 0.05)))
        let dt = catchup / Double(count)
        time += elapsed - catchup
        var times: [Double] = []; times.reserveCapacity(count)
        for _ in 0..<count { time += dt; times.append(time) }
        return Frame(elapsed: elapsed,catchup: catchup,stepSeconds: dt,substepTimes: times)
    }
}
/// Prediction is only for already-scheduled semantic controllers, never for unscheduled external input.
public enum RigScheduledMotion {
    public static func predictedTime(_ time: Double, responseScale: Double = 1) -> Double {
        let now = time.isFinite ? max(0,time) : 0, scale = responseScale.isFinite && responseScale > 0 ? responseScale : 1
        return now + 0.0167 + 0.0233 / scale
    }
    public static func monotonicTime(previous: Double, time: Double, responseScale: Double = 1) -> Double {
        let next = predictedTime(time,responseScale: responseScale)
        return previous.isFinite ? max(previous,next) : next
    }
    /// idleBreath.ts; this is an additive pose which still passes through occupancy arbitration.
    public static func breath(time: Double) -> RigMotionOffset {
        let t = time.isFinite ? time : 0
        var p = RigMotionOffset()
        p.angleX = 0.13 * sin(t * 0.42) + 0.05 * sin(t * 1.13)
        p.angleY = 0.08 * sin(t * 0.31 + 1.7); p.angleZ = 0.1 * sin(t * 0.23 + 0.5)
        p.body = 0.16 * sin(t * 0.19 + 2.1)
        return p
    }
}
