import FigureJSONValue
import Foundation
import Testing
import simd
@testable import MyriadFigurePlayer

// What is drawn on a standing figure's lower leg or shoe (standOnLimb, layerGpuAssembly.ts:743, as #113 left it), as
// layerGpuBinding.test.ts and the Rust port's only_a_piece_on_her_lower_leg_stands_with_the_limb_it_is_held_on have it:
// laces let go of their anchor and stand with the shoe point by point; a tag swinging from the shoe keeps its anchor and
// rides it whole; a bow on her thigh and a charm on her sleeve, which do not stand, ride their anchors as before.

/// The test playback (PlayerTests.swift) standing on a ground at 600 below her hips at 400: her legs and shoes, a sleeve,
/// a skirt, laces and a tag on her left shoe (the tag hanging on its own: the inventory has it dangle), a bow on her left
/// thigh, a charm worn on her sleeve, and a ribbon low on her skirt, where she stands but no limb is under it.
/// `sided`: false, her legs and shoes are given no side.
private func shod(sided: Bool = true) throws -> RigSceneMotion {
    func layer(_ name: String, _ role: String, _ rect: [Double], side: String? = nil, mount: String? = nil) -> JSONValue {
        var fields: [String: JSONValue] = ["name": .string(name), "role": .string(role), "group": .string("body"), "side": side.map(JSONValue.string) ?? .null, "fade": .null, "phys": .null,
                 "x": .number(rect[0]), "y": .number(rect[1]), "w": .number(rect[2]), "h": .number(rect[3]), "z": .number(0), "depth": .number(1),
                 "atlas": .object(["x": .number(0), "y": .number(0), "w": .number(0.5), "h": .number(0.5)]), "strands": .array([])]
        if let mount { fields["mount"] = .string(mount) }
        return .object(fields)
    }
    let data = try playback(sampleLayers + [
        layer("legwear-L", "legwear", [110, 400, 35, 190], side: sided ? "L" : nil),
        layer("legwear-R", "legwear", [155, 400, 35, 190], side: sided ? "R" : nil),
        layer("footwear-L", "footwear", [100, 560, 60, 40], side: sided ? "L" : nil),
        layer("footwear-R", "footwear", [150, 560, 60, 40], side: sided ? "R" : nil),
        layer("handwear-R", "handwear", [190, 240, 30, 160], side: "R"),
        layer("bottomwear", "bottomwear", [90, 380, 120, 140]),
        layer("laces", "objects", [105, 565, 30, 20]),
        layer("bow", "objects", [115, 410, 20, 20]),
        layer("charm", "objects", [195, 300, 10, 10], mount: "handwear@r"),
        layer("tag", "objects", [140, 565, 10, 25]),
        layer("ribbon", "objects", [100, 495, 20, 20]),
    ])
    guard case .object(var document) = try JSONDecoder().decode(JSONValue.self, from: data), case .object(var anchors) = document["anchors"] else {
        throw FigureError.invalid("playback")
    }
    anchors["groundY"] = .number(600); document["anchors"] = .object(anchors)
    document["partProfile"] = try JSONValue.parse(#"""
        {"version": 1, "source": "vision", "parts": [{"name": "tag", "layer": "tag", "separate": true, "box": [140, 565, 150, 590], "anchor": [145, 567],
         "bone": "footL", "motion": "dangle", "material": "metal", "stiffness": 0.5, "weight": 0.5}]}
        """#)
    let asset = try RigPreviewAsset(playbackData: try JSONEncoder().encode(JSONValue.object(document)), atlasData: png(width: 64, height: 64))
    return try RigSceneMotion(bindings: try asset.prepareSceneBindings())
}

private func index(_ scene: RigSceneMotion, _ name: String) throws -> Int {
    try #require(scene.bindings.geometry.layers.firstIndex { $0.entry.source.name == name })
}

@Test func herLegsAndShoesOfNoSideStandOnTheSidesTheyAreDrawnOnAndTradePlacesAsHers() throws {
    let sided = try shod(), sideless = try shod(sided: false)
    for name in ["legwear-L", "legwear-R", "footwear-L", "footwear-R"] {
        let own = try index(sideless, name)
        // On the leg it is drawn over (bindStanding), not carried whole...
        #expect(sideless.bindings.layers[own].policy.shaderGlobalTransform == false, "\(name)")
        #expect(sideless.bindings.hosts[sideless.bindings.geometry.layers[own].id]?.binding.input.standing ==
                sided.bindings.hosts[sided.bindings.geometry.layers[own].id]?.binding.input.standing, "\(name)")
    }
    // ...and drawn with that leg as the freer one comes over the other (legOrder.ts).
    #expect(sideless.legOrder?.slots == sided.legOrder?.slots)
    #expect(sideless.legOrder?.sides == sided.legOrder?.sides)
}

// (On the main thread: in a debug build this test's own frames, players and scenes held by value, leave too little of a
// test thread's stack for hers.)
@Test @MainActor func onlyAPieceOnHerLowerLegStandsWithTheLimbItIsHeldOn() throws {
    let scene = try shod(), entries = scene.bindings.surfaces.attachments.entries, layers = scene.bindings.layers
    let shoe = try index(scene, "footwear-L"), laces = try index(scene, "laces"), tag = try index(scene, "tag"), bow = try index(scene, "bow"), charm = try index(scene, "charm")
    let shoeID = scene.bindings.geometry.layers[shoe].id
    // Laces let go of the shoe's anchor and are a patch of it, drawn with that leg (`rides`)...
    #expect(entries[laces].attachment == nil)
    #expect(entries[laces].rides == "footwear-L")
    #expect(!entries[laces].hangsWhole && layers[laces].localDynamic, "its own points carried by the shoe's bones")
    // ...by the shoe's bones, lean and stance, not the ones its own box would give it, and the shoe's column under it.
    let own = layers[laces].local.secondary.input, limb = layers[shoe].local.secondary.input
    // (Its own box would give it the same bones and lean here; its stance, about its own middle, it would not.)
    #expect(own.figureSkin == limb.figureSkin && own.figurePitch == limb.figurePitch)
    #expect(own.standing == limb.standing && own.standing != nil)
    let column = try #require(own.figureColumn), rest = scene.bindings.geometry.layers[laces].rest
    #expect(column.axis.count == rest.count)
    #expect(column == scene.bindings.surfaces.attachments.entries[laces].limb?.column)
    // (The scene's own binding of it, which an attachment of it would read, is the same.)
    #expect(scene.bindings.hosts[scene.bindings.geometry.layers[laces].id]?.binding.input.figureColumn == column)
    // Its points lower on the shoe swing further with the toe.
    let top = try #require(rest.indices.min { rest[$0].y < rest[$1].y }), bottom = try #require(rest.indices.max { rest[$0].y < rest[$1].y })
    #expect(try #require(column.reach)[bottom] > column.reach![top])
    // A tag swinging from the shoe keeps its anchor and rides it whole: its own bones would carry it a second time.
    #expect(entries[tag].attachment?.hostID == shoeID)
    #expect(entries[tag].earwear != nil && entries[tag].rides == nil && entries[tag].limb == nil)
    #expect(entries[tag].hangsWhole && !layers[tag].localDynamic)
    // A ribbon low on her skirt stands, but no limb's column is under it: it keeps its anchor and rides it whole too.
    let ribbon = try index(scene, "ribbon"), skirt = try index(scene, "bottomwear")
    #expect(layers[ribbon].local.secondary.input.standing != nil)
    #expect(entries[ribbon].attachment?.hostID == scene.bindings.geometry.layers[skirt].id)
    #expect(entries[ribbon].earwear == nil && entries[ribbon].limb == nil && entries[ribbon].rides == nil)
    #expect(entries[ribbon].hangsWhole && !layers[ribbon].localDynamic)
    // A bow on her thigh and a charm on her sleeve do not stand: they ride their anchors as any rigid piece does.
    for kept in [bow, charm] {
        #expect(entries[kept].attachment != nil && entries[kept].rides == nil && !entries[kept].hangsWhole, "\(scene.bindings.geometry.layers[kept].entry.source.name)")
    }
    // Her legs' layers trade places with what stands on them and what hangs from them.
    let order = try #require(scene.legOrder)
    for (i, name) in [(laces, "laces"), (tag, "tag")] {
        let slot = try #require(order.slots.firstIndex(of: i), "\(name)")
        #expect(order.sides[slot] == "L", "\(name)")
    }
    #expect(!order.slots.contains(charm))
}

@Test func whatStandsOnALimbIsDrawnWithItsLegAndWhatHangsFromOneByItsAnchor() throws {
    let layers = [RigLegOrder.Layer(name: "legwear-L", role: "legwear", side: "L", hostName: nil),
                  RigLegOrder.Layer(name: "legwear-R", role: "legwear", side: "R", hostName: nil),
                  RigLegOrder.Layer(name: "laces", role: "objects", side: nil, hostName: nil, rides: "legwear-R"),
                  RigLegOrder.Layer(name: "tag", role: "objects", side: nil, hostName: "legwear-L", rides: "legwear-R"),
                  RigLegOrder.Layer(name: "charm", role: "objects", side: nil, hostName: nil)]
    let order = try #require(RigLegOrder(layers))
    #expect(order.slots == [0, 1, 2, 3])
    // Its host first, then the limb it stands with.
    #expect(order.sides == ["L", "R", "R", "L"])
}

/// Steps her `frames` sixtieths of a second with `driver`, as a host steps her (`RigBodyPosture`), and draws the last.
private func held(_ scene: inout RigSceneMotion, _ driver: RigDriver, frames: Int) throws -> RigSceneMotion.Frame {
    var posture = RigBodyPosture(), frame: RigSceneMotion.Frame?
    for i in 1...frames {
        let input = posture.step(driver, scene: scene, time: Double(i) / 60, elapsed: 1.0 / 60)
        try scene.step(input, elapsed: 1.0 / 60)
        frame = try scene.present(physical: input, visible: .init(driver: input.driver, time: Double(i) / 60, irisRebound: RigIrisRebound(), closedEyes: RigClosedEyePresentation(layers: scene.document.features)))
    }
    return try #require(frame)
}

// (On the main thread: in a debug build this test's own frames, players and scenes held by value, leave too little of a
// test thread's stack for hers.)
@Test @MainActor func aTagHangingFromHerShoeIsPlacedByItsAnchorAloneAndLacesTurnWithTheShoe() throws {
    var driver = RigDriver.workbench
    driver.idle = false; driver.hairWind = false; driver.blink = false; driver.breathing = false; driver.talk = false
    driver.torsoTurn = 0.8; driver.bodyPitch = 0.6
    var scene = try shod()
    let frame = try held(&scene, driver, frames: 30)
    func drawn(_ name: String) throws -> RigSceneMotion.Layer {
        let id = scene.bindings.geometry.layers[try index(scene, name)].id
        return try #require(frame.layers.first { $0.id == id })
    }
    // The tag's vertices stay as drawn; its anchor on the shoe carries it, as the shoe has gone.
    let tag = try drawn("tag"), tagRest = scene.bindings.geometry.layers[try index(scene, "tag")].rest
    #expect(tag.positions == tagRest)
    #expect(abs(tag.transform[6]) + abs(tag.transform[7]) > 1, "\(tag.transform)")
    // The laces' own vertices move, by the shoe's bones and column.
    let laces = try drawn("laces"), lacesRest = scene.bindings.geometry.layers[try index(scene, "laces")].rest
    #expect(zip(laces.positions, lacesRest).map { simd_length($0 - $1) }.max()! > 1)
    #expect(laces.transform == [1, 0, 0, 0, 1, 0, 0, 0, 1])
    // Each point of the laces goes where the shoe's would there: the shoe's bones, stance and column at that point.
    let shoe = try index(scene, "footwear-L"), shoeID = scene.bindings.geometry.layers[shoe].id
    let limbs = RigAttachmentBindings.Limbs(layers: scene.document.layers.enumerated().map { RigFigureColumns.Limb(name: $0.element.name, role: $0.element.role, x: $0.element.x, y: $0.element.y, w: $0.element.w, h: $0.element.h, z: $0.element.z, id: $0.offset) },
                                            sources: [shoeID: .init(name: "footwear-L", role: "footwear", x: 100, y: 560, w: 60, h: 40, z: 0, id: shoeID)], images: scene.bindings.geometry.artwork.images)
    let lacesBinding = scene.bindings.layers[try index(scene, "laces")].local.secondary
    var worst = 0.0
    for v in stride(from: 0, to: lacesRest.count, by: 7) {
        let p = SIMD2(Double(lacesRest[v].x), Double(lacesRest[v].y))
        var onShoe = scene.bindings.layers[shoe].local.secondary
        onShoe.carryColumn(limbs.column(rest: [lacesRest[v]], host: shoeID, leg: RigBodyTurnKeyforms.standingLeg(scene.document.anchors)))
        let mine = RigSecondaryDeformation.deform(p, rest: p, vertex: v, binding: lacesBinding, frame: scene.secondary)
        let shoes = RigSecondaryDeformation.deform(p, rest: p, vertex: 0, binding: onShoe, frame: scene.secondary)
        worst = max(worst, simd_length(mine - shoes))
    }
    #expect(worst < 1e-6, "\(worst)")
    // The tag's anchor goes exactly where the shoe's surface there has gone, and no further: its own bones add nothing.
    let hold = try #require(scene.bindings.surfaces.attachments.entries[try index(scene, "tag")].attachment)
    let mesh = try #require(scene.bindings.hosts[shoeID]?.mesh), at = try #require(mesh.bind(x: hold.x, y: hold.y))
    let surface = try mesh.sample(at), m = tag.transform
    let anchor = SIMD2(Double(m[0]) * hold.x + Double(m[3]) * hold.y + Double(m[6]), Double(m[1]) * hold.x + Double(m[4]) * hold.y + Double(m[7]))
    #expect(simd_length(anchor - surface) < 1e-2, "\(anchor) against \(surface)")
}

// What rides a standing sleeve takes the sleeve's column at its anchor and a pixel across (bindAttachmentRide), not the
// sleeve's own per vertex; where it is placed without the sleeve's mesh, by its binding alone, that column turns it.
@Test func whatRidesAStandingSleeveTurnsByTheSleevesColumnAtItsAnchor() throws {
    var driver = RigDriver.workbench
    driver.idle = false; driver.hairWind = false; driver.blink = false; driver.breathing = false; driver.talk = false
    driver.torsoTurn = 0.8
    var scene = try shod()
    _ = try held(&scene, driver, frames: 30)
    let frame = scene.secondary
    let sleeve = try index(scene, "handwear-R"), charm = try index(scene, "charm")
    let sleeveID = scene.bindings.geometry.layers[sleeve].id, charmID = scene.bindings.geometry.layers[charm].id
    let images = scene.bindings.geometry.artwork.images, box = RigFigureColumns.Box(x: 190, y: 240, w: 30, h: 160)
    func column(_ a: RigLayerAttachment) -> RigFigureColumns.Binding? {
        RigFigureColumns.bind(rest: [.init(Float(a.x), Float(a.y)), .init(Float(a.x + 1), Float(a.y))], box: box, art: images[sleeveID])
    }
    // In her scene, held by the sleeve's mesh: the column at its anchor.
    let worn = try #require(scene.bindings.surfaces.attachments.entries[charm].attachment)
    #expect(worn.hostID == sleeveID && worn.meshSamples != nil)
    let atAnchor = try #require(column(worn))
    #expect(worn.binding.input.figureColumn == atAnchor)
    // Held without it (the sleeve's mesh unknown), placed by its binding: as the sleeve's column turns that point.
    var host = try #require(scene.bindings.hosts[sleeveID]); host.mesh = nil
    let source = RigLayerAttachment.Source(layer: scene.document.layers[charm], id: charmID)
    var bare = try #require(try RigLayerAttachment.bind(source: source, hosts: [host], anchors: .init(neckTop: 200, neckBottom: 240), chestWeights: nil, canvasWidth: 300, readPixels: { images[$0.id] }))
    #expect(bare.meshSamples == nil && bare.x == worn.x && bare.y == worn.y)
    let limb = RigFigureColumns.Limb(name: "handwear-R", role: "handwear", x: box.x, y: box.y, w: box.w, h: box.h, z: 0, id: sleeveID)
    bare.carryColumn(.init(layers: [limb], sources: [sleeveID: limb], images: images), host: host.source, leg: nil)
    #expect(bare.binding.input.figureColumn == atAnchor)
    let m = try bare.transform(frame: frame, host: host), p = SIMD2(bare.x, bare.y)
    let origin = SIMD2(Double(m[0]) * p.x + Double(m[3]) * p.y + Double(m[6]), Double(m[1]) * p.x + Double(m[4]) * p.y + Double(m[7]))
    func placed(_ column: RigFigureColumns.Binding?) throws -> SIMD2<Double> {
        RigSecondaryDeformation.deform(p, rest: p, vertex: 0, binding: try host.binding.attachmentSampling(chestWeights: nil, bodyTurnKeyform: bare.binding.input.bodyTurnKeyform, figureColumn: column), frame: frame)
    }
    let turned = try placed(atAnchor), bust = try placed(nil)
    #expect(simd_length(origin - turned) < 1e-3, "\(origin) against \(turned)")
    #expect(simd_length(turned - bust) > 0.5, "the column turns it: \(turned) against \(bust)")
}
