import Foundation

/// irisRebound.ts: when a lid snaps open or the eyes go wide the iris dips, swells and bounces back a few times, its
/// middle (the pupil) more than its rim; a darting gaze squashes and stretches it a little, keeping its area. Its main
/// highlight, in a layer of its own, rides up as the iris swells, glints larger and smaller, and trails a darting gaze.
/// The player supplies elapsed time.
public struct RigIrisRebound: Codable, Sendable {
    /// A soft, slow body (about three and a half bounces a second); a widening jolts it further; the gaze; the highlight's drift.
    static let lidTuning = RigJellyVolume.Tuning(hz: 3.6, damping: 0.2, gain: 0.12, stretchLimit: 0.06, swayLimit: 0)
    static let wideTuning = RigJellyVolume.Tuning(hz: 3.6, damping: 0.2, gain: 0.32, stretchLimit: 0.08, swayLimit: 0)
    static let gazeTuning = RigJellyVolume.Tuning(hz: 6.5, damping: 0.26, gain: 0.19, stretchLimit: 0.04, swayLimit: 0)
    static let driftTuning = RigJellyVolume.Tuning(hz: 5, damping: 0.3, gain: 0.3, stretchLimit: 0.02, swayLimit: 0.02)
    /// A wide eye opens further; an iris swells taller than wide, dips half as far as it swells, its pupil 2.5 times as
    /// much; the highlight rises 1.1 (half eye widths) and glints 2 times larger for each unit of swell; eyes relaxing
    /// from wide ease back over 0.4 s; below 1e-3 the wobble is gone to the eye.
    static let wideTravel = 0.3, swellAcross = 0.7, swellDown = 1.3, dip = 0.5, pupilSwell = 2.5
    static let highlightRise = 1.1, highlightGlint = 2.0, wideRelax = 0.4, rest = 1e-3

