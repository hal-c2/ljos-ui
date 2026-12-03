// Sources: docs/research/liquid-glass.md §5, §10; features/items/backdrop-effect.feature;
//   docs/DIALECT.md (the dialect). Mirrors Sources/GlassReference/Scenes.swift: the same
//   sizes and backdrops, so ljos render and glass-reference snapshots line up pixel for pixel.
// White where x % 8 < 4 on black, as the feature's Repeater draws it.
import Ljos.Ui

Rectangle {
    color: "#000000"
    Repeater {
        model: Math.ceil(parent.width / 8)
        Rectangle { x: index * 8; width: 4; height: parent.height; color: "#ffffff" }
    }
}
