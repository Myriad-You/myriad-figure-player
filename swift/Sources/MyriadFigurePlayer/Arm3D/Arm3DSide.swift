import Foundation

/// One side's arm as a 3D model (`Arm3DSide`, `arm3dArm.ts`; rust/src/arm3d/side.rs): always the arm on that side,
/// hanging too, raised to whichever of its gestures is wanted, one at a time. Bound once from her layers (its pictures
/// made on the CPU, `Tex`), stepped each frame, and handed to the renderer as a `Bound` and a `Frame` to draw.
///
/// The cloths her layers in front of a standing figure's arm of one look draw over it are cut out at bind and stepped
/// with it each frame (`ClothLayer`).
extension Arm3D {
    /// `CUFF`, `WEAR`: a bust's sleeve slides to the gesture turned to's cuff, and turns into its sleeve, in about this
    /// long. `HANDOVER`: a standing figure's modelled arm comes in over its drawn one, and goes, in this long. `SWITCH`:
    /// one gesture's picture gives way to another's. `STAYED`: how long an arm has hung before the portrait's arm is all
    /// there again.
    fileprivate static let cuffTime = 0.1, wearTime = 0.35, handoverTime = 0.12, switchTime = 0.14, stayedTime = 0.3

    /// What of her a side is bound from (`Figure`): her layers as they rest, in the order they are drawn, their meshes,
    /// her atlas.
    struct Figure: Sendable {
        var layers: [RigPlaybackDocument.Layer]
        /// Where each layer's pixels are in `atlas`, in its pixels (x, y, w, h): its own `atlas` times the atlas's size
        /// (a piece cut out at load, where it was drawn in its host).
        var regions: [SIMD4<Double>]
        /// Each layer's vertices at rest, and its triangles (the layer's own indices).
        var rest: [[SIMD2<Float>]]
        var indices: [[UInt32]]
        /// The atlas she is taken from, premultiplied: as the package gives it, nothing patched into it (as the web reads
        /// its image, `bindSteps`'s `read` and `from`).
        var atlas: AtlasPixels
        var canvas: P2
        /// Layers drawn as ordinary pictures (`renderKind` `ordinary`: not her neck, nor an eye white or an iris).
        var ordinary: [Bool]
        /// The pieces cut out of a layer she shared, each drawn from pixels of its own (`createCutTexture`, their
        /// `ownTexture`).
        var cutPieces: Set<Int> = []
        /// The layers that swing on their own (`piecePhysics`, `earwearPhysics`): a split garment's piece, what hangs from
        /// where it is held. The picture's foot is not followed by them (`arm3DFootOf`).
        var swinging: Set<Int> = []
        /// The atlas as her renderer draws it, its patches on, the size of `atlas`: what a cloth is cut from
        /// (`Arm3DClothGpu`'s texture, arm3dClothLayer.ts:92). None: `atlas`.
        var drawn: AtlasPixels? = nil
        /// What each of her arms wears that is a layer of its own ([L, R]).
        var carried: [[RigCarriedPiece]] = [[], []]

        /// `withoutCarried`: drawn over the arm wherever it is, what her arms wear is not baked into its pictures too, nor
        /// followed: it lies nowhere, as no picture.
        func withoutCarried() -> Figure {
            var figure = self
            figure.carried = RigCarriedPiece.of(layers)
            for piece in figure.carried.joined() { figure.ordinary[piece.layer] = false; figure.rest[piece.layer] = [] }
            return figure
        }
        /// Whether her arms wear layer `i`.
        func wears(_ i: Int) -> Bool { carried.joined().contains { $0.layer == i } }

        /// `Arm3DSourceLayer`: layer `i` as it lies at rest and where its pixels are in the atlas.
        func source(_ i: Int) -> SourceLayer {
            let l = layers[i]
            return SourceLayer(x: l.x, y: l.y, w: l.w, h: l.h, atlas: regions[i])
        }

        /// `readLayerPixels`: the layer's own pixels from the atlas, straight (as the Rust port reads them, byte for
        /// byte: its corner and size rounded, cut at the atlas's edge, none if nothing is left).
        func pixels(_ i: Int) -> (pixels: [UInt8], width: Int, height: Int)? {
            let r = regions[i]
            let aw = atlas.width, ah = atlas.height
            let x0 = asIndex(r[0].rounded()), y0 = asIndex(r[1].rounded())
            let w = Swift.min(asIndex(r[2].rounded()), aw > x0 ? aw - x0 : 0)
            let h = Swift.min(asIndex(r[3].rounded()), ah > y0 ? ah - y0 : 0)
            if w == 0 || h == 0 { return nil }
            var out = [UInt8](repeating: 0, count: w * h * 4)
            let from = atlas.pixels
            for y in 0..<h {
                for x in 0..<w {
                    let i = ((y0 + y) * aw + x0 + x) * 4
                    let a = UInt32(from[i + 3])
                    let o = (y * w + x) * 4
                    for c in 0..<3 {
                        out[o + c] = a == 0 ? 0 : UInt8(Swift.min((UInt32(from[i + c]) * 255 + a / 2) / a, 255))
                    }
                    out[o + 3] = from[i + 3]
                }
            }
            return (out, w, h)
        }

        func compose(_ layers: [Int], _ rect: Rect, size: (Double, Double)?, blur: Double) -> Picture {
            Arm3D.compose(atlas, layers.map(source), rect, size: size, blurBy: blur)
        }
    }

    /// A vertex of a layer, followed: where it is now against where it rests (`Followed`).
    struct Followed: Equatable, Sendable {
        var layer: Int
        var vertex: Int
    }

    /// `elbowTwist`: which way round an elbow was last drawn turned, for the next frame's drawing to keep to. Written by the
    /// renderer, read as the next frame is made; copies of her scene share it.
    final class ElbowTwist: @unchecked Sendable {
        private let lock = NSLock()
        private var turned: Double?
        init(_ turned: Double? = nil) { self.turned = turned }
        var value: Double? {
            get { lock.lock(); defer { lock.unlock() }; return turned }
            set { lock.lock(); defer { lock.unlock() }; turned = newValue }
        }
    }

    /// `Arm3DBound`: one gesture's arm, bound: its model, its pictures and where they lie. One object, so that what
    /// draws it can tell the same arm in the same pictures from another (`Arc::ptr_eq`); its pictures read through it.
    @dynamicMemberLookup
    final class Bound: Sendable {
        struct Parts: Sendable {
            var shape: Shape
            var px: Double
            var sleeve: Tex
            var lifted: Tex?
            var hand: Tex
            var drawn: Tex
            var full: Tex?
            var fullMap: SIMD4<Double>
            var drawnPic: SIMD4<Double>
            var armMask: Tex
            var cap: Tex?
            var maskRect: SIMD4<Double>
            var handPic: [Float], handWt: [Float]
            var wristPic: [Float], wristWt: [Float]
            var wristHangPic: [Float], wristHangWt: [Float]
            var handHang: (uv: [Float], wt: [Float])?
            var hangPic: [Float]
            var palm: [P2]?
            var wristTone: V3
            var ink: Double?
            var elbow: Tex?
            var drawnHand: [V3]
            /// Its elbow and wrist at the drawn pose.
            var drawnFore: (e: V3, w: V3)
            /// Its own cuff: `shape`'s is where the sleeve ends now, on its way from another gesture's.
            var drawnCuff: Double
            var held: Tex?
            var heldBeside: Tex?
            var heldFore: Tex?
            var heldForeFront: Tex?
            /// The cut over the drawing's ground and its rect on the canvas (x, y, w, h).
            var groundClip: (tex: Tex, rect: SIMD4<Double>)?
            /// The portrait's arm as it hangs, its rect on the canvas, and the arm's points (`armPoints`) as it lies there.
            var restArm: (tex: Tex, rect: SIMD4<Double>, points: [Double])
            /// The gesture it is of.
            var gesture: String
            /// Which way round its elbow was last drawn turned, one for the gesture whatever sleeve it wears meanwhile.
            var elbowTwist = ElbowTwist()
        }

        let parts: Parts
        init(_ parts: Parts) { self.parts = parts }
        subscript<T>(dynamicMember key: KeyPath<Parts, T>) -> T { parts[keyPath: key] }

        /// Every picture it is drawn with.
        var pictures: [Tex] {
            let p = parts
            return [p.sleeve, p.hand, p.drawn, p.armMask, p.restArm.tex]
                + [p.lifted, p.full, p.cap, p.elbow, p.held, p.heldBeside, p.heldFore, p.heldForeFront, p.groundClip?.tex].compactMap { $0 }
        }
    }

    /// The drawing laid on as held (`held`): the gesture layer's mesh where it is drawn this frame, its texture places,
    /// how near the arm is held to the drawing, and the map back to it.
    struct Held: Sendable {
        var pos: [Float]
        var uv: [Float]
        var idx: [UInt32]
        var near: Double
        var exact: Double
        /// `[a, b, c, d, e, f]` (`affineFit`).
        var toDrawn: [Double]?
    }

    /// `Arm3DFrame`: what the renderer draws of one arm this frame.
    struct Frame: Sendable {
        var pose: Pose
        var presence: Double
        var handRest: Double
        var hanging: Double
        var restNear: Double
        var unlined: Double
        var view: P2
        var foot: [P2]
        /// How far her picture's cut edges reach, left and right (±∞ for a side not cut).
        var sides: P2
        var held: Held?
        /// The portrait's arm laid where the arm hangs: its rect's corners on the canvas (x, y by four), and how much.
        var rest: (corners: [Double], much: Double)?
        /// A bust's sleeve on its way between gestures: other gestures' drawings and how much of each.
        var also: [(bound: Bound, much: Double)]?
        /// `switching`: on its way from one gesture to another, how much of the way is left; 0 else.
        var switching: Double
    }

    /// Whether the arm takes the picture of the gesture it is going to (`drawn`, its hand as drawn) before it is there:
    /// once the last one's is all gone from it (`near`, and `off`, how far its hand still is that one's), and not while
    /// it still shows the face the last one did and this one does not (the new drawing laid on it would be the wrong way
    /// round, its palm a slab past the fingers).
    static func takesPicture(near: Double, off: () -> Double, drawn: [V3], hand: [V3]) -> Bool {
        near <= 0.004 && off() <= 0.004 && sameFace(drawn, hand)
    }

