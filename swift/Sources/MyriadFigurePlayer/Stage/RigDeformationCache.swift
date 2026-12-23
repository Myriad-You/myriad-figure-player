import Foundation

/// deformationDependencies.ts: retain hidden changes until the corresponding geometry is evaluated.
public enum RigDeformationCache {
    /// `turn`: a keyed head's turn and nod, which a keyed iris looks within its turned white by (keyedGaze).
    public static let eye = 1, mouth = 2, jaw = 4, stylized = 8, time = 16, turn = 32, all = 63
    public struct Input: Codable, Sendable {
        public let baseRole: String, fade: String?, shaderGlobalTransform, localDynamic: Bool
        public let upstreamFeatureKind: RigFeatureDeformation.Kind?, expressionDeformationKind: RigExpressionDeformation.Kind?, mouthDeformationKind: RigMouthDeformation.Kind?
        /// An iris of a keyed head (RigKeyedGaze).
        public let keyedGaze: Bool
        /// A part of her own face, moved by more of the driver than is watched here: worked out every frame.
        public var ownFace: Bool? = nil
    }
    public static func dependencies(_ i: Input) -> Int {
        guard i.localDynamic, i.shaderGlobalTransform else { return 0 }
        if i.ownFace == true { return all }
        var mask = i.upstreamFeatureKind == nil ? 0 : eye
        if i.keyedGaze { mask |= turn }
        switch i.expressionDeformationKind {
        case .cryEye: mask |= eye | time
        case .sillyEye, .face, .noseLift, .angerMark, .sweat: mask |= stylized
        case .heart: mask |= eye | stylized
        case .drool: mask |= mouth | stylized
        default: break
        }
        if let kind = i.mouthDeformationKind {
            mask |= mouth
            if i.fade != "mouthSilly" { mask |= jaw }
            if kind == .cry { mask |= time }
            if i.fade == "mouthManiac" || i.fade == "mouthSilly" { mask |= stylized }
        }
        if i.baseRole == "face" { mask |= jaw }
        return mask
    }
    public struct Plan: Codable, Sendable {
        public var cacheable: Bool
        public let dependencyMask: Int
        public private(set) var pendingMask = 0, initialized = false
        public init(cacheable: Bool, dependencyMask: Int) { self.cacheable = cacheable; self.dependencyMask = dependencyMask }
        public mutating func shouldUpdate(changes: Int, visible: Bool) -> Bool {
            pendingMask |= changes
            return visible && (!cacheable || !initialized || (pendingMask & dependencyMask) != 0)
        }
        public mutating func didUpdate() { initialized = true; pendingMask &= ~dependencyMask }
    }
    public struct Changes: Sendable {
        public private(set) var initialized = false
        public private(set) var eye = [Double](repeating: 0,count: 20), mouthDriver = [Double](repeating: 0,count: 5), mouthMorph = [Double](repeating: 0,count: 10), stylized = [Double](repeating: 0,count: 18)
        public private(set) var jawDrop = 0.0, jawOpen = 0.0, irisRebound = RigIrisReboundFrame(), turnAmount = 0.0, nodAmount = 0.0
        public init() {}
        public mutating func capture(driver d: RigDriver, morph m: RigMouthMorph, jawDrop: Double, jawOpen: Double, stylized s: RigStylizedSample?, irisRebound: RigIrisReboundFrame? = nil, headTurn: (amount: Double, nod: Double)? = nil) throws -> Int {
            // A drawn eye taking hers shuts her own (eyeTakeover): eyeDizzy, eyeSqueeze, silly and maniac move her eyes too.
            let e = [d.eyeOpenL,d.eyeOpenR,d.eyeScaleL,d.eyeScaleR,d.eyeCY,d.eyeCAng,d.eyeX,d.eyeY,d.irisScale,d.eyeSmile,d.eyeWide,d.brow,d.browAngL,d.browAngR,d.browAngSym,d.eyeCry,d.eyeDizzy,d.eyeSqueeze,d.silly,d.maniac]
            let md = [d.mouthForm,d.mouthCY,d.mouthCAng,d.mouthScale,d.eyeCry], mm = [m.centerX,m.centerY,m.width,m.height,m.openMix,m.wide,m.round,m.narrow,m.openCenterY,m.openHeight]
            let st: [Double] = s.map { s -> [Double] in [s.maniac,s.maniacUpperMouthPulse,s.sillyEyeScale,s.sillyIrisOffsetXL,s.sillyIrisOffsetYL,s.sillyIrisOffsetXR,s.sillyIrisOffsetYR,s.sillyMouthOpen,s.lovestruckHeartScale,s.lovestruckFaceScale,s.lovestruckDroolOffsetY,s.angerMarkScale,s.angerMarkOffsetY,s.angerMarkRotation,s.speechlessSweatScale,s.speechlessSweatOffsetX,s.speechlessSweatOffsetY,s.speechlessSweatRotation] } ?? Array(repeating: 0.0,count: 18)
            let rebound = irisRebound ?? RigIrisReboundFrame()
            let turnAmount = headTurn?.amount ?? 0, nodAmount = headTurn?.nod ?? 0
            guard [e,md,mm,st,[jawDrop,jawOpen,rebound.x,rebound.y,rebound.swell,rebound.highlightX,rebound.highlightY,rebound.highlightScale,turnAmount,nodAmount]].allSatisfy({ $0.allSatisfy(\.isFinite) }) else { throw FigureError.invalid(String(localized: "rigAsset.error.deformationCacheInput", defaultValue: "变形缓存输入不是有限值")) }
            var changes = RigDeformationCache.time
            if e != eye || rebound != self.irisRebound { changes |= RigDeformationCache.eye }
            if md != mouthDriver || mm != mouthMorph { changes |= RigDeformationCache.mouth }
            if jawDrop != self.jawDrop || jawOpen != self.jawOpen { changes |= RigDeformationCache.jaw }
            if st != stylized { changes |= RigDeformationCache.stylized }
            if turnAmount != self.turnAmount || nodAmount != self.nodAmount { changes |= RigDeformationCache.turn }
            let first = !initialized
            eye = e; mouthDriver = md; mouthMorph = mm; stylized = st; self.jawDrop = jawDrop; self.jawOpen = jawOpen; self.irisRebound = rebound; self.turnAmount = turnAmount; self.nodAmount = nodAmount; initialized = true
            return first ? RigDeformationCache.all : changes
        }
    }
}
