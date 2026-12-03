// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md). Sources: the style's
// page (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// DialogButtonBox page, and Microsoft's public WinUI 3 design
// documentation of dialogs (learn.microsoft.com/windows/apps/design/
// controls/dialogs-and-flyouts/dialogs): buttons in a row 8 px apart with
// 24 px around them. The Dialog draws the footer's fill; the box draws
// none.
// DECISION: right-aligned at their own width, whatever their number; the
// Basic style stretches them across the row.
import QtQuick
import QtQuick.Templates as T

T.DialogButtonBox {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: 8
    padding: 24
    alignment: Qt.AlignRight

    delegate: Button {}

    background: Component {
        Item {
            implicitHeight: 32
        }
    }
}
