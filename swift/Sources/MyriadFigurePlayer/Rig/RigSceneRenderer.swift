import Foundation
import Metal

/// Native renderer.ts/WebGL material semantics over the actual compiled CPU scene.
@MainActor public final class RigSceneRenderer {
    public let device: MTLDevice, geometry: RigSceneGeometry
    private let queue: MTLCommandQueue, atlas: MTLTexture, sampler: MTLSamplerState, mouthSampler: MTLSamplerState
    private let paint, invisible, whiteL, whiteR, faceSkin, sticker: MTLRenderPipelineState
    private let stickerInk: SIMD4<Float>
    private let noStencil, writeStencil, readStencil: MTLDepthStencilState
    private struct Mesh { let indices: MTLBuffer, count: Int, uvs: [SIMD2<Float>] }
    private let meshes: [Int:Mesh], collarMesh: Mesh?
    /// createCutTexture (partSplit.ts, 340aaf38e): a cut piece's own pixels, premultiplied, drawn whole (uv 0,0,1,1).
    private let cutTextures: [Int:MTLTexture]
    private var mask: MTLTexture?, stencil: MTLTexture?
    private var mouthCache: (snapshot: RigMouthTextureSnapshot, texture: MTLTexture, command: MTLCommandBuffer)?
    public private(set) var lastWork: RigPerformanceSample?

