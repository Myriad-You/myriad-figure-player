import Foundation

/// driving.ts: what moves her. The scene draws a driver (`current`), which a driving writes once per substep, with her
/// closed-eye drawings and her irises' rebound stepped beside it (the stage's shared state, `Anime25DStageShared`), and
/// answers the few questions her body, face and stickers ask besides.
public protocol RigDriving {
    /// What the driving measures of a package before it is bound.
    associatedtype Measured
    /// The driver the scene draws, before her head and body's weight (which the player lays over a copy of it).
    var current: RigDriver { get }
    /// Which of her two closed-eye drawings shows, as the driving steps it.
    var closedEyes: RigClosedEyePresentation { get }
    /// Her irises' rebound, as the driving steps it.
    var irisRebound: RigIrisRebound { get }
    /// One substep: writes `current` for `time` (seconds since she began), `elapsed` after the last.
    mutating func step(elapsed: Double, time: Double)
    /// How far the driving directs a body control (`torsoTurn`, `bodyLift`, `bodyPitch`, `armRaiseL`/`R`,
    /// `armSwingL`/`R`), 0 to 1: her body's own motion of it gives way by as much.
    func directedBodyWeight(_ control: RigDriver.Key) -> Double
    /// Opens her jaw a little wider than `mouthOpen` asks, 0 to 1 (`jawBoost`).
    var jawBoost: Double { get }
    /// This substep's motion of her sticker faces; nil draws them as authored, still.
    var stickerFaceMotion: RigStylizedSample? { get }
    /// How much of the sticker faces' head pulses moves her head, 0 to 1.
    var stickerFaceHeadShare: Double { get }
    /// How much of her silly face's own mouth is drawn, 0 to 1.
    var stickerMouthShare: Double { get }
    /// How strongly the thinking sticker shows, 0 to 1.
    var spinnerLevel: Double { get }
    /// Her frame was made: each tick.
    mutating func drawn()
    /// A tick ended (each late one).
    mutating func frame(dropped: Bool, cpuMs: Double?)
    /// Measures a package; changes nothing live.
    func measure(_ document: RigPlaybackDocument) -> Measured
    /// Takes a package measured with `measure`, with the limits her motion envelope puts on the pose, and the layers
    /// her closed-eye drawings are among.
    mutating func bind(_ measured: Measured, profile: RigMotionEnvelope.Profile, layers: [RigFeatureLayer])
    /// What the driving can move of a package once the scene has bound it (`measureCapabilities`); changes nothing live.
    func measureCapabilities(_ document: RigPlaybackDocument, body: RigBoundBody) -> [String]
    /// Takes what `measureCapabilities` gave.
    mutating func bindCapabilities(_ capabilities: [String])
}

/// What a driving that does not perform answers (`Anime25DDriving`'s optional parts): nothing directed, no jaw emphasis,
/// no sticker face motion (its head pulses' share a quarter), her silly face's mouth its own, no thinking sticker, and
/// nothing of a frame, a tick or a package's capabilities heeded.
extension RigDriving {
    public func directedBodyWeight(_ control: RigDriver.Key) -> Double { 0 }
    public var jawBoost: Double { 0 }
    public var stickerFaceMotion: RigStylizedSample? { nil }
    public var stickerFaceHeadShare: Double { 0.25 }
    public var stickerMouthShare: Double { 1 }
    public var spinnerLevel: Double { 0 }
    public mutating func drawn() {}
    public mutating func frame(dropped: Bool, cpuMs: Double?) {}
    public func measureCapabilities(_ document: RigPlaybackDocument, body: RigBoundBody) -> [String] { [] }
    public mutating func bindCapabilities(_ capabilities: [String]) {}
}

/// driving.ts `Anime25DBoundBody`: what the scene bound of her body that a driving may move.
public struct RigBoundBody: Sendable, Equatable {
    /// Her torso turns as a volume (its shell is on).
    public var torsoVolume: Bool
    /// The sides of the picture (`L`, `R`) whose arm swings as a modelled mesh.
    public var arms: [String]
    public init(torsoVolume: Bool, arms: [String]) { self.torsoVolume = torsoVolume; self.arms = arms }
}

