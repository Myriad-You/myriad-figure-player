import Foundation

public enum RigMouthRuntime {
    /// openEyeShare (mouthRuntime.ts:569, 39d0e638b): how much of the open eye shows at `open`, the drawn closed eye
    /// taking the rest. The lids close over the open drawing down to a slit and only then does the closed drawing
    /// take over, in a short band: a held squint (the director's clear tier, 0.35) is the open eye alone.
    public static func openEyeShare(_ open: Double, ease: Double) -> Double { RigShell.smooth((open - (0.05 + ease * 0.45)) / 0.07) }
    public struct Driver: Codable, Sendable {
        public var mouthOpen, mouthWide, mouthRound, mouthNarrow, mouthSeal, mouthEase: Double
        public var eyeDizzy, eyeCry, eyeSqueeze, anger, speechless, maniac, silly, lovestruck, eyeOpenL, eyeOpenR, eyeEase: Double
        public var accentNotes: Double? = nil, accentQuestion: Double? = nil, accentSleep: Double? = nil, accentSparkle: Double? = nil, accentBlush: Double? = nil
        public var transition: RigMouthTransition.Input { .init(mouthOpen: mouthOpen, mouthWide: mouthWide, mouthRound: mouthRound, mouthNarrow: mouthNarrow, maniac: maniac, mouthSeal: mouthSeal, mouthEase: mouthEase) }
    }
    public struct Sources: Sendable {
        private let layers: [RigMouthMaterial: RigFeatureLayer]
        public init(_ layers: [RigFeatureLayer]) {
            var result: [RigMouthMaterial: RigFeatureLayer] = [:]
            for layer in layers { if let fade = layer.fade, let material = RigMouthMaterial(rawValue: fade), result[material] == nil { result[material] = layer } }
            self.layers = result
        }
        /// With her own mouth's `boxes` in place of the layers that draw it.
        init(_ layers: [RigFeatureLayer], own boxes: [RigMouthMaterial: RigOwnMouth.Box]) {
            let drawn = Self(layers).layers
            self.layers = drawn.merging(boxes.map { ($0,.init(role: $0.role,fade: $0.rawValue,side: nil,x: $1.x,y: $1.y,w: $1.w,h: $1.h)) }) { $1 }
        }
        public subscript(_ material: RigMouthMaterial) -> RigFeatureLayer? { layers[material] }
    }
    public struct Sample: Sendable {
        public let transition: RigMouthTransition.Sample
        public let morph: RigMouthMorph
        public let opacity: OpacityFrame
    }
    /// One owner per playback asset; sampling preserves material hysteresis between frames.
    public struct PlaybackState: Sendable {
        private var transition: RigMouthTransition
        private let sources: Sources
        private let mouth, face: RigFacialAnchor
        public init(profile: RigMouthProfile, layers: [RigFeatureLayer], mouth: RigFacialAnchor, face: RigFacialAnchor) throws { try self.init(profile: profile,layers: layers,own: [:],mouth: mouth,face: face) }
        init(profile: RigMouthProfile, layers: [RigFeatureLayer], own boxes: [RigMouthMaterial: RigOwnMouth.Box], mouth: RigFacialAnchor, face: RigFacialAnchor) throws {
            transition = try RigMouthTransition(profile: profile)
            sources = Sources(layers,own: boxes); self.mouth = mouth; self.face = face
        }
        public mutating func sample(driver: Driver, sillyMouthShare: Double = 1, continuousMouth: Bool = false, time: Double? = nil) -> Sample {
            let t = transition.sample(driver.transition,time: time)
            var morph = RigMouthRuntime.morph(sources: sources, driver: driver, fallback: mouth, face: face)
            RigMouthRuntime.applyBridge(&morph, transition: t)
            var opacity = OpacityFrame()
            opacity.update(driver: driver, active: t.material, sillyMouthShare: sillyMouthShare,continuousMouth: continuousMouth,handoff: time == nil ? nil : t)
            return Sample(transition: t, morph: morph, opacity: opacity)
        }
    }
    /// Parted this far, the open drawing has come in whole, as wide as the shape it speaks: shut, the lips are as drawn.
    static let partedBy = 0.08
    static func openMix(_ d: Driver) -> Double { RigShell.smooth((d.mouthOpen - (0.02 + d.mouthEase * 0.08)) / (0.53 + d.mouthEase * 0.17)) * (1 - RigShell.smooth(d.mouthSeal)) }
    public static func morph(sources s: Sources, driver d: Driver, fallback: RigFacialAnchor, face: RigFacialAnchor) -> RigMouthMorph {
        let openMix = openMix(d), shapeTotal = d.mouthWide + d.mouthRound + d.mouthNarrow, shapeScale = shapeTotal > 1 ? 1 / shapeTotal : 1
        let articulation = 1 - RigShell.smooth(d.mouthSeal)
        let wide = d.mouthWide * shapeScale * articulation, round = d.mouthRound * shapeScale * articulation, narrow = d.mouthNarrow * shapeScale * articulation
        let open = max(0,1 - wide - round - narrow), maniac = RigShell.smooth(d.maniac), regular = 1 - maniac
        var m = RigMouthMorph(centerX: 0, centerY: 0, width: 0, height: 0, openMix: max(openMix,maniac), wide: wide, round: round, narrow: narrow, openCenterY: 0, openHeight: 0), total = 0.0, across = 0.0
        let down = [(1 - openMix) * regular,openMix * open * regular,openMix * wide * regular,openMix * round * regular,openMix * narrow * regular,maniac]
        // Across, a shape is as drawn once the lips have parted, however little the jaw opens: a small "u" is as round as a
        // large "o", not a slit as wide as shut lips. Only what no shape has claimed goes on widening with the opening.
        let taken: Double = max(openMix,RigShell.smooth(openMix / partedBy)) * regular
        let shaped: Double = (s[.mouthWide] == nil ? 0 : wide) + (s[.mouthRound] == nil ? 0 : round) + (s[.mouthNarrow] == nil ? 0 : narrow)
        let shut: Double = (1 - openMix) * max(0,1 - shaped) * regular + (regular - taken) * shaped
        let along: [Double] = [shut,openMix * open * regular,taken * wide,taken * round,taken * narrow,maniac]
        for (i,material) in RigMouthMaterial.allCases.enumerated() {
            guard let layer = s[material] else { continue }
            if down[i] > 0 {
                m.centerY += (layer.y + layer.h / 2) * down[i]; m.height += layer.h * down[i]; total += down[i]
            }
            if along[i] > 0 {
                m.centerX += (layer.x + layer.w / 2) * along[i]; m.width += layer.w * along[i]; across += along[i]
            }
        }
        guard total > 0 else {
            m.centerX = fallback.cx; m.centerY = fallback.cy; m.width = max(1,fallback.x1 - fallback.x0); m.height = max(1,fallback.y1 - fallback.y0)
            m.openCenterY = m.centerY; m.openHeight = m.height; return m
        }
        m.centerX /= across; m.centerY /= total; m.width = max(1,m.width / across); m.height = max(1,m.height / total)
        if let closed = s[.mouthClose], m.openMix > 0 {
            let top = m.centerY - m.height / 2, bottom = m.centerY + m.height / 2, neutralBottom = closed.y + closed.h
            let anchored = closed.y + (top - closed.y) * (0.32 + maniac * 0.68)
            let released = neutralBottom + (bottom - neutralBottom) * (0.88 + maniac * 0.12)
            m.centerY = (anchored + released) / 2; m.height = max(1,released - anchored)
        }
        if let closed = s[.mouthClose] {
            let slit = max(1,closed.h * 0.2), partedTop = closed.y + (closed.h - slit) / 2
            let top = partedTop + (m.centerY - m.height / 2 - partedTop) * m.openMix
            m.openHeight = slit + (m.height - slit) * m.openMix; m.openCenterY = top + m.openHeight / 2
        } else { m.openCenterY = m.centerY; m.openHeight = m.height }
        if maniac > 0 {
            let fw = max(1,face.x1 - face.x0), fh = max(1,face.y1 - face.y0), chin = max(2,fh * 0.01)
            let room = max(1,face.y1 - fallback.cy - chin), height = max(1,room / 0.44)
            m.width += (min(m.width,fw * 0.54) - m.width) * maniac
            m.height += (min(m.height,height) - m.height) * maniac
            m.centerY += (min(m.centerY,fallback.cy) - m.centerY) * maniac
        }
        return m
    }
    public static func applyBridge(_ m: inout RigMouthMorph, transition t: RigMouthTransition.Sample) {
        m.width = max(1,m.width * t.widthScale); m.height = max(1,m.height * t.heightScale); m.openHeight = max(1,m.openHeight * t.heightScale)
        m.centerX += t.centerOffsetX; m.centerY += t.centerOffsetY; m.openCenterY += t.centerOffsetY
        let retained = 1 - t.shapeNeutralization
        m.wide *= retained; m.round *= retained; m.narrow *= retained
    }
    public struct OpacityFrame: Codable, Sendable {
        public var dizzy = 0.0, cry = 0.0, mouthCry = 0.0, squeeze = 0.0, anger = 0.0, speechless = 0.0, maniac = 0.0, silly = 0.0, lovestruck = 0.0, sillyMouth = 0.0
        public var accentNotes = 0.0, accentQuestion = 0.0, accentSleep = 0.0, accentSparkle = 0.0, accentBlush = 0.0
        public var symbolBlocker = 1.0, eyeOpenL = 1.0, eyeOpenR = 1.0, lovestruckHeartL = 0.0, lovestruckHeartR = 0.0
        public var activeMouthMaterial: RigMouthMaterial = .mouthClose, mouthUnderlay: RigMouthMaterial = .mouthClose
        public var mouthPrevious: RigMouthMaterial = .mouthClose, mouthHandoff = 1.0, continuousMouth = false
        public var closedLinger = 0.0, partingReveal = 1.0
        public init() {}
        private enum CodingKeys: String, CodingKey {
            case accentNotes, accentQuestion, accentSleep, accentSparkle, accentBlush, dizzy, cry, mouthCry, squeeze, anger, speechless, maniac, silly, lovestruck, sillyMouth, symbolBlocker, eyeOpenL, eyeOpenR, lovestruckHeartL, lovestruckHeartR, activeMouthMaterial, mouthUnderlay, closedLinger, partingReveal, mouthPrevious, mouthHandoff, continuousMouth
        }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            accentNotes = try c.decodeIfPresent(Double.self,forKey: .accentNotes) ?? 0
            accentQuestion = try c.decodeIfPresent(Double.self,forKey: .accentQuestion) ?? 0
            accentSleep = try c.decodeIfPresent(Double.self,forKey: .accentSleep) ?? 0
            accentSparkle = try c.decodeIfPresent(Double.self,forKey: .accentSparkle) ?? 0
            accentBlush = try c.decodeIfPresent(Double.self,forKey: .accentBlush) ?? 0

