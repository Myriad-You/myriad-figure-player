import Foundation

/// Fields whose keys are authored data, rather than fixed ASCII Codable property names.
public struct RigRetainedFields {
    public let anchors, playback: RigRawJSON?
    public init(_ raw: RigRawJSON, shape: RigHostJSON.Shape) {
        func field(_ name: String) -> RigRawJSON? {
            if case .array(let values) = raw, case .structure(let names,_) = shape {
                let names = RigHostJSON.sequenceNames(names,rawItems: values)
                guard let index = names.firstIndex(of: name) else { return nil }
                return values.indices.contains(index) ? values[index] : nil
            }
            return raw[name]
        }
        anchors = field("semanticAnchors"); playback = field("anime25dPlayback")
    }
    func anchorValues(host: Bool, check: () throws -> Void = {}) throws -> [(String,JSONValue)] {
        guard let fields = anchors?.fields else { return [] }
        return try fields.keys.sorted { $0.bytes.lexicographicallyPrecedes($1.bytes) }.map { key in
            try check()
            return (key.string,try RigHostJSON.convert(fields[key]!,as: host ? RigHostJSON.anchor : .raw,hostNumbers: host,check: check))
        }
    }
    public func validateHost(_ value: JSONValue, check: () throws -> Void) throws {
        let entries = try anchorValues(host: true,check: check)
        guard !entries.isEmpty else { return }
        let bones = try RigSourcePackageCompiler.decode([RigSourcePackageCompiler.Bone].self,value["bones"])
        let canvas = try RigSourcePackageCompiler.decode(RigHostManifest.Size.self,value["canvas"])
        for (name,json) in entries {
            let anchor = try RigSourcePackageCompiler.decode(RigSourceOptions.Anchor.self,json)
            // Validate separately before any Swift dictionary can coalesce distinct names.
            try RigSourceOptions.validateAnchors([name:anchor],bones: bones,width: canvas.width,height: canvas.height)
        }
    }
    public func encoding(_ value: JSONValue, check: () throws -> Void) throws -> Data {
        guard var fields = try RigRawJSON.from(value).fields else { throw RigSourcePackageCompiler.Failure.invalidPackage }
        if let anchors = anchors?.fields, !anchors.isEmpty {
            var canonical: [RigRawJSON.Key:RigRawJSON] = [:]
            for (name,json) in try anchorValues(host: true,check: check) {
                let anchor = try RigSourcePackageCompiler.decode(RigSourceOptions.Anchor.self,json)
                canonical[RigRawJSON.Key(name)] = try RigRawJSON.from(RigHostJSON.json(anchor))
            }
            fields[RigRawJSON.Key("semanticAnchors")] = .object(canonical)
        }
        if let playback, !playback.isNull { fields[RigRawJSON.Key("anime25dPlayback")] = playback }
        return try RigRawJSON.object(fields).data(check: check)
    }
    public func playbackData(check: () throws -> Void = {}) throws -> Data? {
        guard let playback, !playback.isNull else { return nil }
        return try playback.data(check: check)
    }
}

extension RigHostJSON {
    public struct Input {
        public let value: JSONValue, retained: RigRetainedFields
        public init(data: Data, shape: Shape, check: () throws -> Void) throws {
            let raw = try RigHostJSON.admit(data,as: shape,check: check)
            value = try RigHostJSON.convert(raw,as: shape,hostNumbers: true,check: check)
            retained = RigRetainedFields(raw,shape: shape)
            try retained.validateHost(value,check: check)
        }
    }
}
