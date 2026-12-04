// Sources:
//   https://developer.apple.com/documentation/appkit/nswindow
//   https://developer.apple.com/documentation/appkit/nshostingview
//   https://developer.apple.com/documentation/screencapturekit/scscreenshotmanager
//   https://developer.apple.com/documentation/screencapturekit/sccontentfilter
//   https://developer.apple.com/documentation/screencapturekit/scstreamconfiguration
// The reference app: one fixed-size window per scene, drawn by Apple's own
// Liquid Glass, so Ljós's picture can be put beside it (docs/research/liquid-glass.md §10).
//
//   swift run glass-reference --list
//   swift run glass-reference --scene stripes [--appearance light|dark|system] [--snapshot out.png]
//
// Without --snapshot the window stays open for a person to look at and to press
// the interactive glass. With it, the app writes the window's own pixels and quits.

import AppKit
import ScreenCaptureKit
import SwiftUI

struct Options {
    var scene: String?
    var list = false
    var appearance = "light"
    var snapshot: String?
}

func parseOptions() -> Options {
    var o = Options()
    var args = CommandLine.arguments.dropFirst().makeIterator()
    while let arg = args.next() {
        switch arg {
        case "--list": o.list = true
        case "--scene": o.scene = args.next()
        case "--appearance": o.appearance = args.next() ?? "light"
        case "--snapshot": o.snapshot = args.next()
        case "-h", "--help":
            print("usage: glass-reference --list | --scene NAME [--appearance light|dark|system] [--snapshot FILE.png] [-NSGlassTintAmount 0..1]")
            exit(0)
        // An NSUserDefaults argument, `-NSGlassTintAmount 0`: the Liquid Glass
        // slider (System Settings, Appearance) for this app alone; AppKit reads it.
        // After `-h`, which would otherwise match it: Swift takes the first case.
        case let a where a.hasPrefix("-") && !a.hasPrefix("--"): _ = args.next()
        default:
            FileHandle.standardError.write(Data("unknown argument \(arg)\n".utf8))
            exit(2)
        }
    }
    return o
}

/// A borderless window cannot become key by default, and a stock control in a
/// window that is not key draws its inactive look: the picture would be wrong.
///
/// DECISION: Liquid Glass in a window that is not active is drawn flat: no lens,
/// no rim, a tint turned grey. Activating the app takes the keyboard from
/// whoever is working (and macOS 14's cooperative activation refuses it from a
/// background launch anyway), so the window says it has the active, key and main
/// appearance through AppKit's own private hooks instead. Measured on macOS 27:
/// the picture is within 2 levels of a truly active window's.
final class SceneWindow: NSWindow {
    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { true }
    override var isKeyWindow: Bool { true }
    override var isMainWindow: Bool { true }
    @objc(_hasActiveAppearance) func refHasActiveAppearance() -> Bool { true }
    @objc(_hasActiveAppearanceIgnoringKeyFocus) func refHasActiveAppearanceIgnoringKeyFocus() -> Bool { true }
    @objc(_hasKeyAppearance) func refHasKeyAppearance() -> Bool { true }
    @objc(_hasMainAppearance) func refHasMainAppearance() -> Bool { true }
}

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    let spec: SceneSpec
    let options: Options
    var window: SceneWindow!

    init(spec: SceneSpec, options: Options) {
        self.spec = spec
        self.options = options
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        switch options.appearance {
        case "light": NSApp.appearance = NSAppearance(named: .aqua)
        case "dark": NSApp.appearance = NSAppearance(named: .darkAqua)
        default: NSApp.appearance = nil  // follows System Settings
        }
        let size = spec.size
        let host = NSHostingView(rootView: spec.make().frame(width: size.width, height: size.height))
        // DECISION: borderless, so the window's pixels are exactly the scene and
        // Ljós's picture has the same size. The cost: no real NSToolbar; the
        // `controls` scene draws its toolbar from glass buttons in a container.
        // Bottom-right of the main screen, out of the way of whoever is working.
        let screen = NSScreen.main?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
        window = SceneWindow(
            contentRect: NSRect(x: screen.maxX - size.width - 8, y: screen.minY + 8,
                                width: size.width, height: size.height),
            styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = host
        window.isOpaque = true
        window.backgroundColor = .black
        window.hasShadow = false
        window.level = .floating
        window.orderFrontRegardless()  // never activates: see SceneWindow
        if let path = options.snapshot {
            Task { @MainActor in
                // Glass materializes with an animation; a stock Slider and Toggle
                // settle too. Two seconds is well past all of it.
                try? await Task.sleep(for: .seconds(2))
                await self.snapshot(to: path)
                NSApp.terminate(nil)
            }
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ app: NSApplication) -> Bool { true }

    /// DECISION: ScreenCaptureKit's `SCScreenshotManager` on this window alone.
    /// `CGWindowListCreateImage` is gone from macOS 15's SDK, and `cacheDisplay`
    /// does not capture what the window server composites (glass is drawn there).
    /// The price is the Screen Recording permission for the terminal that runs
    /// this (README step 3); the first run asks and then needs a restart.
    func snapshot(to path: String) async {
        do {
            let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
            guard let target = content.windows.first(where: { $0.windowID == CGWindowID(window.windowNumber) }) else {
                throw NSError(domain: "glass-reference", code: 1,
                              userInfo: [NSLocalizedDescriptionKey: "the window is not on screen (is the screen locked?)"])
            }
            let filter = SCContentFilter(desktopIndependentWindow: target)
            let scale = window.backingScaleFactor
            let config = SCStreamConfiguration()
            config.width = Int((spec.size.width * scale).rounded())
            config.height = Int((spec.size.height * scale).rounded())
            config.showsCursor = false
            config.ignoreShadowsSingleWindow = true
            // sRGB, as Ljós writes it: a P3 picture would shift every ΔE.
            config.colorSpaceName = CGColorSpace.sRGB
            let image = try await SCScreenshotManager.captureImage(contentFilter: filter, configuration: config)
            let rep = NSBitmapImageRep(cgImage: image)
            guard let data = rep.representation(using: .png, properties: [:]) else {
                throw NSError(domain: "glass-reference", code: 2,
                              userInfo: [NSLocalizedDescriptionKey: "could not encode the PNG"])
            }
            try data.write(to: URL(fileURLWithPath: path))
            print("wrote \(path) \(image.width)x\(image.height) (scale \(scale))")
        } catch {
            FileHandle.standardError.write(Data("snapshot failed: \(error.localizedDescription)\n".utf8))
            exit(1)
        }
    }
}

/// The app says it is active, for the same reason SceneWindow says it is key:
/// stock controls draw the accent only in an active app, and activating it
/// would take the user's keyboard.
final class SceneApplication: NSApplication {
    override var isActive: Bool { true }
    @objc(_isActiveApp) func refIsActiveApp() -> Bool { true }
}

let options = parseOptions()
if options.list {
    for spec in allScenes { print("\(spec.name)\t\(Int(spec.size.width))x\(Int(spec.size.height))\t\(spec.summary)") }
    exit(0)
}
guard let name = options.scene, let spec = allScenes.first(where: { $0.name == name }) else {
    FileHandle.standardError.write(Data("pick a scene with --scene NAME (see --list)\n".utf8))
    exit(2)
}

MainActor.assumeIsolated {
    let app = SceneApplication.shared
    let delegate = AppDelegate(spec: spec, options: options)
    app.delegate = delegate
    app.setActivationPolicy(.regular)
    app.run()
}
