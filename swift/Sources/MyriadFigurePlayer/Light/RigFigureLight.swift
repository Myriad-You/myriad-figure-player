import CoreGraphics
import FigureJSONValue
import Foundation
import ImageIO

/// Her light (docs/light.md, light.ts): a key light across her, a rim on her outline toward the light, a faint glow
/// outside it, a grade of the whole of her and an atmosphere behind her. Resolved, eased, laid out and lit pixel by
/// pixel as every port does; `RigMetalShaders.light` computes `pixel`. Nothing here touches the GPU.
public struct RigFigureLight: Sendable, Equatable {
    /// The way toward the light on the canvas, a unit vector with y down.
    public var toward: SIMD2<Double>
    public var keyStrength, keyShadow, keySpread, keyRound, keyCel: Double
    public var keyColor, keyShadowColor: SIMD3<Double>
    public var castStrength, castReach, castRise, castHair, castHairReach: Double
    public var castHairColor: SIMD3<Double>
    public var rimStrength, rimWidth, rimWrap: Double
    public var rimColor: SIMD3<Double>
    public var glowStrength, glowRadius: Double
    public var glowColor: SIMD3<Double>
    public var gradeAmount: Double
    public var gradeColor: SIMD3<Double>
    public var bokeh, dust: Double
    public var atmosphereColor, atmosphereAccent: SIMD3<Double>
    public var seed: Int32

    static let defaultAngle = 135.0
    static let warmWhite = SIMD3(1, 0.96, 0.9), gold = SIMD3(1, 0.75, 0.4), violet = SIMD3(0.72, 0.58, 1.0)
    static let hairShade = SIMD3(0.9, 0.68, 0.7), keyWarm = SIMD3(1, 0.9, 0.75), shadeViolet = SIMD3(0.45, 0.45, 0.8)
    /// Heights of a light atlas: at and above the second, hair; at and below the first of the skin's, skin under it.
    static let hairHeight = (0.72, 0.86), hairOver = (0.885, 0.9), skinHeight = (0.66, 0.72), casterHeight = (0.58, 0.64)
    /// With a surface to read: how much of the key's `round` its normals count for, and how much of `spread` stays.
    static let surfaceForm = 0.45, surfaceAcross = 0.9
    /// How high the light stands off the canvas, against its unit way across it.
    static let lightHeight = 0.7
    /// From the first of these heights to the second a surface stands clear of her (a modelled arm's hand).
    static let clearHeight = (0.905, 0.915), clearAbout = (0.93, 0.96)
    static let castSteps = 12
    /// How far round the outline the key light's rounding reaches, as a share of the canvas height.
    static let keyReach = 0.022
    /// Seconds for a change of light to come 63% of the way; strengths this close to 0 going out are 0.
    static let easeSeconds = 1.2, offBelow = 1e-3
    static let bokehCount = 6, dustCount = 24, bokehPeak = 0.7, dustPeak = 1.0
    /// Rec. 709 weights: what "lightness kept" means for the grade.
    static let luma = SIMD3(0.2126, 0.7152, 0.0722)
    /// How many mip levels the frame's copy has at most.
    static let levels = 7

    /// The lights a direction can pick from (`FIGURE_LIGHT_PRESETS`, light.ts): `backlight`, `warm`, `cool` and
    /// `atmosphere` light her outline (`warm` and `cool` grade her too, `atmosphere` adds lights and motes behind her);
    /// `lit` and `dramatic` light her herself, gently and strongly; `sunset` and `stage` as a scene would.
    public enum Preset: String, CaseIterable, Sendable {
        case backlight, warm, cool, lit, dramatic, sunset, stage, atmosphere

