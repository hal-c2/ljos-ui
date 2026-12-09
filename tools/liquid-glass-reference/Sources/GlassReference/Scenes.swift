// Sources:
//   https://developer.apple.com/documentation/swiftui/view/glasseffect(_:in:)
//   https://developer.apple.com/documentation/swiftui/glass
//   https://developer.apple.com/documentation/swiftui/glasseffectcontainer
//   https://developer.apple.com/documentation/swiftui/primitivebuttonstyle/glass
//   https://developer.apple.com/documentation/swiftui/primitivebuttonstyle/glassprominent
//   https://developer.apple.com/documentation/swiftui/view/controlsize(_:)
//   features/items/backdrop-effect.feature (the stripes and edge backdrops)
//   docs/research/liquid-glass.md §5 and §10 (what each scene measures)
// The scenes. The geometry here is the same as scenes.json and scenes/*.ljos:
// change one, change the three. Lengths are points (= Ljós's logical pixels).
// Each scene fills its window with its own opaque backdrop, because glass
// composites what is behind it, the desktop included.

import SwiftUI

/// The window a scene is drawn in. Most are borderless, so the picture is the
/// scene alone; `titled` is a real Mac window with its title bar, traffic
/// lights and toolbar, its content reaching under them, over the colour bars
/// of a window of the app's own behind it (main.swift, BackdropWindow).
enum SceneChrome { case borderless, titled }

struct SceneSpec {
    let name: String
    let size: CGSize
    let summary: String
    var chrome: SceneChrome = .borderless
    let make: () -> AnyView
}

let allScenes: [SceneSpec] = [
    SceneSpec(name: "stripes", size: CGSize(width: 400, height: 300),
              summary: "4 px stripes under medium glass: blur sigma (§10.1)",
              make: { AnyView(StripesScene()) }),
    SceneSpec(name: "edge", size: CGSize(width: 400, height: 300),
              summary: "white band ending 4 px before the glass: lensing reach, dispersion (§10.2, §10.3)",
              make: { AnyView(EdgeScene()) }),
    SceneSpec(name: "ramp", size: CGSize(width: 400, height: 300),
              summary: "grey ramp under small glass with labels: fill, brightness, the light/dark flip (§10.5-7)",
              make: { AnyView(RampScene()) }),
    SceneSpec(name: "colors", size: CGSize(width: 400, height: 300),
              summary: "mid-saturation colour bars under glass: saturation boost (§10.6)",
              make: { AnyView(ColorsScene()) }),
    SceneSpec(name: "container", size: CGSize(width: 400, height: 300),
              summary: "GlassEffectContainer spacing 20 and 4, capsules 10 px apart: the bridge (§10.9)",
              make: { AnyView(ContainerScene()) }),
    SceneSpec(name: "sizes", size: CGSize(width: 640, height: 300),
              summary: "small, medium, large glass side by side: the tier table, shadows (§5, §10.1, §10.8)",
              make: { AnyView(SizesScene()) }),
    SceneSpec(name: "variants", size: CGSize(width: 400, height: 300),
              summary: ".regular, .clear, .tint(.blue), .interactive() (§10.5, §10.13)",
              make: { AnyView(VariantsScene()) }),
    SceneSpec(name: "controls", size: CGSize(width: 480, height: 360),
              summary: "the stock controls Apple draws",
              make: { AnyView(ControlsScene()) }),
    SceneSpec(name: "hues", size: CGSize(width: 960, height: 720),
              summary: "24 hues at two values, each under its own 72-point glass: the material's hue term",
              make: { AnyView(HuesScene()) }),
    SceneSpec(name: "heights", size: CGSize(width: 400, height: 200),
              summary: "glass buttons at every control size; prints their sizes (§10.12)",
              make: { AnyView(HeightsScene()) }),
    SceneSpec(name: "sidebar", size: CGSize(width: 720, height: 440),
              summary: "a NavigationSplitView in a titled window over the colour bars: sidebar width, toolbar band, traffic lights, tint, hairline",
              chrome: .titled,
              make: { AnyView(SidebarScene()) }),
]

