import Foundation

/// Why the player would not take a package or a frame: the words are the reason as written, whatever the
/// app's language (an app shows its own line for it).
public enum FigureError: Error, Sendable, Equatable {
    /// The package, or something read from it, is not what a rig may be.
    case invalid(String)
    /// The player's own files are not where it was built to find them.
    case missing(String)
    public var text: String { switch self { case .invalid(let s), .missing(let s): s } }
}
extension FigureError: LocalizedError {
    public var errorDescription: String? { text }
}
