// Sources: docs/research/liquid-glass.md §5, §10; features/items/backdrop-effect.feature;
//   docs/DIALECT.md (the dialect). Mirrors Sources/GlassReference/Scenes.swift: the same
//   sizes and backdrops, so ljos render and glass-reference snapshots line up pixel for pixel.
// The style's default Button, its size logged in the line shape the Swift app
// prints. UNSURE: Ljós has no controlSize yet, so this is one size; the
// others join when the style has them (docs/research/liquid-glass.md §5, §10.12).
import Ljos.Ui
import Ljos.Controls.macOS
import QtQml

Item {
    width: 400; height: 200
    BarsBackdrop { anchors.fill: parent }
    // `ljos render` has no system: the scene turns the style's glass on itself,
    // and run.sh's dark pass renders a copy with dark set to true.
    Component.onCompleted: {
        MacOSTheme.glass = true
        MacOSTheme.dark = false
    }

    Button {
        x: 20; y: 80; text: "Aa"
        Component.onCompleted: console.log("SIZE button.glass controlSize=regular " + width + " " + height)
    }
}
