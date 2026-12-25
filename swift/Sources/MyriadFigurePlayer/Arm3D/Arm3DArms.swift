import Foundation

/// Her two sides' modelled arms, as her motion steps them (`Anime25DArmVariants` for the sides whose gesture arms carry a
/// model; rust/src/arm3d/arms.rs): bound once, raised as her drivers ask, posed once she is drawn, and handed to the
/// renderer.
///
/// Each frame (`RigSceneMotion`), once her layers' opacities are written and with her drawn gesture arms' (`RigGestureArms`,
/// which leaves alone the sides `modelled` names): `follow`, `applyOpacity`; once she is deformed: `applyLift`, then
/// `draws` and `follows` for the renderer. Layers are named by their ids in her scene (`RigSceneGeometry.Layer.id`)
/// throughout; within, as in the Rust port, by their place in her layers as her package gives them (pieces cut from a
/// layer just after it), not as her neck's repair reorders them to draw her (`RigNeckSurfaceLayout.drawOrder`).
/// The cloths lifted off her layers with a standing figure's arm are drawn with it (`Draw.cloths`), their layers meanwhile
/// in their places without them (`worn`).
extension Arm3D {
    /// One arm to draw this frame (`drawModelled`): its gesture's pictures, where it is, and what of her is drawn again
    /// over its upper arm.
    struct Draw: Equatable, Sendable {
        let bound: Bound
        let frame: Frame
        /// What of her is drawn again over its upper arm: her layers, by id, in the order she is drawn.
        let front: [Int]
        /// Drawn under the arm turned to, while that comes in (`leavingFrame`): no front of its own.
        let leaving: Bool
        /// The cloths lifted off her layers with it, drawn over it (their layers, and what is drawn over those, by id).
        var cloths: [ClothDraw] = []
        /// Which side of her it is on, `L` 0, `R` 1.
        var side = 0
        /// What it wears that is a layer of its own, laid on it, by id: on its upper arm, and past it.
        var carried: (upper: [Int], lower: [Int]) = ([], [])
        /// Which way round its elbow was turned as last drawn, kept to; afresh without.
        var twist: Double?
        /// What a touch on her takes it by; none while it is not whole (what is drawn is the portrait's), nor of a pose shown.
        var touch: Touch?

        /// (Two draws are the same arm, posed alike, in the same pictures.)
        static func == (a: Draw, b: Draw) -> Bool {
            a.bound === b.bound && a.leaving == b.leaving && a.frame.pose == b.frame.pose && a.frame.presence == b.frame.presence && a.cloths == b.cloths
        }
    }

    /// A gesture layer drawn in its host's place with a picture of its own (the body its arm leaves bare).
    struct Own: Equatable, Sendable {
        var layer: Int
        var picture: Tex
    }

    /// What of her the renderer draws of the modelled arms beside them (`Follow`): each gesture layer drawn in its host's
    /// place (`host`, by id) with a picture of its own.
    struct Follow: Equatable, Sendable {
        var host: Int
        var layers: [Own]
    }

    /// Drawn as an ordinary picture (`anime25DRenderKind` is `ordinary`, layerGpuAssembly.ts:632, as her renderer draws
    /// it; Rust's `Layer::ordinary`): not her neck, nor an eye white or an iris, with a side or without.
    static func ordinary(_ l: RigPlaybackDocument.Layer) -> Bool { l.renderKind == .ordinary }

    /// Her modelled sides.
    struct Arms: Sendable {
        /// One of her layers as a side is bound from it: its id, its record, its mesh at rest.
        struct Layer: Sendable {
            var id: Int
            var source: RigPlaybackDocument.Layer
            var rest: [SIMD2<Float>]
            var indices: [UInt32]
            /// A piece cut out of a layer she shared (`RigArtworkPlan.cutPixels`).
            var cut = false
            /// It swings on its own (`piecePhysics`, `earwearPhysics`; `RigSceneBindings.Layer.swingsOnItsOwn`).
            var swings = false
        }

