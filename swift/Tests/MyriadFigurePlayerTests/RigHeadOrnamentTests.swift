import CoreGraphics
import FigureJSONValue
import Foundation
import ImageIO
import Testing
import UniformTypeIdentifiers
@testable import MyriadFigurePlayer

// A head ornament the inventory says hangs is pinned in the hair: only what hangs below its pinned piece swings
// (bindHangingPhysics, ornamentHangStart, earwearPhysics.ts). One on the back hair drawn over the front hair is pinned on
// the side of the head and goes across as the coiffure does as the head turns (overFrontHair, carryWithCoiffure,
// layerAttachment.ts).

/// A drawing `width` × `height`, clear but for rows `pinned` filled across and, below them to row `bottom`, a chain
/// across `chain` down to row `bend`, then across `lower`.
private func ornament(width: Int = 20, height: Int = 40, pinned: Range<Int> = 0..<10, chain: Range<Int> = 9..<11, bend: Int = 40,
                      lower: Range<Int> = 9..<11, bottom: Int = 39) -> RigContactRaster {
    var pixels = [UInt8](repeating: 0,count: width * height * 4)
    for y in 0..<height {
        for x in 0..<width where pinned.contains(y) || (y >= pinned.upperBound && y <= bottom && (y < bend ? chain : lower).contains(x)) {
            pixels[(y * width + x) * 4 + 3] = 255
        }
    }
    return .init(width: width,height: height,pixels: pixels)
}

@Test func aHeadOrnamentHangsFromBelowTheLastRowItFillsAlmostAsMuchAsItsFullest() throws {
    func start(_ art: RigContactRaster?) -> SIMD2<Double>? { RigEarwearPhysics.ornamentHangStart(x: 100,y: 50,w: 40,h: 80,image: art) }
    // Filled across to row 9, then a chain two wide under its middle: it hangs from the top of row 10, under the chain.
    let middle = SIMD2<Double>(100 + 10.0 / 20 * 40,50 + 10.0 / 40 * 80)
    #expect(start(ornament()) == middle)
    // Across, the middle of the top of what hangs, its first tenth (at least two rows): the chain going aside lower down
    // does not count...
    #expect(start(ornament(bend: 13,lower: 15..<17)) == middle)
    // ...and its tenth rounded as Math.round does, a half up: 25 rows hang, so three are the top, the third aside.
    let aside = SIMD2<Double>(100 + 12.0 / 20 * 40,70)
    #expect(start(ornament(bend: 12,lower: 15..<17,bottom: 34)) == aside)
    // A row filled 45% as much as its fullest, or more, is still the pinned piece; one filled less hangs.
    #expect(start(ornament(pinned: 0..<10,chain: 0..<9,bend: 11,lower: 9..<11))?.y == 50 + 11.0 / 40 * 80)
    #expect(start(ornament(pinned: 0..<10,chain: 0..<8,bend: 11,lower: 9..<11))?.y == 70)
    // Too little hanging below it to swing (less than 15% of its rows: one of 11, not two of 12), nothing drawn, or no
    // drawing: nothing hangs.
    #expect(start(ornament(bottom: 10)) == nil)
    #expect(start(ornament(bottom: 11)) != nil)
    // Just 15% of its rows hanging is enough: three of twenty.
    #expect(start(ornament(height: 20,pinned: 0..<17,bottom: 19)) != nil)
    #expect(start(ornament(height: 20,pinned: 0..<17,bottom: 18)) == nil)
    #expect(start(.init(width: 20,height: 40,pixels: .init(repeating: 0,count: 20 * 40 * 4))) == nil)
    #expect(start(nil) == nil)
}

@Test func theFaceHidesAFarEarringFromALittleWayOutUntilItIsBack() {
    func behind(_ side: Double, _ degrees: Double, _ before: Bool = false) -> Bool { RigEarwearPhysics.behindFace(side: side,turnSine: sin(degrees * .pi / 180),before: before) }
    #expect(behind(1,30) && !behind(-1,30) && behind(-1,-30) && !behind(1,0) && !behind(1,0,true))
    // Swaying about where it changes, it changes once.
    var was = false
    let seen = [0, 1.5, 2.1, 1.9, 2.1, 1.5, 2.5, 8, 13, 8, 2, 0.5, -0.1, 0.5, 1.9, -3].map { degrees -> Bool in was = behind(1,degrees,was); return was }
    #expect(seen.map { $0 ? 1 : 0 } == [0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0])
}

