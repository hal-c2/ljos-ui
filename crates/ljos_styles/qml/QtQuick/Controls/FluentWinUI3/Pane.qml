// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's Pane
// page, and Microsoft's public WinUI 3 design documentation of the
// backdrop colours (learn.microsoft.com/windows/apps/design/style/color:
// SolidBackgroundFillColorBase).
//
// DECISION: a pane is the base plate a WinUI page sits on, the same colour
// as the window, so it reads as part of it; a card is a Frame.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.Pane {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: 12

    background: Component {
        Rectangle {
            color: Tokens.of(host.palette).solidBase
        }
    }
}
