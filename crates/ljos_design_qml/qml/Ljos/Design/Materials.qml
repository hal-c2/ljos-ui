// Written by ljos_design (crates/ljos_design/src/module.rs); `ljos design export` writes it again.
pragma Singleton
import QtQuick

// Sources: Apple's Human Interface Guidelines, "Materials" and
// "Accessibility" (developer.apple.com/design/human-interface-guidelines);
// docs/research/liquid-glass.md §7.
//
// What the system asks of a translucent surface: be opaque, have an
// outline, be Liquid Glass and how it looks. Every member is the
// user's to choose, and false (or Clear) where the system says nothing.
QtObject {
    enum GlassLook { Clear, Tinted }

    // The user asked for less transparency: draw glass as a solid fill.
    readonly property bool reducedTransparency: Application.styleHints.accessibility !== undefined && Application.styleHints.accessibility.reducedTransparency === true
    // The user asked for shapes over colour or for button shapes: outline
    // what would else be told by its fill alone.
    readonly property bool borders: Application.styleHints.accessibility !== undefined && (Application.styleHints.accessibility.showBorders === true || Application.styleHints.accessibility.differentiateWithoutColor === true)
    // The system draws Liquid Glass: macOS 26 or iOS 26 and later.
    readonly property bool liquidGlass: Application.styleHints.liquidGlass === true
    // Where the Liquid Glass slider stands, from 0 (Clear) to 1 (Tinted).
    readonly property real glassTint: typeof Application.styleHints.glassTint === "number" ? Application.styleHints.glassTint : 0
    // Clear or Tinted, as Materials.Clear and Materials.Tinted: the end
    // of the slider nearer.
    readonly property int glassLook: Application.styleHints.glassLook === 1 ? 1 : 0
}
