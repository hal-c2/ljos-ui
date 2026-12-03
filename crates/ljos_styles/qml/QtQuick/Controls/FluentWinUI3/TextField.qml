// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// TextField page, and Microsoft's public WinUI 3 design documentation of
// text boxes (learn.microsoft.com/windows/apps/design/controls/text-box):
// 32 px tall, padding 10, 5, 6, 6, the accent underline while it has the
// keyboard, TextFillColorSecondary placeholder text and the accent behind
// selected text.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.TextField {
    id: host

    readonly property var fluentTokens: Tokens.of(host.palette)

    implicitWidth: implicitBackgroundWidth + leftInset + rightInset
                   || Math.max(contentWidth, placeholder.implicitWidth) + leftPadding + rightPadding
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding,
                             placeholder.implicitHeight + topPadding + bottomPadding)

    leftPadding: 10
    rightPadding: 6
    topPadding: 5
    bottomPadding: 6

    color: host.enabled ? fluentTokens.textPrimary : fluentTokens.textDisabled
    selectionColor: fluentTokens.accentDefault
    selectedTextColor: fluentTokens.textOnAccentPrimary
    placeholderTextColor: host.enabled ? fluentTokens.textSecondary : fluentTokens.textDisabled
    verticalAlignment: TextInput.AlignVCenter

    // The first child: the background comes after it and lies behind.
    Text {
        id: placeholder
        x: host.leftPadding
        y: host.topPadding
        width: host.width - (host.leftPadding + host.rightPadding)
        height: host.height - (host.topPadding + host.bottomPadding)

        text: host.placeholderText
        font: host.font
        color: host.placeholderTextColor
        verticalAlignment: host.verticalAlignment
        horizontalAlignment: host.horizontalAlignment
        // A centred placeholder would sit under the cursor.
        visible: !host.length && !host.preeditText
                 && (!host.activeFocus || host.horizontalAlignment !== Qt.AlignHCenter)
        elide: Text.ElideRight
    }

    background: Component {
        TextFieldBackground {
            implicitWidth: 160
            control: host
        }
    }
}
