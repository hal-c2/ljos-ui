// swift-tools-version:6.2
// Sources: https://developer.apple.com/documentation/packagedescription (Package manifests)
// and https://developer.apple.com/documentation/swiftui/view/glasseffect(_:in:).
// A package, not an Xcode project, so `swift run glass-reference --list` works
// with the command line tools alone. macOS 26 is where the glass API starts.
import PackageDescription

let package = Package(
    name: "glass-reference",
    platforms: [.macOS("26.0")],
    products: [
        .executable(name: "glass-reference", targets: ["glass-reference"]),
        // Loaded into `ljos run` by run.sh (DYLD_INSERT_LIBRARIES), so its
        // window draws the active look as Apple's does: Sources/ActiveLook.
        .library(name: "ActiveLook", type: .dynamic, targets: ["ActiveLook"]),
    ],
    targets: [
        .target(
            name: "ActiveLook",
            path: "Sources/ActiveLook",
            linkerSettings: [.linkedFramework("AppKit")]
        ),
        .executableTarget(
            name: "glass-reference",
            path: "Sources/GlassReference",
            // DECISION: Swift 5 language mode. The app is one AppKit entry point
            // with main-actor state; strict concurrency checking adds nothing to
            // a picture-taking tool and would only get in the way of editing it.
            swiftSettings: [.swiftLanguageMode(.v5)]
        )
    ]
)