    public private(set) var x = 1.0, y = 1.0
    /// How much more its middle swells than its rim, as a share of the rim's distance from the centre.
    public private(set) var swell = 0.0
    /// The highlight's own move (in half the eye's width, down positive) and scale about its centre.
    public private(set) var highlightX = 0.0, highlightY = 0.0, highlightScale = 1.0
    private var lid = RigJellyVolume(tuning: Self.lidTuning)
    private var wide = RigJellyVolume(tuning: Self.wideTuning)
    private var gazeX = RigJellyVolume(tuning: Self.gazeTuning)
    private var gazeY = RigJellyVolume(tuning: Self.gazeTuning)
    private var drift = RigJellyVolume(tuning: Self.driftTuning)
    /// How wide the eyes are, as the springs feel it: at once going wide, slowly coming back.
    private var wideFelt = 0.0
    public init() {}
    /// This frame's wobble, as the eye layers take it.
    public var frame: RigIrisReboundFrame { .init(x: x, y: y, swell: swell, highlightX: highlightX, highlightY: highlightY, highlightScale: highlightScale) }
    private enum CodingKeys: String, CodingKey { case x, y, swell, highlightX, highlightY, highlightScale, lid, wide, gazeX, gazeY, drift, wideFelt }
    public init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        // Springs saved before the iris swelled (no `wide`) have no compatible history; restart at rest.
        guard c.contains(.wide) else { return }
        x = try c.decode(Double.self,forKey: .x); y = try c.decode(Double.self,forKey: .y); swell = try c.decode(Double.self,forKey: .swell)
        highlightX = try c.decode(Double.self,forKey: .highlightX); highlightY = try c.decode(Double.self,forKey: .highlightY); highlightScale = try c.decode(Double.self,forKey: .highlightScale)
        lid = try c.decode(RigJellyVolume.self,forKey: .lid); wide = try c.decode(RigJellyVolume.self,forKey: .wide)
        gazeX = try c.decode(RigJellyVolume.self,forKey: .gazeX); gazeY = try c.decode(RigJellyVolume.self,forKey: .gazeY)
        drift = try c.decode(RigJellyVolume.self,forKey: .drift); wideFelt = try c.decode(Double.self,forKey: .wideFelt)
    }
    /// basicDriving.ts:186 (f01875a): a sticker face (maniac, silly, lovestruck) past STICKER_EYES (0.03) has her eyes, and
    /// her irises hold still (`step`'s `suppressed`): her sticker faces as aimed at (`working`), each blocked by how far her
    /// special eyes (dizzy, squeezed, crying) are aimed at (`resolveAnime25DStickerTargets`), or as drawn now
    /// (`current`); or her special eyes, aimed at or drawn. (As `Math.max` does, one drawn or special one aimed at that is
    /// NaN leaves them NaN, which has no sticker face.)
    public static func stickerHasEyes(current: RigDriver, working: RigDriver) -> Bool {
        func unit(_ v: Double) -> Double { v.isFinite ? Swift.min(1,Swift.max(0,v)) : 0 }
        let special: [KeyPath<RigDriver,Double>] = [\.eyeCry, \.eyeDizzy, \.eyeSqueeze], faces: [KeyPath<RigDriver,Double>] = [\.maniac, \.silly, \.lovestruck]
        let blocker = 1 - special.map { unit(working[keyPath: $0]) }.reduce(0,Swift.max)
        let all = faces.map { unit(working[keyPath: $0]) * blocker } + (faces + special).map { current[keyPath: $0] } + special.map { working[keyPath: $0] }
        return all.reduce(0) { $0.isNaN || $1.isNaN ? .nan : Swift.max($0,$1) } > stickerEyes
    }
    static let stickerEyes = 0.03
    /// `eyeOpen` is how open the eye is drawn now, `eyeX/Y` where it looks; `suppressed` holds the iris still under
    /// effects that redraw the eye (`stickerHasEyes`).
    public mutating func step(elapsed: Double, eyeOpen: Double, eyeWide: Double, eyeX: Double, eyeY: Double, suppressed: Bool) {
        let wideNow = eyeWide.isFinite ? eyeWide : 0
        let dt = elapsed.isFinite ? max(0, elapsed) : 0
        wideFelt = suppressed || wideNow >= wideFelt ? wideNow : wideFelt + (wideNow - wideFelt) * (1 - exp(-dt / Self.wideRelax))
        lid.step(anchorX: 0,anchorY: eyeOpen + Self.wideTravel * wideFelt,axisX: 0,axisY: 1,length: 1,elapsed: elapsed,dynamic: !suppressed)
        wide.step(anchorX: 0,anchorY: wideFelt,axisX: 0,axisY: 1,length: 1,elapsed: elapsed,dynamic: !suppressed)
        gazeX.step(anchorX: eyeX,anchorY: 0,axisX: 1,axisY: 0,length: 1,elapsed: elapsed,dynamic: !suppressed)
        gazeY.step(anchorX: 0,anchorY: eyeY,axisX: 0,axisY: 1,length: 1,elapsed: elapsed,dynamic: !suppressed)
        drift.step(anchorX: eyeX,anchorY: eyeY,axisX: 0,axisY: 1,length: 1,elapsed: elapsed,dynamic: !suppressed)
        // The lid and the widening swell it all round; the gaze stretches it one way and narrows it the other.
        let wobble = lid.stretch + wide.stretch
        let bulge = wobble < 0 ? Self.dip * wobble : wobble
        let vertical = 1 + gazeY.stretch, horizontal = 1 + gazeX.stretch
        x = (horizontal / vertical) * (1 + Self.swellAcross * bulge)
        y = (vertical / horizontal) * (1 + Self.swellDown * bulge)
        swell = Self.pupilSwell * bulge
        // Hung below the gaze, the drift's sideways lean points away from where it went.
        highlightX = -drift.sway
        highlightY = drift.stretch - Self.highlightRise * bulge
        highlightScale = 1 + Self.highlightGlint * bulge
        // The iris and its highlight come to rest each on its own.
        if abs(x - 1) < Self.rest && abs(y - 1) < Self.rest && abs(swell) < Self.rest { x = 1; y = 1; swell = 0 }
        if abs(highlightX) < Self.rest && abs(highlightY) < Self.rest && abs(highlightScale - 1) < Self.rest { highlightX = 0; highlightY = 0; highlightScale = 1 }
    }
}