            dizzy = try c.decode(Double.self,forKey: .dizzy); cry = try c.decode(Double.self,forKey: .cry); mouthCry = try c.decode(Double.self,forKey: .mouthCry)
            squeeze = try c.decode(Double.self,forKey: .squeeze); anger = try c.decode(Double.self,forKey: .anger); speechless = try c.decode(Double.self,forKey: .speechless)
            maniac = try c.decode(Double.self,forKey: .maniac); silly = try c.decode(Double.self,forKey: .silly); lovestruck = try c.decode(Double.self,forKey: .lovestruck); sillyMouth = try c.decode(Double.self,forKey: .sillyMouth)
            symbolBlocker = try c.decode(Double.self,forKey: .symbolBlocker); eyeOpenL = try c.decode(Double.self,forKey: .eyeOpenL); eyeOpenR = try c.decode(Double.self,forKey: .eyeOpenR)
            lovestruckHeartL = try c.decode(Double.self,forKey: .lovestruckHeartL); lovestruckHeartR = try c.decode(Double.self,forKey: .lovestruckHeartR)
            activeMouthMaterial = try c.decode(RigMouthMaterial.self,forKey: .activeMouthMaterial); mouthUnderlay = try c.decode(RigMouthMaterial.self,forKey: .mouthUnderlay)
            closedLinger = try c.decode(Double.self,forKey: .closedLinger); partingReveal = try c.decode(Double.self,forKey: .partingReveal)
            mouthPrevious = try c.decodeIfPresent(RigMouthMaterial.self,forKey: .mouthPrevious) ?? mouthUnderlay
            mouthHandoff = try c.decodeIfPresent(Double.self,forKey: .mouthHandoff) ?? 1
            continuousMouth = try c.decodeIfPresent(Bool.self,forKey: .continuousMouth) ?? false
        }
        public mutating func update(driver d: Driver, active: RigMouthMaterial, sillyMouthShare: Double = 1, continuousMouth: Bool = false, handoff: RigMouthTransition.Sample? = nil) {
            accentNotes = RigShell.smooth(d.accentNotes ?? 0)
            accentQuestion = RigShell.smooth(d.accentQuestion ?? 0)
            accentSleep = RigShell.smooth(d.accentSleep ?? 0)
            accentSparkle = RigShell.smooth(d.accentSparkle ?? 0)
            accentBlush = RigShell.smooth(d.accentBlush ?? 0)
            // Drawn eyes come in only once her own are shut (eyeTakeover).
            dizzy = RigEyeTakeover.shown(d.eyeDizzy); cry = RigEyeTakeover.shown(d.eyeCry); squeeze = RigEyeTakeover.shown(d.eyeSqueeze)
            anger = RigShell.smooth(d.anger); speechless = RigShell.smooth(d.speechless); maniac = RigShell.smooth(d.maniac)
            silly = RigEyeTakeover.shown(d.silly) * (1 - dizzy) * (1 - cry) * (1 - squeeze) * (1 - maniac)
            lovestruck = RigShell.smooth(d.lovestruck) * (1 - dizzy) * (1 - cry) * (1 - squeeze) * (1 - maniac) * (1 - silly)
            sillyMouth = silly * RigShell.clamp(sillyMouthShare)
            symbolBlocker = (1 - dizzy) * (1 - squeeze) * (1 - cry) * (1 - silly) * (1 - lovestruck)
            mouthCry = cry * (1 - dizzy)
            let openLimit = RigEyeTakeover.openLimit(RigEyeTakeover.amount(eyeDizzy: d.eyeDizzy,eyeCry: d.eyeCry,eyeSqueeze: d.eyeSqueeze,silly: d.silly,maniac: d.maniac))
            eyeOpenL = RigMouthRuntime.openEyeShare(min(d.eyeOpenL,openLimit),ease: d.eyeEase)
            eyeOpenR = RigMouthRuntime.openEyeShare(min(d.eyeOpenR,openLimit),ease: d.eyeEase)
            lovestruckHeartL = lovestruck * RigShell.smooth((d.eyeOpenL - 0.12) / 0.28); lovestruckHeartR = lovestruck * RigShell.smooth((d.eyeOpenR - 0.12) / 0.28)
            activeMouthMaterial = active; mouthUnderlay = RigMouthTransition.regular(d.transition, active: active)
            if continuousMouth && mouthUnderlay != .mouthClose && mouthUnderlay != .mouthManiac { mouthUnderlay = .mouthOpen }
            mouthPrevious = handoff?.previous ?? mouthUnderlay
            if continuousMouth && mouthPrevious != .mouthClose && mouthPrevious != .mouthManiac { mouthPrevious = .mouthOpen }
            mouthHandoff = handoff?.handoff ?? 1; self.continuousMouth = continuousMouth
            closedLinger = 1 - RigShell.smooth(RigMouthRuntime.openMix(d) / 0.3)
            partingReveal = RigShell.smooth(RigMouthRuntime.openMix(d) / RigMouthRuntime.partedBy)
        }
        public func opacity(fade: String?, side: String?) -> Double {
            guard let fade, !fade.isEmpty else { return 1 }
            switch fade {
            // Gesture arms are shown by their presenter alone (mouthRuntime.ts), RigGestureArms, after this.
            case "armVariant": return 0
            case "accentNotes": return accentNotes
            case "accentQuestion": return accentQuestion
            case "accentSleep": return accentSleep
            case "accentSparkle": return accentSparkle
            case "accentBlush": return accentBlush
            case "eyeDizzy": return dizzy
            case "eyeCry": return cry * (1 - dizzy)
            case "eyeSilly": return silly
            case "lovestruckHeart": return side == "L" ? lovestruckHeartL : lovestruckHeartR
            case "lovestruckFace", "lovestruckDrool": return lovestruck
            case "maniacEyeShadow", "maniacMouthShadow": return maniac * symbolBlocker
            case "angerMark": return anger * (1 - maniac) * symbolBlocker
            case "speechlessSweat": return speechless * (1 - anger) * (1 - maniac) * symbolBlocker
            case "mouthCry": return Self.arriving(mouthCry)
            case "mouthSilly": return Self.arriving(sillyMouth) * (1 - mouthCry)
            case "eyeSqueeze": return squeeze * (1 - dizzy) * (1 - cry)
            case "eyeOpen", "eyeClose":
                let open = side == "L" ? eyeOpenL : eyeOpenR
                return (fade == "eyeOpen" ? open : 1 - open) * (1 - dizzy) * (1 - squeeze) * (1 - cry) * (1 - silly)
            default:
                guard let material = RigMouthMaterial(rawValue: fade) else { return 1 }
                let mix: Double
                let under = Self.covered(maniac)
                let handing = mouthPrevious != mouthUnderlay && mouthPrevious != .mouthClose && mouthPrevious != .mouthManiac && mouthUnderlay != .mouthClose && mouthHandoff < 1
                if material == .mouthManiac { mix = Self.arriving(maniac) }
                else if material == mouthUnderlay { mix = (material == .mouthClose ? 1 : partingReveal) * (handing ? RigShell.smooth(mouthHandoff * 2) : 1) * under }
                else if handing, material == mouthPrevious { mix = partingReveal * (1 - RigShell.smooth(mouthHandoff * 2 - 1)) * under }
                else if material == .mouthClose, mouthUnderlay != .mouthManiac { mix = closedLinger * under }
                else { mix = 0 }
                return mix * Self.covered(mouthCry) * Self.covered(sillyMouth)
            }
        }
        private static func arriving(_ amount: Double) -> Double { RigShell.smooth(amount * 2) }
        static func covered(_ amount: Double) -> Double { 1 - RigShell.smooth(amount * 2 - 1) }
    }
    public static func opacity(fade: String?, side: String?, driver: Driver, active: RigMouthMaterial? = nil, sillyMouthShare: Double = 1) -> Double {
        var frame = OpacityFrame()
        frame.update(driver: driver, active: active ?? RigMouthTransition.regular(driver.transition, active: nil), sillyMouthShare: sillyMouthShare)
        return frame.opacity(fade: fade, side: side)
    }
    public static func shouldDeform(name: String, opacity: Double) -> Bool { opacity >= 0.004 || name.hasPrefix("eyewhite") }
}
