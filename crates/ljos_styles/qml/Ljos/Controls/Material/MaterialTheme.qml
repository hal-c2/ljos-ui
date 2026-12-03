// Ljós's dialect in Material 3 (docs/research/native-styles.md): the
// colour roles, shapes, sizes and state opacities every control of
// Ljos.Controls.Material draws with, as Theme.qml is for Ljos.Controls.
//
// Sources: m3.material.io/styles/color/roles and
// styles/color/system/how-the-system-works (a seed colour gives tonal
// palettes; each role is one tone of one palette, light and dark),
// styles/shape/corner-radius-scale, styles/elevation/tokens,
// foundations/interaction/states/state-layers,
// foundations/layout/understanding-layout/density, the components' specs
// pages; crates/ljos_styles/qml/QtQuick/Controls/Material/impl/README.md.
// A derivation of our own (CLEAN_ROOM.md).
//
// The seed is Ljos.Design's accent and the theme follows Ljos.Design's
// Colors, so the style is light or dark as the platform is and a
// theme.json reseeds it. Every role is a plain typed property: an app may
// set any one (`MaterialTheme.primary = "#6750a4"`), and setting `seed` or
// `dark` derives the rest again.
//
// DECISION: the tones are taken in CIELAB (L* is M3's tone; hue and chroma
// are Lab's), not in CAM16/HCT, which needs far more code for colours an
// eye tells apart only side by side. A palette's chroma is kept as close
// to its target as sRGB allows at each tone.
pragma Singleton
import QtQuick
import Ljos.Design

