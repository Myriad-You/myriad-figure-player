import Foundation

/// poseCorrectionStage.ts: pick and show correction points on the live frame.
public enum RigPoseCorrectionStage {
    /// What the stage reads of a layer. A nil surface takes no corrections.
    public struct Layer: Sendable {
        public var rest, deformed, atlasUvs: [SIMD2<Float>]
        public var indices: [UInt16], layerTransform: [Float]
        public var frameOpacity: Double
        public var surface: RigShellMode?
        public init(rest: [SIMD2<Float>], deformed: [SIMD2<Float>], atlasUvs: [SIMD2<Float>], indices: [UInt16], layerTransform: [Float], frameOpacity: Double, surface: RigShellMode?) {
            self.rest = rest; self.deformed = deformed; self.atlasUvs = atlasUvs; self.indices = indices
            self.layerTransform = layerTransform; self.frameOpacity = frameOpacity; self.surface = surface
        }
    }
    public struct Frame: Codable, Sendable {
        public var bodyPivotX, bodyPivotY, bodyRotationCosine, bodyRotationSine: Double
        public var bodyBendHeight: Double?
        public var bodyLift: RigBodyLift?
        public init(bodyPivotX: Double, bodyPivotY: Double, bodyRotationCosine: Double, bodyRotationSine: Double, bodyBendHeight: Double? = nil, bodyLift: RigBodyLift? = nil) {
            self.bodyPivotX = bodyPivotX; self.bodyPivotY = bodyPivotY; self.bodyRotationCosine = bodyRotationCosine; self.bodyRotationSine = bodyRotationSine
            self.bodyBendHeight = bodyBendHeight; self.bodyLift = bodyLift
        }
    }
    /// A correctable point: its surface and rest place in head radii.
    public struct Pick: Codable, Equatable, Sendable {
        public let surface: RigShellMode
        public let x, y: Double
        public init(surface: RigShellMode, x: Double, y: Double) { self.surface = surface; self.x = x; self.y = y }
    }
    /// A patch's spot without it (`origin`), where it pushes the spot, the share shown, and one head radius.
    public struct Projection: Equatable, Sendable {
        public let origin, pushed: SIMD2<Double>
        public let weight, unitX, unitY: Double
    }
    /// The on-screen rect of the whole character canvas.
    public struct Rect: Equatable, Sendable {
        public let left, top, width, height: Double
        public init(left: Double, top: Double, width: Double, height: Double) { self.left = left; self.top = top; self.width = width; self.height = height }
    }
    /// What the workbench reads of a live player; layers are already those corrections bind to.
    public struct Source: Sendable {
        public let frame: Frame
        public let viewWidth, viewHeight: Double
        public let layers: [Layer]
        public let head: RigShellProfile.Ellipsoid
        public let atlas: RigTouchPicking.Atlas?
        /// The share of a correction's push the shell blend lets through.
        public let gain: Double
        /// The pose corrections are weighed against this driver.
        public let driver: RigPoseCorrection.Driver
        public init(frame: Frame, viewWidth: Double, viewHeight: Double, layers: [Layer], head: RigShellProfile.Ellipsoid, atlas: RigTouchPicking.Atlas?, gain: Double, driver: RigPoseCorrection.Driver) {
            self.frame = frame; self.viewWidth = viewWidth; self.viewHeight = viewHeight; self.layers = layers
            self.head = head; self.atlas = atlas; self.gain = gain; self.driver = driver
        }
    }