    public init(bindings: RigSceneBindings, device: MTLDevice) throws {
        self.device = device; geometry = bindings.geometry
        guard let queue = device.makeCommandQueue() else { throw FigureError.invalid(String(localized: "rigAsset.error.metalQueue", defaultValue: "Metal 命令队列不可用")) }; self.queue = queue
        let library = try device.makeLibrary(source: RigMetalShaders.source,options: nil)
        func pipeline(_ channels: MTLColorWriteMask, stencil: Bool, sticker: Bool = false) throws -> MTLRenderPipelineState {
            let p = MTLRenderPipelineDescriptor(); p.vertexFunction = library.makeFunction(name: sticker ? "stickerVertex" : "sceneVertex"); p.fragmentFunction = library.makeFunction(name: sticker ? "stickerFragment" : "sceneFragment")
            p.stencilAttachmentPixelFormat = stencil ? .stencil8 : .invalid
            let c = p.colorAttachments[0]!; c.pixelFormat = .bgra8Unorm; c.writeMask = channels; c.isBlendingEnabled = true
            c.sourceRGBBlendFactor = .one; c.sourceAlphaBlendFactor = .one; c.destinationRGBBlendFactor = .oneMinusSourceAlpha; c.destinationAlphaBlendFactor = .oneMinusSourceAlpha
            return try device.makeRenderPipelineState(descriptor: p)
        }
        paint = try pipeline(.all,stencil: true); invisible = try pipeline([],stencil: true)
        whiteL = try pipeline(.red,stencil: false); whiteR = try pipeline(.green,stencil: false); faceSkin = try pipeline(.blue,stencil: false)
        sticker = try pipeline(.all,stencil: true,sticker: true)
        let line = try bindings.geometry.artwork.document.layers.first { $0.role == "eyelash" }.map { try bindings.geometry.artwork.atlas.crop($0.atlas) }
        let ink = RigSourceEyeBitmap.tint(line.map { Data($0.pixels) })
        stickerInk = .init(Float(ink.red / 255),Float(ink.green / 255),Float(ink.blue / 255),0)
        func state(_ mode: Int) throws -> MTLDepthStencilState {
            let d = MTLDepthStencilDescriptor(), s = MTLStencilDescriptor()
            s.stencilCompareFunction = mode == 2 ? .equal : .always; s.depthStencilPassOperation = mode == 1 ? .replace : .keep
            s.readMask = 255; s.writeMask = mode == 1 ? 255 : 0; d.frontFaceStencil = s; d.backFaceStencil = s
            guard let result = device.makeDepthStencilState(descriptor: d) else { throw FigureError.invalid(String(localized: "rigAsset.error.occlusionStateAlloc", defaultValue: "无法分配遮挡状态")) }; return result
        }
        noStencil = try state(0); writeStencil = try state(1); readStencil = try state(2)
        let art = geometry.artwork.atlas, width = art.straight.width, height = art.straight.height
        let td = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm,width: width,height: height,mipmapped: true)
        td.mipmapLevelCount = min(3,Int(floor(log2(Double(max(width,height))))) + 1); td.usage = [.shaderRead]; td.storageMode = .shared
        guard let texture = device.makeTexture(descriptor: td) else { throw FigureError.invalid(String(localized: "rigAsset.error.atlasAlloc", defaultValue: "无法分配图集")) }
        let data = try art.textureData(patches: bindings.texturePatches)
        data.withUnsafeBytes { texture.replace(region: MTLRegionMake2D(0,0,width,height),mipmapLevel: 0,withBytes: $0.baseAddress!,bytesPerRow: width * 4) }; atlas = texture
        if td.mipmapLevelCount > 1 {
            guard let command = queue.makeCommandBuffer(), let blit = command.makeBlitCommandEncoder() else { throw FigureError.invalid(String(localized: "rigAsset.error.atlasMipmaps", defaultValue: "无法生成图集层级")) }
            blit.generateMipmaps(for: texture); blit.endEncoding(); command.commit(); command.waitUntilCompleted()
            guard command.status == .completed else { throw FigureError.invalid(String(localized: "rigAsset.error.atlasMipmaps", defaultValue: "无法生成图集层级")) }
        }
        let sd = MTLSamplerDescriptor(); sd.minFilter = .linear; sd.magFilter = .linear; sd.mipFilter = .linear
        sd.sAddressMode = .clampToEdge; sd.tAddressMode = .clampToEdge; sd.lodMaxClamp = Float(RigAtlasPixels.maxLod(gutter: 8))
        guard let sampler = device.makeSamplerState(descriptor: sd) else { throw FigureError.invalid(String(localized: "rigAsset.error.atlasSamplerAlloc", defaultValue: "无法分配图集采样器")) }; self.sampler = sampler
        sd.lodMaxClamp = .greatestFiniteMagnitude
        guard let mouthSampler = device.makeSamplerState(descriptor: sd) else { throw FigureError.invalid(String(localized: "rigAsset.error.mouthSamplerAlloc", defaultValue: "无法分配嘴形采样器")) }; self.mouthSampler = mouthSampler
        func mesh(_ indices: [UInt16], _ uvs: [SIMD2<Float>]) throws -> Mesh {
            guard !indices.isEmpty, let buffer = device.makeBuffer(bytes: indices,length: indices.count * 2) else { throw FigureError.invalid(String(localized: "rigAsset.error.sceneMeshAlloc", defaultValue: "无法分配场景网格")) }
            return .init(indices: buffer,count: indices.count,uvs: uvs)
        }
        meshes = try Dictionary(uniqueKeysWithValues: geometry.layers.map { ($0.id,try mesh($0.indices,$0.atlasUvs)) })
        collarMesh = try geometry.collar.map { try mesh($0.mesh.indices,$0.mesh.atlasUVs) }
        var cuts = [Int:MTLTexture]()
        for (id,image) in geometry.artwork.plan.cutPixels where image.valid {
            let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm,width: image.width,height: image.height,mipmapped: false)
            d.usage = [.shaderRead]; d.storageMode = .shared
            guard let texture = device.makeTexture(descriptor: d) else { throw FigureError.invalid(String(localized: "rigAsset.error.pendantTextureAlloc", defaultValue: "无法分配挂件纹理")) }
            let data = RigAtlasPixels.premultiply(image.pixels)
            data.withUnsafeBytes { texture.replace(region: MTLRegionMake2D(0,0,image.width,image.height),mipmapLevel: 0,withBytes: $0.baseAddress!,bytesPerRow: image.width * 4) }
            cuts[id] = texture
        }
        cutTextures = cuts
    }
    public func makeCommandBuffer() throws -> MTLCommandBuffer {
        guard let command = queue.makeCommandBuffer() else { throw FigureError.invalid(String(localized: "rigAsset.error.metalCommandBuffer", defaultValue: "Metal 命令缓冲不可用")) }; return command
    }
    /// Every submission retains an immutable vertex snapshot. Dropped CPU frames cannot lose an upload.
    public func encode(_ frame: RigSceneMotion.Frame, to target: MTLTexture, commandBuffer: MTLCommandBuffer, measure: Bool = false, now: () -> Double = { ProcessInfo.processInfo.systemUptime * 1000 }) throws {
        lastWork = nil
        var work = RigPerformanceSample()
        let started = measure ? now() : 0
        guard target.pixelFormat == .bgra8Unorm, target.width > 0, target.height > 0, target.width <= 8192, target.height <= 8192,
              frame.layers.map(\.id) == geometry.layers.map(\.id), (frame.collar != nil) == (collarMesh != nil) else { throw FigureError.invalid(String(localized: "rigAsset.error.sceneFrameTarget", defaultValue: "场景帧或目标纹理不匹配")) }
        if mask?.width != target.width || mask?.height != target.height {
            let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm,width: target.width,height: target.height,mipmapped: false)
            d.storageMode = .private; d.usage = [.shaderRead,.renderTarget]; mask = device.makeTexture(descriptor: d)
            d.pixelFormat = .stencil8; d.usage = .renderTarget; stencil = device.makeTexture(descriptor: d)
        }
        guard let mask, let stencil else { throw FigureError.invalid(String(localized: "rigAsset.error.sceneMaskAlloc", defaultValue: "无法分配场景遮罩")) }
        let uploadStarted = measure ? now() : 0
        var mouthTexture: MTLTexture?
        if let snapshot = frame.mouthTexture {
            guard snapshot.width > 0, snapshot.height > 0, snapshot.width <= 8192, snapshot.height <= 8192,
                  snapshot.pixels.count == snapshot.width * snapshot.height * 4 else { throw FigureError.invalid(String(localized: "rigAsset.error.mouthTexture", defaultValue: "嘴形纹理无效")) }
            if let cached = mouthCache, cached.command.status == .completed, cached.snapshot.width == snapshot.width, cached.snapshot.height == snapshot.height,
               cached.snapshot.revision == snapshot.revision, cached.snapshot.pixels == snapshot.pixels { mouthTexture = cached.texture }
            else {
                let descriptor = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm,width: snapshot.width,height: snapshot.height,mipmapped: true)
                descriptor.storageMode = .shared; descriptor.usage = .shaderRead
                guard let texture = device.makeTexture(descriptor: descriptor), let blit = commandBuffer.makeBlitCommandEncoder() else { throw FigureError.invalid(String(localized: "rigAsset.error.mouthTextureUpload", defaultValue: "无法上传嘴形纹理")) }
                snapshot.pixels.withUnsafeBytes { texture.replace(region: MTLRegionMake2D(0,0,snapshot.width,snapshot.height),mipmapLevel: 0,withBytes: $0.baseAddress!,bytesPerRow: snapshot.width * 4) }
                blit.generateMipmaps(for: texture); blit.endEncoding()
                mouthTexture = texture; mouthCache = (snapshot,texture,commandBuffer)
            }
        }
        var packed = [SIMD4<Float>](), offsets = [Int:Int]()
        func append(_ positions: [SIMD2<Float>], _ mesh: Mesh) throws -> Int {
            guard positions.count == mesh.uvs.count, positions.allSatisfy({ $0.x.isFinite && $0.y.isFinite }) else { throw FigureError.invalid(String(localized: "rigAsset.error.sceneVertices", defaultValue: "场景顶点无效")) }
            let offset = packed.count * MemoryLayout<SIMD4<Float>>.stride
            packed.append(contentsOf: zip(positions,mesh.uvs).map { SIMD4($0.0.x,$0.0.y,$0.1.x,$0.1.y) }); return offset
        }
        for l in frame.layers { offsets[l.id] = try append(l.positions,meshes[l.id]!) }
        let collarOffset = try frame.collar.flatMap { c in try collarMesh.map { try append(c.deformed,$0) } }
        guard let vertices = device.makeBuffer(bytes: packed,length: packed.count * MemoryLayout<SIMD4<Float>>.stride) else { throw FigureError.invalid(String(localized: "rigAsset.error.sceneVerticesUpload", defaultValue: "无法上传场景顶点")) }
        if measure { work.uploadedBytes = Double(packed.count * MemoryLayout<SIMD4<Float>>.stride); work.uploadSubmitMs = now() - uploadStarted }
        let canvas = geometry.artwork.document.pixelCanvas, ratio = min(Double(target.width) / canvas.width,Double(target.height) / canvas.height)
        let viewport = MTLViewport(originX: (Double(target.width) - canvas.width * ratio) / 2,originY: (Double(target.height) - canvas.height * ratio) / 2,width: canvas.width * ratio,height: canvas.height * ratio,znear: 0,zfar: 1)
        let states = Dictionary(uniqueKeysWithValues: frame.layers.map { ($0.id,$0) })
        func begin(maskPass: Bool, clear: Bool) throws -> MTLRenderCommandEncoder {
            let p = MTLRenderPassDescriptor(); p.colorAttachments[0].texture = maskPass ? mask : target
            p.colorAttachments[0].loadAction = clear ? .clear : .load; p.colorAttachments[0].storeAction = .store; p.colorAttachments[0].clearColor = MTLClearColorMake(0,0,0,0)
            if !maskPass { p.stencilAttachment.texture = stencil; p.stencilAttachment.loadAction = .clear; p.stencilAttachment.storeAction = .dontCare; p.stencilAttachment.clearStencil = 0 }
            guard let e = commandBuffer.makeRenderCommandEncoder(descriptor: p) else { throw FigureError.invalid(String(localized: "rigAsset.error.metalSceneEncoder", defaultValue: "Metal 场景编码器不可用")) }
            e.setViewport(viewport); e.setFragmentTexture(atlas,index: 0); e.setFragmentTexture(maskPass ? atlas : mask,index: 1); e.setFragmentSamplerState(sampler,index: 0)
            return e
        }
        func draw(_ e: MTLRenderCommandEncoder, _ g: RigSceneGeometry.Layer, maskPass: Bool = false, aperture: Bool = false, cut: Float = 0, crown: SIMD2<Float> = .zero, opacity: Float? = nil, faceSkin: Bool = false) {
            let s = g.entry.source, state = states[g.id]!, m = state.transform
            var v: [Float] = [m[0],m[1],m[2],0,m[3],m[4],m[5],0,m[6],m[7],m[8],0,Float(canvas.width),Float(canvas.height),0,0,Float(frame.bodyPivot.x),Float(frame.bodyPivot.y),Float(frame.bodyRoll),Float(frame.bodyBendHeight)]
            let lift = frame.bodyLift, pitch = lift?.pitchCoefficients ?? .zero
            v.append(contentsOf: [Float(lift?.centerX ?? 0),Float(lift?.upperY ?? 0),Float(lift?.lowerY ?? 1),Float(lift?.amount ?? 0),Float(pitch.x),Float(pitch.y),Float(pitch.z),0])
            let fade = geometry.artwork.neckLayout.surface.flatMap { $0.neckID == g.id ? $0 : nil }
            let direction = s.fade == "eyeCry" ? (s.side == "L" ? -1.0 : 1.0) : 0
            // Its own place draws what is left of it once its share seen from behind the face is drawn there (52c0b0c7b).
            var f: [Float] = [opacity ?? Float(state.opacity * (1 - state.behindFace)),cut,Float(frame.presentation.frame.mouth.time),aperture ? 0 : Float(direction * frame.presentation.frame.mouth.expression.eyeCry),Float(s.atlas.x),Float(s.atlas.y),Float(s.atlas.w),Float(s.atlas.h),Float(fade?.fadeStart ?? 0),Float(fade?.fadeEnd ?? 0),Float(fade?.contour.left ?? 0),Float(fade?.contour.right ?? 0),crown.x,crown.y,faceSkin ? 3 : !maskPass && s.renderKind == .iris ? (s.side == "L" ? 1 : 2) : 0,maskPass ? 1 : 0]
            let own = !maskPass && frame.mouthTexture?.layerID == g.id ? frame.mouthTexture : nil
            let cutTexture = maskPass || own != nil || s.renderKind == .iris ? nil : cutTextures[g.id]
            let uv = own?.uv ?? (cutTexture == nil ? .zero : SIMD4(0,0,1,1))
            f.append(contentsOf: [Float(uv.x),Float(uv.y),Float(uv.z),Float(uv.w)])
            // bindLayerUniforms: the keyed multiply colour, white without one.
            f.append(contentsOf: [state.multiply.x,state.multiply.y,state.multiply.z,1])
            e.setFragmentTexture(cutTexture ?? (own == nil ? atlas : mouthTexture),index: 0)
            e.setFragmentSamplerState(own == nil && cutTexture == nil ? sampler : mouthSampler,index: 0)
            f.append(contentsOf: fade?.contour.bands ?? Array(repeating: 0,count: 32))
            e.setVertexBytes(&v,length: v.count * 4,index: 1); e.setFragmentBytes(&f,length: f.count * 4,index: 0)
            let mesh = aperture ? collarMesh! : meshes[g.id]!, offset = aperture ? collarOffset! : offsets[g.id]!
            e.setVertexBuffer(vertices,offset: offset,index: 0)
            e.drawIndexedPrimitives(type: .triangle,indexCount: mesh.count,indexType: .uint16,indexBuffer: mesh.indices,indexBufferOffset: 0)
            if measure { work.drawCalls += 1 }
        }
        // A standing figure's freer leg over the other (frame.order, legOrder.ts).
        let byID = Dictionary(uniqueKeysWithValues: geometry.layers.map { ($0.id,$0) })
        let stack = try frame.order.map { ids in try ids.map { id -> RigSceneGeometry.Layer in guard let g = byID[id] else { throw FigureError.invalid(String(localized: "rigAsset.error.drawOrder", defaultValue: "绘制顺序无效")) }; return g } } ?? geometry.layers
        guard stack.count == geometry.layers.count else { throw FigureError.invalid(String(localized: "rigAsset.error.drawOrder", defaultValue: "绘制顺序无效")) }
        // lastFrontHairShowingBrows (renderer.ts): the brows showing through the bangs are drawn again after the last
        // front hair, kept to the face's skin; none when no brow shows through, or there is no hair or face to keep to.
        func headFace(_ g: RigSceneGeometry.Layer) -> Bool { g.entry.source.role == "face" && g.entry.source.group == "head" }
        let brows = frame.browsOverHair > 0 ? stack.filter { $0.entry.source.role == "eyebrow" } : []
        let browsAfter = brows.isEmpty || !stack.contains(where: headFace) ? nil
            : stack.last { $0.entry.source.role == "front-hair" && $0.entry.source.group == "head" }?.id
        let eye = try begin(maskPass: true,clear: true)
        for g in geometry.layers {
            let s = g.entry.source, l = states[g.id]!
            guard s.renderKind == .eyewhite, let side = s.side, l.opacity >= 0.004 || s.name.hasPrefix("eyewhite") else { continue }
            eye.setRenderPipelineState(side == "L" ? whiteL : whiteR); draw(eye,g,maskPass: true)
        }
        if browsAfter != nil {
            eye.setRenderPipelineState(faceSkin)
            for g in geometry.layers where headFace(g) { draw(eye,g,maskPass: true) }
        }
        eye.endEncoding()
        var e = try begin(maskPass: false,clear: true)
        var behindDrawn = false
        for g in stack {
            let s = g.entry.source, l = states[g.id]!
            if !behindDrawn && s.role == "face" {
                // drawBehindFace (renderer.ts:405): what is seen from behind the face, drawn just before it; the face and
                // everything over it hide what of it they cover. Here too it fades with its share (0429e9ba0), gone once
                // its ear is behind the cheek: past the head's outline nothing covers it, and an earring left there floats
                // off the head.
                behindDrawn = true
                e.setRenderPipelineState(paint); e.setDepthStencilState(noStencil)
                for b in stack {
                    let state = states[b.id]!, opacity = state.opacity * (1 - state.behindFace)
                    guard state.behindFace >= 0.004, opacity >= 0.004 else { continue }
                    draw(e,b,opacity: Float(opacity))
                    if measure { work.drawnLayers += 1 }
                }
            }
            // After the last front hair, whether or not that is drawn this frame (renderer.ts overHairAfter).
            defer {
                if g.id == browsAfter {
                    e.setRenderPipelineState(paint); e.setDepthStencilState(noStencil)
                    for b in brows {
                        let state = states[b.id]!, opacity = state.opacity * (1 - state.behindFace) * frame.browsOverHair
                        guard opacity >= 0.004 else { continue }
                        draw(e,b,opacity: Float(opacity),faceSkin: true)
                        if measure { work.drawnLayers += 1 }
                    }
                }
            }
            guard l.opacity * (1 - l.behindFace) >= 0.004 || s.name.hasPrefix("eyewhite"), s.renderKind != .iris || s.side != nil else { continue }
            if measure { work.drawnLayers += 1 }
            e.setRenderPipelineState(paint); e.setDepthStencilState(noStencil)
            if s.renderKind == .neck, collarMesh != nil {
                e.endEncoding(); e = try begin(maskPass: false,clear: false)
                e.setRenderPipelineState(invisible); e.setDepthStencilState(writeStencil); e.setStencilReferenceValue(4); draw(e,g,aperture: true,opacity: 1)
                e.setRenderPipelineState(paint); e.setDepthStencilState(readStencil); draw(e,g,aperture: true)
            } else { draw(e,g) }
            if let crown = geometry.crowns[g.id] {
                e.endEncoding(); e = try begin(maskPass: false,clear: false)
                e.setRenderPipelineState(invisible); e.setDepthStencilState(writeStencil); e.setStencilReferenceValue(8); draw(e,g,cut: 0.25)
                e.setRenderPipelineState(paint); e.setDepthStencilState(readStencil)
                if let back = geometry.layers.first(where: { $0.id == crown.hostID }), states[back.id]!.opacity >= 0.004 { draw(e,back,crown: SIMD2(Float(crown.band.start),Float(crown.band.end))) }
            }
        }
        if let sample = frame.thinkingSticker, sample.amount >= 0.002 {
            var uniforms = [SIMD4<Float>(Float(sample.x),Float(sample.y),Float(sample.size),Float(sample.amount)),
                            SIMD4<Float>(Float(canvas.width),Float(canvas.height),Float(sample.phase),0),stickerInk]
            e.setRenderPipelineState(sticker); e.setDepthStencilState(noStencil)
            e.setVertexBytes(&uniforms,length: uniforms.count * MemoryLayout<SIMD4<Float>>.stride,index: 0)
            e.setFragmentBytes(&uniforms,length: uniforms.count * MemoryLayout<SIMD4<Float>>.stride,index: 0)
            e.drawPrimitives(type: .triangle,vertexStart: 0,vertexCount: 6)
        }
        e.endEncoding()
        if measure { work.frameCpuMs = now() - started; work.drawSubmitMs = work.frameCpuMs - work.uploadSubmitMs; lastWork = work }
    }
}
