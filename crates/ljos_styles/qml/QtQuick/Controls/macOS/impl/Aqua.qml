// The macOS style of Ljós (CLEAN_ROOM.md): the measures and colour roles
// every control of QtQuick.Controls.macOS and Ljos.Controls.macOS draws
// with. Sources: https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its
// light and dark screenshots) and Apple's Human Interface Guidelines
// (developer.apple.com/design/human-interface-guidelines: "Color", "Dark
// Mode", "Buttons", "Toggles", "Sliders", "Steppers", "Pop-up buttons",
// "Text fields", "Progress indicators", "Segmented controls", "Scroll
// views", "Boxes", "Menus", "Focus and selection").
//
// DECISION: the look is the one the Qt docs' screenshots show, macOS 11
// (Big Sur) to 15: flat Aqua, rounded push buttons, the default button
// filled with the accent, no gradients, no Liquid Glass. Qt draws the
// style with the platform's own frameworks and so follows the running
// system; Ljós draws it in QML on every platform.
//
// A part draws with a `look`: an object with the role names below. The
// compat controls make one from their palette with `roles(palette)`, so
// a palette an app sets restyles them as in Qt; Ljos.Controls.macOS
// passes its MacOSTheme singleton, which has the same names.
//
// Measures are in points, which Ljós draws as logical pixels. The HIG
// names four control sizes (mini, small, regular, large), and macOS 26
// adds extra large; `metrics(size)` gives each its measures, and
// `glassMetrics(size)` the ones Liquid Glass changes. The controls use the
// regular one.
pragma Singleton
import QtQuick
import Ljos.Controls.LiquidGlass