        /// The preset as a `FigureLight` in JSON, for `RigFigureLighting.set`. The TypeScript player's own numbers
        /// (held to rust/fixtures/light-presets.json by LightTests).
        public var light: JSONValue {
            func color(_ c: SIMD3<Double>) -> JSONValue { .array([.number(c.x), .number(c.y), .number(c.z)]) }
            func of(_ numbers: KeyValuePairs<String, Double>, _ colors: KeyValuePairs<String, SIMD3<Double>>) -> JSONValue {
                var part = [String: JSONValue]()
                for (name, value) in numbers { part[name] = .number(value) }
                for (name, value) in colors { part[name] = color(value) }
                return .object(part)
            }
            func rim(_ c: SIMD3<Double>) -> JSONValue { of(["strength": 0.8, "width": 0.008, "wrap": 0.35], ["color": c]) }
            func glow(_ c: SIMD3<Double>) -> JSONValue { of(["strength": 0.3, "radius": 0.03], ["color": c]) }
            func grade(_ c: SIMD3<Double>) -> JSONValue { of(["amount": 0.3], ["color": c]) }
            func key(_ strength: Double, _ c: SIMD3<Double>, _ shadow: Double, _ shade: SIMD3<Double>, spread: Double, round: Double) -> JSONValue {
                of(["strength": strength, "shadow": shadow, "spread": spread, "round": round], ["color": c, "shadowColor": shade])
            }
            let cast = of(["strength": 0.35, "reach": 0.02, "rise": 0.1, "hair": 0.8], [:])
            let white = RigFigureLight.warmWhite, warm = RigFigureLight.keyWarm, blue = SIMD3(0.35, 0.4, 0.85)
            let backlight: [String: JSONValue] = ["rim": rim(white), "glow": glow(white)]
            let warmed: [String: JSONValue] = ["rim": rim(SIMD3(1, 0.9, 0.75)), "glow": glow(SIMD3(1, 0.85, 0.65)), "grade": grade(SIMD3(1, 0.9, 0.76))]
            let cooled: [String: JSONValue] = ["rim": rim(SIMD3(0.8, 0.9, 1)), "glow": glow(SIMD3(0.7, 0.85, 1)), "grade": grade(SIMD3(0.8, 0.88, 1))]
            func with(_ part: [String: JSONValue], _ more: [String: JSONValue]) -> JSONValue { .object(part.merging(more) { $1 }) }
            switch self {
            case .backlight: return .object(backlight)
            case .warm: return .object(warmed)
            case .cool: return .object(cooled)
            case .lit: return with(backlight, ["key": key(0.35, warm, 0.45, RigFigureLight.shadeViolet, spread: 1.3, round: 0.9), "cast": cast])
            case .dramatic: return with(backlight, ["key": key(0.5, warm, 0.65, SIMD3(0.4, 0.4, 0.8), spread: 1.4, round: 1), "cast": cast])
            case .sunset: return with(warmed, ["key": key(0.5, SIMD3(1, 0.75, 0.45), 0.6, blue, spread: 1.4, round: 0.9), "cast": cast])
            case .stage: return with(cooled, ["key": key(0.35, SIMD3(0.6, 0.8, 1), 0.6, blue, spread: 1.4, round: 0.9), "cast": cast])
            case .atmosphere:
                return with(backlight, ["atmosphere": of(["bokeh": 0.8, "dust": 0.8, "seed": 1], ["color": RigFigureLight.gold, "accent": RigFigureLight.violet])])
            }
        }
    }

    private static func clamp(_ value: JSONValue?, _ low: Double, _ high: Double, _ fallback: Double) -> Double {
        // As `typeof v === 'number' && Number.isFinite(v)`: an integer past 2^53 is a number there too.
        guard let v = value?.finiteNumber else { return fallback }
        return Swift.min(high, Swift.max(low, v))
    }
    private static func color(_ value: JSONValue?, _ fallback: SIMD3<Double>) -> SIMD3<Double> {
        guard case .array(let c)? = value, c.count == 3 else { return fallback }
        return SIMD3(clamp(c[0], 0, 1, fallback.x), clamp(c[1], 0, 1, fallback.y), clamp(c[2], 0, 1, fallback.z))
    }
    /// Exact zeros for the axis-aligned angles, so every port gets the same vector at 90, 180, …
    private static func round(_ v: Double) -> Double { abs(v) < 1e-12 ? 0 : v }

    /// The light asked for (a `FigureLight` as JSON), in range with its defaults; nil or anything not an object is all
    /// off. Never fails.
    public static func resolve(_ light: JSONValue?) -> Self {
        func part(_ v: JSONValue?) -> [String: JSONValue] { if case .object(let o)? = v { o } else { [:] } }
        let asked = part(light)
        let rim = part(asked["rim"]), glow = part(asked["glow"]), grade = part(asked["grade"])
        let key = part(asked["key"]), cast = part(asked["cast"]), atmosphere = part(asked["atmosphere"])
        let angle = clamp(asked["angle"], -1e6, 1e6, defaultAngle) * Double.pi / 180
        return Self(toward: SIMD2(round(cos(angle)), round(-sin(angle))),
                    keyStrength: clamp(key["strength"], 0, 1, 0), keyShadow: clamp(key["shadow"], 0, 1, 0),
                    keySpread: clamp(key["spread"], 0, 3, 1.4), keyRound: clamp(key["round"], 0, 1, 0.9), keyCel: clamp(key["cel"], 0, 1, 0),
                    keyColor: color(key["color"], keyWarm), keyShadowColor: color(key["shadowColor"], shadeViolet),
                    castStrength: clamp(cast["strength"], 0, 1, 0), castReach: clamp(cast["reach"], 0.005, 0.1, 0.02),
                    castRise: clamp(cast["rise"], 0, 0.5, 0.1), castHair: clamp(cast["hair"], 0, 1, 0),
                    castHairReach: clamp(cast["hairReach"], 0.003, 0.06, 0.011), castHairColor: color(cast["hairColor"], hairShade),
                    rimStrength: clamp(rim["strength"], 0, 1, 0), rimWidth: clamp(rim["width"], 0.001, 0.02, 0.004),
                    rimWrap: clamp(rim["wrap"], 0, 1, 0.3), rimColor: color(rim["color"], warmWhite),
                    glowStrength: clamp(glow["strength"], 0, 1, 0), glowRadius: clamp(glow["radius"], 0.002, 0.05, 0.015),
                    glowColor: color(glow["color"], warmWhite),
                    gradeAmount: clamp(grade["amount"], 0, 1, 0), gradeColor: color(grade["color"], SIMD3(1, 1, 1)),
                    bokeh: clamp(atmosphere["bokeh"], 0, 1, 0), dust: clamp(atmosphere["dust"], 0, 1, 0),
                    atmosphereColor: color(atmosphere["color"], gold), atmosphereAccent: color(atmosphere["accent"], violet),
                    seed: Int32(clamp(atmosphere["seed"], -2147483648, 2147483647, 1).rounded(.towardZero)))
    }

