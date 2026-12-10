import Foundation

/// How the player plays a figure split into pieces (docs/format.md §5.14.5; piecePlay.ts, wornSurface.ts): the layers of
/// role `topwear` drawn as one surface, a piece that follows its host played as a layer whose `mount` is that host, one
/// that follows its own key marked to take it, and a layer that is a piece already not cut again.
public enum RigPieces {
    /// The table of a version 9 package's pieces (`pieces`, §5.14.3), as far as the player reads it.
    public struct Piece: Decodable, Sendable, Equatable {
        public let id: String
        public var host: String? = nil, follow: String? = nil
        private enum CodingKeys: String, CodingKey { case id, host, follow }
        public init(id: String, host: String? = nil, follow: String? = nil) { self.id = id; self.host = host; self.follow = follow }
        public init(from decoder: Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            id = try c.decode(String.self,forKey: .id)
            host = try? c.decodeIfPresent(String.self,forKey: .host); follow = try? c.decodeIfPresent(String.self,forKey: .follow)
        }
    }
    /// The table as it reads: one that does not is none (the Rust player's `lenient_pieces`).
    static func table(_ json: JSONValue?) -> [Piece]? {
        struct Table: Decodable { let pieces: [Piece] }
        guard let json, let data = try? JSONEncoder().encode(json), let table = try? JSONDecoder().decode(Table.self,from: data) else { return nil }
        return table.pieces
    }

    /// The roles whose layers are worn as one surface (§5.14.5): what lies on it takes no key or host of a piece's own.
    static let surfaceRoles: Set<String> = ["topwear","bottomwear"]

    /// playPieces: a package's layers as the player plays their pieces. A layer of a piece that follows its host, and is
    /// a layer §5.3.7 reads a `mount` on, is played as one whose `mount` is the host; a layer of a piece that follows its
    /// own key is marked to take it (`ownKey`). A layer with a `mount` of its own, and a layer of the worn surface, takes
    /// neither. Read after each layer's role is resolved; without a table, the layers as they are.
    static func play(_ layers: [RigPlaybackDocument.Layer], table: [Piece]?) -> [RigPlaybackDocument.Layer] {
        guard let table, !table.isEmpty else { return layers }
        // A Map of the table: of two pieces with one id, the last.
        var byID = [String:Piece]()
        for piece in table { byID[piece.id] = piece }
        return layers.map { layer in
            guard let piece = byID[layer.piece ?? layer.role], !surfaceRoles.contains(layer.role), layer.layerMount == nil else { return layer }
            var played = layer
            if piece.follow == "host", let host = piece.host, layer.rigidAttachment { played.mount = .init(host) }
            else if piece.follow == "own" { played.ownKey = piece.id }
            return played
        }
    }

    /// isSplitPiece: whether a layer is a piece already (§5.14.5, not cut again): its `piece` names more than a class.
    public static func isSplit(_ layer: RigPlaybackDocument.Layer) -> Bool { layer.piece?.contains(":") ?? false }

    /// wornSurface: the ids of the layers of `role` but linings, in drawing order, as one surface: the one layer there is,
    /// or several when at least one names its piece (a split figure, even where a remnant left unsplit names none) and
    /// all lie on one rectangle. Nil for none, and for several of a figure not split.
    public static func wornSurface(_ layers: [(id: Int, layer: RigPlaybackDocument.Layer)], role: String = "topwear") -> [Int]? {
        let worn = layers.filter { $0.layer.role == role && !RigLayerSemantics.isLiningPiece($0.layer.name) }
        if worn.count == 1 { return [worn[0].id] }
        guard let first = worn.first?.layer, worn.contains(where: { $0.layer.piece != nil }),
              worn.allSatisfy({ $0.layer.x == first.x && $0.layer.y == first.y && $0.layer.w == first.w && $0.layer.h == first.h }) else { return nil }
        return worn.map(\.id)
    }
    public static func wornSurface(_ layers: [RigPlaybackDocument.Layer], role: String = "topwear") -> [Int]? {
        wornSurface(layers.enumerated().map { ($0.offset,$0.element) },role: role)
    }
    /// The worn top of several layers (wornSurface when it is more than one): a split figure's.
    public static func splitTop(_ layers: [(id: Int, layer: RigPlaybackDocument.Layer)]) -> [Int]? { wornSurface(layers).flatMap { $0.count > 1 ? $0 : nil } }
    public static func splitTop(_ layers: [RigPlaybackDocument.Layer]) -> [Int]? { wornSurface(layers).flatMap { $0.count > 1 ? $0 : nil } }

