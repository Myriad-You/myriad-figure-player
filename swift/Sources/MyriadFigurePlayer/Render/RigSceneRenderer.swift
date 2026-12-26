import Foundation
import Metal

/// Native renderer.ts/WebGL material semantics over the actual compiled CPU scene.
@MainActor public final class RigSceneRenderer {
    public let device: MTLDevice, geometry: RigSceneGeometry
    private let queue: MTLCommandQueue, atlas: MTLTexture, sampler: MTLSamplerState, finerSampler: MTLSamplerState, mouthSampler: MTLSamplerState
    private let whiteL, whiteR, faceSkin: MTLRenderPipelineState
    /// What her layers are drawn with: `paint` her colours, `invisible` the stencil alone, `sticker` the thinking sticker.
    private struct Pipelines { let paint, invisible, sticker: MTLRenderPipelineState }
    /// Into one sample a pixel, the right way up (her surface for the light as kept, what a modelled arm lays on it);
    /// into her canvas, `samples` a pixel and upside down.
    private let plain, onCanvas: Pipelines
    /// Her canvas as resolved, written the right way up.
    private let turnBackPipeline: MTLRenderPipelineState
    private let stickerInk: SIMD4<Float>
    private let noStencil, writeStencil, readStencil: MTLDepthStencilState
    /// Only where a modelled arm's upper arm is marked (`gl.EQUAL, ARM3D_STENCIL`): what she draws over it, drawn again.
    private let armFront: MTLDepthStencilState
    /// A cloth lifted off her with a modelled arm marking the arm's stencil bit where it is drawn (render.rs `mark_own`).
    private let clothMark: MTLDepthStencilState
    /// What is seen from behind her face (stencilBits.ts FACE_STENCIL): marking where her face is painted; only there; only
    /// past it; and as `armFront` and `clothMark` have it, past it.
    private let faceMark, onFace, pastFace, armFrontPastFace, clothMarkPastFace: MTLDepthStencilState
    private static let faceStencil: UInt32 = 32
    /// Where her face is painted at least this much it is what hides, its soft edge laid over what is behind it.
    private static let facePainted: Float = 1.0 / 16
    /// What a cloth's picture, and her layer's without it, are read with: as her atlas is (arm3dClothLayer.ts
    /// `createTexture`: its levels, as far as her atlas's gutter allows).
    private let clothSampler: MTLSamplerState
    /// Her modelled gesture arms (rust/src/arm3d/view.rs), made the first time a frame has one or a picture of its own
    /// for her; the pictures of her own they leave her body in are uploaded with theirs.
    private var arms: Arm3D.View?
    private struct Mesh { let indices: MTLBuffer, count: Int, uvs: [SIMD2<Float>] }
    private let meshes: [Int:Mesh], collarMesh: Mesh?
    /// A glint on her jewellery (accessoryGlint.ts): the star, premultiplied white, and the square it is drawn on.
    private let star: MTLTexture, glintIndices: MTLBuffer
    /// createCutTexture (partSplit.ts, 340aaf38e): a cut piece's own pixels, premultiplied, drawn whole (uv 0,0,1,1).
    private let cutTextures: [Int:(texture: MTLTexture,uv: SIMD4<Double>)]
    private var mask: MTLTexture?, stencil: MTLTexture?
    /// How the package's switches move her layers (docs/format.md §5.15), and what its clips cut them to, if it has any.
    private let drawing: RigDrawing.Bound?, clipMasks: RigClipMasks?
    /// Her layers in the array's order, each drawn whole: what she is drawn from with no order and no drawing of her package's.
    private let resting: [(g: RigSceneGeometry.Layer, share: Double)]
    /// Her canvas: its four-sample colour and stencil, and what it resolves to (upside down, the target's size).
    private var canvasTarget: (color: MTLTexture, stencil: MTLTexture, resolved: MTLTexture)?
    private var mouthCache: (snapshot: RigMouthTextureSnapshot, texture: MTLTexture, command: MTLCommandBuffer)?
    public private(set) var lastWork: RigPerformanceSample?
    /// Her light (docs/light.md): asked for and moved on by the host with its ticks (`set`, `advance`), drawn over her
    /// frame once on. While it is off nothing of it is compiled, allocated or drawn.
    public var lighting = RigFigureLighting()
    /// Atlas pixels per canvas unit: how the atlas is read follows from it (RigAtlasSampling).
    private let texelsPerUnit: Double
    /// The layers packed finer than the rest of the atlas (RigAtlasSampling.isFiner), by their ids.
    private let finer: Set<Int>
    /// Her package's light atlas (setLightAtlas), and what the light is drawn with: its pipelines, the frame's copy and
    /// her surface, made as they are needed.
    private var lightAtlas: MTLTexture?
    private var lightGPU: (light: MTLRenderPipelineState, level: MTLRenderPipelineState, none: MTLTexture)?
    private var lightCopy: MTLTexture?, lightSurface: MTLTexture?
    /// Its pipelines would not build: she is drawn unlit from then on, as lightPass.ts does once it fails to compile.
    private var lightFailed = false
    private let bustFadePipeline: MTLRenderPipelineState
    /// Whether a bust ends in a soft fade over its lowest eighth or so (bustFade.ts BUST_FADE) instead of a cut: off
    /// until asked, as a host that fades her in its own view (edgeFade) would fade her twice. A standing figure (one
    /// with ground) never fades.
    public var bustFade = false
    /// bustFade.ts BUST_FADE: the share of her drawn height a bust fades out over.
    public static let bustFadeShare = 0.12
    /// Her canvas's samples a pixel: the web's canvas is antialiased (stage.ts `antialias: true`), four samples where
    /// Chrome draws it. She is drawn into it as the web's figure is drawn into that canvas, upside down: ANGLE lays GL's
    /// framebuffers in Metal's memory rows up from the bottom, so a pixel's samples lie mirrored against a top-down
    /// target's and an edge's share of them with them, and the rasterizer's rules are met from the other side. Resolved,
    /// it is turned back the right way up (docs/light.md §5 resolves the frame out of the multisampled canvas). Her eye
    /// mask, her surface for the light as kept (what a modelled arm lays on it), the light and a bust's fade are drawn
    /// into targets of one sample, as the web's are drawn into framebuffers of their own, the right way up.
    public static let samples = 4

    /// Where a `canvas` is drawn in a target of `width` × `height` pixels. A target the reference would make for it (each
    /// side the canvas's at one scale, rounded: runtimePolicy.ts resolveAnime25DRenderSurface) is filled as it fills it,
    /// each side to its edges; any other is fitted whole at one scale and centred.
    public nonisolated static func fit(width: Int, height: Int, canvasWidth cw: Double, canvasHeight ch: Double) -> MTLViewport {
        let w = Double(width), h = Double(height)
        if max((w - 0.5) / cw,(h - 0.5) / ch) <= min((w + 0.5) / cw,(h + 0.5) / ch) {
            return MTLViewport(originX: 0,originY: 0,width: w,height: h,znear: 0,zfar: 1)
        }
        let ratio = min(w / cw,h / ch)
        return MTLViewport(originX: (w - cw * ratio) / 2,originY: (h - ch * ratio) / 2,width: cw * ratio,height: ch * ratio,znear: 0,zfar: 1)
    }

