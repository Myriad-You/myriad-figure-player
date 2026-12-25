// swift-tools-version: 6.0
import PackageDescription

// Charamove Player, a 2.5D figure's render layer, in Swift with Metal (swift/): a rig package read and checked, her figure
// moved frame by frame from what drives her, touch hit-testing, and the renderer. What drives her is the app's.
// At the repository root so an app can depend on this repository by URL; the sources are under swift/.
let package = Package(
    name: "myriad-figure-player",
    platforms: [.macOS("26.0"), .iOS("26.0")],
    products: [
        .library(name: "MyriadFigurePlayer", targets: ["MyriadFigurePlayer"]),
        // The JSON value alone, for an app that wants one type of it all the way down without the renderer.
        .library(name: "FigureJSONValue", targets: ["FigureJSONValue"]),
    ],
    dependencies: [
        // A range, so an app that pins its own copy resolves to it; the lowest version built against.
        .package(url: "https://github.com/apple/swift-collections.git", from: "1.7.1"),
    ],
    targets: [
        .target(name: "FigureJSONValue", path: "swift/Sources/FigureJSONValue"),
        // swift-json-schema's OrderedJSON (MIT, Sources/FigureOrderedJSON/LICENSE.txt) under a name of its own; only its number literal type shows through (RigRawJSON.NumberLiteral).
        .target(name: "FigureOrderedJSON", dependencies: [.product(name: "OrderedCollections", package: "swift-collections")], path: "swift/Sources/FigureOrderedJSON", exclude: ["LICENSE.txt"]),
        .target(name: "MyriadFigurePlayer", dependencies: ["FigureJSONValue", "FigureOrderedJSON"], path: "swift/Sources/MyriadFigurePlayer", resources: [.process("Resources")]),
        .testTarget(name: "MyriadFigurePlayerTests", dependencies: ["MyriadFigurePlayer"], path: "swift/Tests/MyriadFigurePlayerTests"),
    ]
)
