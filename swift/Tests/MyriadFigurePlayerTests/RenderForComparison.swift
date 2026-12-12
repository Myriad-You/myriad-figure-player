import FigureJSONValue
import Foundation
import ImageIO
import Metal
import Testing
import UniformTypeIdentifiers
@testable import MyriadFigurePlayer

/// Draws a package off screen to a PNG, for setting a frame beside the TypeScript player's (as `rust/examples/render.rs`
/// does): `MYRIAD_RENDER='<package dir>|<driver JSON>|<seconds>|<width>|<height>|<out.png>' swift test --filter
/// rendersAPackageForComparison`. The package directory holds `manifest.json` and `atlas.png`; the driver is the
/// TypeScript driver's fields, the rest at rest, set once. She is held still (not idle, not breathing at all, not
/// blinking, not talking) and her driving follows the driver at 60 frames a second for `seconds`, as the web's player
/// does, then she is drawn; the PNG is straight (not premultiplied) RGBA. Without the variable it does nothing. She is
/// stepped with `RigBodyPosture`, as a host steps her; `CARRY=0` leaves out her body's answer to a raised gesture arm. A seventh field lights her (a `FigureLight` as JSON, taken at once); an eighth, `atlas`, gives her the
/// light atlas made from her package's atlas (`RigFigureLightAtlas.make`). Several frames go one to a line
/// (`scripts/parity.ts` asks for all of a run's at once); one that cannot be drawn is recorded and the rest are drawn.
@Test @MainActor func rendersAPackageForComparison() throws {
    guard let specs = ProcessInfo.processInfo.environment["MYRIAD_RENDER"] else { return }
    for spec in specs.split(separator: "\n") where !spec.isEmpty {
        do { try renderForComparison(String(spec)) } catch is ExpectationFailedError {
            // Recorded where it failed.
        } catch { Issue.record(error, "\(spec)") }
    }
}