@Test func anEarringDrawnOverTheFaceLiesOnItWithAllItsLayers() throws {
    func source(_ id: Int, _ x: Double, _ y: Double, _ w: Double, _ h: Double) throws -> RigLayerAttachment.Source {
        let atlas = #""atlas":{"x":0,"y":0,"w":1,"h":1}"#
        let json = #"{"name":"\#(id)","role":"\#(id == 0 ? "face" : "earwear")","group":"head","x":\#(x),"y":\#(y),"w":\#(w),"h":\#(h),"z":0,"depth":1,"strands":[],\#(atlas)}"#
        return .init(layer: try JSONDecoder().decode(RigPlaybackDocument.Layer.self,from: Data(json.utf8)),id: id)
    }
    let face = try source(0,300,200,400,400)
    func solid(_ w: Int, _ h: Int) -> RigContactRaster { .init(width: w,height: h,pixels: .init(repeating: 255,count: w * h * 4)) }
    func over(_ at: [Double], _ read: RigLayerAttachment.ReadPixels? = nil) throws -> Bool {
        let drops = try at.enumerated().map { try source($0.offset + 1,$0.element,400,50,100) }
        return RigEarwearPhysics.liesOnFace(drops,face: face,readPixels: read ?? { $0.id == 0 ? solid(200,200) : solid(25,50) })
    }
    #expect(try !over([250]) && !over([700]) && over([260]) && over([280]) && over([400]))
    #expect(try over([250,400]))
    #expect(try !over([280]) { $0.id == 0 ? solid(200,200) : nil } && !over([280]) { $0.id == 0 ? nil : solid(25,50) })
}

@Test func whatHangsFromAHeadOrnamentSwingsFromWhereItStartsToHang() throws {
    // Pendula alike but for where they hang from: one hung from the bottom of its pinned piece swings there whatever
    // anchor it is given, as one with no such point given that anchor does.
    let tuning = RigPartPhysics.pendulumDefault, from = SIMD2(130.0,90.0)
    var hung = RigEarwearPhysics(length: 60,faceHeight: 140,side: 1,tuning: tuning,from: from)
    var given = RigEarwearPhysics(length: 60,faceHeight: 140,side: 1,tuning: tuning)
    var elsewhere = RigEarwearPhysics(length: 60,faceHeight: 140,side: 1,tuning: tuning)
    var a = [Float]([1,0,0,0,1,0,0,0,1]), b = a, c = a
    for step in 0...30 {
        // Carried faster and faster, so that it swings.
        let time = Double(step) / 60, carry: [Float] = [1,0,0,0,1,0,Float(step * step) * 0.04,Float(step) * 0.5,1]
        a = carry; b = carry; c = carry
        hung.apply(anchor: SIMD2(100,40),matrix: &a,time: time,yaw: 0.3,nod: 0,enabled: true)
        given.apply(anchor: from,matrix: &b,time: time,yaw: 0.3,nod: 0,enabled: true)
        elsewhere.apply(anchor: SIMD2(100,40),matrix: &c,time: time,yaw: 0.3,nod: 0,enabled: true)
    }
    #expect(a == b && a != c)
}

