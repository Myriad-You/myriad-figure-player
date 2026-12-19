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

/// A whole package's player, made and stepped with both her arms raised.
func playsOnce(_ package: URL) throws {
    let asset = try RigPreviewAsset(playbackData: Data(contentsOf: package.appending(path: "manifest.json")), atlasData: Data(contentsOf: package.appending(path: "atlas.png")))
    var player = try RigFigurePlayer(asset: asset, random: { 0.5 })
    player.set(["handWaveL": .number(1), "handWaveR": .number(1), "headYaw": .number(0.5)])
    for _ in 0..<3 { _ = try player.tick(1.0 / 60) }
}

/// A host may make her and step her off the main thread, where a thread has 512 KB of stack (a `Thread`, a queue's, a
/// task's), in a debug build too, whose frames are the largest: with a fifth of it left for the host's own. With modelled
/// arms, a piece cut out and swinging (bake-figure), and with clothes, hair and what hangs from her (test-figure).
@Test(arguments: ["rust/fixtures/bake-figure", "src/fixtures/test-figure"]) func sheIsMadeAndSteppedOnABackgroundThreadsStack(_ name: String) throws {
    let given = 512 << 10
    let package = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("../../..").standardizedFileURL.appending(path: name)
    let taken = try stackTaken { try playsOnce(package) }
    try #require(taken <= given - (100 << 10), "\(name) takes \(taken >> 10) KB")
    // On such a thread itself.
    let job = Job { try playsOnce(package) }, done = DispatchSemaphore(value: 0)
    let thread = Thread { job.run(); done.signal() }
    thread.stackSize = given; thread.start(); done.wait()
    if let error = job.failed { throw error }
}