        /// Her sides, as a package names them.
        private static let codes = ["L", "R"]
        private(set) var sides: [(index: Int, side: Side, front: [Int])] = []
        private var ids: [Int] = []
        /// Her layers' names, by place (for `namedPictures`, which the parity test reads).
        private var names: [String] = []
        private var rest: [[SIMD2<Float>]] = []
        private var indices: [[UInt32]] = []
        /// The layers her modelled sides lift a cloth off, by id, side by side (for the tests).
        var clothHosts: [Int] { sides.flatMap { s in s.side.cloths.map { ids[$0.host] } } }
        /// Which of her layers (by place) wear a cloth's cut now, by the cloth's piece.
        private var worn: [Int: UInt64] = [:]
        /// Every picture her modelled sides are drawn with, their gesture layers' own too, as bound: what the renderer
        /// keeps uploaded while she wears them (`Arm3D.View.keep`), however many frames go by without one of them drawn.
        private(set) var pictures: Set<UInt64> = []

        /// No modelled side.
        init() {}

        /// Each side whose gesture arms carry a model that binds, `L` then `R`: from her `layers` in her package's order
        /// (pieces cut from a layer just after it), on a canvas `canvas` wide and tall, taken from `atlas` (premultiplied,
        /// as the package gives it; none binds nothing), each layer where her package has it (a piece cut out at load
        /// where it was drawn in its host); her cloths cut from `drawn`, the atlas as her renderer draws it, its patches
        /// on (none: `atlas`).
        static func bind(_ layers: [Layer], canvas: P2, atlas: AtlasPixels?, drawn: AtlasPixels? = nil) -> Arms {
            var arms = Arms()
            arms.ids = layers.map(\.id)
            arms.names = layers.map(\.source.name)
            arms.rest = layers.map(\.rest)
            arms.indices = layers.map(\.indices)
            // (Nothing modelled to bind: no work.)
            guard carriesModel(layers.lazy.map(\.source)), let atlas, atlas.width > 0, atlas.height > 0, atlas.pixels.count >= atlas.width * atlas.height * 4 else { return arms }
            let regions = layers.map { inPixels(SIMD4($0.source.atlas.x, $0.source.atlas.y, $0.source.atlas.w, $0.source.atlas.h), width: atlas.width, height: atlas.height) }
            let figure = Figure(layers: layers.map(\.source), regions: regions, rest: arms.rest, indices: arms.indices, atlas: atlas, canvas: canvas,
                                ordinary: layers.map { Arm3D.ordinary($0.source) }, cutPieces: Set(layers.indices.filter { layers[$0].cut }),
                                swinging: Set(layers.indices.filter { layers[$0].swings }),
                                // (A `drawn` not the atlas's size is dropped: her cloths then cut from `atlas`.)
                                drawn: drawn.flatMap { $0.width == atlas.width && $0.height == atlas.height && $0.pixels.count == atlas.pixels.count ? $0 : nil }).withoutCarried()
            for (i, code) in codes.enumerated() {
                guard let side = Side.bind(figure, code) else { continue }
                arms.sides.append((i, side, side.front.map { arms.ids[$0] }))
                arms.pictures.formUnion(side.pictures)
            }
            return arms
        }

        /// Whether any of her layers is a gesture arm that carries a model.
        static func carriesModel(_ sources: some Sequence<RigPlaybackDocument.Layer>) -> Bool {
            sources.contains { $0.role == "arm-variant" && $0.armVariant?.value?.model != nil }
        }