    /// Whether nothing of it would be drawn.
    public var isOff: Bool {
        keyStrength == 0 && keyShadow == 0 && rimStrength == 0 && glowStrength == 0 && gradeAmount == 0 && bokeh == 0 && dust == 0
    }

    /// Moved toward `target` over `seconds` (clamped to 0…0.1), in place (easeFigureLight).
    public mutating func ease(toward target: Self, seconds: Double) {
        let dt = seconds.isFinite ? Swift.min(0.1, Swift.max(0, seconds)) : 0
        let share = -expm1(-dt / Self.easeSeconds)
        func toward(_ from: Double, _ to: Double) -> Double { from + (to - from) * share }
        func fade(_ from: Double, _ to: Double) -> Double { let next = toward(from, to); return to == 0 && next < Self.offBelow ? 0 : next }
        func settle(_ now: Double, _ asked: Double, _ from: Double, _ to: Double) -> Double { now == 0 ? to : asked == 0 ? from : toward(from, to) }
        func blend(_ now: Double, _ asked: Double, _ from: inout SIMD3<Double>, _ to: SIMD3<Double>) {
            for i in 0..<3 { from[i] = settle(now, asked, from[i], to[i]) }
        }
        let angle = atan2(self.toward.y, self.toward.x), wanted = atan2(target.toward.y, target.toward.x)
        if isOff || !target.isOff {
            var turn = wanted - angle
            turn -= ((turn / (2 * Double.pi)) + 0.5).rounded(.down) * 2 * Double.pi
            let next = isOff ? wanted : angle + turn * share
            self.toward = SIMD2(Self.round(cos(next)), Self.round(sin(next)))
        }
        let keyNow = Swift.max(keyStrength, keyShadow), keyAsked = Swift.max(target.keyStrength, target.keyShadow)
        blend(keyNow, keyAsked, &keyColor, target.keyColor)
        blend(keyNow, keyAsked, &keyShadowColor, target.keyShadowColor)
        keySpread = settle(keyNow, keyAsked, keySpread, target.keySpread)
        keyRound = settle(keyNow, keyAsked, keyRound, target.keyRound)
        keyCel = settle(keyNow, keyAsked, keyCel, target.keyCel)
        castReach = settle(castStrength, target.castStrength, castReach, target.castReach)
        castRise = settle(castStrength, target.castStrength, castRise, target.castRise)
        castHairReach = settle(castHair, target.castHair, castHairReach, target.castHairReach)
        blend(castHair, target.castHair, &castHairColor, target.castHairColor)
        rimWidth = settle(rimStrength, target.rimStrength, rimWidth, target.rimWidth)
        rimWrap = settle(rimStrength, target.rimStrength, rimWrap, target.rimWrap)
        blend(rimStrength, target.rimStrength, &rimColor, target.rimColor)
        glowRadius = settle(glowStrength, target.glowStrength, glowRadius, target.glowRadius)
        blend(glowStrength, target.glowStrength, &glowColor, target.glowColor)
        blend(gradeAmount, target.gradeAmount, &gradeColor, target.gradeColor)
        let atmosphereNow = Swift.max(bokeh, dust), atmosphereAsked = Swift.max(target.bokeh, target.dust)
        blend(atmosphereNow, atmosphereAsked, &atmosphereColor, target.atmosphereColor)
        blend(atmosphereNow, atmosphereAsked, &atmosphereAccent, target.atmosphereAccent)
        keyStrength = fade(keyStrength, target.keyStrength)
        keyShadow = fade(keyShadow, target.keyShadow)
        castStrength = fade(castStrength, target.castStrength)
        castHair = fade(castHair, target.castHair)
        rimStrength = fade(rimStrength, target.rimStrength)
        glowStrength = fade(glowStrength, target.glowStrength)
        gradeAmount = fade(gradeAmount, target.gradeAmount)
        bokeh = fade(bokeh, target.bokeh)
        dust = fade(dust, target.dust)
        // Like the atmosphere's colours: the layout stays while it fades out, so its lights only dim.
        if atmosphereNow == 0 || atmosphereAsked > 0 { seed = target.seed }
    }

