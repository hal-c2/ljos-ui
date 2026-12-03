// The Windows style of Ljós, written from the Qt Quick Controls documentation
// of the Windows style (https://doc.qt.io/qt-6/qtquickcontrols-windows.html),
// its screenshots, the TableViewDelegate page on doc.qt.io and Microsoft's
// https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-list-views (CLEAN_ROOM.md).
// A cell 22 pixels high; the cell under the pointer has the hover fill, a selected
// or current one the highlight and its text; rows may alternate.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.Windows.impl

T.TableViewDelegate {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             WindowsStyle.menuItemHeight)

    // DECISION: 3 above and below a 16-pixel line makes the 22-pixel row.
    padding: 0
    leftPadding: 8
    rightPadding: 8
    topPadding: WindowsStyle.spacingTiny
    bottomPadding: WindowsStyle.spacingTiny
    spacing: 0
    // DECISION: hover is on, as the hover fill is part of the look.
    hoverEnabled: true
    focusPolicy: Qt.NoFocus
    highlighted: control.selected || control.current

    background: Component {
        Rectangle {
            color: control.highlighted ? WindowsStyle.highlight(control.palette)
                 : control.hovered ? WindowsStyle.hoverFill(control.palette)
                 : (control.tableView && control.tableView.alternatingRows && row % 2 !== 0)
                   ? WindowsStyle.mix(WindowsStyle.field(control.palette), WindowsStyle.window(control.palette), 0.5)
                   : WindowsStyle.field(control.palette)
        }
    }

    contentItem: Component {
        Label {
            text: model.display ?? ""
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            font.pixelSize: WindowsStyle.fontSize
            color: control.highlighted ? WindowsStyle.highlightedText(control.palette)
                                       : WindowsStyle.fieldText(control.palette)
        }
    }
}
