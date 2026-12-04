// Sources: docs/research/liquid-glass.md §5, §10; features/items/backdrop-effect.feature;
//   docs/DIALECT.md (the dialect). Mirrors Sources/GlassReference/Scenes.swift: the same
//   sizes and backdrops, so ljos render and glass-reference snapshots line up pixel for pixel.
// The style's own controls, not the Glass wrapper: this is the scene that
// shows whether MacOSTheme draws what Apple draws. UNSURE: the control names
// below (TabBar for the segmented picker, ComboBox for the menu) are the
// Ljos.Controls.macOS names as the dialect doc lists them, not checked.
import Ljos.Ui
import Ljos.Controls.macOS
import Ljos.Layout
import QtQml

Item {
    width: 480; height: 360
    BarsBackdrop { anchors.fill: parent }
    // `ljos render` has no system: the scene turns the style's glass on itself,
    // and run.sh's dark pass renders a copy with dark set to true.
    Component.onCompleted: {
        MacOSTheme.glass = true
        MacOSTheme.dark = false
    }

    Button { x: 30; y: 30; text: "Glass" }
    Button { x: 130; y: 30; text: "Prominent"; primary: true }
    ComboBox { x: 260; y: 30; model: ["Menu", "One", "Two"] }
    Switch { x: 30; y: 90; text: "Toggle"; checked: true }
    Slider { x: 30; y: 140; width: 220; value: 0.4 }
    TabBar {
        x: 30; y: 190; width: 260
        currentIndex: 1
        TabButton { text: "One" }
        TabButton { text: "Two" }
        TabButton { text: "Three" }
    }
    ToolBar {
        x: 30; y: 260
        Row {
            spacing: 8
            ToolButton { text: "Back" }
            ToolButton { text: "Forward" }
            ToolButton { text: "Share" }
        }
    }
}
