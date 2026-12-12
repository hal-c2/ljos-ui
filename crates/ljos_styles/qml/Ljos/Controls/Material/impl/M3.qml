// What the Material style's files share (the style spec,
// QtQuick/Controls/Material/impl/README.md): Material 3's
// baseline neutral roles, its state layer opacities, its shape and
// elevation scales and its motion, as m3.material.io publishes them
// (styles/color/static/baseline, foundations/interaction/states,
// styles/shape/corner-radius-scale, styles/elevation/tokens,
// styles/motion/easing-and-duration). A drawing of our own
// (CLEAN_ROOM.md): nothing here comes from Qt's style.
//
// Functions take the theme as `dark` (compat: `control.Material.theme ===
// Material.Dark`), so one singleton serves every control whatever theme
// the attached property propagates to it.
pragma Singleton
import QtQuick

QtObject {
    id: m3

    // State layers: the ink over the container.
    readonly property real hoverOpacity: 0.08
    readonly property real focusOpacity: 0.10
    readonly property real pressOpacity: 0.10
    readonly property real dragOpacity: 0.16
    // A disabled control: its container and its content in onSurface.
    readonly property real disabledContainerOpacity: 0.12
    readonly property real disabledContentOpacity: 0.38

    // Durations, milliseconds (motion tokens short1–4, medium1–4).
    readonly property int short1: 50
    readonly property int short2: 100
    readonly property int short3: 150
    readonly property int short4: 200
    readonly property int medium1: 250
    readonly property int medium2: 300
    readonly property int medium3: 350
    readonly property int medium4: 400
    // Easing, as `easing.bezierCurve` lists for Easing.BezierSpline.
    readonly property list<real> standard: [0.2, 0, 0, 1, 1, 1]
    readonly property list<real> standardDecelerate: [0, 0, 0, 1, 1, 1]
    readonly property list<real> standardAccelerate: [0.3, 0, 1, 1, 1, 1]
    readonly property list<real> emphasizedDecelerate: [0.05, 0.7, 0.1, 1, 1, 1]
    readonly property list<real> emphasizedAccelerate: [0.3, 0, 0.8, 0.15, 1, 1]

    // Shape scale, pixels.
    readonly property int shapeNone: 0
    readonly property int shapeExtraSmall: 4
    readonly property int shapeSmall: 8
    readonly property int shapeMedium: 12
    readonly property int shapeLarge: 16
    readonly property int shapeExtraLarge: 28

    // Elevation levels 0–5, in dp (Material.elevation is in dp).
    readonly property list<int> levels: [0, 1, 3, 6, 8, 12]

    // Neutral roles of the baseline scheme.
    function surface(dark: bool): color { return dark ? "#1c1b1f" : "#fffbfe" }
    function surfaceDim(dark: bool): color { return dark ? "#141218" : "#ded8e1" }
    function surfaceBright(dark: bool): color { return dark ? "#3b383e" : "#fef7ff" }
    function surfaceContainerLowest(dark: bool): color { return dark ? "#0f0d13" : "#ffffff" }
    function surfaceContainerLow(dark: bool): color { return dark ? "#1d1b20" : "#f7f2fa" }
    function surfaceContainer(dark: bool): color { return dark ? "#211f26" : "#f3edf7" }
    function surfaceContainerHigh(dark: bool): color { return dark ? "#2b2930" : "#ece6f0" }
    function surfaceContainerHighest(dark: bool): color { return dark ? "#36343b" : "#e6e0e9" }
    function onSurface(dark: bool): color { return dark ? "#e6e0e9" : "#1d1b20" }
    function onSurfaceVariant(dark: bool): color { return dark ? "#cac4d0" : "#49454f" }
    function outline(dark: bool): color { return dark ? "#938f99" : "#79747e" }
    function outlineVariant(dark: bool): color { return dark ? "#49454f" : "#cac4d0" }
    function error(dark: bool): color { return dark ? "#f2b8b5" : "#b3261e" }
    function onError(dark: bool): color { return dark ? "#601410" : "#ffffff" }
    function errorContainer(dark: bool): color { return dark ? "#8c1d18" : "#f9dedc" }
    function onErrorContainer(dark: bool): color { return dark ? "#f9dedc" : "#410e0b" }
    function inverseSurface(dark: bool): color { return dark ? "#e6e0e9" : "#322f35" }
    function inverseOnSurface(dark: bool): color { return dark ? "#322f35" : "#f5eff7" }
    readonly property color scrim: "#000000"
    readonly property color shadow: "#000000"

    // Disabled: onSurface at 12 % for a container, 38 % for content.
    function disabledContainer(dark: bool): color {
        return alpha(onSurface(dark), disabledContainerOpacity)
    }
    function disabledContent(dark: bool): color {
        return alpha(onSurface(dark), disabledContentOpacity)
    }

    // `c` at opacity `a`.
    function alpha(c: color, a: real): color {
        return Qt.rgba(c.r, c.g, c.b, c.a * a)
    }

    // `overlay` at opacity `a` laid on the opaque `base`: a state layer
    // flattened into one colour, for a fill that cannot have a child.
    function blend(base: color, overlay: color, a: real): color {
        return Qt.rgba(base.r + (overlay.r - base.r) * a,
                       base.g + (overlay.g - base.g) * a,
                       base.b + (overlay.b - base.b) * a,
                       base.a)
    }

    // WCAG relative luminance, for `on`.
    function luminance(c: color): real {
        function lin(x) {
            return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }

    // The content colour on a fill of `c` (onPrimary for the accent): white
    // or black, whichever has more contrast.
    function on(c: color): color {
        const l = luminance(c)
        return (1.05 / (l + 0.05)) >= ((l + 0.05) / 0.05) ? "#ffffff" : "#000000"
    }

    // A container of `c` (primaryContainer, M3's tonal fill): `c` far
    // toward the surface, tone 90 in the light theme and 30 in the dark,
    // approximated by mixing (the dialect's MaterialTheme has the tones).
    function container(c: color, dark: bool): color {
        return dark ? blend(c, "#000000", 0.55) : blend(c, "#ffffff", 0.78)
    }
    function onContainer(c: color, dark: bool): color {
        return dark ? blend(c, "#ffffff", 0.75) : blend(c, "#000000", 0.7)
    }

    // A RoundedScale's radius at height `h`: the enum's value is the radius,
    // FullScale (255) is half the height.
    function radius(scale: int, h: real): real {
        return scale >= 255 ? h / 2 : Math.min(scale, h / 2)
    }

    // A control's radius: its roundedScale, or `fallback` (a scale) when
    // the scale is NotRounded (unset reads the same; the style spec,
    // QtQuick/Controls/Material/impl/README.md).
    function radiusOr(scale: int, fallback: int, h: real): real {
        return radius(scale > 0 ? scale : fallback, h)
    }

    // The state layer's opacity for these states, highest first.
    function stateOpacity(pressed: bool, dragged: bool, focused: bool, hovered: bool): real {
        return dragged ? dragOpacity
             : pressed ? pressOpacity
             : focused ? focusOpacity
             : hovered ? hoverOpacity
             : 0
    }
}
