// Ljos.Controls.Windows (docs/research/native-styles.md): the roles and
// sizes every control of the module draws with, in the classic Windows
// look of Qt's Windows style.
//
// Sources (CLEAN_ROOM.md):
// - https://doc.qt.io/qt-6/qtquickcontrols-windows.html: the style follows
//   the theme and colours set in Windows Settings, and has no API of its
//   own to change them; here an app's Ljos.Design colours stand for those.
// - https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-layout:
//   "Recommended sizing and spacing" at 96 dpi (command buttons 75 x 23,
//   check boxes and radio buttons 17 high, text boxes and drop-down lists
//   23 high, progress bars 15 high, sliders 24, margins 11, related
//   controls 7 apart, a label 5 from its control).
// - https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-fonts:
//   Segoe UI at 9 points, 12 pixels at 96 dpi.
//
// The colours are Windows' system colour roles (window, window text,
// button face, highlight, gray text, a control's border), taken from
// Ljos.Design's Colors, so the style is light or dark as the platform is,
// takes the user's high contrast, and a theme.json restyles it. Each is a
// plain property, so an app may set any one.
pragma Singleton
import QtQuick
import Ljos.Design

QtObject {
    id: theme

    readonly property bool dark: Colors.dark
    readonly property bool highContrast: Colors.highContrast

    // COLOR_WINDOW and COLOR_WINDOWTEXT: the dialog's ground and its text.
    property color window: Colors.canvas
    property color windowText: Colors.text
    // COLOR_WINDOW as an edit field has it: a text box, a list, a menu.
    property color field: Colors.surfaceRaised
    property color fieldText: Colors.text
    // COLOR_BTNFACE: a push button's, a combo box's and a scroll bar's
    // arrow button's face, and its states toward the highlight, as a
    // Windows 10 push button tints when hovered and pressed.
    property color buttonFace: Colors.surfacePressed
    property color buttonText: Colors.text
    property color buttonHover: mix(buttonFace, highlight, dark ? 0.22 : 0.12)
    property color buttonPressed: mix(buttonFace, highlight, dark ? 0.36 : 0.24)
    // A control's 1-pixel edge, and the darker one of a field and of a
    // check box's box.
    property color border: Colors.border
    property color borderStrong: Colors.borderStrong
    property color separator: Colors.separator
    // COLOR_HIGHLIGHT / COLOR_HIGHLIGHTTEXT: the system accent. A default
    // button's edge, a hovered control's edge, a selected row's fill, the
    // slider's thumb.
    property color highlight: Colors.accent
    property color highlightHover: Colors.accentHover
    property color highlightPressed: Colors.accentPressed
    property color highlightedText: Colors.textOnAccent
    // A row under the pointer in a list or a menu: the highlight, faint.
    property color hoverFill: mix(field, highlight, dark ? 0.24 : 0.14)
    // COLOR_GRAYTEXT: a disabled control's text and marks.
    property color grayText: Colors.textDisabled
    property color disabledFace: mix(buttonFace, window, 0.5)
    property color disabledBorder: mix(border, window, 0.5)
    // A secondary line: a hint, a group's note.
    property color textMuted: Colors.textMuted
    property color placeholder: Colors.textMuted
    property color link: Colors.link
    // The dotted focus rectangle is drawn in the text's colour.
    property color focus: Colors.text
    // A scroll bar's track and its thumb in each state.
    property color scrollTrack: mix(window, windowText, 0.04)
    property color scrollThumb: mix(window, windowText, 0.22)
    property color scrollThumbHover: mix(window, windowText, 0.38)
    property color scrollThumbPressed: mix(window, windowText, 0.62)
    // The arrows on scroll bars, spin boxes and drop-down buttons.
    property color glyph: mix(window, windowText, 0.62)
    // The progress bar's fill: green, as Windows' own progress bar draws
    // its normal state; red in error (`destructive`).
    property color progress: Colors.success
    property color progressTrack: mix(window, windowText, 0.08)
    property color danger: Colors.danger
    property color textOnDanger: Colors.textOnDanger
    property color dangerHover: mix(danger, windowText, 0.12)
    property color dangerPressed: mix(danger, windowText, 0.24)
    // A tooltip's ground (COLOR_INFOBK as Windows 10 draws it: the
    // window's colour in a gray frame).
    property color toolTip: Colors.surfaceRaised
    property color shadow: Colors.shadow
    property color scrim: Colors.scrim

    // Sizes, in pixels at 96 dpi, from "Recommended sizing and spacing".
    readonly property int controlHeight: 23
    readonly property int buttonWidth: 75
    // The box of a check box and the circle of a radio button; with its
    // focus rectangle the row is 17 high.
    readonly property int indicatorSize: 13
    readonly property int rowHeight: 17
    readonly property int progressHeight: 15
    readonly property int sliderHeight: 24
    // A trackbar's thumb, a slim upright plate, and its groove.
    readonly property int thumbWidth: 11
    readonly property int thumbHeight: 21
    readonly property int grooveSize: 4
    readonly property int tickLength: 4
    // SM_CXVSCROLL / SM_CYHSCROLL at 96 dpi.
    readonly property int scrollBarSize: 17
    // A spin box's up-down arrows, beside its field.
    readonly property int spinButtonWidth: 17
    // A combo box's drop-down button.
    readonly property int dropButtonWidth: 17
    // A menu item's and a list row's height.
    readonly property int menuItemHeight: 22
    readonly property int margin: 11
    readonly property int spacing: 7
    readonly property int spacingSmall: 5
    readonly property int spacingTiny: 3
    // Square-ish: the classic look has no rounding but for a hair.
    readonly property real radius: 0
    readonly property real radiusSmall: 0
    readonly property int fontSize: 12
    readonly property int fontSizeSmall: 11
    readonly property int fontSizeHeading: 15
    readonly property int iconSize: 16
    readonly property int iconSizeSmall: 12
    readonly property int arrowSize: 7

    // Motion: Windows' common controls change state at once; what moves
    // (a menu opening, a marquee) takes Ljos.Design's durations, and does
    // not move when the user asked for less motion.
    readonly property bool reducedMotion: Motion.reduced
    readonly property int fade: Motion.reduced ? 0 : Motion.enterSmallFrequent
    readonly property int menuIn: Motion.enterPanelFrequent
    readonly property int menuOut: Motion.exitPanelFrequent

    // `a` moved `t` of the way to `b`, rounded to 8 bits a channel.
    function mix(a: color, b: color, t: real): color {
        function ch(x, y) {
            return Math.max(0, Math.min(255, Math.round((x + (y - x) * t) * 255))) / 255
        }
        return Qt.rgba(ch(a.r, b.r), ch(a.g, b.g), ch(a.b, b.b), 1)
    }
}
