// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md): WinUI 3's colour tokens,
// light and dark, and its sizes, durations and curves, a drawing of our
// own. Sources:
//   https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html (the style
//     follows the palette and the system's light or dark theme)
//   https://learn.microsoft.com/windows/apps/design/style/color (the
//     theme resources: TextFillColor…, ControlFillColor…,
//     ControlStrokeColor…, AccentFillColor…, the accent's shades)
//   https://learn.microsoft.com/windows/apps/design/style/rounded-corner
//     (4 px for controls, 8 px for overlays)
//   https://learn.microsoft.com/windows/apps/design/style/typography
//   https://learn.microsoft.com/windows/apps/design/motion/timing-and-easing
//   https://fluent2.design/color, https://fluent2.design/motion
// Nothing here is read from Qt's FluentWinUI3 files or WinUI's XAML.
//
// `of(palette)` gives every token for a control's palette: dark where the
// palette's window is, the accent from `palette.accent`, the text from
// `palette.windowText`, so a palette an application sets restyles the
// controls as the Qt documentation says. Ljos.Controls.Fluent's
// FluentTheme is `make()` over Ljos.Design's colours under the same names,
// so the parts in this module draw either.
pragma Singleton
import QtQuick

QtObject {
    id: tokens

    // The user asked for less motion: what moves is put where it goes at
    // once; colours still fade (Ljos.Design's Motion asks the same).
    readonly property bool reducedMotion: Qt.styleHints.accessibility !== undefined
                                          && Qt.styleHints.accessibility.motionPreference === 1

    // WinUI's light and dark theme resources, by name without "Color",
    // as #AARRGGBB.
    readonly property var light: ({
        textPrimary: "#e4000000",
        textSecondary: "#9e000000",
        textTertiary: "#72000000",
        textDisabled: "#5c000000",
        textOnAccentSecondary: "#b3ffffff",
        textOnAccentDisabled: "#ffffffff",
        controlFill: "#b3ffffff",
        controlFillSecondary: "#80f9f9f9",
        controlFillTertiary: "#4df9f9f9",
        controlFillDisabled: "#4df9f9f9",
        controlFillTransparent: "#00ffffff",
        controlFillInputActive: "#ffffffff",
        controlStrongFill: "#72000000",
        controlStrongFillDisabled: "#51000000",
        controlSolidFill: "#ffffffff",
        controlAltFillSecondary: "#06000000",
        controlAltFillTertiary: "#0f000000",
        controlAltFillQuarternary: "#18000000",
        controlAltFillDisabled: "#00ffffff",
        subtleFillSecondary: "#09000000",
        subtleFillTertiary: "#06000000",
        subtleFillDisabled: "#00ffffff",
        controlStroke: "#0f000000",
        controlStrokeSecondary: "#29000000",
        controlStrokeOnAccentDefault: "#14ffffff",
        controlStrokeOnAccentSecondary: "#66000000",
        controlStrongStroke: "#72000000",
        controlStrongStrokeDisabled: "#37000000",
        accentDisabled: "#37000000",
        cardBackground: "#b3ffffff",
        cardBackgroundSecondary: "#80f6f6f6",
        cardStroke: "#0f000000",
        dividerStroke: "#0f000000",
        surfaceStrokeFlyout: "#0f000000",
        layerFill: "#80ffffff",
        solidBase: "#fff3f3f3",
        solidSecondary: "#ffeeeeee",
        solidTertiary: "#fff9f9f9",
        solidQuarternary: "#ffffffff",
        // The solid colour Acrylic settles on: AcrylicBackdrop's
        // fallback, and what a popup is under reduced transparency.
        flyoutFill: "#fffcfcfc",
        // Acrylic's tint layer over the blurred backdrop (acrylic page:
        // a tint colour at a tint opacity). DECISION: Microsoft's tint
        // opacity for in-app Acrylic is 0.85 in the light theme and 0.96
        // in the dark one, on the flyout's own colour, so it reads as
        // today's solid with a little of what lies beneath coming through.
        acrylicFill: "#d9fcfcfc",
        smokeFill: "#4d000000",
        focusOuter: "#e4000000",
        focusInner: "#b3ffffff",
        critical: "#ffc42b1c",
        criticalBackground: "#fffde7e9",
        success: "#ff0f7b0f",
        caution: "#ff9d5d00",
        shadow: "#24000000"
    })
    readonly property var dark: ({
        textPrimary: "#ffffffff",
        textSecondary: "#c5ffffff",
        textTertiary: "#87ffffff",
        textDisabled: "#5dffffff",
        textOnAccentSecondary: "#80000000",
        textOnAccentDisabled: "#87ffffff",
        controlFill: "#0fffffff",
        controlFillSecondary: "#15ffffff",
        controlFillTertiary: "#08ffffff",
        controlFillDisabled: "#0bffffff",
        controlFillTransparent: "#00ffffff",
        controlFillInputActive: "#b31e1e1e",
        controlStrongFill: "#8bffffff",
        controlStrongFillDisabled: "#3fffffff",
        controlSolidFill: "#ff454545",
        controlAltFillSecondary: "#19000000",
        controlAltFillTertiary: "#0bffffff",
        controlAltFillQuarternary: "#12ffffff",
        controlAltFillDisabled: "#00ffffff",
        subtleFillSecondary: "#0fffffff",
        subtleFillTertiary: "#0affffff",
        subtleFillDisabled: "#00ffffff",
        controlStroke: "#12ffffff",
        controlStrokeSecondary: "#18ffffff",
        controlStrokeOnAccentDefault: "#14ffffff",
        controlStrokeOnAccentSecondary: "#23000000",
        controlStrongStroke: "#8bffffff",
        controlStrongStrokeDisabled: "#28ffffff",
        accentDisabled: "#28ffffff",
        cardBackground: "#0dffffff",
        cardBackgroundSecondary: "#08ffffff",
        cardStroke: "#19000000",
        dividerStroke: "#15ffffff",
        surfaceStrokeFlyout: "#33000000",
        layerFill: "#4c3a3a3a",
        solidBase: "#ff202020",
        solidSecondary: "#ff1c1c1c",
        solidTertiary: "#ff282828",
        solidQuarternary: "#ff2c2c2c",
        flyoutFill: "#ff2c2c2c",
        acrylicFill: "#f52c2c2c",
        smokeFill: "#4d000000",
        focusOuter: "#ffffffff",
        focusInner: "#b3000000",
        critical: "#ffff99a4",
        criticalBackground: "#ff442726",
        success: "#ff6ccb5f",
        caution: "#fffce100",
        shadow: "#42000000"
    })

    // Geometry (rounded-corner, and each control's page of the WinUI 3
    // design documentation).
    readonly property real controlCornerRadius: 4
    readonly property real overlayCornerRadius: 8
    readonly property int controlHeight: 32
    readonly property int iconSize: 16
    readonly property int checkSize: 20
    readonly property int switchWidth: 40
    readonly property int switchHeight: 20
    readonly property int knobSize: 12
    readonly property int knobHoverSize: 14
    // Held down, the knob stretches along the way it moves.
    readonly property int knobPressedWidth: 17
    readonly property int knobPressedHeight: 14
    readonly property int sliderTrack: 4
    readonly property int sliderThumb: 20
    readonly property int sliderInner: 12
    readonly property int sliderInnerHover: 14
    readonly property int sliderInnerPressed: 10
    readonly property int radioDot: 12
    readonly property int radioDotHover: 14
    readonly property int radioDotPressed: 10
    readonly property int progressTrack: 1
    readonly property int progressIndicator: 3
    readonly property int focusMargin: 3

    // The type ramp (typography): caption, body, body large, subtitle,
    // title, title large, display, in pixels.
    readonly property string fontFamily: "Segoe UI Variable"
    readonly property int captionSize: 12
    readonly property int bodySize: 14
    readonly property int bodyLargeSize: 18
    readonly property int subtitleSize: 20
    readonly property int titleSize: 28
    readonly property int titleLargeSize: 40
    readonly property int displaySize: 68

    // Durations in milliseconds and curves as easing.bezierCurve lists
    // (timing-and-easing): a brush changes in the faster one, a part moves
    // in the fast one, a panel in the normal one.
    readonly property int fasterDuration: 83
    readonly property int fastDuration: 167
    readonly property int normalDuration: 250
    readonly property int slowDuration: 333
    readonly property list<real> decelerate: [0, 0, 0, 1, 1, 1]
    readonly property list<real> pointToPoint: [0.55, 0.55, 0, 1, 1, 1]
    readonly property list<real> accelerate: [1, 0, 1, 1, 1, 1]

    // How long a part takes to move: none with reduced motion.
    function moveDuration(ms: int): int {
        return reducedMotion ? 0 : ms
    }

    // WCAG 2.2's relative luminance and contrast ratio.
    function luminance(c: color): real {
        function lin(x) {
            return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }
    function contrast(a: color, b: color): real {
        const la = luminance(a)
        const lb = luminance(b)
        return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05)
    }

    // `a` moved `t` of the way to `b`.
    function mix(a: color, b: color, t: real): color {
        return Qt.rgba(a.r + (b.r - a.r) * t, a.g + (b.g - a.g) * t, a.b + (b.b - a.b) * t, 1)
    }

    // A dark palette is one whose window is dark.
    function isDark(window: color): bool {
        return luminance(window) < 0.18
    }

    // The accent's fill for the theme: Windows draws the light theme's
    // accent fill in the accent's first darker shade and the dark theme's
    // in its second lighter one (color, "Accent color palette").
    // DECISION: those shades are the accent moved toward black or white,
    // as Windows derives them from the one accent the user picks.
    function accentFill(accent: color, darkTheme: bool): color {
        return darkTheme ? mix(accent, Qt.rgba(1, 1, 1, 1), 0.45)
                         : mix(accent, Qt.rgba(0, 0, 0, 1), 0.2)
    }

    // Every token, for a theme: `darkTheme`, an accent, the primary text
    // (null for Fluent's own), and high contrast, where the translucent
    // strokes and secondary texts become the text itself.
    function make(darkTheme: bool, accent: color, text: var, highContrast: bool): var {
        const base = darkTheme ? dark : light
        const t = Object.assign({}, base)
        const fill = accentFill(accent, darkTheme)
        const white = Qt.rgba(1, 1, 1, 1)
        const black = Qt.rgba(0, 0, 0, 1)
        t.dark = darkTheme
        t.highContrast = highContrast
        t.accent = accent
        t.accentDefault = fill
        t.accentSecondary = Qt.alpha(fill, 0.9)
        t.accentTertiary = Qt.alpha(fill, 0.8)
        // White on the accent in the light theme, black in the dark one, as
        // Fluent has it, unless an accent of the application's own reads
        // better in the other.
        t.textOnAccentPrimary = contrast(white, fill) >= contrast(black, fill) ? white : black
        t.accentTextPrimary = darkTheme ? mix(accent, white, 0.6) : mix(accent, black, 0.35)
        if (text)
            t.textPrimary = text
        if (highContrast) {
            const ink = text ? text : (darkTheme ? white : black)
            t.textSecondary = ink
            t.textTertiary = ink
            t.controlStroke = ink
            t.controlStrokeSecondary = ink
            t.controlStrongStroke = ink
            t.cardStroke = ink
            t.dividerStroke = ink
            t.surfaceStrokeFlyout = ink
            t.focusOuter = ink
        }
        for (const k of ["controlCornerRadius", "overlayCornerRadius", "controlHeight", "iconSize",
                         "checkSize", "switchWidth", "switchHeight", "knobSize", "knobHoverSize",
                         "knobPressedWidth", "knobPressedHeight", "sliderTrack", "sliderThumb",
                         "sliderInner", "sliderInnerHover", "sliderInnerPressed", "radioDot",
                         "radioDotHover", "radioDotPressed", "progressTrack", "progressIndicator",
                         "focusMargin", "fontFamily", "captionSize", "bodySize", "bodyLargeSize",
                         "subtitleSize", "titleSize", "titleLargeSize", "displaySize",
                         "fasterDuration", "fastDuration", "normalDuration", "slowDuration",
                         "decelerate", "pointToPoint", "accelerate", "reducedMotion"])
            t[k] = tokens[k]
        return t
    }

    // The tokens a control with this palette draws with. A part is created
    // before its control is set, so with no palette yet it draws the light
    // theme in Windows' default accent until the control arrives.
    function of(palette: var): var {
        if (!palette)
            return make(false, "#0078d4", null, false)
        return make(isDark(palette.window), palette.accent, palette.windowText, false)
    }
}
