import Foundation
import Metal

/// Native layered preview with the upstream body bend. Full skeletal deformation, collar/crown occlusion and animation remain pending.
@MainActor public final class RigPreviewRenderer {
    public let device: MTLDevice
    public let document: RigPreviewDocument
    private let queue: MTLCommandQueue
    private let atlas: MTLTexture
    private let normal: MTLRenderPipelineState
    private let maskLeft: MTLRenderPipelineState
    private let maskRight: MTLRenderPipelineState
    private struct Mesh { let vertices: MTLBuffer; let indices: MTLBuffer; let count: Int }
    private let meshes: [Mesh]
    private var mask: MTLTexture?

    public init(asset: RigPreviewAsset, device: MTLDevice) throws {
        self.device = device; document = asset.document
        guard let queue = device.makeCommandQueue() else { throw FigureError.invalid(String(localized: "rigAsset.error.metalQueue", defaultValue: "Metal 命令队列不可用")) }
        self.queue = queue
        let library = try device.makeLibrary(source: Self.shader, options: nil)
        func pipeline(_ channel: MTLColorWriteMask, maskPass: Bool) throws -> MTLRenderPipelineState {
            let d = MTLRenderPipelineDescriptor()
            d.vertexFunction = library.makeFunction(name: "rigVertex")
            d.fragmentFunction = library.makeFunction(name: maskPass ? "rigMask" : "rigFragment")
            let color = d.colorAttachments[0]!
            color.pixelFormat = .bgra8Unorm; color.writeMask = channel; color.isBlendingEnabled = true
            color.sourceRGBBlendFactor = .one; color.destinationRGBBlendFactor = .oneMinusSourceAlpha
            color.sourceAlphaBlendFactor = .one; color.destinationAlphaBlendFactor = .oneMinusSourceAlpha
            return try device.makeRenderPipelineState(descriptor: d)
        }
        normal = try pipeline(.all, maskPass: false)
        maskLeft = try pipeline(.red, maskPass: true); maskRight = try pipeline(.green, maskPass: true)
        let descriptor = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: asset.width, height: asset.height, mipmapped: false)
        descriptor.usage = .shaderRead; descriptor.storageMode = .shared
        guard let texture = device.makeTexture(descriptor: descriptor) else { throw FigureError.invalid(String(localized: "rigAsset.error.atlasTextureAlloc", defaultValue: "无法分配图集纹理")) }
        asset.pixels.withUnsafeBytes { texture.replace(region: MTLRegionMake2D(0, 0, asset.width, asset.height), mipmapLevel: 0, withBytes: $0.baseAddress!, bytesPerRow: asset.width * 4) }
        atlas = texture
        // Uniform baseline grids. Upstream eye/contact-specific extra vertices require the deformation port.
        var totalVertices = 0
        meshes = try asset.document.layers.map { layer in
            let cell: Float = (layer.role == "neck" ? 28 : layer.role == "collar-front" ? 22 : layer.phys == "hair" ? 30 : 42) * max(0.6, Float(asset.document.pixelCanvas.width / 768))
            let cols = max(2, Int((layer.w / cell).rounded())), rows = max(2, Int((layer.h / cell).rounded()))
            totalVertices += (cols + 1) * (rows + 1)
            guard cols <= 128, rows <= 128, totalVertices <= 1_000_000 else { throw FigureError.invalid(String(localized: "rigAsset.error.previewMeshLimit", defaultValue: "预览网格超过资源限制")) }
            var vertices: [SIMD4<Float>] = []; var indices: [UInt16] = []
            for row in 0...rows { for col in 0...cols {
                let u = Float(col) / Float(cols), v = Float(row) / Float(rows)
                vertices.append(SIMD4(layer.x + u * layer.w, layer.y + v * layer.h, layer.atlas.x + u * layer.atlas.w, layer.atlas.y + v * layer.atlas.h))
            } }
            for row in 0..<rows { for col in 0..<cols {
                let a = UInt16(row * (cols + 1) + col), b = a + 1, c = a + UInt16(cols + 1), d = c + 1
                indices.append(contentsOf: [a, b, c, b, d, c])
            } }
            guard let vb = device.makeBuffer(bytes: vertices, length: vertices.count * MemoryLayout<SIMD4<Float>>.stride),
                  let ib = device.makeBuffer(bytes: indices, length: indices.count * MemoryLayout<UInt16>.stride) else { throw FigureError.invalid(String(localized: "rigAsset.error.meshAlloc", defaultValue: "无法分配网格")) }
            return Mesh(vertices: vb, indices: ib, count: indices.count)
        }
    }

    /// Caller owns the target and optional presentation. Both passes share the exact geometry and viewport.
    public func encode(to target: MTLTexture, commandBuffer: MTLCommandBuffer, bodyLean: Double = 0) throws {
        guard bodyLean.isFinite, abs(bodyLean) <= 1, bodyLean == 0 || document.anchors != nil else { throw FigureError.invalid(String(localized: "rigAsset.error.leanAnchors", defaultValue: "倾斜参数无效或资源缺少身体锚点")) }
        guard target.pixelFormat == .bgra8Unorm, target.width > 0, target.height > 0, target.width <= 8192, target.height <= 8192 else { throw FigureError.invalid(String(localized: "rigAsset.error.previewTarget", defaultValue: "预览目标纹理无效")) }
        if mask?.width != target.width || mask?.height != target.height {
            let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: target.width, height: target.height, mipmapped: false)
            d.usage = [.renderTarget, .shaderRead]; d.storageMode = .private
            mask = device.makeTexture(descriptor: d)
        }
        guard let mask else { throw FigureError.invalid(String(localized: "rigAsset.error.eyeMaskAlloc", defaultValue: "无法分配眼部遮罩")) }
        let ratio = min(Double(target.width) / Double(document.pixelCanvas.width), Double(target.height) / Double(document.pixelCanvas.height))
        let w = Double(document.pixelCanvas.width) * ratio, h = Double(document.pixelCanvas.height) * ratio
        let viewport = MTLViewport(originX: (Double(target.width) - w) / 2, originY: (Double(target.height) - h) / 2, width: w, height: h, znear: 0, zfar: 1)
        for maskPass in [true, false] {
            let pass = MTLRenderPassDescriptor()
            pass.colorAttachments[0].texture = maskPass ? mask : target
            pass.colorAttachments[0].loadAction = .clear; pass.colorAttachments[0].storeAction = .store
            pass.colorAttachments[0].clearColor = MTLClearColorMake(0, 0, 0, 0)
            guard let encoder = commandBuffer.makeRenderCommandEncoder(descriptor: pass) else { throw FigureError.invalid(String(localized: "rigAsset.error.metalEncoder", defaultValue: "Metal 编码器不可用")) }
            encoder.setViewport(viewport); encoder.setFragmentTexture(atlas, index: 0)
            if !maskPass { encoder.setFragmentTexture(mask, index: 1) }
            var canvas = SIMD2(Float(document.pixelCanvas.width), Float(document.pixelCanvas.height))
            encoder.setVertexBytes(&canvas, length: MemoryLayout<SIMD2<Float>>.stride, index: 1)
            var bend = SIMD4<Float>(Float(document.anchors?.bodyPivot.x ?? 0), Float(document.anchors?.bodyPivot.y ?? 0), Float(document.anchors?.bendHeight ?? 0), Float(bodyLean * 0.05))
            encoder.setVertexBytes(&bend, length: MemoryLayout<SIMD4<Float>>.stride, index: 2)
            for (index, layer) in document.layers.enumerated() {
                if maskPass {
                    guard layer.isWhite, layer.side != nil, layer.neutralOpacity >= 0.004 || layer.retainedWhite else { continue }
                    encoder.setRenderPipelineState(layer.side == "L" ? maskLeft : maskRight)
                } else {
                    guard layer.neutralOpacity >= 0.004, !layer.isIris || layer.side != nil else { continue }
                    encoder.setRenderPipelineState(normal)
                    var params = SIMD2<Float>(layer.neutralOpacity, layer.isIris ? (layer.side == "L" ? 1 : 2) : 0)
                    encoder.setFragmentBytes(&params, length: MemoryLayout<SIMD2<Float>>.stride, index: 0)
                }
                let mesh = meshes[index]
                encoder.setVertexBuffer(mesh.vertices, offset: 0, index: 0)
                encoder.drawIndexedPrimitives(type: .triangle, indexCount: mesh.count, indexType: .uint16, indexBuffer: mesh.indices, indexBufferOffset: 0)
            }
            encoder.endEncoding()
        }
    }

    public func makeCommandBuffer() throws -> MTLCommandBuffer {
        guard let result = queue.makeCommandBuffer() else { throw FigureError.invalid(String(localized: "rigAsset.error.metalCommandBuffer", defaultValue: "Metal 命令缓冲不可用")) }; return result
    }

    private static let shader = """
    #include <metal_stdlib>
    using namespace metal;
    struct Vertex { float4 position [[position]]; float2 uv; };
    vertex Vertex rigVertex(uint id [[vertex_id]], const device float4 *vertices [[buffer(0)]], constant float2 &canvas [[buffer(1)]], constant float4 &bend [[buffer(2)]]) {
        float4 v = vertices[id];
        float2 offset = v.xy - bend.xy;
        float share = bend.z > 0 ? smoothstep(0.0f, 1.0f, -offset.y / bend.z) : 1;
        float angle = bend.w * share;
        float2 point = bend.xy + float2(offset.x * cos(angle) - offset.y * sin(angle), offset.x * sin(angle) + offset.y * cos(angle));
        return {float4(point.x / canvas.x * 2 - 1, 1 - point.y / canvas.y * 2, 0, 1), v.zw};
    }
    constexpr sampler atlasSampler(coord::normalized, address::clamp_to_edge, filter::linear);
    fragment float4 rigMask(Vertex v [[stage_in]], texture2d<float> atlas [[texture(0)]]) {
        return float4(atlas.sample(atlasSampler, v.uv).a);
    }
    fragment float4 rigFragment(Vertex v [[stage_in]], texture2d<float> atlas [[texture(0)]], texture2d<float, access::read> mask [[texture(1)]], constant float2 &params [[buffer(0)]]) {
        float4 color = atlas.sample(atlasSampler, v.uv);
        float clip = 1;
        if (params.y > 0) { float4 eye = mask.read(uint2(v.position.xy)); clip = params.y == 1 ? eye.r : eye.g; }
        return color * params.x * clip;
    }
    """
}