    public init(bindings: RigSceneBindings, device: MTLDevice) throws {
        self.device = device; geometry = bindings.geometry
        guard let queue = device.makeCommandQueue() else { throw FigureError.invalid(String(localized: "rigAsset.error.metalQueue", defaultValue: "Metal 命令队列不可用")) }; self.queue = queue
        let library = try device.makeLibrary(source: RigMetalShaders.source,options: nil)
        func pipeline(_ channels: MTLColorWriteMask, stencil: Bool, sticker: Bool = false, samples: Int = 1, source: MTLBlendFactor = .one, format: MTLPixelFormat = .bgra8Unorm) throws -> MTLRenderPipelineState {
            let p = MTLRenderPipelineDescriptor(); p.vertexFunction = library.makeFunction(name: sticker ? "stickerVertex" : "sceneVertex"); p.fragmentFunction = library.makeFunction(name: sticker ? "stickerFragment" : "sceneFragment")
            p.stencilAttachmentPixelFormat = stencil ? .stencil8 : .invalid; p.rasterSampleCount = samples
            let c = p.colorAttachments[0]!; c.pixelFormat = format; c.writeMask = channels; c.isBlendingEnabled = true
            c.sourceRGBBlendFactor = source; c.sourceAlphaBlendFactor = source; c.destinationRGBBlendFactor = .oneMinusSourceAlpha; c.destinationAlphaBlendFactor = .oneMinusSourceAlpha
            return try device.makeRenderPipelineState(descriptor: p)
        }
        func pipelines(samples: Int) throws -> Pipelines {
            Pipelines(paint: try pipeline(.all,stencil: true,samples: samples),invisible: try pipeline([],stencil: true,samples: samples),
                      sticker: try pipeline(.all,stencil: true,sticker: true,samples: samples))
        }
        plain = try pipelines(samples: 1); onCanvas = try pipelines(samples: Self.samples)
        whiteL = try pipeline(.red,stencil: false); whiteR = try pipeline(.green,stencil: false); faceSkin = try pipeline(.blue,stencil: false)
        drawing = geometry.drawing; resting = geometry.layers.map { ($0,1) }
        clipMasks = try drawing.flatMap { $0.clips.isEmpty ? nil : try RigClipMasks($0,device: device) { try pipeline($0,stencil: false,source: $1,format: $2) } }
        // What is drawn, colour and alpha alike (premultiplied), times how much of it shows there.
        let fade = MTLRenderPipelineDescriptor(); fade.vertexFunction = library.makeFunction(name: "bustFadeVertex"); fade.fragmentFunction = library.makeFunction(name: "bustFadeFragment")
        let fc = fade.colorAttachments[0]!; fc.pixelFormat = .bgra8Unorm; fc.isBlendingEnabled = true
        fc.sourceRGBBlendFactor = .zero; fc.sourceAlphaBlendFactor = .zero; fc.destinationRGBBlendFactor = .sourceAlpha; fc.destinationAlphaBlendFactor = .sourceAlpha
        bustFadePipeline = try device.makeRenderPipelineState(descriptor: fade)
        // Blending off: every pixel is written.
        let back = MTLRenderPipelineDescriptor(); back.vertexFunction = library.makeFunction(name: "bustFadeVertex"); back.fragmentFunction = library.makeFunction(name: "turnBackFragment")
        back.colorAttachments[0].pixelFormat = .bgra8Unorm
        turnBackPipeline = try device.makeRenderPipelineState(descriptor: back)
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
        let front = MTLDepthStencilDescriptor(), marked = MTLStencilDescriptor()
        marked.stencilCompareFunction = .equal; marked.depthStencilPassOperation = .keep; marked.readMask = Arm3D.View.stencil; marked.writeMask = 0
        front.frontFaceStencil = marked; front.backFaceStencil = marked
        guard let armFront = device.makeDepthStencilState(descriptor: front) else { throw FigureError.invalid(String(localized: "rigAsset.error.occlusionStateAlloc", defaultValue: "无法分配遮挡状态")) }
        self.armFront = armFront
        let mark = MTLDepthStencilDescriptor(), marking = MTLStencilDescriptor()
        marking.stencilCompareFunction = .always; marking.depthStencilPassOperation = .replace; marking.readMask = Arm3D.View.stencil; marking.writeMask = Arm3D.View.stencil
        mark.frontFaceStencil = marking; mark.backFaceStencil = marking
        guard let clothMark = device.makeDepthStencilState(descriptor: mark) else { throw FigureError.invalid(String(localized: "rigAsset.error.occlusionStateAlloc", defaultValue: "无法分配遮挡状态")) }
        self.clothMark = clothMark
        func face(_ compare: MTLCompareFunction,read: UInt32,write: UInt32 = 0) throws -> MTLDepthStencilState {
            let d = MTLDepthStencilDescriptor(), s = MTLStencilDescriptor()
            s.stencilCompareFunction = compare; s.depthStencilPassOperation = write == 0 ? .keep : .replace; s.readMask = read; s.writeMask = write
            d.frontFaceStencil = s; d.backFaceStencil = s
            guard let made = device.makeDepthStencilState(descriptor: d) else { throw FigureError.invalid(String(localized: "rigAsset.error.occlusionStateAlloc", defaultValue: "无法分配遮挡状态")) }; return made
        }
        faceMark = try face(.always,read: Self.faceStencil,write: Self.faceStencil)
        onFace = try face(.equal,read: Self.faceStencil); pastFace = try face(.notEqual,read: Self.faceStencil)
        // (Their reference is the arm's bit: her face's has to be clear.)
        armFrontPastFace = try face(.equal,read: Arm3D.View.stencil | Self.faceStencil)
        clothMarkPastFace = try face(.equal,read: Self.faceStencil,write: Arm3D.View.stencil)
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
        texelsPerUnit = RigAtlasSampling.texelsPerUnit(layers: geometry.artwork.document.layers.map { ($0.w, $0.atlas.w) }, atlasWidth: Double(width))
        let size = (width: Double(width),height: Double(height)), texels = texelsPerUnit
        finer = Set(geometry.layers.filter { let l = $0.entry.source; return RigAtlasSampling.isFiner(width: l.w,height: l.h,atlasW: l.atlas.w,atlasH: l.atlas.h,atlas: size,texelsPerUnit: texels) }.map(\.id))
        let sd = MTLSamplerDescriptor(); sd.minFilter = .linear; sd.magFilter = .linear; sd.mipFilter = .linear
        sd.sAddressMode = .clampToEdge; sd.tAddressMode = .clampToEdge; sd.lodMaxClamp = Float(RigAtlasPixels.maxLod(gutter: 8))
        // Drawn smaller and slanted, hair strands and outlines keep their line (ATLAS_MAX_ANISOTROPY).
        sd.maxAnisotropy = RigAtlasSampling.maxAnisotropy
        guard let sampler = device.makeSamplerState(descriptor: sd) else { throw FigureError.invalid(String(localized: "rigAsset.error.atlasSamplerAlloc", defaultValue: "无法分配图集采样器")) }; self.sampler = sampler
        // Never finer than level 1, which in a layer packed twice as fine is what the rest have for level 0
        // (createFinerAtlasSampler).
        sd.lodMinClamp = 1
        guard let finerSampler = device.makeSamplerState(descriptor: sd) else { throw FigureError.invalid(String(localized: "rigAsset.error.atlasSamplerAlloc", defaultValue: "无法分配图集采样器")) }; self.finerSampler = finerSampler
        sd.lodMinClamp = 0; sd.maxAnisotropy = 1
        guard let clothSampler = device.makeSamplerState(descriptor: sd) else { throw FigureError.invalid(String(localized: "rigAsset.error.atlasSamplerAlloc", defaultValue: "无法分配图集采样器")) }; self.clothSampler = clothSampler
        sd.lodMaxClamp = .greatestFiniteMagnitude
        guard let mouthSampler = device.makeSamplerState(descriptor: sd) else { throw FigureError.invalid(String(localized: "rigAsset.error.mouthSamplerAlloc", defaultValue: "无法分配嘴形采样器")) }; self.mouthSampler = mouthSampler
        func mesh(_ indices: [UInt16], _ uvs: [SIMD2<Float>]) throws -> Mesh {
            guard !indices.isEmpty, let buffer = device.makeBuffer(bytes: indices,length: indices.count * 2) else { throw FigureError.invalid(String(localized: "rigAsset.error.sceneMeshAlloc", defaultValue: "无法分配场景网格")) }
            return .init(indices: buffer,count: indices.count,uvs: uvs)
        }
        meshes = try Dictionary(uniqueKeysWithValues: geometry.layers.map { ($0.id,try mesh($0.indices,$0.atlasUvs)) })
        collarMesh = try geometry.collar.map { try mesh($0.mesh.indices,$0.mesh.atlasUVs) }
        var cuts = [Int:(texture: MTLTexture,uv: SIMD4<Double>)]()
        for (id,image) in geometry.artwork.plan.cutPixels where image.valid { cuts[id] = try Self.cutTexture(image,finer: finer.contains(id),device: device,queue: queue) }
        cutTextures = cuts
        let starDescriptor = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm,width: RigAccessoryGlint.starSize,height: RigAccessoryGlint.starSize,mipmapped: false)
        starDescriptor.usage = [.shaderRead]; starDescriptor.storageMode = .shared
        let quad: [UInt16] = [0,1,2,2,1,3]
        guard let star = device.makeTexture(descriptor: starDescriptor), let glintIndices = device.makeBuffer(bytes: quad,length: quad.count * 2) else { throw FigureError.invalid(String(localized: "rigAsset.error.glintAlloc", defaultValue: "无法分配饰品闪光")) }
        let starPixels = RigAccessoryGlint.starPixels()
        starPixels.withUnsafeBytes { star.replace(region: MTLRegionMake2D(0,0,RigAccessoryGlint.starSize,RigAccessoryGlint.starSize),mipmapLevel: 0,withBytes: $0.baseAddress!,bytesPerRow: RigAccessoryGlint.starSize * 4) }
        self.star = star; self.glintIndices = glintIndices
    }
    /// Takes her package's light atlas (docs/light.md §7): straight RGBA laid out as her atlas, as
    /// `RigFigureLightAtlas.make` makes it; nil lets it go. Without one her light has no surface.
    public func setLightAtlas(_ light: (width: Int, height: Int, pixels: [UInt8])?) throws {
        lightAtlas = nil; lightSurface = nil
        guard let light else { return }
        // Her atlas here may have rows below the package's (pieces cut from it); they have no surface.
        let width = atlas.width, height = atlas.height
        guard light.width == width, light.height <= height, light.pixels.count == light.width * light.height * 4 else {
            throw FigureError.invalid(String(localized: "rigAsset.error.lightAtlas", defaultValue: "光照图集与图集大小不符"))
        }
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm,width: width,height: height,mipmapped: true)
        d.mipmapLevelCount = atlas.mipmapLevelCount; d.usage = [.shaderRead]; d.storageMode = .shared
        guard let texture = device.makeTexture(descriptor: d) else { throw FigureError.invalid(String(localized: "rigAsset.error.atlasAlloc", defaultValue: "无法分配图集")) }
        let data = RigAtlasPixels.premultiply(light.pixels + [UInt8](repeating: 0,count: (height - light.height) * width * 4))
        data.withUnsafeBytes { texture.replace(region: MTLRegionMake2D(0,0,width,height),mipmapLevel: 0,withBytes: $0.baseAddress!,bytesPerRow: width * 4) }
        if d.mipmapLevelCount > 1 {
            guard let command = queue.makeCommandBuffer(), let blit = command.makeBlitCommandEncoder() else { throw FigureError.invalid(String(localized: "rigAsset.error.atlasMipmaps", defaultValue: "无法生成图集层级")) }
            blit.generateMipmaps(for: texture); blit.endEncoding(); command.commit(); command.waitUntilCompleted()
        }
        lightAtlas = texture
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
        if mask?.width != target.width || mask?.height != target.height || canvasTarget == nil {
            let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm,width: target.width,height: target.height,mipmapped: false)
            d.storageMode = .private; d.usage = [.shaderRead,.renderTarget]; mask = device.makeTexture(descriptor: d)
            d.pixelFormat = .stencil8; d.usage = .renderTarget; stencil = device.makeTexture(descriptor: d)
            d.pixelFormat = .bgra8Unorm; d.usage = [.shaderRead,.renderTarget]; let resolved = device.makeTexture(descriptor: d)
            d.textureType = .type2DMultisample; d.sampleCount = Self.samples; d.usage = .renderTarget; let color = device.makeTexture(descriptor: d)
            d.pixelFormat = .stencil8; let canvasStencil = device.makeTexture(descriptor: d)
            canvasTarget = nil
            if let color, let canvasStencil, let resolved { canvasTarget = (color,canvasStencil,resolved) }
        }
        guard let mask, let stencil, let canvasTarget else { throw FigureError.invalid(String(localized: "rigAsset.error.sceneMaskAlloc", defaultValue: "无法分配场景遮罩")) }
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
        // Each glint's square in its piece's own frame, reading its piece's place in the atlas corner to corner.
        var glints = [Int:[(offset: Int, glint: RigAccessoryGlint.Draw)]]()
        let byIDSource = frame.glints.isEmpty ? [:] : Dictionary(uniqueKeysWithValues: geometry.layers.map { ($0.id,$0.entry.source) })
        for g in frame.glints where meshes[g.layerID] != nil && g.corners.count == 4 && g.corners.allSatisfy({ $0.x.isFinite && $0.y.isFinite }) {
            let a = byIDSource[g.layerID]!.atlas, (x, y, w, h) = (Float(a.x),Float(a.y),Float(a.w),Float(a.h))
            glints[g.layerID,default: []].append((packed.count * MemoryLayout<SIMD4<Float>>.stride,g))
            packed.append(contentsOf: zip(g.corners,[SIMD2(x,y),SIMD2(x + w,y),SIMD2(x,y + h),SIMD2(x + w,y + h)]).map { SIMD4($0.0.x,$0.0.y,$0.1.x,$0.1.y) })
        }
        let collarOffset = try frame.collar.flatMap { c in try collarMesh.map { try append(c.deformed,$0) } }
        // Each arm's cloths' nodes with hers (their pictures' coordinates their own), and all their triangles together.
        var clothIndices = [UInt32]()
        let clothPlaces = frame.arms.map { d in
            d.cloths.map { c -> (vertices: Int, under: (Int, Int)?, front: (Int, Int)?)? in
                guard c.xy.count == c.uv.count, !c.xy.isEmpty else { return nil }
                let offset = packed.count * MemoryLayout<SIMD4<Float>>.stride
                packed.append(contentsOf: zip(c.xy,c.uv).map { SIMD4($0.0.x,$0.0.y,$0.1.x,$0.1.y) })
                func place(_ idx: [UInt32]) -> (Int, Int)? {
                    if idx.isEmpty { return nil }
                    defer { clothIndices.append(contentsOf: idx) }
                    return (clothIndices.count * 4, idx.count)
                }
                return (offset, place(c.under), place(c.front))
            }
        }
        guard let vertices = device.makeBuffer(bytes: packed,length: packed.count * MemoryLayout<SIMD4<Float>>.stride) else { throw FigureError.invalid(String(localized: "rigAsset.error.sceneVerticesUpload", defaultValue: "无法上传场景顶点")) }
        let clothIndexBuffer = clothIndices.isEmpty ? nil : device.makeBuffer(bytes: clothIndices,length: clothIndices.count * 4)
        if measure { work.uploadedBytes = Double(packed.count * MemoryLayout<SIMD4<Float>>.stride); work.uploadSubmitMs = now() - uploadStarted }
        let canvas = geometry.artwork.document.pixelCanvas, viewport = Self.fit(width: target.width,height: target.height,canvasWidth: canvas.width,canvasHeight: canvas.height)
        let states = Dictionary(uniqueKeysWithValues: frame.layers.map { ($0.id,$0) })
        // How the atlas is read, by how large an atlas pixel is drawn (updateAtlasSampling).
        let magnification = viewport.width / canvas.width / texelsPerUnit
        let sampling = RigAtlasSampling.plan(magnification: magnification), finerLevel = RigAtlasSampling.finerLevel(magnification: magnification)
        // With a light, she is drawn into a copy of the target and lit from it onto the target (FigureLighting.paint);
        // with a key light and a light atlas, drawn once more from that before her colours, as her surface.
        let light = lighting.now
        func lightTexture(_ old: MTLTexture?, levels: Int, label: String) throws -> MTLTexture {
            if let old, old.width == target.width, old.height == target.height { return old }
            let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm,width: target.width,height: target.height,mipmapped: true)
            d.mipmapLevelCount = levels; d.usage = [.renderTarget,.shaderRead]; d.storageMode = .private
            guard let t = device.makeTexture(descriptor: d) else { throw FigureError.invalid(String(localized: "rigAsset.error.lightAlloc", defaultValue: "无法分配光照纹理")) }
            t.label = label; return t
        }
        if !light.isOff, !lightFailed, lightGPU == nil {
            do { lightGPU = try makeLightGPU() } catch { lightFailed = true }
        }
        if light.isOff || lightGPU == nil { lightCopy = nil; lightSurface = nil }
        else {
            // Without room for the copy she is drawn unlit; without room for her surface, lit by her outline alone.
            lightCopy = try? lightTexture(lightCopy,levels: min(RigFigureLight.levels,Int(log2(Double(max(target.width,target.height)))) + 1),label: "light frame")
            if lightCopy != nil, lightAtlas != nil, light.keyStrength > 0 || light.keyShadow > 0 {
                lightSurface = try? lightTexture(lightSurface,levels: max(1,min(4,Int(log2(Double(max(1,min(target.width,target.height))))) + 1)),label: "light surface")
            } else { lightSurface = nil }
        }
        var paintAtlas: MTLTexture = atlas, onSurface = false
        // Her canvas upside down: where her canvas lies in it, rows up from the bottom.
        let upsideDown = MTLViewport(originX: viewport.originX,originY: Double(target.height) - viewport.originY - viewport.height,width: viewport.width,height: viewport.height,znear: viewport.znear,zfar: viewport.zfar)
        /// What a pass draws into: her eye mask; her canvas (her colours, or her surface's while `onSurface`); her
        /// surface as kept for the light.
        enum Into { case mask, canvas, kept }
        // How the pass begun last draws: its pipelines, and its rows (−1 upside down, `RigMetalShaders`); and whether its
        // stencil, which each begins cleared, has her face marked (`markFace`).
        var drawn = plain, rows: Float = 1, faceMarked = false
        func begin(_ into: Into, clear: Bool) throws -> MTLRenderCommandEncoder {
            let p = MTLRenderPassDescriptor(), c = p.colorAttachments[0]!
            c.loadAction = clear ? .clear : .load; c.storeAction = .store; c.clearColor = MTLClearColorMake(0,0,0,0)
            switch into {
            case .mask: c.texture = mask
            // Resolved as each pass ends: what the last one leaves is her frame.
            case .canvas: c.texture = canvasTarget.color; c.resolveTexture = canvasTarget.resolved; c.storeAction = .storeAndMultisampleResolve
            case .kept: c.texture = lightSurface
            }
            if into != .mask { p.stencilAttachment.texture = into == .canvas ? canvasTarget.stencil : stencil; p.stencilAttachment.loadAction = .clear; p.stencilAttachment.storeAction = .dontCare; p.stencilAttachment.clearStencil = 0 }
            guard let e = commandBuffer.makeRenderCommandEncoder(descriptor: p) else { throw FigureError.invalid(String(localized: "rigAsset.error.metalSceneEncoder", defaultValue: "Metal 场景编码器不可用")) }
            drawn = into == .canvas ? onCanvas : plain; rows = into == .canvas ? -1 : 1; faceMarked = false
            e.setViewport(into == .canvas ? upsideDown : viewport); e.setFragmentTexture(paintAtlas,index: 0); e.setFragmentTexture(into == .mask ? paintAtlas : mask,index: 1); e.setFragmentSamplerState(sampler,index: 0)
            return e
        }
        /// Her canvas as resolved, the right way up onto `destination`, every pixel of it.
        func turnBack(onto destination: MTLTexture) throws {
            let p = MTLRenderPassDescriptor(); p.colorAttachments[0].texture = destination; p.colorAttachments[0].loadAction = .dontCare; p.colorAttachments[0].storeAction = .store
            guard let e = commandBuffer.makeRenderCommandEncoder(descriptor: p) else { throw FigureError.invalid(String(localized: "rigAsset.error.metalSceneEncoder", defaultValue: "Metal 场景编码器不可用")) }
            e.setRenderPipelineState(turnBackPipeline); e.setFragmentTexture(canvasTarget.resolved,index: 0)
            e.drawPrimitives(type: .triangle,vertexStart: 0,vertexCount: 3); e.endEncoding()
        }
        func draw(_ e: MTLRenderCommandEncoder, _ g: RigSceneGeometry.Layer, maskPass: Bool = false, clipPass: Bool = false, aperture: Bool = false, cut: Float = 0, crown: SIMD2<Float> = .zero, share: Double = 1, opacity: Float? = nil, faceSkin: Bool = false, glint: (offset: Int, glint: RigAccessoryGlint.Draw)? = nil, picture: MTLTexture? = nil, pictureUV: SIMD4<Double>? = nil, pictureSampler: MTLSamplerState? = nil, cloth: (vertices: Int, indices: MTLBuffer, at: Int, count: Int, marking: Bool)? = nil) {
            // `maskPass`: its coverage alone; `clipPass` with it, of the picture it is drawn with. `share`: how much of its own opacity.
            // A cloth's vertices are where they are drawn, her layer's transform on (`Arm3D.Arms.applyLift`).
            let s = g.entry.source, state = states[g.id]!, m = cloth == nil ? state.transform : [1,0,0,0,1,0,0,0,1]
            // Her surface has nothing of what has a picture of its own, which her light atlas lacks; a cloth marks her
            // stencil there all the same.
            // (Whether there is a picture is asked once, out of the `||` and `&&` below: Swift 6.3 optimising takes a
            // texture caught in their autoclosures for one sent off this actor, SendingRisksDataRace. 6.4 does not; once
            // CI's runner has it, this may go back.)
            let pictured = picture != nil
            if onSurface, !maskPass, !(cloth?.marking ?? false), glint != nil || pictured || frame.mouthTexture?.layerID == g.id || (s.renderKind != .iris && cutTextures[g.id] != nil) { return }
            var v: [Float] = [m[0],m[1],m[2],0,m[3],m[4],m[5],0,m[6],m[7],m[8],0,Float(canvas.width),Float(canvas.height),rows,0,Float(frame.bodyPivot.x),Float(frame.bodyPivot.y),Float(frame.bodyRoll),Float(frame.bodyBendHeight)]
            let lift = frame.bodyLift, pitch = lift?.pitchCoefficients ?? .zero
            v.append(contentsOf: [Float(lift?.centerX ?? 0),Float(lift?.upperY ?? 0),Float(lift?.lowerY ?? 1),Float(lift?.amount ?? 0),Float(pitch.x),Float(pitch.y),Float(pitch.z),0])
            // What it is cut to, read where an iris reads its eye's white, which it is cut to already; a brow drawn again over
            // the hair is kept to the face's skin instead (renderer.ts clipTo).
            let clip = maskPass || faceSkin || s.renderKind == .iris ? nil : clipMasks?.of(g.id)
            if let clip { e.setFragmentTexture(clip.texture,index: 1) }
            defer { if clip != nil { e.setFragmentTexture(mask,index: 1) } }
            let fade = geometry.artwork.neckLayout.surface.flatMap { $0.neckID == g.id ? $0 : nil }
            let direction = s.fade == "eyeCry" ? (s.side == "L" ? -1.0 : 1.0) : 0
            var f: [Float] = [opacity ?? Float(state.opacity * share),cut,Float(frame.time),aperture ? 0 : Float(direction * frame.eyeCry),Float(s.atlas.x),Float(s.atlas.y),Float(s.atlas.w),Float(s.atlas.h),Float(fade?.fadeStart ?? 0),Float(fade?.fadeEnd ?? 0),Float(fade?.contour.left ?? 0),Float(fade?.contour.right ?? 0),crown.x,crown.y,faceSkin ? 3 : clip?.side ?? (!maskPass && s.renderKind == .iris ? (s.side == "L" ? 1 : 2) : 0),maskPass ? 1 : 0]
            // A picture of its own given (a gesture layer drawn in its host's place, Arm3D.Follow) is drawn whole.
            let bare = maskPass && !clipPass
            let own = !bare && glint == nil && !pictured && frame.mouthTexture?.layerID == g.id ? frame.mouthTexture : nil
            let cutTexture = bare || own != nil || glint != nil || s.renderKind == .iris ? nil : picture ?? cutTextures[g.id]?.texture
            let uncut = cutTexture == nil
            let uv = glint != nil ? SIMD4(0,0,1,1) : own?.uv ?? (uncut ? .zero : pictured ? pictureUV ?? SIMD4(0,0,1,1) : cutTextures[g.id]?.uv ?? SIMD4(0,0,1,1))
            f.append(contentsOf: [Float(uv.x),Float(uv.y),Float(uv.z),Float(uv.w)])
            // bindLayerUniforms: the keyed multiply colour, white without one.
            // No tint on her surface: its texels are not colours.
            // A glint takes its piece's in its own (accessoryGlint.ts present).
            let multiply = glint?.glint.multiply ?? state.multiply
            f.append(contentsOf: onSurface ? [1,1,1,1] : [multiply.x,multiply.y,multiply.z,1])
            // A layer packed finer than the rest is read at its own level (atlasLevels in renderer.ts), and so is a picture
            // of its own of one, if it has levels, and the mouth she paints, by how fine it is painted.
            let levelled = (cutTexture?.mipmapLevelCount ?? atlas.mipmapLevelCount) > 1
            let fine = own.map { RigAtlasSampling.isFiner(width: s.w,height: s.h,texels: (Double($0.width) * $0.uv.z,Double($0.height) * $0.uv.w),texelsPerUnit: texelsPerUnit) } ?? (levelled && finer.contains(g.id))
            let down = finerLevel > 0 && glint == nil && !finer.isEmpty && fine
            f.append(contentsOf: [sampling.variant,sampling.bias,rows,down ? finerLevel : 0])
            e.setFragmentTexture(glint != nil ? star : cutTexture ?? (own == nil ? paintAtlas : mouthTexture),index: 0)
            e.setFragmentSamplerState(down && finerLevel >= 1 ? finerSampler : own == nil && uncut && glint == nil ? sampler : pictured ? pictureSampler ?? mouthSampler : mouthSampler,index: 0)
            f.append(contentsOf: fade?.contour.bands ?? Array(repeating: 0,count: 32))
            e.setVertexBytes(&v,length: v.count * 4,index: 1); e.setFragmentBytes(&f,length: f.count * 4,index: 0)
            if let glint {
                e.setVertexBuffer(vertices,offset: glint.offset,index: 0)
                e.drawIndexedPrimitives(type: .triangle,indexCount: 6,indexType: .uint16,indexBuffer: glintIndices,indexBufferOffset: 0)
                if measure && !onSurface { work.drawCalls += 1 }
                return
            }
            if let cloth {
                e.setVertexBuffer(vertices,offset: cloth.vertices,index: 0)
                e.drawIndexedPrimitives(type: .triangle,indexCount: cloth.count,indexType: .uint32,indexBuffer: cloth.indices,indexBufferOffset: cloth.at)
                if measure && !onSurface { work.drawCalls += 1 }
                return
            }
            let mesh = aperture ? collarMesh! : meshes[g.id]!, offset = aperture ? collarOffset! : offsets[g.id]!
            e.setVertexBuffer(vertices,offset: offset,index: 0)
            e.drawIndexedPrimitives(type: .triangle,indexCount: mesh.count,indexType: .uint16,indexBuffer: mesh.indices,indexBufferOffset: 0)
            if measure && !onSurface { work.drawCalls += 1 }
        }
        // A standing figure's freer leg over the other (frame.order, legOrder.ts).
        let byID = Dictionary(uniqueKeysWithValues: geometry.layers.map { ($0.id,$0) })
        let order = frame.order ?? (drawing == nil ? [] : geometry.layers.map(\.id))
        guard frame.order == nil || order.count == geometry.layers.count && order.allSatisfy({ byID[$0] != nil }) else { throw FigureError.invalid(String(localized: "rigAsset.error.drawOrder", defaultValue: "绘制顺序无效")) }
        // What the package's switches have moved is drawn in its other place, and part way in both, each at a share of its
        // opacity (drawnFrame.ts); `again`, what of `ids` is drawn again over a modelled arm.
        func again(_ ids: [Int]) -> [(id: Int, share: Double)] { drawing?.stack(order,shares: frame.switched,among: ids) ?? ids.map { ($0,1) } }
        let stack = drawing == nil && frame.order == nil ? resting : (drawing?.stack(order,shares: frame.switched) ?? order.map { ($0,1) }).map { (byID[$0.id]!,$0.share) }
        // lastFrontHairShowingBrows (renderer.ts): the brows showing through the bangs are drawn again after the last
        // front hair, kept to the face's skin; none when no brow shows through, or there is no hair or face to keep to.
        // The gesture layers a modelled arm leaves her body bare in, each drawn just after its host with a picture of its
        // own, not in its own place (render.rs `followers`, `ownTexture`).
        var followers = [Int: [(id: Int, picture: MTLTexture)]](), following = Set<Int>()
        if !frame.follows.isEmpty {
            let view = try armView()
            for f in frame.follows where byID[f.host] != nil {
                for own in f.layers where byID[own.layer] != nil {
                    guard let picture = view.texture(own.picture) else { continue }
                    followers[f.host, default: []].append((own.layer, picture)); following.insert(own.layer)
                }
            }
        }
        // What a modelled arm wears is drawn over it, not in its own place (`carried`).
        for d in frame.arms { following.formUnion(d.carried.upper); following.formUnion(d.carried.lower) }
        // A layer a cloth is lifted off, drawn in its place without it (render.rs `worn`); the cloths themselves, with their
        // own pictures and vertices, each arm's.
        var worn = [Int: MTLTexture]()
        struct Cloth {
            var host: RigSceneGeometry.Layer
            var picture: MTLTexture, uv: SIMD4<Double>
            /// Where its nodes are in her vertices, and its triangles under the forearm and over it in `indices`
            /// (offset, count).
            var vertices: Int, indices: MTLBuffer
            var under: (Int, Int)?, front: (Int, Int)?
            var over: [Int]
        }
        var cloths: [[Cloth]] = frame.arms.map { _ in [] }
        if !frame.worn.isEmpty || frame.arms.contains(where: { !$0.cloths.isEmpty }) {
            let view = try armView()
            for w in frame.worn where byID[w.layer] != nil {
                if let picture = view.texture(w.picture) { worn[w.layer] = picture }
            }
            for (k, d) in frame.arms.enumerated() {
                for (c, place) in zip(d.cloths, clothPlaces[k]) {
                    guard let host = byID[c.host], let place, let indices = clothIndexBuffer, let picture = view.texture(c.piece) else { continue }
                    let uv = SIMD4<Double>(Double(c.pieceUV.x), Double(c.pieceUV.y), Double(c.pieceUV.z), Double(c.pieceUV.w))
                    cloths[k].append(Cloth(host: host, picture: picture, uv: uv, vertices: place.vertices, indices: indices, under: place.under, front: place.front, over: c.over))
                }
            }
        }
        func headFace(_ g: RigSceneGeometry.Layer) -> Bool { g.entry.source.role == "face" && g.entry.source.group == "head" }
        let brows = frame.browsOverHair > 0 ? stack.filter { $0.g.entry.source.role == "eyebrow" } : []
        let browsAfter = brows.isEmpty || !stack.contains(where: { headFace($0.g) }) ? nil
            : stack.lastIndex { $0.g.entry.source.role == "front-hair" && $0.g.entry.source.group == "head" }
        func drawSticker(_ e: MTLRenderCommandEncoder, _ sample: RigThinkingSticker.Sample) {
            var uniforms = [SIMD4<Float>(Float(sample.x),Float(sample.y),Float(sample.size),Float(sample.amount)),
                            SIMD4<Float>(Float(canvas.width),Float(canvas.height),Float(sample.phase),rows),stickerInk]
            e.setRenderPipelineState(drawn.sticker); e.setDepthStencilState(noStencil)
            e.setVertexBytes(&uniforms,length: uniforms.count * MemoryLayout<SIMD4<Float>>.stride,index: 0)
            e.setFragmentBytes(&uniforms,length: uniforms.count * MemoryLayout<SIMD4<Float>>.stride,index: 0)
            e.drawPrimitives(type: .triangle,vertexStart: 0,vertexCount: 6)
        }
        /// This frame's clip masks (renderer.ts drawClipMasks): the layers each clip is cut to as they now lie, by their
        /// drawings alone, from what each is drawn with now.
        func paintClips(_ masks: RigClipMasks) throws {
            guard masks.show(width: target.width,height: target.height,{ states[$0]!.opacity >= 0.004 }) else { throw FigureError.invalid(String(localized: "rigAsset.error.sceneMaskAlloc", defaultValue: "无法分配场景遮罩")) }
            for (texture, clips) in masks.painted {
                // Cut to nothing, a layer may be drawn everywhere, but for what `outside` takes away.
                let everywhere = clips.map { $0.inside == nil ? 1.0 : 0 }
                let p = MTLRenderPassDescriptor(), c = p.colorAttachments[0]!
                c.texture = texture; c.loadAction = .clear; c.storeAction = .store; c.clearColor = MTLClearColorMake(everywhere[0],everywhere.count > 1 ? everywhere[1] : 0,0,0)
                guard let e = commandBuffer.makeRenderCommandEncoder(descriptor: p) else { throw FigureError.invalid(String(localized: "rigAsset.error.metalSceneEncoder", defaultValue: "Metal 场景编码器不可用")) }
                drawn = plain; rows = 1
                e.setViewport(viewport); e.setFragmentTexture(paintAtlas,index: 1)
                for (channel, clip) in clips.enumerated() {
                    for (pipeline, ids) in [(masks.inside[channel],clip.inside ?? []),(masks.outside[channel],clip.outside)] where !ids.isEmpty {
                        e.setRenderPipelineState(pipeline)
                        for id in order where ids.contains(id) {
                            let g = byID[id]!, lifted = worn[id], followed = followers.values.joined().first { $0.id == id }?.picture
                            draw(e,g,maskPass: true,clipPass: true,aperture: g.entry.source.renderKind == .neck && collarMesh != nil,picture: lifted ?? followed,pictureSampler: lifted == nil ? nil : clothSampler)
                        }
                    }
                }
                e.endEncoding()
            }
        }
        // What is seen from behind her face this frame (seenFromBehind), and the face that hides it, if it is drawn.
        var behind = Set(frame.layers.filter { $0.behindFace != 0 && $0.opacity >= 0.004 }.map(\.id))
        let hiding = behind.isEmpty ? nil : geometry.layers.first { $0.entry.source.role == "face" }.flatMap { states[$0.id]!.opacity >= 0.004 ? $0 : nil }
        if hiding == nil { behind = [] }
        /// Marks where her face is painted, once a pass (renderer.ts markFace).
        func markFace(_ e: MTLRenderCommandEncoder) {
            guard let hiding, !faceMarked else { return }
            faceMarked = true
            e.setRenderPipelineState(drawn.invisible); e.setDepthStencilState(faceMark); e.setStencilReferenceValue(Self.faceStencil)
            draw(e,hiding,cut: Self.facePainted / Float(states[hiding.id]!.opacity))
        }
        /// What is drawn next is `id` or what follows it, in its own place: whole, or past her face if it is behind that.
        func inPlace(_ e: MTLRenderCommandEncoder, _ id: Int) {
            let past = behind.contains(id)
            if past { markFace(e); e.setStencilReferenceValue(Self.faceStencil) }
            e.setRenderPipelineState(drawn.paint); e.setDepthStencilState(past ? pastFace : noStencil)
        }
        func paintFigure() throws {
        let eye = try begin(.mask,clear: true)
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
        if let clipMasks { try paintClips(clipMasks) }
        var e = try begin(.canvas,clear: true)
        var behindDrawn = false
        for (at, (g, share)) in stack.enumerated() {
            let s = g.entry.source, l = states[g.id]!
            // Drawn after its host, with a picture of its own, not here.
            if following.contains(g.id) { continue }
            if !behindDrawn && s.role == "face" {
                // drawBehindFace (renderer.ts): what is seen from behind the face, drawn just before it where the two share: the
                // face hides it by its own soft edge. The rest of it is drawn in its own place, over the hair it hangs over.
                behindDrawn = true
                if !behind.isEmpty {
                    markFace(e)
                    e.setRenderPipelineState(drawn.paint); e.setDepthStencilState(onFace); e.setStencilReferenceValue(Self.faceStencil)
                }
                // One a cloth is lifted off is drawn here without it, as in its own place (its `ownTexture`); on her surface,
                // not.
                for (b, share) in stack where behind.contains(b.id) {
                    if onSurface, worn[b.id] != nil { continue }  // (not `where … && …`: see `pictured` in draw)
                    let opacity = states[b.id]!.opacity * share
                    guard opacity >= 0.004 else { continue }
                    draw(e,b,opacity: Float(opacity),picture: worn[b.id],pictureSampler: clothSampler)
                    if measure && !onSurface { work.drawnLayers += 1 }
                }
            }
            // After the last front hair, whether or not that is drawn this frame (renderer.ts overHairAfter).
            defer {
                if at == browsAfter {
                    e.setRenderPipelineState(drawn.paint); e.setDepthStencilState(noStencil)
                    for (b, share) in brows {
                        let opacity = states[b.id]!.opacity * share * frame.browsOverHair
                        guard opacity >= 0.004 else { continue }
                        draw(e,b,opacity: Float(opacity),faceSkin: true)
                        if measure && !onSurface { work.drawnLayers += 1 }
                    }
                }
            }
            // What follows it, a glint on it, right after it, whether or not it is drawn (renderer.ts followers); before
            // the brows shown through the bangs, as Swift runs the later defer first.
            // (None on what a gesture layer follows: render.rs, accessoryGlint.ts.)
            defer {
                for (offset, glint) in followers[g.id] == nil ? glints[g.id] ?? [] : [] {
                    let opacity = glint.opacity * share
                    guard opacity >= 0.004 else { continue }
                    inPlace(e,g.id)
                    draw(e,g,opacity: Float(opacity),glint: (offset,glint))
                    if measure && !onSurface { work.drawnLayers += 1 }
                }
            }
            // The gesture layers following it, right after it whether or not it is drawn, before its glints (render.rs
            // followers); none on her surface, which has nothing of what has a picture of its own.
            defer {
                for (id, picture) in followers[g.id] ?? [] where !onSurface {
                    guard let f = byID[id] else { continue }
                    inPlace(e,g.id)
                    draw(e,f,share: share,picture: picture)
                    if measure { work.drawnLayers += 1 }
                }
            }
            guard l.opacity * share >= 0.004 || s.name.hasPrefix("eyewhite"), s.renderKind != .iris || s.side != nil else { continue }
            if measure && !onSurface { work.drawnLayers += 1 }
            inPlace(e,g.id)
            if s.renderKind == .neck, collarMesh != nil {
                e.endEncoding(); e = try begin(.canvas,clear: false)
                e.setRenderPipelineState(drawn.invisible); e.setDepthStencilState(writeStencil); e.setStencilReferenceValue(4); draw(e,g,aperture: true,opacity: 1)
                e.setRenderPipelineState(drawn.paint); e.setDepthStencilState(readStencil); draw(e,g,aperture: true,share: share)
            } else { draw(e,g,share: share,picture: worn[g.id],pictureSampler: clothSampler) }
            if let crown = geometry.crowns[g.id] {
                e.endEncoding(); e = try begin(.canvas,clear: false)
                e.setRenderPipelineState(drawn.invisible); e.setDepthStencilState(writeStencil); e.setStencilReferenceValue(8); draw(e,g,cut: 0.25)
                e.setRenderPipelineState(drawn.paint); e.setDepthStencilState(readStencil)
                if let back = geometry.layers.first(where: { $0.id == crown.hostID }), states[back.id]!.opacity >= 0.004 { draw(e,back,crown: SIMD2(Float(crown.band.start),Float(crown.band.end))) }
            }
        }
        // With a modelled arm the sticker is drawn over it, once it is laid on her.
        if frame.arms.isEmpty, let sample = frame.thinkingSticker, sample.amount >= 0.002, !onSurface { drawSticker(e,sample) }
        e.endEncoding()
        }
        /// How a cloth's triangles, or a piece worn on an arm, are drawn (render.rs `mark_own`, `front_own`, `free_own`): marking the arm's stencil bit
        /// where it is drawn, colour untouched; only where that bit is set; anywhere.
        enum ClothPass { case mark, front, free }
        func paint(_ e: MTLRenderCommandEncoder, as pass: ClothPass) {
            switch pass {
            case .mark: e.setRenderPipelineState(drawn.invisible); e.setDepthStencilState(clothMark); e.setStencilReferenceValue(Arm3D.View.stencil)
            case .front: e.setRenderPipelineState(drawn.paint); e.setDepthStencilState(armFront); e.setStencilReferenceValue(Arm3D.View.stencil)
            case .free: e.setRenderPipelineState(drawn.paint); e.setDepthStencilState(noStencil); e.setStencilReferenceValue(0)
            }
        }
        // `redraw`: `ids` again, only where the stencil marks a modelled arm's upper arm; none hidden this frame
        // (renderer.ts redrawAnime25DLayers: none under 0.004); one seen from behind her face still only past it.
        // `pass`: marking that bit where they are drawn instead, or anywhere (ClothPass).
        func redraw(_ e: MTLRenderCommandEncoder, _ ids: [Int], _ pass: ClothPass = .front) {
            paint(e,as: pass)
            e.setFragmentTexture(mask,index: 1)
            for (id, share) in again(ids) {
                // (Only an ordinary picture is drawn again, whoever asks for it: redrawAnime25DLayers.)
                guard let g = byID[id], let l = states[id], l.opacity * share >= 0.004, g.entry.source.renderKind == .ordinary else { continue }
                let past = behind.contains(id)
                if past {
                    markFace(e); paint(e,as: pass)
                    if pass == .free { e.setStencilReferenceValue(Self.faceStencil) }
                    e.setDepthStencilState(pass == .free ? pastFace : pass == .mark ? clothMarkPastFace : armFrontPastFace)
                }
                defer { if past { paint(e,as: pass) } }
                draw(e,g,cut: pass == .mark ? 4.0 / 255 : 0,share: share,picture: worn[id],pictureSampler: clothSampler)
            }
        }
        /// `cloth`: a cloth's triangles `indices` as `pass` has them.
        func drawCloth(_ e: MTLRenderCommandEncoder, _ c: Cloth, _ indices: (Int, Int), _ pass: ClothPass) {
            paint(e,as: pass)
            e.setFragmentTexture(mask,index: 1)
            // Only where it is drawn (`CLOTH_DRAWN`: rig.wgsl `own_mark_fs`).
            draw(e,c.host,cut: pass == .mark ? 4.0 / 255 : 0,picture: c.picture,pictureUV: c.uv,pictureSampler: clothSampler,
                 cloth: (c.vertices,c.indices,indices.0,indices.1,pass == .mark))
        }
        // The modelled gesture arms over her (drawModelled, render.rs), each rendered into its own target and laid on;
        // then what she draws over its upper arm drawn again there (hair over the shoulder). On her surface too, flat
        // and in front of all the rest (what lies behind a raised hand is not the hand's surface), and what she draws in
        // front of its upper arm, from her light atlas. Then the cloths lifted off her with a standing figure's arm.
        // Laid into her canvas (four samples, upside down) as the web's are into its canvas; onto her surface as kept,
        // one sample the right way up, as the web's onto its framebuffer.
        func paintArms() throws {
            let view = try armView()
            let width = Int(viewport.width.rounded()), height = Int(viewport.height.rounded())
            let surface = lightSurface.flatMap { s in lightAtlas.map { (s,$0) } }
            for (k, d) in frame.arms.enumerated() {
                guard let arm = view.render(d,width: width,height: height,origin: SIMD2(viewport.originX,viewport.originY),canvasOrigin: SIMD2(upsideDown.originX,upsideDown.originY),
                                            surface: surface != nil,commands: commandBuffer) else { continue }
                // Each pass over her frame (or her surface) with its stencil cleared (markUpperArm clears it each time).
                var e = try begin(.canvas,clear: false)
                view.composite(e,arm)
                e.endEncoding()
                if measure { work.drawCalls += 1 }
                // What it wears, laid on it (`onto`): on the upper arm, but for where the forearm is folded up in front of
                // that (`within`); then what she draws in front of that.
                let folded = arm.marks != nil && Arm3D.folded(d.frame.pose)
                func lay(_ into: Into) throws {
                    for (ids, under) in [(d.carried.upper,folded),(d.carried.lower,false)] where !ids.isEmpty {
                        let e = try begin(into,clear: false)
                        if under { redraw(e,ids,.mark); view.mark(e,arm,upper: false,into: into == .canvas ? .canvas : .frame) }
                        redraw(e,ids,under ? .front : .free)
                        e.endEncoding()
                    }
                }
                try lay(.canvas)
                if arm.marks != nil && !d.front.isEmpty {
                    e = try begin(.canvas,clear: false)
                    view.mark(e,arm,upper: true,into: .canvas); redraw(e,d.front)
                    e.endEncoding()
                }
                if let (_, light) = surface {
                    paintAtlas = light; onSurface = true
                    defer { paintAtlas = atlas; onSurface = false }
                    e = try begin(.kept,clear: false)
                    view.layOnSurface(e,arm)
                    e.endEncoding()
                    try lay(.kept)
                    if arm.marks != nil && !d.front.isEmpty {
                        e = try begin(.kept,clear: false)
                        view.mark(e,arm,upper: true,into: .frame); redraw(e,d.front)
                        e.endEncoding()
                    }
                }
                // The arm's cloth over it: what of it lies under the forearm, but for the forearm and hand come in front,
                // then what lies over them; and over the cloth, where it is, what she draws over its layer (render.rs).
                guard arm.marks != nil else { continue }
                for c in cloths[k] {
                    if let under = c.under {
                        e = try begin(.canvas,clear: false)
                        drawCloth(e,c,under,.mark); view.mark(e,arm,upper: false,into: .canvas); drawCloth(e,c,under,.front)
                        e.endEncoding()
                    }
                    if let front = c.front {
                        e = try begin(.canvas,clear: false)
                        drawCloth(e,c,front,.free)
                        e.endEncoding()
                    }
                    if c.over.isEmpty { continue }
                    func over(_ into: Into) throws {
                        let e = try begin(into,clear: false)
                        if let under = c.under { drawCloth(e,c,under,.mark) }
                        view.mark(e,arm,upper: false,into: into == .canvas ? .canvas : .frame)
                        if let front = c.front { drawCloth(e,c,front,.mark) }
                        redraw(e,c.over)
                        e.endEncoding()
                    }
                    try over(.canvas)
                    if let (_, light) = surface {
                        paintAtlas = light; onSurface = true
                        defer { paintAtlas = atlas; onSurface = false }
                        try over(.kept)
                    }
                }
            }
            // The thinking sticker stays over all of her.
            if let sample = frame.thinkingSticker, sample.amount >= 0.002 {
                let e = try begin(.canvas,clear: false)
                drawSticker(e,sample)
                e.endEncoding()
            }
        }
        // Her surface drawn into her canvas, and kept (lightPass.ts captureSurface); then she is drawn there anew.
        if let surface = lightSurface, let lightAtlas {
            paintAtlas = lightAtlas; onSurface = true
            try paintFigure()
            try turnBack(onto: surface)
            paintAtlas = atlas; onSurface = false
        }
        try paintFigure()
        if !frame.arms.isEmpty { try paintArms() }
        try turnBack(onto: lightCopy ?? target)
        // Her arms' pictures stay uploaded while she wears them, drawn this frame or not; once she is bound anew, the
        // last outfit's are let go.
        arms?.keep(frame.armPictures)
        if let copy = lightCopy, let gpu = lightGPU {
            try paintLight(copy: copy,surface: lightSurface,onto: target,gpu: gpu,light: light,time: frame.time,commandBuffer: commandBuffer)
            if measure { work.drawCalls += 1 }
        }
        // A bust's soft lower edge, over all of her once she is drawn, light and all.
        if bustFade, geometry.artwork.document.anchors.groundY == nil {
            let p = MTLRenderPassDescriptor(); p.colorAttachments[0].texture = target; p.colorAttachments[0].loadAction = .load; p.colorAttachments[0].storeAction = .store
            guard let e = commandBuffer.makeRenderCommandEncoder(descriptor: p) else { throw FigureError.invalid(String(localized: "rigAsset.error.metalSceneEncoder", defaultValue: "Metal 场景编码器不可用")) }
            var edge = SIMD2<Float>(Float(viewport.originY + viewport.height),Float(viewport.height * Self.bustFadeShare))
            e.setRenderPipelineState(bustFadePipeline); e.setFragmentBytes(&edge,length: MemoryLayout<SIMD2<Float>>.stride,index: 0)
            e.drawPrimitives(type: .triangle,vertexStart: 0,vertexCount: 3); e.endEncoding()
            if measure { work.drawCalls += 1 }
        }
        if measure { work.frameCpuMs = now() - started; work.drawSubmitMs = work.frameCpuMs - work.uploadSubmitMs; lastWork = work }
    }

    /// A cut piece's own picture and the part of it she is drawn from (createCutTexture): as it always was; of a layer
    /// packed finer than the rest, with levels, of a picture made even with a clear row and column.
    static func cutTexture(_ image: RigContactRaster, finer: Bool, device: MTLDevice, queue: MTLCommandQueue) throws -> (texture: MTLTexture, uv: SIMD4<Double>) {
        let across = image.width + (finer ? image.width & 1 : 0), down = image.height + (finer ? image.height & 1 : 0)
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm,width: across,height: down,mipmapped: finer)
        d.usage = [.shaderRead]; d.storageMode = .shared
        guard let texture = device.makeTexture(descriptor: d) else { throw FigureError.invalid(String(localized: "rigAsset.error.pendantTextureAlloc", defaultValue: "无法分配挂件纹理")) }
        let data = RigAtlasPixels.premultiply(image.pixels)
        if across != image.width || down != image.height {
            let clear = [UInt8](repeating: 0,count: across * down * 4)
            clear.withUnsafeBytes { texture.replace(region: MTLRegionMake2D(0,0,across,down),mipmapLevel: 0,withBytes: $0.baseAddress!,bytesPerRow: across * 4) }
        }
        data.withUnsafeBytes { texture.replace(region: MTLRegionMake2D(0,0,image.width,image.height),mipmapLevel: 0,withBytes: $0.baseAddress!,bytesPerRow: image.width * 4) }
        if texture.mipmapLevelCount > 1 {
            guard let command = queue.makeCommandBuffer(), let blit = command.makeBlitCommandEncoder() else { throw FigureError.invalid(String(localized: "rigAsset.error.pendantTextureAlloc", defaultValue: "无法分配挂件纹理")) }
            blit.generateMipmaps(for: texture); blit.endEncoding(); command.commit(); command.waitUntilCompleted()
            guard command.status == .completed else { throw FigureError.invalid(String(localized: "rigAsset.error.pendantTextureAlloc", defaultValue: "无法分配挂件纹理")) }
        }
        return (texture,SIMD4(0,0,Double(image.width) / Double(across),Double(image.height) / Double(down)))
    }

    /// How many of her modelled arms' pictures are uploaded now (for tests).
    var armPicturesUploaded: Int { arms?.uploaded ?? 0 }
    /// How many times one of them has been uploaded, all told (for tests).
    var armPictureUploads: Int { arms?.uploads ?? 0 }
    /// Her surface for the light as last drawn (for tests).
    var lightSurfaceTexture: MTLTexture? { lightSurface }

    private func armView() throws -> Arm3D.View {
        if let arms { return arms }
        let made = try Arm3D.View(device: device,frameColor: .bgra8Unorm,frameStencil: .stencil8,canvasSamples: Self.samples)
        arms = made
        return made
    }

    private func makeLightGPU() throws -> (light: MTLRenderPipelineState, level: MTLRenderPipelineState, none: MTLTexture) {
        let library = try device.makeLibrary(source: RigLightShaders.source,options: nil)
        func pipeline(_ fragment: String) throws -> MTLRenderPipelineState {
            let p = MTLRenderPipelineDescriptor(); p.vertexFunction = library.makeFunction(name: "fullVertex"); p.fragmentFunction = library.makeFunction(name: fragment)
            // Blending off: every pixel is written.
            p.colorAttachments[0].pixelFormat = .bgra8Unorm
            return try device.makeRenderPipelineState(descriptor: p)
        }
        let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm,width: 1,height: 1,mipmapped: false); d.usage = [.shaderRead]; d.storageMode = .shared
        guard let none = device.makeTexture(descriptor: d) else { throw FigureError.invalid(String(localized: "rigAsset.error.lightAlloc", defaultValue: "无法分配光照纹理")) }
        none.replace(region: MTLRegionMake2D(0,0,1,1),mipmapLevel: 0,withBytes: [UInt8](repeating: 0,count: 4),bytesPerRow: 4)
        return (try pipeline("lightFragment"),try pipeline("levelFragment"),none)
    }

    /// Her light (as it is now) over `frame`, premultiplied BGRA with mip levels to make, onto `target`, without her
    /// surface: the light pass alone, for setting beside another port's over the same frame.
    func lightOnly(frame: MTLTexture, onto target: MTLTexture, time: Double, commandBuffer: MTLCommandBuffer) throws {
        if lightGPU == nil { lightGPU = try makeLightGPU() }
        try paintLight(copy: frame,surface: nil,onto: target,gpu: lightGPU!,light: lighting.now,time: time,commandBuffer: commandBuffer)
    }

    /// lightPass.ts paint: the copy's and her surface's mip levels made, then the lit frame written onto `target`.
    private func paintLight(copy: MTLTexture, surface: MTLTexture?, onto target: MTLTexture, gpu: (light: MTLRenderPipelineState, level: MTLRenderPipelineState, none: MTLTexture),
                            light: RigFigureLight, time: Double, commandBuffer: MTLCommandBuffer) throws {
        let unavailable = FigureError.invalid(String(localized: "rigAsset.error.metalSceneEncoder", defaultValue: "Metal 场景编码器不可用"))
        for texture in [copy] + (surface.map { [$0] } ?? []) where texture.mipmapLevelCount > 1 {
            for level in 1..<texture.mipmapLevelCount {
                let p = MTLRenderPassDescriptor(); p.colorAttachments[0].texture = texture; p.colorAttachments[0].level = level
                p.colorAttachments[0].loadAction = .dontCare; p.colorAttachments[0].storeAction = .store
                guard let e = commandBuffer.makeRenderCommandEncoder(descriptor: p),
                      let above = texture.makeTextureView(pixelFormat: texture.pixelFormat,textureType: .type2D,levels: (level - 1)..<level,slices: 0..<1) else { throw unavailable }
                e.setRenderPipelineState(gpu.level); e.setFragmentTexture(above,index: 0)
                e.drawPrimitives(type: .triangle,vertexStart: 0,vertexCount: 3); e.endEncoding()
            }
        }
        var uniforms = light.uniforms(width: Double(copy.width),height: Double(copy.height),surface: surface != nil,time: time)
        let p = MTLRenderPassDescriptor(); p.colorAttachments[0].texture = target
        p.colorAttachments[0].loadAction = .dontCare; p.colorAttachments[0].storeAction = .store
        guard let e = commandBuffer.makeRenderCommandEncoder(descriptor: p) else { throw unavailable }
        e.setRenderPipelineState(gpu.light)
        e.setFragmentBytes(&uniforms,length: uniforms.count * 4,index: 0)
        e.setFragmentTexture(copy,index: 0); e.setFragmentTexture(surface ?? gpu.none,index: 1)
        e.drawPrimitives(type: .triangle,vertexStart: 0,vertexCount: 3); e.endEncoding()
    }
}