@MainActor func renderForComparison(_ spec: String) throws {
    let parts = spec.split(separator: "|", omittingEmptySubsequences: false).map(String.init)
    try #require((6...8).contains(parts.count), "MYRIAD_RENDER takes six to eight fields")
    let dir = URL(fileURLWithPath: parts[0])
    let fields = try JSONSerialization.jsonObject(with: Data(parts[1].utf8))
    let seconds = try #require(Double(parts[2])), width = try #require(Int(parts[3])), height = try #require(Int(parts[4]))
    let device = try #require(MTLCreateSystemDefaultDevice())
    let asset = try RigPreviewAsset(playbackData: Data(contentsOf: dir.appending(path: "manifest.json")), atlasData: Data(contentsOf: dir.appending(path: "atlas.png")))
    let bindings = try asset.prepareSceneBindings()
    var scene = try RigSceneMotion(bindings: bindings)
    let renderer = try RigSceneRenderer(bindings: bindings, device: device)
    // BUST_FADE: a bust's lower edge fades, as a host asks with `bustFade`.
    renderer.bustFade = ProcessInfo.processInfo.environment["BUST_FADE"] != nil
    if parts.count > 6 {
        renderer.lighting.set(try JSONValue.parse(parts[6]), immediate: true)
        if parts.count > 7, parts[7] == "atlas" {
            try renderer.setLightAtlas(try RigFigureLightAtlas.make(manifest: Data(contentsOf: dir.appending(path: "manifest.json")), atlasPNG: Data(contentsOf: dir.appending(path: "atlas.png"))))
        }
    }
    // Her driver is set once, as the web's parity page sets its player (scripts/parity.page.ts: `STILL` with the case's
    // fields over it): not idle, not breathing at all, not blinking, not talking; then her player's own driving follows
    // it, a step each sixtieth of a second, as `rust/examples/render.rs` steps `FigureCore`.
    var asked = try driverFromTS(fields)
    asked.idle = false; asked.blink = false; asked.breathing = false; asked.talk = false
    // PHYSICS=0: her hanging parts held still, as a host asks with the driver's `physics` off.
    asked.phys = ProcessInfo.processInfo.environment["PHYSICS"] != "0"
    // What she is drawn from, as the web's player has it (`shared.current`): at rest at first, then following `asked`.
    var current = RigDriver()
    current.copyAutomation(from: asked)
    var response = RigDriverResponse(), inertia = RigPoseInertia(), rebound = RigIrisRebound()
    var closedEyes = RigClosedEyePresentation(layers: scene.document.features)
    let envelope = scene.profile
    // Beside her scene, what a host steps (`RigBodyPosture`, as stage.rs `step` and bodyFrames.ts stepPosture do): her
    // head's shell, torso and posture, and her body's answer to a gesture arm she raised, modelled or drawn
    // (`raisedGestures`, as the web's `armVariants.raised()`; as render.rs, `answer_modelled_arms`, since her modelled
    // arms are drawn here). CARRY=0: no answer to a raised arm, to tell her arm's part of a frame from her body's.
    var posture = RigBodyPosture()
    posture.answersGestures = ProcessInfo.processInfo.environment["CARRY"] != "0"
    let frames = max(1, Int((seconds * 60).rounded())), dt = 1.0 / 60
    var frame: RigSceneMotion.Frame?
    for i in 1...frames {
        let time = Double(i) * dt
        // One substep a frame (stage.ts `tick`: a sixtieth is under the longest, 0.05 s), in `smoothDriver`'s order. Her
        // driving (basicDriving.ts `step`): her head riding a turn of her torso, the envelope she can be drawn in
        // (`working`), her closed eyes following it, then her pose following it at its rates (`current`), and her irises.
        // (The web's cry-mouth and sticker-mouth are not here, nor in `FigureCore`.)
        var working = asked
        working.angleX += working.torsoTurn * scene.headRidesBody
        RigMotionEnvelope.project(&working, profile: envelope)
        closedEyes.step(eyeOpenL: working.eyeOpenL, eyeOpenR: working.eyeOpenR, elapsed: dt)
        response.step(current: &current, authored: asked, target: working, elapsed: dt)
        rebound.step(elapsed: dt, eyeOpen: max(current.eyeOpenL, current.eyeOpenR), eyeWide: current.eyeWide, eyeX: current.eyeX, eyeY: current.eyeY,
                     suppressed: RigIrisRebound.stickerHasEyes(current: current, working: working))
        // Then her posture, following `current` before her weight; her head and body carried with it (`poseInertia`), and
        // her body's answer to the arms raised last frame (`gestureCarry`, in `posture.step`), on a copy, so `current` goes
        // on as composed (the web's `release`). Her lean is not carried yet (`leans`): this port does not lean a standing
        // figure as the web does (`figurePitch`), only nudges her as a bust (`RigBodyLift`), which the web does not do to
        // a standing figure; both until her lean is wired in.
        var carried = current
        inertia.step(&carried, elapsed: dt, leans: false)
        let input = posture.step(carried, followed: current, scene: scene, time: time, elapsed: dt)
        try scene.step(input, elapsed: dt)
        frame = try scene.present(physical: input, visible: .init(driver: input.driver, time: time, irisRebound: rebound, closedEyes: closedEyes))
    }
    let description = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: width, height: height, mipmapped: false)
    description.usage = [.renderTarget, .shaderRead]; description.storageMode = .shared
    let target = try #require(device.makeTexture(descriptor: description))
    let commands = try renderer.makeCommandBuffer()
    try renderer.encode(try #require(frame), to: target, commandBuffer: commands)
    commands.commit(); commands.waitUntilCompleted()
    try writeStraightPNG(target, to: URL(fileURLWithPath: parts[5]))
}