    /// `switching`: on its way from one gesture to another, how much of the way is left; 0 at rest in one, and while
    /// aiming (an aimed hand is its drawing grown or shrunk with the reach, its own picture all the way).
    static func switching(_ transit: Transit, aiming: Bool) -> Double { transit.idle || aiming ? 0 : transit.left() }

    /// `out`: which way is out from her body for this arm: 1 the picture's right, −1 its left.
    static func outOf(_ d: Shape, _ width: Double) -> Double { d.rest.s.x < width / 2 ? -1 : 1 }

    /// One gesture of the side (`Gesture`).
    struct Gesture: Sendable {
        var layer: Int
        /// Its layer's box on the canvas.
        var src: SIMD4<Double>
        var gesture: String
        var bound: Bound
        var motion: Motion
        var touch: Followed?
        var order: Int
        var near: Double
        var exact: Double
        var cuff: Double
        /// Where its hand is held off where it is drawn (`armVariant.held`); none held as drawn.
        var held: HeldOff?
        var own: Wear

        /// `heldPicture`: its layer's vertices in its picture, as they rest in its box.
        func heldUV(_ rest: [SIMD2<Float>]) -> [Float] {
            rest.flatMap { (at: SIMD2<Float>) -> [Float] in
                let x = (Double(at.x) - src[0]) / src[2], y = (Double(at.y) - src[1]) / src[3]
                return [Float(x), Float(y)]
            }
        }
    }

    /// Her layers where she is drawn this frame: each layer's vertices now (none for one not drawn), at rest, and its
    /// triangles, and her body's lean and lift as her shader puts them on (`arm3DOnBody`).
    struct Placed {
        var positions: [[SIMD2<Float>]?]
        var rest: [[SIMD2<Float>]]
        var indices: [[UInt32]]
        var onBody: (V3) -> V3
    }

    /// What the drawn arm a modelled one stands for does this frame (`ArmRig` and its turns).
    struct Swing {
        var scale: Double
        var elbow: Bool
        var wrist: Bool
        var drape: Bool
        /// `[arm, drape, forearm, hand]`.
        var angles: SIMD4<Double>
        /// The drawn arm's drape weight at a height (`armDrapeWeight`).
        var drapeWeight: (Double) -> Double
    }

    /// `trialPixel`: the trial drew the figure 540 wide.
    fileprivate static func trialPixel(_ canvas: P2) -> Double { canvas.x / 540 }

    fileprivate static func smooth01(_ x: Double) -> Double { smoothstep(0, 1, x) }

    /// `Arm3DSide`.
    struct Side: Sendable {
        private(set) var gestures: [Gesture] = []
        private var shown: Int?
        private var oneLook = false
        private var bustLook = false
        private var wear: [Double] = []
        private var cuff: Double?
        private var hangCuff = 1.0
        private var rests: Int?
        private var hangs: Int?
        private var worn: Int?
        private var led: Int?
        private var wanted: String?
        private var shoulder: Followed?
        private var foot: [Followed] = []
        private var sides: [[Followed]] = [[], []]
        /// The layers (by place) whose vertices it follows: its shoulder, the picture's foot and cut sides (arm3DFollow),
        /// as bound.
        private(set) var followedLayers: Set<Int> = []
        /// What the portrait draws in front of the upper arm, drawn again there.
        private(set) var front: [Int] = []
        /// Her drawn arm on this side, and pieces cut out of it.
        private(set) var bases: [Int]
        private(set) var pieces: [Int]
        /// The pieces it wears, layers of their own, each with the bone it goes with (`Arm3D.carried`).
        private var pieceBones: [(layer: Int, bone: Bone)] = []
        /// This frame's transform (`layerTransform`) of each while the arm is shown; none while it is not.
        private(set) var carrying: [(layer: Int, transform: [Float])] = []
        private var pose: Pose?
        private var restNear = 1.0
        private var restWhole = 1.0
        private var restStayed = 1.0
        private var unlined = 1.0
        /// How far a bust's gesture layers are faded out from under an arm put off its drawing (`bared`), as of the last frame.
        private var bared = 0.0
        /// How far its hand has gone with the face it is drawn on (`onFace`), and how far it had where its transit set out from.
        private var faced = P2.zero
        private var facedFrom = P2.zero
        /// The arm's bones as the portrait hung it, as it would hang now on the canvas, and how far it hangs (`hangSleeves`):
        /// a bust's, as of the last frame it was posed.
        private var hung: (was: Bones, now: Bones, hanging: Double)?
        private var time: Double?
        private var dt = 0.0
        private var presence = 1.0
        /// The side raises a gesture this arm has no model of: it hangs, then leaves her to her drawn arm (`standAside`).
        var aside = false
        /// `gone`: stood aside, and wholly out.
        var gone: Bool { aside && presence <= 0 }
        /// `aimAsked`: whether it is asked to put its hand somewhere (`aimAt`).
        var aimAsked: Bool { aim != nil }
        private var lastTime: Double?
        private var aim: Aim?
        private var aiming = false
        private var aimTurn = 0.0
        private var aimLast: Aim?
        private var transit = Transit()
        private var turned = false
        private var leaving: (gesture: Int, time: Double)?
        private var stance: Stance?
        let canvas: P2
        /// Each gesture layer's own picture: the body its arm leaves bare.
        private(set) var owns: [(layer: Int, picture: Tex)] = []
        /// The drawn arm's layer the gesture layers are drawn after.
        private(set) var host: Int?
        /// Every picture its arms and its gesture layers are drawn with, as bound.
        var pictures: Set<UInt64> {
            Set(gestures.flatMap { $0.bound.pictures.map(\.id) } + owns.map { $0.picture.id } + cloths.flatMap { [$0.piece.id, $0.without.id] })
        }
        /// The cloths her layers in front of the arm draw over it, cut out to go with it (a standing figure's of one
        /// look).
        private(set) var cloths: [ClothLayer] = []

        private init(canvas: P2, bases: [Int], pieces: [Int]) {
            self.canvas = canvas
            self.bases = bases
            self.pieces = pieces
        }

        /// `bind`: the side `code` (`L`, `R`) of her figure, if its gesture arms carry a model and at least one binds;
        /// none raises them flat.
        static func bind(_ figure: Figure, _ code: String) -> Side? {
            let layers = figure.layers
            func on(_ l: RigPlaybackDocument.Layer) -> Bool { l.side == code }
            let bases = layers.indices.filter { layers[$0].role == "handwear" && on(layers[$0]) }
            var models: [(layer: Int, model: ArmModel)] = []
            for i in layers.indices where layers[i].role == "arm-variant" && on(layers[i]) {
                guard let json = layers[i].armVariant?.value?.model, let model = ArmModel.read(json) else { continue }
                models.append((i, model))
            }
            if models.isEmpty || bases.isEmpty { return nil }
            let names = Set(bases.map { layers[$0].name })
            // A standing figure's arm pieces (a charm cut from the sleeve) go with its drawn arm.
            let figureArm = models.contains { $0.model.restFore != nil }
            let pieces = figureArm ? layers.indices.filter { i in layers[i].cutFrom.map { names.contains($0) } ?? false } : []
            var side = Side(canvas: figure.canvas, bases: bases, pieces: pieces)
            side.bindGestures(figure, models)
            side.carry(figure.carried[code == "R" ? 1 : 0])
            return side.gestures.isEmpty ? nil : side
        }

        /// A standing figure's gesture waiting for the one sleeve all of them wear to be baked.
        private struct Waiting {
            var lead: Bool
            var shape: Shape
            var px: Double
            var tone: V3
            var passes: [[BakePass]]
            var made: (Tex, Tex?, V3) -> Gesture
        }

        /// Each point's place as a share of the canvas.
        private static func shares(_ pos: [Double], _ canvas: P2) -> [Float] {
            var out: [Float] = []
            out.reserveCapacity(pos.count / 3 * 2)
            for i in stride(from: 0, to: pos.count, by: 3) {
                out.append(Float(pos[i] / canvas.x))
                out.append(Float(pos[i + 1] / canvas.y))
            }
            return out
        }

        /// The box about points, `pad` out, to whole pixels on the canvas.
        private static func box(_ all: [[Double]], pad: Double, _ canvas: P2) -> Rect {
            var x0 = Double.infinity, y0 = Double.infinity, x1 = -Double.infinity, y1 = -Double.infinity
            for pos in all {
                for i in stride(from: 0, to: pos.count, by: 3) {
                    x0 = fmin(x0, pos[i]); x1 = fmax(x1, pos[i])
                    y0 = fmin(y0, pos[i + 1]); y1 = fmax(y1, pos[i + 1])
                }
            }
            let rx = fmax((x0 - pad).rounded(.down), 0)
            let ry = fmax((y0 - pad).rounded(.down), 0)
            return Rect(x: rx, y: ry, w: fmax(fmin((x1 + pad).rounded(.up), canvas.x) - rx, 1), h: fmax(fmin((y1 + pad).rounded(.up), canvas.y) - ry, 1))
        }

        /// The portrait's arm, whole where it is drawn and nowhere else; and its cap, where that is what shows of the portrait.
        private static func sift(_ arm: inout [UInt8], _ cap: inout [UInt8], _ wholePixels: [UInt8], capped: Bool, standing: Bool) {
            for i in stride(from: 0, to: wholePixels.count, by: 4) {
                let drawn = arm[i + 3] >= 128
                if capped {
                    var off = 0
                    for c in 0..<3 { off += abs(Int(wholePixels[i + c]) - Int(cap[i + c])) }
                    cap[i + 3] = cap[i + 3] >= 128 && off < 48 ? 255 : 0
                    if cap[i + 3] == 0 { for c in 0..<3 { cap[i + c] = wholePixels[i + c] } }
                }
                if !standing || !drawn { for c in 0..<3 { arm[i + c] = wholePixels[i + c] } }
                arm[i + 3] = drawn ? 255 : 0
            }
        }