        /// Her scene's layers (`geometry`), in her package's order (`renderSources`, as the Rust port's playback has
        /// them; not her draw order, which her neck's repair may change), taken from `atlas`: `asRead`, her atlas as the
        /// package gives it, premultiplied, nothing patched into it (`RigAtlasPixels.textureData(patches: [])`), as the web
        /// reads its image for them (`bindSteps`'s `read` and `from`, arm3dArm.ts:256, playerSwap.ts:116); `drawn`, the
        /// atlas as her renderer uploads it, its patches on, what her cloths are cut from (arm3dClothLayer.ts:92). Asked
        /// for only when a gesture arm carries a model. A piece cut out of a layer is read where it was drawn in its host
        /// (its own `atlas`, partSplit.ts:728), not from the texture of its own that her renderer draws it from.
        /// `swinging`: the layers (by id) that swing on their own (`RigSceneBindings.swingingOnTheirOwn`).
        static func bind(geometry: RigSceneGeometry, swinging: Set<Int> = [], atlas: () throws -> (asRead: Data, drawn: Data)) rethrows -> Arms {
            let artwork = geometry.artwork
            let width = artwork.atlas.straight.width, height = artwork.atlas.straight.height
            let canvas = P2(artwork.document.pixelCanvas.width, artwork.document.pixelCanvas.height)
            let byID = Dictionary(uniqueKeysWithValues: geometry.layers.map { ($0.id, $0) })
            let layers = artwork.plan.renderSources.compactMap { byID[$0.id] }.map { g in
                Layer(id: g.id, source: g.entry.source, rest: g.rest, indices: g.indices.map(UInt32.init), cut: artwork.plan.cutPixels[g.id] != nil,
                      swings: swinging.contains(g.id))
            }
            guard carriesModel(layers.lazy.map(\.source)) else { return bind(layers, canvas: canvas, atlas: nil) }
            let (asRead, drawn) = try atlas()
            guard asRead.count == width * height * 4 else { return bind(layers, canvas: canvas, atlas: nil) }
            return bind(layers, canvas: canvas, atlas: AtlasPixels(pixels: [UInt8](asRead), width: width, height: height),
                        drawn: drawn.count == asRead.count ? AtlasPixels(pixels: [UInt8](drawn), width: width, height: height) : nil)
        }

        /// A record's `atlas` (0–1) in the pixels of an atlas `width` × `height`, as TS reads a layer from its image
        /// (`atlas.y × atlas.height`, arm3dPrepare.ts:72; `Math.round(src.atlas.y * gpu.atlasHeight)`, arm3dClothLayer.ts:84).
        static func inPixels(_ a: SIMD4<Double>, width: Int, height: Int) -> SIMD4<Double> {
            SIMD4(a[0] * Double(width), a[1] * Double(height), a[2] * Double(width), a[3] * Double(height))
        }


        /// The layers (by id) a modelled side follows the vertices of (arm3DFollow, `followedByArms`): the scene works
        /// them out every frame, shown or not, so a drawn arm hidden while a gesture's is up is followed where it would
        /// be drawn now. A side that did not bind follows nothing.
        var followed: Set<Int> { Set(sides.flatMap { s in s.side.followedLayers.map { ids[$0] } }) }

        /// Which sides play their gestures as a model.
        var modelled: (left: Bool, right: Bool) { (sides.contains { $0.index == 0 }, sides.contains { $0.index == 1 }) }

        /// What each modelled side (`[L, R]`) shows or is raising now (`Arm3DSide.raised`); none while down or going
        /// down, or not modelled.
        var raised: [String?] { [0, 1].map { i in sides.first { $0.index == i }?.side.raised() } }

        /// What each modelled side's (`[L, R]`) gestures are; none where the side is not modelled (for `RigGestureArms(modelled:)`).
        var gestures: [[String]?] { [0, 1].map { i in sides.first { $0.index == i }?.side.gestureNames() } }

        /// `aim`: puts side `index`'s hand where `aim` says; none lets it follow the gestures asked for again.
        mutating func aim(_ index: Int, _ aim: Aim?) {
            for k in sides.indices where sides[k].index == index { sides[k].side.aimAt(aim) }
        }

        /// `aimOf`: the aim that holds side `index`'s arm where `gesture` holds it (as drawn, or its `held` off that).
        func aimOf(_ index: Int, _ gesture: String) -> Aim? { sides.first { $0.index == index }?.side.aimOf(gesture) }

