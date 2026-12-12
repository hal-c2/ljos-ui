// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' text area, with the same members, a field of many lines
// drawn as WinUI 3's text box is. Sources: Microsoft's public text-box
// page (learn.microsoft.com/windows/apps/design/controls/text-box: padding
// 10, 5, 6, 6, the accent underline while it has the keyboard), the colour
// page and this repository's Ljos.Controls TextArea. The plate is
// QtQuick.Controls.FluentWinUI3.impl's TextFieldBackground. In a scroll
// view or a flickable the area is the view's content, and a plate on it
// would scroll away with the text, so there it draws none: put the view in
// a Frame to give it one.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

T.TextArea {
    id: host

    // Whether the area is the content of a view that scrolls it.
    readonly property bool scrolled: parent !== null && parent.parent !== null
                                     && parent.parent.contentItem === parent
                                     && parent.parent.contentY !== undefined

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
    hoverEnabled: true
    font: host.FluentLook.scheme.bodyFont

    color: host.enabled ? host.FluentLook.scheme.textPrimary : host.FluentLook.scheme.textDisabled
    selectionColor: host.FluentLook.scheme.accentDefault
    selectedTextColor: host.FluentLook.scheme.textOnAccentPrimary
    placeholderTextColor: host.enabled ? host.FluentLook.scheme.textSecondary : host.FluentLook.scheme.textDisabled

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
            implicitHeight: host.FluentLook.scheme.controlHeight * 2
            visible: !host.scrolled
            control: host
            theme: host.FluentLook.scheme.tokens
        }
    }
}
