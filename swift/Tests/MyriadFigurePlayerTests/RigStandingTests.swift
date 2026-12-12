import Testing
@testable import MyriadFigurePlayer

// A standing figure's skirt trailing her hips (standing.ts), as standing.test.ts pins it: on the anchors there (her hips
// at 500, her ground at 1300) and its skirt from 450 to 700, about 360. The values are the web's, worked out step by step.

private let skirt = RigStanding.Binding.skirt(.init(topY: 450, bottomY: 700, centerX: 360))

private func moved(_ x: Double, _ y: Double, _ frame: RigStanding.Frame) -> SIMD2<Double> {
    RigStanding.applySkirtTrail(SIMD2(x, y), binding: skirt, restX: x, restY: y, frame: frame) - SIMD2(x, y)
}

@Test func herHemTrailsHerHipsAsHerLeanTakesThemAcross() {
    var standing = RigStanding(groundY: 1300, hipsY: 500)
    standing.step(elapsed: 1.0 / 60, body: 0, physics: true)
    #expect(standing.step(elapsed: 1.0 / 60, body: 0, physics: true, across: 0).skirtSwing == 0)
    // Her hips go 40 px to the left of the picture under her: the hem is left behind them, then comes after.
    let first = standing.step(elapsed: 1.0 / 60, body: 0, physics: true, across: -40).skirtSwing
    #expect(abs(first - 39.258683047207064) < 1e-9)
    var last = first
    for _ in 0..<600 { last = standing.step(elapsed: 1.0 / 60, body: 0, physics: true, across: -40).skirtSwing }
    #expect(abs(last) < 1e-9)
    // Without physics it is on her hips at once.
    #expect(standing.step(elapsed: 1.0 / 60, body: 0, physics: false, across: -40).skirtSwing == 0)
}

@Test func herHemIsLeftUpOverHipsThatDroppedThenFallsAfter() {
    var standing = RigStanding(groundY: 1300, hipsY: 500)
    standing.step(elapsed: 1.0 / 60, body: 0, physics: true)
    let first = standing.step(elapsed: 1.0 / 60, body: 0, physics: true, down: 30).skirtLift
    #expect(abs(first - 29.4440122854053) < 1e-9)
    var last = first
    for _ in 0..<600 { last = standing.step(elapsed: 1.0 / 60, body: 0, physics: true, down: 30).skirtLift }
    #expect(abs(last) < 1e-9)
    #expect(standing.step(elapsed: 1.0 / 60, body: 0, physics: false, down: 30).skirtLift == 0)
}

@Test func aHemLeftUpIsLiftedAndBelledOutHeldShortOfItsLimit() {
    let up = RigStanding.Frame(skirtLift: 15)
    // At the waist nothing; at the hem as high on both sides, and out from the middle on each.
    #expect(moved(300, 450, up) == SIMD2(0, 0))
    let right = moved(500, 700, up), left = moved(220, 700, up)
    #expect(abs(right.x - 10.670502400106427) < 1e-9 && abs(right.y + 12.702979047745746) < 1e-9)
    #expect(abs(left.x + 10.670502400106427) < 1e-9 && abs(left.y - right.y) < 1e-9)
    // However far it is left up, never more than 0.08 of the skirt's length.
    let far = moved(500, 700, .init(skirtLift: 600))
    #expect(abs(far.y + 20) < 1e-9 && abs(far.x - 16.8) < 1e-9)
    // A hem not left up only trails.
    #expect(moved(500, 700, .init(skirtSwing: 0, skirtLift: 0)) == SIMD2(0, 0))
}

@Test func aSwungHemTipsAboutItsWaist() {
    let swung = RigStanding.Frame(skirtSwing: 20)
    #expect(moved(300, 450, swung) == SIMD2(0, 0))
    let right = moved(500, 700, swung), left = moved(220, 700, swung)
    #expect(abs(right.x - 20) < 0.6 && abs(left.x - right.x) < 1e-9)
    #expect(right.y < 0 && left.y > 0)
    #expect(abs(moved(360, 700, swung).y) < 1e-9)
    let flung = moved(360, 700, .init(skirtSwing: 600))
    #expect(flung.x > 70 && flung.x <= 0.3 * 250)
}
