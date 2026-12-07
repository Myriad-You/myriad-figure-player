import Foundation

/// irisRebound.ts: lid and gaze driven volume springs; the player supplies elapsed time.
public struct RigIrisRebound: Codable, Sendable {
    public private(set) var x = 1.0, y = 1.0
    private var lid = RigJellyVolume(tuning: .init(hz: 6,damping: 0.24,gain: 0.75,stretchLimit: 0.055,swayLimit: 0))
    private var gazeX = RigJellyVolume(tuning: .init(hz: 6.5,damping: 0.26,gain: 0.19,stretchLimit: 0.04,swayLimit: 0))
    private var gazeY = RigJellyVolume(tuning: .init(hz: 6.5,damping: 0.26,gain: 0.19,stretchLimit: 0.04,swayLimit: 0))
    public init() {}
    private enum CodingKeys: String, CodingKey { case x, y, lid, gazeX, gazeY }
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        // The earlier analytic rebound has no compatible spring history; restart at rest.
        if c.contains(.lid) || c.contains(.gazeX) || c.contains(.gazeY) {
            x = try c.decode(Double.self,forKey: .x); y = try c.decode(Double.self,forKey: .y)
            lid = try c.decode(RigJellyVolume.self,forKey: .lid)
            gazeX = try c.decode(RigJellyVolume.self,forKey: .gazeX); gazeY = try c.decode(RigJellyVolume.self,forKey: .gazeY)
        } else {
            _ = try c.decode(Double.self,forKey: .x); _ = try c.decode(Double.self,forKey: .y)
        }
    }
    public mutating func step(elapsed: Double, eyeOpen: Double, eyeWide: Double, eyeX: Double, eyeY: Double, suppressed: Bool) {
        lid.step(anchorX: 0,anchorY: eyeOpen + 0.3 * eyeWide,axisX: 0,axisY: 1,length: 1,elapsed: elapsed,dynamic: !suppressed)
        gazeX.step(anchorX: eyeX,anchorY: 0,axisX: 1,axisY: 0,length: 1,elapsed: elapsed,dynamic: !suppressed)
        gazeY.step(anchorX: 0,anchorY: eyeY,axisX: 0,axisY: 1,length: 1,elapsed: elapsed,dynamic: !suppressed)
        let vertical = 1 + lid.stretch + gazeY.stretch, horizontal = 1 + gazeX.stretch
        x = horizontal / vertical; y = vertical / horizontal
        if abs(x - 1) < 2e-4 && abs(y - 1) < 2e-4 { x = 1; y = 1 }
    }
}

/// driverComposition.ts: apply the quarter-second blink after driver response smoothing.
public struct RigBlinkMotion: Codable, Sendable {
    public struct Eyes: Codable, Sendable {
        public var eyeOpenL, eyeOpenR: Double
        public init(eyeOpenL: Double = 1, eyeOpenR: Double = 1) { self.eyeOpenL = eyeOpenL; self.eyeOpenR = eyeOpenR }
    }
    public private(set) var activeSeconds: Double
    public private(set) var nextAtSeconds: Double
    public init(activeSeconds: Double = -1, nextAtSeconds: Double) {
        self.activeSeconds = activeSeconds; self.nextAtSeconds = nextAtSeconds
    }
    /// Finite clock/elapsed inputs and random samples in 0...1 are supplied by the player.
    public mutating func step(target: inout Eyes, time: Double, elapsed: Double, enabled: Bool, suppressed: Bool,
                              random: () -> Double = { Double.random(in: 0..<1) }) {
        // Finish a blink already in progress even when automation becomes disabled/suppressed.
        if suppressed || !enabled {
            if suppressed { nextAtSeconds = time + 1.8 }
            if activeSeconds < 0 { return }
        } else {
            if activeSeconds < 0 && time > nextAtSeconds {
                activeSeconds = 0
                nextAtSeconds = time + 1.6 + random() * 3.8
                if random() < 0.18 { nextAtSeconds = time + (0.07 + 0.04 + 0.16) + 0.12 }
            }
            if activeSeconds < 0 { return }
        }
        activeSeconds += elapsed
        var open = 1.0
        if activeSeconds < 0.07 { let t = activeSeconds / 0.07; open = 1 - t * t }
        else if activeSeconds < 0.07 + 0.04 { open = 0 }
        else if activeSeconds < 0.07 + 0.04 + 0.16 { let t = (activeSeconds - 0.07 - 0.04) / 0.16; open = 1 - (1 - t) * (1 - t) }
        else { activeSeconds = -1 }
        target.eyeOpenL = min(target.eyeOpenL,open); target.eyeOpenR = min(target.eyeOpenR,open)
    }
}
