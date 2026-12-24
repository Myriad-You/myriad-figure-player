import FigureJSONValue
import Foundation
import Testing
@testable import MyriadFigurePlayer

/// What a thread of its own runs, and how it went.
private final class Job: @unchecked Sendable {
    let work: () throws -> Void
    var failed: (any Error)?
    init(_ work: @escaping () throws -> Void) { self.work = work }
    func run() { do { try work() } catch { failed = error } }
}

/// How many bytes of a thread's stack `work` takes at its deepest: it runs on a stack filled with one byte beforehand, far
/// more than it needs, and what is still that byte afterwards from the far end on was never reached. (Run on the small
/// stack alone, one too deep would end the whole test run by a signal, saying nothing of which test or by how much.)
func stackTaken(by work: @escaping () throws -> Void) throws -> Int {
    let size = 8 << 20, fill = UInt8(0xA5), page = Int(getpagesize())
    var memory: UnsafeMutableRawPointer?
    try #require(posix_memalign(&memory, page, size) == 0)
    let stack = try #require(memory); defer { free(stack) }
    memset(stack, Int32(fill), size)
    var attributes = pthread_attr_t(), thread: pthread_t?
    pthread_attr_init(&attributes); defer { pthread_attr_destroy(&attributes) }
    try #require(pthread_attr_setstack(&attributes, stack, size) == 0)
    let job = Job(work)
    let made = pthread_create(&thread, &attributes, { job in
        Unmanaged<Job>.fromOpaque(job).takeRetainedValue().run()
        return nil
    }, Unmanaged.passRetained(job).toOpaque())
    try #require(made == 0)
    pthread_join(try #require(thread), nil)
    if let error = job.failed { throw error }
    let bytes = UnsafeRawBufferPointer(start: stack, count: size)
    return size - (bytes.firstIndex { $0 != fill } ?? size)
}

/// A whole package's player, made and stepped until both her arms are raised, then given the package again as a change of
/// clothes is, and her pose taken and drawn. Held in an object, as a host holds her:
/// each copy of her the test kept on its own stack would be counted as hers.
final class HeldPlayer: @unchecked Sendable {
    private(set) var player: RigFigurePlayer<RigBasicDriving>?
    private var asset: RigPreviewAsset?, pose: FigurePose?
    func play(_ asset: () throws -> RigPreviewAsset) throws {
        self.asset = try asset()
        try make()
        for _ in 0..<10 { try step() }
        try change(); try step()
        try take(); try draw()
    }
    private func make() throws {
        player = try RigFigurePlayer(asset: asset!, random: { 0.5 })
        player!.set(["handWaveL": .number(1), "handWaveR": .number(1), "headYaw": .number(0.5), "jaw": .number(0.8), "lidL": .number(0.3)])
    }
    private func step() throws { _ = try player!.tick(1.0 / 60) }
    private func change() throws { try player!.replace(asset: asset!) }
    private func take() throws { pose = try #require(player!.getPose()) }
    private func draw() throws { try #require(player!.poseFrame(pose!) != nil) }
}

func package(_ directory: URL) throws -> RigPreviewAsset {
    try RigPreviewAsset(playbackData: Data(contentsOf: directory.appending(path: "manifest.json")), atlasData: Data(contentsOf: directory.appending(path: "atlas.png")))
}

/// The test playback (PlayerTests.swift) standing, keyed to turn, with what neither of the two packages has: locks that
/// swing, some of them tied in a tail, a hat and an earring each drawn in two pieces, legs and shoes, and laces on a shoe.
private func dressed(drawing: String? = nil) throws -> RigPreviewAsset {
    func layer(_ name: String, _ role: String, _ group: String, _ rect: [Double], side: String? = nil, lock: Bool = false, tails: String? = nil) throws -> JSONValue {
        let strands = lock ? #"[{"x": \#(rect[0] + rect[2] / 2), "rootY": \#(rect[1]), "tipY": \#(rect[1] + rect[3])}]"# : "[]"
        return try JSONValue.parse(#"""
            {"name": "\#(name)", "role": "\#(role)", "group": "\#(group)", "side": \#(side.map { "\"\($0)\"" } ?? "null"), "fade": null, "phys": \#(lock ? "\"hair\"" : "null"),
             "x": \#(rect[0]), "y": \#(rect[1]), "w": \#(rect[2]), "h": \#(rect[3]), "z": 0, "depth": 1, "atlas": {"x": 0, "y": 0, "w": 0.5, "h": 0.5}, "strands": \#(strands)\#(tails.map { ", \"tails\": \($0)" } ?? "")}
            """#)
    }
    let data = try playback(sampleLayers + [
        layer("back-hair", "back-hair", "head", [20, 0, 150, 120], lock: true, tails: #"[{"tie": [60, 20], "tip": [50, 110], "width": 60}]"#), layer("front-hair", "front-hair", "head", [150, 0, 130, 120], lock: true),
        layer("crown", "headwear", "head", [40, 10, 100, 50]), layer("band", "headwear", "head", [130, 40, 40, 30]),
        layer("ear-L", "ears", "head", [60, 90, 20, 30], side: "L"),
        layer("ring", "earwear", "head", [65, 110, 10, 20], side: "L"), layer("drop", "earwear", "head", [65, 125, 10, 30], side: "L"),
        layer("legwear-L", "legwear", "body", [110, 400, 35, 190], side: "L"), layer("legwear-R", "legwear", "body", [155, 400, 35, 190], side: "R"),
        layer("footwear-L", "footwear", "body", [100, 560, 60, 40], side: "L"), layer("footwear-R", "footwear", "body", [150, 560, 60, 40], side: "R"),
        layer("handwear-R", "handwear", "body", [190, 240, 30, 160], side: "R"), layer("bottomwear", "bottomwear", "body", [90, 380, 120, 140]),
        layer("laces", "objects", "body", [105, 565, 30, 20]),
    ])
    guard case .object(var document) = try JSONDecoder().decode(JSONValue.self, from: data), case .object(var anchors) = document["anchors"] else { throw FigureError.invalid("playback") }
    anchors["groundY"] = .number(600); document["anchors"] = .object(anchors)
    let key = #"{"box": [0, 0, 300, 600], "grid": 2, "back": [0, 0, -8, 0, 0, 0, -8, 0]}"#, keys = #"{"plus": \#(key), "minus": \#(key)}"#
    document["turnKeyforms"] = try JSONValue.parse(#"{"headwear": \#(keys), "back-hair": \#(keys), "front-hair": \#(keys), "earwear": \#(keys)}"#)
    document["bodyTurnKeyforms"] = try JSONValue.parse(#"{"legwear": \#(keys), "bottomwear": \#(keys)}"#)
    if let drawing {
        document["kind"] = .string("myriad-figure"); document["version"] = .number(10); document["engine"] = nil
        document["credits"] = try JSONValue.parse(#"[{"name": "Anime2.5DRig"}]"#); document["drawing"] = try JSONValue.parse(drawing)
    }
    return try RigPreviewAsset(playbackData: try JSONEncoder().encode(JSONValue.object(document)), atlasData: png(width: 64, height: 64))
}

/// That `dressed` is bound as it says, so what is measured of her went through all of it.
private func wears(_ scene: RigSceneMotion) throws {
    let layers = scene.bindings.layers, entries = scene.bindings.surfaces.attachments.entries
    func at(_ name: String) throws -> Int { try #require(scene.bindings.geometry.layers.firstIndex { $0.entry.source.name == name }) }
    let crown = try at("crown"), band = try at("band"), ring = try at("ring"), drop = try at("drop"), leg = try at("legwear-L"), laces = try at("laces")
    #expect(scene.standing != nil && scene.secondary.figure != nil && scene.legOrder != nil)
    #expect(layers.contains { !($0.hair?.springs ?? []).isEmpty }, "locks that swing")
    #expect(layers.contains { $0.hair?.tails != nil }, "hair tied in a tail")
    #expect(entries[crown].attachment != nil && entries[crown].attachment?.x == entries[band].attachment?.x, "the band rides the crown's anchor")
    #expect(entries[crown].turn != nil || entries[band].turn != nil, "a hat with keys")
    #expect(entries[ring].attachment != nil && entries[ring].attachment?.y == entries[drop].attachment?.y && entries[ring].earwear != nil && entries[drop].earwear != nil, "an earring of two pieces that swings")
    #expect(layers[leg].local.secondary.input.figureColumn != nil && layers[leg].local.secondary.input.bodyTurnKeyform != nil, "a leg with a column and keys")
    #expect(entries[laces].rides == "footwear-L", "laces that stand with the shoe")
}

private enum Made: String, CaseIterable, Sendable { case bakeFigure = "rust/fixtures/bake-figure", testFigure = "src/fixtures/test-figure", dressed, dressedAsTen, ownFace }

/// A host may make her, step her and change her package off the main thread, where a thread has 512 KB of stack (a `Thread`, a queue's, a
/// task's), in a debug build too, whose frames are the largest: with a fifth of it left for the host's own. With modelled
/// arms and a piece cut out that hangs (bake-figure), a bust with nothing of either (test-figure), and standing, with hair
/// that swings, a hat, an earring and laces (`dressed`), those changing places and cut to others (version 10), and a face of her own (the pose oracle's). The limit is close over what she takes, so that putting back into
/// one of the large functions what was taken out of it shows.
@Test(arguments: Made.allCases) private func sheIsMadeAndSteppedOnABackgroundThreadsStack(_ made: Made) throws {
    let given = 512 << 10
    let repository = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL
    let drawing = #"{"version": 1, "switches": [{"layers": ["crown", "band"], "axis": "headYaw", "past": 0.05, "back": 0, "under": "front-hair"}], "clips": [{"layers": ["ring"], "inside": ["ear-L"], "outside": ["back-hair"]}]}"#
    let own = made == .ownFace ? try posedPackage(try #require(poseOracle()["cases"].array.last)) : nil
    let asset = {
        switch made {
        case .dressed: try dressed()
        case .dressedAsTen: try dressed(drawing: drawing)
        case .ownFace: try RigPreviewAsset(playbackData: own!.playback, atlasData: own!.atlas)
        default: try package(repository.appending(path: made.rawValue))
        }
    }
    let taken = try stackTaken { try HeldPlayer().play(asset) }
    try #require(taken <= given - (100 << 10), "\(made.rawValue) takes \(taken >> 10) KB")
    // On such a thread itself.
    let played = HeldPlayer(), job = Job { try played.play(asset) }, done = DispatchSemaphore(value: 0)
    let thread = Thread { job.run(); done.signal() }
    thread.stackSize = given; thread.start(); done.wait()
    if let error = job.failed { throw error }
    let scene = try #require(played.player).scene
    if made == .dressed || made == .dressedAsTen { try wears(scene) }
    if made == .dressedAsTen { #expect(scene.switches.shares == [1]) }
    if made == .ownFace { #expect(scene.bindings.layers.filter { $0.local.own != nil }.count == 15, "every layer of her own face, and her irises") }
    if made == .bakeFigure { #expect(scene.raisedGestures.allSatisfy { $0 != nil }, "both her arms raised") }
}