        /// What a bust's elbow is baked from: its gesture's drawing, as it lies and from up the forearm.
        private static func elbowPasses(_ key: BakeSource, _ rect: SIMD4<Double>, _ shape: Shape, _ raised: Pose, _ over: (from: P2, to: P2, r: Double), _ inset: Double) -> [BakePass] {
            var list = [BakePass(src: key, rect: rect, pose: raised, rest: 0, minFace: -2, maskFrom: 0, vmax: 2, over: over, inset: inset)]
            // Turned past what it drew of the elbow, the forearm's cloth (from up it).
            for along in elbowFrom {
                let aside = sleeveAside(shape, raised.e, raised.w, 0.5 + 0.5 * fmin(along / fmax(shape.cuff, 1e-6), 1), 0)
                list.append(BakePass(src: key, rect: rect, pose: raised, rest: 0, minFace: -2, maskFrom: 0, vmax: 2, over: nil, inset: inset,
                                     shift: P2((raised.w.x - raised.e.x) * along + aside.x, (raised.w.y - raised.e.y) * along + aside.y)))
            }
            return list
        }

        /// The portrait's arm as it hangs, left below the elbow only, come in `across` it.
        private static func belowElbow(_ pixels: inout [UInt8], _ size: (Int, Int), _ rect: Rect, _ elbowY: Double, _ across: Double) {
            for y in 0..<size.1 {
                let k = smoothstep(elbowY - across, elbowY, (Double(y) + 0.5) * rect.h / Double(size.1))
                for x in 0..<size.0 {
                    let i = (y * size.0 + x) * 4 + 3
                    pixels[i] = clampU8(Double(pixels[i]) * k)
                }
            }
        }

        /// A cap worn over a short sleeve: the arm layer's own drawing of it all.
        private static func capAsDrawn(_ cap: inout [UInt8], _ capDrawn: [UInt8], _ wholePixels: [UInt8], _ size: (Int, Int), _ rect: Rect, _ hanging: Pose, _ k: Double, _ upper: Double) {
            let length = hypot(hanging.e.x - hanging.s.x, hanging.e.y - hanging.s.y)
            let hungL = length == 0 ? 1 : length
            let hx = (hanging.e.x - hanging.s.x) / hungL, hy = (hanging.e.y - hanging.s.y) / hungL
            for i in stride(from: 0, to: capDrawn.count, by: 4) {
                let at = i / 4
                let alongX = ((Double(at % size.0) + 0.5) / k + rect.x - hanging.s.x) * hx
                let alongY = ((Double(at / size.0) + 0.5) / k + rect.y - hanging.s.y) * hy
                let down = alongX + alongY
                var off = 0
                for c in 0..<3 { off += abs(Int(wholePixels[i + c]) - Int(capDrawn[i + c])) }
                if capDrawn[i + 3] >= 128 && (off < 48 || down > 0.2 * upper) {
                    for c in 0..<3 { cap[i + c] = capDrawn[i + c] }
                    cap[i + 3] = 255
                } else {
                    for c in 0..<3 { cap[i + c] = wholePixels[i + c] }
                    cap[i + 3] = 0
                }
            }
            keepWhole(&cap, size.0, size.1, 0.02)
        }

        /// Where a gesture's held arm is cut away: over its drawing's own ground, and a bust's where the gesture draws none. (Apart
        /// from `bindGestures`, as `hangNow` is from `applyLift`: a debug build keeps room for all a function names on the stack,
        /// and for a copy of the side at each call of a method of its own that does not change it, so static.)
        private static func groundOf(_ model: ArmModel, _ up: Bones, waves: Bool, _ figure: Figure, beneath: [Int], laid: Bool, _ area: Rect,
                              _ gesture: [UInt8], _ body: [UInt8], _ portrait: [UInt8], _ size: (Int, Int), under: ([Int]) -> [UInt8]) -> (tex: Tex, rect: SIMD4<Double>)? {
            var ground: (pixels: [UInt8], rect: Rect)? = nil
            let s = P2(up.s.x, up.s.y), e = P2(up.e.x, up.e.y), w = P2(up.w.x, up.w.y)
            if let drawn = model.ground {
                let r = model.radius
                let moved = drawn.map { ring in ring.map { P2($0.x + area.x, $0.y + area.y) } }
                let half = r.count >> 1
                let reach = 1.25 * r[...half].reduce(-Double.infinity, fmax)
                let foreReach = 1.1 * r[half...].reduce(0, +) / Double(r.count - half)
                ground = groundClip(moved, s: s, e: e, w: w, reach: reach, foreReach: foreReach, portraitOn: {
                    var pixels = figure.compose(beneath, $0, size: nil, blur: 3).pixels
                    if !laid { bodyOver(&pixels, $0, body, size, area) }
                    return pixels
                }, past: !laid, sleeve: model)
            }
            if !laid {
                ground = heldClip(ground, HeldOn(gesture: gesture, body: body, under: under(beneath), portrait: portrait), size, area, forearm: waves ? nil : (e, w))
            }
            return ground.map { (Tex(pixels: $0.pixels, width: asIndex($0.rect.w), height: asIndex($0.rect.h), mip: false), SIMD4($0.rect.x, $0.rect.y, $0.rect.w, $0.rect.h)) }
        }

