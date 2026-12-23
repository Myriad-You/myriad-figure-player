import Foundation
import FigureJSONValue

/// The figure package's versions (myriad-figure-player docs/format.md §3, §4, §6.3 at 425926b; its reader
/// src/anime25drig/packageFormat.ts readAnime25DPlayback, and the server's myriad-merope anime25d_contract.rs at
/// core f79d709e7). Which version a package is of is its `version` field alone, read by value: 8, 8.0 and 80e-1 are
/// all 8. The runtime holds every package in version 8's form: reading a version 7 package renames its identity to
/// one credit and its pose-correction axes to version 8's keys and keeps every other field as it is. Version 9 has
/// version 8's identity and axes, and adds pieces (format.md §5.14; `RigPieces` plays them), and version 10 adds how
/// layers are drawn beyond their order (§5.15, `RigDrawing`): a package of either is held as it is. What this app writes into a stored package is written in that package's own version, and the
/// packages it makes are version 7 (format.md §3.1: writers emit 7 until every reader they reach reads 8).
public enum RigPackageFormat {
    public enum Version: Int, CaseIterable, Sendable {
        case v7 = 7, v8 = 8, v9 = 9, v10 = 10
        public var kind: String { self == .v7 ? "anime-2.5d-rig" : "myriad-figure" }
    }
    /// The version the packages this app makes are written in.
    public static let written = Version.v7
    /// The work every package credits, version 7's `engine` (credit.ts ANIME25D_PROJECT_NAME).
    public static let projectName = "Anime2.5DRig"
    static let maxCredits = 16, maxText = 512
    /// Where the version 8 form keeps a version 7 package's own `credits`, which version 7 does not define (§3.4).
    static let v7CreditsCarried = "credits@7"
    static let v7Identity = ["kind","version","engine","engineUrl","license","copyright"]

    /// A work the package credits (§4.2), as the version 8 form holds it.
    public struct Credit: Equatable, Sendable {
        public let name: String
        public let url, license, copyright: String?
    }

    /// version_number: a JSON number whose value is a non-negative integer, however its literal is written.
    static func versionNumber(_ value: JSONValue) -> UInt64? {
        switch value {
        case .number(let n): return n.isFinite && n.rounded(.towardZero) == n && n >= 0 && n <= 9_007_199_254_740_991 ? UInt64(n) : nil
        case .integer(let digits): return UInt64(digits)
        default: return nil
        }
    }
    static func versionNumber(_ value: RigRawJSON?) -> UInt64? {
        guard case .numberLiteral(let literal)? = value else { return nil }
        if let integer = UInt64(literal.rawValue) { return integer }
        return Double(literal.rawValue).flatMap { versionNumber(.number($0)) }
    }
    /// The version a package's `version` field names, if this app reads it.
    public static func version(_ value: JSONValue) -> Version? { versionNumber(value).flatMap { Int(exactly: $0) }.flatMap(Version.init) }
    public static func version(of playback: RigRawJSON) throws -> Version {
        if let version = versionNumber(playback["version"]).flatMap({ Int(exactly: $0) }).flatMap(Version.init) { return version }
        let found: String
        switch playback["version"] {
        case .numberLiteral(let literal)?: found = literal.rawValue
        case .string(let text)?: found = "\"\(text)\""
        case nil: found = "—"
        default: found = (try? playback["version"]!.data()).map { String(decoding: $0,as: UTF8.self) } ?? "?"
        }
        throw FigureError.invalid(String(format: String(localized: "rigAsset.error.packageVersion %@", defaultValue: "这个角色包是第 %@ 版；这里只读第 7、8、9、10 版"),found))
    }

    /// isCredits / credits_are_valid: 1 to 16 credits, each a name that is not blank and at most 512 UTF-16 units,
    /// and an optional url, licence and copyright, each a string of at most 512.
    static func creditsAreValid(_ value: JSONValue?) -> Bool {
        guard case .array(let credits)? = value, !credits.isEmpty, credits.count <= maxCredits else { return false }
        return credits.allSatisfy { credit in
            guard case .object(let fields) = credit, let name = fields["name"]?.string, hasContent(name), fits(name) else { return false }
            return ["url","license","copyright"].allSatisfy { field in fields[field].map { $0.string.map(fits) ?? false } ?? true }
        }
    }
    /// A length counted in UTF-16 code units, as the players and the server count it.
    public static func fits(_ text: String) -> Bool { text.utf16.count <= maxText }
    /// Not blank: some character is neither Unicode White_Space nor U+FEFF.
    static func hasContent(_ text: String) -> Bool { text.unicodeScalars.contains { !$0.properties.isWhitespace && $0 != "\u{FEFF}" } }

