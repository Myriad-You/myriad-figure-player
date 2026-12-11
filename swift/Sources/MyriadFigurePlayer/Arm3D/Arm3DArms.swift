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
        /// One of her layers as a side is bound from it: its id, its record, its mesh at rest, and where its pixels are
        /// in the atlas, in its pixels (x, y, w, h; none, its record's own `atlas` times the atlas's size).
        struct Layer: Sendable {
            var id: Int
            var source: RigPlaybackDocument.Layer
            var rest: [SIMD2<Float>]
            var indices: [UInt32]
            var region: SIMD4<Double>? = nil
            /// A piece cut out of a layer she shared (`RigArtworkPlan.cutPixels`).
            var cut = false
        }

        private var sides: [(index: Int, side: Side, front: [Int])] = []
        private var ids: [Int] = []
        /// Her layers' names, by place (for `namedPictures`, which the parity test reads).
        private var names: [String] = []
        private var rest: [[SIMD2<Float>]] = []
        private var indices: [[UInt32]] = []
        /// Which of her layers (by place) wear a cloth's cut now, by the cloth's piece.
        private var worn: [Int: UInt64] = [:]
        /// Every picture her modelled sides are drawn with, their gesture layers' own too, as bound: what the renderer
        /// keeps uploaded while she wears them (`Arm3D.View.keep`), however many frames go by without one of them drawn.
        private(set) var pictures: Set<UInt64> = []

        /// No modelled side.
        init() {}

        /// Each side whose gesture arms carry a model that binds, `L` then `R`: from her `layers` in her package's order
        /// (pieces cut from a layer just after it), on a canvas `canvas` wide and tall, drawn from `atlas` (premultiplied; none binds nothing).
        /// `readRows`: how many of the atlas's top rows her package's atlas has (none, all), pieces laid below them.
        static func bind(_ layers: [Layer], canvas: P2, atlas: AtlasPixels?, readRows: Int? = nil) -> Arms {
            var arms = Arms()
            arms.ids = layers.map(\.id)
            arms.names = layers.map(\.source.name)
            arms.rest = layers.map(\.rest)
            arms.indices = layers.map(\.indices)
            // (Nothing modelled to bind: no work.)
            guard carriesModel(layers.lazy.map(\.source)), let atlas, atlas.width > 0, atlas.height > 0, atlas.pixels.count >= atlas.width * atlas.height * 4 else { return arms }
            let regions = layers.map { $0.region ?? inPixels(SIMD4($0.source.atlas.x, $0.source.atlas.y, $0.source.atlas.w, $0.source.atlas.h), width: atlas.width, height: readRows ?? atlas.height) }
            let figure = Figure(layers: layers.map(\.source), regions: regions, rest: arms.rest, indices: arms.indices, atlas: atlas, canvas: canvas,
                                ordinary: layers.map { Arm3D.ordinary($0.source) }, cutPieces: Set(layers.indices.filter { layers[$0].cut }), readRows: readRows)
            for (i, code) in [(0, "L"), (1, "R")] {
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
        /// them; not her draw order, which her neck's repair may change), drawn from `texture`: the atlas as her renderer
        /// uploads it, premultiplied, its patches on (`RigAtlasPixels.textureData(patches:)` with her bindings'
        /// `texturePatches`), asked for only when a gesture arm carries a model. A piece cut out of a layer draws its own
        /// pixels, not the atlas's (`createCutTexture`): they are laid below the atlas, as the Rust port's split lays
        /// them, and read from there.
        static func bind(geometry: RigSceneGeometry, texture: () throws -> Data) rethrows -> Arms {
            let artwork = geometry.artwork
            let width = artwork.atlas.straight.width, height = artwork.atlas.straight.height
            let canvas = P2(artwork.document.pixelCanvas.width, artwork.document.pixelCanvas.height)
            let byID = Dictionary(uniqueKeysWithValues: geometry.layers.map { ($0.id, $0) })
            var layers = artwork.plan.renderSources.compactMap { byID[$0.id] }.map { g in
                Layer(id: g.id, source: g.entry.source, rest: g.rest, indices: g.indices.map(UInt32.init), cut: artwork.plan.cutPixels[g.id] != nil)
            }
            guard carriesModel(layers.lazy.map(\.source)) else { return bind(layers, canvas: canvas, atlas: nil) }
            let texture = try texture()
            guard texture.count == width * height * 4 else { return bind(layers, canvas: canvas, atlas: nil) }
            let regions = layers.map { SIMD4($0.source.atlas.x, $0.source.atlas.y, $0.source.atlas.w, $0.source.atlas.h) }
            let cuts = laid(artwork.plan.laidCuts, at: layers.indices.filter { layers[$0].cut }.map { (name: layers[$0].source.name, layer: $0) })
            let (atlas, moved) = laidBelow(AtlasPixels(pixels: [UInt8](texture), width: width, height: height), regions: regions, cuts: cuts)
            for i in layers.indices { layers[i].region = moved[i] }
            return bind(layers, canvas: canvas, atlas: atlas, readRows: height)
        }

        /// A record's `atlas` (0–1) in the pixels of an atlas `width` × `height`, as TS reads a layer from its image
        /// (`atlas.y × atlas.height`, arm3dPrepare.ts:72; `Math.round(src.atlas.y * gpu.atlasHeight)`, arm3dClothLayer.ts:84).
        static func inPixels(_ a: SIMD4<Double>, width: Int, height: Int) -> SIMD4<Double> {
            SIMD4(a[0] * Double(width), a[1] * Double(height), a[2] * Double(width), a[3] * Double(height))
        }

        /// Every piece cut out (`laidCuts`, as the Rust port's split lays them: her inventory's order, a duplicate's too),
        /// each at its layer's place (`drawn`, by the piece's name) if she draws it, none if not.
        static func laid(_ laidCuts: [(name: String, pixels: RigContactRaster)], at drawn: [(name: String, layer: Int)]) -> [(layer: Int?, pixels: RigContactRaster)] {
            let place = Dictionary(drawn.map { ($0.name, $0.layer) }, uniquingKeysWith: { a, _ in a })
            return laidCuts.map { (layer: place[$0.name], pixels: $0.pixels) }
        }

        /// `PAD` (split.rs): transparent pixels about each piece laid below the atlas.
        static let piecePad = 8

        /// `atlas` with each cut piece's own pixels (straight; premultiplied here as the renderer premultiplies them) laid
        /// below it, in the order given (her inventory's, as the Rust port's split lays them; a piece of no layer of hers,
        /// cut from a duplicate she does not draw, takes its place all the same), and each layer's region (`regions`, by
        /// place, 0–1 of `atlas`) where its pixels now are, in the pixels of the atlas returned. A layer's own pixels have
        /// not moved: its region is `inPixels` of `atlas`, as TS reads it, never taken to the taller atlas's 0–1 and back,
        /// which can miss by a last bit. Should any piece not fit (wider
        /// than the atlas less a pad either side, or not whole), none is laid, as the Rust port's split then leaves her
        /// whole.
        ///
        /// The pieces are laid as the Rust port's split lays them, and their regions read as it reads them: side by side
        /// on shelves `piecePad` apart, the atlas grown to a multiple of 4 rows, so what a piece's edge is read against is
        /// what it is there, rows left clear (an atlas ending at a piece's last row would hold that row past it, where
        /// sampling goes a texel over the edge: a gem's lower edge read solid, not fading); each region its share of that
        /// atlas in singles, as a moved region is kept there, times its size (a last bit off the pixel it was laid at, as
        /// there). Not as the Rust port's split in two ways, each for her scene as this port draws it: her
        /// pieces are laid however tall the atlas grows past `ATLAS_MAX_SIDE` (this atlas is only read here, never
        /// uploaded; there the atlas is one texture and a piece must fit it); and one not laid stays a layer, read where her
        /// package has it. Her renderer draws each piece from its own texture (`RigArtworkPlan.cutPixels`) whatever the
        /// atlas's size, so her pieces are her layers here as they are there, where the Rust port, not splitting, has none.
        /// (Nor are the rows the Rust port reserves below them for a drawn mouth laid, which take its regions to a taller
        /// atlas again.)
        static func laidBelow(_ atlas: AtlasPixels, regions: [SIMD4<Double>], cuts: [(layer: Int?, pixels: RigContactRaster)]) -> (AtlasPixels, [SIMD4<Double>]) {
            let w = atlas.width, h = atlas.height, pad = piecePad
            var out = regions.map { inPixels($0, width: w, height: h) }
            guard !cuts.isEmpty, cuts.allSatisfy({ $0.pixels.valid && $0.pixels.width + 2 * pad <= w && ($0.layer.map { $0 < regions.count } ?? true) }) else { return (atlas, out) }
            var (x, y, shelf) = (pad, h + pad, 0)
            var places: [(x: Int, y: Int)] = []
            for cut in cuts {
                if x + cut.pixels.width + pad > w { (x, y, shelf) = (pad, y + shelf + pad, 0) }
                places.append((x, y))
                x += cut.pixels.width + pad
                shelf = Swift.max(shelf, cut.pixels.height)
            }
            let grown = (y + shelf + pad + 3) / 4 * 4
            var pixels = atlas.pixels
            pixels.append(contentsOf: repeatElement(0, count: (grown - h) * w * 4))
            // A share of the grown atlas in singles, as the Rust port keeps a moved region, times its size.
            func kept(_ n: Int, of size: Int) -> Double { Double(Float(n) / Float(size)) * Double(size) }
            for (cut, place) in zip(cuts, places) {
                let own = [UInt8](RigAtlasPixels.premultiply(cut.pixels.pixels))
                let row = cut.pixels.width * 4
                for r in 0..<cut.pixels.height {
                    let at = ((place.y + r) * w + place.x) * 4
                    pixels.replaceSubrange(at..<at + row, with: own[r * row..<(r + 1) * row])
                }
                if let layer = cut.layer { out[layer] = SIMD4(kept(place.x, of: w), kept(place.y, of: grown), kept(cut.pixels.width, of: w), kept(cut.pixels.height, of: grown)) }
            }
            return (AtlasPixels(pixels: pixels, width: w, height: grown), out)
        }

        /// Which sides play their gestures as a model (for `RigGestureArms(modelled:)`).
        var modelled: (left: Bool, right: Bool) { (sides.contains { $0.index == 0 }, sides.contains { $0.index == 1 }) }

        /// What each modelled side (`[L, R]`) shows or is raising now (`Arm3DSide.raised`); none while down or going
        /// down, or not modelled.
        var raised: [String?] { [0, 1].map { i in sides.first { $0.index == i }?.side.raised() } }

        /// `follow`: raises on each side the gesture whose driver is strongest past a half.
        mutating func follow(_ d: RigDriver) {
            for k in sides.indices {
                let best = RigGestureArms.strongest(d, side: sides[k].index, among: sides[k].side.gestureNames())
                sides[k].side.request(best)
            }
        }

        /// `applyOpacity`, both sides: steps each to `t` and writes its layers' opacities into `opacities` (by id; a layer
        /// not there is left out).
        mutating func applyOpacity(time t: Double, _ opacities: inout [Int: Double]) {
            let ids = self.ids
            for k in sides.indices {
                sides[k].side.applyOpacity(t) { layer, value in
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

        /// `drawModelled`'s arms this frame, each side's leaving one under its own.
        mutating func draws(positions: [Int: [SIMD2<Float>]], onBody: @escaping (V3) -> V3) -> [Draw] {
            let placed = Placed(positions: ids.map { positions[$0] }, rest: rest, indices: indices, onBody: onBody)
            var out: [Draw] = []
            for k in sides.indices {
                let front = sides[k].front
                if let drawn = sides[k].side.leavingFrame(placed) { out.append(Draw(bound: drawn.0, frame: drawn.1, front: front, leaving: true)) }
                if let drawn = sides[k].side.frame(placed) {
                    let ids = self.ids
                    let cloths = sides[k].side.cloths.filter(\.awake).map { c in
                        var d = c.drawn()
                        d.host = ids[d.host]
                        d.over = d.over.map { ids[$0] }
                        return d
                    }
                    out.append(Draw(bound: drawn.0, frame: drawn.1, front: front, leaving: false, cloths: cloths))
                }
            }
            return out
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
