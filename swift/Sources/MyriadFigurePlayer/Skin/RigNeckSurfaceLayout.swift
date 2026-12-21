import Foundation

/// Reorders only the proven skin overlap and visible ornaments it buried; source order stays intact.
/// Compile once from fresh render sources. Feeding repaired order back can change occlusion evidence.
public struct RigNeckSurfaceLayout: Sendable {
    public let surface: RigNeckSurface.Plan?, drawOrder: [Int]
    public init(original: [RigAccessoryArtwork.Layer], render: [RigAccessoryArtwork.Layer], images drawn: [Int:RigContactRaster], faceBottom: Double, neckBottom: Double) throws {
        guard Set(render.map(\.id)).count == render.count, Set(original.map(\.id)).count == original.count else { throw FigureError.invalid(String(localized: "rigAsset.error.neckLayerDuplicate", defaultValue: "颈部渲染图层身份重复")) }
        // A split figure's top pieces are read as the one surface they draw (docs/format.md §5.14.5), those under her
        // face (RigNeckSurface.bodies): where the neck meets it, and as the body a necklace is lifted over; the pieces it
        // crosses on the way up are read as they are.
        let split = RigNeckSurface.bodies(original).split, surfaceImage = split.flatMap { RigPieces.surfacePixels($0,read: { drawn[$0] }) }
        var surfaced = drawn
        if let split, let surfaceImage { for id in split { surfaced[id] = surfaceImage } }
        let plan = RigNeckSurface.resolve(layers: original,images: surfaced,faceBottom: faceBottom,neckBottom: neckBottom)
        var images = drawn
        if let plan, let surfaceImage, split?.contains(plan.bodyID) == true { images[plan.bodyID] = surfaceImage }
        var ordered = render
        if let plan {
            guard let neckIndex = ordered.firstIndex(where: { $0.id == plan.neckID }), let bodyIndex = ordered.firstIndex(where: { $0.id == plan.bodyID }) else { throw FigureError.invalid(String(localized: "rigAsset.error.neckRepairSurface", defaultValue: "颈部修复所需表面缺失")) }
            let neck = ordered[neckIndex], body = ordered[bodyIndex]
            if neckIndex < bodyIndex { ordered.remove(at: neckIndex); ordered.insert(neck,at: bodyIndex) }
            let recovered = ordered.firstIndex(where: { $0.id == neck.id })!
            let accessories = ordered.enumerated().filter { index, layer in
                index < recovered && layer.source.role == "neckwear" && RigAccessoryArtwork.overlaps(layer.source,neck.source) &&
                Self.canLift(layer,neck: neck,body: body,crossed: Array(ordered[(index + 1)..<recovered]),images: images)
            }.map(\.element)
            let lifted = Set(accessories.map(\.id)); ordered.removeAll { lifted.contains($0.id) }
            ordered.insert(contentsOf: accessories,at: ordered.firstIndex(where: { $0.id == neck.id })! + 1)
        }
        surface = plan; drawOrder = ordered.map(\.id)
    }
    public static func canLift(_ accessory: RigAccessoryArtwork.Layer, neck: RigAccessoryArtwork.Layer, body: RigAccessoryArtwork.Layer, crossed: [RigAccessoryArtwork.Layer], images: [Int:RigContactRaster]) -> Bool {
        guard accessory.source.role == "neckwear", [accessory,neck,body].allSatisfy({ RigNeckSurface.valid($0.source) }),
              let art = images[accessory.id], let neckPixels = images[neck.id], let bodyPixels = images[body.id], [art,neckPixels,bodyPixels].allSatisfy(\.valid) else { return false }
        let obstacles = crossed.filter { ![accessory.id,neck.id,body.id].contains($0.id) && RigAccessoryArtwork.overlaps(accessory.source,$0.source) }
        guard obstacles.allSatisfy({ images[$0.id]?.valid == true && RigNeckSurface.valid($0.source) }) else { return false }
        func alpha(_ image: RigContactRaster, _ layer: RigPlaybackDocument.Layer, _ x: Double, _ y: Double) -> UInt8 {
            RigNeckSurface.pixel(image,layer,x,y).map { image.pixels[$0 + 3] } ?? 0
        }
        var contact = 0.0
        for y in 0..<art.height { for x in 0..<art.width {
            let a = art.pixels[(y * art.width + x) * 4 + 3]; if a < 16 { continue }
            let wx = accessory.source.x + (Double(x) + 0.5) / Double(art.width) * accessory.source.w, wy = accessory.source.y + (Double(y) + 0.5) / Double(art.height) * accessory.source.h
            if obstacles.contains(where: { alpha(images[$0.id]!,$0.source,wx,wy) >= 16 }) { return false }
            if alpha(neckPixels,neck.source,wx,wy) >= 16 && alpha(bodyPixels,body.source,wx,wy) >= 250 { contact += Double(a) / 255 }
        } }
        return contact >= 1
    }
}
