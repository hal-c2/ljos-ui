// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), a drawing of our own:
// WinUI 3's focus visual, a 2 px outer ring in FocusStrokeColorOuter and a
// 1 px inner one in FocusStrokeColorInner, 3 px outside the control's edge
// (learn.microsoft.com/windows/apps/design/input/guidelines-for-visualfocus,
// "Reveal focus" / focus visuals). It shows only while a key brought the
// focus (`visualFocus`).
import QtQuick

Item {
    id: frame

    property Item control
    property var theme: Tokens.of(control ? control.palette : null)
    // The radius of the edge it rings.
    property real radius: theme.controlCornerRadius
    property real margin: theme.focusMargin

    x: -margin
    y: -margin
    width: (parent ? parent.width : 0) + 2 * margin
    height: (parent ? parent.height : 0) + 2 * margin
    visible: control && control.visualFocus === true

    Rectangle {
        anchors.fill: parent
        radius: frame.radius + frame.margin
        color: "transparent"
        border.width: 2
        border.color: frame.theme.focusOuter
    }
    Rectangle {
        x: 2
        y: 2
        width: parent.width - 4
        height: parent.height - 4
        radius: frame.radius + frame.margin - 2
        color: "transparent"
        border.width: 1
        border.color: frame.theme.focusInner
    }
}