QtObject {
    id: theme

    property color seed: Colors.accent
    property bool dark: Colors.dark
    // Desktop density (m3 layout/density): every control 8 px shorter,
    // density -2. Off by default; a desktop app may set it.
    property bool dense: false

    // The seed's hue and chroma in Lab, and the palettes' chroma targets
    // (M3's tonal spot: a lively primary, a quiet secondary, a tertiary a
    // sixth of the way round, near-grey neutrals).
    readonly property var seedLab: toLab(seed)
    readonly property real hue: Math.atan2(seedLab[2], seedLab[1])
    readonly property real seedChroma: Math.sqrt(seedLab[1] * seedLab[1] + seedLab[2] * seedLab[2])
    readonly property real primaryChroma: Math.max(40, Math.min(seedChroma, 70))
    readonly property real secondaryChroma: 16
    readonly property real tertiaryChroma: 28
    readonly property real tertiaryHue: hue + Math.PI / 3
    readonly property real neutralChroma: 3
    readonly property real neutralVariantChroma: 7
    // M3's baseline error hue (#B3261E).
    readonly property real errorHue: 0.66
    readonly property real errorChroma: 60

    // Primary: filled buttons, selection, the active state.
    property color primary: tone(hue, primaryChroma, dark ? 80 : 40)
    property color onPrimary: tone(hue, primaryChroma, dark ? 20 : 100)
    property color primaryContainer: tone(hue, primaryChroma, dark ? 30 : 90)
    property color onPrimaryContainer: tone(hue, primaryChroma, dark ? 90 : 10)
    property color inversePrimary: tone(hue, primaryChroma, dark ? 40 : 80)
    // Secondary: tonal buttons, chips, the focus ring.
    property color secondary: tone(hue, secondaryChroma, dark ? 80 : 40)
    property color onSecondary: tone(hue, secondaryChroma, dark ? 20 : 100)
    property color secondaryContainer: tone(hue, secondaryChroma, dark ? 30 : 90)
    property color onSecondaryContainer: tone(hue, secondaryChroma, dark ? 90 : 10)
    // Tertiary: contrasting accents.
    property color tertiary: tone(tertiaryHue, tertiaryChroma, dark ? 80 : 40)
    property color onTertiary: tone(tertiaryHue, tertiaryChroma, dark ? 20 : 100)
    property color tertiaryContainer: tone(tertiaryHue, tertiaryChroma, dark ? 30 : 90)
    property color onTertiaryContainer: tone(tertiaryHue, tertiaryChroma, dark ? 90 : 10)
    // Error: destructive actions and invalid input.
    property color error: tone(errorHue, errorChroma, dark ? 80 : 40)
    property color onError: tone(errorHue, errorChroma, dark ? 20 : 100)
    property color errorContainer: tone(errorHue, errorChroma, dark ? 30 : 90)
    property color onErrorContainer: tone(errorHue, errorChroma, dark ? 90 : 10)

    // Surfaces, lowest to highest container.
    property color surface: tone(hue, neutralChroma, dark ? 6 : 98)
    property color surfaceDim: tone(hue, neutralChroma, dark ? 6 : 87)
    property color surfaceBright: tone(hue, neutralChroma, dark ? 24 : 98)
    property color surfaceContainerLowest: tone(hue, neutralChroma, dark ? 4 : 100)
    property color surfaceContainerLow: tone(hue, neutralChroma, dark ? 10 : 96)
    property color surfaceContainer: tone(hue, neutralChroma, dark ? 12 : 94)
    property color surfaceContainerHigh: tone(hue, neutralChroma, dark ? 17 : 92)
    property color surfaceContainerHighest: tone(hue, neutralChroma, dark ? 22 : 90)
    property color onSurface: tone(hue, neutralChroma, dark ? 90 : 10)
    property color onSurfaceVariant: tone(hue, neutralVariantChroma, dark ? 80 : 30)
    property color outline: tone(hue, neutralVariantChroma, dark ? 60 : 50)
    property color outlineVariant: tone(hue, neutralVariantChroma, dark ? 30 : 80)
    property color inverseSurface: tone(hue, neutralChroma, dark ? 90 : 20)
    property color inverseOnSurface: tone(hue, neutralChroma, dark ? 20 : 95)
    property color scrim: "#000000"
    property color shadow: "#000000"

    // State layers (foundations/interaction/states/state-layers).
    readonly property real hoverOpacity: 0.08
    readonly property real focusOpacity: 0.10
    readonly property real pressOpacity: 0.10
    readonly property real dragOpacity: 0.16
    readonly property real disabledContainerOpacity: 0.12
    readonly property real disabledContentOpacity: 0.38
    function stateOpacity(pressed: bool, dragged: bool, focused: bool, hovered: bool): real {
        return dragged ? dragOpacity : pressed ? pressOpacity
             : focused ? focusOpacity : hovered ? hoverOpacity : 0
    }

    // Shape scale (styles/shape/corner-radius-scale).
    property real shapeExtraSmall: 4
    property real shapeSmall: 8
    property real shapeMedium: 12
    property real shapeLarge: 16
    property real shapeExtraLarge: 28
    // Full: half the height, `full(h)`.
    function full(h: real): real { return h / 2 }

    // Elevation levels 0–5 in dp (styles/elevation/tokens).
    readonly property list<int> levels: [0, 1, 3, 6, 8, 12]

    // The focus indicator: 3 px in `secondary`, 2 px outside the shape.
    property real focusRingWidth: 3
    property real focusRingOffset: 2
    property color focusRing: secondary

    // Sizes (components' specs pages), less 8 px each when dense.
    readonly property int densityShift: dense ? -8 : 0
    property int touchTarget: 48 + densityShift
    property int buttonHeight: 40 + densityShift
    property int iconButtonSize: 40 + densityShift
    property int fieldHeight: 56 + densityShift
    property int listItemHeight: 56 + densityShift
    property int menuItemHeight: 48 + densityShift
    property int tabHeight: 48 + densityShift
    property int toolBarHeight: 64 + densityShift
    property int iconSize: 24
    property int iconSizeSmall: 18
    property int spacing: 8
    property int spacingSmall: 4
    property int spacingLarge: 16
    property int spacingExtraLarge: 24

    // Type scale (styles/typography/type-scale-tokens), pixel sizes and
    // weights; the font family is the platform's.
    property int bodyLarge: 16
    property int bodyMedium: 14
    property int bodySmall: 12
    property int labelLarge: 14
    property int labelMedium: 12
    property int labelSmall: 11
    property int titleLarge: 22
    property int titleMedium: 16
    property int titleSmall: 14
    property int headlineSmall: 24
    // The names every `<Name>Theme` and `Ljos.Controls`' Theme share, so
    // a file that reads `fontSize` reads the same role in each look: M3's
    // body medium and body small.
    property int fontSize: bodyMedium
    property int fontSizeSmall: bodySmall
    readonly property int weightRegular: 400
    readonly property int weightMedium: 500

    // `c` at opacity `a`.
    function alpha(c: color, a: real): color {
        return Qt.rgba(c.r, c.g, c.b, c.a * a)
    }

    // `overlay` at opacity `a` laid on the opaque `base`.
    function blend(base: color, overlay: color, a: real): color {
        return Qt.rgba(base.r + (overlay.r - base.r) * a,
                       base.g + (overlay.g - base.g) * a,
                       base.b + (overlay.b - base.b) * a,
                       base.a)
    }

    // sRGB <-> CIELAB (D65).
    function toLab(c: color): var {
        function lin(x) {
            return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4)
        }
        const r = lin(c.r)
        const g = lin(c.g)
        const b = lin(c.b)
        const x = (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047
        const y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b
        const z = (0.0193339 * r + 0.1191920 * g + 0.9503041 * b) / 1.08883
        function f(t) {
            return t > 216 / 24389 ? Math.cbrt(t) : (24389 / 27 * t + 16) / 116
        }
        const fx = f(x)
        const fy = f(y)
        const fz = f(z)
        return [116 * fy - 16, 500 * (fx - fy), 200 * (fy - fz)]
    }

    // The linear sRGB channels of a Lab colour, unclamped.
    function labToLinear(l: real, a: real, b: real): var {
        const fy = (l + 16) / 116
        const fx = fy + a / 500
        const fz = fy - b / 200
        function inv(t) {
            return t * t * t > 216 / 24389 ? t * t * t : (116 * t - 16) / (24389 / 27)
        }
        const x = inv(fx) * 0.95047
        const y = inv(fy)
        const z = inv(fz) * 1.08883
        return [3.2404542 * x - 1.5371385 * y - 0.4985314 * z,
                -0.9692660 * x + 1.8760108 * y + 0.0415560 * z,
                0.0556434 * x - 0.2040259 * y + 1.0572252 * z]
    }

    // The colour of tone `t` (L*, 0–100) at `hueAngle` (radians, Lab's),
    // with as much of `chroma` as sRGB holds at that tone.
    function tone(hueAngle: real, chroma: real, t: real): color {
        function inGamut(rgb) {
            return rgb[0] >= -0.0001 && rgb[0] <= 1.0001 && rgb[1] >= -0.0001
                && rgb[1] <= 1.0001 && rgb[2] >= -0.0001 && rgb[2] <= 1.0001
        }
        const ca = Math.cos(hueAngle)
        const sa = Math.sin(hueAngle)
        let lo = 0
        let hi = chroma
        let rgb = labToLinear(t, ca * hi, sa * hi)
        if (!inGamut(rgb)) {
            for (let i = 0; i < 14; i++) {
                const mid = (lo + hi) / 2
                if (inGamut(labToLinear(t, ca * mid, sa * mid)))
                    lo = mid
                else
                    hi = mid
            }
            rgb = labToLinear(t, ca * lo, sa * lo)
        }
        function enc(x) {
            const v = Math.max(0, Math.min(1, x))
            const s = v <= 0.0031308 ? 12.92 * v : 1.055 * Math.pow(v, 1 / 2.4) - 0.055
            return Math.round(s * 255) / 255
        }
        return Qt.rgba(enc(rgb[0]), enc(rgb[1]), enc(rgb[2]), 1)
    }
}
