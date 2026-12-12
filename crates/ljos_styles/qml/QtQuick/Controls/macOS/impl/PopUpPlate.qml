// The macOS style of Ljós (CLEAN_ROOM.md): the plate of a pop-up button
// (a combo box that is not editable) while Liquid Glass is on, after
// Apple's Human Interface Guidelines ("Pop-up buttons") and what macOS 27
// draws for SwiftUI's menu-style Picker (PR #942's pictures, branch
// shots/pr-942-mac).
//
// A rounded plate of the label's colour at 8 % in light and 7 % in dark
// (Aqua.glassWell), with no edge and no shadow; held or open, 16.5 %, as
// the Mac's measures of a pop-up button held down give. DECISION: under
// the pointer it darkens to a slider groove's 10 % (Aqua.glassGroove).
// DECISION: a plain fill, not glass: Apple's picture shows nothing blurred
// under it, the bar's edge under the plate staying sharp.
import QtQuick
import QtQuick.Controls.macOS.impl

Rectangle {
    id: plate

    property var look
    property bool down: false
    property bool hovered: false
    property bool focusShown: false

    radius: Aqua.boxRadius
    readonly property bool dark: look ? look.dark === true : false
    color: !look ? "transparent"
         : down ? (dark ? Qt.rgba(1, 1, 1, 0.165) : Qt.rgba(0, 0, 0, 0.165))
         : hovered ? Aqua.glassGroove(dark)
         : Aqua.glassWell(dark)

    FocusRing {
        shapeRadius: plate.radius
        ringColor: plate.look ? plate.look.keyboardFocusIndicator : "transparent"
        shown: plate.focusShown
    }
}