/// driverComposition.ts `stepAnime25DBlink`: the quarter-second blink, applied after driver response smoothing. Most
/// blinks near three seconds apart, now and then a quick one, sometimes a long stare (`interval`); one lid trails the
/// other by up to 0.01 s; lids already low blink slower and less often, eyes held wide less often still.
public struct RigBlinkMotion: Codable, Sendable {
    /// The lids as asked before the blink (`eyeOpenL/R`, which it closes) and how wide the eyes are held.
    public struct Eyes: Codable, Sendable {
        public var eyeOpenL, eyeOpenR: Double
        public var eyeWide: Double
        public init(eyeOpenL: Double = 1, eyeOpenR: Double = 1, eyeWide: Double = 0) {
            self.eyeOpenL = eyeOpenL; self.eyeOpenR = eyeOpenR; self.eyeWide = eyeWide
        }
        private enum CodingKeys: String, CodingKey { case eyeOpenL, eyeOpenR, eyeWide }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            eyeOpenL = try c.decode(Double.self, forKey: .eyeOpenL); eyeOpenR = try c.decode(Double.self, forKey: .eyeOpenR)
            eyeWide = try c.decodeIfPresent(Double.self, forKey: .eyeWide) ?? 0
        }
    }
    static let close = 0.07, shut = 0.04, open = 0.16
    /// A whole waking blink, seconds.
    public static let seconds = close + shut + open
    /// A double blink leaves the eye open this long between the two.
    static let doubleGap = 0.12
    /// The two lids of one blink part by at most this: less than a frame, even at 30 fps.
    static let lag = 0.01
    /// A drowsy blink runs up to this much slower, and comes this much less often; eyes held wide this much less often.
    static let drowsySlower = 0.8, drowsyRarer = 0.5, staringRarer = 0.6

    public private(set) var activeSeconds: Double
    public private(set) var nextAtSeconds: Double
    /// This blink's: how far the right lid trails the left (negative, the left trails) and how much slower than a
    /// waking blink it runs. Set as each blink starts.
    public private(set) var lagSeconds: Double?
    public private(set) var pace: Double?
    public init(activeSeconds: Double = -1, nextAtSeconds: Double) {
        self.activeSeconds = activeSeconds; self.nextAtSeconds = nextAtSeconds
    }

    /// Seconds to the next blink from one draw (`blinkInterval`): most near three seconds apart, now and then a quick
    /// one, sometimes a long stare, drawn out further when drowsy or staring.
    public static func interval(draw: Double, eyes: Eyes) -> Double {
        let d = draw.isFinite ? max(0, min(1, draw)) : 0.5
        let spread = max(1.2, min(8, 2.8 * pow((d + 0.02) / (1.02 - d), 0.3)))
        return spread * (1 + drowsyRarer * drowsiness(eyes) + staringRarer * smoothUnit(eyes.eyeWide))
    }

    /// How drowsy the eyes look: lids held well down, before any blink (a narrowed, sceptical look is not drowsy).
    static func drowsiness(_ eyes: Eyes) -> Double { smoothUnit((0.7 - max(eyes.eyeOpenL, eyes.eyeOpenR)) / 0.4) }

    static func smoothUnit(_ value: Double) -> Double {
        let b = value.isFinite ? max(0, min(1, value)) : 0
        return b * b * (3 - 2 * b)
    }

    /// How open a lid is `elapsed` into a blink run `pace` times slower than a waking one.
    static func open(_ elapsed: Double, pace: Double) -> Double {
        let close = Self.close * pace, shut = Self.shut * pace, open = Self.open * pace
        if elapsed <= 0 { return 1 }
        if elapsed < close { let t = elapsed / close; return 1 - t * t }
        if elapsed < close + shut { return 0 }
        if elapsed < close + shut + open { let t = (elapsed - close - shut) / open; return 1 - (1 - t) * (1 - t) }
        return 1
    }

    /// Blinks now, taking in the next `step`'s frame, then on its own pace again (basicDriving.ts `blinkNow`).
    public mutating func blinkNow(time: Double, eyes: Eyes, random: () -> Double = { Double.random(in: 0..<1) }) {
        activeSeconds = 0
        nextAtSeconds = time + Self.interval(draw: random(), eyes: eyes)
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
                nextAtSeconds = time + Self.interval(draw: random(), eyes: target)
                if random() < 0.18 {
                    let pace = 1 + Self.drowsySlower * Self.drowsiness(target)
                    nextAtSeconds = time + Self.seconds * pace + Self.doubleGap
                }
            }
            if activeSeconds < 0 { return }
        }
        if activeSeconds == 0 || pace == nil || lagSeconds == nil {
            // Which lid trails, and by how much, from the moment: no draw of its own.
            let phase = ((time * 7.31).truncatingRemainder(dividingBy: 1) + 1).truncatingRemainder(dividingBy: 1)
            lagSeconds = Self.lag * (phase * 2 - 1)
            pace = 1 + Self.drowsySlower * Self.drowsiness(target)
        }
        activeSeconds += elapsed
        let pace = self.pace ?? 1, lag = lagSeconds ?? 0
        let openL = Self.open(activeSeconds - max(0, -lag), pace: pace)
        let openR = Self.open(activeSeconds - max(0, lag), pace: pace)
        if activeSeconds >= Self.seconds * pace + abs(lag) { activeSeconds = -1 }
        target.eyeOpenL = min(target.eyeOpenL, openL); target.eyeOpenR = min(target.eyeOpenR, openR)
    }
}