    /// isAnime25DPlayback's identity checks (types.ts): version 7's kind and engine, and its credit texts strings of at
    /// most 512 when present; any later one's kind and credits. `field` gives a top-level field, nil when absent.
    static func identityIsValid(_ version: Version, _ field: (String) -> JSONValue?) -> Bool {
        guard field("kind") == .string(version.kind) else { return false }
        switch version {
        case .v7:
            return field("engine") == .string(projectName)
                && ["engineUrl","license","copyright"].allSatisfy { name in field(name).map { $0.string.map(fits) ?? false } ?? true }
        case .v8, .v9, .v10:
            return creditsAreValid(field("credits"))
        }
    }

    /// readAnime25DPlayback: the package in version 8's form (a version 9 or 10 package as it is), and the version it is
    /// written in. A version 7 package's pose-correction axes must all be version 7's (isPoseCorrectionsV7), since
    /// renaming would otherwise let a key of version 8 through; whether the rest holds is the typed reader's to check.
    public static func read(_ playback: RigRawJSON) throws -> (current: RigRawJSON, version: Version) {
        guard var fields = playback.fields else { throw invalid() }
        let version = try Self.version(of: playback)
        // A field that is there but cannot be read (a number out of range) counts as null, never as absent.
        guard identityIsValid(version,{ name in fields[.init(name)].map { (try? RigHostJSON.convert($0,as: .raw,check: {})) ?? .null } }) else { throw invalid() }
        guard version == .v7 else { return (playback,version) }
        guard fields[.init(v7CreditsCarried)] == nil else { throw invalid() }
        var credit: [RigRawJSON.Key:RigRawJSON] = [.init("name"):fields[.init("engine")]!]
        for (from,to) in [("engineUrl","url"),("license","license"),("copyright","copyright")] { credit[.init(to)] = fields[.init(from)] }
        for key in v7Identity { fields[.init(key)] = nil }
        if let own = fields.removeValue(forKey: .init("credits")) { fields[.init(v7CreditsCarried)] = own }
        fields[.init("kind")] = .string(Version.v8.kind)
        fields[.init("version")] = .numberLiteral(.init(Version.v8.rawValue))
        fields[.init("credits")] = .array([.object(credit)])
        if case .object(var shell)? = fields[.init("shellProfile")], let corrections = shell[.init("poseCorrections")] {
            guard case .array(let list) = corrections else { throw invalid() }
            shell[.init("poseCorrections")] = .array(try list.map { correction in
                guard var correction = correction.fields, let at = correction[.init("at")]?.fields else { throw invalid() }
                var renamed: [RigRawJSON.Key:RigRawJSON] = [:]
                for (key,value) in at {
                    guard let axis = RigPoseCorrection.Axis(key: key.string,in: .v7) else { throw invalid() }
                    renamed[.init(axis.rawValue)] = value
                }
                correction[.init("at")] = .object(renamed)
                return .object(correction)
            })
            fields[.init("shellProfile")] = .object(shell)
        }
        return (.object(fields),version)
    }
    /// `read` on a package's bytes: the version 8 form as bytes for the typed readers (a package of a later version is
    /// its own bytes), and the version it is written in.
    public static func read(data: Data) throws -> (current: Data, version: Version) {
        let parsed = try RigRawJSON.parse(data,maximumDepth: 512)
        let (current,version) = try read(parsed)
        return (version == .v7 ? try current.data() : data,version)
    }
    /// The credits of a package in version 8's form.
    static func credits(_ current: JSONValue) -> [Credit] {
        current["credits"].array.compactMap { credit in
            credit["name"].string.map { .init(name: $0,url: credit["url"].string,license: credit["license"].string,copyright: credit["copyright"].string) }
        }
    }
    public static func invalid() -> FigureError {
        .invalid(String(localized: "rigAsset.error.packageIdentity", defaultValue: "角色包的种类、署名或姿态修正的轴与包上写的版本不符"))
    }
}
