import Foundation

/// How much of her brows shows through her front hair (faceFrames.ts browOverHair/browOverHairShown): none at rest, so
/// the portrait stays as drawn; as a brow is raised, lowered or knit it shows through, up to under half.
public struct RigBrowsOverHair: Sendable, Equatable {
    /// At most this share of a brow shows through the bangs.
    static let most = 0.45
    /// A brow moved less than this from rest stays as drawn, under the hair; it shows through fully once moved `by`.
    static let from = 0.18, by = 0.5
    /// It comes through over about this long, and fades back over about this.
    static let inSeconds = 0.08, outSeconds = 0.7
    /// The show as last eased, and when.
    public private(set) var shown = 0.0
    private var at: Double?
    public init() {}
    /// The share the driver asks for.
    public static func target(_ d: RigDriver) -> Double {
        let each = [abs(d.brow),abs(d.browAngL + d.browAngSym),abs(d.browAngR - d.browAngSym)]
        // Math.max: any NaN makes it NaN, and NaN is not past `from`.
        guard !each.contains(where: \.isNaN), let moved = each.max(), moved > from else { return 0 }
        let t = min(1,(moved - from) / (by - from))
        return most * t * t * (3 - 2 * t)
    }
    /// Eased in time toward `target` at `time` seconds: quick to come through as a brow moves, slow to fade back, so the
    /// beats of speech do not make it pulse.
    public mutating func step(_ target: Double, time: Double) -> Double {
        let elapsed = at.map { max(0,min(0.25,time - $0)) } ?? 0
        at = time
        shown += (target - shown) * (1 - exp(-elapsed / (target > shown ? Self.inSeconds : Self.outSeconds)))
        if target == 0 && shown < 0.02 { shown = 0 }
        return shown
    }
}