    /// Where the vertex shader draws a layer-local point: layer, lean, then lift.
    public static func layerPointInView(_ x: Double, _ y: Double, _ m: [Float], frame: Frame) -> SIMD2<Double> {
        let px = Double(m[0]) * x + Double(m[3]) * y + Double(m[6]), py = Double(m[1]) * x + Double(m[4]) * y + Double(m[7])
        let lean = atan2(frame.bodyRotationSine,frame.bodyRotationCosine)
        let angle = lean * RigBodyPose.share(y: py,pivotY: frame.bodyPivotY,bendHeight: frame.bodyBendHeight ?? 0), c = cos(angle), s = sin(angle)
        let point = SIMD2(frame.bodyPivotX + (px - frame.bodyPivotX) * c - (py - frame.bodyPivotY) * s,frame.bodyPivotY + (px - frame.bodyPivotX) * s + (py - frame.bodyPivotY) * c)
        return frame.bodyLift.map { $0.project(point) } ?? point
    }
    static func barycentric(_ q: SIMD2<Double>, _ p: [SIMD2<Float>], _ a: Int, _ b: Int, _ d: Int) -> SIMD3<Double>? {
        let pa = SIMD2<Double>(p[a]), ab = SIMD2<Double>(p[b]) - pa, ad = SIMD2<Double>(p[d]) - pa
        let area = ab.x * ad.y - ab.y * ad.x
        guard area.isFinite, abs(area) >= 1e-12 else { return nil }
        let qa = q - pa, wb = (qa.x * ad.y - qa.y * ad.x) / area, wd = (ab.x * qa.y - ab.y * qa.x) / area, wa = 1 - wb - wd
        return min(wa,wb,wd) < -1e-7 ? nil : SIMD3(wa,wb,wd)
    }
    private static func triangle(_ layer: Layer, _ i: Int) -> (Int,Int,Int)? {
        let a = Int(layer.indices[i]), b = Int(layer.indices[i + 1]), d = Int(layer.indices[i + 2])
        let n = min(layer.rest.count,layer.deformed.count,layer.atlasUvs.count)
        return a < n && b < n && d < n ? (a,b,d) : nil
    }
    /// The source writes view positions to a Float32Array.
    private static func viewPositions(_ layer: Layer, frame: Frame) -> [SIMD2<Float>] {
        layer.deformed.map { p in let v = layerPointInView(Double(p.x),Double(p.y),layer.layerTransform,frame: frame); return SIMD2(Float(v.x),Float(v.y)) }
    }

    /// The correctable surface under a view point, topmost visible layer first, and the rest point drawn there.
    public static func pick(x: Double, y: Double, layers: [Layer], frame: Frame, head: RigShellProfile.Ellipsoid, atlas: RigTouchPicking.Atlas?) -> Pick? {
        let q = SIMD2(x,y)
        for layer in layers.reversed() {
            guard let surface = layer.surface, layer.frameOpacity >= 0.004, layer.indices.count >= 3 else { continue }
            let view = viewPositions(layer,frame: frame)
            for i in stride(from: layer.indices.count - 3,through: 0,by: -3) {
                guard let (a,b,d) = triangle(layer,i), let w = barycentric(q,view,a,b,d) else { continue }
                let uv = layer.atlasUvs, u = w.x * Double(uv[a].x) + w.y * Double(uv[b].x) + w.z * Double(uv[d].x), v = w.x * Double(uv[a].y) + w.y * Double(uv[b].y) + w.z * Double(uv[d].y)
                // A transparent corner of a mesh is not the surface under the pointer.
                if let atlas, RigTouchPicking.alpha(atlas,u: u,v: v) < 0.25 { break }
                let r = layer.rest, restX = w.x * Double(r[a].x) + w.y * Double(r[b].x) + w.z * Double(r[d].x), restY = w.x * Double(r[a].y) + w.y * Double(r[b].y) + w.z * Double(r[d].y)
                return .init(surface: surface,x: (restX - head.centerX) / head.radiusX,y: (restY - head.centerY) / head.radiusY)
            }
        }
        return nil
    }
    /// The surface's main layer: the one with the most of its mesh.
    static func surfaceLayer(_ layers: [Layer], _ surface: RigShellMode) -> Layer? {
        var best: Layer?
        for layer in layers where layer.surface == surface { if best == nil || layer.rest.count > best!.rest.count { best = layer } }
        return best
    }
    /// A patch's spot on the live mesh with every other correction on, at the share this pose and the shell blend show.
    public static func project(_ correction: RigPoseCorrection, patch: RigPoseCorrection.Patch, layers: [Layer], frame: Frame, head: RigShellProfile.Ellipsoid, driver: RigPoseCorrection.Driver, gain: Double = 1) -> Projection? {
        guard let layer = surfaceLayer(layers,correction.surface), !layer.rest.isEmpty else { return nil }
        let weight = RigPoseCorrection.weight(correction.axes,driver: driver) * gain
        let rx = head.centerX + patch.x * head.radiusX, ry = head.centerY + patch.y * head.radiusY
        let r = layer.rest, p = layer.deformed
        // A vertex as drawn, less this patch's own push at this frame's weight.
        func base(_ i: Int) -> SIMD2<Double> {
            let influence = RigPoseCorrection.influence(hypot(((Double(r[i].x) - head.centerX) / head.radiusX - patch.x) / patch.radiusX,((Double(r[i].y) - head.centerY) / head.radiusY - patch.y) / patch.radiusY))
            return SIMD2(Double(p[i].x) - patch.dx * head.radiusX * influence * weight,Double(p[i].y) - patch.dy * head.radiusY * influence * weight)
        }
        var local: SIMD2<Double>?
        for i in stride(from: 0,to: layer.indices.count - 2,by: 3) {
            guard let (a,b,d) = triangle(layer,i), let w = barycentric(SIMD2(rx,ry),r,a,b,d) else { continue }
            local = base(a) * w.x + base(b) * w.y + base(d) * w.z; break
        }
        if local == nil {
            var nearest = 0, distance = Double.infinity
            for i in r.indices.prefix(p.count) {
                let ex = Double(r[i].x) - rx, ey = Double(r[i].y) - ry, next = ex * ex + ey * ey
                if next < distance { distance = next; nearest = i }
            }
            local = base(nearest) + SIMD2(rx - Double(r[nearest].x),ry - Double(r[nearest].y))
        }
        let m = layer.layerTransform, l = local!
        return .init(origin: layerPointInView(l.x,l.y,m,frame: frame),
                     pushed: layerPointInView(l.x + patch.dx * head.radiusX * weight,l.y + patch.dy * head.radiusY * weight,m,frame: frame),
                     weight: weight,unitX: head.radiusX * hypot(Double(m[0]),Double(m[1])),unitY: head.radiusY * hypot(Double(m[3]),Double(m[4])))
    }
    /// A view-space drag as a patch displacement, in head radii.
    public static func viewDelta(dx: Double, dy: Double, layers: [Layer], surface: RigShellMode, frame: Frame, head: RigShellProfile.Ellipsoid) -> SIMD2<Double> {
        let m = surfaceLayer(layers,surface)?.layerTransform.map(Double.init), lean = atan2(frame.bodyRotationSine,frame.bodyRotationCosine)
        // Undo the lean, then the layer's own linear part.
        let c = cos(-lean), s = sin(-lean), ux = dx * c - dy * s, uy = dx * s + dy * c
        var lx = ux, ly = uy
        if let m {
            let determinant = m[0] * m[4] - m[1] * m[3]
            if determinant.isFinite, abs(determinant) > 1e-12 { lx = (m[4] * ux - m[3] * uy) / determinant; ly = (-m[1] * ux + m[0] * uy) / determinant }
        }
        return SIMD2(lx / head.radiusX,ly / head.radiusY)
    }

