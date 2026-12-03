// The Windows style of Ljós, written from the Qt Quick Controls documentation
// of the Windows style (https://doc.qt.io/qt-6/qtquickcontrols-windows.html),
// its screenshots, the VerticalHeaderViewDelegate page on doc.qt.io and Microsoft's
// https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-list-views (CLEAN_ROOM.md).
// A section is a button face with a 1-pixel edge to the right and below, as a
// list view's column headers are; its text in the button text colour.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.Windows.impl

// The section's role named by the header's textRole.
T.HeaderViewDelegate {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             WindowsStyle.menuItemHeight)

    padding: 0
    leftPadding: 8
    rightPadding: 8
    topPadding: WindowsStyle.spacingTiny
    bottomPadding: WindowsStyle.spacingTiny
    hoverEnabled: false
    focusPolicy: Qt.NoFocus
    highlighted: selected

    background: Component {
        Rectangle {
            color: control.highlighted ? WindowsStyle.buttonHover(control.palette)
                                       : WindowsStyle.buttonFace(control.palette)

            Rectangle {
                anchors.right: parent.right
                width: 1
                height: parent.height
                color: WindowsStyle.border(control.palette)
            }

            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width
                height: 1
                color: WindowsStyle.border(control.palette)
            }
        }
    }

    contentItem: Component {
        Label {
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: WindowsStyle.fontSize
            color: WindowsStyle.buttonText(control.palette)
            text: control.model[control.headerView.textRole] ?? ""
        }
    }
}