        private mutating func bindGestures(_ figure: Figure, _ models: [(layer: Int, model: ArmModel)]) {
            let layers = figure.layers
            let canvas = self.canvas
            let bustPixel = Arm3D.trialPixel(canvas)
            let still = layers.indices.filter { layers[$0].role != "arm-variant" && (layers[$0].fade ?? "").isEmpty && !figure.wears($0) }
            // (A bust's gestures as wide in the forearm as the one sleeve they all wear.)
            let fitted: [ArmModel] = models.allSatisfy { $0.model.restFore == nil } ? oneSleeve(models.map(\.model)) : models.map(\.model)
            let bases = self.bases, pieces = self.pieces
            let baseAt = bases.max() ?? 0
            front = layers.indices.filter { i in
                let r = layers[i].role
                return r != "arm-variant" && r != "arm-variant-hand" && r != "handwear" && !pieces.contains(i) && r != "back-hair" && figure.ordinary[i]
                    && (i > baseAt || r.contains("hair"))
            }
            func gestureOf(_ i: Int) -> String { layers[i].armVariant?.value?.gesture ?? "" }
            let one = Arm3D.oneLook(zip(models, fitted).map { (gestureOf($0.0.layer), $0.1) })
            let standing = one.map { !$0.bust } ?? false
            let lead = one?.lead
            let leadModel = lead.map { fitted[$0] }
            let leadShape = lead.map { Shape.of(fitted[$0], x: layers[models[$0].layer].x, y: layers[models[$0].layer].y) }
            var onePalm: [P2]?
            if let shape = leadShape, let model = leadModel {
                let drawn = Motion(shape, wave: false, out: 0, keepHand: false, hang: nil, away: 0).keyPose(1, shape.rest.s)
                onePalm = palmAsModelled(drawn.hand, model.palmOutline)
            }
            oneLook = standing
            hangCuff = one.map { $0.look.cuff } ?? 1
            bustLook = one?.bust ?? false
            transit.handInTime = standing
            var waiting: [Waiting] = []
            for (k, entry) in models.enumerated() {
                let layer = entry.layer
                let model = fitted[k]
                guard let read = figure.pixels(layer) else { continue }
                let (pixels, pw, ph) = read
                let l = layers[layer]
                let gesture = gestureOf(layer)
                let ownShape = Shape.of(model, x: l.x, y: l.y)
                var shape = ownShape
                if let one, standing { shape = inLook(ownShape, one.look) }
                let laid = ownShape.restFore != nil
                let px = (standing ? leadModel?.trialPixel : nil) ?? model.trialPixel ?? bustPixel
                let away: Double = ownShape.rest.s.x < canvas.x / 2 ? -1 : 1
                let out: Double = ownShape.restFore == nil ? 0 : away
                var hang: Hang?
                if let one, one.bust, one.lead != k, let leadShape { hang = Hang.of(leadShape) }
                let motion = Motion(ownShape, wave: gesture == "wave", out: out, keepHand: one != nil, hang: hang, away: away)
                let hanging = motion.keyPose(0, shape.rest.s)
                let raised = motion.keyPose(1, shape.rest.s)
                let hangWrist = wristMesh(shape, hanging, rest: 1)
                let palm = standing ? onePalm : palmAsModelled(raised.hand, model.palmOutline)
                let hangHand = shape.restHand != nil ? handMesh(shape, hanging, palm: palm, drawn: nil) : nil
                // (With room for a short sleeve's shoulder piece, should it prove to wear one.)
                var roomy = shape
                if shape.restFore != nil && shape.shortSleeve != nil { roomy.worn = true }
                let hangSleeve = sleeveMesh(roomy, hanging, rest: 1, px: px, near: nil)
                let rect = Self.box([hangSleeve.pos, hangWrist.pos] + (hangHand.map { [$0.pos] } ?? []), pad: 8 * px, canvas)
                let whole = figure.compose(still, rect, size: nil, blur: 0)
                var armOnly = figure.compose(bases + pieces, rect, size: nil, blur: 0)
                let aw = armOnly.width, ah = armOnly.height
                // The portrait's arm as it hangs, below the elbow only, come in across it.
                var restPixels = armOnly.pixels
                Self.belowElbow(&restPixels, (aw, ah), rect, hanging.e.y - rect.y, 0.2 * shape.upper)
                let restArm = Tex(pixels: restPixels, width: aw, height: ah, mip: true)
                let hasCap = shape.restFore != nil
                var cap = hasCap ? figure.compose(bases, rect, size: nil, blur: 0).pixels : []
                let capDrawn = cap
                let wholePixels = whole.pixels
                Self.sift(&armOnly.pixels, &cap, wholePixels, capped: hasCap, standing: standing)
                if hasCap {
                    let k = Double(aw) / rect.w
                    let bare = standing && shoulderIsBare(cap, aw, ah, (hanging.s.x - rect.x) * k, (hanging.s.y - rect.y) * k, capReach(shape) * k)
                    if !bare { cap = [UInt8](repeating: 0, count: cap.count) }
                    // Something worn there over a short sleeve: the arm layer's own drawing of it all.
                    if !bare, standing, shape.shortSleeve != nil {
                        shape.worn = true
                        Self.capAsDrawn(&cap, capDrawn, wholePixels, (aw, ah), rect, hanging, k, shape.upper)
                    }
                }
                let src = figure.source(layer)
                let layerRect = Rect(x: src.x, y: src.y, w: src.w, h: src.h)
                func atLayer(_ from: [Int], _ blur: Double) -> [UInt8] {
                    figure.compose(from, layerRect, size: (Double(pw), Double(ph)), blur: blur).pixels
                }
                let portraitHere = atLayer(still, 0)
                let scale = Double(pw) / src.w
                // (σ in TS's order, `4 · px · pw / src.w`: as a float Skia may make its boxes of another width.)
                let portrait = PortraitOn(whole: portraitHere, arm: atLayer(bases, 0), near: atLayer(bases, 4 * px * Double(pw) / src.w))
                let parted = split(pixels, pw, ph, model, scale, portrait, portraitOnly: standing)
                let toLayer = { (x: Double, y: Double) -> P2 in P2((x - src.x) / src.w * Double(pw), (y - src.y) / src.h * Double(ph)) }
                func share(_ r: Rect) -> SIMD4<Double> { SIMD4(r.x / canvas.x, r.y / canvas.y, r.w / canvas.x, r.h / canvas.y) }
                let layerShare = share(layerRect)
                let armMask = Tex(pixels: armOnly.pixels, width: aw, height: ah, mip: true)
                let capTex = hasCap ? Tex(pixels: cap, width: aw, height: ah, mip: true) : nil
                // A bust's lifted upper sleeve is the gesture's drawing only where that shows it.
                let over = forearmOver(shape.radius, shape.foreShift, raised)
                let rectShare = share(rect)
                let from = BakePictures(whole: wholePixels, arm: armOnly.pixels, aw, ah, key: parted.arm, pw, ph)
                let restEnd = shape.restEnd
                func passes(_ upTo: Double, _ apart: Bool) -> [BakePass] {
                    var list = [
                        BakePass(src: standing ? from.arm : from.whole, rect: rectShare, pose: hanging, rest: 1, minFace: -0.05, maskFrom: standing ? 0 : 2,
                                 vmax: fmin(restEnd, upTo), over: nil, inset: 0),
                        BakePass(src: from.arm, rect: rectShare, pose: hanging, rest: 1, minFace: -0.05, maskFrom: 0, vmax: upTo, over: nil, inset: 0),
                        BakePass(src: from.key, rect: layerShare, pose: raised, rest: 0, minFace: 0.15, maskFrom: 0, vmax: 2, over: apart ? over : nil, inset: 0),
                    ]
                    if apart {
                        list.append(BakePass(src: from.whole, rect: rectShare, pose: hanging, rest: 1, minFace: -0.05, maskFrom: 2, vmax: restEnd, over: nil, inset: 0))
                        list.append(BakePass(src: from.key, rect: layerShare, pose: raised, rest: 0, minFace: 0.15, maskFrom: 0, vmax: 2, over: nil, inset: 0))
                    }
                    return list
                }
                // A wave's forearm swings off the drawing; the others' is held where drawn.
                let alone = laid ? upperArmAlone(pixels, portraitHere, atLayer(front, 0), pw, ph, model, scale, parted.portraitArm, still: gesture != "wave") : nil
                func piece(_ of: [UInt8]?) -> Tex? { of.map { Tex(pixels: $0, width: pw, height: ph, mip: true) } }
                let held = piece(alone?.over)
                let heldBeside = piece(alone?.beside)
                let heldFore = piece(alone.flatMap { $0.fore })
                let heldForeFront = piece(alone.flatMap { $0.foreFront })
                let r = model.radius
                // What is under a bust's held arm: the figure without its drawn arm, and over that the picture of the body.
                let beneath = laid ? still : still.filter { !bases.contains($0) && !pieces.contains($0) }
                let groundCut = Self.groundOf(model, shape.raised, waves: gesture == "wave", figure, beneath: beneath, laid: laid, layerRect, pixels, parted.body, portraitHere, (pw, ph)) { atLayer($0, 0) }
                let hangMesh = sleeveMesh(shape, hanging, rest: 1, px: px, near: nil)
                let hangPic = Self.shares(hangMesh.pos, canvas)
                let dx = raised.hand[0].x - shape.hand[0].x, dy = raised.hand[0].y - shape.hand[0].y
                let onLayer = { (x: Double, y: Double) -> P2 in
                    let at = toLayer(x - dx, y - dy)
                    return P2(at.x / Double(pw), at.y / Double(ph))
                }
                let (handPic, handWt) = project(handMesh(shape, raised, palm: palm, drawn: nil), onLayer)
                let (wristPic, wristWt) = project(wristMesh(shape, raised, rest: 0), onLayer)
                let onMask = { (x: Double, y: Double) -> P2 in P2((x - rect.x) / rect.w, (y - rect.y) / rect.h) }
                let (wristHangPic, wristHangWt) = project(hangWrist, onMask)
                let handHang = hangHand.map { project($0, onMask) }
                let tone = wristTone(parted.hand, pw, ph, shape, toLayer)
                let inkOf = laid ? armInk : ink(parted.arm, pw, ph)
                let (drawnWhole, fullMap) = wholeHand(figure, layer, model)
                // (After the wrist's tone, which the cut-out as drawn says.)
                var ownHand = parted.hand
                if let whole = drawnWhole {
                    func at(_ i: Int) -> P2 { P2(model.hand[i].x * Double(pw) / src.w, model.hand[i].y * Double(ph) / src.h) }
                    mendHand(&ownHand, pw, ph, whole.pixels, whole.width, whole.height, fullMap, model, wrist: at(0), knuckle: at(9))
                }
                let full = drawnWhole.map { Tex(pixels: $0.pixels, width: $0.width, height: $0.height, mip: true) }
                let restPoints = armPoints(hanging)
                let touch = Arm3D.touchOf(figure, shape)
                let drawnPose = motion.keyPose(1, .zero)
                let heldAt = heldOff(layers[layer].armVariant?.value?.held, drawn: (norm(drawnPose.e), norm(sub(drawnPose.w, drawnPose.e))),
                                     side: outOf(shape, canvas.x), upper: shape.upper, fore: shape.fore)
                let handTex = Tex(pixels: ownHand, width: pw, height: ph, mip: true)
                let drawnTex = Tex(pixels: pixels, width: pw, height: ph, mip: true)
                let drawnHand = raised.hand, drawnFore = (e: raised.e, w: raised.w)
                let ownWear = Wear(radius: shape.radius, foreShift: shape.foreShift, restEnd: shape.restEnd, ink: inkOf)
                let cuff = shape.cuff
                let shapeForBound = shape
                let drawnPic = SIMD4(dx + src.x, dy + src.y, 1 / src.w, 1 / src.h)
                let restRect = SIMD4(rect.x, rect.y, rect.w, rect.h)
                let made = { (sleeve: Tex, lifted: Tex?, wristTone: V3, elbow: Tex?) -> Gesture in
                    let parts = Bound.Parts(
                        shape: shapeForBound, px: px, sleeve: sleeve, lifted: lifted, hand: handTex, drawn: drawnTex, full: full, fullMap: fullMap,
                        drawnPic: drawnPic, armMask: armMask, cap: capTex, maskRect: rectShare, handPic: handPic, handWt: handWt,
                        wristPic: wristPic, wristWt: wristWt, wristHangPic: wristHangPic, wristHangWt: wristHangWt, handHang: handHang,
                        hangPic: hangPic, palm: palm, wristTone: wristTone, ink: laid ? nil : inkOf, elbow: elbow, drawnHand: drawnHand, drawnFore: drawnFore, drawnCuff: cuff,
                        held: held, heldBeside: heldBeside, heldFore: heldFore, heldForeFront: heldForeFront, groundClip: groundCut,
                        restArm: (restArm, restRect, restPoints), gesture: gesture)
                    return Gesture(layer: layer, src: SIMD4(src.x, src.y, src.w, src.h), gesture: gesture, bound: Bound(parts), motion: motion,
                                   touch: touch, order: layer, near: 0, exact: 0, cuff: cuff, held: heldAt, own: ownWear)
                }
                if standing {
                    let lifted = shape.restBand.map { passes($0.x, false) } ?? []
                    waiting.append(Waiting(lead: lead == k, shape: shape, px: px, tone: tone, passes: [passes(2, false), lifted],
                                           made: { made($0, $1, $2, nil) }))
                } else {
                    // Lifted, the portrait's sleeve stops short of a band the gestures draw at the wrist.
                    if !laid && shape.restBand == nil {
                        shape.restBand = P2(bustLifted.0, bustLifted.1)
                        shape.restOver = plainLifted(shape.restEnd)
                    }
                    let view = canvas
                    let bakeShape = shape
                    func baked(_ list: [BakePass], _ elbow: Bool) -> Baked { bake(bakeShape, px: px, view: view, passes: list, elbow: elbow) }
                    let sleeve = baked(passes(2, false), false)
                    let lifted = bakeShape.restBand.map { baked(passes($0.x, !laid), false) }
                    var elbow: Tex?
                    if !laid {
                        let list = Self.elbowPasses(from.key, layerShare, shape, raised, over, 6 * px)
                        let b = baked(list, true)
                        if Double(b.written) >= 0.005 * Double(elbowSize * elbowSize) { elbow = Tex(pixels: b.pixels, width: b.width, height: b.height, mip: true) }
                    }
                    // (A bust's rest band, set just now, is the bound's too.)
                    var g = made(Tex.sleeve(sleeve.pixels, sleeve.width, sleeve.height), lifted.map { Tex.sleeve($0.pixels, $0.width, $0.height) }, tone, elbow)
                    var parts = g.bound.parts
                    parts.shape.restBand = bakeShape.restBand
                    parts.shape.restOver = bakeShape.restOver
                    g.bound = Bound(parts)
                    gestures.append(g)
                }
                owns.append((layer, Tex.body(parted.body, pw, ph)))
            }
            // A standing figure's gestures wear the one sleeve, baked from all their pictures.
            if let led = waiting.firstIndex(where: { $0.lead }) ?? (waiting.isEmpty ? nil : 0) {
                let view = canvas
                let others = waiting.indices.filter { $0 != led }.compactMap { waiting[$0].passes[0].count > 2 ? waiting[$0].passes[0][2] : nil }
                let othersLifted = waiting.indices.filter { $0 != led }.compactMap { waiting[$0].passes[1].count > 2 ? waiting[$0].passes[1][2] : nil }
                let w = waiting[led]
                func bakeWith(_ own: [BakePass], _ others: [BakePass]) -> Baked { bake(w.shape, px: w.px, view: view, passes: own + others, elbow: false) }
                let sleeveBaked = bakeWith(w.passes[0], others)
                let liftedBaked = w.shape.restBand.map { _ in bakeWith(w.passes[1], othersLifted) }
                let sleeve = Tex.sleeve(sleeveBaked.pixels, sleeveBaked.width, sleeveBaked.height)
                let lifted = liftedBaked.map { Tex.sleeve($0.pixels, $0.width, $0.height) }
                let tone = w.tone
                for w in waiting { gestures.append(w.made(sleeve, lifted, tone)) }
                gestures.sort { $0.layer < $1.layer }
            }
            guard let first = gestures.first?.bound.shape else { return }
            host = bases.max()
            // A standing figure of one look: what of her layers in front lies on the hanging arm as a cloth is cut out
            // of it, to go with the arm.
            if oneLook {
                let half = first.radius.count >> 1
                func most(_ r: ArraySlice<Double>) -> Double { r.reduce(-Double.infinity) { fmax($0, $1) } }
                let hanging = ClothArm(s: first.rest.s, e: first.rest.e, w: first.rest.w, upper: most(first.radius[..<Swift.min(half + 1, first.radius.count)]),
                                       fore: most(first.radius[half...]), side: out(first))
                func mine(_ i: Int) -> Bool {
                    let r = layers[i].role
                    return r == "arm-variant" || r == "arm-variant-hand" || r == "handwear" || pieces.contains(i)
                }
                let cloth = figure.drawn ?? figure.atlas
                for layer in front {
                    let l = layers[layer]
                    // (Nor of a piece cut out of a layer, drawn from a picture of its own, as arm3dArm.ts has it.)
                    if l.role != "topwear" || RigLayerSemantics.isLiningPiece(l.name) || figure.rest[layer].isEmpty || figure.cutPieces.contains(layer)
                        || owns.contains(where: { $0.layer == layer }) { continue }
                    let over = (layer + 1..<layers.count).filter { figure.ordinary[$0] && !mine($0) }
                    let host = ClothHost(rect: SIMD4(l.x, l.y, l.w, l.h), atlasRect: figure.regions[layer], uvRect: SIMD4(l.atlas.x, l.atlas.y, l.atlas.w, l.atlas.h),
                                         atlas: cloth.pixels, aw: cloth.width, ah: cloth.height, rest: figure.rest[layer], indices: figure.indices[layer])
                    if let cloth = ClothLayer.bind(layer, host, over: over, hanging) { cloths.append(cloth) }
                }
            }
            shoulder = Arm3D.nearest(figure, first.rest.s.x, first.rest.s.y) { i in
                let r = layers[i].role
                return r != "arm-variant" && r != "arm-variant-hand" && r != "handwear" && !r.contains("hair")
            }
            // The picture's foot: the layers' lowest points as they rest, followed (`arm3DFootOf`).
            let drawnLayers = layers.indices.filter { layers[$0].role != "arm-variant-hand" }
            var footY = -Double.infinity
            for i in drawnLayers { for p in figure.rest[i] { footY = fmax(footY, Double(p.y)) } }
            let arms = Set(drawnLayers.filter { layers[$0].role == "handwear" || layers[$0].role == "arm-variant" })
            foot = Arm3D.footOf(figure.rest, drawnLayers, footY: footY, swinging: figure.swinging, arms: arms)
            // Its side likewise where the picture's edge cuts the hanging arm; a standing figure is never cut so.
            sides = [[], []]
            if first.restFore == nil {
                var x0 = Double.infinity, y0 = Double.infinity, x1 = -Double.infinity, y1 = -Double.infinity
                for b in bases {
                    let l = layers[b]
                    x0 = fmin(x0, l.x)
                    y0 = fmin(y0, l.y)
                    x1 = fmax(x1, l.x + l.w)
                    y1 = fmax(y1, l.y + l.h)
                }
                let outward = out(first)
                let hanging = figure.compose(bases, Rect(x: x0, y: y0, w: x1 - x0, h: y1 - y0), size: nil, blur: 0)
                let always: [[SIMD2<Float>]] = layers.indices.filter { (layers[$0].fade ?? "").isEmpty }.map { figure.rest[$0] }
                let cut = cutEdge(bases.map { figure.rest[$0] }, hanging, figure: always, out: outward, height: canvas.y)
                sides[outward < 0 ? 0 : 1] = cut.map { Followed(layer: bases[$0.layer], vertex: $0.vertex) }
            }
            // What it follows is worked out every frame, shown or not (`Arm3D.Arms.followed`): a bust's drawn arm, hidden
            // while a gesture's is up, is still the picture's foot there, where it would be drawn now. And the drawn arm
            // itself, which the hanging one is touched by (`Arm3D.touched`).
            followedLayers = Set(([shoulder].compactMap { $0 } + foot + sides.joined()).map(\.layer) + bases + pieces)
            // One of one look hangs in a gesture's hand from the first frame.
            var hangs: Int?
            if oneLook {
                for name in ["chest", "chin", "wave", "point"] {
                    if let at = gestures.firstIndex(where: { $0.gesture == name }) { hangs = at; break }
                }
            }
            self.hangs = hangs
            if let h = hangs {
                let hand = gestures[h].motion.hangHand
                for i in gestures.indices { gestures[i].motion.hangIn(hand) }
            }
            shown = hangs ?? (gestures.isEmpty ? nil : 0)
            worn = shown
            let leadLayer = lead.map { models[$0].layer }
            let leadAt = leadLayer.flatMap { l in gestures.firstIndex { $0.layer == l } }
            led = standing ? leadAt : nil
            rests = bustLook ? leadAt : nil
        }

