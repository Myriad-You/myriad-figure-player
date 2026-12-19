import Foundation

/// closedEyePresentation.ts: two drawings share one closed-eye channel and one blink.
public struct RigClosedEyePresentation: Codable, Sendable {
    private struct Eye: Codable, Sendable { var available = false, selected = false; var mix = 0.0 }
    private var left = Eye(), right = Eye()
    public init(layers: [RigFeatureLayer] = []) { bind(layers: layers) }
    public mutating func bind(layers: [RigFeatureLayer]) {
        left = Eye(available: layers.contains { $0.role == "eye-close2" && $0.fade == "eyeClose" && $0.side == "L" })
        right = Eye(available: layers.contains { $0.role == "eye-close2" && $0.fade == "eyeClose" && $0.side == "R" })
    }
    public mutating func step(eyeOpenL: Double, eyeOpenR: Double, elapsed: Double) {
        let response = 1 - exp(-max(0,elapsed) / 0.055)
        Self.step(&left,open: eyeOpenL,response: response); Self.step(&right,open: eyeOpenR,response: response)
    }
    private static func step(_ eye: inout Eye, open: Double, response: Double) {
        if open < 0.28 { eye.selected = true }
        else if open > 0.38 { eye.selected = false }
        let target = eye.available && eye.selected ? 1.0 : 0.0
        eye.mix += (target - eye.mix) * response
        if abs(target - eye.mix) < 0.0001 { eye.mix = target }
    }
    public func opacity(for layer: RigFeatureLayer) -> Double {
        if layer.fade != "eyeClose" { return 1 }
        let blend = layer.side == "L" ? left.mix : layer.side == "R" ? right.mix : 0
        return layer.role == "eye-close2" ? blend : 1 - blend
    }
}
