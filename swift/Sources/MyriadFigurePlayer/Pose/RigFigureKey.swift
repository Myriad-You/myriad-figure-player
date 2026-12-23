import Foundation

/// What tells one package's poses from another's (`figureKey`, poseFrame.ts; rust/src/pose/pose_key.rs): its layers as it says
/// them, told as one text and hashed. The same in all three players, or none would draw another's pose. Worked out the
/// first time it is asked for.
final class RigFigureKey: @unchecked Sendable {
    /// What versions 7 and 8 carry version 9's layer fields under (`PIECES_LAYER_FIELDS`, `PIECES_CARRIED_SUFFIX`).
    private static let carried = [("piece", "piece@8"), ("pieces", "pieces@8"), ("pieceRegions", "pieceRegions@8")]
    private let lock = NSLock()
    private var told: String??
    private let tell: @Sendable () -> String?

    /// `arms`: each modelled side and its gestures; `collar`: how many numbers her collar's opening has; `mouth`: whether
    /// hers is painted.
    init(geometry: RigSceneGeometry, arms: [(side: String, gestures: [String])], collar: Int, mouth: Bool) {
        let document = geometry.artwork.document, entries = geometry.layers.map(\.entry)
        let after = arms.map { "\($0.side):\($0.gestures.joined(separator: ","))" } + ["collar:\(collar)", "mouth:\(mouth)"]
        tell = {
            guard case .array(let layers)? = (try? RigRawJSON.parse(document.originalData))?["layers"] else { return nil }
            var parts = [String]()
            for entry in entries {
                // (Where a piece was cut is read from pixels, which no two players need read alike.)
                if entry.cut { parts.append(entry.source.name); continue }
                guard layers.indices.contains(entry.originalID), case .object(let said) = layers[entry.originalID] else { return nil }
                parts.append(Self.text(.object(Self.asPlayed(entry, said, nine: document.version.rawValue >= RigPackageFormat.Version.v9.rawValue))))
            }
            var hash: UInt32 = 0x811C_9DC5
            for c in (parts + after).joined(separator: "|").unicodeScalars { hash = (hash ^ c.value) &* 0x0100_0193 }
            return "\(entries.count)-\(String(hash, radix: 16))"
        }
    }

    /// The key; nil for a package whose layers do not read as JSON's.
    var value: String? {
        lock.lock(); defer { lock.unlock() }
        if let told { return told }
        let key = tell()
        told = .some(key)
        return key
    }

    /// What the package says of a layer, with what it is played as: its role and group (`resolveAnime25DLayerSemantics`),
    /// the host its piece follows (`playPieces`), and a pair's half as one layer of its own (`splitPairedHeadAccessory`).
    private static func asPlayed(_ entry: RigArtworkPlan.Entry, _ raw: [RigRawJSON.Key: RigRawJSON], nine: Bool) -> [RigRawJSON.Key: RigRawJSON] {
        var said = raw
        func put(_ key: String, _ value: RigRawJSON?, _ into: inout [RigRawJSON.Key: RigRawJSON]) { into[RigRawJSON.Key(key)] = value }
        func number(_ v: Double) -> RigRawJSON? { (try? RigRawJSON.NumberLiteral(v)).map { .numberLiteral($0) } }
        if !nine { for (own, under) in carried { if let value = said.removeValue(forKey: RigRawJSON.Key(own)) { put(under, value, &said) } } }
        let source = entry.source
        put("role", .string(source.role), &said)
        put("group", .string(source.group), &said)
        if let mount = source.mount?.value { put("mount", .string(mount), &said) }
        if entry.id != entry.originalID {
            put("name", .string(source.name), &said)
            put("side", source.side.map { .string($0) }, &said)
            put("z", source.z.flatMap(number), &said)
            put("x", number(source.x), &said)
            put("w", number(source.w), &said)
            if case .object(var atlas)? = said[RigRawJSON.Key("atlas")] {
                put("x", number(source.atlas.x), &atlas)
                put("w", number(source.atlas.w), &atlas)
                put("atlas", .object(atlas), &said)
            }
        }
        return said
    }

    /// A value as one text, whatever order its keys are in and however its numbers end (`told`).
    private static func text(_ value: RigRawJSON) -> String {
        switch value {
        case .null: "null"
        case .boolean(let v): v ? "true" : "false"
        case .string(let v): FigurePose.quoted(v)
        // (No step a number of few decimals falls just between: its last place would say which way it went.)
        case .numberLiteral(let v): RigJS.number(round((Double(v.rawValue) ?? .nan) * M_E * 100_000))
        case .array(let v): "[" + v.map(text).joined(separator: ",") + "]"
        case .object(let v):
            "{" + v.keys.sorted { $0.string.utf16.lexicographicallyPrecedes($1.string.utf16) }.map { "\($0.string):\(text(v[$0]!))" }.joined(separator: ",") + "}"
        }
    }
    /// `Math.round`.
    private static func round(_ v: Double) -> Double { let whole = v.rounded(.down); return v - whole >= 0.5 ? whole + 1 : whole }
}
