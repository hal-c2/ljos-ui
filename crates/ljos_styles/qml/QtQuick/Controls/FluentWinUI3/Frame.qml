// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's Frame
// page, and Microsoft's public WinUI 3 design documentation of cards
// (learn.microsoft.com/windows/apps/design/style/color:
// CardBackgroundFillColorDefault and CardStrokeColorDefault,
// …/design/style/rounded-corner): a card is a plate with a 1 px outline
// and the 8 px radius.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.Frame {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    padding: 12

    background: Component {
        Rectangle {
            readonly property var theme: Tokens.of(host.palette)

            radius: theme.overlayCornerRadius
            color: theme.cardBackground
            border.width: 1
            border.color: theme.cardStroke
        }
    }
}
