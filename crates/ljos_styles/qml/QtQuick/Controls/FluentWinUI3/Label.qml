// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md). Sources: Qt's Label
// page (https://doc.qt.io/qt-6/qml-qtquick-controls-label.html), the
// style's page (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html)
// and Microsoft's public WinUI 3 design documentation of text
// (learn.microsoft.com/windows/apps/design/style/typography,
// …/design/style/color: TextFillColorPrimary and Disabled).
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.Label {
    id: host

    readonly property var fluentTokens: Tokens.of(host.palette)

    color: host.enabled ? fluentTokens.textPrimary : fluentTokens.textDisabled
}
