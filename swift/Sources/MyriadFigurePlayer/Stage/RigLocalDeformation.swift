import Foundation

/// The local vertex stages in player.ts:1621–1709, with physical displacement supplied by its solver.
/// Surface constraints, layer/body GPU transforms and material opacity run after this stage.
public enum RigLocalDeformation {
    public struct Binding: Sendable {
        public let source: RigFeatureLayer
        public let feature: RigFeatureDeformation.Binding?
        public let expression: RigExpressionDeformation.Binding?
        public let mouth: RigMouthDeformation.Kind?
        public private(set) var secondary: RigSecondaryDeformation.Binding
        /// An iris of a keyed head (layerGpuAssembly.ts, e14bf7b8c); set when the scene binds.
        public internal(set) var keyedGaze: RigKeyedGaze.Binding? = nil
        /// What it is to her own eyes and mouth, if her package has them; set when the scene binds.
        var own: RigOwnLayer? = nil
        /// Its vertices between the cells its hair swings by, which `RigHairSurface.Between` moves once those have; set with its hair.
        var hairBetween: [Bool]? = nil
        public init(source: RigFeatureLayer, eye: RigEyeAnchor?, secondary: RigSecondaryDeformation.Binding) throws {
            let s = secondary.input.source
            guard source.role == s.role, source.side == s.side, source.x == s.x, source.y == s.y, source.w == s.w, source.h == s.h else { throw FigureError.invalid(String(localized: "rigAsset.error.localDeformationLayers", defaultValue: "局部变形绑定的图层不一致")) }
            self.source = source; self.secondary = secondary
            feature = RigFeatureDeformation.Binding(source: source, eye: eye)
            expression = RigExpressionDeformation.Binding(source: source, eye: eye)
            mouth = RigMouthDeformation.resolve(fade: source.fade)
        }
        public mutating func updateSprings(_ samples: [RigSecondaryDeformation.SpringSample]?) throws { try secondary.updateSprings(samples) }
        mutating func updateHairHang(frame: RigSecondaryDeformation.Frame) { secondary.updateHairHang(frame: frame) }
        mutating func replacePoseCorrections(_ corrections: [RigPoseCorrection.Binding]?) { secondary.replacePoseCorrections(corrections) }
        mutating func stand(on limb: RigSecondaryDeformation.Binding.Limb) { secondary.stand(on: limb) }
        public mutating func updatePoseCorrections(driver: RigPoseCorrection.Driver) { secondary.updatePoseCorrections(driver: driver) }
    }
    public struct Frame: Sendable {
        public let feature: RigFeatureDeformation.Driver
        public let expression: RigExpressionDeformation.Frame
        public let mouth: RigMouthDeformation.Frame
        public let secondary: RigSecondaryDeformation.Frame
        public let irisRebound: RigIrisReboundFrame?
        public let tearHorizontal, tearVertical: Double
        /// This layer's keyed gaze move (RigKeyedGaze.shift), worked out once per layer and frame.
        public var keyedGazeShift: SIMD2<Double>? = nil
        /// This layer as her own face has it, in place of the motion of an eye or a mouth; nil for any other.
        var own: RigOwnLayer.Placed? = nil
    }
    public struct Vertex: Sendable {
        public let position: SIMD2<Float>
        /// Hair surface constraints sample the pre-lag surface in Float32 storage.
        public let hairSurfaceBase: SIMD2<Float>
    }
    /// The facial stages run in their own function, so their stack copies of the frame's members (unoptimized
    /// code makes one per read) are gone before the secondary stage and the head projection under it run.
    public static func deform(rest: SIMD2<Float>, vertex: Int, binding b: Binding, frame f: Frame, headPhysicalDisplacement: SIMD2<Double>? = nil, partPhysicalDisplacement: SIMD2<Double>? = nil) -> Vertex {
        let r = SIMD2(Double(rest.x),Double(rest.y))
        var p = facial(r,vertex: vertex,binding: b,frame: f,headPhysicalDisplacement: headPhysicalDisplacement,partPhysicalDisplacement: partPhysicalDisplacement)
        let binding = b.secondary, frame = f.secondary
        p = RigSecondaryDeformation.deform(p, rest: r, vertex: vertex, binding: binding, frame: frame)
        let base = SIMD2(Float(p.x),Float(p.y))
        if b.hairBetween?[vertex] == true { return Vertex(position: base, hairSurfaceBase: base) }
        p = RigSecondaryDeformation.hair(p, vertex: vertex, binding: binding, frame: frame, restX: r.x, restY: r.y)
        return Vertex(position: SIMD2(Float(p.x),Float(p.y)), hairSurfaceBase: base)
    }
    private static func facial(_ r: SIMD2<Double>, vertex: Int, binding b: Binding, frame f: Frame, headPhysicalDisplacement: SIMD2<Double>?, partPhysicalDisplacement: SIMD2<Double>?) -> SIMD2<Double> {
        var p = r
        let own = f.own
        if let own { p = own.place(r,vertex: vertex) }
        if own == nil, let feature = b.feature { p = RigFeatureDeformation.deform(p, binding: feature, faceScale: f.expression.faceScale, driver: f.feature, irisRebound: f.irisRebound, keyedGazeShift: f.keyedGazeShift, ownLids: b.own != nil) }
        if let expression = b.expression { p = RigExpressionDeformation.deform(p, restY: r.y, binding: expression, tearHorizontal: f.tearHorizontal, tearVertical: f.tearVertical, frame: f.expression) }
        if own == nil, let mouth = b.mouth { p = RigMouthDeformation.deform(p, rest: r, source: b.source, frame: f.mouth, kind: mouth) }
        if b.secondary.input.baseRole == "face" { p = RigMouthDeformation.jaw(p, restY: r.y, frame: f.mouth) }
        // Preserve the two solver additions in source order, including Double rounding.
        // A layer the shader carries whole gives with the head in its transform, every frame, as its middle does.
        if b.secondary.head, !b.secondary.input.shaderGlobalTransform, let headPhysicalDisplacement { p += headPhysicalDisplacement }
        if f.secondary.expression.phys, let partPhysicalDisplacement { p += partPhysicalDisplacement }
        return p
    }
}
