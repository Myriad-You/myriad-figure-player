import Foundation
import Metal

/// Draws a modelled gesture arm with Metal (`Arm3DView`, `arm3dTarget.ts`; rust/src/arm3d/view.rs): into a target of its
/// own (four samples, with depth and stencil), the gap shadow between the fingers over it, then onto her canvas (as many
/// samples as hers, upside down as she is drawn there: `RigSceneRenderer.samples`); and marks where her upper arm is, for
/// what is drawn over it to be drawn again there. On her surface for the light, as kept, one sample the right way up.
///
/// Each draw sets its uniforms itself (`setVertexBytes`, `setFragmentBytes`), where the Rust port writes them into one
/// buffer of blocks first: no arm is left out for want of room.
extension Arm3D {
    @MainActor final class View {
        /// `ARM3D_STENCIL`: a stencil bit of her own frame: the upper arm.
        static let stencil: UInt32 = 16
        /// The arm's target is drawn with this many samples.
        static let samples = 4
        nonisolated static let color = MTLPixelFormat.rgba8Unorm
        /// The arm's own depth and stencil (the Rust port's `DEPTH`).
        static let depth = MTLPixelFormat.depth32Float_stencil8

        /// One draw's `Arm` uniforms, field by field as `Arm3D.Shaders` lays them out (44 float4).
        struct U {
            var v = [SIMD4<Float>](repeating: .zero, count: 44)
            mutating func set(_ slot: Int, _ x: Double, _ y: Double, _ z: Double, _ w: Double) {
                v[slot] = SIMD4(Float(x), Float(y), Float(z), Float(w))
            }
            mutating func set(_ slot: Int, _ s: SIMD4<Double>) { set(slot, s.x, s.y, s.z, s.w) }
            mutating func at(_ slot: Int, _ k: Int, _ value: Double) { v[slot][k] = Float(value) }
        }

        // Where each field lies in `U`.
        static let size = 0, a = 1, solid = 2, maskRect = 3, b = 4, band = 5, bandB = 6, bandC = 7, c = 8, elbowOn = 9, line = 10
        static let groundRect = 11, toDrawn0 = 12, toDrawn1 = 13, h = 14, i = 15, lit = 16, shade = 17, wrist = 18, fullMap = 19
        static let picMap = 20, j = 21, row0 = 22, row1 = 23, axis = 24, pixel = 25, k = 26, holeTone = 27, skin = 28, tone = 29
        static let sides = 30, foot = 31, rows = 39, toFore = 40, upper = 41, groundBone = 42, away = 43

        /// `rows` for what is drawn into the arm's own target: upside down, its rows up from the bottom as GL's framebuffer
        /// has them (the web's arm target, as ANGLE lays it in Metal's memory).
        static let targetRows = -1.0
        /// `rows` for what is drawn into her frame the right way up (her surface as kept), its rows down from the top.
        static let frameRows = 1.0
        /// `rows` for what is drawn `into` a target: all but her surface as kept are drawn upside down, the arm's own
        /// targets as the web's arm target and her canvas as the web's canvas, as ANGLE lays both in Metal's memory.
        static func rows(_ into: Into) -> Double { into == .frame ? frameRows : targetRows }

        /// Which way a front face winds drawn `into` a target: turned over by its rows (`rows`), the way round it winds is too.
        static func frontFace(_ into: Into) -> MTLWinding { into == .frame ? .counterClockwise : .clockwise }

        /// The hand's box on the arm's target (`drawGap`'s `box`): canvas `x0`…`x1`, `y0`…`y1` out by `pad`, `toBuffer`
        /// target pixels to a canvas one, on a `width`×`height` target whose rows count up from the bottom; nil where nothing
        /// of it is on the target.
        static func handBox(x0: Double, y0: Double, x1: Double, y1: Double, pad: Double, toBuffer: Double, width: Int, height: Int) -> MTLScissorRect? {
            func at(_ v: Double) -> Int { v.isNaN ? 0 : Int(Swift.min(Swift.max(v, 0), 1e9)) }
            let bx0 = at(((x0 - pad) * toBuffer).rounded(.down))
            let bx1 = Swift.min(at(((x1 + pad) * toBuffer).rounded(.up)), width)
            let by0 = at((Double(height) - (y1 + pad) * toBuffer).rounded(.down))
            let by1 = Swift.min(at((Double(height) - (y0 - pad) * toBuffer).rounded(.up)), height)
            return bx1 > bx0 && by1 > by0 ? MTLScissorRect(x: bx0, y: by0, width: bx1 - bx0, height: by1 - by0) : nil
        }

        /// What a draw does with depth and stencil.
        enum Ds: Hashable {
            /// Depth tested and written (the tube's surfaces, the wrist's among them).
            case depth
            /// Neither (pictures laid on).
            case off
            /// The hand, depth tested and written as the tube's surfaces are, marks the stencil where it is drawn
            /// (reference 1): `drawHand` sets the stencil test on, the depth test left on.
            case markHand
            /// Only where the hand is not (stencil ≠ 1).
            case notHand
            /// Her frame's upper arm mark: written with the reference given, colour untouched.
            case markArm
            /// Only where her upper arm's bit is set (the hand marked on her surface).
            case onArm
        }

        enum Blend: Hashable {
            case over
            /// `DST_ALPHA, ONE_MINUS_SRC_ALPHA` on colour, keeping alpha: only over what is drawn.
            case overDrawn
            case none
            case mark
        }

        enum Program: Hashable {
            case sleeve, hand, held, whole, gap, gap2, composite
            /// Laid on her surface for the light, flat at an arm's height.
            case surfaceArm
            /// Laid on her surface for the light, flat at a hand's height.
            case surfaceHand
        }

        /// Drawn into the four-sample target, a one-sample one, her canvas (with her frame's formats and samples, upside
        /// down), or her surface as kept (her frame's formats, one sample, the right way up).
        enum Into: Hashable { case msaa, plain, canvas, frame }

        struct Key: Hashable {
            var program: Program
            var blend: Blend
            var into: Into
        }

        /// The arm's own target (`Arm3DTarget`): its four-sample colour with depth and stencil, what it resolves to, the
        /// gap's mask, and the hand's cover.
        private struct Target {
            var width: Int, height: Int
            var msaa: MTLTexture, depth: MTLTexture, resolved: MTLTexture, mask: MTLTexture, cover: MTLTexture
        }

        /// A mesh's buffers and how many indices.
        struct Gpu {
            var vertices: MTLBuffer
            var indices: MTLBuffer
            var count: Int
        }

        /// The marks a drawn arm leaves on her frame's stencil.
        struct Marks {
            var up: (u: U, gpu: Gpu)
            var low: (u: U, gpu: Gpu)
            /// The portrait's own arm laid under it, hanging: its picture, and as the others.
            var rest: (textures: [MTLTexture], u: U, gpu: Gpu)?
        }