    /// One light or mote at a moment: its centre as a share of the canvas width and height, its radius as a share of
    /// the canvas height, how bright, and where its colour lies between `color` and `accent`.
    public struct Spot: Sendable, Equatable { public var x, y, radius, alpha, hue: Double }

    /// mulberry32: the same 32-bit stream in every port (figureLightRandom).
    public static func random(seed: Int32) -> () -> Double {
        var state = UInt32(bitPattern: seed)
        return {
            state = state &+ 0x6D2B79F5
            var t = (state ^ (state >> 15)) &* (1 | state)
            t = (t &+ ((t ^ (t >> 7)) &* (61 | t))) ^ t
            return Double(t ^ (t >> 14)) / 4294967296
        }
    }

    private static func wrapPast(_ value: Double, _ margin: Double) -> Double {
        let span = 1 + 2 * margin, t = (value + margin) / span
        return (t - floor(t)) * span - margin
    }

    /// The atmosphere at `time` seconds: six lights, then 24 motes (figureAtmosphere).
    public static func atmosphere(seed: Int32, time: Double) -> (bokeh: [Spot], dust: [Spot]) {
        let random = random(seed: seed), t = time.isFinite ? time : 0, tau = Double.pi * 2
        var bokeh = [Spot](), dust = [Spot]()
        for _ in 0..<bokehCount {
            let side = random() < 0.5 ? random() * 0.3 : 0.7 + random() * 0.3
            let height = random() * 0.55, drift = 0.003 + random() * 0.004, sway = random() * tau
            let breath = 0.05 + random() * 0.07, radius = 0.04 + random() * 0.06, u = random(), bright = 0.3 + 0.7 * (u * u), hue = random()
            bokeh.append(.init(x: wrapPast(side + 0.015 * sin(t * 0.11 + sway), 2 * radius), y: wrapPast(height - t * drift, radius), radius: radius,
                               alpha: bright * (0.75 + 0.25 * sin(t * breath * tau + sway)), hue: hue))
        }
        for _ in 0..<dustCount {
            let x = random(), y = random(), rise = 0.008 + random() * 0.012, sway = random() * tau
            let twinkle = 0.15 + random() * 0.35, radius = 0.0025 + random() * 0.0025, hue = random()
            dust.append(.init(x: wrapPast(x + 0.02 * sin(t * 0.23 + sway), 2 * radius), y: wrapPast(y - t * rise, radius), radius: radius,
                              alpha: 0.5 + 0.5 * sin(t * twinkle * tau + sway), hue: hue))
        }
        return (bokeh, dust)
    }

    /// Her surface at a pixel, where the package has a light atlas (FigureLightSample.surface).
    public struct Surface: Sendable, Equatable {
        public var normal: SIMD2<Double>, height: Double, ahead: [Double]
        public var hairAhead: SIMD2<Double>?, about: Double?
        /// At each of `ahead`, the most of it and of the eight heights about it (docs/light.md §4); `ahead` without them.
        public var aheadMost: [Double]?
        /// At each of `hairAhead`, the most of it and of the five heights about it; `hairAhead` without them.
        public var hairAheadMost: SIMD2<Double>?
        public init(normal: SIMD2<Double>, height: Double, ahead: [Double], hairAhead: SIMD2<Double>? = nil, about: Double? = nil,
                    aheadMost: [Double]? = nil, hairAheadMost: SIMD2<Double>? = nil) {
            self.normal = normal; self.height = height; self.ahead = ahead; self.hairAhead = hairAhead; self.about = about
            self.aheadMost = aheadMost; self.hairAheadMost = hairAheadMost
        }
    }
    /// What one pixel's lighting reads (FigureLightSample). Colours premultiplied.
    public struct Sample: Sendable, Equatable {
        public var figure: SIMD4<Double>, place = SIMD2(0.5, 0.5), slope = SIMD2(0.0, 0.0), surface: Surface?
        public var toward, near, far, wide: Double, behind: SIMD4<Double>
        public init(figure: SIMD4<Double>, place: SIMD2<Double> = SIMD2(0.5, 0.5), slope: SIMD2<Double> = .zero, surface: Surface? = nil,
                    toward: Double, near: Double, far: Double, wide: Double, behind: SIMD4<Double>) {
            self.figure = figure; self.place = place; self.slope = slope; self.surface = surface
            self.toward = toward; self.near = near; self.far = far; self.wide = wide; self.behind = behind
        }
    }

