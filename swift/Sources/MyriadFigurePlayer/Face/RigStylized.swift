import Foundation

/// How far each sticker face (stylizedExpressionMotion.ts) is asked for: anger, speechless, maniac, silly, lovestruck.
public struct RigStylizedTargets: Codable, Sendable {
    public var anger, speechless, maniac, silly, lovestruck: Double
    public init(anger: Double = 0, speechless: Double = 0, maniac: Double = 0, silly: Double = 0, lovestruck: Double = 0) {
        self.anger = anger; self.speechless = speechless; self.maniac = maniac
        self.silly = silly; self.lovestruck = lovestruck
    }
    public func resolved() -> Self {
        var result = self, remaining = 1.0
        for key in [\Self.maniac, \Self.silly, \Self.lovestruck, \Self.anger, \Self.speechless] {
            let selected = RigShell.clamp(self[keyPath: key]) * remaining
            result[keyPath: key] = selected; remaining *= 1 - selected
        }
        return result
    }
}
/// What the sticker faces draw this frame, staged by whatever owns their clock: the face keys they lean on and
/// their own drawings' motion.
public struct RigStylizedSample: Codable, Sendable {
    public var anger = 0.0
    public var speechless = 0.0
    public var maniac = 0.0
    public var silly = 0.0
    public var lovestruck = 0.0
    public var brow = 0.0
    public var browAngL = 0.0
    public var browAngR = 0.0
    public var browAngSym = 0.0
    public var eyeOpen = 0.0
    public var eyeX = 0.0
    public var eyeY = 0.0
    public var irisScale = 0.0
    public var mouthForm = 0.0
    public var mouthOpen = 0.0
    public var mouthCY = 0.0
    public var mouthCAng = 0.0
    public var mouthScale = 0.0
    public var maniacUpperMouthPulse = 0.0
    public var maniacHeadPulse = 0.0
    public var sillyEyeScale = 0.0
    public var sillyIrisOffsetXL = 0.0
    public var sillyIrisOffsetYL = 0.0
    public var sillyIrisOffsetXR = 0.0
    public var sillyIrisOffsetYR = 0.0
    public var sillyMouthOpen = 0.0
    public var sillyHeadPulse = 0.0
    public var lovestruckHeartScale = 0.0
    public var lovestruckFaceScale = 0.0
    public var lovestruckDroolOffsetY = 0.0
    public var lovestruckMouthOpen = 0.0
    public var lovestruckMouthRound = 0.0
    public var lovestruckMouthScale = 0.0
    public var lovestruckHeadPulse = 0.0
    public var angleX = 0.0
    public var angleY = 0.0
    public var angleZ = 0.0
    public var body = 0.0
    public var ambientScale = 1.0
    public var angerMarkScale = 0.0
    public var angerMarkOffsetY = 0.0
    public var angerMarkRotation = 0.0
    public var speechlessSweatScale = 0.0
    public var speechlessSweatOffsetX = 0.0
    public var speechlessSweatOffsetY = 0.0
    public var speechlessSweatRotation = 0.0
    public init() {}
    public var expressionMotion: RigExpressionDeformation.Motion {
        .init(angerMarkOffsetY: angerMarkOffsetY, angerMarkRotation: angerMarkRotation, angerMarkScale: angerMarkScale,
              lovestruckDroolOffsetY: lovestruckDroolOffsetY, lovestruckFaceScale: lovestruckFaceScale,
              lovestruckHeartScale: lovestruckHeartScale, maniac: maniac, sillyEyeScale: sillyEyeScale,
              sillyIrisOffsetXL: sillyIrisOffsetXL, sillyIrisOffsetXR: sillyIrisOffsetXR,
              sillyIrisOffsetYL: sillyIrisOffsetYL, sillyIrisOffsetYR: sillyIrisOffsetYR,
              speechlessSweatOffsetX: speechlessSweatOffsetX, speechlessSweatOffsetY: speechlessSweatOffsetY,
              speechlessSweatRotation: speechlessSweatRotation, speechlessSweatScale: speechlessSweatScale)
    }
    public var mouthMotion: RigMouthDeformation.Motion {
        .init(maniacUpperMouthPulse: maniacUpperMouthPulse, sillyMouthOpen: sillyMouthOpen)
    }
}
