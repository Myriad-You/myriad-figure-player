import Foundation

/// The skeleton a package carries (skeleton.ts): her joints in the frame she is drawn in.
public struct RigSkeletonPlayback: Codable, Equatable, Sendable {
    public struct Joint: Codable, Equatable, Sendable {
        public let x, y, score: Double
        public init(x: Double, y: Double, score: Double) { self.x = x; self.y = y; self.score = score }
    }
    public let model: String, joints: [String:Joint]
    public init(model: String, joints: [String:Joint]) { self.model = model; self.joints = joints }
    public var valid: Bool { !model.isEmpty && model.utf8.count <= 256 && joints.count <= 23 && joints.allSatisfy { Self.names.contains($0.key) && [$0.value.x,$0.value.y,$0.value.score].allSatisfy(\.isFinite) } }
    /// The paired joints, left and right, after the nose.
    public static let pairs = ["eye","ear","shoulder","elbow","wrist","hip","knee","ankle","bigToe","smallToe","heel"]
    public static let names = Set(["nose"] + pairs.flatMap { [$0 + "L",$0 + "R"] })
}
