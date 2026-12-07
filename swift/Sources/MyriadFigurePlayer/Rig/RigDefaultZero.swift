/// New physical frame channels default to zero when reading an earlier recorded frame.
@propertyWrapper public struct RigDefaultZero: Decodable, Sendable {
    public var wrappedValue: Double
    public init(wrappedValue: Double) { self.wrappedValue = wrappedValue }
    public init(from decoder: any Decoder) throws { wrappedValue = try decoder.singleValueContainer().decode(Double.self) }
}
extension KeyedDecodingContainer {
    public func decode(_ type: RigDefaultZero.Type, forKey key: Key) throws -> RigDefaultZero {
        try decodeIfPresent(type,forKey: key) ?? .init(wrappedValue: 0)
    }
}
