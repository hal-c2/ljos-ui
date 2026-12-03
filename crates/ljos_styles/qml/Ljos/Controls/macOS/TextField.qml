// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS text field, the
// API of Ljos.Controls' TextField. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html and Apple's Human
// Interface Guidelines ("Text fields", "Focus and selection"). A
// FieldBezel ground with a hairline edge; the focus ring while it has the
// keys; selected text shaded with the accent.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.TextField {
    id: control

    implicitWidth: implicitBackgroundWidth + leftInset + rightInset
                   || Math.max(contentWidth, placeholder.implicitWidth) + leftPadding + rightPadding
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding,
                             placeholder.implicitHeight + topPadding + bottomPadding)

    padding: 6
    // 3 above and below a line of 13 points makes the field's 22.
    topPadding: 3
    bottomPadding: 3
    hoverEnabled: true
    font.pixelSize: MacOSTheme.fontSize

    color: enabled ? MacOSTheme.text : MacOSTheme.disabledControlText
    selectionColor: MacOSTheme.selectedTextBackground
    selectedTextColor: MacOSTheme.text
    placeholderTextColor: MacOSTheme.placeholderText
    verticalAlignment: TextInput.AlignVCenter

    // The first child: the background comes after it and lies behind.
    Text {
        id: placeholder
        x: control.leftPadding
        y: control.topPadding
        width: control.width - (control.leftPadding + control.rightPadding)
        height: control.height - (control.topPadding + control.bottomPadding)

        text: control.placeholderText
        font: control.font
        color: control.placeholderTextColor
        verticalAlignment: control.verticalAlignment
        horizontalAlignment: control.horizontalAlignment
        visible: !control.length && !control.preeditText
                 && (!control.activeFocus || control.horizontalAlignment !== Qt.AlignHCenter)
        elide: Text.ElideRight
    }

    background: Component {
        FieldBezel {
            implicitWidth: 200
            implicitHeight: MacOSTheme.metrics.fieldHeight
            look: MacOSTheme
            radius: MacOSTheme.metrics.fieldRadius
            focusShown: control.activeFocus
            dimmed: !control.enabled
        }
    }
}
