// Ljós's own style (docs/DIALECT.md §4.16): the roles every control of
// Ljos.Controls draws with, derived as crates/ljos_design/src/roles.rs
// derives them (a test holds the two to the same colours).
pragma Singleton
import QtQuick
import Ljos.Design

// Three colours give every other role. Until an app sets them they are
// Ljos.Design's, so the style is light or dark as the platform is and a
// theme.json restyles it. Each role is a plain property: an app may set
// any one of them, and setting `canvas`, `text` or `accent` derives the
// rest again.
QtObject {
    id: theme

    property color canvas: Colors.canvas
    property color text: Colors.text
    property color accent: Colors.accent

    // Lifted toward the text: a little for a pane, more for a field or a
    // button, most for a menu; each only as far as the text stays legible
    // on it (lift). Nothing is read on a border.
    property color surface: lift(canvas, text, 0.04)
    property color surfaceRaised: lift(canvas, text, 0.07)
    property color surfaceOverlay: lift(canvas, text, 0.10)
    property color border: mix(canvas, text, 0.16)
    property color accentSurface: lift(surfaceOverlay, accent, 0.18)

    // What is read, made legible on the fills it is drawn on. A highlighted
    // row is a fill too; a label or a pane is only ever on a ground.
    readonly property var fills: [canvas, surface, surfaceRaised, surfaceOverlay, accentSurface]
    readonly property var grounds: [canvas, surface, surfaceRaised, surfaceOverlay]
    property color input: reach(border, text, grounds, 3)
    property color textMuted: reach(mix(canvas, text, 0.62), text, fills, 4.5)
    property color placeholder: reach(mix(canvas, text, 0.5), text, [surfaceRaised], 4.5)
    property color iconMuted: reach(mix(canvas, text, 0.45), text, fills, 3)
    property color accentForeground: on(accent)
    property color focus: reach(accent, text, fills, 3)
    property color link: reach(accent, text, grounds, 4.5)
    property color errorForeground: reach(Qt.rgba(229 / 255, 72 / 255, 77 / 255, 1), text, fills, 4.5)
    property color warningForeground: reach(Qt.rgba(217 / 255, 119 / 255, 6 / 255, 1), text, fills, 4.5)

    // A filled button's fill in each state, moved away from its ink so the
    // ink only gains contrast as the button is hovered and pressed.
    property color accentHover: shade(accent, accentForeground, 0.08)
    property color accentPressed: shade(accent, accentForeground, 0.16)
    property color destructive: errorForeground
    property color destructiveForeground: on(destructive)
    property color destructiveHover: shade(destructive, destructiveForeground, 0.08)
    property color destructivePressed: shade(destructive, destructiveForeground, 0.16)

    readonly property bool dark: luminance(canvas) < luminance(text)

    // Sizes: a compact desktop scale, every target at least 24 pixels.
    // The corners are Ljos.Design's Corners roles, so a theme.json rounds
    // them: a control's is Corners.medium, what sits inside one
    // Corners.small and a surface Corners.large. An app that sets its own radius keeps
    // the others in proportion to it, as before there were roles.
    property real radius: Corners.medium
    readonly property real radiusSmall: radius === Corners.medium ? Corners.small : Math.round(radius * 0.5)
    // Between the two: a part inside a strip, such as a tab, or a note.
    // With the roles it is halfway; an app's own radius keeps the three
    // quarters it always had.
    readonly property real radiusMedium: radius === Corners.medium ? Math.round((radiusSmall + radius) / 2) : Math.round(radius * 0.75)
    readonly property real radiusLarge: radius === Corners.medium ? Corners.large : Math.round(radius * 1.5)
    property int controlHeight: 28
    readonly property int spacingSmall: 4
    readonly property int spacing: 8
    property int fontSize: 13
    property int fontSizeSmall: 12
    property int iconSize: 16
    readonly property int iconSizeSmall: 12
    // Thinner strokes as an icon grows, so it reads as one weight.
    function stroke(size) {
        return size <= 12 ? 2 : size <= 16 ? 1.75 : 1.5
    }

    // `a` moved `t` of the way to `b`, rounded to 8 bits a channel.
    function mix(a: color, b: color, t: real): color {
        return Qt.rgba(mixChannel(a.r, b.r, t), mixChannel(a.g, b.g, t), mixChannel(a.b, b.b, t), 1)
    }
    function mixChannel(x: real, y: real, t: real): real {
        return Math.max(0, Math.min(255, Math.round((x + (y - x) * t) * 255))) / 255
    }

    // WCAG 2.2's relative luminance and contrast ratio.
    function luminance(c: color): real {
        return 0.2126 * linearChannel(c.r) + 0.7152 * linearChannel(c.g) + 0.0722 * linearChannel(c.b)
    }
    function linearChannel(x: real): real {
        return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4)
    }
    function contrast(a: color, b: color): real {
        const la = luminance(a)
        const lb = luminance(b)
        return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05)
    }

    // The first colour from `from` toward `to`, in 40 steps, with `ratio`
    // against every colour of the list `against`; `to` when none has it.
    function reach(from: color, to: color, against: var, ratio: real): color {
        for (let i = 0; i <= 40; i++) {
            const c = mix(from, to, i / 40)
            let least = Infinity
            for (let j = 0; j < against.length; j++)
                least = Math.min(least, contrast(c, against[j]))
            if (least >= ratio)
                return c
        }
        return to
    }

    // `from` moved `t` of the way toward `toward`, but only as far as the
    // text keeps 4.5:1 on it; the whole way where the text has no 4.5:1 on
    // `from` to keep.
    function lift(from: color, toward: color, t: real): color {
        const full = mix(from, toward, t)
        if (contrast(text, from) < 4.5)
            return full
        return reach(full, from, [text], 4.5)
    }

    // `fill` moved `t` of the way away from `ink`.
    function shade(fill: color, ink: color, t: real): color {
        return mix(fill, on(ink), t)
    }

    // Black or white, whichever has more contrast with `c`.
    function on(c: color): color {
        const white = Qt.rgba(1, 1, 1, 1)
        const black = Qt.rgba(0, 0, 0, 1)
        return contrast(white, c) >= contrast(black, c) ? white : black
    }
}