        /// Its hand and wrist as they mark a stencil: their uniforms and their meshes.
        struct HandMark {
            var u: U
            var wrist: Gpu
            var hand: Gpu
        }

        /// An arm rendered into its own target, ready to lay on her.
        struct Pass {
            /// Laid on her surface as kept (her canvas's origin in it, its rows down from the top).
            var composite: U
            /// Where her canvas starts in her frame drawn upside down, its rows up from the bottom.
            var canvasOrigin: P2
            var resolved: MTLTexture
            var sleeveTextures: [MTLTexture]
            var handTextures: [MTLTexture]
            var marks: Marks?
            var handMark: HandMark?
            /// The drawn hand laid where the modelled one is not, as it marks her surface and what stands in
            /// front of the upper arm: its uniforms and textures.
            var wholeMark: (u: U, textures: [MTLTexture])?
        }

        let device: MTLDevice
        /// Where a picture's mip levels are made (`upload`).
        private let queue: MTLCommandQueue
        private let library: MTLLibrary
        private let frameColor: MTLPixelFormat, frameStencil: MTLPixelFormat, canvasSamples: Int
        private var pipelines: [Key: MTLRenderPipelineState] = [:]
        private var states: [Ds: MTLDepthStencilState] = [:]
        /// What could not be made, not asked for again each frame.
        private var failed: Set<Key> = [], failedStates: Set<Ds> = []
        /// Every pipeline an arm is drawn with: made when the view is.
        private static let keys: [Key] = [
            Key(program: .sleeve, blend: .over, into: .msaa), Key(program: .held, blend: .over, into: .msaa),
            Key(program: .held, blend: .overDrawn, into: .msaa), Key(program: .hand, blend: .over, into: .msaa),
            Key(program: .whole, blend: .over, into: .msaa), Key(program: .hand, blend: .none, into: .plain),
            Key(program: .whole, blend: .none, into: .plain), Key(program: .gap, blend: .none, into: .plain),
            Key(program: .gap2, blend: .over, into: .plain), Key(program: .composite, blend: .over, into: .canvas),
            Key(program: .sleeve, blend: .mark, into: .canvas), Key(program: .hand, blend: .mark, into: .canvas),
            Key(program: .sleeve, blend: .mark, into: .frame), Key(program: .hand, blend: .mark, into: .frame),
            Key(program: .surfaceArm, blend: .over, into: .frame), Key(program: .surfaceHand, blend: .over, into: .frame),
            Key(program: .whole, blend: .mark, into: .canvas), Key(program: .whole, blend: .mark, into: .frame),
            Key(program: .held, blend: .mark, into: .canvas), Key(program: .held, blend: .mark, into: .frame),
        ]
        private let repeatSampler: MTLSamplerState, clampSampler: MTLSamplerState
        private var textures: [UInt64: MTLTexture] = [:]
        /// How many pictures have been uploaded, all told.
        private(set) var uploads = 0
        private let blank: MTLTexture
        private var target: Target?
        /// How far she is lifted for glasses that add light to the room, as her layers are.
        var glow: Float = 0

        /// For a frame of `frameColor` whose stencil is `frameStencil` (a stencil-only format), her canvas drawn with
        /// `canvasSamples` a pixel.
        init(device: MTLDevice, frameColor: MTLPixelFormat, frameStencil: MTLPixelFormat, canvasSamples: Int) throws {
            self.device = device
            guard let queue = device.makeCommandQueue() else { throw FigureError.invalid("arm3d queue") }
            self.queue = queue
            self.frameColor = frameColor
            self.frameStencil = frameStencil
            self.canvasSamples = canvasSamples
            library = try device.makeLibrary(source: Shaders.source, options: nil)
            func sampler(_ u: MTLSamplerAddressMode, _ aniso: Int) throws -> MTLSamplerState {
                let d = MTLSamplerDescriptor()
                d.sAddressMode = u; d.tAddressMode = .clampToEdge
                d.minFilter = .linear; d.magFilter = .linear; d.mipFilter = .linear
                d.maxAnisotropy = aniso
                guard let s = device.makeSamplerState(descriptor: d) else { throw FigureError.invalid("arm3d sampler") }
                return s
            }
            // (Seen slanting round the sleeve's sides its texture is squeezed one way only.)
            repeatSampler = try sampler(.repeat, 8)
            clampSampler = try sampler(.clampToEdge, 1)
            let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: Self.color, width: 1, height: 1, mipmapped: false)
            d.usage = [.shaderRead]; d.storageMode = .shared
            guard let blank = device.makeTexture(descriptor: d) else { throw FigureError.invalid("arm3d blank") }
            blank.replace(region: MTLRegionMake2D(0, 0, 1, 1), mipmapLevel: 0, withBytes: [UInt8](repeating: 0, count: 4), bytesPerRow: 4)
            self.blank = blank
            for key in Self.keys { _ = pipeline(key) }
            for ds in [Ds.depth, .off, .markHand, .notHand, .markArm, .onArm] { _ = state(ds) }
        }

        private func pipeline(_ key: Key) -> MTLRenderPipelineState? {
            if let p = pipelines[key] { return p }
            if failed.contains(key) { return nil }
            let (vs, fs): (String, String) = switch key.program {
            case .sleeve: ("sleeveVertex", "sleeveFragment")
            case .hand: ("handVertex", "handFragment")
            case .held: ("heldVertex", "heldFragment")
            case .whole: ("fullVertex", "wholeFragment")
            case .gap: ("fullVertex", "gapFragment")
            case .gap2: ("fullVertex", "gap2Fragment")
            case .composite: ("fullVertex", "compositeFragment")
            case .surfaceArm: ("fullVertex", "surfaceArmFragment")
            case .surfaceHand: ("fullVertex", "surfaceHandFragment")
            }
            let p = MTLRenderPipelineDescriptor()
            p.vertexFunction = library.makeFunction(name: vs)
            p.fragmentFunction = library.makeFunction(name: fs)
            let c = p.colorAttachments[0]!
            switch key.into {
            case .msaa:
                c.pixelFormat = Self.color
                p.depthAttachmentPixelFormat = Self.depth; p.stencilAttachmentPixelFormat = Self.depth
                p.rasterSampleCount = Self.samples
            case .plain:
                c.pixelFormat = Self.color
            case .canvas:
                c.pixelFormat = frameColor
                p.stencilAttachmentPixelFormat = frameStencil
                p.rasterSampleCount = canvasSamples
            case .frame:
                c.pixelFormat = frameColor
                p.stencilAttachmentPixelFormat = frameStencil
            }
            switch key.blend {
            case .over:
                c.isBlendingEnabled = true
                c.sourceRGBBlendFactor = .one; c.sourceAlphaBlendFactor = .one
                c.destinationRGBBlendFactor = .oneMinusSourceAlpha; c.destinationAlphaBlendFactor = .oneMinusSourceAlpha
            case .overDrawn:
                c.isBlendingEnabled = true
                c.sourceRGBBlendFactor = .destinationAlpha; c.destinationRGBBlendFactor = .oneMinusSourceAlpha
                c.sourceAlphaBlendFactor = .zero; c.destinationAlphaBlendFactor = .one
            case .none: break
            case .mark: c.writeMask = []
            }
            guard let made = try? device.makeRenderPipelineState(descriptor: p) else { failed.insert(key); return nil }
            pipelines[key] = made
            return made
        }