/// basicDriving.ts `Anime25DBasicFigure`: whether she stands, and how much her head rides a turn of her torso.
public struct RigBasicFigure: Codable, Sendable, Equatable {
    public var standing: Bool
    public var headRidesBody: Double
    public init(standing: Bool, headRidesBody: Double) { self.standing = standing; self.headRidesBody = headRidesBody }
    /// `measureAnime25DBasicFigure`.
    public static func measure(_ document: RigPlaybackDocument) -> RigBasicFigure {
        RigBasicFigure(standing: document.anchors.groundY != nil,
                       headRidesBody: RigBodyTurnKeyforms.headRidesBody(share: RigBodyTurnKeyforms.bodyKeyShare(document), headKeyed: document.turnKeyforms != nil))
    }
}

/// basicDriving.ts `Anime25DBasicDriving`: the driving with no performance. `current` eases toward `target`, with her
/// idle sway, her own blinks, her crying mouth, her silly face's hold on her mouth and, while `target.mouse`
/// (`followPointer`) is on, her look following the pointer (`setPointer`). `target.rand` (`idleSway`) and
/// `target.blink` (`autoBlink`) switch the sway and the blinks; the scene reads the rest of the switches. `random`
/// (0 to 1) decides her blinks: the same draws, the same blinks.
public struct RigBasicDriving: RigDriving, Sendable {
    /// The driver `current` eases toward. Set it with `set`; written directly, it is not bounded.
    public var target: RigDriver
    public private(set) var current: RigDriver
    public private(set) var closedEyes = RigClosedEyePresentation()
    public private(set) var irisRebound = RigIrisRebound()
    /// What `current` was aimed at this substep.
    public private(set) var working: RigDriver
    public private(set) var figure = RigBasicFigure(standing: false, headRidesBody: 0)
    private var random: @Sendable () -> Double
    private var pointerX = 0.0, pointerY = 0.0, pointerInside = false, pointerAuthority = 0.0
    /// The sway's share and its eased weight (nil before the first step), and the weight's speed.
    private var swayShare: Double?, swayWeight = 0.0, swayVelocity = 0.0
    private var response = RigDriverResponse()
    private var gazeBlink = RigGazeBlink()
    private var blink = RigBlinkMotion(nextAtSeconds: 1.8)
    /// Her lids as the response left them, before the blink is laid over them.
    private var unblinkedL = 1.0, unblinkedR = 1.0
    private var profile = Self.open

    /// No directed pose, no jaw emphasis, no sticker face motion, no thinking sticker: nothing performs.
    public func directedBodyWeight(_ control: RigDriver.Key) -> Double { 0 }
    public var jawBoost: Double { 0 }
    public var stickerFaceMotion: RigStylizedSample? { nil }
    /// The head pulses' share while nothing performs; unread, as there is no sticker face motion.
    public var stickerFaceHeadShare: Double { 0.25 }
    /// Nothing talks over a sticker face: it owns the mouth.
    public var stickerMouthShare: Double { 1 }
    public var spinnerLevel: Double { 0 }

    /// How fast the pointer takes her head and eyes, and lets them go (per second); how much of her sway comes through
    /// while it leads her head; how fast the sway's share rises and falls, then the spring that eases it (Hz); past
    /// what a sticker face or special eye shuts out her blinks.
    static let pointerAttack = 16.0, pointerRelease = 5.5, pointerSwayShare = 0.1
    static let swayAttack = 18.0, swayRelease = 6.2, swayGateAttackHz = 8.0, swayGateReleaseHz = 4.5, stickerEyes = 0.03

    /// The envelope before a package is bound (`OPEN_MOTION_ENVELOPE`): every axis free.
    static let open = RigMotionEnvelope.Profile(highCollar: false, armMotion: true, pitch: .init(startsAt: 1, limit: 1), torso: .init(startsAt: 1, limit: 1),
                                                rigidArm: .init(startsAt: 1, limit: 1), headTurn: .init(startsAt: 1, limit: 1), headTilt: .init(startsAt: 1, limit: 1))

    /// Where it starts (`BASIC_DRIVER`): at rest, but not talking, since nothing here talks.
    public static var basic: RigDriver { var d = RigDriver(); d.talk = false; return d }

    /// Her blinks decided by `random`, each call a chance from 0 to 1.
    public init(random: @escaping @Sendable () -> Double = { Double.random(in: 0..<1) }) {
        self.random = random
        target = Self.basic; current = Self.basic; working = Self.basic
    }

    /// Writes some of `target` as `docs/driver.json` names them (a number also by its version 1 name), each bounded to
    /// its range; values that are not are dropped (`set`, `sanitizeDriverPatch`). A switch is set by its
    /// `docs/driver.json` name only, as the web's `set` takes it: by the name a version 1 pose wrote it under (`idle`,
    /// `phys`, `rand`, `blink`, `mouse`, `talk`; her own names for them here) it sets nothing.
    public mutating func set(_ patch: [String: JSONValue]) {
        var named: [String: JSONValue] = [:]
        for (name, value) in patch where !RigDriver.versionOneSwitches.contains(name) { named[RigDriver.versionOneName(name)] = value }
        target.apply(named)
    }

