import FigureJSONValue
import Foundation
import Testing
@testable import MyriadFigurePlayer

// A standing figure's limbs each a column of its own in its turn (figureColumns.ts), as figureColumns.test.ts has them,
// and against what the TypeScript player gives on the same drawings (rust/scripts/figure-oracle.ts: `leg`, `shoe`, `arm`,
// `sleeve`, `cylinder`, `skirt`, `seat` in rust/fixtures/figure-oracle.json; the Rust port reads the same).

private typealias Columns = RigFigureColumns

/// A figure's turn: its torso's cylinder about x = 500, turned as far as a figure turns, toward the picture's right.
private let profile = RigTorsoProfile(enabled: true, blend: 1, centerX: 500, radiusX: 200, radiusZ: 150, yawFollowScale: nil, neckDepth: 0.25)
private let turned = RigTorso.Rotation(active: true, yawSine: sin(0.45), yawCosine: cos(0.45))
private let still = RigTorso.Rotation(active: false, yawSine: 0, yawCosine: 1)

/// A lattice over a box, as a layer's mesh is.
private func lattice(_ box: Columns.Box, _ cols: Int, _ rows: Int) -> [SIMD2<Float>] {
    (0...rows).flatMap { r in (0...cols).map { c in SIMD2(Float(box.x + box.w * Double(c) / Double(cols)), Float(box.y + box.h * Double(r) / Double(rows))) } }
}

/// A layer's pixels with a leg drawn in it: 60 wide, leaning from x = 20 at the top to x = 40 at the bottom of a 120-wide box.
private func leaningLeg(_ width: Int = 120, _ height: Int = 200) -> RigContactRaster {
    var pixels = [UInt8](repeating: 0, count: width * height * 4)
    for y in 0..<height {
        let from = 20 + Int((20 * Double(y) / Double(height - 1)).rounded(.toNearestOrAwayFromZero))
        for x in from..<(from + 60) { pixels[(y * width + x) * 4 + 3] = 255 }
    }
    return .init(width: width, height: height, pixels: pixels)
}

/// Pixels all of one colour: drawn where `drawn(x, y)`.
private func painted(_ width: Int, _ height: Int, _ grey: UInt8, _ drawn: (Int, Int) -> Bool = { _, _ in true }) -> RigContactRaster {
    var pixels = [UInt8](repeating: 0, count: width * height * 4)
    for y in 0..<height { for x in 0..<width where drawn(x, y) { pixels.replaceSubrange((y * width + x) * 4..<(y * width + x) * 4 + 4, with: [grey, grey, grey, 255]) } }
    return .init(width: width, height: height, pixels: pixels)
}

private let legBox = Columns.Box(x: 300, y: 600, w: 120, h: 200)
private let stance = Columns.Ground(hipY: 600, groundY: 800)
private let standingLeg = RigBodyTurnKeyforms.StandingLeg(hipY: 600, groundY: 800)

private func placed(_ column: Columns.Binding, _ rest: [SIMD2<Float>], _ vertex: Int, _ rotation: RigTorso.Rotation = turned) -> Double {
    Double(rest[vertex].x) + Columns.offsetX(Double(rest[vertex].x), vertex: vertex, column: column, profile: profile, rotation: rotation, blend: 1)
}

private func limb(_ name: String, _ role: String, _ z: Double, _ box: Columns.Box) -> Columns.Limb {
    .init(name: name, role: role, x: box.x, y: box.y, w: box.w, h: box.h, z: z)
}

private func near(_ a: Double, _ b: Any?, _ what: String) {
    let b = oracleNumber(b)
    #expect(abs(a - b) < 1e-9 * (1 + abs(b)), "\(what): \(a) against \(b)")
}

