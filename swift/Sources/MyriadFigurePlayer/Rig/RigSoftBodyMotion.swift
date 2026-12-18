import Foundation

/// player.ts stepArms / stepJelly, after the primary head/body frame has been prepared.
/// Binding creates per-sleeve volumes; the head and arms go on moving as they were across an outfit rebind, from where
/// the new outfit's chin and shoulders are.
public struct RigSoftBodyMotion: Codable, Sendable {
    public struct Layer: Sendable {
        public var rest: [SIMD2<Float>], binding: RigSecondaryDeformation.Binding
        public init(rest: [SIMD2<Float>], binding: RigSecondaryDeformation.Binding) { self.rest = rest; self.binding = binding }
    }
    public struct Shoulder: Codable, Sendable {
        public private(set) var x = 0.0, y = 0.0, found = false
    }
    private struct Part: Codable, Sendable { var element: RigJellyVolume.Element, volume: RigJellyVolume, left: Bool }
    public private(set) var leftArm: RigArmPendulum, rightArm: RigArmPendulum, leftDrape: RigArmDrape, rightDrape: RigArmDrape
    public private(set) var choreography = RigArmChoreography()
    private var leftForearm = RigArmSegment(tuning: .forearm), rightForearm = RigArmSegment(tuning: .forearm)
    private var leftHand = RigArmSegment(tuning: .hand), rightHand = RigArmSegment(tuning: .hand)
    /// How far each forearm has come forward.
    private var leftReach = RigArmSegment(tuning: .reach), rightReach = RigArmSegment(tuning: .reach)
    public private(set) var leftShoulder = Shoulder(), rightShoulder = Shoulder(), head = RigJellyVolume(tuning: .head)
    public private(set) var headElement: RigJellyVolume.Element?
    private var parts: [Int:Part] = [:], joint = RigArmDynamics.Support(x: 0,y: 0,reach: 0)
    public init() throws {
        leftArm = try .init(outward: .left); rightArm = try .init(outward: .right); leftDrape = try .init(); rightDrape = try .init()
    }
    public mutating func bind(faceCenterX: Double, faceTop: Double, faceBottom: Double, layers: [Layer]) {
        leftArm.changeSupport(); rightArm.changeSupport()
        let height = faceBottom - faceTop, length = headElement?.length
        headElement = height > 0 ? .init(anchorX: faceCenterX,anchorY: faceBottom,axisX: 0,axisY: -1,length: height * 1.5) : nil
        head.changeElement(from: length,to: headElement?.length)
        parts = [:]; guard headElement != nil else { return }
        for (index,layer) in layers.enumerated() {
            let b = layer.binding
            if b.handwear, let arm = b.arm, arm.scale == 1, let side = b.handwearSide {
                parts[index] = .init(element: .init(anchorX: arm.pivotX,anchorY: arm.pivotY,axisX: 0,axisY: 1,length: arm.length,cutY: arm.cutY,softReach: arm.drape ? 1 : 0.55),volume: .init(tuning: .sleeve),left: side == "L")
            }
        }
    }
    /// Each sleeve's volume, made anew for a standing figure taken in place of another package, starts from where her
    /// bones are posed, not where the first step finds its shoulder (bodyFrames.ts `bind`, `takeUnposed`).
    public mutating func takeUnposed() {
        for index in parts.keys { parts[index]?.volume.takeUnposed() }
    }
    /// `frame` is the primary pose for this exact substep; shoulder sampling uses the previous arm angles.
    /// Passing current intent enables bodyFrames.ts choreography. Nil preserves the previous shared-arm API.
    /// Production RigPhysicalMotion always supplies the intent; the nil path supports historical reference data.
    public mutating func step(driver: RigDriver, frame: inout RigSecondaryDeformation.Frame, bodyPivot: SIMD2<Double>, layers: [Layer], elapsed: Double,
                              armIntent: RigArmChoreography.Intent? = nil, directedAuthority: [RigDriver.Key:Double] = [:]) {
        if let armIntent {
            choreography.step(armIntent,
                elbowLeft: layers.first { $0.binding.arm != nil && $0.binding.handwearSide == "L" }?.binding.arm?.elbow != nil,
                elbowRight: layers.first { $0.binding.arm != nil && $0.binding.handwearSide == "R" }?.binding.arm?.elbow != nil,
                elapsed: elapsed)
        }
        // Which way is down for an arm: the chest it hangs from. A figure's arms hang as a full-body idle's do
        // (bodyFrames.ts:613, 5cf8774b5, 6b3690273).
        let figure = frame.figure, bodyRoll = figure?.pose.chestAngle ?? driver.body * 0.05
        let swing = figure == nil ? RigArmDynamics.bustSwing : RigArmDynamics.figureSwing
        for left in [true,false] {
            let own = left ? choreography.left : choreography.right
            let raiseShare = directedAuthority[left ? .armRaiseL : .armRaiseR] ?? 0
            let swingShare = directedAuthority[left ? .armSwingL : .armSwingR] ?? 0
            let raised = left ? driver.armRaiseL : driver.armRaiseR, swung = left ? driver.armSwingL : driver.armSwingR
            let natural = armIntent == nil ? RigArmChoreography.SideIntent(open: driver.armY,bend: 0) : own
            let elbow = layers.first { $0.binding.arm != nil && $0.binding.handwearSide == (left ? "L" : "R") }?.binding.arm?.elbow != nil
            // A standing figure's arms hang and go as the body carries them (HANGING_ARM, bodyFrames.ts:644, 8e7eab307).
            let intent = figure != nil ? RigArmChoreography.hanging
                : RigArmChoreography.directed(automatic: natural,automaticSway: driver.armPos,raise: raised,swing: swung,raiseShare: raiseShare,swingShare: swingShare,elbow: elbow)
            let input = RigArmDynamics.Input(open: intent.open,sway: intent.sway,bodyRoll: bodyRoll,dynamic: driver.phys,swing: swing)
            let support = support(left: left,frame: frame,bodyPivot: bodyPivot,layers: layers)
            let shoulder = Shoulder(x: joint.x,y: joint.y,found: support != nil)
            if left {
                leftShoulder = shoulder
                frame.armAngleL = leftArm.step(input,support: support,elapsed: elapsed)
                frame.armDrapeL = leftDrape.step(armAngle: frame.armAngleL,bodyRoll: input.bodyRoll,dynamic: input.dynamic,elapsed: elapsed)
                frame.forearmL = leftForearm.step(aboveAngle: frame.armAngleL,bodyRoll: input.bodyRoll,dynamic: input.dynamic,elapsed: elapsed,bend: intent.bend)
                frame.handL = leftHand.step(aboveAngle: frame.armAngleL + frame.forearmL,bodyRoll: input.bodyRoll,dynamic: input.dynamic,elapsed: elapsed)
                frame.reachL = max(0,leftReach.step(aboveAngle: 0,bodyRoll: 0,dynamic: input.dynamic,elapsed: elapsed,bend: intent.reach))
            } else {
                rightShoulder = shoulder
                frame.armAngleR = rightArm.step(input,support: support,elapsed: elapsed)
                frame.armDrapeR = rightDrape.step(armAngle: frame.armAngleR,bodyRoll: input.bodyRoll,dynamic: input.dynamic,elapsed: elapsed)
                frame.forearmR = rightForearm.step(aboveAngle: frame.armAngleR,bodyRoll: input.bodyRoll,dynamic: input.dynamic,elapsed: elapsed,bend: -intent.bend)
                frame.handR = rightHand.step(aboveAngle: frame.armAngleR + frame.forearmR,bodyRoll: input.bodyRoll,dynamic: input.dynamic,elapsed: elapsed)
                frame.reachR = max(0,rightReach.step(aboveAngle: 0,bodyRoll: 0,dynamic: input.dynamic,elapsed: elapsed,bend: intent.reach))
            }
        }
        guard let element = headElement else { return }
        let anchor = RigHeadWorldPose.project(.init(element.anchorX,element.anchorY),angleX: driver.angleX,frame: frame,bodyPivot: bodyPivot)
        // Directions in the drawing turn with the head and body roll, and with the chest a figure's head hangs from.
        let roll = frame.headTilt, downX = -sin(roll), downY = cos(roll)
        head.step(anchorX: anchor.x,anchorY: anchor.y,axisX: -downX,axisY: -downY,length: element.length,elapsed: elapsed,dynamic: driver.phys)
        for index in parts.keys.sorted() {
            var part = parts[index]!, shoulder = part.left ? leftShoulder : rightShoulder
            guard shoulder.found else { continue }
            part.volume.step(anchorX: shoulder.x,anchorY: shoulder.y,axisX: downX,axisY: downY,length: part.element.length,elapsed: elapsed,dynamic: driver.phys)
            parts[index] = part
        }
    }
    private mutating func support(left: Bool, frame: RigSecondaryDeformation.Frame, bodyPivot: SIMD2<Double>, layers: [Layer]) -> RigArmDynamics.Support? {
        guard let layer = layers.first(where: { $0.binding.arm != nil && $0.binding.handwearSide == (left ? "L" : "R") }), let arm = layer.binding.arm, let mesh = layer.binding.armMesh, layer.rest.indices.contains(mesh.jointVertex) else { return nil }
        let rest = layer.rest[mesh.jointVertex], r = SIMD2(Double(rest.x),Double(rest.y))
        let point = RigSecondaryDeformation.deform(r,rest: r,vertex: mesh.jointVertex,binding: layer.binding,frame: frame)
        let x = arm.pivotX + point.x - r.x, y = arm.pivotY + point.y - r.y, c = frame.bodyRotationCosine, s = frame.bodyRotationSine
        joint = .init(x: bodyPivot.x + (x - bodyPivot.x) * c - (y - bodyPivot.y) * s,y: bodyPivot.y + (x - bodyPivot.x) * s + (y - bodyPivot.y) * c,reach: arm.reach)
        if let lift = frame.bodyLift { let p = lift.project(.init(joint.x,joint.y)); joint.x = p.x; joint.y = p.y }
        return joint
    }
    public func headDisplacement(rest: SIMD2<Double>, dynamic: Bool) -> SIMD2<Double>? {
        guard dynamic, let headElement, head.stretch != 0 else { return nil }
        return RigJellyVolume.displacement(rest: rest,element: headElement,stretch: head.stretch,sway: 0)
    }
    public func partDisplacement(layerIndex: Int, rest: SIMD2<Double>, dynamic: Bool) -> SIMD2<Double>? {
        guard dynamic, let part = parts[layerIndex] else { return nil }
        return RigJellyVolume.displacement(rest: rest,element: part.element,stretch: part.volume.stretch,sway: part.volume.sway)
    }
    public func partVolume(layerIndex: Int) -> RigJellyVolume? { parts[layerIndex]?.volume }
}
extension RigLocalDeformation {
    public static func deform(rest: SIMD2<Float>, vertex: Int, layerIndex: Int, binding: Binding, frame: Frame, softBody: RigSoftBodyMotion) -> Vertex {
        let r = SIMD2(Double(rest.x),Double(rest.y)), dynamic = frame.secondary.expression.phys
        return deform(rest: rest,vertex: vertex,binding: binding,frame: frame,
                      headPhysicalDisplacement: softBody.headDisplacement(rest: r,dynamic: dynamic),
                      partPhysicalDisplacement: softBody.partDisplacement(layerIndex: layerIndex,rest: r,dynamic: dynamic))
    }
}