// MARK: backdrops

/// White where x % 8 < 4 on black: the same pattern as the feature's Repeater.
struct StripesBackdrop: View {
    var body: some View {
        Canvas { ctx, size in
            ctx.fill(Path(CGRect(origin: .zero, size: size)), with: .color(.black))
            var x: CGFloat = 0
            while x < size.width {
                ctx.fill(Path(CGRect(x: x, y: 0, width: 4, height: size.height)), with: .color(.white))
                x += 8
            }
        }
    }
}

/// White up to x = 96, black after: 4 px before the glass (which starts at 100).
struct EdgeBackdrop: View {
    var body: some View {
        Canvas { ctx, size in
            ctx.fill(Path(CGRect(origin: .zero, size: size)), with: .color(.black))
            ctx.fill(Path(CGRect(x: 0, y: 0, width: 96, height: size.height)), with: .color(.white))
        }
    }
}

/// Column x is grey round(x * 255 / 399), 1 point wide, over a 400-point window.
struct RampBackdrop: View {
    var body: some View {
        Canvas { ctx, size in
            for x in 0..<400 {
                let g = (Double(x) * 255 / 399).rounded() / 255
                ctx.fill(Path(CGRect(x: CGFloat(x), y: 0, width: 1, height: size.height)),
                         with: .color(Color(.sRGB, red: g, green: g, blue: g, opacity: 1)))
            }
        }
    }
}

let barColors: [String] = ["cc6666", "cc9966", "cccc66", "66cc66", "66cccc", "6666cc", "9966cc", "cc66cc"]

func hexColor(_ hex: String) -> Color {
    let v = Int(hex, radix: 16) ?? 0
    return Color(.sRGB, red: Double((v >> 16) & 255) / 255, green: Double((v >> 8) & 255) / 255,
                 blue: Double(v & 255) / 255, opacity: 1)
}

/// Eight bars, each a mid-saturation colour (HSV s 0.5, v 0.8): pure primaries
/// have no saturation left to boost.
struct BarsBackdrop: View {
    var body: some View {
        GeometryReader { geo in
            HStack(spacing: 0) {
                ForEach(0..<barColors.count, id: \.self) { i in
                    hexColor(barColors[i]).frame(width: geo.size.width / CGFloat(barColors.count))
                }
            }
        }
    }
}

/// 48 patches, 120 points square, eight to a row: 24 hues (HSV s 0.5) at v 0.8,
/// then at v 0.5. Each is wide enough that the frost at its glass's middle sees
/// only the patch.
let hueColors: [String] = ["cc6666", "cc8066", "cc9966", "ccb366", "cccc66", "b3cc66", "99cc66", "80cc66", "66cc66", "66cc80", "66cc99", "66ccb3", "66cccc", "66b3cc", "6699cc", "6680cc", "6666cc", "8066cc", "9966cc", "b366cc", "cc66cc", "cc66b3", "cc6699", "cc6680", "804040", "805040", "806040", "807040", "808040", "708040", "608040", "508040", "408040", "408050", "408060", "408070", "408080", "407080", "406080", "405080", "404080", "504080", "604080", "704080", "804080", "804070", "804060", "804050"]

struct HuesBackdrop: View {
    var body: some View {
        ZStack(alignment: .topLeading) {
            ForEach(0..<hueColors.count, id: \.self) { i in
                hexColor(hueColors[i]).at(CGFloat(120 * (i % 8)), CGFloat(120 * (i / 8)), 120, 120)
            }
        }
        // Offsets take no room, so without this the stack is one patch big
        // and the scene centres it.
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    }
}

// MARK: helpers

extension View {
    /// Places a view at x, y of the window; use inside a top-leading ZStack.
    func at(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat) -> some View {
        frame(width: w, height: h).offset(x: x, y: y)
    }
}

