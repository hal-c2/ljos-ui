// The Windows style of Ljós (QtQuick.Controls.Windows):
// a push button's face, a drawing of our own
// (CLEAN_ROOM.md) after the Qt Windows style's screenshots
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html) and Windows' own
// command buttons (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-command-buttons).
//
// Square, in a 1-pixel edge: the button face at rest; under the pointer
// tinted toward the highlight in a highlight edge; held down, tinted
// further in a darker edge. The default button (`isDefault`, Ljós's
// `primary`) has its edge in the highlight, doubled, so it reads as the
// one Enter presses. A flat (toolbar) button has no face until the
// pointer is over it, it is held or checked. `destructive` fills it with
// the danger colour. The dotted focus rectangle is inside it when the
// keyboard brought focus there.
import QtQuick
import QtQuick.Templates as T

Rectangle {
    id: face

    property T.Control control
    property bool pressed: control ? control.down === true : false
    property bool hovered: control ? control.enabled && control.hovered : false
    property bool checked: control ? control.checked === true : false
    property bool isDefault: false
    property bool flat: false
    property bool destructive: false
    property bool showsFocus: control ? control.visualFocus : false

    readonly property bool plate: !flat || pressed || hovered || checked

    implicitWidth: WindowsStyle.buttonWidth
    implicitHeight: WindowsStyle.controlHeight
    radius: WindowsStyle.radius
    visible: plate || showsFocus
    color: {
        if (!plate)
            return "transparent"
        if (control && !control.enabled)
            return WindowsStyle.disabledFace(face.control.palette)
        if (destructive)
            return pressed ? WindowsStyle.dangerPressed(face.control.palette) : hovered ? WindowsStyle.dangerHover(face.control.palette) : WindowsStyle.danger(face.control.palette)
        if (pressed)
            return WindowsStyle.buttonPressed(face.control.palette)
        if (hovered || checked)
            return WindowsStyle.buttonHover(face.control.palette)
        return WindowsStyle.buttonFace(face.control.palette)
    }
    border.width: plate ? 1 : 0
    border.color: {
        if (control && !control.enabled)
            return WindowsStyle.disabledBorder(face.control.palette)
        if (pressed)
            return WindowsStyle.highlightPressed(face.control.palette)
        if (hovered || isDefault || checked)
            return WindowsStyle.highlight(face.control.palette)
        return WindowsStyle.border(face.control.palette)
    }

    // The default button's second line, just inside its edge.
    Rectangle {
        x: 1
        y: 1
        width: parent.width - 2
        height: parent.height - 2
        color: "transparent"
        border.width: 1
        border.color: WindowsStyle.highlight(face.control.palette)
        visible: face.isDefault && face.plate && (!face.control || face.control.enabled)
    }

    FocusFrame {
        control: face.control
        visible: face.showsFocus
        border.color: face.destructive ? WindowsStyle.textOnDanger(face.control.palette) : WindowsStyle.focus(face.control.palette)
    }
}
