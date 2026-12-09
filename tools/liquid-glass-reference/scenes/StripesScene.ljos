// Sources: docs/research/liquid-glass.md §5, §10; features/items/backdrop-effect.feature;
//   docs/DIALECT.md (the dialect). Mirrors Sources/GlassReference/Scenes.swift: the same
//   sizes and backdrops, so ljos render and glass-reference snapshots line up pixel for pixel.
import Ljos.Ui

Item {
    width: 400; height: 300
    StripesBackdrop { anchors.fill: parent }
    // A 200x150 shape is panel-sized: Apple blurs it as the large tier (sigma 6.4).
    Glass { tier: "large"; x: 100; y: 75; width: 200; height: 150; radius: 28 }
}
