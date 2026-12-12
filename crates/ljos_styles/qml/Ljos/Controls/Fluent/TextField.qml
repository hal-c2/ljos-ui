// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' text field, with the same members, drawn as WinUI 3's
// text box. Sources: Microsoft's public text-box page (learn.microsoft.com/
// windows/apps/design/controls/text-box: 32 px tall, padding 10, 5, 6, 6,
// the accent underline while it has the keyboard), the colour page and
// this repository's Ljos.Controls TextField. The plate is
// QtQuick.Controls.FluentWinUI3.impl's TextFieldBackground.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.TextField {
    id: host

    implicitWidth: implicitBackgroundWidth + leftInset + rightInset
                   || Math.max(contentWidth, placeholder.implicitWidth) + leftPadding + rightPadding
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding,
                             placeholder.implicitHeight + topPadding + bottomPadding)

    leftPadding: 10
    rightPadding: 6
    topPadding: 5
    bottomPadding: 6
    hoverEnabled: true
    font: host.FluentLook.scheme.bodyFont

    color: host.enabled ? host.FluentLook.scheme.textPrimary : host.FluentLook.scheme.textDisabled
    selectionColor: host.FluentLook.scheme.accentDefault
    selectedTextColor: host.FluentLook.scheme.textOnAccentPrimary
    placeholderTextColor: host.enabled ? host.FluentLook.scheme.textSecondary : host.FluentLook.scheme.textDisabled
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
        visible: !host.length && !host.preeditText
                 && (!host.activeFocus || host.horizontalAlignment !== Qt.AlignHCenter)
        elide: Text.ElideRight
    }

    background: Component {
        TextFieldBackground {
            implicitWidth: 200
            control: host
            theme: host.FluentLook.scheme.tokens
        }
    }
}