        /// The arm as the portrait hangs it, which what it wears is drawn on.
        private var hanging: Pose? {
            let at = rests ?? hangs ?? 0
            return gestures.indices.contains(at) ? Arm3D.wornOn(gestures[at].motion, gestures[at].bound.shape) : nil
        }

        /// `carry`: wears `pieces`, which go with it, drawn over it.
        private mutating func carry(_ pieces: [RigCarriedPiece]) {
            guard !pieces.isEmpty, let hanging else { return }
            pieceBones = pieces.map { ($0.layer, Arm3D.bone(x: $0.x, y: $0.y, hanging: hanging)) }
        }

        /// What it wears, on its upper arm and past it, each in the order she is drawn (`carried`).
        var carried: (upper: [Int], lower: [Int]) {
            (pieceBones.filter(\.bone.onUpperArm).map(\.layer), pieceBones.filter { !$0.bone.onUpperArm }.map(\.layer))
        }

        /// `carryTo`: where the arm at `pose` (before the body's lean), of gesture `gi`, has what it wears, each layer's
        /// transform; not shown, it leaves them to the drawn arm.
        private mutating func carryTo(_ pose: Pose, _ gi: Int) {
            carrying = []
            guard !pieceBones.isEmpty, presence > 0, let hanging else { return }
            let pose = Arm3D.wornAt(pose, hanging: hanging, gestures[gi].bound.shape, atRest: restNear >= 1)
            carrying = pieceBones.map { piece in
                let m = Arm3D.carried(piece.bone, hanging: hanging, pose: pose).map(Float.init)
                return (piece.layer, [m[0], m[3], 0, m[1], m[4], 0, m[2], m[5], 1])
            }
        }

        /// `wholeHand`: the gesture's whole drawn hand (its own layer, never shown) and where it lies on the gesture's
        /// layer.
        private func wholeHand(_ figure: Figure, _ gesture: Int, _ model: ArmModel) -> ((pixels: [UInt8], width: Int, height: Int)?, SIMD4<Double>) {
            let g = figure.layers[gesture]
            let prefix = "arm-variant-"
            let name = "arm-variant-hand-" + (g.name.hasPrefix(prefix) ? String(g.name.dropFirst(prefix.count)) : g.name)
            guard let own = figure.layers.firstIndex(where: { $0.role == "arm-variant-hand" && $0.name == name }),
                  var read = figure.pixels(own) else { return (nil, SIMD4(0, 0, 1, 1)) }
            let o = figure.layers[own]
            Arm3D.wholeHand(&read.pixels, read.width, read.height, model, Double(read.width) / o.w, P2(o.x - g.x, o.y - g.y))
            let map = SIMD4((g.x - o.x) / o.w, (g.y - o.y) / o.h, g.w / o.w, g.h / o.h)
            return ((read.pixels, read.width, read.height), map)
        }

        /// Its gestures, by name.
        func gestureNames() -> [String] { gestures.map(\.gesture) }

        /// `request`: raise `gesture`, or put the arm down with none.
        mutating func request(_ gesture: String?) {
            wanted = gesture.flatMap { g in gestures.contains { $0.gesture == g } ? g : nil }
        }

        /// `aimAt`: put the hand where `aim` says; none lets it follow the gestures asked for again.
        mutating func aimAt(_ aim: Aim?) {
            let sound = aim.map { [$0.out, $0.up, $0.forward, $0.swivel].allSatisfy(\.isFinite) } ?? false
            self.aim = sound && !gestures.isEmpty ? aim : nil
        }

        private func aimLeapt(_ aim: Aim) -> Bool {
            guard let last = aimLast else { return false }
            if last == aim { return false }
            return hypot3(aim.out - last.out, aim.up - last.up, aim.forward - last.forward) > 0.06 || abs(aim.swivel - last.swivel) > 0.15
        }

        /// `aimOf`: the aim that holds the arm as `gesture` holds it (as drawn, or off it: `held`).
        func aimOf(_ gesture: String) -> Aim? {
            guard let g = gestures.first(where: { $0.gesture == gesture }) else { return nil }
            var aim = drawnAim(g)
            aim.hand = gesture
            return aim
        }

        private func drawnAim(_ g: Gesture) -> Aim {
            if let held = g.held { return held.aim }
            let d = g.bound.shape
            let drawn = g.motion.keyPose(1, .zero)
            return Arm3D.aimOf(norm(drawn.e), norm(sub(drawn.w, drawn.e)), side: out(d), upper: d.upper, fore: d.fore)
        }