    /// Where the pointer is, −1…1 across and down the canvas, and whether it is over it at all (`setPointer`). Followed
    /// only while `target.mouse` is on; once it leaves, her look eases back to `target`.
    public mutating func setPointer(x: Double, y: Double, inside: Bool) {
        pointerInside = inside
        if !inside { return }
        pointerX = x.isFinite ? x : 0; pointerY = y.isFinite ? y : 0
    }

    /// Blinks now (`time`: the player's clock), then goes on blinking at her own pace.
    public mutating func blinkNow(time: Double) {
        let draw = random()
        blink.blinkNow(time: time, eyes: Self.eyes(target), random: { draw })
    }

    public mutating func step(elapsed dt: Double, time: Double) {
        let following = target.mouse
        let inside = following && pointerInside
        let wanted = inside ? 1.0 : 0
        pointerAuthority += (wanted - pointerAuthority) * (1 - exp(-(wanted > pointerAuthority ? Self.pointerAttack : Self.pointerRelease) * dt))
        // `prepareAnime25DWorkingTarget`: the pointer's pull on her head and eyes, by its authority.
        var working = target
        let amount = pointerAuthority.isFinite ? min(1, max(0, pointerAuthority)) : 0
        if following && amount > 0 {
            func pull(_ base: Double, _ tracked: Double) -> Double {
                let bounded = max(-1, min(1, tracked))
                // Full authority is the tracked value itself, not a lerp a float away from it.
                return amount >= 1 ? bounded : base + (bounded - base) * amount
            }
            working.angleX = pull(working.angleX, pointerX * 0.9); working.angleY = pull(working.angleY, -pointerY * 0.7)
            working.eyeX = pull(working.eyeX, pointerX * 1.2); working.eyeY = pull(working.eyeY, -pointerY * 0.8)
        }
        let stickers = Self.stickerTargets(working)
        addIdleSway(&working, elapsed: dt, time: time, wanted: target.rand ? (inside ? Self.pointerSwayShare : 1) : 0)
        Self.cryMouth(&working, currentCry: current.eyeCry, time: time, elapsed: dt)
        Self.stickerMouth(&working, ownership: Self.smoothUnit(stickers.silly) * stickerMouthShare)
        working.angleX += working.torsoTurn * figure.headRidesBody
        RigMotionEnvelope.project(&working, profile: profile)
        closedEyes.step(eyeOpenL: working.eyeOpenL, eyeOpenR: working.eyeOpenR, elapsed: dt)

        // The response eases her eyes as they would be without the blink; the blink is laid over what it gives.
        current.eyeOpenL = unblinkedL; current.eyeOpenR = unblinkedR
        response.step(current: &current, authored: target, target: working, elapsed: dt)
        unblinkedL = current.eyeOpenL; unblinkedR = current.eyeOpenR

        let suppressed = stickers.maniac > Self.stickerEyes || stickers.silly > Self.stickerEyes
        let blinking = blink.activeSeconds >= 0
        let random = self.random
        if gazeBlink.step(angleX: current.angleX, angleY: current.angleY, eyeX: current.eyeX, eyeY: current.eyeY, elapsed: dt, blinking: blinking, random: random),
           target.blink, !suppressed, !blinking {
            blinkNow(time: time)
        }
        var eyes = Self.eyes(current)
        blink.step(target: &eyes, time: time, elapsed: dt, enabled: target.blink, suppressed: suppressed, random: random)
        current.eyeOpenL = eyes.eyeOpenL; current.eyeOpenR = eyes.eyeOpenR
        irisRebound.step(elapsed: dt, eyeOpen: max(current.eyeOpenL, current.eyeOpenR), eyeWide: current.eyeWide, eyeX: current.eyeX, eyeY: current.eyeY,
                         suppressed: Self.stickerEyesHeld(stickers, current: current, working: working))
        self.working = working
    }

    public mutating func drawn() {}
    public mutating func frame(dropped: Bool, cpuMs: Double?) {}
    public func measure(_ document: RigPlaybackDocument) -> RigBasicFigure { .measure(document) }
    public mutating func bind(_ measured: RigBasicFigure, profile: RigMotionEnvelope.Profile, layers: [RigFeatureLayer]) {
        figure = measured; self.profile = profile; closedEyes.bind(layers: layers)
    }

