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
/// blinking or swaying, not talking) but for a switch the driver sets, and her player (`RigFigurePlayer`) follows the
/// driver at 60 frames a second for `seconds`, each frame drawn, as the web's player does; the PNG, of the last one, is
/// straight (not premultiplied) RGBA. Without the variable it does nothing. `CARRY=0` leaves out her body's answer to a
/// raised gesture arm. A seventh field lights her (a `FigureLight` as JSON, taken at once); an eighth, `atlas`, gives
/// her the light atlas made from her package's atlas (`RigFigureLightAtlas.make`). A last field `script=<JSON>` has what
/// is asked of her on the way, the frames drawn before the last one and her chances, as `scripts/parity.ts` writes it
/// (`scriptOf`; `ComparisonScript`). Several frames go one to a line
/// (`scripts/parity.ts` asks for all of a run's at once); one that cannot be drawn is recorded and the rest are drawn.
/// With `POSE_OUT` naming a file, the last frame's own pose is written to it (`RigFigurePlayer.getPose`); with `POSE_IN`
/// naming a pose's JSON, any of the three players', that pose is drawn after the last frame (with `POSE_TO` another's,
/// blended `POSE_SHARE` of the way to it), as `scripts/poses.ts` has the TypeScript player draw one.
@Test @MainActor func rendersAPackageForComparison() throws {
    guard let specs = ProcessInfo.processInfo.environment["MYRIAD_RENDER"] else { return }
    for spec in specs.split(separator: "\n") where !spec.isEmpty {
        do { try renderForComparison(String(spec)) } catch is ExpectationFailedError {
            // Recorded where it failed.
        } catch { Issue.record(error, "\(spec)") }
    }
}

/// The basic driving, but for the thinking sticker and the jaw's boost, which it leaves at 0.
struct ShownDriving: RigDriving {
    var basic: RigBasicDriving
    var spinnerLevel = 0.0, jawBoost = 0.0
    var current: RigDriver { basic.current }
    var closedEyes: RigClosedEyePresentation { basic.closedEyes }
    var irisRebound: RigIrisRebound { basic.irisRebound }
    mutating func step(elapsed: Double, time: Double) { basic.step(elapsed: elapsed, time: time) }
    func measure(_ document: RigPlaybackDocument) -> RigBasicFigure { basic.measure(document) }
    mutating func bind(_ measured: RigBasicFigure, profile: RigMotionEnvelope.Profile, layers: [RigFeatureLayer]) { basic.bind(measured, profile: profile, layers: layers) }
}

/// Chances in turn and over again, for the driving's `random`.
final class Chances: @unchecked Sendable {
    private let values: [Double]
    private var taken = 0
    init(_ values: [Double]) { self.values = values }
    func next() -> Double {
        defer { taken += 1 }
        return values[taken % values.count]
    }
}

/// What is asked past one frame of a driver set once: her chances, the frames drawn before the last (each a picture), and
/// what is asked of her once `frames` are drawn, before the next (`ParityStep`, scripts/parity.page.ts), in order.
struct ComparisonScript {
    var random = [0.5]
    var shots: [Int: String] = [:]
    var then: [(frames: Int, asked: [String: JSONValue])] = []

    init() {}

