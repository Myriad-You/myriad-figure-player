import Foundation

/// anime25d_contract.rs playback_is_valid (core f79d709e7): the host's contract for a package of version 7, 8 or 9, the
/// version named by its `version` field alone and every version read by value. Renderer resource/geometry checks run
/// separately.
enum RigHostPlaybackValidation {
    public static let materials = ["mouthClose","mouthOpen","mouthWide","mouthRound","mouthNarrow","mouthManiac"]
    public static func object(_ v: JSONValue) -> Bool { if case .object = v { true } else { false } }
    public static func array(_ v: JSONValue) -> [JSONValue]? { if case .array(let a) = v { a } else { nil } }
    public static func boolean(_ v: JSONValue) -> Bool { if case .bool = v { true } else { false } }
    public static func number(_ v: JSONValue) -> Double? {
        switch v { case .number(let n): return n.isFinite ? n : nil; case .integer(let s): return Double(s).flatMap { $0.isFinite ? $0 : nil }; default: return nil }
    }
    public static func range(_ v: JSONValue, _ lo: Double, _ hi: Double) -> Bool { number(v).map { $0 >= lo && $0 <= hi } ?? false }
    public static func named(_ v: JSONValue, _ names: [String]) -> Bool { v.string.map(names.contains) ?? false }
    /// version_number: the four versions are read by value (`7`, `7.0` and `70e-1` alike), as the server reads them.
    public static func version(_ v: JSONValue, is expected: UInt64) -> Bool { RigPackageFormat.versionNumber(v) == expected }
    public static func validate(_ v: JSONValue) -> Bool {
        guard object(v), object(v["pixelCanvas"]), let w = number(v["pixelCanvas"]["width"]), let h = number(v["pixelCanvas"]["height"]), w > 0, h > 0,
              let format = RigPackageFormat.version(v["version"]) else { return false }
        // The server checks version 7's engine but not its other credit texts, and version 8's and 9's credits.
        let identity = v["kind"] == .string(format.kind) && (format == .v7 ? v["engine"] == .string(RigPackageFormat.projectName) : RigPackageFormat.creditsAreValid(v.object["credits"]))
        return identity
            && array(v["layers"]).map { !$0.isEmpty } == true && object(v["anchors"])
            && mouth(v["mouthProfile"],w,h) && chest(v["chestProfile"],w,h) && shell(v["shellProfile"],w,h,format)
    }
    public static func mouth(_ p: JSONValue, _ w: Double, _ h: Double) -> Bool {
        guard object(p), version(p["version"],is: 1), named(p["source"],["alpha-contour","bounds-fallback"]),
              let silhouettes = array(p["silhouettes"]), silhouettes.count == 6, let bridges = array(p["bridges"]), bridges.count == 15 else { return false }
        var seen = Set<String>(), pairs = Set<[Int]>()
        for s in silhouettes {
            guard object(s), let material = s["material"].string, materials.contains(material), seen.insert(material).inserted,
                  range(s["centerX"],-w,w * 2), range(s["centerY"],-h,h * 2), range(s["width"],0.25,w), range(s["height"],0.25,h),
                  range(s["leftCornerY"],-h,h * 2), range(s["rightCornerY"],-h,h * 2), range(s["fillRatio"],0,1), range(s["aperture"],0,4) else { return false }
        }
        for b in bridges {
            guard object(b), let first = b["first"].string, let second = b["second"].string, let a = materials.firstIndex(of: first), let c = materials.firstIndex(of: second),
                  a != c, pairs.insert([min(a,c),max(a,c)]).inserted, range(b["widthScale"],0.75,1), range(b["heightScale"],0.65,1), range(b["neutralization"],0,1),
                  range(b["centerOffsetX"],-w / 4,w / 4), range(b["centerOffsetY"],-h / 4,h / 4) else { return false }
        }
        return seen.count == 6 && pairs.count == 15
    }
    public static func chest(_ p: JSONValue, _ w: Double, _ h: Double) -> Bool {
        object(p) && version(p["version"],is: 2) && boolean(p["enabled"]) && named(p["source"],["ai-vision","geometry-fallback","gender-policy"])
            && range(p["centerX"],0,w) && range(p["centerY"],0,h) && range(p["radiusX"],1,w / 2) && range(p["radiusY"],1,h / 2)
            && range(p["visibleScale"],0,1) && range(p["motionScale"],0,1.25) && range(p["frequencyScale"],0.75,1.25)
            && range(p["supportScale"],0,1) && range(p["garmentMotionScale"],0,1) && range(p["confidence"],0,1)
    }
    public static func ellipsoid(_ p: JSONValue, _ w: Double, _ h: Double) -> Bool {
        object(p) && range(p["centerX"],0,w) && range(p["centerY"],0,h) && range(p["radiusX"],1,w) && range(p["radiusY"],1,h) && range(p["radiusZ"],1,w)
    }
    public static func shell(_ p: JSONValue, _ w: Double, _ h: Double, _ format: RigPackageFormat.Version) -> Bool {
        let f = p["faceProfile"], hair = p["hair"], pin = hair["hairlinePin"], torso = p["torso"]
        guard object(p), object(f), object(hair), object(pin), object(torso), let points = array(f["points"]), points.count == 5,
              let start = number(f["startY"]), let end = number(f["endY"]), range(f["startY"],0,h), range(f["endY"],0,h * 1.2), end > start,
              version(p["version"],is: 1), named(p["source"],["anchor-derived","authored"]), boolean(p["enabled"]), range(p["blend"],0,1), ellipsoid(p["head"],w,h), boolean(f["enabled"]),
              ellipsoid(hair,w,h), range(hair["frontGap"],0,0.6), range(hair["frontBulge"],0,1.5), range(hair["backDepth"],0,1), range(hair["crownRound"],0,1),
              boolean(pin["enabled"]), named(pin["mode"],["rectangle","strand-roots"]), range(pin["centerX"],-1.5,1.5), range(pin["centerY"],-1.5,1.5), range(pin["halfWidth"],0.01,2), range(pin["halfHeight"],0.01,2), range(pin["feather"],0,0.5),
              boolean(torso["enabled"]), range(torso["blend"],0,1), range(torso["centerX"],0,w), range(torso["radiusX"],1,w), range(torso["radiusZ"],1,w) else { return false }
        if let yaw = torso.object["yawFollowScale"], !range(yaw,0,1) { return false }
        if let neck = torso.object["neckDepth"], !range(neck,0,1) { return false }
        if let corrections = p.object["poseCorrections"], !poseCorrections(corrections,format) { return false }
        var previous = -1.0
        for point in points {
            guard object(point), let v = number(point["v"]), (0...1).contains(v), v > previous, range(point["z"],-0.4,0.8) else { return false }
            previous = v
        }
        return true
    }
    /// pose_corrections_are_valid: keyed by the axes of the package's own version, in canonical order.
    public static func poseCorrections(_ v: JSONValue, _ format: RigPackageFormat.Version) -> Bool {
        let axes = RigPoseCorrection.Axis.allCases.map { $0.key(in: format) }, head = Array(axes.prefix(2))
        guard let corrections = array(v), corrections.count <= 16 else { return false }
        var corners = Set<String>()
        for c in corrections {
            guard named(c["surface"],["head","front-hair","back-hair"]), object(c["at"]), let patches = array(c["patches"]), (1...8).contains(patches.count) else { return false }
            let at = c["at"].object
            guard (2...3).contains(at.count), head.contains(where: { at[$0] != nil }) else { return false }
            for (axis,value) in at {
                guard axes.contains(axis), let n = number(value), (-1...1).contains(n), head.contains(axis) ? abs(n) >= 0.05 : n >= 0.05 else { return false }
            }
            let signature = axes.compactMap { axis in at[axis].flatMap(number).map { axis + ($0 < 0 ? ":-1" : ":1") } }.joined(separator: ",")
            guard corners.insert(c["surface"].string! + "/" + signature).inserted else { return false }
            for p in patches {
                guard range(p["x"],-2,2), range(p["y"],-2,2), range(p["radiusX"],0.1,2), range(p["radiusY"],0.1,2), range(p["dx"],-0.25,0.25), range(p["dy"],-0.25,0.25) else { return false }
            }
        }
        return true
    }
}