/// Keys over the whole head moving its right more than its left, for head ornaments and the back hair.
private func ornamentKeys() throws -> JSONValue {
    let key = try JSONValue.parse(#"{"box": [0, 0, 300, 400], "grid": 2, "back": [0, 0, -8, 0, 0, 0, -8, 0]}"#)
    return .object(["headwear": .object(["plus": key, "minus": key]), "back-hair": .object(["plus": key, "minus": key])])
}

/// 64 × 64, filled but for its top right quarter, which is clear but for rows 0…9 filled across and a chain two wide,
/// columns 15 and 16 of the quarter, below them to its bottom.
private func atlas() throws -> Data {
    let size = 64
    var pixels = [UInt8](repeating: 0,count: size * size * 4)
    for y in 0..<size {
        for x in 0..<size where x < 32 || y >= 32 || y < 10 || x - 32 == 15 || x - 32 == 16 {
            let i = (y * size + x) * 4
            pixels[i] = 230; pixels[i + 1] = 180; pixels[i + 2] = 150; pixels[i + 3] = 255
        }
    }
    // (The image holds its own copy of the pixels: one drawn over this array would read it after it is gone.)
    let provider = try #require(CGDataProvider(data: Data(pixels) as CFData))
    let image = try #require(CGImage(width: size,height: size,bitsPerComponent: 8,bitsPerPixel: 32,bytesPerRow: size * 4,space: CGColorSpaceCreateDeviceRGB(),
                                     bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),provider: provider,decode: nil,shouldInterpolate: false,intent: .defaultIntent))
    let data = NSMutableData()
    let destination = try #require(CGImageDestinationCreateWithData(data,UTType.png.identifier as CFString,1,nil))
    CGImageDestinationAddImage(destination,image,nil)
    #expect(CGImageDestinationFinalize(destination))
    return data as Data
}

/// The test playback (PlayerTests.swift) with back hair and a fringe over it, the head keyed to turn when `keyed`, and
/// head ornaments: a tassel the inventory says hangs, drawn as a pinned bar and a chain under it (the atlas's top right
/// quarter), and a charm it says hangs too, drawn filled; on the back hair, a pin drawn over the fringe and half on it,
/// one drawn behind it, one listed before it, and one only a sliver on it; and one on the fringe itself. The fringe is
/// drawn under the ornaments but for `fringeZ`; without `drawnAt`, no layer of these says where it is drawn, and each is
/// drawn in its place in the list.
private func ornamented(keyed: Bool, fringeZ: Double = 1, drawnAt: Bool = true) throws -> RigSceneMotion {
    func layer(_ name: String, _ role: String, _ rect: [Double], z: Double, quarter: Double = 0) -> JSONValue {
        var fields: [String: JSONValue] = ["name": .string(name), "role": .string(role), "group": .string("head"), "side": .null, "fade": .null, "phys": .null,
                 "x": .number(rect[0]), "y": .number(rect[1]), "w": .number(rect[2]), "h": .number(rect[3]), "depth": .number(1.2),
                 "atlas": .object(["x": .number(quarter), "y": .number(0), "w": .number(0.5), "h": .number(0.5)]), "strands": .array([])]
        if drawnAt { fields["z"] = .number(z) }
        return .object(fields)
    }
    func part(_ name: String, _ layer: String, _ box: [Double]) -> JSONValue {
        .object(["name": .string(name), "layer": .string(layer), "separate": .bool(true), "box": .array(box.map(JSONValue.number)),
                 "anchor": .array([.number(box[0]), .number(box[1])]), "bone": .string("head"), "motion": .string("dangle"),
                 "material": .string("metal"), "stiffness": .number(0.5), "weight": .number(0.5)])
    }
    let data = try playback(sampleLayers + [
        layer("back-hair", "back-hair", [0, 0, 300, 260], z: 0),
        layer("early", "headwear", [120, 115, 60, 20], z: 0.5),
        layer("front-hair", "front-hair", [150, 0, 150, 200], z: fringeZ),
        layer("tassel", "headwear", [20, 150, 40, 80], z: 3, quarter: 0.5),
        layer("charm", "headwear", [20, 20, 30, 30], z: 3),
        layer("over", "headwear", [120, 40, 60, 30], z: 2),
        layer("behind", "headwear", [120, 80, 60, 30], z: 0.5),
        layer("sliver", "headwear", [92, 150, 60, 30], z: 2),
        layer("fringe-pin", "headwear", [200, 10, 40, 20], z: 2),
    ])
    guard case .object(var document) = try JSONDecoder().decode(JSONValue.self, from: data) else { throw FigureError.invalid("playback") }
    document["partProfile"] = .object(["version": .number(1), "source": .string("ai-vision"),
                                       "parts": .array([part("tassel", "tassel", [20, 150, 60, 240]), part("charm", "charm", [20, 20, 50, 50])])])
    if keyed { document["turnKeyforms"] = try ornamentKeys() }
    let asset = try RigPreviewAsset(playbackData: try JSONEncoder().encode(JSONValue.object(document)), atlasData: try atlas())
    return try RigSceneMotion(bindings: try asset.prepareSceneBindings())
}

