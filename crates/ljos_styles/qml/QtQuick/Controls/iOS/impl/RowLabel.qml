// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// ("Lists and tables"), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// The text of a delegate's row: 17pt body, short of the indicator at the
// end of the row. It reads what an application reads off a button's
// content item: text, font and color.
import QtQuick
import QtQuick.Controls.iOS.impl

Item {
    id: row

    // The delegate (a T.AbstractButton) this text is the content of.
    property var control
    property alias text: label.text
    property alias font: label.font
    property alias color: label.color

    readonly property real gap: control && control.indicator
                                ? control.indicator.width + control.spacing : 0

    implicitWidth: label.implicitWidth + gap
    implicitHeight: label.implicitHeight

    Text {
        id: label
        x: row.control && row.control.mirrored ? row.gap : 0
        width: parent.width - row.gap
        height: parent.height
        text: row.control ? row.control.text : ""
        font.family: row.control ? row.control.font.family : ""
        font.pixelSize: IOSStyle.bodySize
        color: row.control ? (row.control.highlighted ? row.control.palette.highlightedText
                                                       : row.control.palette.windowText) : IOSStyle.label
        elide: Text.ElideRight
        horizontalAlignment: row.control && row.control.mirrored ? Text.AlignRight : Text.AlignLeft
        verticalAlignment: Text.AlignVCenter
    }
}
