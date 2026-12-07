import Foundation
import FigureOrderedJSON
import enum FigureJSONValue.JSONValue

// Preserve the backend serde number variant and destination precision.
// Destination integer widths are checked separately by host admission.
extension RigHostJSON {
    private enum RuntimeNumberVariant {
        case unsigned(UInt64), signed(Int64), negativeUnsigned(UInt64), lexical(String)

        init(_ literal: JSONNumberLiteral) {
            let token = literal.rawValue
            let integerSyntax = !token.utf8.contains(where: { $0 == 46 || $0 == 69 || $0 == 101 })
            if integerSyntax {
                if token.hasPrefix("-") {
                    if let magnitude = UInt64(token.dropFirst()) {
                        if magnitude != 0, let value = Int64(token) {
                            self = .signed(value)
                        } else {
                            // Source serde_json de.rs:517–521. This includes -0 and negative
                            // magnitude > Int64.max + 1 but <= UInt64.max. Preserve its f64
                            // integer cast before the f32 visitor, including double rounding.
                            self = .negativeUnsigned(magnitude)
                        }
                        return
                    }
                } else if let value = UInt64(token) {
                    self = .unsigned(value); return
                }
            }
            self = .lexical(RigHostJSON.normalizedFloatToken(token))
        }
        var integerVariant: Bool {
            switch self { case .unsigned, .signed: return true; default: return false }
        }
        public var double: Double? {
            switch self {
            case .unsigned(let value): return Double(value)
            case .signed(let value): return Double(value)
            case .negativeUnsigned(let value): return -Double(value)
            case .lexical(let token): return Double(token)
            }
        }
        public var single: Float? {
            switch self {
            case .unsigned(let value): return Float(value)
            case .signed(let value): return Float(value)
            case .negativeUnsigned(let value): return Float(-Double(value))
            case .lexical(let token): return Float(token)
            }
        }
    }

    // General lexical transformation, never a token-specific exception. Source serde_json
    // lexical/parse.rs:49–56 also strips fractional trailing zeros before long-digit parsing.
    // Keep the original raw token and source numeric variant; this string is conversion-only.
    // At least one fractional digit remains so the native parser receives valid JSON syntax.
    private static func normalizedFloatToken(_ token: String) -> String {
        let bytes = Array(token.utf8)
        guard let dot = bytes.firstIndex(of: 46) else { return token }
        let exponent = bytes.firstIndex(where: { $0 == 69 || $0 == 101 }) ?? bytes.count
        var end = exponent
        while end > dot + 2, bytes[end - 1] == 48 { end -= 1 }
        guard end != exponent else { return token }
        return String(decoding: bytes[..<end],as: UTF8.self)
            + String(decoding: bytes[exponent...],as: UTF8.self)
    }

    public static func numberValue(_ literal: JSONNumberLiteral, as shape: Shape) throws -> JSONValue {
        let variant = RuntimeNumberVariant(literal)
        if case .integer = shape, !variant.integerVariant { throw NumberFailure.integerRequired }
        if case .float32 = shape {
            guard let value = variant.single, value.isFinite else { throw NumberFailure.outOfRange }
            return .number(Double(value))
        }
        guard let value = variant.double, value.isFinite else { throw NumberFailure.outOfRange }
        switch variant {
        case .unsigned(let integer) where integer > 9_007_199_254_740_992:
            return .integer(literal.rawValue)
        case .signed(let integer) where integer < -9_007_199_254_740_992:
            return .integer(literal.rawValue)
        default: return .number(value)
        }
    }
}
