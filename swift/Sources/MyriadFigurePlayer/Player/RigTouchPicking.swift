import Foundation

/// touchHitTest.ts / touchVisibility.ts. Pick submitted vertices, alpha and paint order.
public enum RigTouchPicking {
    public struct Mesh: Codable, Sendable {
        public var positions, atlasUvs: [SIMD2<Float>]
        public var indices: [UInt16], transform: [Float]
    }
    public struct Frame: Codable, Sendable {
        public var pivotX, pivotY, cosine, sine, bendHeight: Double
        public var bodyLift: RigBodyLift? = nil
    }
    public struct Atlas: Codable, Sendable {
        public var alpha: [UInt8], width, height: Int
    }
    public struct Fade: Codable, Sendable {
        public var start, end: Double
        public var contour: RigNeckSurface.Contour?
    }
    /// The layers it shows only where one of them lies, and those it does not where one does.
    public struct Clip: Codable, Sendable {
        public var inside: [Int]?
        public var outside: [Int]
    }
    public struct Crown: Codable, Sendable { public var layerIndex: Int, start, end: Double }
    public struct Layer: Codable, Sendable {
        public var role, kind: String, side: String?
        public var atlas: RigCollarMotion.AtlasRect
        public var opacity: Double, retainWhenHidden: Bool, cryDirection: Double
        public var fade: Fade?, crowns: [Crown]?
        public var mesh: Mesh?
        /// What it is cut to (docs/format.md §5.15.2).
        public var clip: Clip? = nil
    }
    public struct MeshHit: Codable, Sendable { public var triangle: Int, u, v: Double }
    public struct Hit: Codable, Sendable { public var triangle: Int, u, v: Double, layerIndex: Int, region: TouchRegion? }
    public static func meshHit(x: Double, y: Double, mesh: Mesh, frame: Frame) -> MeshHit? {
        guard x.isFinite, y.isFinite, mesh.transform.count == 9 else { return nil }
        if let lift = frame.bodyLift, lift.amount != 0 || (lift.pitch ?? 0) != 0 {
            var transformed = mesh
            let m = mesh.transform.map(Double.init), lean = atan2(frame.sine,frame.cosine)
            transformed.positions = mesh.positions.map { vertex in
                let x = Double(vertex.x), y = Double(vertex.y), px = m[0] * x + m[3] * y + m[6], py = m[1] * x + m[4] * y + m[7]
                let angle = lean * RigBodyPose.share(y: py,pivotY: frame.pivotY,bendHeight: frame.bendHeight), c = cos(angle), s = sin(angle)
                let p = lift.project(.init(frame.pivotX + (px - frame.pivotX) * c - (py - frame.pivotY) * s,frame.pivotY + (px - frame.pivotX) * s + (py - frame.pivotY) * c))
                return .init(Float(p.x),Float(p.y))
            }
            transformed.transform = [1,0,0,0,1,0,0,0,1]
            return meshHit(x: x,y: y,mesh: transformed,frame: .init(pivotX: 0,pivotY: 0,cosine: 1,sine: 0,bendHeight: 0))
        }
        let norm = frame.cosine * frame.cosine + frame.sine * frame.sine
        guard norm.isFinite, norm >= 1e-12 else { return nil }
        let dx = x - frame.pivotX, dy = y - frame.pivotY, lean = atan2(frame.sine, frame.cosine)
        var bx = x, by = y
        for _ in 0..<(frame.bendHeight > 0 ? 4 : 1) {
            let angle = lean * RigBodyPose.share(y: by, pivotY: frame.pivotY, bendHeight: frame.bendHeight)
            bx = cos(angle) * dx + sin(angle) * dy + frame.pivotX
            by = -sin(angle) * dx + cos(angle) * dy + frame.pivotY
        }
        let m = mesh.transform.map(Double.init), determinant = m[0] * m[4] - m[1] * m[3]
        guard determinant.isFinite, abs(determinant) >= 1e-12 else { return nil }
        let lx = bx - m[6], ly = by - m[7], qx = (m[4] * lx - m[3] * ly) / determinant, qy = (-m[1] * lx + m[0] * ly) / determinant
        guard mesh.indices.count >= 3 else { return nil }
        for offset in stride(from: mesh.indices.count - 3, through: 0, by: -3) {
            let a = Int(mesh.indices[offset]), b = Int(mesh.indices[offset + 1]), d = Int(mesh.indices[offset + 2])
            guard [a,b,d].allSatisfy({ $0 < mesh.positions.count && $0 < mesh.atlasUvs.count }) else { continue }
            let pa = SIMD2<Double>(mesh.positions[a]), pb = SIMD2<Double>(mesh.positions[b]), pd = SIMD2<Double>(mesh.positions[d])
            let ab = pb - pa, ad = pd - pa, area = ab.x * ad.y - ab.y * ad.x
            guard area.isFinite, abs(area) >= 1e-12 else { continue }
            let q = SIMD2(qx, qy) - pa, wb = (q.x * ad.y - q.y * ad.x) / area, wd = (ab.x * q.y - ab.y * q.x) / area, wa = 1 - wb - wd
            guard [wa,wb,wd].allSatisfy(\.isFinite), min(wa,wb,wd) >= -1e-7 else { continue }
            let uv = SIMD2<Double>(mesh.atlasUvs[a]) * wa + SIMD2<Double>(mesh.atlasUvs[b]) * wb + SIMD2<Double>(mesh.atlasUvs[d]) * wd
            if uv.x.isFinite, uv.y.isFinite { return .init(triangle: offset / 3, u: uv.x, v: uv.y) }
        }
        return nil
    }
    public static func alpha(_ atlas: Atlas, u: Double, v: Double) -> Double {
        guard atlas.width > 0, atlas.height > 0, atlas.width <= atlas.alpha.count / atlas.height,
              atlas.alpha.count == atlas.width * atlas.height, u.isFinite, v.isFinite, (0...1).contains(u), (0...1).contains(v) else { return 0 }
        let x = u * Double(atlas.width) - 0.5, y = v * Double(atlas.height) - 0.5, x0 = Int(floor(x)), y0 = Int(floor(y)), fx = x - floor(x), fy = y - floor(y)
        func at(_ x: Int, _ y: Int) -> Double { Double(atlas.alpha[max(0,min(atlas.height - 1,y)) * atlas.width + max(0,min(atlas.width - 1,x))]) / 255 }
        return (at(x0,y0) * (1 - fx) + at(x0 + 1,y0) * fx) * (1 - fy) + (at(x0,y0 + 1) * (1 - fx) + at(x0 + 1,y0 + 1) * fx) * fy
    }
    public static func region(role: String) -> TouchRegion? {
        if ["front-hair","back-hair"].contains(role) { return .hair }
        if ["headwear","earwear","eyewear","neckwear","handwear"].contains(role) { return .accessory }
        if ["face","eyewhite","iris","eyelash","eyelash-l","eyelash-r","eyebrow","eyebrow-l","eyebrow-r","ears","ears-l","ears-r","mouth","eye-close","eye-close2"].contains(role) { return .face }
        if ["neck","topwear","bottomwear","collar-front","collar-back"].contains(role) { return .body }; return nil
    }
    /// `order`: `layers` as they lie over one another, when not as they come.
    public static func visibleHit(x: Double, y: Double, layers: [Layer], atlas: Atlas, frame: Frame, order: [Int]? = nil) -> Hit? {
        func hit(_ layer: Layer) -> MeshHit? { layer.mesh.flatMap { meshHit(x: x,y: y,mesh: $0,frame: frame) } }
        func alphaAt(_ h: MeshHit) -> Double { alpha(atlas,u: h.u,v: h.v) }
        func eyeVisible(_ side: String?) -> Bool {
            guard side == "L" || side == "R" else { return false }
            return layers.contains { layer in
                guard layer.kind == "eyewhite", layer.side == side, !(layer.opacity < 0.004 && !layer.retainWhenHidden), let h = hit(layer) else { return false }
                return alphaAt(h) >= 0.25
            }
        }
        func touches(_ among: [Int]) -> Bool { among.contains { i in hit(layers[i]).map { alphaAt($0) >= 0.5 } ?? false } }
        // What it is cut to does not lie there, or what it is cut out of does.
        func cutAway(_ layer: Layer) -> Bool { layer.clip.map { clip in clip.inside.map { !touches($0) } ?? false || touches(clip.outside) } ?? false }
        for index in (order ?? Array(layers.indices)).reversed() {
            let l = layers[index]
            guard l.opacity.isFinite, l.opacity >= 0.004, l.cryDirection == 0, let h = hit(l) else { continue }
            if l.kind == "iris", !eyeVisible(l.side) { continue }
            if let crowns = l.crowns, alphaAt(h) >= 0.25 {
                for crown in crowns.reversed() where layers.indices.contains(crown.layerIndex) {
                    let hair = layers[crown.layerIndex]
                    guard hair.opacity.isFinite, hair.opacity >= 0.004, !cutAway(hair), let hh = hit(hair), hair.atlas.h > 0 else { continue }
                    let localY = (hh.v - hair.atlas.y) / hair.atlas.h
                    let t = crown.end > crown.start ? max(0,min(1,(localY - crown.start) / (crown.end - crown.start))) : 0
                    if alphaAt(hh) * hair.opacity * (1 - t * t * (3 - 2 * t)) >= 0.1 { return .init(triangle: hh.triangle,u: hh.u,v: hh.v,layerIndex: crown.layerIndex,region: region(role: hair.role)) }
                }
            }
            if cutAway(l) { continue }
            if alphaAt(h) * l.opacity * neckOpacity(l,hit: h) < 0.1 { continue }
            return .init(triangle: h.triangle,u: h.u,v: h.v,layerIndex: index,region: region(role: l.role))
        }
        return nil
    }
    private static func neckOpacity(_ layer: Layer, hit: MeshHit) -> Double {
        guard let fade = layer.fade, fade.end > fade.start else { return 1 }
        let r = layer.atlas; guard r.w > 0, r.h > 0 else { return 0 }
        let x = (hit.u - r.x) / r.w, y = (hit.v - r.y) / r.h
        var start = fade.start, end = fade.end
        if let c = fade.contour, c.right > c.left, c.bands.count >= 4, c.bands.count % 2 == 0 {
            let columns = c.bands.count / 2, column = max(0,min(1,(x - c.left) / (c.right - c.left))) * Double(columns - 1)
            let left = min(Int(floor(column)),columns - 2), weight = column - Double(left)
            start = Double(c.bands[left * 2]) * (1 - weight) + Double(c.bands[left * 2 + 2]) * weight
            end = Double(c.bands[left * 2 + 1]) * (1 - weight) + Double(c.bands[left * 2 + 3]) * weight
        }
        if end <= start { return y < start ? 1 : 0 }
        let t = max(0,min(1,(y - start) / (end - start))); return 1 - t * t * (3 - 2 * t)
    }
    /// A point in a view of `bounds` (drawn `scale` pixels to the point) on the canvas, where the Metal scene
    /// draws it (`RigSceneRenderer.fit` on the view's drawable): a drawable the canvas fills is filled to its
    /// edges, any other is fitted whole and centred, its margin not part of the canvas.
    public static func aspectFitPoint(_ point: SIMD2<Double>, bounds: SIMD2<Double>, canvas: SIMD2<Double>, scale: Double = 1) -> SIMD2<Double>? {
        guard [point.x,point.y,bounds.x,bounds.y,canvas.x,canvas.y,scale].allSatisfy(\.isFinite), min(bounds.x,bounds.y,canvas.x,canvas.y,scale) > 0 else { return nil }
        let size = (bounds * scale).rounded(.toNearestOrAwayFromZero), v = RigSceneRenderer.fit(width: Int(size.x),height: Int(size.y),canvasWidth: canvas.x,canvasHeight: canvas.y)
        let pixel = point * scale
        let p = SIMD2((pixel.x - v.originX) / v.width * canvas.x,(pixel.y - v.originY) / v.height * canvas.y)
        return p.x >= 0 && p.y >= 0 && p.x < canvas.x && p.y < canvas.y ? p : nil
    }
}