QtObject {
    id: aqua

    // Control sizes, as AppKit names them.
    readonly property int mini: 0
    readonly property int small: 1
    readonly property int regular: 2
    readonly property int large: 3
    // SwiftUI's ControlSize.extraLarge (macOS 26).
    readonly property int extraLarge: 4

    // The system font's sizes: 13 for a control's text, 11 small, 9 mini
    // (HIG "Typography", macOS built-in text styles: body 13, callout 12,
    // subheadline/footnote 10–11).
    readonly property int fontSize: 13
    readonly property int fontSizeSmall: 11
    readonly property int fontSizeMini: 9

    // The ring the keyboard focus draws round a control's shape, outside
    // it (HIG "Focus and selection"): three points wide, in the accent,
    // half see-through so the control shows through it.
    readonly property real focusRingWidth: 3
    readonly property real focusRingAlpha: 0.5

    // One size's measures. Each control reads the ones it needs. A
    // slider's knob is `sliderKnob` along the track and `sliderKnobCross`
    // across it; a button with `capsule` is rounded to half its height.
    // `buttonMinWidth` is the narrowest a button is, `buttonLabelMinWidth`
    // the narrowest one with a label is (glassMetrics); a flat button's
    // minimum is wider than any short label.
    function metrics(size: int): var {
        switch (size) {
        case aqua.mini:
            return {
                buttonHeight: 15, buttonRadius: 4, buttonPadding: 6, buttonMinWidth: 40, buttonLabelMinWidth: 0,
                fieldHeight: 16, fieldRadius: 4,
                checkBox: 10, checkRadius: 2, radio: 10,
                switchWidth: 26, switchHeight: 15,
                sliderTrack: 3, sliderKnob: 12, sliderKnobCross: 12, tickLength: 3,
                stepperWidth: 9, stepperHeight: 15,
                progressTrack: 4, spinner: 10,
                capsule: false, segmentHeight: 15, fontSize: aqua.fontSizeMini, iconSize: 12
            }
        case aqua.small:
            return {
                buttonHeight: 17, buttonRadius: 5, buttonPadding: 8, buttonMinWidth: 48, buttonLabelMinWidth: 0,
                fieldHeight: 19, fieldRadius: 5,
                checkBox: 12, checkRadius: 3, radio: 12,
                switchWidth: 32, switchHeight: 18,
                sliderTrack: 4, sliderKnob: 15, sliderKnobCross: 15, tickLength: 4,
                stepperWidth: 11, stepperHeight: 19,
                progressTrack: 4, spinner: 16,
                capsule: false, segmentHeight: 18, fontSize: aqua.fontSizeSmall, iconSize: 14
            }
        // DECISION: extra large is large's flat measures; Apple names no flat
        // (pre-glass) extra-large control, and glassMetrics gives its own.
        case aqua.large:
        case aqua.extraLarge:
            return {
                buttonHeight: 28, buttonRadius: 7, buttonPadding: 14, buttonMinWidth: 80, buttonLabelMinWidth: 0,
                fieldHeight: 28, fieldRadius: 7,
                checkBox: 16, checkRadius: 4, radio: 16,
                switchWidth: 38, switchHeight: 22,
                sliderTrack: 5, sliderKnob: 24, sliderKnobCross: 24, tickLength: 6,
                stepperWidth: 15, stepperHeight: 26,
                progressTrack: 6, spinner: 32,
                capsule: false, segmentHeight: 28, fontSize: aqua.fontSize, iconSize: 20
            }
        default:
            return {
                buttonHeight: 21, buttonRadius: 6, buttonPadding: 12, buttonMinWidth: 64, buttonLabelMinWidth: 0,
                fieldHeight: 22, fieldRadius: 6,
                checkBox: 14, checkRadius: 3.5, radio: 14,
                switchWidth: 38, switchHeight: 22,
                sliderTrack: 4, sliderKnob: 20, sliderKnobCross: 20, tickLength: 5,
                stepperWidth: 13, stepperHeight: 22,
                progressTrack: 6, spinner: 32,
                capsule: false, segmentHeight: 22, fontSize: aqua.fontSize, iconSize: 16
            }
        }
    }

    // One size's measures while Liquid Glass is on (macOS 26): `metrics`
    // with what the glass controls change. Measured on macOS 27 from
    // SwiftUI's `.buttonStyle(.glass)` at each `.controlSize` and from its
    // Toggle, Slider and segmented Picker (PR #942's pictures, branch
    // shots/pr-942-mac, at 2x, halved to points). Each height is the
    // plate's, its edge included.
    //   - A button is 13, 20, 24, 28 and 36 high (mini to extra large),
    //     with 8, 10, 12, 14 and 18 of padding beside its text; large and
    //     extra large are capsules (the radius is half the height).
    //   - "Aa" measured 27.5, 34, 40, 44 and 52 wide. Ljós set it 26.3,
    //     32.5, 38.7, 42.7 and 50.7 (Mac round 7), yet "Glass",
    //     "Prominent", "Back", "Forward" and "Share" come within half a
    //     point of Apple's (round 6), so the padding stays. The gap is a
    //     short label's: Apple's "Aa" ink is half a point wider than
    //     Ljós's and sits as far from its plate (13 and 13.5 at regular),
    //     its box 1.5 wider than its ink where Ljós's is 0.7. DECISION
    //     (round 7): a button with a label is at least "Aa"'s width at its
    //     size (`buttonLabelMinWidth`); one without a label has no minimum
    //     beyond its height (`buttonMinWidth`). Rounding the text's
    //     advance up to a point would close a third of the gap and move
    //     Prominent a point past Apple's; more padding would move every
    //     word as far as "Aa".
    //   - The switch is 36 by 16, 44 by 20, 54 by 24 and 64 by 28, mini to
    //     large (the Mac's measures of SwiftUI's Toggle at each size).
    //     DECISION: extra large keeps large's, as no picture has a larger.
    //   - The regular slider's track is 6 thick and its knob a capsule 20
    //     along the track and 16 across it (`sliderKnobCross`); the other
    //     sizes keep the regular one's proportions (DECISION).
    //   - A segmented control is as high as a button.
    //   - A glass button draws its edge half a point outside its box
    //     (`buttonOutset`): a dark device pixel at 2x on every side of
    //     round 4's buttons, so the toolbar's boxes, 8 apart as its HStack
    //     spaces them, show 7 between their glass. The padding above is
    //     the text's distance from that edge; the box pads it `buttonOutset`
    //     less. DECISION: half a point at every size and scale, as only the
    //     regular size at 2x was measured; a segment draws no such edge.
    function glassMetrics(size: int): var {
        let own
        switch (size) {
        case aqua.mini:
            own = { buttonHeight: 13, buttonRadius: 3.5, buttonPadding: 8, buttonLabelMinWidth: 27.5,
                    switchWidth: 36, switchHeight: 16,
                    sliderTrack: 4, sliderKnob: 12, sliderKnobCross: 10 }
            break
        case aqua.small:
            own = { buttonHeight: 20, buttonRadius: 5, buttonPadding: 10, buttonLabelMinWidth: 34,
                    switchWidth: 44, switchHeight: 20,
                    sliderTrack: 5, sliderKnob: 15, sliderKnobCross: 12 }
            break
        case aqua.large:
            own = { buttonHeight: 28, buttonRadius: 14, buttonPadding: 14, buttonLabelMinWidth: 44,
                    switchWidth: 64, switchHeight: 28,
                    sliderTrack: 7, sliderKnob: 24, sliderKnobCross: 19 }
            break
        case aqua.extraLarge:
            own = { buttonHeight: 36, buttonRadius: 18, buttonPadding: 18, buttonLabelMinWidth: 52,
                    switchWidth: 64, switchHeight: 28,
                    sliderTrack: 7, sliderKnob: 24, sliderKnobCross: 19 }
            break
        default:
            own = { buttonHeight: 24, buttonRadius: 6, buttonPadding: 12, buttonLabelMinWidth: 40,
                    switchWidth: 54, switchHeight: 24,
                    sliderTrack: 6, sliderKnob: 20, sliderKnobCross: 16 }
        }
        own.buttonMinWidth = own.buttonHeight
        own.buttonOutset = 0.5
        own.segmentHeight = own.buttonHeight
        own.capsule = size >= aqua.large
        return Object.assign(metrics(size), own)
    }

    // Liquid Glass's opaque fills (macOS 26), measured on macOS 27 as
    // glassMetrics is: the knob of a switch or slider is white, a little
    // see-through in dark; a slider's groove is the label's colour at 10 %;
    // a segmented control's track and a pop-up button's plate at 8 % in
    // light and 7 % in dark. None of them is glass: Apple's pictures show
    // nothing blurred under them.
    function glassKnob(dark: bool): color {
        return dark ? Qt.rgba(1, 1, 1, 0.85) : Qt.rgba(1, 1, 1, 1)
    }
    function glassGroove(dark: bool): color {
        return dark ? Qt.rgba(1, 1, 1, 0.1) : Qt.rgba(0, 0, 0, 0.1)
    }
    function glassWell(dark: bool): color {
        return dark ? Qt.rgba(1, 1, 1, 0.07) : Qt.rgba(0, 0, 0, 0.08)
    }

    // Whether the system asks for reduced motion: then a part moves to
    // where it goes at once, and fades stay short (the same test as
    // Ljos.Design's Motion.reduced, which compat files do not import).
    readonly property bool reducedMotion: Qt.styleHints.accessibility !== undefined
                                          && Qt.styleHints.accessibility.motionPreference === 1
    // Durations, Ljos.Design's: a small part that moves often, a press,
    // a popup or menu coming in and going.
    readonly property int moveDuration: 100
    readonly property int pressDuration: 100
    readonly property int enterDuration: 150
    readonly property int exitDuration: 100

    // Spacing between controls, as the HIG lays a window out: eight
    // points between related controls, twenty at a window's edge.
    readonly property int spacing: 8
    readonly property int spacingSmall: 4
    readonly property int windowMargin: 20

    // Radii of what is not a control: a menu's panel, the highlight of
    // its row, a popover, a sheet or alert, a group box, a tooltip.
    readonly property real menuRadius: 6
    readonly property real menuItemRadius: 4
    readonly property real menuInset: 5
    readonly property int menuItemHeight: 22
    readonly property real popoverRadius: 10
    readonly property real sheetRadius: 10
    readonly property real boxRadius: 5
    readonly property real toolTipRadius: 4

    // Scroll bars (HIG "Scroll views"): an overlay scroller is a thin
    // knob over the content that shows while scrolling and widens under
    // the pointer; a legacy one keeps a track, always shown.
    readonly property real scrollerKnob: 7
    readonly property real scrollerKnobHover: 11
    readonly property real scrollerTrack: 15
    readonly property int scrollerFadeDelay: 1000
    readonly property int scrollerFade: 300

    // The system colours of the HIG's "Color" page, light then dark.
    readonly property color systemBlue: "#007aff"
    readonly property color systemBlueDark: "#0a84ff"
    readonly property color systemRed: "#ff3b30"
    readonly property color systemRedDark: "#ff453a"
    readonly property color systemGreen: "#28cd41"
    readonly property color systemGreenDark: "#32d74b"
    readonly property color systemOrange: "#ff9500"
    readonly property color systemOrangeDark: "#ff9f0a"
    readonly property color systemYellow: "#ffcc00"
    readonly property color systemYellowDark: "#ffd60a"
    readonly property color systemGray: "#8e8e93"
    readonly property color systemGrayDark: "#98989d"

    // `c` with its alpha multiplied by `a`.
    function alpha(c: color, a: real): color {
        return Qt.rgba(c.r, c.g, c.b, c.a * a)
    }

    // `a` moved `t` of the way to `b`, opaque.
    function mix(a: color, b: color, t: real): color {
        return Qt.rgba(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t,
                       a.a + (b.a - a.a) * t)
    }

    // `top` drawn over `under`, as one opaque colour.
    function over(top: color, under: color): color {
        const t = top.a
        return Qt.rgba(under.r + (top.r - under.r) * t, under.g + (top.g - under.g) * t,
                       under.b + (top.b - under.b) * t, 1)
    }

    function luminance(c: color): real {
        function lin(x) {
            return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }

    // White on a dark fill, black on a light one; on the accent, white
    // unless the accent is very light (a yellow, a graphite in dark).
    function on(c: color): color {
        return luminance(c) > 0.45 ? Qt.rgba(0, 0, 0, 0.85) : Qt.rgba(1, 1, 1, 1)
    }

    // A pressed fill: darker in light appearance, lighter in dark, as a
    // pressed push button is (HIG "Buttons").
    function pressed(c: color, dark: bool): color {
        return dark ? Qt.lighter(c, 1.18) : Qt.darker(c, 1.15)
    }

    // The roles drawn from a Qt palette. The names are AppKit's system
    // colours (HIG "Color", "Dark Mode"), so a compat control and a
    // Ljos.Controls.macOS one read the same names.
    function roles(palette: var): var {
        const dark = luminance(palette.window) < luminance(palette.windowText)
        const accent = palette.accent
        const label = palette.windowText
        return {
            dark: dark,
            highContrast: false,
            accent: accent,
            accentText: on(accent),
            accentPressed: pressed(accent, dark),
            label: alpha(label, 0.85),
            secondaryLabel: alpha(label, dark ? 0.55 : 0.5),
            tertiaryLabel: alpha(label, dark ? 0.25 : 0.26),
            quaternaryLabel: alpha(label, 0.1),
            text: palette.text,
            placeholderText: palette.placeholderText,
            link: palette.link,
            windowBackground: palette.window,
            underPageBackground: mix(palette.window, label, dark ? -0.04 : 0.04),
            controlBackground: palette.base,
            alternatingContentBackground: palette.alternateBase,
            control: palette.button,
            controlText: palette.buttonText,
            // A held plate takes the palette's `mid` in light appearance,
            // the shade Qt's palettes keep for a pressed button, so a
            // palette an app sets restyles it; in dark `mid` is darker than
            // the plate, and a held plate lightens.
            controlPressed: dark ? pressed(palette.button, dark) : palette.mid,
            disabledControlText: alpha(palette.buttonText, 0.25),
            separator: alpha(label, 0.1),
            grid: mix(palette.base, label, 0.1),
            bezelStroke: alpha(label, dark ? 0.0 : 0.14),
            bezelShadow: alpha(Qt.rgba(0, 0, 0, 1), dark ? 0.3 : 0.08),
            bezelHighlight: alpha(Qt.rgba(1, 1, 1, 1), dark ? 0.08 : 0.0),
            fieldStroke: alpha(label, dark ? 0.12 : 0.18),
            well: alpha(label, dark ? 0.1 : 0.06),
            knob: dark ? Qt.rgba(0.85, 0.85, 0.85, 1) : Qt.rgba(1, 1, 1, 1),
            selectedContentBackground: palette.highlight,
            unemphasizedSelectedContentBackground: mix(palette.window, label, dark ? 0.12 : 0.1),
            selectedText: palette.highlightedText,
            selectedTextBackground: alpha(palette.highlight, 0.35),
            keyboardFocusIndicator: alpha(accent, focusRingAlpha),
            menuBackground: alpha(mix(palette.window, Qt.rgba(dark ? 0 : 1, dark ? 0 : 1, dark ? 0 : 1, 1), 0.3), 0.96),
            menuStroke: alpha(label, dark ? 0.2 : 0.12),
            toolTipBackground: palette.toolTipBase,
            toolTipText: palette.toolTipText,
            scrollerKnob: alpha(label, 0.5),
            scrollerTrack: alpha(palette.base, 0.9),
            destructive: dark ? systemRedDark : systemRed,
            success: dark ? systemGreenDark : systemGreen,
            warning: dark ? systemOrangeDark : systemOrange,
            shadow: Qt.rgba(0, 0, 0, dark ? 0.5 : 0.2),
            // Liquid Glass (macOS 26, docs/research/liquid-glass.md): drawn
            // while the system has it and the user has not asked for less
            // transparency; off, every part draws its flat look above.
            // DECISION: the system's settings, not the palette's, since a
            // palette has no contrast or glass of its own.
            glass: LiquidGlass.on,
            glassLook: LiquidGlass.glassLook,
            glassContrast: LiquidGlass.highContrast,
            glassBorders: LiquidGlass.borders
        }
    }
}
