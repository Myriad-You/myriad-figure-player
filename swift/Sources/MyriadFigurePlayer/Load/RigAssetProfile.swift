import Foundation

/// rig/anime25dImportProfile.ts and shared/merope_rig_contract.json.
/// An absent package profile means bust; an explicit invalid value is never inferred.
public enum RigAssetProfile: String, Codable, CaseIterable, Sendable {
    case bust, fullBody
    public var includesLowerBody: Bool { self == .fullBody }
    /// anime25dImportProfile.ts:25 `stageMargin` (a5b08514f): room left beside the content on each side, as a share of its
    /// padded width. A standing figure sways from its feet about a tenth of its height each way, as a full-body 2D idle
    /// does, and is cut off without it; the registered canvas stays the contract's.
    public var stageMargin: Double { self == .fullBody ? 0.25 : 0 }
    public func contract(in shared: JSONValue) -> JSONValue { shared["characterAsset"]["profiles"][rawValue] }
    public static func read(_ value: JSONValue) throws -> Self {
        guard let profile = value.object["profile"] else { return .bust }
        guard let name = profile.string, let result = Self(rawValue: name) else { throw RigSourcePackageCompiler.Failure.assetContract }
        return result
    }
}