/// A rounded rectangle of glass at x, y. A radius of half the short side is a
/// capsule, as Apple draws one.
func glassBox<Content: View>(_ glass: Glass, x: CGFloat, y: CGFloat, w: CGFloat, h: CGFloat, radius: CGFloat,
                             @ViewBuilder content: () -> Content) -> some View {
    let shape: AnyShape = radius * 2 >= min(w, h) ? AnyShape(Capsule()) : AnyShape(RoundedRectangle(cornerRadius: radius))
    return content()
        .frame(width: w, height: h)
        .glassEffect(glass, in: shape)
        .offset(x: x, y: y)
}

/// The same with nothing on the glass.
func glassBox(_ glass: Glass, x: CGFloat, y: CGFloat, w: CGFloat, h: CGFloat, radius: CGFloat) -> some View {
    glassBox(glass, x: x, y: y, w: w, h: h, radius: radius) { Color.clear }
}

func sceneRoot<Backdrop: View, Body: View>(_ backdrop: Backdrop, @ViewBuilder _ body: () -> Body) -> some View {
    ZStack(alignment: .topLeading) {
        backdrop
        body()
    }
}

// MARK: scenes

struct StripesScene: View {
    var body: some View {
        sceneRoot(StripesBackdrop()) {
            glassBox(.regular, x: 100, y: 75, w: 200, h: 150, radius: 28)
        }
    }
}

struct EdgeScene: View {
    var body: some View {
        sceneRoot(EdgeBackdrop()) {
            glassBox(.regular, x: 100, y: 75, w: 200, h: 150, radius: 28)
        }
    }
}

struct RampScene: View {
    func label() -> some View {
        // .primary is what flips: the glass tells the text what lies beneath.
        Text("A").font(.system(size: 13, weight: .semibold)).foregroundStyle(.primary)
    }
    var body: some View {
        sceneRoot(RampBackdrop()) {
            ForEach(0..<12, id: \.self) { i in
                glassBox(.regular, x: CGFloat(8 + 32 * i), y: 110, w: 30, h: 22, radius: 11) { label() }
            }
            ForEach(0..<11, id: \.self) { i in
                glassBox(.regular, x: CGFloat(24 + 32 * i), y: 170, w: 30, h: 22, radius: 11) { label() }
            }
        }
    }
}

struct ColorsScene: View {
    var body: some View {
        sceneRoot(BarsBackdrop()) {
            glassBox(.regular, x: 100, y: 75, w: 200, h: 150, radius: 28)
        }
    }
}

struct HuesScene: View {
    var body: some View {
        sceneRoot(HuesBackdrop()) {
            ForEach(0..<hueColors.count, id: \.self) { i in
                glassBox(.regular, x: CGFloat(120 * (i % 8) + 24), y: CGFloat(120 * (i / 8) + 24), w: 72, h: 72, radius: 20)
            }
        }
    }
}

struct ContainerScene: View {
    func pair(spacing: CGFloat, y: CGFloat) -> some View {
        GlassEffectContainer(spacing: spacing) {
            HStack(spacing: 10) {
                Color.clear.frame(width: 100, height: 44).glassEffect(.regular, in: .capsule)
                Color.clear.frame(width: 100, height: 44).glassEffect(.regular, in: .capsule)
            }
        }
        .at(95, y, 210, 44)
    }
    var body: some View {
        sceneRoot(StripesBackdrop()) {
            pair(spacing: 20, y: 60)
            pair(spacing: 4, y: 180)
        }
    }
}

struct SizesScene: View {
    // DECISION: the three tiers are drawn as empty shapes of the sizes the
    // controls have (mini button, toolbar group, sheet-sized panel), so the
    // central stripes are clean to measure. Real controls are in `controls`.
    var body: some View {
        sceneRoot(StripesBackdrop()) {
            glassBox(.regular, x: 40, y: 138, w: 64, h: 24, radius: 8)
            glassBox(.regular, x: 184, y: 128, w: 168, h: 44, radius: 22)
            glassBox(.regular, x: 432, y: 60, w: 160, h: 180, radius: 26)
        }
    }
}