@Test func aLimbsColumnIsTheWebsOnTheSameDrawings() throws {
    let oracle = try figureOracle()
    let torso = RigTorsoProfile(enabled: true, blend: 1, centerX: 150, radiusX: 60, radiusZ: 45, yawFollowScale: nil, neckDepth: 0.25)
    func art(_ w: Int, _ h: Int, _ drawn: (Int, Int) -> Bool) -> RigContactRaster {
        var pixels = [UInt8](repeating: 0, count: w * h * 4)
        for y in 0..<h { for x in 0..<w where drawn(x, y) { pixels.replaceSubrange((y * w + x) * 4..<(y * w + x) * 4 + 4, with: [200, 150, 120, 255]) } }
        return .init(width: w, height: h, pixels: pixels)
    }
    func points(_ p: [Float]) -> [SIMD2<Float>] { stride(from: 0, to: p.count, by: 2).map { SIMD2(p[$0], p[$0 + 1]) } }
    let legRest = points([115, 200, 135, 210, 150, 260, 140, 330, 128, 395, 152, 395])
    let legArt = art(40, 100) { x, y in (x >= 10 + y / 20 && x < 30 - y / 25) || (y < 15 && x >= 34 && x < 37) }
    let leg = try #require(Columns.bind(rest: legRest, box: .init(x: 110, y: 200, w: 40, h: 200), art: legArt, ground: .init(hipY: 200, groundY: 400, hemY: 250)))
    let shoeRest = points([120, 380, 130, 395, 140, 399])
    let shoe = try #require(Columns.bind(rest: shoeRest, box: .init(x: 115, y: 375, w: 30, h: 25), art: art(30, 25) { x, _ in x > 3 && x < 27 }, ground: .init(hipY: 200, groundY: 400), shoe: true))
    let armRest = points([95, 110, 100, 150, 104, 190])
    let arm = try #require(Columns.bind(rest: armRest, box: .init(x: 90, y: 100, w: 20, h: 100), art: art(20, 100) { x, _ in x > 2 && x < 17 }, whole: true))
    let rotation = RigTorso.Rotation(active: true, yawSine: sin(0.35), yawCosine: cos(0.35))
    let wantLeg = try #require(oracle["leg"] as? [String: Any])
    for (key, values) in [("axis", leg.axis), ("depth", leg.depth), ("round", leg.round), ("trunk", try #require(leg.trunk))] {
        let want = try #require(wantLeg[key] as? [Any])
        #expect(want.count == values.count)
        for (v, value) in values.enumerated() { near(Double(value), want[v], "leg \(key) \(v)") }
    }
    let wantReach = try #require((oracle["shoe"] as? [String: Any])?["reach"] as? [Any])
    for (v, value) in try #require(shoe.reach).enumerated() { near(Double(value), wantReach[v], "shoe reach \(v)") }
    for (name, column, rest) in [("leg", leg, legRest), ("shoe", shoe, shoeRest), ("arm", arm, armRest)] {
        let want = try #require((oracle[name] as? [String: Any])?["offsets"] as? [Any])
        for (v, r) in rest.enumerated() { near(Columns.offsetX(Double(r.x), vertex: v, column: column, profile: torso, rotation: rotation, blend: 0.9), want[v], "\(name) offset \(v)") }
    }
    // The trunk's cylinder (a figure's, falling away at its edge), which a leg's top goes with.
    let cylinder = try #require(oracle["cylinder"] as? [Any])
    for (k, x) in [100.0, 140, 205, 215].enumerated() { near(RigTorso.offsetX(x, profile: torso, rotation: rotation, blend: 0.9), cylinder[k], "cylinder \(x)") }
    // A sleeve whose arm's column takes it 7 across: on the body, held to the arm drawn behind the clothing on the side
    // turned toward the viewer, and the other side's (figureSleeveOffsetX).
    let sleeve = try #require(oracle["sleeve"] as? [[Any]])
    for (k, x) in [100.0, 120, 160].enumerated() {
        for (j, behind) in [nil, 101, 199 as Double?].enumerated() {
            near(RigTorso.figureSleeveOffsetX(x, column: 7, profile: torso, rotation: rotation, blend: 0.9, depthScale: 0.8, behindAt: behind), sleeve[k][j], "sleeve \(x) \(String(describing: behind))")
        }
    }
    // Two legs under a skirt, then under trousers' seat: how each leg's top hands over (legHem, pairHem).
    func rgb(_ w: Int, _ h: Int, _ colour: [UInt8], _ drawn: (Int, Int) -> Bool) -> RigContactRaster {
        var pixels = [UInt8](repeating: 0, count: w * h * 4)
        for y in 0..<h { for x in 0..<w where drawn(x, y) { pixels.replaceSubrange((y * w + x) * 4..<(y * w + x) * 4 + 4, with: colour + [255]) } }
        return .init(width: w, height: h, pixels: pixels)
    }
    let skin: [UInt8] = [230, 190, 170]
    let legs = [Columns.Limb(name: "legwear-L", role: "legwear", x: 110, y: 200, w: 40, h: 200, z: 1), Columns.Limb(name: "legwear-R", role: "legwear", x: 152, y: 200, w: 40, h: 200, z: 1)]
    let legPoints = (0..<21).map { SIMD2(Float(130), Float(200 + $0 * 10)) }
    for (name, colour) in [("skirt", [UInt8]([180, 40, 60])), ("seat", skin)] {
        let cover = Columns.Limb(name: "bottomwear", role: "bottomwear", x: 100, y: 180, w: 100, h: 100, z: 2)
        let pixels = ["legwear-L": rgb(40, 100, skin) { x, _ in x >= 4 && x < 36 }, "legwear-R": rgb(40, 100, skin) { x, _ in x >= 4 && x < 36 },
                      "bottomwear": rgb(100, 100, colour) { _, y in y < 70 }]
        let column = try #require(Columns.bindLimb(rest: legPoints, source: legs[0], layers: legs + [cover], art: { pixels[($0 ?? legs[0]).name] }, ground: .init(hipY: 200, groundY: 400)))
        let want = try #require(oracle[name] as? [Any])
        for (v, value) in try #require(column.trunk).enumerated() { near(Double(value), want[v], "\(name) trunk \(v)") }
    }
}

@Test func aLimbIsReadOffItsDrawingNotItsBox() throws {
    let rest = lattice(legBox, 12, 10)
    let column = try #require(Columns.bind(rest: rest, box: legBox, art: leaningLeg(), ground: stance))
    // Near the top the leg is drawn from 320 to 380; near the bottom, from 340 to 400.
    #expect(abs(Double(column.axis[13 * 1 + 6]) - 352) < 4)
    #expect(abs(Double(column.axis[13 * 9 + 6]) - 368) < 4)
    // It stands out most at its middle and not at all at its edges or in the empty box beside it.
    let depths = (0..<13).map { Double(column.depth[13 * 5 + $0]) }
    #expect(depths[0] == 0 && depths[12] == 0)
    #expect(depths.max()! > 20 && depths.max()! <= 31 * 0.9)
    // A layer that cannot be read is taken for its box.
    let blind = try #require(Columns.bind(rest: rest, box: legBox, art: nil, ground: stance))
    #expect(abs(Double(blind.axis[13 * 5 + 6]) - 360) < 1e-3)
}

@Test func turnedALegKeepsItsWidthWhatIsDrawnOnItSlidesAndItsFootStaysWhereItStands() throws {
    let rest = lattice(legBox, 12, 10)
    let column = try #require(Columns.bind(rest: rest, box: legBox, art: leaningLeg(), ground: stance))
    for r in [1, 5, 9] {
        let row = 13 * r, xs = (0..<13).map { placed(column, rest, row + $0) }
        // The drawing never folds over itself...
        for c in 1..<13 { #expect(xs[c] > xs[c - 1], "row \(r) folds at \(c)") }
        // ...its outline is as wide as it was, to a few percent: nearer, a little wider...
        let drawn = (0..<13).filter { column.depth[row + $0] > 0 }
        let first = drawn.first! - 1, last = drawn.last! + 1
        let width = xs[last] - xs[first], was = Double(rest[row + last].x - rest[row + first].x)
        #expect(width > was * 0.99 && width < was * 1.12, "row \(r): \(width) of \(was)")
        // ...and its middle has gone the way the body turns, more than its edges.
        let middle = drawn[drawn.count / 2]
        #expect(xs[middle] - Double(rest[row + middle].x) > xs[first] - Double(rest[row + first].x) + 5)
    }
    // At the hips its axis has gone round the body's; at the ground its outline has not moved.
    #expect(placed(column, rest, 0) - Double(rest[0].x) > 5)
    let sole = (0..<13).map { placed(column, rest, 130 + $0) - Double(rest[130 + $0].x) }
    let drawnAtSole = (0..<13).filter { column.depth[130 + $0] > 0 }
    #expect(abs(sole[drawnAtSole.first! - 1]) < 1 && abs(sole[drawnAtSole.last! + 1]) < 1)
    #expect(sole.map(abs).max()! < 30 * 0.9 * sin(0.45) + 1)
    // Not turned, nothing moves.
    for v in rest.indices { #expect(placed(column, rest, v, still) == Double(rest[v].x)) }
}

@Test func theTwoLegsOfATurnedFigureAreAsWideAsEachOther() throws {
    let widths = try [legBox, Columns.Box(x: 580, y: 600, w: 120, h: 200)].map { box -> Double in
        let rest = lattice(box, 12, 10), column = try #require(Columns.bind(rest: rest, box: box, art: leaningLeg(), ground: stance))
        let drawn = (0..<13).filter { column.depth[52 + $0] > 0 }
        return placed(column, rest, 52 + drawn.last! + 1) - placed(column, rest, 52 + drawn.first! - 1)
    }
    #expect(abs(widths[0] - widths[1]) < widths[0] * 0.1)
}

@Test func anArmGoesRoundWithItsShoulderAndAShoeSwingsItsToe() throws {
    let armBox = Columns.Box(x: 200, y: 300, w: 120, h: 200), rest = lattice(armBox, 12, 10)
    let arm = try #require(Columns.bind(rest: rest, box: armBox, art: leaningLeg()))
    #expect(placed(arm, rest, 130) - Double(rest[130].x) > 5)
    #expect(arm.round.allSatisfy { $0 == 1 })
    let shoeBox = Columns.Box(x: 300, y: 740, w: 120, h: 60), shoeRest = lattice(shoeBox, 12, 6)
    let art = RigContactRaster(width: 120, height: 60, pixels: .init(repeating: 255, count: 120 * 60 * 4))
    let shoe = try #require(Columns.bind(rest: shoeRest, box: shoeBox, art: art, ground: stance, shoe: true))
    let ankle = placed(shoe, shoeRest, 6) - Double(shoeRest[6].x), toe = placed(shoe, shoeRest, 78 + 6) - Double(shoeRest[78 + 6].x)
    #expect(toe > ankle + 15, "toe \(toe), ankle \(ankle)")
    // Turned the other way, the other way.
    let left = RigTorso.Rotation(active: true, yawSine: -sin(0.45), yawCosine: cos(0.45))
    #expect(placed(shoe, shoeRest, 84, left) - Double(shoeRest[84].x) < -15)
}

@Test func aStrapOrAFoldedBackForearmBesideALimbIsNotPartOfItsColumn() throws {
    // The leg as before, and a strap 12 wide hanging 30 clear of it on its right.
    var pixels = leaningLeg().pixels
    for y in 0..<200 { for x in 108..<120 { pixels[(y * 120 + x) * 4 + 3] = 255 } }
    let rest = lattice(legBox, 12, 10)
    let alone = try #require(Columns.bind(rest: rest, box: legBox, art: leaningLeg(), ground: stance))
    let beside = try #require(Columns.bind(rest: rest, box: legBox, art: .init(width: 120, height: 200, pixels: pixels), ground: stance))
    #expect(beside.axis == alone.axis && beside.depth == alone.depth)
    #expect(beside.depth[13 * 5 + 12] == 0)
    // An upper arm with its forearm folded back beside it, as wide: the column stays on the one it began on. Two strips 36
    // wide with a gap between, their widths jittering a pixel from row to row; the left begins a row higher.
    var strips = [UInt8](repeating: 0, count: 160 * 200 * 4)
    for y in 0..<200 {
        let jitter = y % 2
        for x in 20..<(56 + jitter) { strips[(y * 160 + x) * 4 + 3] = 255 }
        if y > 0 { for x in 100..<(137 - jitter) { strips[(y * 160 + x) * 4 + 3] = 255 } }
    }
    let box = Columns.Box(x: 300, y: 300, w: 160, h: 200), folded = try #require(Columns.bind(rest: lattice(box, 16, 10), box: box, art: .init(width: 160, height: 200, pixels: strips)))
    for r in 0...10 {
        #expect(abs(Double(folded.axis[17 * r]) - 338) < 3, "row \(r): \(folded.axis[17 * r])")
        #expect(folded.depth[17 * r + 7] == 0 && folded.depth[17 * r + 12] == 0)
    }
    // A strap drawn above a limb and on down beside it is not followed in the limb's place: a strap 10 wide at x = 20 all
    // the way down; from a tenth of the way down, a limb 80 wide at x = 100, touching nothing.
    let above = Columns.Box(x: 0, y: 0, w: 200, h: 200)
    let strap = try #require(Columns.bind(rest: lattice(above, 4, 10), box: above, art: painted(200, 200, 40) { x, y in (x >= 20 && x < 30) || (y >= 20 && x >= 100 && x < 180) }))
    #expect(abs(Double(strap.axis[25]) - 140) < 2 && abs(Double(strap.axis[45]) - 140) < 2)
}

/// A standing figure's frame (a scene of the test playback, standing on a ground at 600) with the turn of these tests:
/// `turn` its directed turn, none for one that is not under way.
@MainActor private func figureFrame(turn: RigFigureTurn? = nil) throws -> RigSecondaryDeformation.Frame {
    guard case .object(var document) = try JSONDecoder().decode(JSONValue.self, from: try playback(sampleLayers)), case .object(var anchors) = document["anchors"] else {
        throw FigureError.invalid("playback")
    }
    anchors["groundY"] = .number(600); document["anchors"] = .object(anchors)
    let asset = try RigPreviewAsset(playbackData: try JSONEncoder().encode(JSONValue.object(document)), atlasData: png(width: 64, height: 64))
    var frame = try RigSceneMotion(bindings: try asset.prepareSceneBindings()).secondary
    var figure = try #require(frame.figure)
    figure.turn = turn
    frame.figure = figure; frame.torsoProfile = profile; frame.torsoShellRotation = turned; frame.torsoShellBlend = 1
    frame.neckBottom = 100; frame.chestRegionCenterY = 300; frame.chestVolumeScale = 1
    return frame
}

private func layerBinding(_ column: Columns.Binding?, mode: RigTorso.Mode? = nil, count: Int) throws -> RigSecondaryDeformation.Binding {
    try .init(.init(source: .init(depth: 1, group: "body", role: "legwear", side: nil, x: 300, y: 600, w: 120, h: 200), baseRole: "legwear", shaderGlobalTransform: false, collarContact: false,
                    frontHair: false, frontHairParallaxScale: nil, chestWeights: nil, bangWeights: nil, strandWeights: nil, alongStrand: nil, springs: nil, shellMode: nil,
                    hairlinePinWeights: nil, torsoShellMode: mode, arm: nil, armMesh: nil, handwearAnchorX: nil, figureColumn: column), vertexCount: count)
}

private func moved(_ x: Double, _ y: Double, _ vertex: Int, _ binding: RigSecondaryDeformation.Binding, _ frame: RigSecondaryDeformation.Frame) -> Double {
    var p = SIMD2(x, y)
    RigSecondaryDeformation.turnTorso(&p, rest: p, vertex: vertex, binding: binding, frame: frame, collarBodyWeight: 1)
    return p.x - x
}

@Test @MainActor func aLegsTopGoesWithTheTrunksCylinderAndIsItsOwnColumnBelow() throws {
    let rest = lattice(legBox, 12, 10)
    let column = try #require(Columns.bind(rest: rest, box: legBox, art: leaningLeg(), ground: stance))
    let trunk = try #require(column.trunk)
    #expect(trunk[0] == 1 && trunk[130] == 0)
    #expect(trunk[52] == 0, "above the knee it is all its own")
    #expect(trunk[26] > 0 && trunk[26] < 1)
    // A shoe and an arm have no such top.
    #expect(Columns.bind(rest: rest, box: legBox, art: leaningLeg(), ground: stance, shoe: true)?.trunk == nil)
    #expect(Columns.bind(rest: rest, box: legBox, art: leaningLeg())?.trunk == nil)
    let frame = try figureFrame(), binding = try layerBinding(column, count: rest.count)
    func at(_ v: Int, _ b: RigSecondaryDeformation.Binding = binding, _ f: RigSecondaryDeformation.Frame = frame) -> Double { moved(Double(rest[v].x), Double(rest[v].y), v, b, f) }
    // At its top, exactly what the trunk's cylinder gives a skirt's point drawn there...
    #expect(abs(at(4) - RigTorso.offsetX(Double(rest[4].x), profile: profile, rotation: turned, blend: 1)) < 1e-9)
    // ...lower down, exactly its column; and between them no step.
    #expect(abs(at(82) - Columns.offsetX(Double(rest[82].x), vertex: 82, column: column, profile: profile, rotation: turned, blend: 1)) < 1e-9)
    // A leg 700 long: a pixel down it, its side goes well under half a pixel across.
    let longBox = Columns.Box(x: 300, y: 600, w: 120, h: 700), fine = lattice(longBox, 12, 350)
    let fineColumn = try #require(Columns.bind(rest: fine, box: longBox, art: leaningLeg(120, 700), ground: .init(hipY: 600, groundY: 1300)))
    let fineBinding = try layerBinding(fineColumn, count: fine.count)
    for c in [2, 4, 7] {
        var last: Double?
        for r in 0...350 {
            let v = 13 * r + c, now = moved(Double(fine[v].x), Double(fine[v].y), v, fineBinding, frame)
            if let last { #expect(abs(now - last) / 2 < 0.4, "column \(c), row \(r): \((now - last) / 2)") }
            last = now
        }
    }
    // A bust has no bones and no columns: a layer bound with one all the same is left to what it did before (here, nothing).
    var bust = frame; bust.figure = nil
    #expect(at(82, binding, bust) == 0)
    #expect(at(82, try layerBinding(nil, count: rest.count)) == 0)
}

@Test @MainActor func inADirectedTurnUnderWayALegIsAsFarRoundAsTheHipsHaveCome() throws {
    let rest = lattice(legBox, 12, 10)
    let column = try #require(Columns.bind(rest: rest, box: legBox, art: leaningLeg(), ground: stance))
    var turn = RigFigureTurn(chestY: 300, hipsY: 600, legSpan: 200)
    let leg = try layerBinding(column, count: rest.count), trunk = try layerBinding(nil, mode: .full, count: 1)
    let knee = 13 * 6 + 4
    func at() throws -> [Double] {
        let frame = try figureFrame(turn: turn)
        return [moved(Double(rest[knee].x), Double(rest[knee].y), knee, leg, frame), moved(520, 250, 0, trunk, frame), moved(520, 600, 0, trunk, frame)]
    }
    // Held (no physics yet), every part is where the turn has it.
    turn.step(0.45)
    let held = try at()
    // A tenth of a second into a turn asked at once: the chest there already, the hips and the leg under them not yet.
    for i in 0..<6 { turn.step(i == 0 ? 0 : 0.45); turn.follow(1.0 / 60, dynamic: true) }
    turn.step(0.45)
    let under = try at()
    #expect(under[1] == held[1])
    #expect(under[2] > 0 && under[2] < held[2] * 0.8, "\(under[2]) of \(held[2])")
    #expect(abs(under[0]) < abs(held[0]) * 0.8, "\(under[0]) of \(held[0])")
    // Settled, it is exactly the held turn again.
    for _ in 0..<480 { turn.step(0.45); turn.follow(1.0 / 60, dynamic: true) }
    turn.step(0.45)
    #expect(try at() == held)
}

@Test func aLegIsItsOwnColumnByTheHemItShowsFromUnderAndATrouserLegUnderItsSeatHandsOverSlowly() throws {
    let rest = lattice(legBox, 12, 20)
    let leg = limb("legwear-L", "legwear", 1, legBox)
    // A skirt 80 long, 40 of it below the hips, drawn right across; the leg dark under it, the skirt light.
    let garment = limb("bottomwear", "bottomwear", 2, .init(x: 260, y: 560, w: 400, h: 80))
    let slope = { (y: Int) in Int((20 * Double(y) / 199).rounded(.toNearestOrAwayFromZero)) }
    let legArt = painted(120, 200, 40) { x, y in x >= 20 + slope(y) && x < 80 + slope(y) }
    func bound(_ art: RigContactRaster?, _ layers: [Columns.Limb]? = nil, _ others: [String: RigContactRaster] = [:]) throws -> [Float] {
        try #require(Columns.bindLimb(rest: rest, source: leg, layers: layers ?? [leg, garment], art: { l in l == nil || l!.name == leg.name ? legArt : others[l!.name] ?? art }, ground: standingLeg)?.trunk)
    }
    let skirted = try bound(painted(400, 80, 230)), bare = try bound(nil, [leg])
    func row(_ share: Double) -> Int { 13 * Int((share * 20).rounded(.toNearestOrAwayFromZero)) }
    // The skirt's hem is a fifth of the way down this leg: from there down the leg is its own.
    #expect(skirted[row(0.2)] == 0)
    #expect(bare[row(0.2)] > 0.4)
    for column in [skirted, bare] { #expect(column[0] == 1 && column[row(0.4)] == 0, "above the knee both are") }
    // A hem cut on a slant, longer toward the picture's right, is lower on a leg further that way.
    let slanted = { (x: Int, y: Int) in Double(y) < 50 + Double(x) * 0.07 }
    let near = try bound(painted(400, 80, 230, slanted))
    let farLeg = limb("legwear-L", "legwear", 1, .init(x: 500, y: 600, w: 120, h: 200))
    let far = try #require(Columns.bindLimb(rest: lattice(.init(x: 500, y: 600, w: 120, h: 200), 12, 20), source: farLeg, layers: [farLeg, garment],
                                            art: { l in l == nil || l!.name == leg.name ? legArt : painted(400, 80, 230, slanted) }, ground: standingLeg)?.trunk)
    func handedOver(_ trunk: [Float]) -> Int { var v = 0; while trunk[v * 13] > 0 { v += 1 }; return v }
    #expect(handedOver(far) > handedOver(near))
    // A trousers' seat was cut out of the leg's own drawing: the same pixels over it. Its leg hands over as a bare one does...
    #expect(try bound(painted(400, 80, 40)) == bare)
    // ...under a shirt's hem too, whichever of the two is listed first.
    let shirt = limb("topwear", "topwear", 3, .init(x: 260, y: 560, w: 400, h: 80))
    for layers in [[leg, garment, shirt], [leg, shirt, garment]] {
        #expect(try bound(nil, layers, ["bottomwear": painted(400, 80, 40), "topwear": painted(400, 80, 230)]) == bare)
    }
    // A skirt nearly the colour of the tights under it is still a skirt: alike, not the same pixels.
    #expect(try bound(painted(400, 80, 32)) == skirted)
    // A hem is where the skirt stops covering nearly all of the leg (HEM_COVER): its last 20 over only some 70% of the leg's
    // width (the leg drawn from about 322 to 384 there, the skirt to 365) is below the hem, as if the skirt stopped 20 higher.
    let higher = try bound(painted(400, 60, 230), [leg, limb("bottomwear", "bottomwear", 2, .init(x: 260, y: 560, w: 400, h: 60))])
    #expect(higher != skirted)
    #expect(try bound(painted(400, 80, 230) { x, y in y < 60 || x < 105 }) == higher)
    // Thighs together under a skirt long enough to hand over under are thighs...
    let other = limb("legwear-R", "legwear", 1, .init(x: 360, y: 600, w: 120, h: 200))
    #expect(try bound(painted(400, 80, 230), [leg, other, garment], ["legwear-R": painted(120, 200, 40)]) == skirted)
    // ...but legs joined just under a top that stops at the hips are trousers, still their seat there: slowly.
    let short = limb("bottomwear", "bottomwear", 2, .init(x: 260, y: 560, w: 400, h: 50))
    #expect(try bound(painted(400, 50, 230), [leg, short])[row(0.2)] == 0, "clear of the other leg, a thigh")
    #expect(try bound(painted(400, 50, 230), [leg, other, short], ["legwear-R": painted(120, 200, 40)]) == bare)
    // A shirt's hem hanging lower than the seat does not make the seat a skirt: the leg's top is the seat's own.
    let longShirt = limb("topwear", "topwear", 3, .init(x: 260, y: 560, w: 400, h: 100))
    #expect(try bound(nil, [leg, limb("bottomwear", "bottomwear", 2, .init(x: 260, y: 560, w: 400, h: 60)), longShirt], ["bottomwear": painted(400, 60, 40), "topwear": painted(400, 100, 230)]) == bare)
    // Settled for the pair as one: under a hem on a slant, high enough over one joined leg to make it a trouser leg, the other is one too.
    let tilted = painted(400, 80, 230) { x, y in Double(y) < 44 + Double(x - 60) * 0.4 }
    func pair(_ of: Columns.Limb, _ layers: [Columns.Limb], _ cloth: RigContactRaster) throws -> [Float] {
        try #require(Columns.bindLimb(rest: lattice(.init(x: of.x, y: of.y, w: of.w, h: of.h), 12, 20), source: of, layers: layers,
                                      art: { l in l == nil || l!.role == "legwear" ? painted(120, 200, 40) : cloth }, ground: standingLeg)?.trunk)
    }
    #expect(try pair(leg, [leg, other, garment], tilted) == bare)
    #expect(try pair(other, [leg, other, garment], tilted) == bare, "though its own hem is low enough")
    #expect(try pair(other, [other, garment], tilted)[row(0.3)] == 0, "which alone would make it a thigh")
    // ...and when that leg's top just shows (the hem a little higher still), or it is under a seat of its own.
    #expect(try pair(other, [leg, other, garment], painted(400, 80, 230) { x, y in Double(y) < 36 + Double(x - 60) * 0.6 }) == bare)
    // (A garment the leg's own grey over the first leg, light over a second leg standing clear of it.)
    var twoTone = painted(400, 80, 230).pixels
    for i in stride(from: 0, to: twoTone.count, by: 4) where (i / 4) % 400 < 200 { twoTone.replaceSubrange(i..<i + 3, with: [40, 40, 40]) }
    let clear = limb("legwear-R", "legwear", 1, .init(x: 460, y: 600, w: 120, h: 200))
    #expect(try pair(clear, [leg, clear, garment], .init(width: 400, height: 80, pixels: twoTone)) == bare, "clear of the other leg and under cloth of another colour, but the other is a trouser leg")
    // But standing clear of a leg whose top shows, a leg under a skirt keeps to its own hem.
    let halfSkirt = painted(400, 80, 230) { x, _ in x < 200 }
    let beside = try #require(Columns.bindLimb(rest: rest, source: leg, layers: [leg, clear, garment], art: { l in l == nil || l!.role == "legwear" ? legArt : halfSkirt }, ground: standingLeg)?.trunk)
    #expect(beside == skirted)
    // A lining piece put behind the legs covers nothing; nor does what is drawn behind the leg.
    #expect(try bound(painted(400, 80, 230), [leg, limb("bottomwear-lining", "bottomwear", 2, .init(x: 260, y: 560, w: 400, h: 80))]) == bare)
    #expect(try bound(painted(400, 80, 230), [leg, limb("bottomwear", "bottomwear", 0, .init(x: 260, y: 560, w: 400, h: 80))]) == bare)
}

@Test func whichLayersAreLimbsAndWhichArmIsDrawnBehindTheBodysClothing() throws {
    let layers = [Columns.Limb(name: "topwear-lining", role: "topwear", x: 0, y: 0, w: 0, h: 0, z: 0), Columns.Limb(name: "legwear-L", role: "legwear", x: 0, y: 0, w: 0, h: 0, z: 1),
                  Columns.Limb(name: "handwear-L", role: "handwear", x: 0, y: 0, w: 0, h: 0, z: 2), Columns.Limb(name: "topwear", role: "topwear", x: 0, y: 0, w: 0, h: 0, z: 3),
                  Columns.Limb(name: "handwear-R", role: "handwear", x: 0, y: 0, w: 0, h: 0, z: 4)]
    #expect(Columns.drawnBehind(layers, source: layers[2], role: "topwear"))
    #expect(!Columns.drawnBehind(layers, source: layers[4], role: "topwear"))
    #expect(!Columns.drawnBehind(layers.filter { $0.role != "topwear" }, source: layers[2], role: "topwear"), "nothing worn: not behind it")
    // Without a `z`, a layer's order is its place among them.
    let unordered = layers.map { Columns.Limb(name: $0.name, role: $0.role, x: 0, y: 0, w: 0, h: 0) }
    #expect(Columns.drawnBehind(unordered, source: unordered[2], role: "topwear") && !Columns.drawnBehind(unordered, source: unordered[4], role: "topwear"))
    let rest = lattice(legBox, 12, 10)
    func bound(_ name: String, _ role: String, _ z: Double, _ art: RigContactRaster? = nil, _ points: [SIMD2<Float>]? = nil) -> Columns.Binding? {
        Columns.bindLimb(rest: points ?? rest, source: limb(name, role, z, legBox), layers: layers, art: { _ in art }, ground: standingLeg)
    }
    #expect(bound("handwear-L", "handwear", 2)?.whole == true)
    #expect(bound("handwear-R", "handwear", 4)?.whole == false)
    // An arm goes round all the way down; a leg stands on its foot; a shoe has its toe.
    #expect(bound("handwear-L", "handwear", 2)?.round.allSatisfy { $0 == 1 } == true)
    #expect(bound("legwear-L", "legwear", 1)?.round[130] == 0)
    #expect(bound("footwear-L", "footwear", 1)?.reach != nil)
    #expect(bound("topwear", "topwear", 3) == nil)
    // What rides a limb takes its column at its anchor and a pixel across.
    let anchor = try #require(bound("legwear-L", "legwear", 1, leaningLeg(), [SIMD2(360, 700), SIMD2(361, 700)]))
    #expect(anchor.axis.count == 2)
    #expect(abs(Double(anchor.axis[0]) - 360) < 4)
}

@Test func aBootsShaftStandsWithTheLegOnlyItsFootSwingsItsToe() throws {
    let bootBox = Columns.Box(x: 300, y: 400, w: 120, h: 400), rest = lattice(bootBox, 12, 20)
    let art = RigContactRaster(width: 120, height: 400, pixels: .init(repeating: 255, count: 120 * 400 * 4))
    let boot = try #require(Columns.bind(rest: rest, box: bootBox, art: art, ground: stance, shoe: true))
    #expect(try #require(boot.reach)[13 * 5 + 6] == 0, "a quarter of the way down the shaft: none")
    #expect(try #require(boot.reach)[13 * 20 + 6] > 40)
}

// torsoDeformation.test.ts: "a figure's trunk turns deep while its neck stays near the axis; its sleeve lies on it over the
// body and is the arm's column beyond".
@Test func aFiguresTrunkTurnsDeepWhileItsNeckStaysNearTheAxisItsSleeveLiesOnItOverTheBodyAndIsTheArmsColumnBeyond() {
    let bust = RigTorsoProfile(enabled: true, blend: 0.5, centerX: 384, radiusX: 292.6, radiusZ: 169.4, yawFollowScale: nil)
    let figure = RigTorso.figureProfile(bust)
    #expect(figure.radiusZ > bust.radiusZ, "deeper than the face-derived guess")
    let turned = RigTorso.Rotation(active: true, yawSine: sin(0.5), yawCosine: cos(0.5))
    let front = RigTorso.offsetX(figure.centerX, profile: figure, rotation: turned, blend: 1)
    let neck = RigTorso.neckOffsetX(figure.centerX, profile: figure, rotation: turned, blend: 1)
    #expect(neck > 0 && neck < front * 0.5, "neck \(neck) of the chest's \(front)")
    // A bust profile carries the neck as far as its front.
    #expect(RigTorso.neckOffsetX(bust.centerX, profile: bust, rotation: turned, blend: 1) == RigTorso.offsetX(bust.centerX, profile: bust, rotation: turned, blend: 1))
    // What the arm's own column gives this point (RigFigureColumns), here a made-up amount.
    let column = 7.0
    func sleeve(_ x: Double, _ column: Double, _ rotation: RigTorso.Rotation = turned, behindAt: Double? = nil) -> Double {
        RigTorso.figureSleeveOffsetX(x, column: column, profile: figure, rotation: rotation, blend: 1, depthScale: 1, behindAt: behindAt)
    }
    // Over the body the sleeve lies on the surface under it: their seam holds.
    let over = figure.centerX - figure.radiusX * 0.5
    #expect(sleeve(over, column) == RigTorso.offsetX(over, profile: figure, rotation: turned, blend: 1))
    // Clear of the body it is the column, nothing of the trunk's.
    #expect(sleeve(figure.centerX - figure.radiusX * 1.4, column) == column)
    // And in between it lets go without a step.
    var previous = sleeve(over, column), k = 0.5
    while k <= 1.4 {
        let offset = sleeve(figure.centerX - figure.radiusX * k, column)
        #expect(abs(offset - previous) < front * 0.05, "step at \(k)")
        previous = offset; k += 0.0005
    }
    // Drawn behind the body's clothing, it is held to the body only on the side turned toward the viewer (here the
    // picture's left, the body's front drawing away from it); on the far side the front comes over it.
    let nearArm = figure.centerX - figure.radiusX, farArm = figure.centerX + figure.radiusX
    #expect(sleeve(over, column, behindAt: nearArm) == RigTorso.offsetX(over, profile: figure, rotation: turned, blend: 1))
    let far = figure.centerX + figure.radiusX * 0.5
    #expect(sleeve(far, column, behindAt: farArm) == column)
    #expect(sleeve(far, column) != column)
    // The whole arm by the side it is on: where its sleeve reaches across the body's middle, nothing tears.
    for arm in [nearArm, farArm] {
        let left = sleeve(figure.centerX - 5, column, behindAt: arm), right = sleeve(figure.centerX + 5, column, behindAt: arm)
        #expect(abs(right - left) < 5, "\(left) \(right)")
    }
    // And it comes in with the turn: turning through the front, a point of the far sleeve does not snap.
    var last = 0.0, yaw = -0.1
    while yaw <= 0.1 {
        let rotation = RigTorso.Rotation(active: true, yawSine: sin(yaw), yawCosine: cos(yaw))
        let own = (far - figure.centerX) * (cos(yaw) - 1)
        let now = sleeve(far, own, rotation, behindAt: farArm)
        if yaw > -0.1 { #expect(abs(now - last) < figure.radiusX * 0.004, "at \(yaw): \(now - last)") }
        last = now; yaw += 0.002
    }
}
