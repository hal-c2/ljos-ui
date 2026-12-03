// Ljos.Controls.Windows (docs/research/native-styles.md): TextArea with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a multi-line edit box framed as the text field is, 1px and square. In a scroll view or a flickable the area is the view's content, and an edge on it would scroll away with the text, so there it draws none: put the view in a Frame to give it one. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-text-boxes.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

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

    // The text field's 4px across and 2 down (ctrl-text-boxes).
    padding: 2
    leftPadding: WindowsTheme.spacingSmall - 1
    rightPadding: WindowsTheme.spacingSmall - 1
    hoverEnabled: true

    color: enabled ? WindowsTheme.fieldText : WindowsTheme.grayText
    selectionColor: WindowsTheme.highlight
    selectedTextColor: WindowsTheme.highlightedText
    placeholderTextColor: WindowsTheme.placeholder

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
        FieldFrame {
            implicitWidth: 200
            implicitHeight: WindowsTheme.controlHeight * 2
            visible: !host.scrolled
            control: host
        }
    }
}
