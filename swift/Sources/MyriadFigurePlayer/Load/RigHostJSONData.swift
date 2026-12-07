import Foundation
import FigureOrderedJSON
import enum FigureJSONValue.JSONValue

extension RigHostJSON {
    enum NumberFailure: Error { case integerRequired, outOfRange }

    /// Check serde's number variant before Foundation erases `4` vs `4.0` vs `4e0`.
    /// Only the host contract uses this entry; the JavaScript manifest reader stays separate.
    public static func decode(_ data: Data, as shape: Shape, check: () throws -> Void) throws -> JSONValue {
        try convert(admit(data,as: shape,check: check),as: shape,hostNumbers: true,check: check)
    }
    public static func convert(_ parsed: RigRawJSON, as shape: Shape, hostNumbers: Bool = false, check: () throws -> Void) throws -> JSONValue {
        var count = 0
        func convert(_ value: RigRawJSON, _ shape: Shape) throws -> JSONValue {
            count += 1
            if count % 512 == 0 { try check() }
            switch value {
            case .null: return .null
            case .boolean(let b): return .bool(b)
            case .string(let s): return .string(s)
            case .numberLiteral(let n):
                if hostNumbers { return try numberValue(n,as: shape) }
                switch shape {
                case .integer, .float32: return try numberValue(n,as: shape)
                default: break
                }
                // External JavaScript/raw packages retain their existing numeric projection.
                let token = n.rawValue
                let integral = token != "-0" && !token.utf8.contains(where: { $0 == 46 || $0 == 69 || $0 == 101 })
                    && (token.hasPrefix("-") ? Int64(token) != nil : UInt64(token) != nil)
                guard let double = Double(token), double.isFinite else { throw NumberFailure.outOfRange }
                if integral, (UInt64(token).map { $0 > 9_007_199_254_740_992 } ?? false)
                    || (Int64(token).map { $0 < -9_007_199_254_740_992 } ?? false) { return .integer(token) }
                return .number(double)
            case .array(let items):
                let shapes: [Shape]
                switch shape {
                case .array(let element): shapes = Array(repeating: element,count: items.count)
                case .structure(let names,let nested):
                    let names = sequenceNames(names,rawItems: items)
                    guard items.count <= names.count else { throw Failure.excessStructFields }
                    shapes = names.prefix(items.count).map { nested[$0] ?? .raw }
                default: shapes = Array(repeating: .raw,count: items.count)
                }
                return .array(try zip(items,shapes).map { try convert($0,$1) })
            case .object(let fields):
                var result: [String:JSONValue] = [:]
                for (rawKey,value) in fields {
                    let key = rawKey.string
                    let field: Shape
                    switch shape {
                    case .structure(_,let nested), .record(let nested): field = nested[key] ?? .raw
                    case .dictionary(let element): field = element
                    default: field = .raw
                    }
                    result[key] = try convert(value,field)
                }
                return .object(result)
            }
        }
        let result = try normalize(convert(parsed,shape),as: shape)
        try check(); return result
    }
}