/// The light pass alone over a frame another port drew: `MYRIAD_LIGHT_ONLY='<package dir>|<frame.png>|<light JSON>|<seconds>|<out.png>'
/// swift test --filter lightsAFrameForComparison`. The frame (straight RGBA) is taken as her copy; her light, taken at
/// once, is drawn over it as at `seconds`, with no surface. Without the variable it does nothing.
@Test @MainActor func lightsAFrameForComparison() throws {
    guard let spec = ProcessInfo.processInfo.environment["MYRIAD_LIGHT_ONLY"] else { return }
    let parts = spec.split(separator: "|", omittingEmptySubsequences: false).map(String.init)
    try #require(parts.count == 5, "MYRIAD_LIGHT_ONLY takes five fields")
    let dir = URL(fileURLWithPath: parts[0]), seconds = try #require(Double(parts[3]))
    let device = try #require(MTLCreateSystemDefaultDevice())
    let asset = try RigPreviewAsset(playbackData: Data(contentsOf: dir.appending(path: "manifest.json")), atlasData: Data(contentsOf: dir.appending(path: "atlas.png")))
    let renderer = try RigSceneRenderer(bindings: try asset.prepareSceneBindings(), device: device)
    renderer.lighting.set(try JSONValue.parse(parts[2]), immediate: true)
    let source = try #require(CGImageSourceCreateWithURL(URL(fileURLWithPath: parts[1]) as CFURL, nil))
    let picture = try #require(CGImageSourceCreateImageAtIndex(source, 0, nil))
    let (width, height) = (picture.width, picture.height)
    var rgba = [UInt8](repeating: 0, count: width * height * 4)
    let context = try #require(CGContext(data: &rgba, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                         bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder32Big.rawValue))
    context.draw(picture, in: CGRect(x: 0, y: 0, width: width, height: height))
    var bgra = rgba
    for i in stride(from: 0, to: rgba.count, by: 4) { bgra[i] = rgba[i + 2]; bgra[i + 2] = rgba[i] }
    let levels = min(RigFigureLight.levels, Int(log2(Double(max(width, height)))) + 1)
    let frameDescription = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: width, height: height, mipmapped: true)
    frameDescription.mipmapLevelCount = levels; frameDescription.usage = [.renderTarget, .shaderRead]; frameDescription.storageMode = .shared
    let frame = try #require(device.makeTexture(descriptor: frameDescription))
    frame.replace(region: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0, withBytes: bgra, bytesPerRow: width * 4)
    let description = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: width, height: height, mipmapped: false)
    description.usage = [.renderTarget, .shaderRead]; description.storageMode = .shared
    let target = try #require(device.makeTexture(descriptor: description))
    let commands = try renderer.makeCommandBuffer()
    try renderer.lightOnly(frame: frame, onto: target, time: seconds, commandBuffer: commands)
    commands.commit(); commands.waitUntilCompleted()
    try writeStraightPNG(target, to: URL(fileURLWithPath: parts[4]))
}

/// A BGRA premultiplied texture written as a straight RGBA PNG.
func writeStraightPNG(_ target: MTLTexture, to url: URL) throws {
    let (width, height) = (target.width, target.height)
    var bgra = [UInt8](repeating: 0, count: width * height * 4)
    target.getBytes(&bgra, bytesPerRow: width * 4, from: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0)
    var rgba = [UInt8](repeating: 0, count: bgra.count)
    for i in stride(from: 0, to: bgra.count, by: 4) {
        let a = Double(bgra[i + 3]) / 255
        let straight = { (c: UInt8) -> UInt8 in a > 0 ? UInt8(min(255, (Double(c) / a).rounded())) : 0 }
        rgba[i] = straight(bgra[i + 2]); rgba[i + 1] = straight(bgra[i + 1]); rgba[i + 2] = straight(bgra[i]); rgba[i + 3] = bgra[i + 3]
    }
    let provider = try #require(CGDataProvider(data: Data(rgba) as CFData))
    let image = try #require(CGImage(width: width, height: height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                     bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue), provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent))
    let out = try #require(CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil))
    CGImageDestinationAddImage(out, image, nil)
    #expect(CGImageDestinationFinalize(out))
}
