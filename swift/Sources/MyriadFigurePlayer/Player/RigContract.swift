import Foundation

/// The rig contract the package is checked against (`contracts/merope_rig_contract.json`, copied byte for byte).
public enum RigContract {
    /// The player's resource bundle as SwiftPM names it.
    public static let bundleName = "myriad-figure-player_MyriadFigurePlayer.bundle"
    /// The player's resources: an app's copy in its `Contents/Resources` (or one folder over from a helper in
    /// `Contents/Helpers`) first, then SwiftPM's own, which is found only in a build tree.
    public static let bundle: Bundle = packaged() ?? Bundle.module
    public static func read() throws -> JSONValue { try JSONDecoder().decode(JSONValue.self, from: Data(contentsOf: url())) }
    public static func url() throws -> URL {
        guard let url = bundle.url(forResource: "merope_rig_contract", withExtension: "json") else { throw FigureError.missing(String(localized: "sharedContracts.error.missing", defaultValue: "共享契约文件缺失")) }
        return url
    }
    public static func packaged(resources: URL? = Bundle.main.resourceURL, executable: URL? = Bundle.main.executableURL) -> Bundle? {
        var places: [URL] = []
        if let resources { places.append(resources) }
        if let executable { places.append(executable.resolvingSymlinksInPath().deletingLastPathComponent().deletingLastPathComponent().appendingPathComponent("Resources")) }
        for place in places {
            let url = place.appendingPathComponent(bundleName)
            var directory: ObjCBool = false
            if FileManager.default.fileExists(atPath: url.path, isDirectory: &directory), directory.boolValue, let bundle = Bundle(url: url) { return bundle }
        }
        return nil
    }
}
