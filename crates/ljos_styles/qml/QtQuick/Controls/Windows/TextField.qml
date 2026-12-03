// The Windows style of Ljós (CLEAN_ROOM.md), written from the Qt Quick
// Controls documentation of the Windows style
// (https://doc.qt.io/qt-6/qtquickcontrols-windows.html), its screenshots,
// the TextField page on doc.qt.io and Microsoft's text box guidelines
// (https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-text-boxes).
// A field in a gray 1-pixel edge, 23 pixels high for one line, text 4
// pixels from the edge; the edge darkens under the pointer and takes the
// highlight with focus.
import QtQuick
import QtQuick.Controls.Windows.impl
import QtQuick.Templates as T

T.TextField {
    // Not `control`: inside a part's component that names the part's
    // own property, which the Windows parts have.
    id: host

    // A background with a width of its own decides; without one the field
    // is as wide as what it shows.
    implicitWidth: implicitBackgroundWidth + leftInset + rightInset
                   || Math.max(contentWidth, placeholder.implicitWidth) + leftPadding + rightPadding
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding,
                             placeholder.implicitHeight + topPadding + bottomPadding)

    // Segoe UI 9 pt at 96 dpi; the family is the platform's.
    font.pixelSize: WindowsStyle.fontSize

    // The 1-pixel edge and 3 more across, 1 and 1 more along.
    leftPadding: 4
    rightPadding: 4
    topPadding: 2
    bottomPadding: 2

    color: host.enabled ? WindowsStyle.fieldText(host.palette) : WindowsStyle.grayText(host.palette)
    selectionColor: WindowsStyle.highlight(host.palette)
    selectedTextColor: WindowsStyle.highlightedText(host.palette)
    placeholderTextColor: WindowsStyle.placeholder(host.palette)
    verticalAlignment: TextInput.AlignVCenter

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
        visible: !host.length && !host.preeditText
                 && (!host.activeFocus || host.horizontalAlignment !== Qt.AlignHCenter)
        elide: Text.ElideRight
        renderType: host.renderType
    }

    background: Component {
        FieldFrame {
            control: host
        }
    }
}
