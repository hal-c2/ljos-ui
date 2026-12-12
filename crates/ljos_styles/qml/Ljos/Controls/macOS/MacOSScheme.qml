// Ljos.Controls.macOS's style settings (docs/DIALECT.md §4.16), the macOS
// look of Ljos.Controls: a typed singleton instead of Qt's attached
// properties, as Ljos.Controls' Theme is. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its light and dark
// screenshots) and Apple's Human Interface Guidelines
// (developer.apple.com/design/human-interface-guidelines: "Color", "Dark
// Mode", "Accessibility", "Typography", "Layout", "Buttons", "Menus").
//
// DECISION: the type is named MacOSTheme. The plan's `<Name>Theme` would
// be `macOSTheme`, which QML does not allow (a type starts with a capital).
//
// The roles have AppKit's system colour names, the same names the compat
// style's Aqua.roles(palette) gives, so the parts in
// QtQuick.Controls.macOS.impl draw either. Each is a plain property an app
// may set. Light or dark follows Ljos.Design's Colors (the platform's
// colour scheme), and the HIG's "Increase contrast" follows
// Colors.highContrast: edges and separators darken.
import QtQuick
import Ljos.Design
import QtQuick.Controls.macOS.impl

QtObject {
    id: theme

    property bool dark: Colors.dark
    property bool highContrast: Colors.highContrast

    // Liquid Glass (macOS 26; docs/research/liquid-glass.md): the controls
    // draw it while the system has it and the user has not asked for less
    // transparency, and their flat look otherwise. An app may set it either
    // way. `glassLook` is the user's Clear or Tinted (Materials.Clear,
    // Materials.Tinted); `glassBorders` the border that Show Borders and
    // Differentiate Without Color draw.
    property bool glass: Materials.liquidGlass && !Materials.reducedTransparency
    property int glassLook: Materials.glassLook
    readonly property bool glassContrast: highContrast
    readonly property bool glassBorders: Materials.borders

    // The accent is the one the user picked in the system's Appearance
    // settings (Qt.styleHints.accentColor, NSColor.controlAccentColor on
    // macOS), drawn for the scheme shown; while the system names none it is
    // macOS's default, system blue, so the style looks like macOS out of
    // the box. An app that wants its own sets it, and keeps it when the
    // user picks another (`MacOSTheme.accent = Colors.accent` gives
    // Ljos.Design's).
    // DECISION: Qt.styleHints, as Materials and the Liquid Glass style read
    // it: Ljos.Core has no `App.hints` yet (docs/DIALECT.md).
    property color accent: Qt.styleHints.accentColor !== undefined && Qt.styleHints.accentColor.valid
                           ? Qt.styleHints.accentColor
                           : (dark ? Aqua.systemBlueDark : Aqua.systemBlue)
    property color accentText: Aqua.on(accent)
    property color accentPressed: Aqua.pressed(accent, dark)

    // Text, by how much it says (HIG "Color": label, secondary, tertiary,
    // quaternary label colours): black or white, less opaque each step.
    property color label: dark ? Qt.rgba(1, 1, 1, 0.85) : Qt.rgba(0, 0, 0, 0.85)
    property color secondaryLabel: dark ? Qt.rgba(1, 1, 1, highContrast ? 0.7 : 0.55)
                                        : Qt.rgba(0, 0, 0, highContrast ? 0.7 : 0.5)
    property color tertiaryLabel: dark ? Qt.rgba(1, 1, 1, highContrast ? 0.4 : 0.25)
                                       : Qt.rgba(0, 0, 0, highContrast ? 0.4 : 0.26)
    property color quaternaryLabel: dark ? Qt.rgba(1, 1, 1, 0.1) : Qt.rgba(0, 0, 0, 0.1)
    // What is typed into a field, and its placeholder.
    property color text: dark ? "#ffffff" : "#000000"
    property color placeholderText: dark ? Qt.rgba(1, 1, 1, 0.25) : Qt.rgba(0, 0, 0, 0.25)
    property color link: dark ? "#419cff" : "#0068da"

    // Backgrounds: the window's, under a page (a sidebar, a well), a
    // field's or a list's, and every other row of a list.
    property color windowBackground: dark ? "#323232" : "#ececec"
    property color underPageBackground: dark ? "#282828" : "#e3e3e3"
    property color controlBackground: dark ? "#1e1e1e" : "#ffffff"
    property color alternatingContentBackground: dark ? "#262626" : "#f4f5f5"

    // A push button's plate and its text.
    property color control: dark ? "#656565" : "#ffffff"
    property color controlText: label
    property color controlPressed: Aqua.pressed(control, dark)
    property color disabledControlText: dark ? Qt.rgba(1, 1, 1, 0.25) : Qt.rgba(0, 0, 0, 0.25)

    // Lines: a separator, a table's grid, a button's hairline edge and
    // the shadow under it, the light along a dark plate's top, a field's
    // edge, a well (an unfilled track).
    property color separator: dark ? Qt.rgba(1, 1, 1, highContrast ? 0.3 : 0.1)
                                   : Qt.rgba(0, 0, 0, highContrast ? 0.3 : 0.1)
    property color grid: dark ? "#1a1a1a" : "#e6e6e6"
    property color bezelStroke: highContrast ? label : dark ? Qt.rgba(1, 1, 1, 0) : Qt.rgba(0, 0, 0, 0.14)
    property color bezelShadow: dark ? Qt.rgba(0, 0, 0, 0.3) : Qt.rgba(0, 0, 0, 0.08)
    property color bezelHighlight: dark ? Qt.rgba(1, 1, 1, 0.08) : Qt.rgba(1, 1, 1, 0)
    property color fieldStroke: highContrast ? label : dark ? Qt.rgba(1, 1, 1, 0.12) : Qt.rgba(0, 0, 0, 0.18)
    property color well: dark ? Qt.rgba(1, 1, 1, 0.1) : Qt.rgba(0, 0, 0, 0.06)
    property color knob: dark ? "#d9d9d9" : "#ffffff"

    // Selection (HIG "Focus and selection"): a selected row is the accent
    // while its view has the focus and grey while it has not; selected
    // text is shaded with the accent.
    property color selectedContentBackground: Aqua.mix(accent, Qt.rgba(0, 0, 0, 1), 0.1)
    property color unemphasizedSelectedContentBackground: dark ? "#464646" : "#dcdcdc"
    property color selectedText: "#ffffff"
    property color selectedTextBackground: Aqua.alpha(accent, 0.35)
    property color keyboardFocusIndicator: Aqua.alpha(accent, Aqua.focusRingAlpha)

    // A menu's material, nearly opaque since Ljós blurs nothing under it
    // (the HIG's "Reduce transparency" look), its edge, and a tooltip.
    property color menuBackground: dark ? Qt.rgba(0.17, 0.17, 0.17, 0.96) : Qt.rgba(0.96, 0.96, 0.96, 0.96)
    property color menuStroke: dark ? Qt.rgba(1, 1, 1, 0.2) : Qt.rgba(0, 0, 0, 0.12)
    property color toolTipBackground: dark ? "#2e2e2e" : "#f7f7f7"
    property color toolTipText: label

    property color scrollerKnob: dark ? Qt.rgba(1, 1, 1, 0.5) : Qt.rgba(0, 0, 0, 0.5)
    property color scrollerTrack: dark ? Qt.rgba(0.17, 0.17, 0.17, 0.9) : Qt.rgba(0.98, 0.98, 0.98, 0.9)

    // System colours for what a control says (HIG "Color").
    property color destructive: dark ? Aqua.systemRedDark : Aqua.systemRed
    property color destructiveText: "#ffffff"
    property color success: dark ? Aqua.systemGreenDark : Aqua.systemGreen
    property color warning: dark ? Aqua.systemOrangeDark : Aqua.systemOrange
    property color shadow: Qt.rgba(0, 0, 0, dark ? 0.5 : 0.2)

    // The control sizes by name, Aqua's, for a file that imports this
    // module alone: `controlSize: MacOSTheme.large`.
    readonly property int mini: Aqua.mini
    readonly property int small: Aqua.small
    readonly property int regular: Aqua.regular
    readonly property int large: Aqua.large
    readonly property int extraLarge: Aqua.extraLarge

    // Sizes. `controlSize` picks the HIG's mini, small, regular or large
    // measures for every control at once (Aqua.mini … Aqua.extraLarge); a
    // Button's own `controlSize` picks them for that button alone.
    // With Liquid Glass on, buttons, switches, sliders and segmented
    // controls take macOS 26's taller measures (Aqua.glassMetrics).
    property int controlSize: Aqua.regular
    readonly property var metrics: glass ? Aqua.glassMetrics(controlSize) : Aqua.metrics(controlSize)
    readonly property int controlHeight: metrics.buttonHeight
    readonly property int fieldHeight: metrics.fieldHeight
    readonly property real radius: metrics.buttonRadius
    property int fontSize: metrics.fontSize
    property int fontSizeSmall: Aqua.fontSizeSmall
    property int iconSize: metrics.iconSize
    readonly property int iconSizeSmall: 12
    readonly property int spacing: Aqua.spacing
    readonly property int spacingSmall: Aqua.spacingSmall
    readonly property real menuRadius: Aqua.menuRadius
    readonly property real menuItemRadius: Aqua.menuItemRadius
    readonly property real popoverRadius: Aqua.popoverRadius
    readonly property real boxRadius: Aqua.boxRadius
}
