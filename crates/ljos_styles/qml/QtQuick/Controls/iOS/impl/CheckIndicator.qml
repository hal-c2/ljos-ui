// The iOS style of Ljós (CLEAN_ROOM.md), a drawing of our own written from
// Apple's public Human Interface Guidelines ("Toggles"; iOS
// has no check box, so it is the round check a list of things to do
// shows): a 22-point circle like RadioIndicator, filled in the tint with
// a white checkmark when checked and a white dash when partly checked.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

Rectangle {
    id: indicator

    property T.AbstractButton control
    property color tint: IOSStyle.tint
    // Qt.Unchecked, Qt.PartiallyChecked or Qt.Checked.
    readonly property int state: control && control.checkState !== undefined
                                 ? control.checkState : (control && control.checked ? Qt.Checked : Qt.Unchecked)
    readonly property bool on: state !== Qt.Unchecked
    readonly property bool held: control ? control.down : false

    implicitWidth: IOSStyle.indicatorSize
    implicitHeight: IOSStyle.indicatorSize
    radius: width / 2
    color: on ? (held ? IOSStyle.pressed(tint) : tint)
              : IOSStyle.dark ? (held ? IOSStyle.systemGray3 : IOSStyle.systemGray4)
              : (held ? IOSStyle.systemGray5 : IOSStyle.secondarySystemGroupedBackground)
    border.width: on || IOSStyle.dark ? 0 : 1
    border.color: IOSStyle.systemGray3
    opacity: control && !control.enabled ? IOSStyle.disabledOpacity + 0.15 : 1

    Behavior on color {
        ColorAnimation { duration: IOSStyle.quick }
    }

    Checkmark {
        anchors.centerIn: parent
        width: parent.width * 0.55
        height: width
        color: "#ffffff"
        visible: indicator.state === Qt.Checked
    }

    Rectangle {
        anchors.centerIn: parent
        width: parent.width * 0.5
        height: 2
        radius: 1
        color: "#ffffff"
        visible: indicator.state === Qt.PartiallyChecked
    }

    FocusRing {
        objectName: "focusRing"
        cornerRadius: indicator.radius
        shown: indicator.control ? indicator.control.visualFocus : false
    }
}
