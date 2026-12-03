// The Windows style of Ljós (CLEAN_ROOM.md): the colours and sizes its
// controls draw with, a description of our own.
//
// Sources:
// - https://doc.qt.io/qt-6/qtquickcontrols-windows.html: the style "looks
//   native on Windows" and follows the theme and colours set globally in
//   Windows Settings; it has no API of its own to change them. Qt draws it
//   with Windows' own libraries; Ljós draws it in QML, so each colour here
//   is a role of the control's palette (which is the system's where the
//   platform gives one) or a mix of two, and the style is light or dark as
//   that palette is.
// - https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-layout:
//   "Recommended sizing and spacing" at 96 dpi.
// - https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-fonts:
//   Segoe UI at 9 points.
//
// Ljos.Controls.Windows draws the same parts from its WindowsTheme
// singleton, its colours Ljos.Design's instead of the palette's.
pragma Singleton
import QtQuick

QtObject {
    // Sizes, in pixels at 96 dpi, from "Recommended sizing and spacing".
    readonly property int controlHeight: 23
    readonly property int buttonWidth: 75
    readonly property int indicatorSize: 13
    readonly property int rowHeight: 17
    readonly property int progressHeight: 15
    readonly property int sliderHeight: 24
    readonly property int thumbWidth: 11
    readonly property int thumbHeight: 21
    readonly property int grooveSize: 4
    readonly property int tickLength: 4
    readonly property int scrollBarSize: 17
    readonly property int spinButtonWidth: 17
    readonly property int dropButtonWidth: 17
    readonly property int menuItemHeight: 22
    readonly property int margin: 11
    readonly property int spacing: 7
    readonly property int spacingSmall: 5
    readonly property int spacingTiny: 3
    readonly property real radius: 0
    readonly property real radiusSmall: 0
    readonly property int fontSize: 12
    readonly property int fontSizeSmall: 11
    readonly property int fontSizeHeading: 15
    readonly property int iconSize: 16
    readonly property int iconSizeSmall: 12
    readonly property int arrowSize: 7
    // Windows' common controls change state at once; a menu fades in.
    readonly property int menuIn: 100
    readonly property int fade: 100

    // The roles, each from the palette `p` a control has.
    function dark(p): bool {
        return luminance(p.window) < luminance(p.windowText)
    }
    function window(p): color { return p.window }
    function windowText(p): color { return p.windowText }
    function field(p): color { return p.base }
    function fieldText(p): color { return p.text }
    function buttonFace(p): color { return p.button }
    function buttonText(p): color { return p.buttonText }
    function buttonHover(p): color { return mix(p.button, p.highlight, dark(p) ? 0.22 : 0.12) }
    function buttonPressed(p): color { return mix(p.button, p.highlight, dark(p) ? 0.36 : 0.24) }
    function border(p): color { return mix(p.button, p.buttonText, 0.33) }
    function borderStrong(p): color { return mix(p.base, p.text, 0.55) }
    function separator(p): color { return mix(p.window, p.windowText, 0.18) }
    function highlight(p): color { return p.highlight }
    function highlightHover(p): color { return mix(p.highlight, p.windowText, 0.12) }
    function highlightPressed(p): color { return mix(p.highlight, p.windowText, 0.3) }
    function highlightedText(p): color { return p.highlightedText }
    function hoverFill(p): color { return mix(p.base, p.highlight, dark(p) ? 0.24 : 0.14) }
    function grayText(p): color { return mix(p.window, p.windowText, 0.45) }
    function disabledFace(p): color { return mix(p.button, p.window, 0.5) }
    function disabledBorder(p): color { return mix(mix(p.button, p.buttonText, 0.33), p.window, 0.5) }
    function textMuted(p): color { return mix(p.window, p.windowText, 0.62) }
    function placeholder(p): color { return p.placeholderText }
    function link(p): color { return p.link }
    function focus(p): color { return p.windowText }
    function scrollTrack(p): color { return mix(p.window, p.windowText, 0.04) }
    function scrollThumb(p): color { return mix(p.window, p.windowText, 0.22) }
    function scrollThumbHover(p): color { return mix(p.window, p.windowText, 0.38) }
    function scrollThumbPressed(p): color { return mix(p.window, p.windowText, 0.62) }
    function glyph(p): color { return mix(p.window, p.windowText, 0.62) }
    // Windows' progress bar fills its normal state green; the palette has
    // no role for it, so it is the green Windows draws, a little lighter
    // on a dark window.
    function progress(p): color { return dark(p) ? "#3ccf4e" : "#06b025" }
    function progressTrack(p): color { return mix(p.window, p.windowText, 0.08) }
    function danger(p): color { return dark(p) ? "#ff99a4" : "#c42b1c" }
    function textOnDanger(p): color { return dark(p) ? "#000000" : "#ffffff" }
    function dangerHover(p): color { return mix(danger(p), p.windowText, 0.12) }
    function dangerPressed(p): color { return mix(danger(p), p.windowText, 0.24) }
    function toolTip(p): color { return p.toolTipBase }
    function toolTipText(p): color { return p.toolTipText }
    function shadow(p): color { return Qt.rgba(0, 0, 0, dark(p) ? 0.5 : 0.25) }

    // `a` moved `t` of the way to `b`, rounded to 8 bits a channel.
    function mix(a: color, b: color, t: real): color {
        function ch(x, y) {
            return Math.max(0, Math.min(255, Math.round((x + (y - x) * t) * 255))) / 255
        }
        return Qt.rgba(ch(a.r, b.r), ch(a.g, b.g), ch(a.b, b.b), 1)
    }

    // WCAG 2.2's relative luminance.
    function luminance(c: color): real {
        function lin(x) {
            return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4)
        }
        return 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }
}
