import Foundation

/// Bounded residual patches: applied after shell projection and before roll, then shell blend exactly once.
/// Keyed by the axes of package version 8 (poseCorrections.ts PoseCorrectionAxis), whatever version the package is
/// written in: RigPackageFormat.read renames a version 7 package's keys, `keyed(for:)` names them back on writing.
public struct RigPoseCorrection: Codable, Equatable, Sendable {
    public enum Axis: String, CaseIterable, Codable, Sendable {
        case headYaw, headPitch, lidCloseL, lidCloseR, jaw
        /// The key a package of `version` writes this axis under (format.md §6.3).
        public func key(in version: RigPackageFormat.Version) -> String {
            guard version == .v7 else { return rawValue }
            switch self {
            case .headYaw: return "angleX"
            case .headPitch: return "angleY"
            case .lidCloseL: return "eyeCloseL"
            case .lidCloseR: return "eyeCloseR"
            case .jaw: return "mouthOpen"
            }
        }
        /// The axis a package of `version` writes under `key`; none for a key of another version or of no axis.
        public init?(key: String, in version: RigPackageFormat.Version) {
            guard let axis = Self.allCases.first(where: { $0.key(in: version) == key }) else { return nil }
            self = axis
        }
        public var isHead: Bool { self == .headYaw || self == .headPitch }
    }
    public struct Patch: Codable, Equatable, Sendable {
        public var x, y, radiusX, radiusY, dx, dy: Double
        public init(x: Double, y: Double, radiusX: Double, radiusY: Double, dx: Double, dy: Double) { self.x = x; self.y = y; self.radiusX = radiusX; self.radiusY = radiusY; self.dx = dx; self.dy = dy }
    }
    public let surface: RigShellMode
    // String keys retain unknown axes until validation, rather than silently dropping them.
    public let at: [String: Double]
    public var patches: [Patch]
    public init(surface: RigShellMode, at: [String:Double], patches: [Patch]) { self.surface = surface; self.at = at; self.patches = patches }
    /// This correction keyed as a package of `version` writes it (poseCorrectionsToV7); a key of no axis is kept.
    /// Meant for a correction that passed `validate`, whose keys are all axes: two keys never meet on one name.
    public func keyed(for version: RigPackageFormat.Version) -> Self {
        .init(surface: surface,at: Dictionary(at.map { (Axis(rawValue: $0.key)?.key(in: version) ?? $0.key,$0.value) }) { first,_ in first },patches: patches)
    }
    /// A correction as a package of `version` keys it, in the runtime's axes (poseCorrectionsFromV7). A package's
    /// own corrections are renamed by RigPackageFormat.read, which refuses a key of the other version.
    public func reading(from version: RigPackageFormat.Version) -> Self {
        .init(surface: surface,at: Dictionary(at.map { (Axis(key: $0.key,in: version)?.rawValue ?? $0.key,$0.value) }) { first,_ in first },patches: patches)
    }
    public var cornerKey: String {
        surface.rawValue + ":" + Axis.allCases.compactMap { axis in
            at[axis.rawValue].map { "\(axis.rawValue):\($0 > 0 ? 1 : $0 < 0 ? -1 : 0)" }
        }.joined(separator: ",")
    }
    public static func validate(_ corrections: [Self]) throws {
        func range(_ x: Double, _ min: Double, _ max: Double) -> Bool { x.isFinite && x >= min && x <= max }
        guard corrections.count <= 16 else { throw FigureError.invalid(String(localized: "rigAsset.error.poseCorrectionCorners", defaultValue: "姿态修正最多允许 16 个角点")) }
        var seen = Set<String>()
        for c in corrections {
            guard (2...3).contains(c.at.count), c.at.keys.contains(where: { Axis(rawValue: $0)?.isHead == true }),
                  (1...8).contains(c.patches.count), c.at.allSatisfy({ key, value in
                      guard let axis = Axis(rawValue: key), range(value, -1, 1) else { return false }
                      return axis.isHead ? abs(value) >= 0.05 : value >= 0.05
                  }), seen.insert(c.cornerKey).inserted,
                  c.patches.allSatisfy({ p in range(p.x, -2, 2) && range(p.y, -2, 2) && range(p.radiusX, 0.1, 2) && range(p.radiusY, 0.1, 2) && range(p.dx, -0.25, 0.25) && range(p.dy, -0.25, 0.25) })
            else { throw FigureError.invalid(String(localized: "rigAsset.error.poseCorrectionParameters", defaultValue: "姿态修正参数或角点组合无效")) }
        }
    }
    public struct Binding: Sendable {
        public let axes: [(Axis, Double)]
        public let offsets: [SIMD2<Float>]
        public private(set) var weight: Double = 0
        public mutating func update(driver: Driver) { weight = RigPoseCorrection.weight(axes,driver: driver) }
    }
    /// poseCorrectionWeight: how much of a corner a pose holds, each axis eased in on its way there.
    public static func weight(_ axes: [(Axis, Double)], driver: Driver) -> Double {
        axes.reduce(1) { $0 * RigShell.smooth(driver.value($1.0) / $1.1) }
    }
    /// The corner's axes in binding order.
    public var axes: [(Axis, Double)] { Axis.allCases.compactMap { a in at[a.rawValue].map { (a, $0) } } }
    /// poseCorrectionInfluence: compact C2 radial brush, zero displacement and slope at its boundary.
    public static func influence(_ r: Double) -> Double { r >= 1 ? 0 : pow(1 - r, 4) * (1 + 4 * r) }
    public struct Driver: Codable, Sendable {
        public let angleX, angleY, eyeOpenL, eyeOpenR, mouthOpen: Double
        public init(angleX: Double, angleY: Double, eyeOpenL: Double, eyeOpenR: Double, mouthOpen: Double) {
            self.angleX = angleX; self.angleY = angleY; self.eyeOpenL = eyeOpenL; self.eyeOpenR = eyeOpenR; self.mouthOpen = mouthOpen
        }
        public func value(_ axis: Axis) -> Double {
            switch axis {
            case .headYaw: angleX
            case .headPitch: angleY
            case .lidCloseL: 1 - eyeOpenL
            case .lidCloseR: 1 - eyeOpenR
            case .jaw: mouthOpen
            }
        }
    }
    public static func bind(_ corrections: [Self]?, surface: RigShellMode?, rest: [SIMD2<Float>], head: RigShellProfile.Ellipsoid) -> [Binding]? {
        var result: [Binding] = []
        for c in corrections ?? [] where c.surface == surface {
            var offsets = Array(repeating: SIMD2<Float>.zero, count: rest.count)
            for (i, p) in rest.enumerated() {
                let x = (Double(p.x) - head.centerX) / head.radiusX, y = (Double(p.y) - head.centerY) / head.radiusY
                for patch in c.patches {
                    let r = hypot((x - patch.x) / patch.radiusX, (y - patch.y) / patch.radiusY)
                    if r >= 1 { continue }
                    let influence = Self.influence(r)
                    // A JS Float32Array rounds on each assignment, after Double addition.
                    offsets[i].x = Float(Double(offsets[i].x) + patch.dx * head.radiusX * influence)
                    offsets[i].y = Float(Double(offsets[i].y) + patch.dy * head.radiusY * influence)
                }
            }
            if offsets.contains(where: { $0 != .zero }) {
                result.append(Binding(axes: c.axes, offsets: offsets))
            }
        }
        return result.isEmpty ? nil : result
    }
    public static func apply(_ point: SIMD2<Double>, vertex: Int, bindings: [Binding]) -> SIMD2<Double> {
        var result = point
        for b in bindings where b.weight != 0 { result += SIMD2(Double(b.offsets[vertex].x), Double(b.offsets[vertex].y)) * b.weight }
        return result
    }
    public static func patch(head: RigShellProfile.Ellipsoid, rest: SIMD2<Double>, baseline: SIMD2<Double>, desired: SIMD2<Double>, radius: SIMD2<Double>) -> Patch {
        Patch(x: (rest.x - head.centerX) / head.radiusX, y: (rest.y - head.centerY) / head.radiusY, radiusX: radius.x / head.radiusX, radiusY: radius.y / head.radiusY, dx: (desired.x - baseline.x) / head.radiusX, dy: (desired.y - baseline.y) / head.radiusY)
    }
}
