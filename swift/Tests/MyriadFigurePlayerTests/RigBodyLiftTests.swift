import Testing
@testable import MyriadFigurePlayer

// bodyLift.test.ts's own cases.

@Test func aRiseWidensHerTorsoAndNotWhatHangsBesideIt() {
    // Past the height of the part that gives, a point keeps its sideways place.
    let lift = RigBodyLift(centerX: 500, upperY: 800, lowerY: 1200, amount: -30)
    #expect(lift.project(.init(900,1000)).x == 900)
    #expect(lift.project(.init(90,1100)).x == 90)
    let side = lift.project(.init(700,1000)).x, slope = 1 - 30 * 1.5 / 400
    #expect(abs(side - (500 + 200 / slope.squareRoot())) < 1e-9)
}

@Test func aFigureSaysHowMuchOfARiseSheTakes() {
    #expect(abs(RigBodyLift.limit(faceHeight: 437, neckBottom: 850, bodyPivotY: 1511) - 1.3803) < 1e-3)
    #expect(abs(RigBodyLift.limit(faceHeight: 481, neckBottom: 794, bodyPivotY: 1827) - 2.3963) < 1e-3)
    #expect(RigBodyLift.limit(faceHeight: 100, neckBottom: 100, bodyPivotY: 2000) == 2.4)
    #expect(RigBodyLift.limit(faceHeight: 1000, neckBottom: 100, bodyPivotY: 400) > 1.14)
}