    /// The lids and wideness a blink reads of a driver.
    static func eyes(_ d: RigDriver) -> RigBlinkMotion.Eyes { .init(eyeOpenL: d.eyeOpenL, eyeOpenR: d.eyeOpenR, eyeWide: d.eyeWide) }

    /// `resolveAnime25DStickerTargets`: her sticker faces as `working` asks for them, held back by her special eyes
    /// (dizzy, squeezed shut, crying), which they cannot be drawn over.
    struct Stickers { var anger, speechless, maniac, silly, lovestruck: Double }
    static func stickerTargets(_ w: RigDriver) -> Stickers {
        func unit(_ v: Double) -> Double { min(1, max(0, v.isFinite ? v : 0)) }
        let blocker = 1 - max(unit(w.eyeDizzy), unit(w.eyeSqueeze), unit(w.eyeCry))
        return Stickers(anger: unit(w.anger) * blocker, speechless: unit(w.speechless) * blocker, maniac: unit(w.maniac) * blocker,
                        silly: unit(w.silly) * blocker, lovestruck: unit(w.lovestruck) * blocker)
    }

    /// Whether a sticker face or a special eye has her eyes, aimed at or drawn: her irises hold still (`Math.max`, so one
    /// NaN leaves them NaN, which has none).
    static func stickerEyesHeld(_ s: Stickers, current c: RigDriver, working w: RigDriver) -> Bool {
        let all = [s.maniac, s.silly, s.lovestruck, c.maniac, c.silly, c.lovestruck, w.eyeCry, w.eyeDizzy, w.eyeSqueeze, c.eyeCry, c.eyeDizzy, c.eyeSqueeze]
        return all.reduce(-Double.infinity) { $0.isNaN || $1.isNaN ? .nan : Swift.max($0, $1) } > stickerEyes
    }

    /// `applyAnime25DCryMouth`: how far she cries a step on from `currentCry`, her mouth quivering open by it.
    static func cryMouth(_ w: inout RigDriver, currentCry: Double, time: Double, elapsed: Double) {
        let rate = w.eyeCry > currentCry ? 6.0 : 4.5
        let amount = min(1, max(0, currentCry + (w.eyeCry - currentCry) * (1 - exp(-rate * elapsed))))
        let mouth = RigCryMotion.mouth(intensity: amount, time: time)
        w.mouthOpen = max(w.mouthOpen, mouth.mouthOpen)
        w.mouthForm = mixBounded(w.mouthForm, mouth.mouthForm, -1, 1, 0)
        w.mouthCY = mixBounded(w.mouthCY, mouth.mouthCY, -1, 1, 0)
        w.mouthScale = mixBounded(w.mouthScale, mouth.mouthScale, 0.5, 1.5, 1)
    }

    /// `applyAnime25DStickerMouthShare`: hands `ownership` (0 to 1) of her mouth to her silly face.
    static func stickerMouth(_ w: inout RigDriver, ownership: Double) {
        if ownership <= 0 { return }
        let retained = 1 - ownership
        w.mouthOpen *= retained; w.mouthWide *= retained; w.mouthRound *= retained; w.mouthNarrow *= retained; w.mouthSeal *= retained
    }

    static func smoothUnit(_ value: Double) -> Double {
        let b = min(1, max(0, value))
        return b * b * (3 - 2 * b)
    }

    /// `addIdleSway`: her sway over head and body, at `wanted` of its strength once its share has eased there; standing,
    /// she sways at her idle share and shifts her weight from leg to leg.
    private mutating func addIdleSway(_ w: inout RigDriver, elapsed: Double, time: Double, wanted: Double) {
        let step = elapsed.isFinite ? max(0, min(0.05, elapsed)) : 0
        if let share = swayShare {
            swayShare = share + (wanted - share) * (1 - exp(-(wanted > share ? Self.swayAttack : Self.swayRelease) * step))
            stepSwayWeight(step)
        } else {
            swayShare = wanted; swayWeight = wanted
        }
        let weight = max(0, min(1, swayWeight))
        if weight <= 0 { return }
        let t = time.isFinite ? time : 0
        let yaw = 0.13 * sin(t * 0.42) + 0.05 * sin(t * 1.13), pitch = 0.08 * sin(t * 0.31 + 1.7)
        var roll = 0.1 * sin(t * 0.23 + 0.5), lean = 0.16 * sin(t * 0.19 + 2.1)
        if figure.standing {
            let shift = RigStanding.weightShift(time: t) * RigStanding.idleShare
            lean = lean * RigStanding.idleShare + shift
            roll += shift * RigStanding.headRoll
        }
        func add(_ base: Double, _ offset: Double) -> Double { Self.mixBounded(base, Self.mixBounded(0, offset, -1, 1, 0), -1, 1, 0) }
        w.angleX = add(w.angleX, yaw * weight); w.angleY = add(w.angleY, pitch * weight)
        w.angleZ = add(w.angleZ, roll * weight); w.body = add(w.body, lean * weight)
    }

