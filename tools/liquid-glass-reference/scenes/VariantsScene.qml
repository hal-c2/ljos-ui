// Sources: docs/research/liquid-glass.md §5, §10; features/items/backdrop-effect.feature;
//   docs/DIALECT.md (the dialect). Mirrors Sources/GlassReference/Scenes.swift: the same
//   sizes and backdrops, so ljos render and glass-reference snapshots line up pixel for pixel.
import Ljos.Ui
import Ljos.Core

Item {
    width: 400; height: 300
    StripesBackdrop { anchors.fill: parent }
    Glass {
        id: regular
        x: 30; y: 30; width: 140; height: 100; radius: 24
        Text { x: 6; y: 6; text: "regular"; font.pixelSize: 10; color: regular.contentIsDark ? "#ffffff" : "#000000" }
    }
    Glass {
        id: clear
        look: "clear"; x: 230; y: 30; width: 140; height: 100; radius: 24
        Text { x: 6; y: 6; text: "clear"; font.pixelSize: 10; color: clear.contentIsDark ? "#ffffff" : "#000000" }
    }
    // DECISION: blue at alpha 0.35; Apple publishes no tint alpha (UNKNOWN, §10.5).
    Glass {
        id: tinted
        tintColor: rgba(10 / 255, 132 / 255, 1, 0.35); x: 30; y: 170; width: 140; height: 100; radius: 24
        Text { x: 6; y: 6; text: "tint blue"; font.pixelSize: 10; color: tinted.contentIsDark ? "#ffffff" : "#000000" }
    }
    // Resting state only: a picture cannot press it (§10.13 needs a person).
    Glass {
        id: interactive
        x: 230; y: 170; width: 140; height: 100; radius: 24
        Text { x: 6; y: 6; text: "interactive"; font.pixelSize: 10; color: interactive.contentIsDark ? "#ffffff" : "#000000" }
    }
}
