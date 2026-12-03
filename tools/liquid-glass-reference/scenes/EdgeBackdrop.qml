// Sources: docs/research/liquid-glass.md §5, §10; features/items/backdrop-effect.feature;
//   docs/DIALECT.md (the dialect). Mirrors Sources/GlassReference/Scenes.swift: the same
//   sizes and backdrops, so ljos render and glass-reference snapshots line up pixel for pixel.
// White up to x = 96, black after: 4 px before the glass, which starts at 100.
import Ljos.Ui

Rectangle {
    color: "#000000"
    Rectangle { width: 96; height: parent.height; color: "#ffffff" }
}