        private func out(_ d: Shape) -> Double { outOf(d, canvas.x) }

        private func aimLook(_ aim: Aim, _ shown: Int) -> Int {
            if let named = aim.hand.flatMap({ h in gestures.firstIndex { $0.gesture == h } }) { return named }
            if aiming { return shown }
            var best = shown
            var nearest = Double.infinity
            for (i, g) in gestures.enumerated() {
                let at = drawnAim(g)
                let off = hypot3(at.out - aim.out, at.up - aim.up, at.forward - aim.forward)
                if off < nearest {
                    nearest = off
                    best = i
                }
            }
            return best
        }

        private mutating func aimed(_ aim: Aim, _ g: Int) -> Stance {
            let d = gestures[g].bound.shape
            let (du, df) = aimBones(aim, side: out(d), upper: d.upper, fore: d.fore)
            let drawn = gestures[g].motion.keyPose(1, .zero)
            let depth = (du.z * d.upper + df.z * d.fore - drawn.w.z) / (d.upper + d.fore)
            let from = drawn.hand.map { sub($0, drawn.w) }
            let along = norm(sub(drawn.w, drawn.e))
            if oneLook {
                return Stance(du: du, df: df, upper: d.upper, fore: d.fore, hand: carryHand(from, drawn: along, df: df, depth: depth), handRest: 0, hanging: 0)
            }
            let (hand, turned) = aimHand(from, drawn: along, df: df, depth: depth, turned: aimTurn)
            aimTurn = turned
            return Stance(du: du, df: df, upper: d.upper, fore: d.fore, hand: hand, handRest: 0, hanging: 0)
        }

        /// `raised`: what it shows or is raising now.
        func raised() -> String? {
            guard let shown else { return nil }
            let g = gestures[shown]
            return g.motion.wanted ? g.gesture : nil
        }

        private mutating func turnTo(_ to: Int?) {
            guard let from = shown else { return }
            let next = to ?? from
            if next != from {
                leaving = (from, 0)
                gestures[from].motion.snap(false)
                shown = next
            }
            if !aiming && aim != nil { aimTurn = 0 }
            aiming = aim != nil
            gestures[next].motion.snap(to != nil)
            turned = true
        }

        /// `applyOpacity`: steps the arm to `time` and writes the layers' opacities (`set`, by layer): the gesture's
        /// body patch shown, her drawn arm hidden while the model is.
        mutating func applyOpacity(_ time: Double, loop: Double = 0, _ set: (Int, Double) -> Void) {
            guard let shown else { return }
            for k in gestures.indices { gestures[k].motion.loop = loop }
            dt = self.time.map { clamp(time - $0, 0, 0.1) } ?? 0
            self.time = time
            let handover = gestures[shown].bound.shape.restFore != nil && !oneLook
            let up = presence >= 1
            let aim = aside ? nil : self.aim, wanted = aside ? nil : self.wanted
            let want = wanted.flatMap { w in gestures.firstIndex { $0.gesture == w } }
            if let aim {
                let look = aimLook(aim, shown)
                if up && (!aiming || look != shown) {
                    turnTo(look)
                } else if aiming && aimLeapt(aim) {
                    turned = true
                }
                if aiming { aimLast = aim }
            } else if aiming || want.map({ up && $0 != shown && !(gestures[shown].motion.resting && transit.idle) }) ?? false {
                turnTo(want)
            }
            let now = self.shown ?? shown
            if !aiming { gestures[now].motion.wanted = gestures[now].gesture == wanted }
            if !gestures[now].motion.wanted && wanted != nil && gestures[now].motion.resting && transit.idle {
                self.shown = want ?? now
            } else if let rests, aim == nil, wanted == nil, now != rests, gestures[now].motion.resting, transit.idle {
                self.shown = rests
            }
            show(time, called: !handover || wanted != nil || aim != nil, set)
        }

        /// `called`: it is to be shown, moving or not.
        private mutating func show(_ time: Double, called: Bool, _ set: (Int, Double) -> Void) {
            guard let now = shown else { return }
            let dt = lastTime.map { clamp(time - $0, 0, 1.0 / 30) } ?? 0
            // (Standing aside it does not wait for its wrist to settle: the gesture it makes way for would come late. But
            // for its cloths, which are drawn with it till their layers have them back.)
            let still = aside ? gestures[now].motion.down && !cloths.contains(where: \.awake) : gestures[now].motion.resting
            let active = (called && !aside) || turned || !still || !transit.idle
            if lastTime == nil {
                presence = active ? 1 : 0
            } else {
                presence = clamp(presence + (active ? 1 : -1) * dt / handoverTime, 0, 1)
            }
            // It sets off once wholly in.
            if presence < 1 && !aiming { gestures[now].motion.wanted = false }
            lastTime = time
            gestures[now].motion.step(time)
            if let was = leaving {
                let on = was.time + dt
                leaving = on >= switchTime || was.gesture == now ? nil : (was.gesture, on)
            }
            let own = presence >= 1
            let kept = 1 - bared
            for (i, g) in gestures.enumerated() { set(g.layer, i == now && own ? kept : 0) }
            // Coming in or going, her drawn arm stays whole under it.
            if !own { return }
            if oneLook, let led {
                for (i, g) in gestures.enumerated() { set(g.layer, i == led ? kept : 0) }
            } else if let left = leaving?.gesture {
                let over = gestures[now].order > gestures[left].order
                let share = switched()
                set(gestures[left].layer, (over ? 1 : 1 - share) * kept)
                set(gestures[now].layer, (over ? share : 1) * kept)
            }
            for b in bases + pieces { set(b, 0) }
        }

        private func switched() -> Double { leaving.map { smooth01($0.time / switchTime) } ?? 1 }

        /// `applyLift`: this frame's pose once her layers are carried (`positions` by layer, against `rest`): hung from
        /// the shoulder as her body carries it, swung as the drawn arm it stands for would be (`swing`), carried by her
        /// chest (`chest`: its turn and her lean's scale there) and put on her body (`onBody`).
        mutating func applyLift(positions: [[SIMD2<Float>]?], rest: [[SIMD2<Float>]], swing: Swing?, chest: (turn: Double, near: Double)?,
                                onBody: (V3) -> V3, worn clothWorn: inout [Int: UInt64]) {
            guard let gi = shown else { return }
            // (A layer not drawn, or a vertex past its mesh, has not moved.)
            func moved(_ f: Followed) -> P2 {
                guard f.layer < positions.count, f.layer < rest.count, let now = positions[f.layer], f.vertex < now.count, f.vertex < rest[f.layer].count else { return .zero }
                let p = now[f.vertex], r = rest[f.layer][f.vertex]
                return P2(Double(p.x - r.x), Double(p.y - r.y))
            }
            let m = shoulder.map(moved) ?? .zero
            let mx = m.x, my = m.y
            let shift = chest != nil ? P2.zero : m
            let a = gestures[gi].bound.shape.rest.s
            let anchor = V3(a.x + shift.x, a.y + shift.y, a.z)
            let asked = gestures[gi].motion.pose(anchor)
            let own: Stance
            if aiming, let aim {
                own = aimed(aim, gi)
            } else {
                let motion = gestures[gi].motion
                own = Stance(du: norm(sub(asked.e, asked.s)), df: norm(sub(asked.w, asked.e)), upper: motion.upper,
                                fore: hypot3(asked.w.x - asked.e.x, asked.w.y - asked.e.y, asked.w.z - asked.e.z), hand: asked.hand.map { sub($0, asked.w) },
                                handRest: motion.handRest(), hanging: motion.hanging())
            }
            let wanted = !aiming ? gestures[gi].held.map { heldStance(own, $0, modelled: oneLook) } ?? own : own
            if turned {
                transit.retarget(wanted)
                facedFrom = faced
            }
            turned = false
            let stance = transit.pose(wanted, fmin(dt, 1.0 / 30))
            self.stance = stance
            if bustLook {
                wear = wear.count == gestures.count ? turnWear(wear, to: gi, step: dt / wearTime) : gestures.indices.map { $0 == gi ? 1 : 0 }
                let to = hangCuff + (gestures[gi].cuff - hangCuff) * (1 - stance.hanging)
                cuff = cuff.map { $0 + (to - $0) * fmin(dt / cuffTime, 1) } ?? to
            }
            var pose = asked
            if stance != own || aiming {
                let e = add(anchor, mul(stance.du, stance.upper))
                let w = add(e, mul(stance.df, stance.fore))
                pose = Pose(s: anchor, e: e, w: w, hand: stance.hand.map { add(w, $0) })
            }
            let hang = gestures[gi].motion.keyPose(0, anchor)
            let fore = gestures[gi].bound.shape.fore
            restNear = 1 - smoothstep(0.03 * fore, 0.25 * fore, hypot3(pose.w.x - hang.w.x, pose.w.y - hang.w.y, pose.w.z - hang.w.z))
            unlined = lineHeldOff(unlined, restNear, dt)
            let upper = gestures[gi].bound.shape.upper
            if gestures[gi].bound.shape.restFore == nil {
                let g = gestures[gi]
                bared = Arm3D.bared(bared, elbow: pose.e, hangs: hang.e, drawn: g.motion.restPose(anchor).e, upper: upper, put: aiming || g.held != nil, dt: fmin(dt, 1.0 / 30))
            }
            if oneLook {
                let elbowOff = hypot3(pose.e.x - hang.e.x, pose.e.y - hang.e.y, pose.e.z - hang.e.z)
                restWhole = restNear * (1 - smoothstep(0.03 * upper, 0.25 * upper, elbowOff))
            } else {
                restWhole = restNear
            }
            restStayed = oneLook && restWhole < 0.85 ? 0 : fmin(restStayed + dt / stayedTime, 1)
            // Held as drawn: its elbow where the gesture has it, its hand near.
            var nearOf: [Int] = []
            if !oneLook {
                nearOf.append(gi)
                if let l = leaving?.gesture { nearOf.append(l) }
                if bustLook, let w = worn { nearOf.append(w) }
                nearOf = Array(Set(nearOf)).sorted()
            }
            for it in nearOf {
                let g = gestures[it]
                let drawn = g.motion.restPose(anchor)
                let upper = g.bound.shape.upper, reach = g.bound.shape.fore
                let offW = hypot3(pose.w.x - drawn.w.x, pose.w.y - drawn.w.y, pose.w.z - drawn.w.z)
                let offE = hypot3(pose.e.x - drawn.e.x, pose.e.y - drawn.e.y, pose.e.z - drawn.e.z)
                let near = (1 - smoothstep(0.01 * upper, 0.05 * upper, offE)) * (1 - smoothstep(0.35 * reach, 0.6 * reach, offW))
                gestures[it].near = near
                gestures[it].exact = near * (1 - smoothstep(0.06 * reach, 0.2 * reach, offW))
            }
            // The arm takes the hand's picture of the gesture it has turned to once its hand is no longer the last
            // one's; near hanging, the one it hangs in.
            var wears = gi
            if oneLook, !aiming, let h = hangs, gestures[gi].motion.handTurned() < 0.5 { wears = h }
            switch worn {
            case .some where !(oneLook || bustLook) || transit.idle:
                worn = wears
            case .none:
                worn = wears
            case .some where wears != gi:
                if transit.left() < 0.5 { worn = wears }
            case .some(let was):
                let w = gestures[was]
                let hand = pose.hand
                if was != gi && takesPicture(near: w.near, off: { handExactness(w.bound.drawnHand, hand, px: w.bound.px, full: 2, none: 12, flat: w.bound.shape.flatHand) },
                                             drawn: gestures[gi].bound.drawnHand, hand: hand) {
                    worn = gi
                }
            }
            if let s = swing, s.scale * stance.hanging > 0 {
                let k = s.scale * stance.hanging
                let arm = s.angles[0] * k
                pose = swung(pose, arm: arm, forearm: s.elbow ? s.angles[2] * k : 0, hand: s.wrist ? s.angles[3] * k : 0)
                let drape = s.drape ? s.angles[1] * k - arm : 0
                if drape != 0 {
                    let r = gestures[gi].bound.shape.rest
                    pose = draped(pose, atElbow: drape * s.drapeWeight(r.e.y), atWrist: drape * s.drapeWeight(r.w.y))
                }
            }
            // An arm raised to its gesture comes to the face with it. Put elsewhere (aimed, or held off its drawing), its hand
            // is on the face as far as it is where it was drawn on it. On its way, it leaves the face or comes to it with
            // the arm.
            let left: Double = transit.left()
            faced = P2(facedFrom.x * left, facedFrom.y * left)
            if let touch = gestures[gi].touch {
                let g = gestures[gi]
                let raised: Double = aiming ? 1 : clamp((g.motion.progress - 0.85) / 0.15, 0, 1)
                let on: Double = Arm3D.onFace(g, aimed: aiming ? wanted : nil, modelled: oneLook)
                let share: Double = raised * on * (1 - left)
                let f = moved(touch)
                faced = P2((f.x - mx) * share + faced.x, (f.y - my) * share + faced.y)
            }
            if faced.x != 0 || faced.y != 0 {
                let tx = faced.x, ty = faced.y
                func m(_ q: V3, _ f: Double) -> V3 { V3(q.x + tx * f, q.y + ty * f, q.z) }
                pose = Pose(s: pose.s, e: m(pose.e, 0.5), w: m(pose.w, 1), hand: pose.hand.map { m($0, 1) })
            }
            if let chest {
                let c = cos(chest.turn) * chest.near, sn = sin(chest.turn) * chest.near
                func carried(_ q: V3) -> V3 {
                    let x = q.x - a.x, y = q.y - a.y
                    return V3(a.x + mx + x * c - y * sn, a.y + my + x * sn + y * c, q.z)
                }
                pose = Pose(s: carried(pose.s), e: carried(pose.e), w: carried(pose.w), hand: pose.hand.map(carried))
            }
            carryTo(pose, gi)
            // (Before the body's lean: the cloth's vertices get it from the shader, as every layer's do.)
            let active = 1 - restNear, clothDt = fmin(dt, 1.0 / 30)
            for k in cloths.indices {
                let host = cloths[k].host
                let now = host < positions.count ? positions[host] ?? [] : []
                cloths[k].step(now, s: pose.s, e: pose.e, w: pose.w, active: active, dt: clothDt, worn: &clothWorn)
            }
            pose = Pose(s: onBody(pose.s), e: onBody(pose.e), w: onBody(pose.w), hand: pose.hand.map(onBody))
            self.pose = pose
            if bustLook { hangNow(gestures[gi], from: a, to: anchor, swing, stance.hanging, onBody) }
        }

