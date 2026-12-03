// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// TextArea page, and Microsoft's public WinUI 3 design documentation of
// text boxes (learn.microsoft.com/windows/apps/design/controls/text-box):
// the same plate as TextField, padding 10, 5, 6, 6, the accent underline
// while it has the keyboard, TextFillColorSecondary placeholder text.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.TextArea {
    id: host

    readonly property var fluentTokens: Tokens.of(host.palette)

    implicitWidth: Math.max(contentWidth + leftPadding + rightPadding,
                            implicitBackgroundWidth + leftInset + rightInset,
                            placeholder.implicitWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(contentHeight + topPadding + bottomPadding,
                             implicitBackgroundHeight + topInset + bottomInset,
                             placeholder.implicitHeight + topPadding + bottomPadding)

    leftPadding: 10
    rightPadding: 6
    topPadding: 5
    bottomPadding: 6

    color: host.enabled ? fluentTokens.textPrimary : fluentTokens.textDisabled
    selectionColor: fluentTokens.accentDefault
    selectedTextColor: fluentTokens.textOnAccentPrimary
    placeholderTextColor: host.enabled ? fluentTokens.textSecondary : fluentTokens.textDisabled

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

    // DECISION: unlike Basic's, which draws no frame, this plate shows, as
    // a WinUI multi-line text box has one.
    background: Component {
        TextFieldBackground {
            implicitWidth: 160
            control: host
        }
    }
}