        /// How a draw of `ds` tests depth, and whether it writes it: the tube's surfaces and the hand (`drawHand` turns the
        /// stencil test on for the hand, the depth test left on) as `LEQUAL`; nothing else reads depth.
        nonisolated static func depthTest(_ ds: Ds) -> (MTLCompareFunction, Bool) {
            ds == .depth || ds == .markHand ? (.lessEqual, true) : (.always, false)
        }

        private func state(_ ds: Ds) -> MTLDepthStencilState? {
            if let s = states[ds] { return s }
            if failedStates.contains(ds) { return nil }
            let d = MTLDepthStencilDescriptor()
            (d.depthCompareFunction, d.isDepthWriteEnabled) = Self.depthTest(ds)
            let s = MTLStencilDescriptor()
            s.stencilFailureOperation = .keep; s.depthFailureOperation = .keep
            switch ds {
            case .markHand: s.stencilCompareFunction = .always; s.depthStencilPassOperation = .replace; s.readMask = 0xff; s.writeMask = 0xff
            case .notHand: s.stencilCompareFunction = .notEqual; s.depthStencilPassOperation = .keep; s.readMask = 0xff; s.writeMask = 0
            case .markArm: s.stencilCompareFunction = .always; s.depthStencilPassOperation = .replace; s.readMask = Self.stencil; s.writeMask = Self.stencil
            case .onArm: s.stencilCompareFunction = .equal; s.depthStencilPassOperation = .keep; s.readMask = Self.stencil; s.writeMask = 0
            case .depth, .off: s.stencilCompareFunction = .always; s.depthStencilPassOperation = .keep; s.readMask = 0xff; s.writeMask = 0
            }
            d.frontFaceStencil = s; d.backFaceStencil = s
            guard let made = device.makeDepthStencilState(descriptor: d) else { failedStates.insert(ds); return nil }
            states[ds] = made
            return made
        }

        /// Sets the pipeline for `program` (its depth and stencil as `ds` has them, unless drawn into a one-sample
        /// target, which has neither), culling front faces with `cull`. False if it could not be made.
        private func use(_ e: MTLRenderCommandEncoder, _ program: Program, cull: Bool = false, _ ds: Ds, _ blend: Blend, _ into: Into) -> Bool {
            guard let p = pipeline(Key(program: program, blend: blend, into: into)) else { return false }
            e.setRenderPipelineState(p)
            if into != .plain {
                guard let s = state(ds) else { return false }
                e.setDepthStencilState(s)
            }
            e.setFrontFacing(Self.frontFace(into))
            e.setCullMode(cull ? .front : .none)
            return true
        }

        /// A picture's texture, uploaded the first time it is drawn (`upload`).
        func texture(_ tex: Tex) -> MTLTexture? {
            if let t = textures[tex.id] { return t }
            guard let t = Self.upload(tex, device: device, queue: queue) else { return nil }
            textures[tex.id] = t
            uploads += 1
            return t
        }

