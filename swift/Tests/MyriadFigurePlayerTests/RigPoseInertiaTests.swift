import Testing
@testable import MyriadFigurePlayer

/// Her head and body carried as the web's player carries them (poseInertia.ts `Anime25DPoseInertia.step`): a pose that
/// jumps, at 60, 30 and 20 frames a second and once 1/144 s (not a whole number of the longest step), its channels each a
/// step of its own (angleX 1, angleY −0.9, … bodyPitch 0.4, then −0.5 and 0.3 as much); a standing figure's lean carried,
/// a bust's left as composed. (Each row as the web gives it, to
/// 17 digits.)
@Test func herHeadAndBodyAreCarriedAsTheWebCarriesThem() {
    let keys: [RigDriver.Key] = [.angleX, .angleY, .angleZ, .body, .torsoTurn, .bodyLift, .bodyPitch]
    let steps: [(dt: Double, target: Double)] = [(1.0 / 60, 0), (1.0 / 60, 1), (1.0 / 60, 1), (1.0 / 30, 1), (0.05, -0.5), (1.0 / 60, -0.5), (1.0 / 144, 0.3)]
    let carried: [Double] = [
        0.080654390000000006, -0.072588950999999999, 0.064523512000000005, -0.056458072999999991, 0.048392634000000004, -0.040327195000000003,
        0.21825504033233334, -0.18903670229000002, 0.16452351199999998, -0.13979140633333331, 0.13011969086606667, -0.11038017529854796,
        0.49184521730252373, -0.42031911776968855, 0.36386830601519998, -0.30643515893666667, 0.29218669677422265, -0.25153927494069644,
        0.22479861112097171, -0.19553029560951685, 0.16953855183968991, -0.14227085020409763, 0.13412748391829757, -0.11245057568907724,
        0.085458590210737331, -0.079116659320088323, 0.069593166321293032, -0.058937516870764317, 0.051758905776097291, -0.039350970937735541,
        0.046580805676302899, -0.046191354789067607, 0.041298989149871117, -0.035479075704046154, 0.028692581625698137, -0.019269545067504425,
    ]
    let leaning: [Double] = [0.032261755999999989, 0.082261755999999978, 0.18193415300759999, 0.084769275919844983, 0.034796583160646544, 0.020649494574935590]
    for leans in [false, true] {
        var inertia = RigPoseInertia()
        for (n, step) in steps.enumerated() {
            var pose = RigDriver()
            for (i, key) in keys.enumerated() { pose[key] = step.target * (i % 2 == 1 ? -1 : 1) * (1 - Double(i) * 0.1) }
            let composed = pose
            inertia.step(&pose, elapsed: step.dt, leans: leans)
            // (The first step takes the pose where it is.)
            let row = n == 0 ? keys.map { composed[$0] } : Array(carried[(n - 1) * 6..<n * 6]) + [leans ? leaning[n - 1] : composed[.bodyPitch]]
            #expect(keys.map { pose[$0] } == row, "leans \(leans), step \(n)")
        }
    }
}

/// A lean carried, then a bust's (`leans` off): it is let go at once, and carried afresh from where it is asked when she
/// leans again.
@Test func aLeanCarriedIsLetGoOnABust() {
    var inertia = RigPoseInertia()
    var pose = RigDriver()
    inertia.step(&pose, elapsed: 1.0 / 60, leans: true)
    pose.bodyPitch = 1
    inertia.step(&pose, elapsed: 1.0 / 60, leans: true)
    #expect(pose.bodyPitch > 0 && pose.bodyPitch < 0.1)
    pose.bodyPitch = 1
    inertia.step(&pose, elapsed: 1.0 / 60, leans: false)
    #expect(pose.bodyPitch == 1)
    pose.bodyPitch = 0.5
    inertia.step(&pose, elapsed: 1.0 / 60, leans: true)
    #expect(pose.bodyPitch == 0.5)
}

/// A step of no time, of less, or of none at all (NaN) carries nothing: the pose is left as composed, and nothing moves on
/// (the next step is as it would have been without them).
@Test func aStepOfNoTimeCarriesNothing() {
    var inertia = RigPoseInertia(), plain = RigPoseInertia()
    var pose = RigDriver()
    inertia.step(&pose, elapsed: 1.0 / 60)
    plain.step(&pose, elapsed: 1.0 / 60)
    for dt in [0, -1.0 / 60, Double.nan] {
        pose.angleX = 1
        inertia.step(&pose, elapsed: dt)
        #expect(pose.angleX == 1, "\(dt)")
    }
    var after = RigDriver(), without = RigDriver()
    after.angleX = 1; without.angleX = 1
    inertia.step(&after, elapsed: 1.0 / 60)
    plain.step(&without, elapsed: 1.0 / 60)
    #expect(after.angleX == without.angleX && after.angleX < 1)
}