        /// The arm as it hangs, whatever it does (`hung`): what is left of the portrait's sleeve goes with it.
        private mutating func hangNow(_ g: Gesture, from: V3, to: V3, _ swing: Swing?, _ hanging: Double, _ onBody: (V3) -> V3) {
            let was = g.motion.keyPose(0, from)
            var now = g.motion.keyPose(0, to)
            if let s = swing, s.scale * hanging > 0 {
                let k = s.scale * hanging, arm = s.angles[0] * k
                now = swung(now, arm: arm, forearm: s.elbow ? s.angles[2] * k : 0, hand: 0)
                let drape = s.drape ? s.angles[1] * k - arm : 0, r = g.bound.shape.rest
                if drape != 0 { now = draped(now, atElbow: drape * s.drapeWeight(r.e.y), atWrist: drape * s.drapeWeight(r.w.y)) }
            }
            hung = (Bones(s: was.s, e: was.e, w: was.w), Bones(s: onBody(now.s), e: onBody(now.e), w: onBody(now.w)), hanging)
        }

        /// Whether `hangSleeves` moves `layer`'s vertices: a bust's gestures'.
        func hangs(_ layer: Int) -> Bool { bustLook && gestures.contains { $0.layer == layer } }

        /// `hangSleeves`: what each picture of the body keeps of the portrait's sleeve, hung where the arm hangs, by layer
        /// (`positions` by layer, against `rest`); none for a layer that stays.
        func hangSleeves(positions: [[SIMD2<Float>]?], rest: [[SIMD2<Float>]], onBody: (V3) -> V3) -> [Int: [SIMD2<Float>]] {
            guard let hung, hung.hanging > 0 else { return [:] }
            var out: [Int: [SIMD2<Float>]] = [:]
            for g in gestures {
                guard g.layer < positions.count, g.layer < rest.count, var at = positions[g.layer], at.count == rest[g.layer].count else { continue }
                for (i, r) in rest[g.layer].enumerated() {
                    if let q = hungPoint(P2(Double(r.x), Double(r.y)), at: P2(Double(at[i].x), Double(at[i].y)), was: hung.was, now: hung.now, share: hung.hanging, placed: onBody) {
                        at[i] = SIMD2(Float(q.x), Float(q.y))
                    }
                }
                out[g.layer] = at
            }
            return out
        }

        /// `frame`: this frame's arm, for the renderer; none before the first lift.
        mutating func frame(_ at: Placed) -> (Bound, Frame)? {
            if oneLook || bustLook {
                guard let worn else { return nil }
                return frameOf(worn, presence, at)
            }
            guard let shown else { return nil }
            return frameOf(shown, presence * switched(), at)
        }

        /// The gesture's layer a touch on the arm is on; none while it is not whole: what is drawn is the portrait's.
        var touchedAs: Int? {
            guard let g = oneLook || bustLook ? worn : shown, presence >= 1 else { return nil }
            return gestures[g].layer
        }

        /// `leavingFrame`: the arm in the picture of the gesture it just turned from.
        mutating func leavingFrame(_ at: Placed) -> (Bound, Frame)? {
            guard let g = leaving?.gesture, !oneLook, !bustLook else { return nil }
            return frameOf(g, presence, at)
        }

        private mutating func frameOf(_ gi: Int, _ presence: Double, _ placed: Placed) -> (Bound, Frame)? {
            guard let stance, let pose else { return nil }
            if presence <= 0 { return nil }
            var also: [(bound: Bound, much: Double)]?
            if bustLook {
                let lead = rests
                let hung = lead != nil ? smoothstep(0.55, 0.995, stance.hanging) : 0
                let wears = gestures.map(\.own)
                let wear = mixedWear(wears, shares: self.wear, of: shown ?? gi, lead: lead ?? Int.max, hung: hung)
                var parts = gestures[gi].bound.parts
                if let c = cuff { parts.shape.cuff = c }
                parts.shape.radius = wear.radius
                parts.shape.foreShift = wear.foreShift
                parts.shape.restEnd = wear.restEnd
                parts.ink = wear.ink
                gestures[gi].bound = Bound(parts)
                let (other, led) = wearDrawn(self.wear, drawn: gi, lead: lead, hung: hung)
                let first = other.map { (bound: gestures[$0.of].bound, much: $0.much) } ?? (bound: gestures[gi].bound, much: 0)
                let second = (bound: gestures[lead ?? gi].bound, much: led)
                if first.much > 0 || second.much > 0 { also = [first, second] }
            }
            func at(_ f: Followed) -> P2? {
                guard f.layer < placed.positions.count, let now = placed.positions[f.layer], f.vertex < now.count else { return nil }
                return P2(Double(now[f.vertex].x), Double(now[f.vertex].y))
            }
            let found = foot.compactMap(at)
            let pts = stableTotalOrder(found.map(\.x)).map { found[$0] }
            let footNow = pts.count <= 16 ? pts : (0..<16).map { k in pts[asIndex(jsRound(Double(k) * Double(pts.count - 1) / 15))] }
            func side(_ on: [Followed], _ sign: Double) -> Double {
                on.isEmpty ? sign * .infinity : sign * on.compactMap(at).map { sign * $0.x }.reduce(-Double.infinity, fmax)
            }
            let sides = P2(side(self.sides[0], -1), side(self.sides[1], 1))
            let g = gestures[gi]
            let to = restWhole > 0.85 && !oneLook ? affineFit(g.bound.restArm.points, armPoints(pose)) : nil
            let r = g.bound.restArm.rect
            let x = r[0], y = r[1], w = r[2], h = r[3]
            let rest = to.map { to -> (corners: [Double], much: Double) in
                var corners: [Double] = []
                for c in [P2(x, y), P2(x + w, y), P2(x + w, y + h), P2(x, y + h)] {
                    corners.append(to[0] * c.x + to[1] * c.y + to[2])
                    corners.append(to[3] * c.x + to[4] * c.y + to[5])
                }
                return (corners, smoothstep(0.85, 1, restWhole) * (oneLook ? smoothstep(0.55, 1, restStayed) : 1))
            }
            let handRest = oneLook ? smoothstep(0.3, 0.7, stance.handRest) : stance.handRest
            let held = heldMesh(gi, placed)
            let bound = gestures[gi].bound
            let switching = Arm3D.switching(transit, aiming: aiming)
            return (bound, Frame(pose: pose, presence: presence, handRest: handRest, hanging: stance.hanging, restNear: restNear, unlined: unlined,
                                 view: canvas, foot: footNow, sides: sides, held: held, rest: rest, also: also, switching: switching))
        }