        /// `request`: what each side (`[L, R]`) is asked to raise; one it has no model of puts its arm down.
        mutating func request(_ asked: [String?]) {
            for k in sides.indices { sides[k].side.request(asked[sides[k].index]) }
        }

        /// Each side's arm out of the way from before a gesture arm comes up flat till that is down again (`standAside`):
        /// `flat`, whether one is not down, and whether one is asked for.
        mutating func makeWay(_ flat: [(up: Bool, asked: Bool)]) {
            for k in sides.indices {
                let call = flat[sides[k].index]
                sides[k].side.aside = call.up || (call.asked && !sides[k].side.aimAsked)
            }
        }

        /// Whether each side (`[L, R]`) leaves its place to a gesture arm raised flat: not modelled, or stood aside and gone.
        var leaves: [Bool] { [0, 1].map { i in sides.first { $0.index == i }.map { $0.side.gone && !$0.side.aimAsked } ?? true } }

        /// `applyOpacity`, both sides: steps each to `t` and writes its layers' opacities into `opacities` (by id; a layer
        /// not there is left out). What an arm does held comes round in `loop` seconds (0: none).
        mutating func applyOpacity(time t: Double, loop: Double = 0, _ opacities: inout [Int: Double]) {
            let ids = self.ids
            for k in sides.indices {
                sides[k].side.applyOpacity(t, loop: loop) { layer, value in
                    let id = ids[layer]
                    if opacities[id] != nil { opacities[id] = value }
                }
            }
        }

        /// `applyLift`, both sides, once her layers are deformed (`positions`, by id): `swing` gives the drawn arm of a
        /// layer (by id) as a modelled one stands for it, `chest` her chest's turn and her lean's scale at her shoulders
        /// (a standing figure's), `onBody` her body's lean and lift as her shader puts them on.
        mutating func applyLift(positions: [Int: [SIMD2<Float>]], swing: (Int) -> Swing?, chest: (turn: Double, near: Double)?, onBody: (V3) -> V3) {
            let ids = self.ids, rest = self.rest
            let now = ids.map { positions[$0] }
            for k in sides.indices {
                let base = sides[k].side.bases.first
                sides[k].side.applyLift(positions: now, rest: rest, swing: base.flatMap { swing(ids[$0]) }, chest: chest, onBody: onBody, worn: &worn)
            }
        }

        /// Whether `hangSleeves` moves the vertices of the layer of this id.
        func hangs(_ id: Int) -> Bool { ids.firstIndex(of: id).map { i in sides.contains { $0.side.hangs(i) } } ?? false }

        /// `hangSleeves`, both sides, once each is posed: the layers it moves, by id.
        func hangSleeves(positions: [Int: [SIMD2<Float>]], onBody: (V3) -> V3) -> [Int: [SIMD2<Float>]] {
            let now = ids.map { positions[$0] }
            var out: [Int: [SIMD2<Float>]] = [:]
            for side in sides.map(\.side) {
                for (layer, at) in side.hangSleeves(positions: now, rest: rest, onBody: onBody) { out[ids[layer]] = at }
            }
            return out
        }

        /// What side `side`'s arm wears, by id (`Draw.carried`).
        private func carried(_ side: Side) -> (upper: [Int], lower: [Int]) {
            let own = side.carried
            return (own.upper.map { ids[$0] }, own.lower.map { ids[$0] })
        }

        /// What a touch takes side `side`'s arm by, by id (`Draw.touch`).
        private func touch(_ side: Side) -> Touch? {
            side.touchedAs.map { Touch(gestures: side.followers().map { ids[$0] }, portrait: (side.bases + side.pieces).map { ids[$0] }, on: ids[$0]) }
        }

        /// What her shown arms wear, each layer's transform this frame, by id (`carryTo`).
        var carrying: [Int: [Float]] {
            Dictionary(sides.flatMap { s in s.side.carrying.map { (ids[$0.layer], $0.transform) } }, uniquingKeysWith: { a, _ in a })
        }

