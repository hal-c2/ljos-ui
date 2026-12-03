// Sources: docs/research/liquid-glass.md §5, §10; features/items/backdrop-effect.feature;
//   docs/DIALECT.md (the dialect). Mirrors Sources/GlassReference/Scenes.swift: the same
//   sizes and backdrops, so ljos render and glass-reference snapshots line up pixel for pixel.
import Ljos.Ui

Item {
    width: 400; height: 300
    StripesBackdrop { anchors.fill: parent }
    Glass {
        x: 30; y: 30; width: 140; height: 100; radius: 24
        Text { x: 6; y: 6; text: "regular"; font.pixelSize: 10; color: parent.contentIsDark ? "#ffffff" : "#000000" }
    }
    Glass {
        look: "clear"; x: 230; y: 30; width: 140; height: 100; radius: 24
        Text { x: 6; y: 6; text: "clear"; font.pixelSize: 10; color: parent.contentIsDark ? "#ffffff" : "#000000" }
    }
    // DECISION: blue at alpha 0.35; Apple publishes no tint alpha (UNKNOWN, §10.5).
    Glass {
        tintColor: "#590a84ff"; x: 30; y: 170; width: 140; height: 100; radius: 24
        Text { x: 6; y: 6; text: "tint blue"; font.pixelSize: 10; color: parent.contentIsDark ? "#ffffff" : "#000000" }
    }
    // Resting state only: a picture cannot press it (§10.13 needs a person).
    Glass {
        x: 230; y: 170; width: 140; height: 100; radius: 24
        Text { x: 6; y: 6; text: "interactive"; font.pixelSize: 10; color: parent.contentIsDark ? "#ffffff" : "#000000" }
    }
}
