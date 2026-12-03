// The macOS style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the macOS style
// (https://doc.qt.io/qt-6/qtquickcontrols-macos.html, its screenshots) and
// Apple's Human Interface Guidelines ("Lists and tables", "Focus and
// selection").
//
// A row is 24 points high, the rows alternating between the control
// background and the alternating content background. A selected row is
// filled with the accent while its table has the focus, with the
// unemphasized selection colour when not; the current row is shaded.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.TableViewDelegate {
    id: control

    readonly property var look: Aqua.roles(control.palette)
    readonly property bool emphasized: control.tableView ? control.tableView.activeFocus : true
    readonly property bool filled: control.selected
    readonly property color textColor: !control.enabled ? control.look.disabledControlText
                                     : !control.filled ? control.look.label
                                     : control.emphasized ? control.look.selectedText
                                     : control.look.label

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    horizontalPadding: 8
    spacing: 0
    hoverEnabled: false
    focusPolicy: Qt.NoFocus
    highlighted: control.selected || control.current

    background: Component {
        Rectangle {
            implicitHeight: 24
            color: control.filled
                   ? (control.emphasized ? control.look.selectedContentBackground
                                         : control.look.unemphasizedSelectedContentBackground)
                 : control.current ? control.look.quaternaryLabel
                 : (control.tableView && control.tableView.alternatingRows && row % 2 !== 0)
                   ? control.look.alternatingContentBackground : control.look.controlBackground
        }
    }

    contentItem: Component {
        Text {
            text: model.display ?? ""
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            font.family: control.font.family
            font.pixelSize: Aqua.fontSize
            color: control.textColor
        }
    }
}