        /// `drawModelled`'s arms this frame, each side's leaving one under its own.
        mutating func draws(positions: [Int: [SIMD2<Float>]], onBody: @escaping (V3) -> V3) -> [Draw] {
            let placed = Placed(positions: ids.map { positions[$0] }, rest: rest, indices: indices, onBody: onBody)
            var out: [Draw] = []
            for k in sides.indices {
                let front = sides[k].front
                if let drawn = sides[k].side.leavingFrame(placed) { out.append(Draw(bound: drawn.0, frame: drawn.1, front: front, leaving: true, side: sides[k].index, twist: drawn.0.elbowTwist.value)) }
                if let drawn = sides[k].side.frame(placed) {
                    let cloths = sides[k].side.cloths.filter(\.awake).map { named($0.drawn()) }
                    out.append(Draw(bound: drawn.0, frame: drawn.1, front: front, leaving: false, cloths: cloths, side: sides[k].index, carried: carried(sides[k].side), twist: drawn.0.elbowTwist.value,
                                    touch: touch(sides[k].side)))
                }
            }
            return out
        }

        /// A cloth's layers by id, as the renderer has them.
        private func named(_ cloth: ClothDraw) -> ClothDraw {
            var d = cloth
            d.host = ids[d.host]
            d.over = d.over.map { ids[$0] }
            return d
        }

        /// Each modelled side (`L`, then `R`) and its gestures (`modelledArms`).
        var named: [(side: String, gestures: [String])] { sides.map { (Self.codes[$0.index], $0.side.gestureNames()) } }

        /// Her modelled sides as `draws` have them this frame, for a pose (`captureArms`).
        func taken(_ draws: [Draw]) -> PoseValue {
            .list(sides.map { s in s.side.taken(Self.codes[s.index], draws.filter { $0.side == s.index }) })
        }

        /// Her modelled arms as a pose says (`own`), and which of her layers wear their pictures without the cloth it has
        /// off them; none if it is not of these arms.
        func drawn(pose own: PoseValue) -> (draws: [Draw], worn: [Own])? {
            guard let own = own.list, own.count == sides.count else { return nil }
            var draws: [Draw] = [], worn: [Own] = []
            for (s, own) in zip(sides, own) {
                guard let drawn = s.side.drawn(pose: own, Self.codes[s.index], rest: rest, indices: indices) else { return nil }
                worn += drawn.cloths.map { at, _ in Own(layer: ids[s.side.cloths[at].host], picture: s.side.cloths[at].without) }
                if let arm = drawn.leaving { draws.append(Draw(bound: arm.bound, frame: arm.frame, front: s.front, leaving: true, side: s.index, twist: arm.twist)) }
                if let arm = drawn.now {
                    draws.append(Draw(bound: arm.bound, frame: arm.frame, front: s.front, leaving: false, cloths: drawn.cloths.map { named($0.cloth) }, side: s.index, carried: carried(s.side), twist: arm.twist))
                }
            }
            return (draws, worn)
        }

        /// Her layers wearing their pictures without the cloth cut from them, while it is lifted (by id).
        func wornPictures() -> [Own] {
            sides.flatMap { $0.side.cloths }.filter { $0.awake && worn[$0.host] == $0.piece.id }.map { Own(layer: ids[$0.host], picture: $0.without) }
        }

        /// The gesture layers drawn in their hosts' places, with pictures of their own.
        func follows() -> [Follow] {
            sides.compactMap { s in
                s.side.host.map { host in Follow(host: ids[host], layers: s.side.owns.map { Own(layer: ids[$0.layer], picture: $0.picture) }) }
            }
        }
    }
}

extension Arm3D.Arms {
    /// Every picture its sides are drawn with, by side (`L`, `R`) and name (`Side.namedPictures`).
    var namedPictures: [(name: String, picture: Arm3D.Tex)] {
        sides.flatMap { s in s.side.namedPictures(names).map { (name: "\(s.index == 0 ? "L" : "R"):\($0.name)", picture: $0.picture) } }
    }
}
