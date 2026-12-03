// Ljos.Controls.Windows (docs/research/native-styles.md): TextField with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a square 1px edit box on the field colour whose edge darkens under the pointer and takes the highlight while it has the keyboard. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-text-boxes.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

T.TextField {
    id: host

    implicitWidth: implicitBackgroundWidth + leftInset + rightInset
                   || Math.max(contentWidth, placeholder.implicitWidth) + leftPadding + rightPadding
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding,
                             placeholder.implicitHeight + topPadding + bottomPadding)

    // 4px across and 2 down inside the edge: a 12px line in the 23px box
    // (ctrl-text-boxes / vis-layout).
    padding: WindowsTheme.spacingSmall - 1
    topPadding: 2
    bottomPadding: 2
    hoverEnabled: true

    color: enabled ? WindowsTheme.fieldText : WindowsTheme.grayText
    selectionColor: WindowsTheme.highlight
    selectedTextColor: WindowsTheme.highlightedText
    placeholderTextColor: WindowsTheme.placeholder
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
        FieldFrame {
            implicitWidth: 200
            control: host
        }
    }
}