        /// A picture as `fillArm3DTexture` makes it: its pixels as level 0 and, mipmapped, every level under it made on
        /// the GPU as the reference player's `generateMipmap` makes them (as the atlas's are, `RigSceneRenderer`). Each
        /// level there is the one above sampled bilinearly at its texels' centres, not a 2 × 2 mean of it: where a level
        /// above is odd across the two drift apart by up to a texel at its far side, and the hand's edges and outline are
        /// read from its levels 1.5–3 (rust/src/arm3d/view.rs `upload`). Waits for the levels to be made.
        nonisolated static func upload(_ tex: Tex, device: MTLDevice, queue: MTLCommandQueue) -> MTLTexture? {
            guard tex.width > 0, tex.height > 0, tex.pixels.count >= tex.width * tex.height * 4 else { return nil }
            func made(mip: Bool) -> MTLTexture? {
                let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: color, width: tex.width, height: tex.height, mipmapped: mip)
                d.usage = [.shaderRead]; d.storageMode = .shared
                guard let t = device.makeTexture(descriptor: d) else { return nil }
                tex.pixels.withUnsafeBytes { t.replace(region: MTLRegionMake2D(0, 0, tex.width, tex.height), mipmapLevel: 0, withBytes: $0.baseAddress!, bytesPerRow: tex.width * 4) }
                return t
            }
            guard let t = made(mip: tex.mip) else { return nil }
            guard t.mipmapLevelCount > 1 else { return t }
            if let command = queue.makeCommandBuffer(), let blit = command.makeBlitCommandEncoder() {
                blit.generateMipmaps(for: t); blit.endEncoding(); command.commit(); command.waitUntilCompleted()
                if command.status == .completed { return t }
            }
            // Its levels not made: its own pixels alone (sharper drawn small), rather than unwritten levels or no texture.
            return made(mip: false)
        }

        /// Forgets the pictures not among `live` (her arms' as bound, `Arm3D.Arms.pictures`): those of what she wore
        /// before. One of hers stays uploaded whether or not a frame draws it (another gesture raised, her arms down,
        /// no arm drawn), so raised again it is not made anew.
        func keep(_ live: Set<UInt64>) {
            guard textures.keys.contains(where: { !live.contains($0) }) else { return }
            textures = textures.filter { live.contains($0.key) }
        }

        /// How many pictures are uploaded now.
        var uploaded: Int { textures.count }

        private func ensureTarget(_ width: Int, _ height: Int) -> Target? {
            if let t = target, t.width == width, t.height == height { return t }
            func make(_ format: MTLPixelFormat, _ samples: Int, _ binding: Bool) -> MTLTexture? {
                let d = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: format, width: width, height: height, mipmapped: false)
                if samples > 1 { d.textureType = .type2DMultisample; d.sampleCount = samples }
                d.usage = binding ? [.renderTarget, .shaderRead] : [.renderTarget]
                d.storageMode = .private
                return device.makeTexture(descriptor: d)
            }
            guard let msaa = make(Self.color, Self.samples, false), let depth = make(Self.depth, Self.samples, false),
                  let resolved = make(Self.color, 1, true), let mask = make(Self.color, 1, true), let cover = make(Self.color, 1, true) else { return nil }
            let t = Target(width: width, height: height, msaa: msaa, depth: depth, resolved: resolved, mask: mask, cover: cover)
            target = t
            return t
        }

        private func bind(_ e: MTLRenderCommandEncoder, _ textures: [MTLTexture]) {
            for b in 0..<12 { e.setFragmentTexture(b < textures.count ? textures[b] : blank, index: b) }
            e.setFragmentSamplerState(repeatSampler, index: 0)
            e.setFragmentSamplerState(clampSampler, index: 1)
        }

        private func uniforms(_ e: MTLRenderCommandEncoder, _ u: U) {
            u.v.withUnsafeBytes { raw in
                e.setVertexBytes(raw.baseAddress!, length: raw.count, index: 1)
                e.setFragmentBytes(raw.baseAddress!, length: raw.count, index: 0)
            }
        }

        private func draw(_ e: MTLRenderCommandEncoder, _ gpu: Gpu) {
            if gpu.count == 0 { return }
            e.setVertexBuffer(gpu.vertices, offset: 0, index: 0)
            e.drawIndexedPrimitives(type: .triangle, indexCount: gpu.count, indexType: .uint32, indexBuffer: gpu.indices, indexBufferOffset: 0)
        }

        private func full(_ e: MTLRenderCommandEncoder) { e.drawPrimitives(type: .triangle, vertexStart: 0, vertexCount: 3) }

        /// The arm of `draw` into its own target, ready to be laid on her (`draw`, up to the composite); `size` is her
        /// canvas's size in the frame, `origin` where it starts there, rows down from the top, `canvasOrigin` where with
        /// her frame drawn upside down, rows up from the bottom. With `surface`, it is to be laid on her surface for the
        /// light as well, its hand marked there.
        func render(_ draw: Draw, width: Int, height: Int, origin: P2, canvasOrigin: P2, surface: Bool, commands: MTLCommandBuffer) -> Pass? {
            guard width > 0, height > 0, let t = ensureTarget(width, height) else { return nil }
            let bound = draw.bound
            let frame = draw.frame
            let px = bound.px
            let d = bound.shape
            let pose = liftForearm(d, frame.pose)
            let view = frame.view
            // (Drawn into the arm's own target, upside down; `onFrame` for what is drawn into her frame.)
            func common(_ u: inout U) {
                u.set(Self.size, view.x, view.y, 0, 6000 * px)
                u.at(Self.a, 0, 0)
                u.at(Self.rows, 0, Self.targetRows)
            }
            func onFrame(_ u: inout U) { u.at(Self.rows, 0, Self.frameRows) }
            // The sleeve as posed, its elbow turned the way it was last frame (afresh once it hangs).
            let near: Double? = frame.hanging >= 1 ? nil : draw.twist
            let sleeve = sleeveMesh(d, pose, rest: frame.hanging, px: px, near: near)
            bound.elbowTwist.value = sleeve.twist
            // How far between gestures, eased out over the last of the way. (A bust's palm only: a standing figure's is
            // laid on its lead gesture's hand.)
            let between = smoothstep(0, 0.3, frame.switching)
            let hand = handMesh(d, pose, palm: bound.palm, drawn: between > 0 && d.restHand == nil ? (bound.drawnHand, between) : nil)
            let wrist = wristMesh(d, pose, rest: frame.hanging)
            let line = d.line / 255 * 0.85
            // Sleeve uniforms.
            var s = U()
            common(&s)
            let (_, _, ru, over) = wristOverUpper(d, pose)
            s.at(Self.a, 1, over * ru * 2.5)
            s.at(Self.a, 2, frame.hanging)
            s.at(Self.a, 3, frame.unlined)
            s.set(Self.maskRect, bound.maskRect)
            s.set(Self.b, 0.26, d.restEnd, bareFromElbow(d) ? 0.5 : 1, d.restCuff == nil ? 0 : 1)
            func band(_ b: Bound) -> V3 {
                Arm3D.band(b.lifted == nil ? nil : b.shape.restBand, over: b.shape.restOver)
            }
            let mine = band(bound)
            s.set(Self.band, mine.x, mine.y, mine.z, bound.ink ?? armInk)
            let also: [(bound: Bound, much: Double)]
            if let a = frame.also, a.count >= 2 { also = [a[0], a[1]] } else { also = [(bound, 0), (bound, 0)] }
            let bb = band(also[0].bound), bc = band(also[1].bound)
            s.set(Self.bandB, bb.x, bb.y, bb.z, 0)
            s.set(Self.bandC, bc.x, bc.y, bc.z, 0)
            var groundOn = P2.zero
            if let clip = bound.groundClip, let held = frame.held, let to = held.toDrawn, to.count >= 6 {
                s.set(Self.groundRect, clip.rect)
                s.set(Self.toDrawn0, to[0], to[1], to[2], 0)
                s.set(Self.toDrawn1, to[3], to[4], to[5], 0)
                let raised = bound.shape.raised, side = Arm3D.upperSide(raised.s, raised.e, raised.w)
                s.set(Self.toFore, Arm3D.boneCarry(pose.e, pose.w, raised.e, raised.w))
                s.set(Self.upper, side.x, side.y, side.z, 0)
                groundOn = P2(held.near, held.exact)
            } else {
                s.set(Self.groundRect, 0, 0, 1, 1)
                s.set(Self.toDrawn0, 1, 0, 0, 0)
                s.set(Self.toDrawn1, 0, 1, 0, 0)
                s.set(Self.toFore, 1, 0, 0, 0)
            }
            let drawnArm = d.raised
            s.set(Self.groundBone, drawnArm.s.x, drawnArm.s.y, drawnArm.e.x, drawnArm.e.y)
            // (A bust's: how far about the drawn upper arm its cut starts closing in; a figure's is faded in.)
            if d.flatHand { s.set(Self.away, 0, 0, 1.2 * (d.radius.max() ?? 0), 1) }
            s.set(Self.skin, d.skin.x / 255, d.skin.y / 255, d.skin.z / 255, 0)
            s.set(Self.shade, d.shade.x / 255, d.shade.y / 255, d.shade.z / 255, 0)
            s.set(Self.c, also[0].much, also[1].much, groundOn.x, groundOn.y)
            s.set(Self.elbowOn, bound.elbow != nil ? 1 : 0, also[0].bound.elbow != nil ? 1 : 0, also[1].bound.elbow != nil ? 1 : 0, 0)
            s.set(Self.line, line.x, line.y, line.z, 1)
            var sleeveOutline = s
            sleeveOutline.at(Self.size, 2, 1.6 * px)
            sleeveOutline.set(Self.solid, line.x, line.y, line.z, 2)
            let sleeveFill = s
            // Hand uniforms.
            var h = U()
            common(&h)
            let fold = bareFromElbow(d) ? over * ru * 2.5 : 0
            h.at(Self.a, 1, fold)
            let n = hand.pos.count / 3
            let fits = bound.handPic.count == n * 2
            let hangs = fits && (bound.handHang.map { $0.uv.count == n * 2 } ?? false)
            h.set(Self.h, frame.hanging, frame.restNear, hangs ? 1 : 0, frame.handRest)
            let flat = d.flatHand
            let exact1 = handExactness(bound.drawnHand, pose.hand, px: px, full: 1, none: 4, flat: flat)
            let exact2 = handExactness(bound.drawnHand, pose.hand, px: px, full: 2, none: 12, flat: flat)
            h.set(Self.i, frame.rest?.much ?? 0, exact1, exact2, bound.full != nil ? 1 : 0)
            h.set(Self.lit, d.skin.x / 255, d.skin.y / 255, d.skin.z / 255, d.restCuff == nil ? 0 : 1)
            // Between gestures, how far the hand has gone from its picture's (`uUnworn`).
            let unworn = between > 0 ? (1 - handExactness(bound.drawnHand, pose.hand, px: px, full: 2, none: 40)) * between : 0
            h.set(Self.shade, d.shade.x / 255 * 0.97, d.shade.y / 255 * 0.97, d.shade.z / 255 * 0.97, unworn)
            h.set(Self.wrist, bound.wristTone.x, bound.wristTone.y, bound.wristTone.z, flat ? 1 - frame.hanging : 0)
            let away = Arm3D.away(d, drawn: bound.drawnHand, pose, exact: frame.held?.exact ?? 0, hanging: frame.hanging)
            h.set(Self.away, away.x, away.y, 0, 0)
            h.set(Self.fullMap, bound.fullMap)
            h.set(Self.line, line.x, line.y, line.z, 1)
            let skinLine = line * 0.35 + d.shade / 255 * 0.55
            var handOutline = h
            handOutline.at(Self.size, 2, 1.6 * px * 0.6)
            handOutline.set(Self.solid, skinLine.x, skinLine.y, skinLine.z, 1)
            handOutline.at(Self.a, 0, len(sub(pose.hand[9], pose.hand[0])) * 0.1)
            let handFill = h
            // Textures.
            func tex(_ p: Tex) -> MTLTexture { texture(p) ?? blank }
            let sleeveT = tex(bound.sleeve)
            let maskT = tex(bound.armMask)
            let liftedT = tex(bound.lifted ?? bound.sleeve)
            let groundT = bound.groundClip.map { tex($0.tex) } ?? maskT
            let capT = tex(bound.cap ?? bound.armMask)
            let sleeveB = tex(also[0].bound.sleeve)
            let liftedB = tex(also[0].bound.lifted ?? also[0].bound.sleeve)
            let sleeveC = tex(also[1].bound.sleeve)
            let liftedC = tex(also[1].bound.lifted ?? also[1].bound.sleeve)
            let elbowT = tex(bound.elbow ?? bound.sleeve)
            let elbowB = tex(also[0].bound.elbow ?? also[0].bound.sleeve)
            let elbowC = tex(also[1].bound.elbow ?? also[1].bound.sleeve)
            let handT = tex(bound.hand)
            let drawnT = tex(bound.drawn)
            let fullT = tex(bound.full ?? bound.hand)
            let sleeveGroup = [sleeveT, maskT, liftedT, groundT, capT, sleeveB, liftedB, sleeveC, liftedC, elbowT, elbowB, elbowC]
            let handGroup = [handT, maskT, drawnT, fullT]
            // Meshes.
            guard let sleeveGpu = sleeveBuffers(sleeve, sleeve.idx, with: (bound, frame)) else { return nil }
            // Each picture of the wrist as far as it was made for this wrist: a forearm modelled bare raised but not
            // hanging (or the other way) has a wrist of other rings in each.
            let wristN = wrist.pos.count / 3 * 2
            let wristPic = Arm3D.wristPic(bound, count: wristN / 2, pose, hanging: frame.hanging)
            let wristHang = bound.wristHangPic.count == wristN ? (bound.wristHangPic, bound.wristHangWt) : nil
            guard let wristGpu = handBuffers(wrist, pic: wristPic, hang: wristHang),
                  let handGpu = handBuffers(hand, pic: fits ? (bound.handPic, bound.handWt) : nil, hang: hangs ? bound.handHang : nil) else { return nil }
            let held = frame.held.flatMap { $0.near > 0.004 ? $0 : nil }
            // The portrait's arm as it hangs, laid under the tube, near its rest.
            var rest: (gpu: Gpu, u: U)?
            if let r = frame.rest, let gpu = heldBuffers(r.corners.map { Float($0) }, [0, 0, 1, 0, 1, 1, 0, 1], [0, 1, 2, 0, 2, 3]) {
                var u = U()
                common(&u)
                u.set(Self.line, 0, 0, 0, r.much)
                rest = (gpu, u)
            }
            let restGroup = [tex(bound.restArm.tex)]
            // The gesture's drawing of its upper arm, held: over the sleeve, then beside it.
            var heldParts: [(Tex, Blend, Double, Ds)] = []
            if let hh = held, let picture = bound.held {
                heldParts.append((picture, .overDrawn, hh.near, .off))
                if let beside = bound.heldBeside { heldParts.append((beside, .over, hh.near, .off)) }
            }
            var foreParts: [(Tex, Blend, Double, Ds)] = []
            if let hh = held, let fore = bound.heldFore {
                foreParts.append((fore, .over, hh.near, .notHand))
                if let front = bound.heldForeFront, hh.exact > 0.004 { foreParts.append((front, .over, hh.exact, .notHand)) }
            }
            var laid: [(textures: [MTLTexture], gpu: Gpu, u: U, blend: Blend, ds: Ds)] = []
            for (picture, blend, alpha, ds) in heldParts + foreParts {
                guard let hh = held, let gpu = heldBuffers(hh.pos, hh.uv, hh.idx) else { continue }
                var u = U()
                common(&u)
                u.set(Self.line, 0, 0, 0, alpha)
                laid.append(([tex(picture)], gpu, u, blend, ds))
            }
            let heldCount = laid.count - foreParts.count
            // The whole drawn hand, in the drawn shape and raised, where the modelled one is not.
            let exact = bound.full != nil ? exact1 * Swift.max(held?.near ?? 0, flat ? smoothstep(0, 0.3, 1 - frame.hanging) : 0) : 0
            let fit = exact > 0 ? similarity2D(pose.hand, bound.drawnHand) : nil
            func wholeU(_ solid: Bool) -> U? {
                guard let fit else { return nil }
                var u = U()
                u.set(Self.fullMap, bound.fullMap)
                u.set(Self.picMap, bound.drawnPic)
                u.set(Self.j, view.x / Double(width), view.y / Double(height), Double(height), solid ? 1 : 0)
                u.set(Self.row0, fit.0.x, fit.0.y, fit.0.z, 0)
                u.set(Self.row1, fit.1.x, fit.1.y, fit.1.z, 0)
                u.at(Self.i, 1, exact)
                u.set(Self.away, away.x, flat ? 1 : 0, 0, 0)
                let w = bound.drawnHand
                u.set(Self.axis, w[0].x, w[0].y, w[9].x - w[0].x, w[9].y - w[0].y)
                return u
            }
            let wholeGroup = [handT, fullT]
            let whole = wholeU(false)
            // The gap pass's own uniforms.
            let hs = len(sub(pose.hand[9], pose.hand[0]))
            let toBuffer = Double(width) / view.x
            var x0 = Double.infinity, y0 = Double.infinity, x1 = -Double.infinity, y1 = -Double.infinity
            for k in stride(from: 0, to: hand.pos.count - 2, by: 3) {
                x0 = Swift.min(x0, hand.pos[k]); x1 = Swift.max(x1, hand.pos[k])
                y0 = Swift.min(y0, hand.pos[k + 1]); y1 = Swift.max(y1, hand.pos[k + 1])
            }
            func scissor(_ pad: Double) -> MTLScissorRect? {
                Self.handBox(x0: x0, y0: y0, x1: x1, y1: y1, pad: pad, toBuffer: toBuffer, width: width, height: height)
            }
            let inner = scissor(hs * 0.4), outer = scissor(hs * 0.4 + 14 * px)
            let step = (px * toBuffer / Double(width), px * toBuffer / Double(height))
            let hole = (d.shade * 0.7 + d.skin * 0.3) / 255
            let tone = (d.shade * 0.55 + d.line * 0.45) / 255
            var coverU = U()
            common(&coverU)
            coverU.set(Self.solid, 1, 1, 1, 1)
            coverU.set(Self.line, 0, 0, 0, 1)
            let wholeSolid = wholeU(true)
            var gapU = U()
            gapU.set(Self.pixel, 1 / Double(width), 1 / Double(height), step.0, step.1)
            gapU.set(Self.k, Swift.max(hs / px * 0.03, 1.5), hs / px * 0.25, 0, 0)
            gapU.set(Self.holeTone, hole.x, hole.y, hole.z, 0)
            gapU.set(Self.skin, d.skin.x / 255, d.skin.y / 255, d.skin.z / 255, 0)
            gapU.set(Self.tone, tone.x, tone.y, tone.z, 0)
            // The composite's.
            var comp = U()
            comp.set(Self.pixel, 1 / Double(width), 1 / Double(height), 0, 0)
            comp.set(Self.j, view.x / Double(width), view.y / Double(height), 0, 0)
            let feet = Array(frame.foot.prefix(16))
            comp.set(Self.k, 0, 0, Double(feet.count), Double(glow))
            for (k, f) in feet.enumerated() {
                comp.v[Self.foot + k / 2][(k % 2) * 2] = Float(f.x)
                comp.v[Self.foot + k / 2][(k % 2) * 2 + 1] = Float(f.y)
            }
            comp.set(Self.sides, Swift.max(frame.sides.x, -1e9), Swift.min(frame.sides.y, 1e9), origin.x, origin.y)
            comp.set(Self.line, 0, 0, 0, frame.presence)
            comp.at(Self.rows, 0, Self.frameRows)
            // The upper arm's mark on her frame (`markUpperArm`), when what is drawn over it is to be drawn again there, or
            // a cloth lifted off her with it is drawn over it, or it wears a piece the forearm may be folded in front of.
            var markU: (up: U, low: U)?
            if !draw.leaving && (!draw.front.isEmpty || !draw.cloths.isEmpty || !draw.carried.upper.isEmpty) {
                var mu = U()
                common(&mu)
                onFrame(&mu)
                mu.at(Self.a, 2, 0)
                mu.set(Self.b, 0.0001, d.restEnd, 1, 0)
                mu.set(Self.solid, 1, 1, 1, 1)
                mu.v[Self.groundRect] = s.v[Self.groundRect]
                mu.v[Self.toDrawn0] = s.v[Self.toDrawn0]
                mu.v[Self.toDrawn1] = s.v[Self.toDrawn1]
                mu.v[Self.toFore] = s.v[Self.toFore]
                mu.v[Self.upper] = s.v[Self.upper]
                mu.v[Self.groundBone] = s.v[Self.groundBone]
                mu.v[Self.away] = s.v[Self.away]
                mu.at(Self.c, 2, groundOn.x)
                mu.at(Self.c, 3, groundOn.y)
                var up = mu
                up.at(Self.size, 2, 2 * px)
                markU = (up, mu)
            }
            // Its hand and wrist, solid, pushed a pixel toward the eye: what marks her stencil there (`markUpperArm`'s
            // last step, `markArm3DHand`).
            var handMarkU: U?
            if markU != nil || surface {
                var hu = U()
                common(&hu)
                onFrame(&hu)
                hu.at(Self.size, 2, px)
                hu.set(Self.solid, 1, 1, 1, 1)
                hu.set(Self.line, 0, 0, 0, 1)
                handMarkU = hu
            }
            // And the drawn hand laid where the modelled one is not.
            var wholeMark: (u: U, textures: [MTLTexture])?
            if handMarkU != nil, var u = wholeU(true) {
                onFrame(&u)
                u.at(Self.sides, 2, origin.x)
                u.at(Self.sides, 3, origin.y)
                wholeMark = (u, wholeGroup)
            }
            // Into the arm's own target.
            let p = MTLRenderPassDescriptor()
            p.colorAttachments[0].texture = t.msaa
            p.colorAttachments[0].resolveTexture = t.resolved
            p.colorAttachments[0].loadAction = .clear
            p.colorAttachments[0].clearColor = MTLClearColorMake(0, 0, 0, 0)
            p.colorAttachments[0].storeAction = .multisampleResolve
            p.depthAttachment.texture = t.depth
            p.depthAttachment.loadAction = .clear; p.depthAttachment.clearDepth = 1; p.depthAttachment.storeAction = .dontCare
            p.stencilAttachment.texture = t.depth
            p.stencilAttachment.loadAction = .clear; p.stencilAttachment.clearStencil = 0; p.stencilAttachment.storeAction = .dontCare
            guard let e = commands.makeRenderCommandEncoder(descriptor: p) else { return nil }
            e.label = "arm3d"
            if let rest, use(e, .held, .off, .over, .msaa) {
                bind(e, restGroup)
                uniforms(e, rest.u)
                self.draw(e, rest.gpu)
            }
            // The sleeve: its outline first (back faces pushed out), then itself.
            bind(e, sleeveGroup)
            if use(e, .sleeve, cull: true, .depth, .over, .msaa) {
                uniforms(e, sleeveOutline)
                self.draw(e, sleeveGpu)
            }
            if use(e, .sleeve, .depth, .over, .msaa) {
                uniforms(e, sleeveFill)
                self.draw(e, sleeveGpu)
            }
            // The drawing held over the sleeve and beside it.
            for part in laid.prefix(heldCount) where use(e, .held, part.ds, part.blend, .msaa) {
                bind(e, part.textures)
                uniforms(e, part.u)
                self.draw(e, part.gpu)
            }
            // The wrist and hand: both outlines first, then both fills; the hand marks the stencil.
            e.setStencilReferenceValue(1)
            bind(e, handGroup)
            for (u, cull) in [(handOutline, true), (handFill, false)] {
                uniforms(e, u)
                if use(e, .hand, cull: cull, .depth, .over, .msaa) { self.draw(e, wristGpu) }
                if use(e, .hand, cull: cull, .markHand, .over, .msaa) { self.draw(e, handGpu) }
            }
            // The drawn forearm held still, wherever the modelled hand is not.
            for part in laid.dropFirst(heldCount) where use(e, .held, part.ds, part.blend, .msaa) {
                bind(e, part.textures)
                uniforms(e, part.u)
                self.draw(e, part.gpu)
            }
            // Held as drawn, the whole drawn hand wherever the modelled one is not.
            if let whole, use(e, .whole, .notHand, .over, .msaa) {
                bind(e, wholeGroup)
                uniforms(e, whole)
                full(e)
            }
            e.endEncoding()
            // The gap shadow and small holes, within the hand's box (`drawGap`).
            if let inner, let outer {
                func plain(_ texture: MTLTexture, clear: Bool, _ label: String) -> MTLRenderCommandEncoder? {
                    let p = MTLRenderPassDescriptor()
                    p.colorAttachments[0].texture = texture
                    p.colorAttachments[0].loadAction = clear ? .clear : .load
                    p.colorAttachments[0].clearColor = MTLClearColorMake(0, 0, 0, 0)
                    p.colorAttachments[0].storeAction = .store
                    let e = commands.makeRenderCommandEncoder(descriptor: p)
                    e?.label = label
                    return e
                }
                if let e = plain(t.cover, clear: true, "arm3d cover") {
                    e.setScissorRect(outer)
                    if use(e, .hand, .off, .none, .plain) {
                        bind(e, handGroup)
                        uniforms(e, coverU)
                        self.draw(e, wristGpu)
                        self.draw(e, handGpu)
                    }
                    if let wholeSolid, use(e, .whole, .off, .none, .plain) {
                        bind(e, wholeGroup)
                        uniforms(e, wholeSolid)
                        full(e)
                    }
                    e.endEncoding()
                }
                if let e = plain(t.mask, clear: true, "arm3d gap") {
                    e.setScissorRect(outer)
                    if use(e, .gap, .off, .none, .plain) {
                        bind(e, [t.resolved, t.cover])
                        uniforms(e, gapU)
                        full(e)
                    }
                    e.endEncoding()
                }
                if let e = plain(t.resolved, clear: false, "arm3d gap over") {
                    e.setScissorRect(inner)
                    if use(e, .gap2, .off, .over, .plain) {
                        bind(e, [t.mask])
                        uniforms(e, gapU)
                        full(e)
                    }
                    e.endEncoding()
                }
            }
            var marks: Marks?
            if let markU {
                let hung = Self.hungBehind(d, frame)
                let upRows = Self.markRows(sleeve, frame, bound.restArm.points, pose, hung: hung, up: true)
                let lowRows = Self.markRows(sleeve, frame, bound.restArm.points, pose, hung: hung, up: false)
                if let up = sleeveBuffers(sleeve, upRows, with: nil), let low = sleeveBuffers(sleeve, lowRows, with: nil) {
                    marks = Marks(up: (markU.up, up), low: (markU.low, low))
                    // The portrait's own arm laid under it, all of it behind what the portrait draws there.
                    if hung >= 1, let rest, let r = frame.rest, r.much > 0.5 {
                        var ru = U()
                        common(&ru)
                        onFrame(&ru)
                        ru.set(Self.solid, 0, 0, 0, 0.5)
                        ru.set(Self.line, 0, 0, 0, 1)
                        marks?.rest = (restGroup, ru, rest.gpu)
                    }
                }
            }
            var handMark: HandMark?
            if let handMarkU, let w = handBuffers(wrist, pic: nil, hang: nil), let hm = handBuffers(hand, pic: nil, hang: nil) {
                handMark = HandMark(u: handMarkU, wrist: w, hand: hm)
            }
            return Pass(composite: comp, canvasOrigin: canvasOrigin, resolved: t.resolved, sleeveTextures: sleeveGroup, handTextures: handGroup, marks: marks, handMark: handMark, wholeMark: wholeMark)
        }

        /// Lays the arm rendered last onto her canvas (`e` open on it, upside down, her canvas's viewport set).
        func composite(_ e: MTLRenderCommandEncoder, _ arm: Pass) {
            guard use(e, .composite, .off, .over, .canvas) else { return }
            bind(e, [arm.resolved])
            var u = arm.composite
            u.at(Self.rows, 0, Self.rows(.canvas))
            u.at(Self.sides, 2, arm.canvasOrigin.x)
            u.at(Self.sides, 3, arm.canvasOrigin.y)
            uniforms(e, u)
            full(e)
        }

        /// `markUpperArm`: the stencil bit set where her upper arm is (with `upper`; else only where it was set before),
        /// less where the forearm or hand crosses it; on her canvas or her surface as kept (`into`).
        func mark(_ e: MTLRenderCommandEncoder, _ arm: Pass, upper: Bool, into: Into) {
            guard let m = arm.marks, let h = arm.handMark else { return }
            func drawn(_ u: U) -> U {
                var u = u
                u.at(Self.rows, 0, Self.rows(into))
                return u
            }
            if upper, let rest = m.rest, use(e, .held, .markArm, .mark, into) {
                e.setStencilReferenceValue(Self.stencil)
                bind(e, rest.textures)
                uniforms(e, drawn(rest.u))
                draw(e, rest.gpu)
            }
            guard use(e, .sleeve, .markArm, .mark, into) else { return }
            bind(e, arm.sleeveTextures)
            if upper {
                e.setStencilReferenceValue(Self.stencil)
                uniforms(e, drawn(m.up.u))
                draw(e, m.up.gpu)
            }
            e.setStencilReferenceValue(0)
            uniforms(e, drawn(m.low.u))
            draw(e, m.low.gpu)
            guard use(e, .hand, .markArm, .mark, into) else { return }
            bind(e, arm.handTextures)
            uniforms(e, drawn(h.u))
            draw(e, h.wrist)
            draw(e, h.hand)
            // And the drawn hand laid where the modelled one is not: a fingertip that is the drawing's alone would be under
            // the coat.
            if let whole = arm.wholeMark, use(e, .whole, .markArm, .mark, into) {
                var u = drawn(whole.u)
                if into != .frame {
                    u.at(Self.sides, 2, arm.canvasOrigin.x)
                    u.at(Self.sides, 3, arm.canvasOrigin.y)
                }
                bind(e, whole.textures)
                uniforms(e, u)
                full(e)
            }
        }

        /// Lays the arm rendered last on her surface for the light (`e` open on it with its stencil cleared, her canvas's
        /// viewport set): flat at an arm's height, and again where its hand and wrist are (the drawn hand laid where the
        /// modelled one is not too) at a hand's, what lies behind it no part of its surface.
        func layOnSurface(_ e: MTLRenderCommandEncoder, _ arm: Pass) {
            guard use(e, .surfaceArm, .off, .over, .frame) else { return }
            bind(e, [arm.resolved])
            uniforms(e, arm.composite)
            full(e)
            guard let h = arm.handMark else { return }
            e.setStencilReferenceValue(Self.stencil)
            guard use(e, .hand, .markArm, .mark, .frame) else { return }
            bind(e, arm.handTextures)
            uniforms(e, h.u)
            draw(e, h.wrist)
            draw(e, h.hand)
            if let whole = arm.wholeMark, use(e, .whole, .markArm, .mark, .frame) {
                bind(e, whole.textures)
                uniforms(e, whole.u)
                full(e)
            }
            guard use(e, .surfaceHand, .onArm, .over, .frame) else { return }
            bind(e, [arm.resolved])
            uniforms(e, arm.composite)
            full(e)
        }

        // MARK: Buffers

        /// The attributes `parts` give (each its values and how many to a vertex), side by side in each of `n` vertices.
        private func buffer(_ n: Int, _ parts: [([Float], Int)]) -> MTLBuffer? {
            let per = parts.reduce(0) { $0 + $1.1 }
            var data = [Float](repeating: 0, count: Swift.max(n * per, 4))
            var at = 0
            for i in 0..<n {
                for (values, k) in parts {
                    for c in 0..<k {
                        let src = i * k + c
                        data[at] = src < values.count ? values[src] : 0
                        at += 1
                    }
                }
            }
            return device.makeBuffer(bytes: data, length: data.count * 4, options: .storageModeShared)
        }

        private func indexBuffer(_ idx: [UInt32]) -> (MTLBuffer, Int)? {
            let data: [UInt32] = idx.isEmpty ? [0, 0, 0] : idx
            guard let b = device.makeBuffer(bytes: data, length: data.count * 4, options: .storageModeShared) else { return nil }
            return (b, idx.count)
        }

        private static func floats(_ v: [Double]) -> [Float] { v.map { Float($0) } }

        /// `drawSleeve`'s attributes: positions, normals, uv, where the hanging sleeve has each point on her canvas (points
        /// past the elbow, where they are now), and the elbow's own places; its triangles `idx`.
        private func sleeveBuffers(_ m: Mesh, _ idx: [UInt32], with: (Bound, Frame)?) -> Gpu? {
            let n = m.pos.count / 3
            var pic = [Float](repeating: 0, count: n * 2)
            if let (bound, frame) = with {
                let given = bound.hangPic
                let k = Swift.min(given.count, n * 2)
                for i in 0..<k { pic[i] = given[i] }
                for i in stride(from: given.count / 2, to: n, by: 1) {
                    pic[i * 2] = Float(m.pos[i * 3] / frame.view.x)
                    pic[i * 2 + 1] = Float(m.pos[i * 3 + 1] / frame.view.y)
                }
            }
            let own = m.own.map(Self.floats) ?? [Float](repeating: 0, count: n * 2)
            guard let (indices, count) = indexBuffer(idx),
                  let vertices = buffer(n, [(Self.floats(m.pos), 3), (Self.floats(m.nrm), 3), (Self.floats(m.uv), 2), (pic, 2), (own, 2)]) else { return nil }
            return Gpu(vertices: vertices, indices: indices, count: count)
        }

        /// `sendPart`: `drawHand`'s attributes, where a hand's points lie on its pictures and how much each shows there,
        /// as drawn and hanging; a picture not given, nothing of it.
        private func handBuffers(_ m: Mesh, pic: ([Float], [Float])?, hang: ([Float], [Float])?) -> Gpu? {
            let n = m.pos.count / 3
            let zeros2 = [Float](repeating: 0, count: n * 2), zeros1 = [Float](repeating: 0, count: n)
            let (p, wt) = pic ?? (zeros2, zeros1)
            let (hp, hw) = hang ?? (zeros2, zeros1)
            let along = m.along.map(Self.floats) ?? zeros1
            let face = m.face.map(Self.floats) ?? zeros1
            guard let (indices, count) = indexBuffer(m.idx),
                  let vertices = buffer(n, [(Self.floats(m.pos), 3), (Self.floats(m.nrm), 3), (Self.floats(m.uv), 2), (p, 2), (wt, 1), (hp, 2), (hw, 1), (along, 1), (face, 1)])
            else { return nil }
            return Gpu(vertices: vertices, indices: indices, count: count)
        }

        private func heldBuffers(_ pos: [Float], _ uv: [Float], _ idx: [UInt32]) -> Gpu? {
            guard let (indices, count) = indexBuffer(idx), let vertices = buffer(pos.count / 2, [(pos, 2), (uv, 2)]) else { return nil }
            return Gpu(vertices: vertices, indices: indices, count: count)
        }

        /// How far a bust's arm is behind what the portrait draws over its arm all the way down, as drawn: hanging. (Come out
        /// in front below the elbow, its sleeve would step over the coat's side as she leans.)
        private static func hungBehind(_ shape: Shape, _ frame: Frame) -> Double {
            shape.restFore == nil ? smoothstep(0.93, 1, frame.hanging) : 0
        }

        /// The sleeve's triangles `markUpperArm` marks: by the v they wear, the upper arm (`up`: as far down as it stays
        /// the portrait's) or what clears the mark below the elbow.
        static func markRows(_ sleeve: Mesh, _ frame: Frame, _ restAt: [Double], _ pose: Pose, hung: Double, up: Bool) -> [UInt32] {
            guard restAt.count >= 4 else { return [] }
            let was = (restAt[2] - restAt[0], restAt[3] - restAt[1])
            let moved = hypot(pose.e.x - pose.s.x - was.0, pose.e.y - pose.s.y - was.1) / Swift.max(hypot(was.0, was.1), 1e-6)
            let stays = (1 - smoothstep(0.08, 0.3, moved)) * smoothstep(0, 0.05, 1 - frame.hanging) * smoothstep(0.3, 0.6, frame.hanging)
            let down = 0.36 + 0.14 * stays
            let (lo, hi) = up ? (-Double.infinity, down + (1.2 - down) * hung) : (Swift.max(0.5, 1.2 * hung), Double.infinity)
            let gained = sleeve.gained ?? Int.max
            var keep: [UInt32] = []
            var k = 0
            while k + 2 < sleeve.idx.count {
                let v = k < gained || frame.hanging >= 1 ? sleeve.uv[Int(sleeve.idx[k]) * 2 + 1] : 0.5
                if v >= lo && v < hi { keep.append(contentsOf: sleeve.idx[k..<k + 3]) }
                k += 3
            }
            return keep
        }
    }
}
