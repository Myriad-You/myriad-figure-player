import Foundation

/// poseAuthoring.ts: place asset-relative patches and merge calibration corners.
public enum RigPoseAuthoring {
    public enum Region: String, CaseIterable, Codable, Sendable { case leftEye, rightEye, mouth, chin, frontCrown, rearCrown }
    public struct Addition: Sendable { public let corrections: [RigPoseCorrection], index, patch: Int }
    /// What authoring reads of a playback, as the source reads it: raw roles, anchors and the head.
    public struct Asset: Sendable {
        public struct Eye: Sendable { public let icx, closeY: Double? }
        public let centerX, centerY, radiusX, radiusY: Double
        public let eyeL, eyeR: Eye?
        let mouthX, mouthY, faceY1: Double
        public let roles: Set<String>
        public init(_ playback: RigPlaybackDocument) throws { self.init(try JSONDecoder().decode(JSONValue.self,from: playback.originalData)) }
        public init(_ playback: JSONValue) {
            func n(_ value: JSONValue) -> Double { RigHostPlaybackValidation.number(value) ?? .nan }
            func eye(_ value: JSONValue) -> Eye? {
                guard case .object = value else { return nil }
                return .init(icx: RigHostPlaybackValidation.number(value["icx"]),closeY: RigHostPlaybackValidation.number(value["closeY"]))
            }
            let h = playback["shellProfile"]["head"], a = playback["anchors"]
            centerX = n(h["centerX"]); centerY = n(h["centerY"]); radiusX = n(h["radiusX"]); radiusY = n(h["radiusY"])
            eyeL = eye(a["eyeL"]); eyeR = eye(a["eyeR"])
            mouthX = n(a["mouth"]["cx"]); mouthY = n(a["mouth"]["cy"]); faceY1 = n(a["face"]["y1"])
            roles = Set(playback["layers"].array.compactMap { $0["role"].string })
        }
    }
    /// Math.round: half rounds toward +∞.
    public static func round(_ x: Double, _ scale: Double) -> Double { let v = x * scale, r = v.rounded(.down); return (v - r >= 0.5 ? r + 1 : r) / scale }
    /// Math.max(min, Math.min(max, v)), NaN kept.
    public static func clamp(_ v: Double, _ low: Double, _ high: Double) -> Double { v.isNaN ? v : max(low,min(high,v)) }
    /// poseCorrectionRegionPoint: where a named region sits on this asset, in head radii, if the asset has it.
    public static func regionPoint(_ asset: Asset, _ region: Region) -> RigPoseCorrectionStage.Pick? {
        let eye = region == .leftEye ? asset.eyeL : region == .rightEye ? asset.eyeR : nil
        if (region == .leftEye || region == .rightEye) && eye == nil { return nil }
        let crown = region == .frontCrown || region == .rearCrown
        let surface: RigShellMode = crown ? (region == .frontCrown ? .frontHair : .backHair) : .head
        guard asset.roles.contains(crown ? surface.rawValue : "face") else { return nil }
        let x = eye?.icx ?? (region == .mouth ? asset.mouthX : asset.centerX)
        let y = eye?.closeY ?? (region == .mouth ? asset.mouthY : crown ? asset.centerY - asset.radiusY * 0.85 : asset.faceY1 - asset.radiusY * 0.08)
        return .init(surface: surface,x: (x - asset.centerX) / asset.radiusX,y: (y - asset.centerY) / asset.radiusY)
    }
    /// nearestPoseCorrectionRegion: the named region a patch sits on, when one is close enough to name it by.
    public static func nearestRegion(_ asset: Asset, surface: RigShellMode, x: Double, y: Double) -> Region? {
        var best: Region?, distance = 0.45
        for region in Region.allCases {
            guard let anchor = regionPoint(asset,region), anchor.surface == surface else { continue }
            let next = hypot(anchor.x - x,anchor.y - y)
            if next < distance { distance = next; best = region }
        }
        return best
    }
    private static func reach(_ region: Region?) -> (Double,Double) {
        switch region {
        case .leftEye, .rightEye: (0.3,0.22)
        case .mouth: (0.3,0.2)
        case .chin: (0.45,0.3)
        case .frontCrown, .rearCrown: (0.7,0.55)
        case nil: (0.35,0.3)
        }
    }
    /// newPoseCorrectionPatch: a still patch at a point, its reach sized to the feature it sits on.
    public static func newPatch(_ asset: Asset, surface: RigShellMode, x: Double, y: Double) -> RigPoseCorrection.Patch {
        let (radiusX,radiusY) = reach(nearestRegion(asset,surface: surface,x: x,y: y))
        return .init(x: clamp(round(x,1000),-2,2),y: clamp(round(y,1000),-2,2),radiusX: radiusX,radiusY: radiusY,dx: 0,dy: 0)
    }
    public enum Problem: String, Codable, Sendable { case needsTurn, needsSecond }
    public enum Corner: Equatable, Sendable { case at([String:Double]), problem(Problem) }
    /// poseCorrectionCorner: the head turn and nod held now, plus the eye or mouth the patch sits on when
    /// that is closed or open. A hair patch never waits for a blink.
    public static func corner(_ asset: Asset, driver: RigDriver, surface: RigShellMode, x: Double, y: Double) -> Corner {
        var at: [String:Double] = [:]
        for (axis,value) in [(RigPoseCorrection.Axis.headYaw,driver.angleX),(.headPitch,driver.angleY)] where abs(value) >= 0.05 { at[axis.rawValue] = round(value,100) }
        if at.isEmpty { return .problem(.needsTurn) }
        let region = surface == .head ? nearestRegion(asset,surface: surface,x: x,y: y) : nil
        if region == .leftEye && 1 - driver.eyeOpenL >= 0.05 { at[RigPoseCorrection.Axis.lidCloseL.rawValue] = round(1 - driver.eyeOpenL,100) }
        if region == .rightEye && 1 - driver.eyeOpenR >= 0.05 { at[RigPoseCorrection.Axis.lidCloseR.rawValue] = round(1 - driver.eyeOpenR,100) }
        if region == .mouth && driver.mouthOpen >= 0.05 { at[RigPoseCorrection.Axis.jaw.rawValue] = round(driver.mouthOpen,100) }
        return at.count < 2 ? .problem(.needsSecond) : .at(at)
    }
    /// poseCorrectionTransitionDriver: the pose part way from facing front to a correction's own pose.
    public static func transitionDriver(_ correction: RigPoseCorrection, current: RigDriver, t: Double) -> RigDriver {
        previewDriver(.init(surface: correction.surface,at: correction.at.mapValues { $0 * t },patches: correction.patches),current: current)
    }
    /// clampPoseCorrectionPatch: patch bounds the package accepts.
    public static func clamp(_ patch: RigPoseCorrection.Patch) -> RigPoseCorrection.Patch {
        func c(_ v: Double, _ low: Double, _ high: Double) -> Double { clamp(round(v,1000),low,high) }
        return .init(x: c(patch.x,-2,2),y: c(patch.y,-2,2),radiusX: c(patch.radiusX,0.1,2),radiusY: c(patch.radiusY,0.1,2),dx: c(patch.dx,-0.25,0.25),dy: c(patch.dy,-0.25,0.25))
    }
    /// countPoseCorrectionChanges: patches added, removed or changed since the saved package.
    public static func changes(from baseline: [RigPoseCorrection], to draft: [RigPoseCorrection]) -> Int {
        func corners(_ list: [RigPoseCorrection]) -> [String:RigPoseCorrection] { Dictionary(list.map { ($0.cornerKey,$0) }) { $1 } }
        func patch(_ c: RigPoseCorrection?, _ i: Int) -> RigPoseCorrection.Patch? { c.flatMap { $0.patches.indices.contains(i) ? $0.patches[i] : nil } }
        let before = corners(baseline), after = corners(draft)
        var changed = 0
        for key in Set(before.keys).union(after.keys) {
            let a = before[key], b = after[key]
            if let a, let b, a.at != b.at { changed += 1 }
            for i in 0..<max(a?.patches.count ?? 0,b?.patches.count ?? 0) where patch(a,i) != patch(b,i) { changed += 1 }
        }
        return changed
    }
    public static func append(_ candidate: RigPoseCorrection, to current: [RigPoseCorrection]) -> Addition? {
        var corrections = current
        let index = corrections.firstIndex { $0.cornerKey == candidate.cornerKey } ?? corrections.count
        if index == corrections.count { corrections.append(candidate) } else { corrections[index].patches += candidate.patches }
        do { try RigPoseCorrection.validate(corrections); return .init(corrections: corrections,index: index,patch: corrections[index].patches.count - 1) } catch { return nil }
    }
    public static func previewDriver(_ correction: RigPoseCorrection, current: RigDriver = .workbench) -> RigDriver {
        var d = current
        func at(_ axis: RigPoseCorrection.Axis) -> Double? { correction.at[axis.rawValue] }
        if let n = at(.headYaw) { d.angleX = n }; if let n = at(.headPitch) { d.angleY = n }
        if let n = at(.jaw) { d.mouthOpen = n }
        if let n = at(.lidCloseL) { d.eyeOpenL = 1 - n }; if let n = at(.lidCloseR) { d.eyeOpenR = 1 - n }
        d.angleZ = 0; d.idle = false; d.hairWind = false; d.blink = false; d.rand = false; d.talk = false; d.mouse = false; d.phys = false
        return d
    }
    /// The authoring endpoint changes only shellProfile.poseCorrections; preserve raw extensions and numbers.
    /// The corrections are written in the package's own version (replace_anime25d_pose_corrections): a version 7
    /// package keeps version 7's axis keys and every other field, its identity included, as it was.
    public static func replacing(in package: Data, corrections: [RigPoseCorrection]) throws -> Data {
        try RigPoseCorrection.validate(corrections)
        let root = try RigRawJSON.parse(package,maximumDepth: 512,check: { try Task.checkCancellation() })
        guard var fields = root.fields else { throw FigureError.invalid("角色包无效") }
        let isManifest = root["schemaVersion"] != nil
        let rawPlayback = isManifest ? root["anime25dPlayback"] : root
        guard let rawPlayback, var playback = rawPlayback.fields, var shell = rawPlayback["shellProfile"]?.fields,
              RigHostPlaybackValidation.validate(try RigHostJSON.convert(rawPlayback,as: .raw,check: { try Task.checkCancellation() })) else { throw FigureError.invalid("角色包缺少完整播放数据") }
        let version = try RigPlaybackDocument(data: rawPlayback.data()).version
        if corrections.isEmpty { shell[RigRawJSON.Key("poseCorrections")] = nil }
        else { shell[RigRawJSON.Key("poseCorrections")] = try RigRawJSON.parse(JSONEncoder().encode(corrections.map { $0.keyed(for: version) })) }
        playback[RigRawJSON.Key("shellProfile")] = .object(shell)
        if isManifest { fields[RigRawJSON.Key("anime25dPlayback")] = .object(playback) } else { fields = playback }
        let result = try RigRawJSON.object(fields).data(check: { try Task.checkCancellation() })
        if isManifest { _ = try RigManifestDocument(data: result) } else { _ = try RigPlaybackDocument(data: result) }
        return result
    }
}