    private static func ramp(_ edges: (Double, Double), _ v: Double) -> Double {
        let s = Swift.min(1, Swift.max(0, (v - edges.0) / (edges.1 - edges.0))); return s * s * (3 - 2 * s)
    }

    /// The lit pixel, premultiplied (figureLightPixel): her graded and rimmed, over the glow, over the atmosphere.
    public func pixel(_ sample: Sample) -> SIMD4<Double> {
        let f = sample.figure, a = f.w
        var straight = a > 0 ? SIMD3(f.x / a, f.y / a, f.z / a) : SIMD3<Double>()
        func luma(_ c: SIMD3<Double>) -> Double { c.x * Self.luma.x + c.y * Self.luma.y + c.z * Self.luma.z }
        if gradeAmount > 0 {
            let before = luma(straight), tinted = straight * gradeColor, after = luma(tinted), keep = after > 1e-4 ? before / after : 1
            for i in 0..<3 { straight[i] += (Swift.min(1, tinted[i] * keep) - straight[i]) * gradeAmount }
        }
        if keyStrength > 0 || keyShadow > 0 {
            func unit(_ v: Double) -> Double { Swift.min(1, Swift.max(-1, v)) }
            let across = unit(((sample.place.x - 0.5) * toward.x + (sample.place.y - 0.5) * toward.y) * keySpread)
            let facing = unit(-(sample.slope.x * toward.x + sample.slope.y * toward.y) * 1.5)
            var t = unit(across + facing * keyRound), cast = 0.0, hairShade = 0.0
            if let s = sample.surface {
                let nx = s.normal.x, ny = s.normal.y, nz = (Swift.max(0, 1 - nx * nx - ny * ny)).squareRoot() + 0.05
                let length = (nx * nx + ny * ny + nz * nz).squareRoot(), reach = (1 + Self.lightHeight * Self.lightHeight).squareRoot()
                let flat = Self.lightHeight / reach
                let form = unit(((nx * toward.x + ny * toward.y + nz * Self.lightHeight) / (length * reach) - flat) * 1.8)
                let clear = Self.ramp(Self.clearHeight, s.height) * Self.ramp(Self.clearAbout, s.about ?? s.height)
                t = unit(across * Self.surfaceAcross * (1 - clear) + form * keyRound * Self.surfaceForm)
                let skin = 1 - Self.ramp(Self.skinHeight, s.height)
                var shade = 0.0
                for i in 1...Self.castSteps {
                    let f = Double(i) / Double(Self.castSteps), h = i - 1 < s.ahead.count ? s.ahead[i - 1] : 0
                    let most = s.aheadMost.flatMap { i - 1 < $0.count ? $0[i - 1] : nil } ?? h
                    // Hair's soft edge over a garment reads as some height between the two, a collar's: what is about it tells.
                    let q = Swift.min(1, Swift.max(0, (h - s.height - castRise * f - 0.03) / 0.06))
                    shade = Swift.max(shade, q * q * (3 - 2 * q) * (1 - 0.6 * f) * (1 - skin * Self.ramp(Self.casterHeight, most)))
                }
                cast = shade * castStrength
                let hair = s.hairAhead ?? .zero, hairMost = s.hairAheadMost ?? hair
                // A modelled arm's blurred edge goes down through hair's height: what is about it tells it from hair.
                func hairAt(_ h: Double, _ most: Double) -> Double { Self.ramp(Self.hairHeight, h) * (1 - Self.ramp(Self.hairOver, most)) }
                hairShade = 0.5 * (hairAt(hair.x, hairMost.x) + hairAt(hair.y, hairMost.y)) * skin * castHair
            }
            if keyCel > 0 { t += ((Self.ramp((0.18, 0.3), t) - Self.ramp((0.18, 0.3), -t)) * 0.8 - t) * keyCel }
            t += (Swift.min(t, -0.8) - t) * cast
            for i in 0..<3 {
                let gain = 1 + keyColor[i] * keyStrength * Swift.max(t, 0) - (1 - keyShadowColor[i]) * keyShadow * Swift.max(-t, 0)
                let lit = straight[i] * gain
                // Lit, it rolls off toward 1 above 0.75 rather than clipping, never below the colour unlit.
                let rolled = lit > 0.75 ? 0.75 + 0.25 * (1 - exp(-(lit - 0.75) / 0.25)) : lit
                straight[i] = lit < straight[i] ? lit : Swift.max(straight[i], rolled)
                straight[i] *= 1 + (castHairColor[i] - 1) * hairShade
            }
        }
        if rimStrength > 0 {
            let facing = 1 - sample.toward, around = Swift.min(1, Swift.max(0, 2 * (1 - sample.near)))
            let rim = rimStrength * (facing + (around - facing) * rimWrap)
            for i in 0..<3 { straight[i] = 1 - (1 - straight[i]) * (1 - rimColor[i] * rim) }
        }
        let glow = glowStrength * sample.far * (1 - a)
        // The atmosphere keeps its distance from the outline.
        let under = (1 - glow) * (1 - Swift.min(1, 2 * sample.wide))
        var out = SIMD4<Double>()
        for i in 0..<3 { out[i] = straight[i] * a + (glowColor[i] * glow + sample.behind[i] * under) * (1 - a) }
        out.w = a + (glow + sample.behind.w * under) * (1 - a)
        return out
    }

