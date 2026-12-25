import Foundation

/// Owns root sampling → particle chains → local deformation → hair surface for one layer.
/// Current bodyFrames.ts:363–382 steps this after primary pose preparation and before arms/soft-body.
public struct RigHairMotion: Sendable {
    public let mesh: RigLayerMesh
    public private(set) var binding: RigLocalDeformation.Binding
    public private(set) var springs: [RigHairPhysics.Spring]?
    public private(set) var surface: RigHairSurface?
    public private(set) var positions: [SIMD2<Float>]
    /// The tails the package says it is tied in: a turn of her head bends them besides.
    var tails: RigHairTails?
    public let rootSamples: [RigAttachmentMesh.Sample]

    public init(mesh: RigLayerMesh, strands: [RigHairPhysics.Strand], physical: Bool, binding: RigLocalDeformation.Binding, tails: [RigPlaybackDocument.Tail]? = nil) throws {
        guard mesh.rest.count == (mesh.alongStrand?.count ?? mesh.rest.count),
              mesh.frontHair == binding.secondary.input.frontHair,
              mesh.frontHairParallaxScale == binding.secondary.input.frontHairParallaxScale,
              mesh.bangWeights == binding.secondary.input.bangWeights,
              mesh.springs?.count == binding.secondary.input.springs?.count,
              mesh.springs == nil || mesh.springs!.count == strands.count,
              mesh.strandWeights == binding.secondary.input.strandWeights,
              mesh.alongStrand == binding.secondary.input.alongStrand else { throw FigureError.invalid(String(localized: "rigAsset.error.hairMotionBinding", defaultValue: "头发运动绑定不匹配")) }
        self.mesh = mesh; self.binding = binding; springs = mesh.springs; positions = mesh.rest
        if physical, ["front-hair","back-hair"].contains(binding.source.role), springs != nil, let along = mesh.alongStrand {
            surface = try .init(mesh: mesh,along: along,pins: binding.secondary.input.hairlinePinWeights)
            self.binding.hairBetween = surface!.between?.isOne
            if binding.source.role == "back-hair", let tails { self.tails = RigHairTails(rest: mesh.rest,given: tails,between: surface!.between?.isOne) }
        }
        if !(springs ?? []).isEmpty {
            // Hair drawn in finer cells than it swings by has its roots with those it swings by.
            let attachment = try RigAttachmentMesh(rest: mesh.rest,indices: surface?.indices ?? mesh.indices)
            let minX = Double(mesh.rest.map(\.x).min()!), maxX = Double(mesh.rest.map(\.x).max()!)
            let minY = Double(mesh.rest.map(\.y).min()!), maxY = Double(mesh.rest.map(\.y).max()!)
            rootSamples = try strands.map { strand in
                let x = max(minX,min(maxX,strand.x)), y = max(minY,min(maxY,strand.rootY))
                guard let sample = attachment.bind(x: x,y: y) else { throw FigureError.invalid(String(localized: "rigAsset.error.hairRootBinding", defaultValue: "发根必须绑定到生成网格")) }
                return try attachment.offset(sample,dx: strand.x - x,dy: strand.rootY - y)
            }
        } else { rootSamples = [] }
    }
    /// For a package taken in place of another: each lock's next two steps hang it still from where they find its root
    /// (bodyFrames.ts `chain.hanging = 2`).
    public mutating func hangStill() {
        for i in springs?.indices ?? 0..<0 { springs![i].chain.hanging = 2 }
    }
    mutating func replacePoseCorrections(_ corrections: [RigPoseCorrection.Binding]?) { binding.replacePoseCorrections(corrections) }
    public mutating func updatePoseCorrections(driver: RigPoseCorrection.Driver) { binding.updatePoseCorrections(driver: driver) }
    public mutating func step(frame: RigSecondaryDeformation.Frame, bodyPivot: SIMD2<Double>, wind: Bool, time: Double, elapsed: Double, loop: Double = 0) throws {
        guard frame.expression.phys, springs != nil else { return }
        for i in rootSamples.indices {
            let sample = rootSamples[i]; var x = sample.x, y = sample.y
            for k in 0..<3 {
                let vertex = sample.indices[k], r = SIMD2(Double(mesh.rest[vertex].x),Double(mesh.rest[vertex].y))
                let p = RigSecondaryDeformation.deform(r,rest: r,vertex: vertex,binding: binding.secondary,frame: frame)
                x += (Double(Float(p.x)) - r.x) * sample.weights[k]; y += (Double(Float(p.y)) - r.y) * sample.weights[k]
            }
            // A leaning figure's head shows larger or smaller for its distance; only its travel throws the hair
            // (hairRootMotion.ts:66). As asked this step, before the lean comes after it (`stepParts`).
            if let pitch = frame.figure?.pitch, pitch.active, binding.secondary.input.figurePitch == .head {
                let travelled = pitch.headTravel(SIMD2(x,y)); x = travelled.x; y = travelled.y
            }
            let c = frame.bodyRotationCosine, s = frame.bodyRotationSine
            springs![i].supportX = bodyPivot.x + (x - bodyPivot.x) * c - (y - bodyPivot.y) * s - sample.x
            springs![i].supportY = bodyPivot.y + (x - bodyPivot.x) * s + (y - bodyPivot.y) * c - sample.y
            if let lift = frame.bodyLift {
                let p = lift.project(.init(springs![i].supportX + sample.x,springs![i].supportY + sample.y))
                springs![i].supportX = p.x - sample.x; springs![i].supportY = p.y - sample.y
            }
        }
        binding.updateHairHang(frame: frame)
        for i in springs!.indices {
            springs![i].step(frontHair: mesh.frontHair,wind: wind,faceScale: frame.faceScale,time: time,
                             frontSoft: frame.expression.fhSoft,rearSoft: frame.expression.soft,elapsed: elapsed,loop: loop)
        }
        try binding.updateSprings(springs!.map(\.sample))
        tails?.step(turn: frame.expression.angleX,elapsed: elapsed,swinging: true)
    }
    /// Returns whether the GPU's stored Float32 coordinates actually changed.
    @discardableResult public mutating func deform(frame: RigLocalDeformation.Frame, layerIndex: Int = 0, softBody: RigSoftBodyMotion? = nil) throws -> Bool {
        let vertices = mesh.rest.enumerated().map { i,r in
            if let softBody { return RigLocalDeformation.deform(rest: r,vertex: i,layerIndex: layerIndex,binding: binding,frame: frame,softBody: softBody) }
            return RigLocalDeformation.deform(rest: r,vertex: i,binding: binding,frame: frame)
        }
        var next = vertices.map(\.position)
        if frame.secondary.expression.phys, let tails, surface != nil {
            tails.bend(&next,rest: mesh.rest,base: vertices.map(\.hairSurfaceBase),amplitude: frame.secondary.expression.physAmp / 0.5)
        }
        if surface != nil { next = try surface!.constrain(base: vertices.map(\.hairSurfaceBase),candidate: next) }
        let changed = next != positions; positions = next; return changed
    }
}
