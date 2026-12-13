import FigureJSONValue
import Foundation
import Testing
@testable import MyriadFigurePlayer

/// A package's torso may say how far out toward the front its neck stands (types.ts:177, `neckDepth`), a share of the
/// depth there: from 0 to 1 and nothing else, as the web's player holds it (types.ts:623). Absent, the neck is on the front.
@Test func aTorsosNeckDepthOutsideZeroToOneIsRejectedAsTheWebRejectsIt() throws {
    guard case .object(let document) = try JSONDecoder().decode(JSONValue.self, from: try playback(sampleLayers)),
          case .object(let shell) = document["shellProfile"], case .object(let torso) = shell["torso"] else { throw FigureError.invalid("playback") }
    func profile(_ depth: JSONValue?) -> JSONValue {
        var t = torso; t["neckDepth"] = depth
        var s = shell; s["torso"] = .object(t)
        return .object(s)
    }
    // The host's check of a package's playback...
    for depth: JSONValue? in [nil, .number(0), .number(0.25), .number(1)] {
        #expect(RigHostPlaybackValidation.shell(profile(depth), 300, 400, .v7), "\(String(describing: depth))")
    }
    for depth: JSONValue in [.number(-0.01), .number(1.01), .number(25), .null, .string("0.5"), .bool(true)] {
        #expect(!RigHostPlaybackValidation.shell(profile(depth), 300, 400, .v7), "\(depth)")
    }
    // ...and the player's, as it reads the shell.
    func decoded(_ depth: JSONValue?) throws -> RigShellProfile { try JSONDecoder().decode(RigShellProfile.self, from: JSONEncoder().encode(profile(depth))) }
    #expect(try decoded(nil).torso?.neckDepth == nil)
    #expect(try decoded(.number(1)).torso?.neckDepth == 1)
    #expect(throws: (any Error).self) { try decoded(.number(1.5)) }
    #expect(throws: (any Error).self) { try decoded(.number(-0.5)) }
    var nan = try #require(try decoded(nil).torso); nan.neckDepth = .nan
    #expect(throws: (any Error).self) { try nan.validate(canvasWidth: 300) }
    nan.neckDepth = .infinity
    #expect(throws: (any Error).self) { try nan.validate(canvasWidth: 300) }
}
