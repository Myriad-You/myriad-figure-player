import Foundation

/// The layers a package draws and what each shows of her (rig/anime25dCapabilities.ts:34).
public enum RigAssetCapabilities {
    public struct Layer: Codable, Sendable {
        public var id: String, role: String?, side: String?, slot: String?, variant: String?
        public init(id: String, role: String? = nil, side: String? = nil, slot: String? = nil, variant: String? = nil) {
            self.id = id; self.role = role; self.side = side; self.slot = slot; self.variant = variant
        }
    }
    public static func has(_ capability: String, layers: [Layer]) -> Bool {
        func layer(_ name: String) -> Bool {
            layers.contains { l in l.role == name || [name,"a25d-" + name].contains { l.id == $0 || l.id.hasPrefix($0 + "-") } }
        }
        func side(_ role: String, _ side: String) -> Bool { layers.contains { $0.role == role && $0.side == side } || layer(role + "-" + side) }
        func variant(_ slot: String, _ variant: String) -> Bool { layers.contains { $0.slot == slot && $0.variant == variant } }
        func eyes(_ name: String) -> Bool { variant("eye-left",name) && variant("eye-right",name) }
        switch capability {
        case "music-notes": return layer("accent-music-notes")
        case "question-mark": return layer("accent-question")
        case "sleep-z": return layer("accent-sleep")
        case "sparkles": return layer("accent-sparkle")
        case "blush": return layer("accent-blush")
        case "separate-face": return layer("face")
        case "independent-eyes": return eyes("open")
        case "blink": return eyes("closed")
        case "dizzy-eye-variant": return eyes("dizzy")
        case "squeeze-eye-variant": return eyes("squeeze")
        case "cry-eye-variant": return eyes("cry")
        case "silly-eye-variant": return eyes("silly")
        case "lovestruck-heart-pupils": return side("lovestruck-heart","left") && side("lovestruck-heart","right")
        case "lovestruck-face-effects": return layer("lovestruck-face-effect") && layer("lovestruck-drool")
        case "cry-mouth-variant": return variant("mouth","cry")
        case "maniac-mouth-variant": return variant("mouth","maniac")
        case "silly-mouth-variant": return variant("mouth","silly")
        case "mouth-shapes": return ["closed","open","wide","round","narrow"].allSatisfy { variant("mouth",$0) }
        case "separate-front-hair": return layer("front-hair")
        // Hair drawn all in front of the shoulders leaves none behind the head to separate (35a14e1ab).
        case "separate-back-hair": return layer("back-hair") || layer("front-hair")
        case "separate-topwear": return layer("topwear")
        case "rigid-left-arm-fragment": return side("handwear","left")
        case "rigid-right-arm-fragment": return side("handwear","right")
        default: return false
        }
    }
}
