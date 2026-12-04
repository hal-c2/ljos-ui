// Sources: docs/research/liquid-glass.md §5, §10; features/items/backdrop-effect.feature;
//   docs/DIALECT.md (the dialect). Mirrors Sources/GlassReference/Scenes.swift: the same
//   sizes and backdrops, so ljos render and glass-reference snapshots line up pixel for pixel.
// Eight bars of mid saturation (HSV s 0.5, v 0.8): pure primaries have no
// saturation left to boost. The list is the same as scenes.json's "bars".
import Ljos.Ui

Item {
    readonly property unknown colors: ["#cc6666", "#cc9966", "#cccc66", "#66cc66", "#66cccc", "#6666cc", "#9966cc", "#cc66cc"]
    Repeater {
        model: colors
        Rectangle {
            x: index * parent.width / 8; width: parent.width / 8; height: parent.height
            fill: modelData
        }
    }
}
