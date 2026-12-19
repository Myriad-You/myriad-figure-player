import Foundation

/// Only restore a proven upper scalp cap; never reorder the whole back-hair layer.
public enum RigCrownOcclusion {
    public struct Band: Codable, Sendable, Equatable { public let start, end: Double }
    public static func derive(face: RigPlaybackDocument.Layer, front: RigPlaybackDocument.Layer, back: RigPlaybackDocument.Layer, eyeTop: Double, facePixels: RigContactRaster?, frontPixels: RigContactRaster?, backPixels: RigContactRaster?) -> Band? {
        let span = eyeTop - face.y
        guard face.role == "face", front.role == "front-hair", back.role == "back-hair", [face,front,back].allSatisfy(RigNeckSurface.valid),
              span.isFinite, span >= face.h * 0.3, span <= face.h * 0.8, front.y <= face.y, back.y <= face.y, back.w >= face.w * 0.8,
              let facePixels, let frontPixels, let backPixels, [facePixels,frontPixels,backPixels].allSatisfy(\.valid) else { return nil }
        func alpha(_ layer: RigPlaybackDocument.Layer, _ image: RigContactRaster, _ x: Double, _ y: Double) -> UInt8 { RigNeckSurface.pixel(image,layer,x,y).map { image.pixels[$0 + 3] } ?? 0 }
        var count = 0, coveredFront = 0, coveredBack = 0
        for row in 0..<12 { for column in 0..<8 {
            let x = face.x + face.w * (0.3 + (Double(column) + 0.5) / 8 * 0.4), y = face.y + span * (Double(row) + 0.5) / 12 * 0.65
            if alpha(face,facePixels,x,y) < 192 { continue }; count += 1
            if alpha(front,frontPixels,x,y) >= 192 { coveredFront += 1 }; if alpha(back,backPixels,x,y) >= 224 { coveredBack += 1 }
        } }
        guard count >= 48, Double(coveredFront) / Double(count) >= 0.9, Double(coveredBack) / Double(count) >= 0.95 else { return nil }
        // An opening anywhere the cap would reach, across the whole face (3b6a77d5e): the forehead the fringe shows at
        // rest (a drawn hairline, gaps between locks at the sides) is the portrait's, and the cap stops above it.
        var start = 0.65, end = 0.85, previousOpening: Double?
        for row in 0..<22 {
            let progress = 0.2 + Double(row) * 0.03, y = face.y + span * progress
            var run = 0, opening = false
            for column in 0..<48 {
                let x = face.x + face.w * (0.05 + (Double(column) + 0.5) / 48 * 0.9)
                run = alpha(face,facePixels,x,y) >= 192 && alpha(front,frontPixels,x,y) < 64 ? run + 1 : 0
                if run >= 3 { opening = true }
            }
            if opening, let previousOpening { end = max(0.2,previousOpening - 0.03); start = max(0,end - 0.2); break }
            previousOpening = opening ? progress : nil
        }
        return .init(start: (face.y + span * start - back.y) / back.h,end: (face.y + span * end - back.y) / back.h)
    }
    public typealias Drawing = (layer: RigPlaybackDocument.Layer, image: RigContactRaster?)
    /// unionDrawing: front hair cut into locks covers the scalp together, as one drawing over their joint
    /// box whose alpha is the highest of theirs.
    public static func union(_ parts: [Drawing]) -> Drawing? {
        let present = parts.filter { $0.image != nil }
        guard !present.isEmpty else { return nil }
        if present.count == 1 { return present[0] }
        let x0 = present.map(\.layer.x).min()!, y0 = present.map(\.layer.y).min()!
        let x1 = present.map { $0.layer.x + $0.layer.w }.max()!, y1 = present.map { $0.layer.y + $0.layer.h }.max()!
        let scale = present.map { Double($0.image!.width) / max(1e-6,$0.layer.w) }.max()!
        let width = max(1,RigHeadTurn.jsRound((x1 - x0) * scale)), height = max(1,RigHeadTurn.jsRound((y1 - y0) * scale))
        var pixels = [UInt8](repeating: 0,count: width * height * 4)
        for row in 0..<height { for column in 0..<width {
            let x = x0 + (Double(column) + 0.5) / scale, y = y0 + (Double(row) + 0.5) / scale
            var alpha: UInt8 = 0
            for part in present { alpha = max(alpha,RigNeckSurface.pixel(part.image!,part.layer,x,y).map { part.image!.pixels[$0 + 3] } ?? 0) }
            pixels[(row * width + column) * 4 + 3] = alpha
        } }
        return (present[0].layer.spanning(x: x0,y: y0,w: x1 - x0,h: y1 - y0),RigContactRaster(width: width,height: height,pixels: pixels))
    }
}
