import Foundation

/// What a piece worn or held is worn on (layerMount.ts, docs/format.md §5.3.7): a piece an editor added says so, and
/// follows that frame by frame instead of taking a turn key of its own role, whose keys were fitted on other pieces.
public struct RigLayerMount: Codable, Sendable, Equatable {
    /// A layer's `mount` as it came: a string, or none for anything else.
    public struct Raw: Decodable, Sendable, Equatable {
        public let value: String?
        public init(_ value: String?) { self.value = value }
        public init(from decoder: Decoder) throws { value = try? decoder.singleValueContainer().decode(String.self) }
    }
    private static let body: [(name: String, roles: [String], side: String?)] = [
        ("front-hair",["front-hair"],nil),("back-hair",["back-hair"],nil),("face",["face"],nil),("ears@l",["ears"],"L"),("ears@r",["ears"],"R"),
        ("neck",["neck"],nil),("torso",["topwear"],nil),("waist",["bottomwear","topwear"],nil),("handwear@l",["handwear"],"L"),
        ("handwear@r",["handwear"],"R"),("legwear@l",["legwear"],"L"),("legwear@r",["legwear"],"R"),("footwear@l",["footwear"],"L"),("footwear@r",["footwear"],"R"),
    ]
    private static let pieceClasses: Set<String> = ["headwear","earwear","neckwear","topwear","bottomwear","legwear","footwear","objects"]
    private static let rigidRoles: Set<String> = ["neckwear","eyewear","earwear","headwear","wings","tail","objects","arm-variant","unknown"]

    public let name: String
    /// A part of her body: the roles of the layers it is, in order (a waist: her skirt, else her top). Nil for a piece.
    public let roles: [String]?
    let side: String?

    /// isPieceId: a piece id (`class:slug`, docs/edit-record.md §2) or a coarse class.
    public static func isPieceID(_ value: String) -> Bool {
        guard let colon = value.firstIndex(of: ":") else { return pieceClasses.contains(value) }
        let kind = String(value[..<colon])
        guard pieceClasses.contains(kind) || kind == "handwear" else { return false }
        var slug = String(value[value.index(after: colon)...])
        if slug.hasSuffix("@l") || slug.hasSuffix("@r") { slug.removeLast(2) }
        let segments = slug.split(separator: "-",omittingEmptySubsequences: false)
        let last = segments.last.map(String.init) ?? ""
        let plain = segments.allSatisfy { s in !s.isEmpty && s.unicodeScalars.allSatisfy { ("a"..."z").contains($0) || ("0"..."9").contains($0) } }
        let stripped = last.unicodeScalars.allSatisfy { ("0"..."9").contains($0) } || ["l","r","left","right","top","bottom","lining","copy"].contains(last)
        return slug.utf16.count <= 32 && plain && !stripped
    }
    /// layerMount: what a layer is worn on, where it says one the player reads, on a piece it carries rigid (no `phys`,
    /// `fade` none or `armVariant`). Any other value, or a layer of another kind, has none: it plays as its role says.
    public static func of(role: String, fade: String?, phys: String?, mount: String?) -> Self? {
        guard let mount, (fade ?? "").isEmpty || fade == "armVariant", (phys ?? "").isEmpty, rigidRoles.contains(role) else { return nil }
        if let part = body.first(where: { $0.name == mount }) { return .init(name: mount,roles: part.roles,side: part.side) }
        return isPieceID(mount) ? .init(name: mount,roles: nil,side: nil) : nil
    }
    /// holds: whether a layer of the package named `name` (a half or piece the player draws it as goes by its package
    /// layer's name) is one it is worn on.
    public func holds(name: String, role: String, side: String?) -> Bool {
        if let roles { return roles.contains(role) && (self.side == nil || (side ?? "").isEmpty || side == self.side) }
        return name == self.name || name.hasPrefix(self.name + ".") || (!self.name.contains(":") && role == self.name)
    }
}
