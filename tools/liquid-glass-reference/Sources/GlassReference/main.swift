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
//   swift run glass-reference --window-of PID --snapshot out.png
//
// Without --snapshot the window stays open for a person to look at and to press
// the interactive glass. With it, the app writes the window's own pixels and quits.
// --window-of takes the picture of another program's window instead (run.sh's
// `ljos run` of a titled scene), over the same colour bars a titled scene has.

import AppKit
import ScreenCaptureKit
import SwiftUI

struct Options {
    var scene: String?
    var list = false
    var appearance = "light"
    var snapshot: String?
    var windowOf: pid_t?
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
        case "--window-of": o.windowOf = args.next().flatMap { pid_t($0) }
        case "-h", "--help":
            print("usage: glass-reference --list | --scene NAME [--appearance light|dark|system] [--snapshot FILE.png] [-NSGlassTintAmount 0..1] | --window-of PID --snapshot FILE.png")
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

    var backdrop: NSWindow?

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
        // A titled scene is about the window's own chrome, so it has it: the
        // title bar, traffic lights and the toolbar SwiftUI bridges into it.
        // Bottom-right of the main screen, out of the way of whoever is working.
        let screen = NSScreen.main?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
        let frame = NSRect(x: screen.maxX - size.width - 8, y: screen.minY + 8,
                           width: size.width, height: size.height)
        switch spec.chrome {
        case .borderless:
            window = SceneWindow(contentRect: frame, styleMask: [.borderless], backing: .buffered, defer: false)
            window.contentView = host
            window.isOpaque = true
            window.backgroundColor = .black
            window.hasShadow = false
        case .titled:
            window = SceneWindow(
                contentRect: frame,
                styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
                backing: .buffered, defer: false)
            // A hosting controller as the window's content controller, as a
            // WindowGroup's window has, sized by the window rather than the
            // scene: the split view then takes the window's own layout.
            let controller = NSHostingController(rootView: spec.make())
            controller.sizingOptions = []
            controller.sceneBridgingOptions = [.toolbars]
            window.contentViewController = controller
            // As a SwiftUI WindowGroup's window: the title is not drawn over the
            // toolbar, and the content reaches under the title bar.
            window.titleVisibility = .hidden
            window.toolbarStyle = .unified
            window.setFrame(frame, display: false)
        }
        window.level = .floating
        window.orderFrontRegardless()  // never activates: see SceneWindow
        if spec.chrome == .titled {
            backdrop = BackdropWindow.below(windowNumber: window.windowNumber, frame: window.frame, level: window.level)
        }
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

    func snapshot(to path: String) async {
        do {
            try await capture(windowNumber: window.windowNumber, over: backdrop, to: path)
        } catch {
            FileHandle.standardError.write(Data("snapshot failed: \(error.localizedDescription)\n".utf8))
            exit(1)
        }
    }
}

func failure(_ code: Int, _ text: String) -> NSError {
    NSError(domain: "glass-reference", code: code, userInfo: [NSLocalizedDescriptionKey: text])
}

/// DECISION: ScreenCaptureKit's `SCScreenshotManager`. `CGWindowListCreateImage`
/// is gone from macOS 15's SDK, and `cacheDisplay` does not capture what the
/// window server composites (glass is drawn there). The price is the Screen
/// Recording permission for the terminal that runs this (README step 3); the
/// first run asks and then needs a restart.
///
/// Without `backdrop`, the window alone. With it, the window as the screen shows
/// it over the backdrop window and nothing else: a titled window's glass and
/// corners show what is behind it, and that must be the same for both apps, not
/// whatever the desktop has there. The window's frame is the picture.
@MainActor
func capture(windowNumber: Int, over backdrop: NSWindow?, to path: String) async throws {
    let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
    guard let target = content.windows.first(where: { $0.windowID == CGWindowID(windowNumber) }) else {
        throw failure(1, "the window is not on screen (is the screen locked?)")
    }
    let filter: SCContentFilter
    let config = SCStreamConfiguration()
    if let backdrop {
        guard let under = content.windows.first(where: { $0.windowID == CGWindowID(backdrop.windowNumber) }),
              let display = content.displays.first(where: { $0.frame.contains(target.frame) }) else {
            throw failure(1, "the window or its backdrop is not on one display")
        }
        filter = SCContentFilter(display: display, including: [under, target])
        config.sourceRect = target.frame.offsetBy(dx: -display.frame.minX, dy: -display.frame.minY)
    } else {
        filter = SCContentFilter(desktopIndependentWindow: target)
        config.ignoreShadowsSingleWindow = true
    }
    let scale = CGFloat(filter.pointPixelScale)
    config.width = Int((target.frame.width * scale).rounded())
    config.height = Int((target.frame.height * scale).rounded())
    config.showsCursor = false
    // sRGB, as Ljós writes it: a P3 picture would shift every ΔE.
    config.colorSpaceName = CGColorSpace.sRGB
    let image = try await SCScreenshotManager.captureImage(contentFilter: filter, configuration: config)
    let rep = NSBitmapImageRep(cgImage: image)
    guard let data = rep.representation(using: .png, properties: [:]) else {
        throw failure(2, "could not encode the PNG")
    }
    try data.write(to: URL(fileURLWithPath: path))
    print("wrote \(path) \(image.width)x\(image.height) (scale \(scale))")
}