    /// The atmosphere at a point, premultiplied (figureAtmosphereBehind): (x, y) in a frame of `width` × `height` pixels.
    public func behind(_ spots: (bokeh: [Spot], dust: [Spot]), x: Double, y: Double, width: Double, height: Double) -> SIMD4<Double> {
        var out = SIMD4<Double>()
        func over(_ spot: Spot, _ a: Double) {
            for i in 0..<3 { out[i] = (atmosphereColor[i] + (atmosphereAccent[i] - atmosphereColor[i]) * spot.hue) * a + out[i] * (1 - a) }
            out.w = a + out.w * (1 - a)
        }
        func distance(_ s: Spot) -> Double { ((x - s.x * width) * (x - s.x * width) + (y - s.y * height) * (y - s.y * height)).squareRoot() / (s.radius * height) }
        if bokeh > 0 {
            for s in spots.bokeh {
                let d = distance(s)
                over(s, s.alpha * bokeh * Self.bokehPeak * (1 - Self.ramp((0.35, 1), d)) * (0.85 + 0.15 * Self.ramp((0.55, 0.95), d)))
            }
        }
        if dust > 0 { for s in spots.dust { over(s, s.alpha * dust * Self.dustPeak * (1 - Self.ramp((0, 1), distance(s)))) } }
        return out
    }

    /// The mip level whose texels are about half of `pixels` across: four taps of it blur over about `pixels` (lodFor).
    static func lod(for pixels: Double) -> Double { Swift.min(Double(levels - 1), Swift.max(0, log2(Swift.max(1, pixels)) - 1)) }

    /// The light shader's uniforms (lightPass.ts send), as `RigMetalShaders.light`'s `LightUniforms` lays them out: over
    /// a buffer of `width` × `height` pixels, with her surface to read or not, its atmosphere as at `time`.
    func uniforms(width: Double, height: Double, surface: Bool, time: Double) -> [Float] {
        var u = [Double]()
        func c(_ c: SIMD3<Double>, _ w: Double = 0) -> [Double] { [c.x, c.y, c.z, w] }
        let key = Self.keyReach * height, rim = rimWidth * height, glow = glowRadius * height
        u += [width, height, 0, 0, toward.x, toward.y, 0, 0, keyStrength, keyShadow, keySpread, keyRound]
        u += c(keyColor) + c(keyShadowColor) + [key, Self.lod(for: key), 0, 0]
        u += [surface ? Swift.max(castStrength, 1e-4) : 0, castReach * height, castRise, Self.lightHeight]
        u += [Self.surfaceForm, keyCel, Self.surfaceAcross, 0, castHair, castHairReach * height, 0, 0] + c(castHairColor)
        u += [rimStrength, rim, rimWrap, Self.lod(for: rim)] + c(rimColor) + [glowStrength, glow, Self.lod(for: glow), 0] + c(glowColor)
        u += c(gradeColor, gradeAmount) + [bokeh, dust, 0, 0] + c(atmosphereColor) + c(atmosphereAccent)
        let none = Spot(x: 0, y: 0, radius: 1, alpha: 0, hue: 0)
        let spots = bokeh > 0 || dust > 0 ? Self.atmosphere(seed: seed, time: time)
            : (Array(repeating: none, count: Self.bokehCount), Array(repeating: none, count: Self.dustCount))
        for (list, quads) in [(spots.0, 2), (spots.1, 6)] {
            for s in list { u += [s.x * width, s.y * height, s.radius * height, s.alpha] }
            u += list.map(\.hue) + Array(repeating: 0, count: quads * 4 - list.count)
        }
        return u.map { Float($0) }
    }
}

extension RigFigureLight {
    /// All off.
    public init() { self = Self.resolve(nil) }
}

/// The light asked and the light drawn, eased toward it as the stage ticks (FigureLighting).
public struct RigFigureLighting: Sendable, Equatable {
    public private(set) var target = RigFigureLight(), now = RigFigureLight()
    public init() {}
    /// Asks for `light` (a `FigureLight` as JSON; nil for none), eased toward from the light now; `immediate` takes it at once.
    public mutating func set(_ light: JSONValue?, immediate: Bool = false) {
        target = RigFigureLight.resolve(light)
        if immediate { now = target }
    }
    /// Moves the light on by `seconds` toward what was asked: with the stage's ticks, not with each drawing.
    public mutating func advance(_ seconds: Double) { now.ease(toward: target, seconds: seconds) }
}

