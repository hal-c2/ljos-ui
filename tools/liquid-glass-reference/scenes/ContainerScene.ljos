// Sources: docs/research/liquid-glass.md §5, §10; features/items/backdrop-effect.feature;
//   docs/DIALECT.md (the dialect). Mirrors Sources/GlassReference/Scenes.swift: the same
//   sizes and backdrops, so ljos render and glass-reference snapshots line up pixel for pixel.
import Ljos.Ui

Item {
    width: 400; height: 300
    StripesBackdrop { anchors.fill: parent }
    BackdropGroup {
        spacing: 20
        Glass { tier: "medium"; x: 95; y: 60; width: 100; height: 44; radius: 22 }
        Glass { tier: "medium"; x: 205; y: 60; width: 100; height: 44; radius: 22 }
    }
    BackdropGroup {
        spacing: 4
        Glass { tier: "medium"; x: 95; y: 180; width: 100; height: 44; radius: 22 }
        Glass { tier: "medium"; x: 205; y: 180; width: 100; height: 44; radius: 22 }
    }
}