        /// `heldMesh`: the gesture layer's mesh where it is drawn this frame, put on her body.
        private func heldMesh(_ gi: Int, _ at: Placed) -> Held? {
            let g = gestures[gi]
            if g.near <= 0.004 { return nil }
            guard g.layer < at.positions.count, let now = at.positions[g.layer] else { return nil }
            let rest = at.rest[g.layer]
            let n = rest.count
            // (Fewer vertices drawn than it rests with: not its mesh.)
            guard now.count >= n else { return nil }
            var pos = [Float](repeating: 0, count: n * 2)
            for i in 0..<n {
                let p = now[i]
                let q = at.onBody(V3(Double(p.x), Double(p.y), 0))
                pos[i * 2] = Float(q.x)
                pos[i * 2 + 1] = Float(q.y)
            }
            let restFlat = rest.flatMap { [Double($0.x), Double($0.y)] }
            let posFlat = pos.map(Double.init)
            return Held(pos: pos, uv: g.heldUV(rest), idx: at.indices[g.layer], near: g.near, exact: g.exact, toDrawn: affineFit(posFlat, restFlat))
        }

        /// The gesture layers this side draws in its host's place.
        func followers() -> [Int] { gestures.map(\.layer) }
    }

    /// `nearest`: the vertex of a layer `keep` takes nearest (`x`, `y`) at rest.
    fileprivate static func nearest(_ figure: Figure, _ x: Double, _ y: Double, _ keep: (Int) -> Bool) -> Followed? {
        var best = Double.infinity
        var found: Followed?
        for (layer, rest) in figure.rest.enumerated() where keep(layer) {
            for (vertex, p) in rest.enumerated() {
                let d = hypot(Double(p.x) - x, Double(p.y) - y)
                if d < best {
                    best = d
                    found = Followed(layer: layer, vertex: vertex)
                }
            }
        }
        return found
    }

    /// `onFace`: how much a hand drawn on the face is still on it, aimed as `aimed` or (nil) as its gesture holds it: 1 near
    /// where it was drawn, 0 a hand and a half's length off. Of where the gesture holds it, not of its motion about there: a
    /// wave would come on the face and off it with each swing. By its wrist, where an aim puts it: its elbow swung round
    /// (`swivel`) turns the hand there, and would take it off the face by its fingertips.
    fileprivate static func onFace(_ g: Gesture, aimed: Stance?, modelled: Bool) -> Double {
        if aimed == nil && g.held == nil { return 1 }
        let drawn = g.motion.keyPose(1, V3(0, 0, 0))
        let e = drawn.e, w = drawn.w
        var stance = Stance(du: norm(e), df: norm(sub(w, e)), upper: hypot3(e.x, e.y, e.z), fore: hypot3(w.x - e.x, w.y - e.y, w.z - e.z),
                            hand: drawn.hand.map { sub($0, w) }, handRest: 0, hanging: 0)
        if let aimed {
            stance = aimed
        } else if let held = g.held {
            stance = heldStance(stance, held, modelled: modelled)
        }
        let at: V3 = add(mul(stance.du, stance.upper), mul(stance.df, stance.fore))
        let hand = g.bound.shape.hand
        let size = Swift.max(1e-6, hypot(hand[9].x - hand[0].x, hand[9].y - hand[0].y))
        return 1 - smoothstep(0.5 * size, 1.5 * size, hypot3(at.x - w.x, at.y - w.y, at.z - w.z))
    }

    /// `arm3DFootOf`: the vertices the picture's foot is followed by, of the `shown` layers resting on it (`footY`): all of
    /// them, unless a piece that swings on its own does (`swinging`: a split cardigan's front, a pendant whose box comes
    /// down to it). Its hem goes up and down past the picture's edge as it swings, and the modelled arm, cut along the
    /// foot, would lose its cuff or hang below. Then they are her body's there, and beyond it the outermost of her drawn
    /// `arms`, one a side: the foot goes aslant from the one to the other, which her leaning puts at heights of their own.
    /// With nothing else of her body there, they are the foot still.
    static func footOf(_ rest: [[SIMD2<Float>]], _ shown: [Int], footY: Double, swinging: Set<Int>, arms: Set<Int>) -> [Followed] {
        var all: [Followed] = []
        for i in shown {
            for (v, p) in rest[i].enumerated() where Double(p.y) >= footY - 0.5 { all.append(Followed(layer: i, vertex: v)) }
        }
        func x(_ f: Followed) -> Float { rest[f.layer][f.vertex].x }
        var body: [Followed] = [], arm: [Followed] = []
        for f in all where !swinging.contains(f.layer) {
            if arms.contains(f.layer) { arm.append(f) } else { body.append(f) }
        }
        if body.isEmpty || body.count + arm.count == all.count { return all }
        var left = Float.infinity, right = -Float.infinity
        for f in body {
            left = min(left, x(f))
            right = max(right, x(f))
        }
        var outLeft: Followed?, outRight: Followed?
        for f in arm {
            if x(f) < (outLeft.map(x) ?? left) { outLeft = f }
            if x(f) > (outRight.map(x) ?? right) { outRight = f }
        }
        if let outLeft { body.append(outLeft) }
        if let outRight { body.append(outRight) }
        return body
    }

    /// `touchOf`: a hand drawn touching her face (at the chin) stays on it while her head turns.
    fileprivate static func touchOf(_ figure: Figure, _ shape: Shape) -> Followed? {
        let tip = shape.hand[8]
        var best = Double.infinity
        var found: Followed?
        for (layer, rest) in figure.rest.enumerated() where figure.layers[layer].role == "face" {
            for (vertex, p) in rest.enumerated() {
                let d = hypot(Double(p.x) - tip.x, Double(p.y) - tip.y)
                if d < best {
                    best = d
                    found = Followed(layer: layer, vertex: vertex)
                }
            }
        }
        let size = hypot(shape.hand[9].x - shape.hand[0].x, shape.hand[9].y - shape.hand[0].y)
        return best <= size * 0.6 ? found : nil
    }

    /// `sleeveLineHeldOff`: how far the sleeve's own line is still held off (1 hanging).
    static func lineHeldOff(_ previous: Double, _ restNear: Double, _ dt: Double) -> Double {
        fmax(smoothstep(0.85, 1, restNear), previous - dt / 0.2)
    }

    /// `affineFit`: the affine map taking each `from` point (x, y pairs) nearest its `to`, least squares, as
    /// `[a, b, c, d, e, f]`; none when the points are all on one line.
    static func affineFit(_ from: [Double], _ to: [Double]) -> [Double]? {
        let n = Swift.min(from.count, to.count) >> 1
        var sxx = 0.0, sxy = 0.0, syy = 0.0, sx = 0.0, sy = 0.0
        var ux = 0.0, uy = 0.0, u1 = 0.0, vx = 0.0, vy = 0.0, v1 = 0.0
        for i in 0..<n {
            let x = from[i * 2], y = from[i * 2 + 1], u = to[i * 2], v = to[i * 2 + 1]
            sxx += x * x
            sxy += x * y
            syy += y * y
            sx += x
            sy += y
            ux += u * x
            uy += u * y
            u1 += u
            vx += v * x
            vy += v * y
            v1 += v
        }
        let nf = Double(n)
        let m = [sxx, sxy, sx, sxy, syy, sy, sx, sy, nf]
        func det3(_ c: [Double]) -> Double {
            let a = c[0] * (c[4] * c[8] - c[5] * c[7])
            let b = c[1] * (c[3] * c[8] - c[5] * c[6])
            let d = c[2] * (c[3] * c[7] - c[4] * c[6])
            return a - b + d
        }
        let det = det3(m)
        if abs(det) < 1e-9 { return nil }
        func solve(_ r0: Double, _ r1: Double, _ r2: Double) -> [Double] {
            [det3([r0, m[1], m[2], r1, m[4], m[5], r2, m[7], m[8]]) / det,
             det3([m[0], r0, m[2], m[3], r1, m[5], m[6], r2, m[8]]) / det,
             det3([m[0], m[1], r0, m[3], m[4], r1, m[6], m[7], r2]) / det]
        }
        let a = solve(ux, uy, u1), b = solve(vx, vy, v1)
        return [a[0], a[1], a[2], b[0], b[1], b[2]]
    }
}

extension Arm3D.Side {
    /// Every picture it is drawn with, by name (its layers' `names`, by place): each gesture's (by its layer's name),
    /// each gesture layer's own, each cloth's (by its host's name). As the Rust port names them for
    /// `rust/fixtures/bake-figure.json`, which this port is held to.
    func namedPictures(_ names: [String]) -> [(name: String, picture: Arm3D.Tex)] {
        var out: [(name: String, picture: Arm3D.Tex)] = []
        for g in gestures {
            let b = g.bound, at = names[g.layer]
            let all: [(String, Arm3D.Tex?)] = [
                ("sleeve", b.sleeve), ("hand", b.hand), ("drawn", b.drawn), ("armMask", b.armMask), ("restArm", b.restArm.tex),
                ("lifted", b.lifted), ("full", b.full), ("cap", b.cap), ("elbow", b.elbow), ("held", b.held),
                ("heldBeside", b.heldBeside), ("heldFore", b.heldFore), ("heldForeFront", b.heldForeFront), ("groundClip", b.groundClip?.tex),
            ]
            for (kind, t) in all { if let t { out.append(("\(at)/\(kind)", t)) } }
        }
        out += owns.map { ("\(names[$0.layer])/own", $0.picture) }
        for c in cloths { out += [("\(names[c.host])/clothPiece", c.piece), ("\(names[c.host])/clothWithout", c.without)] }
        return out
    }
}