struct VariantsScene: View {
    func tag(_ s: String) -> some View {
        Text(s).font(.system(size: 10)).foregroundStyle(.primary).padding(6)
            .frame(width: 140, height: 100, alignment: .topLeading)
    }
    var body: some View {
        sceneRoot(StripesBackdrop()) {
            glassBox(.regular, x: 30, y: 30, w: 140, h: 100, radius: 24) { tag("regular") }
            glassBox(.clear, x: 230, y: 30, w: 140, h: 100, radius: 24) { tag("clear") }
            glassBox(.regular.tint(.blue), x: 30, y: 170, w: 140, h: 100, radius: 24) { tag("tint blue") }
            // .interactive() reacts to a press (it scales, glows and follows the
            // pointer): a picture shows only its resting state, which is what
            // diff.py compares. Press it by hand to look at the rest (§10.13).
            glassBox(.regular.interactive(), x: 230, y: 170, w: 140, h: 100, radius: 24) { tag("interactive") }
        }
    }
}

struct ControlsScene: View {
    var body: some View {
        sceneRoot(BarsBackdrop()) {
            Button("Glass") {}.buttonStyle(.glass).offset(x: 30, y: 30)
            Button("Prominent") {}.buttonStyle(.glassProminent).offset(x: 130, y: 30)
            // A pop-up button, as Ljós's scene has a ComboBox: the current
            // item, "Menu", with up and down chevrons, and the same three items.
            Picker("", selection: .constant(0)) {
                Text("Menu").tag(0)
                Text("One").tag(1)
                Text("Two").tag(2)
            }
            .pickerStyle(.menu).labelsHidden().offset(x: 260, y: 30)
            Toggle("Toggle", isOn: .constant(true)).toggleStyle(.switch).offset(x: 30, y: 90)
            Slider(value: .constant(0.4)).frame(width: 220).offset(x: 30, y: 140)
            Picker("", selection: .constant(1)) {
                Text("One").tag(0)
                Text("Two").tag(1)
                Text("Three").tag(2)
            }
            .pickerStyle(.segmented).labelsHidden().frame(width: 260).offset(x: 30, y: 190)
            // DECISION: a toolbar of glass buttons in a container, not an NSToolbar:
            // the scene's window has no title bar for Ljós to match.
            GlassEffectContainer(spacing: 8) {
                HStack(spacing: 8) {
                    Button("Back") {}.buttonStyle(.glass)
                    Button("Forward") {}.buttonStyle(.glass)
                    Button("Share") {}.buttonStyle(.glass)
                }
            }
            .offset(x: 30, y: 260)
        }
    }
}

struct HeightsScene: View {
    func size(_ name: String, _ control: ControlSize) -> some View {
        Button("Aa") {}
            .buttonStyle(.glass)
            .controlSize(control)
            .onGeometryChange(for: CGSize.self, of: { $0.size }) { s in
                // One line a script can grep; Ljós's HeightsScene logs the same shape.
                print("SIZE button.glass controlSize=\(name) \(s.width) \(s.height)")
            }
    }
    var body: some View {
        sceneRoot(BarsBackdrop()) {
            HStack(alignment: .center, spacing: 12) {
                size("mini", .mini)
                size("small", .small)
                size("regular", .regular)
                size("large", .large)
                size("extraLarge", .extraLarge)
            }
            .offset(x: 20, y: 80)
        }
    }
}

// MARK: sidebar

/// The rows both sidebars list; the same five in scenes/SidebarScene.qml.
let sidebarRows = ["Inbox", "Drafts", "Sent", "Archive", "Trash"]

/// A Mac app's split view as SwiftUI gives it: a sidebar list, the sidebar
/// toggle it puts in the toolbar, and a detail column. Nothing is selected,
/// so no accent lands on the sidebar's tint. The window behind it
/// (BackdropWindow) is the colour bars: what shows through is measured.
struct SidebarScene: View {
    var body: some View {
        NavigationSplitView {
            List(sidebarRows, id: \.self) { row in
                Label(row, systemImage: "folder")
            }
        } detail: {
            Text("Detail")
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        }
    }
}
