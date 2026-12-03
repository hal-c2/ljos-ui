// The Windows style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the TextArea page on doc.qt.io and Microsoft's text box guidelines
// (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-text-boxes).
// A text field's frame round several lines: the same gray edge, darker
// under the pointer and in the highlight with focus, text 4 pixels in.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.TextArea {
    // Not `control`: inside a part's component that names the part's
    // own property, which the Windows parts have.
    id: host

    implicitWidth: Math.max(contentWidth + leftPadding + rightPadding,
                            implicitBackgroundWidth + leftInset + rightInset,
                            placeholder.implicitWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(contentHeight + topPadding + bottomPadding,
                             implicitBackgroundHeight + topInset + bottomInset,
                             placeholder.implicitHeight + topPadding + bottomPadding)

    // Segoe UI 9 pt at 96 dpi; the family is the platform's.
    font.pixelSize: WindowsStyle.fontSize

    leftPadding: 4
    rightPadding: 4
    topPadding: 2
    bottomPadding: 2

    color: host.enabled ? WindowsStyle.fieldText(host.palette) : WindowsStyle.grayText(host.palette)
    selectionColor: WindowsStyle.highlight(host.palette)
    selectedTextColor: WindowsStyle.highlightedText(host.palette)
    placeholderTextColor: WindowsStyle.placeholder(host.palette)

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
        FieldFrame {
            control: host
        }
    }
}
