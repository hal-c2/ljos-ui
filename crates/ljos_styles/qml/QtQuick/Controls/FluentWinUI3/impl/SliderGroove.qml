// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), a drawing of our own:
// a WinUI 3 slider's track, 4 px thick and round at its ends, in
// ControlStrongFillColorDefault, filled with AccentFillColorDefault over
// the share `offset` to `progress` of its length (learn.microsoft.com/
// windows/apps/design/controls/slider, …/design/style/color). It lies in
// the middle of its own size, across which it is drawn.
import QtQuick
import QtQuick.Templates as T

Item {
    id: groove

    property T.Control control
    property var theme: Tokens.of(control ? control.palette : null)
    property bool vertical: false
    property real offset: 0
    property real progress: 0

    implicitWidth: vertical ? theme.sliderThumb : 200
    implicitHeight: vertical ? 200 : theme.sliderThumb

    Rectangle {
        id: track
        x: groove.vertical ? (groove.width - width) / 2 : 0
        y: groove.vertical ? 0 : (groove.height - height) / 2
        width: groove.vertical ? groove.theme.sliderTrack : groove.width
        height: groove.vertical ? groove.height : groove.theme.sliderTrack
        radius: groove.theme.sliderTrack / 2
        color: groove.control.enabled ? groove.theme.controlStrongFill : groove.theme.controlStrongFillDisabled
    }

    Rectangle {
        objectName: "fill"
        x: groove.vertical ? track.x : groove.offset * groove.width
        y: groove.vertical ? (1 - groove.progress) * groove.height : track.y
        width: groove.vertical ? track.width : (groove.progress - groove.offset) * groove.width
        height: groove.vertical ? (groove.progress - groove.offset) * groove.height : track.height
        radius: track.radius
        color: groove.control.enabled ? groove.theme.accentDefault : groove.theme.accentDisabled
        visible: groove.progress > groove.offset
    }
}