@Test func aHeadOrnamentKeepsItsPinnedPieceOnItsHostAndSwingsWhatHangs() throws {
    let scene = try ornamented(keyed: true), entries = scene.bindings.surfaces.attachments.entries, geometry = scene.bindings.geometry.layers
    func at(_ name: String) throws -> Int { try #require(geometry.firstIndex { $0.entry.source.name == name }) }
    let tassel = entries[try at("tassel")], charm = entries[try at("charm")]
    let anchor = try #require(tassel.attachment), physics = try #require(tassel.earwear)
    #expect(anchor.hostName == "back-hair")
    // Its pinned piece is rows 0…9 of 32, the chain two wide at columns 15 and 16 of 32: it hangs from (40, 175), to the
    // bottom of its drawing (230), not of its part's box (240), and from there, not from its anchor.
    let from = try #require(physics.from)
    let below = SIMD2<Double>(20 + 16.0 / 32 * 40,150 + 10.0 / 32 * 80)
    #expect(from == below)
    #expect(physics.length == 230 - from.y)
    // Its pinned piece stays on its host and what hangs swings, taking over over 8% of what hangs.
    let rest = geometry[try at("tassel")].rest, bend = try #require(tassel.hangBend), blend = 0.08 * (230 - from.y)
    #expect(bend.count == rest.count && rest.contains { Double($0.y) <= from.y } && rest.contains { Double($0.y) >= from.y + blend })
    for (p, w) in zip(rest, bend) {
        let t = max(0,min(1,(Double(p.y) - from.y) / blend))
        #expect(w == Float(t * t * (3 - 2 * t)))
    }
    // It swings, so takes no turn of its own as a rigid piece; its pinned piece takes its key, about its anchor.
    #expect(tassel.turn == nil)
    let pinned = try #require(tassel.pinnedTurn)
    #expect(pinned.anchor == SIMD2(anchor.x,anchor.y) && pinned.host != nil)
    // Its host's key is taken off as it takes its hair's turn: at the same points.
    #expect(!anchor.patchPoints.isEmpty && pinned.patch == anchor.patchPoints)
    #expect(charm.attachment?.hostName == "back-hair" && charm.turn?.patch == charm.attachment?.patchPoints && charm.turn?.patch.isEmpty == false)
    // One drawn filled has nothing hanging from it: it does not swing, and takes its turn as any other ornament.
    #expect(charm.earwear == nil && charm.hangBend == nil && charm.pinnedTurn == nil && charm.turn != nil)
}

@Test func anOrnamentOnTheBackHairDrawnOverTheFringeTurnsAsTheFringeDoes() throws {
    let scene = try ornamented(keyed: false), entries = scene.bindings.surfaces.attachments.entries, geometry = scene.bindings.geometry.layers
    func attachment(_ name: String) throws -> RigLayerAttachment {
        let index = try #require(geometry.firstIndex { $0.entry.source.name == name })
        return try #require(entries[index].attachment)
    }
    let over = try attachment("over"), behind = try attachment("behind"), sliver = try attachment("sliver"), fringePin = try attachment("fringe-pin")
    let early = try attachment("early")
    // On the back hair, drawn over the fringe with half of it on the fringe: pinned on the side of the head.
    #expect(over.hostName == "back-hair" && over.coiffure)
    // Drawn behind the fringe, it sits in the back hair; only a sliver on the fringe, it is not on it; on the fringe
    // itself, it goes as the fringe does already.
    #expect(behind.hostName == "back-hair" && !behind.coiffure && early.hostName == "back-hair" && !early.coiffure)
    #expect(sliver.hostName == "back-hair" && !sliver.coiffure)
    #expect(fringePin.hostName == "front-hair" && !fringePin.coiffure)
    // As the head turns, it goes across as the fringe's surface does at its anchor, less as the back hair's does; both on
    // the full crown, so a nod moves them alike.
    var turn = scene.bindings.makeHeadTurn()
    #expect(turn.silhouette != nil)
    turn.update(angleX: 0.8,angleY: 0.3)
    let front = RigHeadTurn.offset(turn,point: SIMD2(over.x,over.y),surface: .frontHair,lift: 0,crown: 1)
    let rear = RigHeadTurn.offset(turn,point: SIMD2(over.x,over.y),surface: .backHair,lift: 0,crown: 1)
    #expect(front.x != rear.x)
    let start: [Float] = [1,0,0,0,1,0,3,-2,1]
    var m = start
    over.carryWithCoiffure(turn,&m)
    #expect(m[6] == Float(3 + (front.x - rear.x)) && m[7] == Float(-2 + (front.y - rear.y)) && Array(m[0..<6]) == Array(start[0..<6]))
    var held = start
    behind.carryWithCoiffure(turn,&held)
    #expect(held == start)
    // A head nodding only, or still, carries nothing more.
    var nod = scene.bindings.makeHeadTurn()
    nod.update(angleX: 0,angleY: 0.3)
    var nodded = start
    over.carryWithCoiffure(nod,&nodded)
    over.carryWithCoiffure(scene.bindings.makeHeadTurn(),&nodded)
    over.carryWithCoiffure(nil,&nodded)
    #expect(nodded == start)
}

private func present(_ scene: inout RigSceneMotion, _ driver: RigDriver, _ i: Int) throws -> RigSceneMotion.Frame {
    let time = Double(i) / 60, input = RigPhysicalMotion.Input(driver: driver, time: time)
    try scene.step(input, elapsed: 1.0 / 60)
    return try scene.present(physical: input, visible: .init(driver: driver, time: time, irisRebound: RigIrisRebound(), closedEyes: RigClosedEyePresentation(layers: scene.document.features)))
}

@Test func aHeadOrnamentsPinnedPieceTakesItsKeysAsTheHeadTurnsAndItsChainSwingsFromThere() throws {
    var scene = try ornamented(keyed: true)
    let geometry = scene.bindings.geometry.layers, index = try #require(geometry.firstIndex { $0.entry.source.name == "tassel" })
    let id = geometry[index].id, rest = geometry[index].rest, entry = scene.bindings.surfaces.attachments.entries[index]
    let bend = try #require(entry.hangBend), pinned = bend.indices.filter { bend[$0] == 0 }
    #expect(!pinned.isEmpty && pinned.count < rest.count)
    var driver = RigDriver.workbench, still: [SIMD2<Float>]?, turned: [SIMD2<Float>]?
    for i in 1...40 {
        driver.angleX = i > 10 ? 0.8 : 0
        let frame = try present(&scene, driver, i), layer = try #require(frame.layers.first { $0.id == id })
        if i == 10 { still = layer.positions }
        if i == 40 { turned = layer.positions }
    }
    let atRest = try #require(still), atTurn = try #require(turned)
    // Still, the pinned piece is where it is drawn; turned, its key has moved it (its own, less its host's at its
    // anchor), and its chain swings from there: the pinned piece stays put under the swing.
    #expect(pinned.allSatisfy { atRest[$0] == rest[$0] })
    #expect(pinned.contains { atTurn[$0] != rest[$0] })
    #expect(entry.pinnedTurn?.host != nil)
}

@Test func theFringeDrawnUnderAnOrnamentTurnsItAcrossAsTheFringeDoesUnlessTheHeadIsKeyed() throws {
    // Twins but for the fringe drawn under the ornaments or over them: only the pin drawn over it and half on it is
    // carried across with it, and only as the head turns, and only a head that is not keyed.
    for keyed in [false, true] {
        var under = try ornamented(keyed: keyed), over = try ornamented(keyed: keyed,fringeZ: 2.5)
        let geometry = under.bindings.geometry.layers
        func id(_ name: String) throws -> Int { try #require(geometry.first { $0.entry.source.name == name }).id }
        let pin = try id("over"), others = try ["behind", "sliver", "fringe-pin", "tassel", "charm"].map(id)
        #expect(under.bindings.surfaces.attachments.entries.first { $0.source.id == pin }?.attachment?.coiffure == true)
        #expect(over.bindings.surfaces.attachments.entries.first { $0.source.id == pin }?.attachment?.coiffure == false)
        var driver = RigDriver.workbench, carried = false
        for i in 1...40 {
            driver.angleX = i > 10 ? 0.8 * sin(Double(i) / 6) : 0
            driver.angleY = i > 20 ? 0.4 : 0
            let a = try present(&under, driver, i), b = try present(&over, driver, i)
            let left = try #require(a.layers.first { $0.id == pin }), right = try #require(b.layers.first { $0.id == pin })
            #expect(left.positions == right.positions && Array(left.transform[0..<6]) == Array(right.transform[0..<6]), "frame \(i)")
            if i <= 10 || keyed { #expect(left.transform == right.transform, "frame \(i)") }
            carried = carried || left.transform[6] != right.transform[6]
            for other in others {
                let x = try #require(a.layers.first { $0.id == other }), y = try #require(b.layers.first { $0.id == other })
                #expect(x.positions == y.positions && x.transform == y.transform, "frame \(i)")
            }
        }
        #expect(carried == !keyed)
    }
}

@Test func anOrnamentWithoutItsPlaceInTheDrawingIsDrawnInItsPlaceInTheList() throws {
    // With no layer saying where it is drawn, each is drawn where it is listed (z ?? its place among the hosts): the pin
    // listed after the fringe is drawn over it, as is the one listed after it that was drawn behind it by its z; the one
    // listed before the fringe is drawn under it.
    let scene = try ornamented(keyed: false,drawnAt: false), entries = scene.bindings.surfaces.attachments.entries, geometry = scene.bindings.geometry.layers
    func attachment(_ name: String) throws -> RigLayerAttachment {
        let index = try #require(geometry.firstIndex { $0.entry.source.name == name })
        return try #require(entries[index].attachment)
    }
    #expect(geometry.allSatisfy { $0.entry.source.name != "front-hair" || $0.entry.source.z == nil })
    let over = try attachment("over"), behind = try attachment("behind"), early = try attachment("early")
    #expect(over.hostName == "back-hair" && over.coiffure)
    #expect(behind.hostName == "back-hair" && behind.coiffure)
    #expect(early.hostName == "back-hair" && !early.coiffure)
}

/// An ornament 40 square, its middle at (55, 55), on a host 100 square whose mesh is a grid 10 apart, `move`d.
private func ornamentCarried(on role: String, move: (Double, Double) -> SIMD2<Double>) throws -> (RigLayerAttachment, RigLayerAttachment.Source, [Float], [SIMD2<Float>]) {
    let scene = try ornamented(keyed: false), images = RigContactRaster(width: 40,height: 40,pixels: [UInt8](repeating: 255,count: 40 * 40 * 4))
    func at(_ name: String) throws -> Int { try #require(scene.bindings.geometry.layers.firstIndex { $0.entry.source.name == name }) }
    var hair = RigLayerAttachment.Source(layer: scene.document.layers[try at("back-hair")],id: 1), art = RigLayerAttachment.Source(layer: scene.document.layers[try at("over")],id: 2)
    (hair.x,hair.y,hair.w,hair.h) = (0,0,100,100); (art.x,art.y,art.w,art.h) = (35,35,40,40)
    let rest = (0...10).flatMap { y in (0...10).map { x in SIMD2(Float(x * 10),Float(y * 10)) } }
    var indices = [UInt16]()
    for y in 0..<10 { for x in 0..<10 { let a = UInt16(y * 11 + x); indices += [a,a + 1,a + 11,a + 1,a + 12,a + 11] } }
    var mesh = try RigAttachmentMesh(rest: rest,indices: indices)
    let hairID = scene.bindings.geometry.layers[try at(role)].id
    if role != "back-hair" { hair = .init(layer: scene.document.layers[try at(role)],id: 1); (hair.x,hair.y,hair.w,hair.h) = (0,0,100,100) }
    var host = RigLayerAttachment.Host(source: hair,binding: try #require(scene.bindings.hosts[hairID]).binding,mesh: mesh)
    let held = try #require(try RigLayerAttachment.bind(source: art,hosts: [host],anchors: .init(neckTop: 200,neckBottom: 240),chestWeights: nil,canvasWidth: 300,readPixels: { _ in images }))
    try mesh.update(deformed: rest.map { let p = move(Double($0.x),Double($0.y)); return SIMD2(Float(p.x),Float(p.y)) })
    host.mesh = host.mesh.map { var m = $0; try? m.update(deformed: mesh.deformed); return m }
    return (held,hair,try held.transform(frame: scene.secondary,host: host),rest)
}

@Test func anOrnamentTakesTheTurnOfTheBackHairUnderItNotOfTheGapBetweenTwoOfItsLocks() throws {
    // The hair turned 20° about its middle, the lock at x = 60 fallen 12 below the rest.
    let angle = 20 * Double.pi / 180
    func turned(_ role: String) throws -> Double {
        let m = try ornamentCarried(on: role) { x,y in
            SIMD2(50 + (x - 50) * cos(angle) - (y - 50) * sin(angle),50 + (x - 50) * sin(angle) + (y - 50) * cos(angle) + (x == 60 ? 12 : 0))
        }.2
        return atan2(Double(m[1]),Double(m[0])) * 180 / .pi
    }
    let hair = try turned("back-hair"), face = try turned("face")
    #expect(abs(hair - 20) < 5, "\(hair)")
    // A pixel across its middle lies in that gap: any other host's turn is still read there.
    #expect(face > 45, "\(face)")
}

@Test func theKeyOfTheHairUnderAnOrnamentIsTakenOffAsTheOrnamentTakesIt() throws {
    // The hair's key is all that moves it, and the ornament's own holds it still: carried, it is where it was.
    func lattice(_ back: (Double) -> Double) -> RigTurnKeyforms.Lattice {
        .init(box: [-50,-50,150,150],grid: 21,back: (0..<441).flatMap { [0,back(Double($0 % 21) * 10 - 50)] })
    }
    let bend = lattice { -($0 - 20) * ($0 - 20) / 200 }, still = lattice { _ in 0 }
    let keys: RigTurnKeyforms.Keyforms = ["back-hair": .init(plus: bend,minus: still),"headwear": .init(plus: still,minus: still)]
    let art = RigTurnKeyforms.Part(group: "head",role: "headwear",side: nil,name: nil), hair = RigTurnKeyforms.Part(group: "head",role: "back-hair",side: nil,name: nil)
    let (held,_,m,_) = try ornamentCarried(on: "back-hair") { x,y in
        let p = [SIMD2(Float(x),Float(y))], o = RigTurnKeyforms.offset(RigTurnKeyforms.bind(keys,part: hair,rest: p)!,vertex: 0,amount: 1,nod: 0)
        return SIMD2(x + o.x,y + o.y)
    }
    #expect(abs(atan2(Double(m[1]),Double(m[0])) * 180 / .pi) > 5)
    let corners: [SIMD2<Float>] = [.init(35,35),.init(75,35),.init(35,75),.init(75,75)]
    var turn = try #require(RigTurnKeyforms.bindAttachment(keys,part: art,rest: corners,host: hair,anchor: .init(held.x,held.y),patch: held.patchPoints)), own = corners
    _ = RigTurnKeyforms.deform(&turn,amount: 1,nod: 0,rest: corners,deformed: &own)
    for (p, r) in zip(own,corners) {
        let at = SIMD2(Double(m[0]) * Double(p.x) + Double(m[3]) * Double(p.y) + Double(m[6]),Double(m[1]) * Double(p.x) + Double(m[4]) * Double(p.y) + Double(m[7]))
        #expect(hypot(at.x - Double(r.x),at.y - Double(r.y)) < 0.3, "\(r) → \(at)")
    }
}

/// As src/head/turnKeyforms.test.ts: the turn slides everything aside, and the nod lifts only a strip about x 50.
@Test func atACornerThePartsHerHeadIsMadeOfTakeTheirTurnAndNodAdded() throws {
    func lattice(_ back: (Double) -> [Double]) -> RigTurnKeyforms.Lattice {
        .init(box: [0,0,100,100],grid: 21,back: (0..<441).flatMap { back(Double($0 % 21) * 5) })
    }
    func aside(_ dx: Double) -> RigTurnKeyforms.Lattice { lattice { x in [dx * (1 - abs(x - 50) / 50),0] } }
    let lifted = lattice { x in [0,max(0,1 - abs(x - 50) / 20) * 8] }
    let key = RigTurnKeyforms.Key(plus: aside(-12),minus: aside(12),up: lifted,down: lifted)
    let families = ["face","front-hair","front-hair:2","back-hair","ears","neck","neckwear","eye:L","iris:L","brow:L","earwear","headwear"]
    var keys: RigTurnKeyforms.Keyforms = .init(uniqueKeysWithValues: families.map { ($0,key) })
    keys["mouth"] = .init(plus: key.plus,minus: key.minus)
    let rest: [SIMD2<Float>] = [.init(42,50),.init(50,50),.init(58,50)]
    /// How far a corner is from its turn and its nod added, at most.
    func bend(_ name: String, _ role: String, _ side: String? = nil) throws -> Double {
        let bound = try #require(RigTurnKeyforms.bind(keys,part: .init(group: "head",role: role,side: side,name: name),rest: rest))
        var most = 0.0
        for (turn, nod) in [(1.0,1.0),(1.0,-1.0),(-1.0,1.0),(-1.0,-1.0)] {
            for v in rest.indices {
                let both = RigTurnKeyforms.offset(bound,vertex: v,amount: turn,nod: nod)
                let turned = RigTurnKeyforms.offset(bound,vertex: v,amount: turn,nod: 0)
                let nodded = RigTurnKeyforms.offset(bound,vertex: v,amount: 0,nod: nod)
                most = max(most,abs(both.x - turned.x - nodded.x),abs(both.y - turned.y - nodded.y))
            }
        }
        return most
    }
    let added = ["face","front-hair","front-hair-2","back-hair","ears","neck","neckwear","mouth-close","nose"]
    for name in added {
        let far = try bend(name,name == "front-hair-2" ? "front-hair" : name)
        #expect(far < 1e-4,"\(name) \(far)")
    }
    let composed: [(String,String?)] = [("eyewhite","L"),("irides","L"),("eyebrow","L"),("earwear",nil),("headwear",nil)]
    for (role, side) in composed {
        let far = try bend(role,role,side)
        #expect(far > 0.5,"\(role) \(far)")
    }
}

/// As src/head/turnKeyforms.test.ts.
@Test func theFacesKeyIsEvenedAndAMouthWithoutAKeyGoesWithTheSkin() throws {
    let grid = 17
    func lattice(_ dy: (Int, Int) -> Double) -> RigTurnKeyforms.Lattice {
        var back: [Double] = []
        for n in 0..<(grid * grid) { back += [0.25 * Double(n % grid) - 3,dy(n % grid,n / grid)] }
        return .init(box: [0,0,160,160],grid: grid,back: back)
    }
    // A move and a stretch stay.
    let plain = lattice { i, j in 5 - 0.5 * Double(j) + 0.125 * Double(i) }
    let evened = RigTurnKeyforms.evened(plain)
    #expect(zip(evened.back,plain.back).allSatisfy { abs($0 - $1) < 1e-9 })
    // A bump of the fit goes, on the face alone.
    let flat = lattice { _, _ in 5 }, bumped = lattice { i, j in i == 6 && j == grid - 1 ? 11 : 5 }
    let key = RigTurnKeyforms.Key(plus: bumped,minus: flat,up: bumped,down: flat)
    let keys: RigTurnKeyforms.Keyforms = ["face": key,"ears": key]
    func lifted(_ role: String) throws -> [Double] {
        let bound = try #require(RigTurnKeyforms.bind(keys,part: .init(group: "head",role: role,side: nil,name: role),rest: [.init(58.5,190)]))
        return [RigTurnKeyforms.offset(bound,vertex: 0,amount: 1,nod: 0).y,RigTurnKeyforms.offset(bound,vertex: 0,amount: 0,nod: 1).y]
    }
    let face = try lifted("face"), ears = try lifted("ears"), nose = try lifted("nose")
    #expect(abs(face[0] + 5) < 2,"\(face)")
    #expect(abs(ears[0] + 11) < 0.1,"\(ears)")
    #expect(nose == face)
}