    /// A number written to a Uint8ClampedArray: clamped, and rounded half to even.
    private static func clamped(_ v: Double) -> UInt8 { UInt8(Swift.max(0,Swift.min(255,v)).rounded(.toNearestOrEven)) }
    private static func usable(_ art: RigContactRaster?) -> RigContactRaster? { art.flatMap { $0.width > 0 && $0.height > 0 ? $0 : nil } }

    /// surfacePixels: the surface's drawing, its layers' drawn one over another in order, at the size the first is read at
    /// (each of the others read at the nearest of its own pixels). One layer's is its own.
    public static func surfacePixels(_ surface: [Int], read: (Int) -> RigContactRaster?) -> RigContactRaster? {
        guard let first = surface.first, let base = usable(read(first)) else { return nil }
        if surface.count == 1 { return base }
        let width = base.width, height = base.height
        var out = base.pixels
        for id in surface.dropFirst() {
            guard let own = usable(read(id)) else { continue }
            for y in 0..<height {
                let sy = Swift.min(own.height - 1,Int(floor((Double(y) + 0.5) * Double(own.height) / Double(height))))
                for x in 0..<width {
                    let sx = Swift.min(own.width - 1,Int(floor((Double(x) + 0.5) * Double(own.width) / Double(width))))
                    let s = (sy * own.width + sx) * 4, top = Double(own.pixels[s + 3]) / 255
                    if top == 0 { continue }
                    let d = (y * width + x) * 4, under = Double(out[d + 3]) / 255 * (1 - top), alpha = top + under
                    for c in 0..<3 { out[d + c] = clamped((Double(own.pixels[s + c]) * top + Double(out[d + c]) * under) / alpha) }
                    out[d + 3] = clamped(alpha * 255)
                }
            }
        }
        return .init(width: width,height: height,pixels: out)
    }

    /// shareSurfacePatch: pixels repainted on the surface given back to its layers, each changed pixel to the topmost
    /// layer drawn there (the first, where none is): each layer that takes some, with its drawing so changed.
    public static func sharePatch(_ surface: [Int], before: RigContactRaster, after: RigContactRaster, read: (Int) -> RigContactRaster?) -> [(id: Int, image: RigContactRaster)] {
        let owns = surface.map { usable(read($0)) }, width = before.width, height = before.height
        guard width > 0, height > 0 else { return [] }
        func sampleAt(_ own: RigContactRaster, _ x: Int, _ y: Int) -> Int {
            let sx = own.width == width ? x : Swift.min(own.width - 1,Int(floor((Double(x) + 0.5) * Double(own.width) / Double(width))))
            let sy = own.height == height ? y : Swift.min(own.height - 1,Int(floor((Double(y) + 0.5) * Double(own.height) / Double(height))))
            return (sy * own.width + sx) * 4
        }
        var shares = [Int:[UInt8]](), order = [Int]()
        for y in 0..<height {
            for x in 0..<width {
                let d = (y * width + x) * 4
                if before.pixels[d..<d + 4] == after.pixels[d..<d + 4] { continue }
                let taker: Int = (1..<Swift.max(1,surface.count)).reversed().first(where: { k in owns[k].map { $0.pixels[sampleAt($0,x,y) + 3] > 0 } ?? false }) ?? 0
                guard let own = owns[taker] else { continue }
                if shares[taker] == nil { shares[taker] = own.pixels; order.append(taker) }
                let s = sampleAt(own,x,y)
                shares[taker]!.replaceSubrange(s..<s + 4,with: after.pixels[d..<d + 4])
            }
        }
        return order.map { k in (surface[k],RigContactRaster(width: owns[k]!.width,height: owns[k]!.height,pixels: shares[k]!)) }
    }
}
