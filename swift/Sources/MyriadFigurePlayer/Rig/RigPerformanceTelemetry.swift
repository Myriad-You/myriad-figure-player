import Foundation

/// performanceTelemetry.ts: observation leases, sparse sampling and exponential smoothing.
public struct RigPerformanceSample: Codable, Sendable, Equatable {
    public var frameCpuMs = 0.0, driverMs = 0.0, springsMs = 0.0, deformMs = 0.0, drawSubmitMs = 0.0
    public var deformedLayers = 0.0, deformedVertices = 0.0, uploadedBytes = 0.0, uploadSubmitMs = 0.0
    public var shaderOnlyLayers = 0.0, skippedVertices = 0.0, savedUploadBytes = 0.0, drawnLayers = 0.0, drawCalls = 0.0
    public init() {}
    public static var fields: [WritableKeyPath<Self,Double>] { [\.frameCpuMs,\.driverMs,\.springsMs,\.deformMs,\.drawSubmitMs,\.deformedLayers,\.deformedVertices,\.uploadedBytes,\.uploadSubmitMs,\.shaderOnlyLayers,\.skippedVertices,\.savedUploadBytes,\.drawnLayers,\.drawCalls] }
}
public struct RigPerformanceTelemetry: Sendable {
    public struct Snapshot: Codable, Sendable, Equatable { public let sample: RigPerformanceSample, samples: Int }
    private var frame = 0, observationFrames = 0, samples = 0
    private var average = RigPerformanceSample()
    public init() {}
    public mutating func shouldSample() -> Bool {
        guard observationFrames > 0 else { return false }
        observationFrames -= 1
        let sample = frame % 30 == 0
        frame += 1
        return sample
    }
    public mutating func record(_ sample: RigPerformanceSample) {
        let alpha = samples == 0 ? 1.0 : 0.25
        for key in RigPerformanceSample.fields {
            let raw = sample[keyPath: key], value = raw.isFinite ? max(0,raw) : 0
            average[keyPath: key] += (value - average[keyPath: key]) * alpha
        }
        samples += 1
    }
    public var snapshot: Snapshot { .init(sample: average,samples: samples) }
    public mutating func observe() -> Snapshot { observationFrames = 120; return snapshot }
}

/// All debugSnapshot counts describe source playback layers, before runtime splitting.
public struct RigSceneInspection: Sendable {
    public let layerCount, hairLayerCount, strandCount: Int
    public let layerCounts: [String:Int]
    public let canvas: RigPlaybackDocument.Size, profile: RigMotionEnvelope.Profile
    public let transferredEnergy: Double, current: RigDriver
    public init(document: RigPlaybackDocument, profile: RigMotionEnvelope.Profile, transferredEnergy: Double, current: RigDriver) {
        self.init(layers: document.layers,canvas: document.pixelCanvas,profile: profile,transferredEnergy: transferredEnergy,current: current)
    }
    public init(layers: [RigPlaybackDocument.Layer], canvas: RigPlaybackDocument.Size, profile: RigMotionEnvelope.Profile, transferredEnergy: Double, current: RigDriver) {
        layerCount = layers.count; hairLayerCount = layers.filter { $0.phys == "hair" }.count
        strandCount = layers.reduce(0) { $0 + $1.strands.count }
        let fades = ["eyeOpen","eyeClose","eyeDizzy","eyeSqueeze","eyeCry","eyeSilly","lovestruckHeart","lovestruckFace","lovestruckDrool","maniacEyeShadow","angerMark","speechlessSweat","mouthOpen","mouthWide","mouthRound","mouthNarrow","mouthClose","mouthCry","mouthManiac","mouthSilly"]
        layerCounts = Dictionary(uniqueKeysWithValues: fades.map { fade in (fade + "Layers",layers.filter { $0.fade == fade }.count) })
        self.canvas = canvas; self.profile = profile; self.transferredEnergy = transferredEnergy; self.current = current
    }
}
