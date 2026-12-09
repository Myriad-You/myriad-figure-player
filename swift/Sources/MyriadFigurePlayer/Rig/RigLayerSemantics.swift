import Foundation

/// rig/anime25dLayerSemantics.ts and anime25drig/layerGpuBinding.ts layer classification.
public enum RigLayerSemantics {
    public struct Descriptor: Codable, Sendable { public let depth: Double, fade: String? }
    public static let descriptors: [String:Descriptor] = [
        "accent-music-notes":.init(depth: 1.3,fade: "accentNotes"),"accent-question":.init(depth: 1.3,fade: "accentQuestion"),"accent-sleep":.init(depth: 1.3,fade: "accentSleep"),"accent-sparkle":.init(depth: 1.3,fade: "accentSparkle"),"accent-blush":.init(depth: 1.035,fade: "accentBlush"),
        "back-hair":.init(depth: 0.55,fade: nil),"bottomwear":.init(depth: 0.88,fade: nil),"legwear":.init(depth: 0.87,fade: nil),"footwear":.init(depth: 0.87,fade: nil),"collar-back":.init(depth: 0.94,fade: nil),"neck":.init(depth: 0.95,fade: nil),"collar-front":.init(depth: 0.955,fade: nil),"topwear":.init(depth: 0.9,fade: nil),"handwear":.init(depth: 0.86,fade: nil),"arm-variant":.init(depth: 0.86,fade: "armVariant"),"arm-variant-hand":.init(depth: 0.86,fade: "armVariant"),"earwear":.init(depth: 0.97,fade: nil),"neckwear":.init(depth: 1,fade: nil),"eyewear":.init(depth: 1.16,fade: nil),"wings":.init(depth: 1,fade: nil),"tail":.init(depth: 1,fade: nil),"objects":.init(depth: 1,fade: nil),"ears":.init(depth: 0.96,fade: nil),"face":.init(depth: 1,fade: nil),"facedetail":.init(depth: 1.02,fade: nil),"lovestruck-face-effect":.init(depth: 1.04,fade: "lovestruckFace"),"maniac-eye-shadow":.init(depth: 1.04,fade: "maniacEyeShadow"),"maniac-mouth-shadow":.init(depth: 1.07,fade: "maniacMouthShadow"),"headwear":.init(depth: 1.2,fade: nil),"mouth-close":.init(depth: 1.08,fade: "mouthClose"),"mouth-open":.init(depth: 1.08,fade: "mouthOpen"),"mouth-wide":.init(depth: 1.08,fade: "mouthWide"),"mouth-round":.init(depth: 1.08,fade: "mouthRound"),"mouth-narrow":.init(depth: 1.08,fade: "mouthNarrow"),"mouth-cry":.init(depth: 1.08,fade: "mouthCry"),"mouth-maniac":.init(depth: 1.08,fade: "mouthManiac"),"mouth-silly":.init(depth: 1.08,fade: "mouthSilly"),"lovestruck-drool":.init(depth: 1.09,fade: "lovestruckDrool"),"nose":.init(depth: 1.15,fade: nil),"eyewhite":.init(depth: 1.06,fade: "eyeOpen"),"eyebrow":.init(depth: 1.14,fade: nil),"irides":.init(depth: 1.08,fade: "eyeOpen"),"lovestruck-heart":.init(depth: 1.1,fade: "lovestruckHeart"),"eyelash":.init(depth: 1.12,fade: "eyeOpen"),"eye-close":.init(depth: 1.12,fade: "eyeClose"),"eye-close2":.init(depth: 1.12,fade: "eyeClose"),"eye-dizzy":.init(depth: 1.12,fade: "eyeDizzy"),"eye-squeeze":.init(depth: 1.12,fade: "eyeSqueeze"),"eye-cry":.init(depth: 1.12,fade: "eyeCry"),"eye-silly-white":.init(depth: 1.12,fade: "eyeSilly"),"iris-silly":.init(depth: 1.13,fade: "eyeSilly"),"front-hair":.init(depth: 1.28,fade: nil),"anger-mark":.init(depth: 1.3,fade: "angerMark"),"speechless-sweat":.init(depth: 1.3,fade: "speechlessSweat")
    ]
    private static let aliases = ["hair":"front-hair","hairf":"front-hair","hairb":"back-hair","eyes":"eyelash","eyer":"eyelash-r","eyel":"eyelash-l","browr":"eyebrow-r","browl":"eyebrow-l","earr":"ears-r","earl":"ears-l","eyebg":"eyewhite","eyeclose":"eye-close","eyeclose2":"eye-close2","necklace":"neckwear","pendant":"neckwear","amulet":"neckwear","glasses":"eyewear","goggles":"eyewear","earrings":"earwear","ear-ornament":"earwear","hairclip":"headwear","hairpin":"headwear","hair-ornament":"headwear"]
    private static let body: Set<String> = ["neck","neckwear","topwear","bottomwear","legwear","footwear","handwear","arm-variant","collar-front","collar-back","wings","tail"]
    private static let rigid: Set<String> = ["neckwear","eyewear","earwear","headwear","wings","tail","objects","arm-variant","unknown"]
    private static let extras: Set<String> = ["unknown","objects","wings","tail"]
    // ECMAScript whitespace differs from ICU \s (notably NEL and BOM).
    private static let whitespace = "\u{0009}\u{000A}\u{000B}\u{000C}\u{000D}\u{0020}\u{00A0}\u{1680}\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\u{2005}\u{2006}\u{2007}\u{2008}\u{2009}\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}"
    private static func replace(_ value: String, _ pattern: String, _ replacement: String) -> String { value.replacingOccurrences(of: pattern,with: replacement,options: .regularExpression) }
    public static func canonicalName(_ value: String?) -> String {
        // Foundation's fixed locale supplies contextual Unicode mappings (for example final sigma)
        // used by ECMAScript toLowerCase, independent of the user's current locale.
        var name = (value ?? "").precomposedStringWithCompatibilityMapping.trimmingCharacters(in: CharacterSet(charactersIn: whitespace)).lowercased(with: Locale(identifier: "en_US_POSIX"))
        name = replace(name,"[\(whitespace)]*(?:のコピー|copy)(?:[\(whitespace)]*[0-9]+)?$","")
        name = replace(name,"[\(whitespace)_]+","-")
        return replace(name,"-+","-")
    }
    public static func parts(_ name: String) -> (base: String, suffix: String) {
        guard let range = name.range(of: "(?:-(?:[0-9]+|l|r|left|right|top|bottom))+$",options: .regularExpression) else { return (name,"") }
        return (String(name[..<range.lowerBound]),String(name[range]))
    }
    public static func normalizedName(_ value: String?) -> String {
        var name = canonicalName(value)
        if name == "eyelash-c" { name = "eye-close" }; if name == "mouth-c" { name = "mouth-close" }
        if name == "mouth" || name.range(of: "^mouth-?[0-9]+$",options: .regularExpression) != nil { name = "mouth-open" }
        if name == "レイヤー-1" { name = "facedetail" }
        let p = parts(name); return (aliases[p.base] ?? p.base) + p.suffix
    }
    public static func baseRole(_ normalizedName: String) -> String? { let base = parts(normalizedName).base; return descriptors[base] == nil ? nil : base }
    public static func group(role: String, fallback: String) -> String { body.contains(role) ? "body" : role == "objects" || descriptors[role] == nil ? fallback : "head" }
    public static func resolved(name: String, role: String, group: String) -> (role: String, group: String) {
        let role = role == "unknown" ? baseRole(normalizedName(name)) ?? role : role
        return (role,Self.group(role: role,fallback: group))
    }
    /// isAnime25DLiningPiece (12f8708d4, 53aaeb640): a garment's lining the import tucked behind the legs or the neck is a
    /// piece of that garment, not the garment: what looks for the top or the skirt itself passes it by.
    public static func isLiningPiece(_ name: String) -> Bool { name.range(of: #"-lining(?:-\d+)?$"#,options: .regularExpression) != nil }
    /// isAnime25DRigidAttachment: the kinds of accessory held rigid, unless they sway as hair or fade with an expression. A
    /// gesture arm (`fade` `armVariant`) fades in and out whole, and rides the top like a pin.
    public static func rigidAttachment(role: String, fade: String?, phys: String?) -> Bool { ((fade ?? "").isEmpty || fade == "armVariant") && (phys ?? "").isEmpty && rigid.contains(role) }
    public static func affectsFraming(role: String, width: Double, height: Double, documentArea: Double, lowerBodyFrames: Bool = false) -> Bool { (lowerBodyFrames || !["bottomwear","legwear","footwear"].contains(role)) && (!extras.contains(role) || width * height < documentArea * 0.5) }
    public static func baseName(role: String) -> String { role == "front-hair" ? "front hair" : role == "back-hair" ? "back hair" : role.replacingOccurrences(of: "-",with: "_") }
    public enum RenderKind: String, Codable, Sendable { case neck, eyewhite, iris, ordinary }
    public static func renderKind(name: String, role: String) -> RenderKind {
        if role == "neck" { return .neck }
        if name.hasPrefix("eyewhite") || role == "eye-silly-white" { return .eyewhite }
        if name.hasPrefix("irides") || role == "iris-silly" || role == "lovestruck-heart" { return .iris }
        return .ordinary
    }
}

/// layerDeformationPolicy.ts. These flags decide CPU-local versus shader-global work.
public struct RigLayerDeformationPolicy: Codable, Sendable {
    public struct Input: Codable, Sendable {
        public var baseRole: String, fade: String?
        public var hairPhysics, hasBangWeights, hasFrontHairParallax, hasCollarContact: Bool
        public var shellDeformation, torsoShellDeformation, rigidAttachment: Bool?
        public var standing: Bool? = nil
    }
    public let shaderGlobalTransform, localDynamic: Bool
    public let deformationExtensions: [String]
    public init(_ i: Input) {
        if i.rigidAttachment == true { shaderGlobalTransform = true; localDynamic = false; deformationExtensions = ["rigid-surface-attachment"]; return }
        let coupled = i.shellDeformation == true || i.torsoShellDeformation == true || i.hasCollarContact || i.hasFrontHairParallax || i.hairPhysics || i.hasBangWeights || i.standing == true || ["neck","collar_back","collar_front","topwear","handwear"].contains(i.baseRole)
        shaderGlobalTransform = !coupled
        localDynamic = coupled || ["eye_close","eye_close2","eye_dizzy","eye_squeeze","eye_cry","eyebrow","face","nose","topwear","handwear","neck","collar_back","collar_front"].contains(i.baseRole) || (!(i.fade ?? "").isEmpty && !["maniacEyeShadow","maniacMouthShadow"].contains(i.fade!))
        var e = [String](); let mouth = RigMouthDeformation.resolve(fade: i.fade)
        if ["eyeDizzy","eyeSqueeze","eyeCry","eyeSilly","lovestruckHeart"].contains(i.fade ?? "") { e.append("expression-eye-geometry") }
        if ["lovestruckFace","lovestruckDrool","angerMark","speechlessSweat"].contains(i.fade ?? "") { e.append("stylized-overlay-geometry") }
        if mouth == .continuous { e.append("continuous-mouth-geometry") }; if mouth == .cry { e.append("cry-mouth-geometry") }
        if i.baseRole == "face" || mouth != nil { e.append("jaw-face-coupling") }
        if i.baseRole == "nose" { e.append("stylized-nose-lift") }; if i.hasCollarContact { e.append("collar-contact") }
        if ["neck","collar_back","collar_front"].contains(i.baseRole) { e.append("neck-collar-continuity") }
        if i.baseRole == "topwear" { e.append("geometry-weighted-chest") }; if i.hairPhysics { e.append("length-scaled-hair-physics") }
        if i.hasFrontHairParallax { e.append("front-hair-depth-release") }; if i.shellDeformation == true { e.append("ellipsoid-shell") }; if i.torsoShellDeformation == true { e.append("elliptic-torso-shell") }
        deformationExtensions = e
    }
}
