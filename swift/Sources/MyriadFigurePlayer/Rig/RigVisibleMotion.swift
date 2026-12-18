import Foundation

/// Per-asset material history and visible local frames, after driver/physics substeps.
/// faceFrames.ts:119–163. This does not own a second animation clock.
public struct RigVisibleMotion: Sendable {
    public struct Configuration: Decodable, Sendable {
        public var face, mouth: RigFacialAnchor
        public var eyeL, eyeR: RigEyeAnchor?
        public var faceScale: Double
        public var mouthProfile: RigMouthProfile
        public var layers: [RigFeatureLayer]
    }
    public struct Input: Sendable {
        public var driver: RigDriver, time: Double, sillyMouthShare: Double
        public var stylized: RigStylizedSample?
        public var irisRebound: RigIrisRebound, closedEyes: RigClosedEyePresentation
        /// Her driver at a time as drawn: her silly face's own mouth whole, no sticker face, eyes as the blink left them.
        public init(driver: RigDriver, time: Double, sillyMouthShare: Double = 1, stylized: RigStylizedSample? = nil, irisRebound: RigIrisRebound, closedEyes: RigClosedEyePresentation) {
            self.driver = driver; self.time = time; self.sillyMouthShare = sillyMouthShare; self.stylized = stylized; self.irisRebound = irisRebound; self.closedEyes = closedEyes
        }
    }
    public struct Sample: Sendable {
        public let mouth: RigMouthRuntime.Sample
        public let faceFrame: RigFaceFrame
        public let frame: RigLocalDeformation.Frame
        private let driver: RigDriver, time: Double, closedEyes: RigClosedEyePresentation
        private let stylized: RigStylizedSample?
        fileprivate init(mouth: RigMouthRuntime.Sample, faceFrame: RigFaceFrame, frame: RigLocalDeformation.Frame, input: Input) {
            self.mouth = mouth; self.faceFrame = faceFrame; self.frame = frame; driver = input.driver; time = input.time; closedEyes = input.closedEyes; stylized = input.stylized
        }
        public func captureChanges(_ state: inout RigDeformationCache.Changes) throws -> Int {
            try state.capture(driver: driver,morph: mouth.morph,jawDrop: frame.mouth.jawDrop,jawOpen: frame.mouth.jawOpen,stylized: stylized,irisRebound: frame.irisRebound,headTurn: frame.secondary.headTurn.map { ($0.amount,$0.nodAmount) })
        }
        public func opacity(for source: RigFeatureLayer) -> Double {
            mouth.opacity.opacity(fade: source.fade,side: source.side) * closedEyes.opacity(for: source)
        }
        /// Tear drift is layer-sided and is calculated only for the eyeCry fade, as in the player.
        public func frame(for source: RigFeatureLayer) -> RigLocalDeformation.Frame {
            let tears = source.fade == "eyeCry" ? RigCryMotion.tears(time: time,side: source.side,intensity: driver.eyeCry,faceScale: frame.expression.faceScale) : .zero
            return .init(feature: frame.feature,expression: frame.expression,mouth: frame.mouth,secondary: frame.secondary,irisRebound: frame.irisRebound,tearHorizontal: tears.x,tearVertical: tears.y)
        }
        public func shouldDeform(name: String, source: RigFeatureLayer, visibleDependent: Bool = false) -> Bool {
            RigMouthRuntime.shouldDeform(name: name,opacity: opacity(for: source)) || visibleDependent
        }
        /// Refresh pose-correction weights once per layer, before iterating its local vertices.
        public func deform(rest: [SIMD2<Float>], layerIndex: Int, binding: inout RigLocalDeformation.Binding, softBody: RigSoftBodyMotion) -> [RigLocalDeformation.Vertex] {
            binding.updatePoseCorrections(driver: driver.poseCorrectionInput)
            var local = frame(for: binding.source)
            if let gaze = binding.keyedGaze {
                let turn = local.secondary.headTurn
                local.keyedGazeShift = RigKeyedGaze.shift(gaze,amount: turn?.amount ?? 0,nod: turn?.nodAmount ?? 0,eyeX: driver.eyeX,eyeY: driver.eyeY,faceScale: frame.expression.faceScale)
            }
            return rest.enumerated().map { vertex,r in
                RigLocalDeformation.deform(rest: r,vertex: vertex,layerIndex: layerIndex,binding: binding,frame: local,softBody: softBody)
            }
        }
    }
    public private(set) var configuration: Configuration, faceFrame: RigFaceFrame
    private var mouthState: RigMouthRuntime.PlaybackState
    public init(configuration c: Configuration) throws {
        try Self.validate(c)
        configuration = c; faceFrame = .init(face: c.face,eyeL: c.eyeL,eyeR: c.eyeR)
        mouthState = try .init(profile: c.mouthProfile,layers: c.layers,mouth: c.mouth,face: c.face)
    }
    /// A new asset starts fresh material hysteresis. Attention changes must keep this owner.
    public mutating func bind(configuration: Configuration) throws { self = try Self(configuration: configuration) }
    public mutating func sample(_ input: Input, secondary: RigSecondaryDeformation.Frame, jaw: RigPhysicalMotion.JawPresentation, continuousMouth: Bool = false) -> Sample {
        let c = configuration, d = input.driver
        let mouth = mouthState.sample(driver: d.mouthRuntimeDriver,sillyMouthShare: input.sillyMouthShare,continuousMouth: continuousMouth,time: input.time)
        var mouthFrame = RigMouthDeformation.Frame(mouth: c.mouth,face: c.face,faceAxes: faceFrame.axes,faceScale: c.faceScale,morph: mouth.morph,
            expression: .init(eyeCry: d.eyeCry,mouthCAng: d.mouthCAng,mouthCY: d.mouthCY,mouthForm: d.mouthForm,mouthScale: d.mouthScale),jawDrop: 0,jawOpen: 0,time: input.time,stylizedMotion: input.stylized?.mouthMotion)
        jaw.write(to: &mouthFrame)
        let expression = RigExpressionDeformation.Frame(expression: .init(eyeOpenL: d.eyeOpenL,eyeOpenR: d.eyeOpenR,eyeX: d.eyeX,eyeY: d.eyeY,irisScale: d.irisScale),faceAxes: faceFrame.axes,faceScale: c.faceScale,mouthMorph: mouth.morph,stylizedMotion: input.stylized?.expressionMotion)
        let frame = RigLocalDeformation.Frame(feature: d.featureDriver,expression: expression,mouth: mouthFrame,secondary: secondary,irisRebound: input.irisRebound.frame,tearHorizontal: 0,tearVertical: 0)
        return .init(mouth: mouth,faceFrame: faceFrame,frame: frame,input: input)
    }
    private static func validate(_ c: Configuration) throws {
        try c.mouthProfile.validate(canvasWidth: 32768,canvasHeight: 32768)
        let numbers = [c.face.x0,c.face.x1,c.face.y0,c.face.y1,c.face.cx,c.face.cy,c.mouth.x0,c.mouth.x1,c.mouth.y0,c.mouth.y1,c.mouth.cx,c.mouth.cy,c.faceScale]
        guard numbers.allSatisfy(\.isFinite), c.faceScale > 0,
              [c.eyeL,c.eyeR].compactMap({ $0 }).allSatisfy({ [$0.x0,$0.x1,$0.y0,$0.y1,$0.icx,$0.icy,$0.closeY].allSatisfy(\.isFinite) }),
              c.layers.allSatisfy({ [$0.x,$0.y,$0.w,$0.h].allSatisfy(\.isFinite) && $0.w > 0 && $0.h > 0 }) else { throw FigureError.invalid(String(localized: "rigAsset.error.visibleFrameAnchors", defaultValue: "可见帧锚点或图层几何无效")) }
    }
}