/// A package's light atlas (docs/light.md §7, lightAtlas.ts): for each texel of its atlas, which way her surface faces
/// there and how far forward it is. Made from the atlas's alpha and the layers alone, so every tool makes the same one.
public enum RigFigureLightAtlas {
    /// What it needs of a layer: where it lies in the atlas (shares of its size), its role, its depth.
    public struct Layer: Sendable, Equatable {
        public var atlas: SIMD4<Double>?, role: String, depth: Double?
        public init(atlas: SIMD4<Double>?, role: String, depth: Double?) { self.atlas = atlas; self.role = role; self.depth = depth }
    }
    /// Layers the light passes through: features drawn on the face and effects over it.
    static let flatRoles = ["mouth", "nose", "eye", "iri", "maniac", "lovestruck", "anger", "speechless", "accent"]
    static let solid: UInt8 = 128, margin = 48
    static let scales: [(Int, Double)] = [(3, 0.25), (9, 0.35), (22, 0.4)], faceScales: [(Int, Double)] = [(24, 0.4), (44, 0.6)]
    static let lean = 0.9, faceLean = 0.25, mostLean = 0.92, depthShare = 0.85, roundShare = 0.03

    /// Two box passes as lightAtlas.ts has them: kept in 32-bit floats, summed in 64.
    static func boxBlur(_ source: [Float], _ width: Int, _ height: Int, _ radius: Int) -> [Float] {
        var across = [Float](repeating: 0, count: width * height), out = across
        let count = Double(2 * radius + 1)
        for y in 0..<height {
            let row = y * width
            var sum = 0.0
            for x in -radius...radius { sum += Double(source[row + Swift.min(width - 1, Swift.max(0, x))]) }
            for x in 0..<width {
                across[row + x] = Float(sum / count)
                sum += Double(source[row + Swift.min(width - 1, x + radius + 1)]) - Double(source[row + Swift.max(0, x - radius)])
            }
        }
        for x in 0..<width {
            var sum = 0.0
            for y in -radius...radius { sum += Double(across[Swift.min(height - 1, Swift.max(0, y)) * width + x]) }
            for y in 0..<height {
                out[y * width + x] = Float(sum / count)
                sum += Double(across[Swift.min(height - 1, y + radius + 1) * width + x]) - Double(across[Swift.max(0, y - radius) * width + x])
            }
        }
        return out
    }

    /// The same small offset for the same texel and channel everywhere: 8 bits a channel then band less.
    static func dither(_ index: Int, _ channel: Int) -> Double {
        var h = UInt32(truncatingIfNeeded: index * 4 + channel + 1) &* 0x9E3779B1
        h ^= h >> 15; h = h &* 0x85EBCA6B; h ^= h >> 13
        return Double(h) / 4294967296
    }

    /// JavaScript's Math.round, Math.max and Math.min (NaN if either is).
    static func jsRound(_ v: Double) -> Double { (v + 0.5).rounded(.down) }
    static func jsMax(_ a: Double, _ b: Double) -> Double { a.isNaN || b.isNaN ? .nan : Swift.max(a, b) }
    static func jsMin(_ a: Double, _ b: Double) -> Double { a.isNaN || b.isNaN ? .nan : Swift.min(a, b) }