    init(_ json: String) throws {
        let script = try JSONValue.parse(json)
        random = try script["random"].array.map { try #require($0.finiteNumber) }
        for shot in script["shots"].array { shots[Int(try #require(shot["frames"].finiteNumber))] = try #require(shot["file"].string) }
        then = try script["then"].array.map { (Int(try #require($0["frames"].finiteNumber)), $0.object) }
    }
}

/// A package as the comparison renders read it: its directory's two files.
@MainActor struct ComparisonPackage {
    let manifest: Data, atlas: Data, outfit: RigMotionEnvelope.Outfit?, bindings: RigSceneBindings

    init(_ dir: URL) throws {
        manifest = try Data(contentsOf: dir.appending(path: "manifest.json")); atlas = try Data(contentsOf: dir.appending(path: "atlas.png"))
        let asset = try RigPreviewAsset(playbackData: manifest, atlasData: atlas)
        outfit = asset.manifest?.outfit; bindings = try asset.prepareSceneBindings()
    }

    /// A renderer for it. BUST_FADE: a bust's lower edge fades, as a host asks with `bustFade`.
    func renderer(_ device: MTLDevice) throws -> RigSceneRenderer {
        let renderer = try RigSceneRenderer(bindings: bindings, device: device)
        renderer.bustFade = ProcessInfo.processInfo.environment["BUST_FADE"] != nil
        return renderer
    }

    func lightAtlas() throws -> (width: Int, height: Int, pixels: [UInt8]) { try RigFigureLightAtlas.make(manifest: manifest, atlasPNG: atlas) }
}

@MainActor func renderForComparison(_ spec: String) throws {
    var parts = spec.split(separator: "|", omittingEmptySubsequences: false).map(String.init)
    var script = ComparisonScript()
    if let last = parts.last, last.hasPrefix("script=") { script = try .init(String(last.dropFirst("script=".count))); parts.removeLast() }
    try #require((6...8).contains(parts.count), "MYRIAD_RENDER takes six to eight fields, and a script")
    let fields = try JSONSerialization.jsonObject(with: Data(parts[1].utf8))
    let seconds = try #require(Double(parts[2])), width = try #require(Int(parts[3])), height = try #require(Int(parts[4]))
    let device = try #require(MTLCreateSystemDefaultDevice())
    var package = try ComparisonPackage(URL(fileURLWithPath: parts[0]))
    var renderer = try package.renderer(device)
    if parts.count > 6 {
        renderer.lighting.set(try JSONValue.parse(parts[6]), immediate: true)
        if parts.count > 7, parts[7] == "atlas" { try renderer.setLightAtlas(package.lightAtlas()) }
    }
    func target(_ width: Int, _ height: Int) throws -> MTLTexture {
        let description = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .bgra8Unorm, width: width, height: height, mipmapped: false)
        description.usage = [.renderTarget, .shaderRead]; description.storageMode = .shared
        return try #require(device.makeTexture(descriptor: description))
    }
    var texture = try target(width, height)
    let frames = max(1, Int((seconds * 60).rounded()))
    var then = script.then[...]
    // Every frame is drawn, as a host draws her and the web's player each tick: drawing her leaves some of her for
    // the next frame (how a modelled arm's elbow turned).
    func draw(_ frame: RigSceneMotion.Frame) throws {
        let commands = try renderer.makeCommandBuffer()
        try renderer.encode(frame, to: texture, commandBuffer: commands)
        commands.commit(); commands.waitUntilCompleted()
    }
    let player = try stepForComparison(bindings: package.bindings, outfit: package.outfit, fields: fields, frames: frames, chances: script.random, before: { i, player in
        while let next = then.first, next.frames < i {
            then.removeFirst()
            let asked = next.asked
            if let swap = asked["package"] {
                // As a host swaps her package (the README): her player takes it, and a renderer is made for it, which
                // goes on with her light as it was and is asked for the fade again.
                package = try ComparisonPackage(URL(fileURLWithPath: try #require(swap["dir"].string)))
                try player.replace(bindings: package.bindings, outfit: package.outfit)
                let lighting = renderer.lighting
                renderer = try package.renderer(device)
                renderer.lighting = lighting
                texture = try target(Int(try #require(swap["width"].finiteNumber)), Int(try #require(swap["height"].finiteNumber)))
            }
            if let driver = asked["driver"]?.object { player.driving.basic.set(driver) }
            if let pointer = asked["pointer"] {
                let at = pointer.array.compactMap(\.finiteNumber)
                player.driving.basic.setPointer(x: at.first ?? 0, y: at.last ?? 0, inside: at.count == 2)
            }
            if let level = asked["spinner"]?.finiteNumber { player.driving.spinnerLevel = level }
            if let boost = asked["jawBoost"]?.finiteNumber { player.driving.jawBoost = boost }
            if asked["blink"] == .bool(true) { player.driving.basic.blinkNow(time: player.time) }
            if let light = asked["light"] { renderer.lighting.set(light == .null ? nil : light, immediate: asked["immediate"] == .bool(true)) }
            if asked["atlas"] == .bool(true) { try renderer.setLightAtlas(package.lightAtlas()) }
        }
    }) { i, _, frame in
        renderer.lighting.advance(1.0 / 60)
        try draw(frame)
        if let file = script.shots[i] { try writeStraightPNG(texture, to: URL(fileURLWithPath: file)) }
    }
    let named = ProcessInfo.processInfo.environment
    if let path = named["POSE_OUT"] { try #require(player.getPose()).json().write(toFile: path, atomically: true, encoding: .utf8) }
    if let path = named["POSE_IN"] {
        var pose = try FigurePose(json: String(contentsOfFile: path, encoding: .utf8))
        if let to = named["POSE_TO"] { pose = .blend(pose, try FigurePose(json: String(contentsOfFile: to, encoding: .utf8)), try #require(Double(named["POSE_SHARE"] ?? "0.5"))) }
        try draw(#require(player.poseFrame(pose), "a pose of this package"))
    }
    try writeStraightPNG(texture, to: URL(fileURLWithPath: parts[5]))
}

/// Steps her as the comparison renders do, `frames` sixtieths of a second from rest, handing each frame drawn to `each`
/// (its number, 1 for the first, her scene and the frame), and her player to `before` ahead of each, and gives her
/// player then. Her chances are `chances`, in turn and over again.
@discardableResult @MainActor func stepForComparison(bindings: RigSceneBindings, outfit: RigMotionEnvelope.Outfit?, fields: Any, frames: Int, chances: [Double] = [0.5],
                                  before: (Int, inout RigFigurePlayer<ShownDriving>) throws -> Void = { _, _ in },
                                  each: (Int, RigSceneMotion, RigSceneMotion.Frame) throws -> Void) throws -> RigFigurePlayer<ShownDriving> {
    // Her driver is set once, as the web's parity page sets its player (scripts/parity.page.ts: `STILL` with the case's
    // fields over it): not idle, not breathing at all, not blinking, not swaying, not talking; then her player's own
    // driving follows it (`RigFigurePlayer`, its basic driving), a tick each sixtieth of a second, as
    // `rust/examples/render.rs` steps `FigurePlayer`.
    // A switch the case sets (`true`/`false`: `autoBlink`, `idleSway`, …) is set over that, as `render.rs` sets it.
    let all = (fields as? [String: Any]) ?? [:]
    let switches = all.filter { CFGetTypeID($0.value as CFTypeRef) == CFBooleanGetTypeID() }
    var asked = try driverFromTS(all.filter { switches[$0.key] == nil })
    asked.idle = false; asked.hairWind = false; asked.blink = false; asked.rand = false; asked.mouse = false; asked.breathing = false; asked.talk = false
    // PHYSICS=0: her hanging parts held still, as a host asks with the driver's `physics` off.
    asked.phys = ProcessInfo.processInfo.environment["PHYSICS"] != "0"
    // Her body answers a gesture arm she raised, modelled or drawn, as the web's player does (her modelled arms are drawn
    // here). CARRY=0: no answer to a raised arm, to tell her arm's part of a frame from her body's.
    let random = Chances(chances)
    var player = try RigFigurePlayer(bindings: bindings, outfit: outfit, driving: ShownDriving(basic: RigBasicDriving(random: { random.next() })))
    player.driving.basic.target = asked
    player.driving.basic.set(switches.mapValues { .bool($0 as? Bool == true) })
    for (name, value) in switches { try #require(player.driving.basic.target.flag(name) == (value as? Bool), "\(name) is not a switch here") }
    player.answersGestures = ProcessInfo.processInfo.environment["CARRY"] != "0"
    // Her clock as the web's stage keeps it (stage.ts `tick`, `RigFrameClock`): a sixtieth added each frame, not the
    // frame's number times a sixtieth.
    for i in 1...frames {
        try before(i, &player)
        let frame = try player.tick(1.0 / 60)
        try each(i, player.scene, frame)
    }
    return player
}

/// Every layer's vertices where she draws them, for setting beside the TypeScript player's (scripts/vertices.ts):
/// `MYRIAD_VERTICES='<package dir>|<driver JSON>|<seconds>|<frames>|<out.json>' swift test --filter
/// dumpsVerticesForComparison`, stepped as `rendersAPackageForComparison` steps her. At each of `frames` (comma separated,
/// 1 for the first sixtieth) it writes each layer's name, role, opacity, rest vertices and vertices drawn: placed by the layer's own
/// transform, then through the body stage her vertex shader gives every layer (the lean about her pivot, her lift and
/// pitch: `sceneVertex`), as the web's `inspect().draw`; x and y interleaved, to 1e-4 px. Several runs go one to a line.
/// Without the variable it does nothing.
@Test @MainActor func dumpsVerticesForComparison() throws {
    guard let specs = ProcessInfo.processInfo.environment["MYRIAD_VERTICES"] else { return }
    for spec in specs.split(separator: "\n") where !spec.isEmpty {
        let parts = spec.split(separator: "|", omittingEmptySubsequences: false).map(String.init)
        try #require(parts.count == 5, "MYRIAD_VERTICES takes five fields")
        let dir = URL(fileURLWithPath: parts[0])
        let fields = try JSONSerialization.jsonObject(with: Data(parts[1].utf8))
        let seconds = try #require(Double(parts[2]))
        let sampled = Set(parts[3].split(separator: ",").compactMap { Int($0) })
        let asset = try RigPreviewAsset(playbackData: Data(contentsOf: dir.appending(path: "manifest.json")), atlasData: Data(contentsOf: dir.appending(path: "atlas.png")))
        let bindings = try asset.prepareSceneBindings()
        var samples: [[String: Any]] = []
        try stepForComparison(bindings: bindings, outfit: asset.manifest?.outfit, fields: fields, frames: max(1, Int((seconds * 60).rounded()))) { i, scene, frame in
            guard sampled.contains(i) else { return }
            samples.append(["frame": i, "layers": verticesDrawn(frame, scene: scene)])
        }
        try JSONSerialization.data(withJSONObject: samples).write(to: URL(fileURLWithPath: parts[4]))
    }
}

/// A frame's layers as `dumpsVerticesForComparison` writes them, in the scene's layer order.
func verticesDrawn(_ frame: RigSceneMotion.Frame, scene: RigSceneMotion) -> [[String: Any]] {
    let byID = Dictionary(frame.layers.map { ($0.id, $0) }, uniquingKeysWith: { a, _ in a })
    let round = { (v: Double) in (v * 1e4).rounded() / 1e4 }
    return scene.bindings.geometry.layers.compactMap { g -> [String: Any]? in
        guard let layer = byID[g.id] else { return nil }
        let m = layer.transform.map(Double.init)
        var drawn: [Double] = []
        drawn.reserveCapacity(layer.positions.count * 2)
        for v in layer.positions {
            let x = Double(v.x), y = Double(v.y)
            // Rounded to Float as the GPU's vertex stage takes them, the layer's transform first.
            let px = Double(Float(m[0] * x + m[3] * y + m[6])), py = Double(Float(m[1] * x + m[4] * y + m[7]))
            let dx = px - frame.bodyPivot.x, dy = py - frame.bodyPivot.y
            let angle = frame.bodyRoll * RigBodyPose.share(y: py, pivotY: frame.bodyPivot.y, bendHeight: frame.bodyBendHeight)
            var p = SIMD2(frame.bodyPivot.x + dx * cos(angle) - dy * sin(angle), frame.bodyPivot.y + dx * sin(angle) + dy * cos(angle))
            if let lift = frame.bodyLift { p = lift.project(p) }
            drawn.append(round(p.x)); drawn.append(round(p.y))
        }
        let rest = g.rest.flatMap { [round(Double($0.x)), round(Double($0.y))] }
        return ["name": g.entry.source.name, "role": g.entry.source.role, "opacity": round(layer.opacity), "drawn": drawn, "rest": rest]
    }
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
