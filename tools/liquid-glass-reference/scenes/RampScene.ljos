// Sources: docs/research/liquid-glass.md §5, §10; features/items/backdrop-effect.feature;
//   docs/DIALECT.md (the dialect). Mirrors Sources/GlassReference/Scenes.swift: the same
//   sizes and backdrops, so ljos render and glass-reference snapshots line up pixel for pixel.
import Ljos.Ui

Item {
    width: 400; height: 300
    RampBackdrop { anchors.fill: parent }
    // The label follows the appearance and never flips with what lies beneath:
    // Apple's macOS glass, measured on macOS 27, keeps dark labels in light mode
    // and light ones in dark over the whole ramp (§10.7), as the macOS style's
    // glass does (adaptsToContent: false).
    Repeater {
        model: 12
        Glass {
            id: cap
            tier: "small"; radius: 11
            x: 8 + 32 * index; y: 110; width: 30; height: 22
            Text {
                anchors.centerIn: parent; text: "A"; font.pixelSize: 13; font.weight: Font.DemiBold
                color: cap.dark ? "#ffffff" : "#000000"
            }
        }
    }
    Repeater {
        model: 11
        Glass {
            id: cap
            tier: "small"; radius: 11
            x: 24 + 32 * index; y: 170; width: 30; height: 22
            Text {
                anchors.centerIn: parent; text: "A"; font.pixelSize: 13; font.weight: Font.DemiBold
                color: cap.dark ? "#ffffff" : "#000000"
            }
        }
    }
}
