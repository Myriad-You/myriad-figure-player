import Foundation

/// A JSON value as the figure reads it: an integer past 2^53 keeps its digits (`integer`), any other number is a Double.
public enum JSONValue: Codable, Sendable, Equatable {
    case null, bool(Bool), number(Double), integer(String), string(String), array([JSONValue]), object([String: JSONValue])
    public init(from decoder: Decoder) throws {
        let c = try decoder.singleValueContainer()
        if c.decodeNil() { self = .null }
        else if let v = try? c.decode(Bool.self) { self = .bool(v) }
        else if let v = try? c.decode(Int64.self) {
            self = (-9_007_199_254_740_992...9_007_199_254_740_992).contains(v) ? .number(Double(v)) : .integer(String(v))
        }
        else if let v = try? c.decode(UInt64.self) {
            self = v <= 9_007_199_254_740_992 ? .number(Double(v)) : .integer(String(v))
        }
        else if let v = try? c.decode(Double.self) { self = .number(v) }
        else if let v = try? c.decode(String.self) { self = .string(v) }
        else if let v = try? c.decode([JSONValue].self) { self = .array(v) }
        else { self = .object(try c.decode([String: JSONValue].self)) }
    }
    public func encode(to encoder: Encoder) throws {
        var c = encoder.singleValueContainer()
        switch self {
        case .null: try c.encodeNil()
        case .bool(let v): try c.encode(v)
        case .number(let v): try c.encode(v)
        case .integer(let v):
            if let signed = Int64(v) { try c.encode(signed) }
            else if let unsigned = UInt64(v) { try c.encode(unsigned) }
            else { throw EncodingError.invalidValue(v, .init(codingPath: encoder.codingPath, debugDescription: "JSON 整数超出 64 位范围")) }
        case .string(let v): try c.encode(v)
        case .array(let v): try c.encode(v)
        case .object(let v): try c.encode(v)
        }
    }
    public subscript(_ key: String) -> JSONValue { if case .object(let o) = self { o[key] ?? .null } else { .null } }
    public var string: String? { if case .string(let s) = self { s } else { nil } }
    public var array: [JSONValue] { if case .array(let a) = self { a } else { [] } }
    public var object: [String: JSONValue] { if case .object(let o) = self { o } else { [:] } }
    public func json() throws -> String { String(decoding: try JSONEncoder().encode(self), as: UTF8.self) }
    public static func parse(_ text: String) throws -> Self { try JSONDecoder().decode(Self.self, from: Data(text.utf8)) }
    /// A number as a finite Double, whether it was written as an integer or a float; anything else,
    /// and an infinite or NaN value, is none.
    public var finiteNumber: Double? {
        let n: Double?; switch self { case .number(let v): n = v; case .integer(let v): n = Double(v); default: n = nil }; return n.flatMap { $0.isFinite ? $0 : nil }
    }
}
