import Foundation

/// Per-asset continuousMouthTexture.ts state. Published pixels are value snapshots, safe for queued GPU frames.
struct RigContinuousMouth: Sendable {
    struct Setup: Sendable {
        let layerID, regionWidth, regionHeight: Int
        public let roll: Double, lips: RigSourceLipMouth.Painted?, palette: RigSourceMouthPalette.Palette
        public static func prepare(_ artwork: RigPreparedArtwork) throws -> Self? {
            let d = artwork.document, speaking = ["mouthOpen","mouthWide","mouthRound","mouthNarrow"].map { fade in d.layers.firstIndex { $0.fade == fade } }
            guard let open = speaking[0], !speaking.compactMap({ $0 }).contains(where: { d.layers[$0].synthetic != true }),
                  let closed = d.layers.first(where: { $0.fade == "mouthClose" }) else { return nil }
            let pixels = try artwork.atlas.crop(closed.atlas), a = d.layers[open].atlas
            let w = Int(floor(a.w * Double(artwork.atlas.straight.width) + 0.5)), h = Int(floor(a.h * Double(artwork.atlas.straight.height) + 0.5))
            guard w >= 4, h >= 4 else { return nil }
            let lips = try RigSourceLipMouth.detect(.init(width: pixels.width,height: pixels.height,data: Data(pixels.pixels)))
            let face = RigFaceFrame(face: d.anchors.face,eyeL: d.anchors.eyeL,eyeR: d.anchors.eyeR)
            return .init(layerID: open,regionWidth: w,regionHeight: h,roll: face.roll,lips: lips,palette: RigSourceMouthPalette.sample(Data(pixels.pixels)))
        }
    }
    public let setup: Setup
    private var last: RigContinuousMouthBitmap.Shape?
    private(set) var snapshot: RigMouthTextureSnapshot
    public init(_ setup: Setup) throws {
        self.setup = setup
        let scale = setup.lips == nil ? 2 : 1, w = setup.regionWidth * scale, h = setup.regionHeight * scale
        guard w > 0, h > 0, w <= 8188, h <= 8188, (w + 4) * (h + 4) <= 32 * 1024 * 1024 else { throw FigureError.invalid(String(localized: "rigAsset.error.continuousMouthTexture", defaultValue: "连续嘴形纹理超出限制")) }
        snapshot = .init(layerID: setup.layerID,width: w + 4,height: h + 4,uv: .init(2 / Double(w + 4),2 / Double(h + 4),Double(w) / Double(w + 4),Double(h) / Double(h + 4)),pixels: Data(),revision: 0)
        try paint(.init(wide: 0,round: 0,narrow: 0))
    }
    @discardableResult mutating func paint(_ shape: RigContinuousMouthBitmap.Shape, check: () throws -> Void = { try Task.checkCancellation() }) throws -> Bool {
        if let last, abs(shape.wide - last.wide) < 0.004, abs(shape.round - last.round) < 0.004, abs(shape.narrow - last.narrow) < 0.004 { return false }
        try show(shape,check: check); snapshot.revision &+= 1; return true
    }
    /// The shape it is painted in (a pose's `mouth`).
    var shape: RigContinuousMouthBitmap.Shape { last ?? .init(wide: 0,round: 0,narrow: 0) }
    /// It painted exactly `shape`, this one left as it is: its own picture where it is in that shape already. (Her renderer
    /// tells one picture from another by its pixels.)
    func shown(as shape: RigContinuousMouthBitmap.Shape) throws -> RigMouthTextureSnapshot {
        if let last, last.wide == shape.wide, last.round == shape.round, last.narrow == shape.narrow { return snapshot }
        var shown = self
        try shown.show(shape,check: {}); return shown.snapshot
    }
    private mutating func show(_ shape: RigContinuousMouthBitmap.Shape, check: () throws -> Void) throws {
        let w = snapshot.width - 4, h = snapshot.height - 4
        let painted = [UInt8](try RigContinuousMouthBitmap.paint(shape,width: w,height: h,roll: setup.roll,palette: setup.palette,lips: setup.lips,check: check))
        var upload = [UInt8](repeating: 0,count: snapshot.width * snapshot.height * 4)
        for y in 0..<h {
            try check()
            for x in 0..<w {
                let from = (y * w + x) * 4, to = ((y + 2) * snapshot.width + x + 2) * 4, alpha = Int(painted[from + 3])
                for c in 0..<3 { upload[to + c] = UInt8((Int(painted[from + c]) * alpha + 127) / 255) }
                upload[to + 3] = painted[from + 3]
            }
        }
        snapshot.pixels = Data(upload); last = shape
    }
}

public struct RigMouthTextureSnapshot: Sendable {
    public let layerID, width, height: Int, uv: SIMD4<Double>
    public internal(set) var pixels: Data, revision: UInt64
}
