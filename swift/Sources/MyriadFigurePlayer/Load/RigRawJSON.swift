import Foundation
import FigureOrderedJSON
import enum FigureJSONValue.JSONValue

/// Rig-package JSON with byte-exact keys. Runtime typed views may use Swift dictionaries;
/// preserved fields must never be serialized from those canonically-equivalent projections.
public indirect enum RigRawJSON: Sendable {
    public struct Key: Hashable, Sendable {
        public let string: String, bytes: [UInt8]
        public init(_ string: String) { self.string = string; bytes = Array(string.utf8) }
        public static func == (a: Self, b: Self) -> Bool { a.bytes == b.bytes }
        public func hash(into hasher: inout Hasher) { hasher.combine(bytes) }
    }
    case null, boolean(Bool), string(String), numberLiteral(JSONNumberLiteral)
    case array([Self]), object([Key:Self])
    public enum Failure: Error { case invalidJSON, nestingLimit }
    public subscript(_ key: String) -> Self? { if case .object(let fields) = self { fields[Key(key)] } else { nil } }
    public var fields: [Key:Self]? { if case .object(let fields) = self { fields } else { nil } }
    public var isNull: Bool { if case .null = self { true } else { false } }

    public static func parse(_ data: Data, maximumDepth: Int = 127, check: () throws -> Void = {}) throws -> Self {
        try parse(data, maximumDepth: maximumDepth, check: check) { _, _ in }
    }
    /// `parse`, told each key of an object as the text comes to it, and how many objects and lists that object is within.
    static func parse(_ data: Data, maximumDepth: Int = 127, check: () throws -> Void = {}, key met: (Int, Key) -> Void) throws -> Self {
        try check()
        guard data.count <= RigManifestDocument.maximumBytes, String(data: data,encoding: .utf8) != nil else { throw RigSourcePackageCompiler.Failure.invalidPackage }
        return try data.withUnsafeBytes { buffer in
            let bytes = buffer.bindMemory(to: UInt8.self)
            var index = 0, count = 0
            func whitespace() { while index < bytes.count && [9,10,13,32].contains(bytes[index]) { index += 1 } }
            func take(_ byte: UInt8) -> Bool { whitespace(); if index < bytes.count && bytes[index] == byte { index += 1; return true }; return false }
            func quoted() throws -> String {
                guard index < bytes.count, bytes[index] == 34 else { throw Failure.invalidJSON }
                let start = index; index += 1
                while index < bytes.count {
                    let byte = bytes[index]; index += 1
                    if byte == 34 {
                        guard case .string(let string) = try FigureOrderedJSON.JSONValue.parse(Data(bytes[start..<index])) else { throw Failure.invalidJSON }
                        return string
                    }
                    if byte == 92 { guard index < bytes.count else { throw Failure.invalidJSON }; index += 1 }
                }
                throw Failure.invalidJSON
            }
            func value(_ depth: Int) throws -> Self {
                count += 1; if count % 256 == 0 { try check() }
                whitespace(); guard index < bytes.count else { throw Failure.invalidJSON }
                switch bytes[index] {
                case 123:
                    guard depth < maximumDepth else { throw Failure.nestingLimit }; index += 1
                    var fields: [Key:Self] = [:]
                    if take(125) { return .object(fields) }
                    while true {
                        whitespace(); let key = Key(try quoted())
                        guard take(58) else { throw Failure.invalidJSON }
                        met(depth, key)
                        fields[key] = try value(depth + 1)
                        if take(125) { return .object(fields) }
                        guard take(44) else { throw Failure.invalidJSON }
                    }
                case 91:
                    guard depth < maximumDepth else { throw Failure.nestingLimit }; index += 1
                    var items: [Self] = []
                    if take(93) { return .array(items) }
                    while true {
                        items.append(try value(depth + 1))
                        if take(93) { return .array(items) }
                        guard take(44) else { throw Failure.invalidJSON }
                    }
                case 34: return .string(try quoted())
                default:
                    let start = index
                    while index < bytes.count && ![9,10,13,32,44,93,125].contains(bytes[index]) { index += 1 }
                    let scalar = try FigureOrderedJSON.JSONValue.parse(Data(bytes[start..<index]))
                    switch scalar {
                    case .null: return .null
                    case .boolean(let v): return .boolean(v)
                    case .numberLiteral(let n): return .numberLiteral(n)
                    default: throw Failure.invalidJSON
                    }
                }
            }
            let result = try value(0); whitespace()
            guard index == bytes.count else { throw Failure.invalidJSON }
            try check(); return result
        }
    }
    public static func from(_ value: JSONValue) throws -> Self { try parse(JSONEncoder().encode(value)) }
    public func data(check: () throws -> Void = {}) throws -> Data {
        var output = Data(), count = 0
        func append(_ text: String) throws {
            guard text.utf8.count <= RigManifestDocument.maximumBytes - output.count else { throw RigSourcePackageCompiler.Failure.invalidPackage }
            output.append(contentsOf: text.utf8)
        }
        func write(_ value: Self) throws {
            count += 1; if count % 256 == 0 { try check() }
            switch value {
            case .null: try append("null")
            case .boolean(let b): try append(b ? "true" : "false")
            case .numberLiteral(let n): try append(n.rawValue)
            case .string(let s): try append(FigureOrderedJSON.JSONValue.string(s).serialized())
            case .array(let items):
                try append("[")
                for (i,item) in items.enumerated() { if i > 0 { try append(",") }; try write(item) }
                try append("]")
            case .object(let fields):
                try append("{")
                for (i,key) in fields.keys.sorted(by: { $0.bytes.lexicographicallyPrecedes($1.bytes) }).enumerated() {
                    if i > 0 { try append(",") }
                    try append(FigureOrderedJSON.JSONValue.string(key.string).serialized()); try append(":"); try write(fields[key]!)
                }
                try append("}")
            }
        }
        try check(); try write(self); try check(); return output
    }
}

extension RigRawJSON {
    /// A number as written in the package (its digits kept), for an app that writes raw fields back.
    public typealias NumberLiteral = FigureOrderedJSON.JSONNumberLiteral
}
