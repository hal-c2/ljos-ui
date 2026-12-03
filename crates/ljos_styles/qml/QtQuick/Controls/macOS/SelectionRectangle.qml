// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick Controls
// documentation of the macOS style (https://doc.qt.io/qt-6/qtquickcontrols-macos.html,
// its light and dark screenshots), the page of SelectionRectangle on doc.qt.io, and Apple's
// Human Interface Guidelines ("Focus and selection").
//
// The two handles of a selection are accent discs 10 points across with a
// white edge (`look.knob`) 2 points wide round them. DECISION: the edge is
// outside the 10, so a handle is 14 across.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.SelectionRectangle {
    id: control

    readonly property var look: Aqua.roles(control.palette)

    topLeftHandle: Component {
        Rectangle {
            width: 14
            height: 14
            radius: 7
            color: control.look.accent
            border.width: 2
            border.color: control.look.knob
        }
    }

    bottomRightHandle: Component {
        Rectangle {
            width: 14
            height: 14
            radius: 7
            color: control.look.accent
            border.width: 2
            border.color: control.look.knob
        }
    }
}