/// The colour bars in a borderless window of their own, just below a scene's
/// window and of its frame: what a titled window's glass shows through.
/// It ignores the mouse, so a person looking at the scene is not hindered.
enum BackdropWindow {
    @MainActor
    static func below(windowNumber: Int, frame: NSRect, level: NSWindow.Level) -> NSWindow {
        let w = NSWindow(contentRect: frame, styleMask: [.borderless], backing: .buffered, defer: false)
        w.contentView = NSHostingView(rootView: BarsBackdrop().frame(width: frame.width, height: frame.height))
        w.isOpaque = true
        w.hasShadow = false
        w.ignoresMouseEvents = true
        w.isReleasedWhenClosed = false
        w.level = level
        w.order(.below, relativeTo: windowNumber)
        return w
    }
}

/// `--window-of PID`: the first ordinary window that program shows, taken over
/// the colour bars as a titled scene is. The program is not touched: it keeps
/// its own appearance and activation (run.sh loads ActiveLook into it).
@MainActor
final class CaptureDelegate: NSObject, NSApplicationDelegate {
    let pid: pid_t
    let path: String

    init(pid: pid_t, path: String) {
        self.pid = pid
        self.path = path
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        Task { @MainActor in
            do {
                let target = try await self.waitForWindow()
                // SCWindow frames are in the global display space, origin top
                // left; AppKit's origin is the bottom left of the first screen.
                let top = NSScreen.screens.first?.frame.height ?? 0
                let frame = NSRect(x: target.frame.minX, y: top - target.frame.maxY,
                                   width: target.frame.width, height: target.frame.height)
                let backdrop = BackdropWindow.below(windowNumber: Int(target.windowID), frame: frame,
                                                    level: NSWindow.Level(rawValue: target.windowLayer))
                // As long as a scene of the app's own settles (AppDelegate).
                try await Task.sleep(for: .seconds(2))
                try await capture(windowNumber: Int(target.windowID), over: backdrop, to: self.path)
                NSApp.terminate(nil)
            } catch {
                FileHandle.standardError.write(Data("snapshot failed: \(error.localizedDescription)\n".utf8))
                exit(1)
            }
        }
    }

    /// The program's first window on layer 0 with a size, within 20 seconds:
    /// `ljos run` opens its window once it has compiled the scene.
    func waitForWindow() async throws -> SCWindow {
        for _ in 0..<40 {
            let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
            if let w = content.windows.first(where: {
                $0.owningApplication?.processID == pid && $0.windowLayer == 0 && $0.frame.width > 64
            }) {
                return w
            }
            try await Task.sleep(for: .milliseconds(500))
        }
        throw failure(3, "process \(pid) showed no window in 20 seconds")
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
if let pid = options.windowOf {
    guard let path = options.snapshot else {
        FileHandle.standardError.write(Data("--window-of needs --snapshot FILE.png\n".utf8))
        exit(2)
    }
    MainActor.assumeIsolated {
        let app = NSApplication.shared
        let delegate = CaptureDelegate(pid: pid, path: path)
        app.delegate = delegate
        // No Dock icon and no menu: the app only puts the bars behind a window.
        app.setActivationPolicy(.accessory)
        app.run()
    }
    exit(0)
}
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
