// Sources: docs/research/liquid-glass.md §5, §10; features/items/backdrop-effect.feature;
//   docs/DIALECT.md (the dialect). Mirrors Sources/GlassReference/Scenes.swift: the same
//   sizes and backdrops, so ljos render and glass-reference snapshots line up pixel for pixel.
// Column x is grey round(x * 255 / 399), one pixel wide, over 400 pixels.
import Ljos.Ui
import Ljos.Core

Item {
    Repeater {
        model: 400
        Rectangle {
            readonly property real g: Math.round(index * 255 / 399) / 255
            x: index; width: 1; height: parent.height
            fill: rgba(g, g, g, 1)
        }
    }
}