    /// The light atlas for an atlas of `width` × `height` RGBA texels (alpha read only) and its layers
    /// (makeFigureLightAtlas): RGBA, not premultiplied, laid out as the atlas is.
    public static func make(pixels: [UInt8], width: Int, height: Int, layers: [Layer]) -> [UInt8] {
        var out = [UInt8](repeating: 0, count: width * height * 4)
        guard pixels.count >= out.count else { return out }
        func store(_ v: Double) -> UInt8 { let f = v.rounded(.down); return f.isNaN ? 0 : UInt8(Swift.min(255, Swift.max(0, f))) }
        for layer in layers {
            guard let rect = layer.atlas, !flatRoles.contains(where: { layer.role.hasPrefix($0) }) else { continue }
            // As lightAtlas.ts places it, in doubles: a rectangle with a part missing (NaN) or lying off the atlas is no
            // rectangle, and is passed over.
            let fw = Double(width), fh = Double(height)
            let fl = jsMax(0, jsRound(rect.x * fw)), ft = jsMax(0, jsRound(rect.y * fh))
            let fwide = jsMin(fw - fl, jsRound(rect.z * fw)), fhigh = jsMin(fh - ft, jsRound(rect.w * fh))
            guard fwide >= 2, fhigh >= 2 else { continue }
            // Now in the atlas: a width of 2 or more leaves `left` at most two short of the atlas's, and so for `top`.
            let left = Int(fl), top = Int(ft), w = Int(fwide), h = Int(fhigh)
            let pw = w + 2 * margin, ph = h + 2 * margin
            var alpha = [Float](repeating: 0, count: pw * ph)
            for y in 0..<h { for x in 0..<w {
                let a = pixels[((top + y) * width + left + x) * 4 + 3]
                alpha[(y + margin) * pw + x + margin] = a >= solid ? Float(Double(a) / 255) : 0
            } }
            var rounding = [Float](repeating: 0, count: pw * ph), slopeX = rounding, slopeY = rounding
            for (radius, weight) in layer.role == "face" ? faceScales : scales {
                let blurred = boxBlur(boxBlur(alpha, pw, ph, radius), pw, ph, radius)
                for y in 1..<(ph - 1) { for x in 1..<(pw - 1) {
                    let i = y * pw + x
                    rounding[i] = Float(Double(rounding[i]) + weight * Double(blurred[i]))
                    slopeX[i] = Float(Double(slopeX[i]) + weight * Double(radius) * (Double(blurred[i + 1]) - Double(blurred[i - 1])))
                    slopeY[i] = Float(Double(slopeY[i]) + weight * Double(radius) * (Double(blurred[i + pw]) - Double(blurred[i - pw])))
                } }
            }
            let leanBy = layer.role == "face" ? faceLean : lean
            let depth = layer.depth.flatMap { $0.isFinite ? $0 : nil } ?? 1
            let base = Swift.min(1, Swift.max(0, (depth - 0.5) / 0.8)) * depthShare
            for y in 0..<h { for x in 0..<w {
                let texel = (top + y) * width + left + x, a = pixels[texel * 4 + 3]
                guard a >= solid else { continue }
                let i = (y + margin) * pw + x + margin
                var nx = -Double(slopeX[i]) * leanBy, ny = -Double(slopeY[i]) * leanBy
                let l = (nx * nx + ny * ny).squareRoot()
                if l > mostLean { nx *= mostLean / l; ny *= mostLean / l }
                out[texel * 4] = store((nx * 0.5 + 0.5) * 255 + dither(texel, 0))
                out[texel * 4 + 1] = store((ny * 0.5 + 0.5) * 255 + dither(texel, 1))
                out[texel * 4 + 2] = store(Swift.min(1, base + roundShare * Double(rounding[i])) * 255 + dither(texel, 2))
                out[texel * 4 + 3] = a
            } }
        }
        return out
    }

    /// A package's light atlas as a host makes it: from its playback's layers (as the manifest wrote them) and its atlas
    /// PNG as it came, before anything here clears, fills or cuts them. Its width and height are the PNG's.
    public static func make(manifest: Data, atlasPNG: Data) throws -> (width: Int, height: Int, pixels: [UInt8]) {
        let json = try JSONDecoder().decode(JSONValue.self, from: manifest)
        let playback = json["anime25dPlayback"] == .null ? json : json["anime25dPlayback"]
        let layers = playback["layers"].array.map { l -> Layer in
            let a = l["atlas"]
            let rect: SIMD4<Double>? = a.object.isEmpty ? nil : SIMD4(a["x"].finiteNumber ?? .nan, a["y"].finiteNumber ?? .nan, a["w"].finiteNumber ?? .nan, a["h"].finiteNumber ?? .nan)
            return Layer(atlas: rect, role: l["role"].string ?? "", depth: l["depth"].finiteNumber)
        }
        let atlas = try pixels(of: atlasPNG)
        return (atlas.width, atlas.height, make(pixels: atlas.pixels, width: atlas.width, height: atlas.height, layers: layers))
    }

    /// An image's RGBA texels; only their alpha is read, which premultiplying leaves as it was.
    static func pixels(of image: Data) throws -> (width: Int, height: Int, pixels: [UInt8]) {
        let unreadable = FigureError.invalid(String(localized: "rigAsset.error.atlasDecode", defaultValue: "无法解码图集"))
        guard let source = CGImageSourceCreateWithData(image as CFData, [kCGImageSourceShouldCache: false] as CFDictionary),
              let picture = CGImageSourceCreateImageAtIndex(source, 0, nil), picture.width <= 8192, picture.height <= 8192 else { throw unreadable }
        let (w, h) = (picture.width, picture.height)
        var bytes = [UInt8](repeating: 0, count: w * h * 4)
        let drawn = bytes.withUnsafeMutableBytes { buffer -> Bool in
            guard let context = CGContext(data: buffer.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: CGColorSpaceCreateDeviceRGB(),
                                          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder32Big.rawValue) else { return false }
            context.draw(picture, in: CGRect(x: 0, y: 0, width: w, height: h))
            return true
        }
        guard drawn else { throw unreadable }
        return (w, h, bytes)
    }
}