/// The same geometry and original atlas as the Metal scene, sampled only on contact.
public struct RigSceneTouchSurface: Sendable {
    public let geometry: RigSceneGeometry, atlas: RigTouchPicking.Atlas
    /// What her package's switches move and its clips cut, by where its layers are in `geometry`.
    private let drawing: RigDrawing.Bound?
    public init(geometry: RigSceneGeometry) {
        self.geometry = geometry
        drawing = geometry.artwork.document.drawing?.bound(to: geometry.layers.enumerated().map { ($0.offset,$0.element.entry.source.packageName) })
        let image = geometry.artwork.atlas.straight
        atlas = .init(alpha: stride(from: 3,to: image.pixels.count,by: 4).map { image.pixels[$0] },width: image.width,height: image.height)
    }
    public func layers(_ frame: RigSceneMotion.Frame) -> [RigTouchPicking.Layer]? {
        guard frame.layers.map(\.id) == geometry.layers.map(\.id) else { return nil }
        return geometry.layers.indices.map { i in
            let g = geometry.layers[i], f = frame.layers[i]
            let s = g.entry.source, collar = s.renderKind == .neck ? frame.collar : nil
            let fade = geometry.artwork.neckLayout.surface.flatMap { $0.neckID == g.id ? RigTouchPicking.Fade(start: $0.fadeStart,end: $0.fadeEnd,contour: $0.contour) : nil }
            let crowns = geometry.crowns[g.id].flatMap { c in geometry.layers.firstIndex { $0.id == c.hostID }.map { [RigTouchPicking.Crown(layerIndex: $0,start: c.band.start,end: c.band.end)] } }
            return .init(role: s.role,kind: s.renderKind.rawValue,side: s.side,atlas: s.atlas,opacity: f.opacity,retainWhenHidden: s.name.hasPrefix("eyewhite"),cryDirection: s.fade == "eyeCry" ? 1 : 0,fade: fade,crowns: crowns,
                         mesh: .init(positions: collar?.deformed ?? f.positions,atlasUvs: collar?.atlasUVs ?? g.atlasUvs,indices: collar?.indices ?? g.indices,transform: f.transform),
                         clip: drawing.flatMap { d in d.clipOf[i].map { RigTouchPicking.Clip(inside: d.clips[$0].inside?.sorted(),outside: d.clips[$0].outside.sorted()) } })
        }
    }
    public func hit(_ point: SIMD2<Double>, frame: RigSceneMotion.Frame) -> RigTouchPicking.Hit? {
        // Only on her canvas (touchPointInView).
        let canvas = geometry.artwork.document.pixelCanvas
        guard point.x >= 0, point.y >= 0, point.x < canvas.width, point.y < canvas.height, var layers = layers(frame) else { return nil }
        // In her own order, not her legs' as they pass (`touchLayers`), but for what her package's switches have moved: part
        // way, where most of it is (`drawnTouchLayers`).
        let order = drawing?.stack(Array(layers.indices),shares: frame.switched.map { ($0 + 0.5).rounded(.down) }).map(\.id)
        let arms = Arm3D.touched(frame.arms, at: .init(point.x, point.y)), body = RigTouchPicking.Frame(pivotX: frame.bodyPivot.x,pivotY: frame.bodyPivot.y,cosine: cos(frame.bodyRoll),sine: sin(frame.bodyRoll),bendHeight: frame.bodyBendHeight,bodyLift: frame.bodyLift)
        for (on, over) in arms.up {
            for ids in over where !ids.isEmpty {
                // (The rest as if hidden, not left out: a layer names others by their places.)
                var among = layers
                for (i, layer) in geometry.layers.enumerated() where !ids.contains(layer.id) { among[i].opacity = 0 }
                if let hit = RigTouchPicking.visibleHit(x: point.x,y: point.y,layers: among,atlas: atlas,frame: body,order: order) { return hit }
            }
            // (An arm in the round has no place on the atlas to tell.)
            if let on, let layer = geometry.layers.firstIndex(where: { $0.id == on }) { return .init(triangle: 0,u: 0,v: 0,layerIndex: layer,region: RigTouchPicking.region(role: layers[layer].role)) }
        }
        for (i, layer) in geometry.layers.enumerated() { if let opacity = arms.opacity[layer.id] { layers[i].opacity = opacity } }
        return RigTouchPicking.visibleHit(x: point.x,y: point.y,layers: layers,atlas: atlas,frame: body,order: order)
    }
}