    /// A critically damped spring from the sway's weight toward its share, quicker rising than falling.
    private mutating func stepSwayWeight(_ dt: Double) {
        guard dt > 0, let target = swayShare else { return }
        let value = swayWeight
        let omega = Double.pi * 2 * (target > value ? Self.swayGateAttackHz : Self.swayGateReleaseHz)
        let displacement = value - target, coefficient = swayVelocity + omega * displacement, decay = exp(-omega * dt)
        let next = target + (displacement + coefficient * dt) * decay
        swayVelocity = next < 0 || next > 1 ? 0 : (swayVelocity - omega * coefficient * dt) * decay
        swayWeight = max(0, min(1, next))
    }

    /// `mixBoundedExpressionChannel`: back toward neutral freely, then linearly to 80% of the way to the bound, then ever
    /// more softly.
    static func mixBounded(_ base: Double, _ offset: Double, _ minimum: Double, _ maximum: Double, _ neutral: Double) -> Double {
        func clamp(_ v: Double) -> Double { max(minimum, min(maximum, v)) }
        let b = clamp(base.isFinite ? base : 0), o = offset.isFinite ? offset : 0
        if o == 0 { return b }
        let direction: Double = o > 0 ? 1 : -1
        let boundary = direction > 0 ? maximum : minimum
        let span = abs(boundary - neutral)
        if span <= 0 { return b }
        var result = b, remaining = abs(o)
        let toNeutral = direction * (neutral - result)
        if toNeutral > 0 { let inward = min(remaining, toNeutral); result += direction * inward; remaining -= inward }
        if remaining <= 0 { return clamp(result) }
        let toSoft = direction * (neutral + direction * span * 0.8 - result)
        if toSoft > 0 { let linear = min(remaining, toSoft); result += direction * linear; remaining -= linear }
        if remaining <= 0 { return clamp(result) }
        let headroom = max(0, direction * (boundary - result))
        if headroom <= 0 { return clamp(result) }
        return clamp(result + direction * (remaining * headroom) / (remaining + headroom))
    }
}

extension RigDriver {
    /// The fields this player keeps under their version 1 names, by their `docs/driver.json` names (its `poseV1Key`).
    public static let versionOneNames: [String: String] = [
        "headYaw": "angleX", "headPitch": "angleY", "headRoll": "angleZ", "lidL": "eyeOpenL", "lidR": "eyeOpenR", "gazeX": "eyeX", "gazeY": "eyeY",
        "browLift": "brow", "jaw": "mouthOpen", "lipCurve": "mouthForm", "bodyLean": "body", "torsoFollow": "bodyYaw", "rearHairSway": "physAmp",
        "browTiltL": "browAngL", "browTiltR": "browAngR", "browTilt": "browAngSym",
        "torsoBreath": "idle", "physics": "phys", "idleSway": "rand", "autoBlink": "blink", "followPointer": "mouse", "talking": "talk",
    ]
    /// A field's name here, by its `docs/driver.json` name or its version 1 one.
    public static func versionOneName(_ name: String) -> String { versionOneNames[name] ?? name }
    /// The switches' version 1 names that are not also their `docs/driver.json` names.
    static let versionOneSwitches: Set<String> = ["idle", "phys", "rand", "blink", "mouse", "talk"]
}

extension RigDriver {
    /// A switch by its `docs/driver.json` name or its name here (`idle`, `hairWind`, `breathing`, `blink`, `rand`,
    /// `thinking`, `singing`, `talk`, `mouse`, `phys`).
    public func flag(_ name: String) -> Bool? {
        switch Self.versionOneName(name) {
        case "idle": idle
        case "hairWind": hairWind
        case "breathing": breathing
        case "blink": blink
        case "rand": rand
        case "thinking": thinking
        case "singing": singing
        case "talk": talk
        case "mouse": mouse
        case "phys": phys
        default: nil
        }
    }
}