    /// touchHitTest.ts touchPointInView: a screen point within the canvas rect, in view pixels.
    public static func pointInView(x: Double, y: Double, bounds: Rect, viewWidth: Double, viewHeight: Double) -> SIMD2<Double>? {
        guard [x,y,bounds.left,bounds.top,bounds.width,bounds.height,viewWidth,viewHeight].allSatisfy(\.isFinite),
              bounds.width > 0, bounds.height > 0, viewWidth > 0, viewHeight > 0 else { return nil }
        let nx = (x - bounds.left) / bounds.width, ny = (y - bounds.top) / bounds.height
        guard nx >= 0, nx < 1, ny >= 0, ny < 1 else { return nil }
        return SIMD2(nx * viewWidth,ny * viewHeight)
    }
    public static func pick(_ source: Source, x: Double, y: Double, canvas: Rect) -> Pick? {
        guard canvas.width > 0, canvas.height > 0, let point = pointInView(x: x,y: y,bounds: canvas,viewWidth: source.viewWidth,viewHeight: source.viewHeight) else { return nil }
        return pick(x: point.x,y: point.y,layers: source.layers,frame: source.frame,head: source.head,atlas: source.atlas)
    }
    /// A patch on screen: its spot without it, where it pushes the spot, and one head radius there.
    public static func project(_ source: Source, correction: RigPoseCorrection, patch: RigPoseCorrection.Patch, canvas: Rect) -> Projection? {
        guard canvas.width > 0, canvas.height > 0,
              let view = project(correction,patch: patch,layers: source.layers,frame: source.frame,head: source.head,driver: source.driver,gain: source.gain) else { return nil }
        let scale = SIMD2(canvas.width / source.viewWidth,canvas.height / source.viewHeight), corner = SIMD2(canvas.left,canvas.top)
        return .init(origin: corner + view.origin * scale,pushed: corner + view.pushed * scale,weight: view.weight,unitX: view.unitX * scale.x,unitY: view.unitY * scale.y)
    }
    public static func delta(_ source: Source, surface: RigShellMode, dx: Double, dy: Double, canvas: Rect) -> SIMD2<Double>? {
        guard canvas.width > 0, canvas.height > 0 else { return nil }
        return viewDelta(dx: dx * source.viewWidth / canvas.width,dy: dy * source.viewHeight / canvas.height,layers: source.layers,surface: surface,frame: source.frame,head: source.head)
    }
}
