// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md; CLEAN_ROOM.md): Ljos.Controls'
// TextField drawn after Apple's Human Interface Guidelines, "Text fields"
// (developer.apple.com/design/human-interface-guidelines/text-fields): a
// 36-point field of rounded corners on tertiarySystemFill, a placeholder in
// the placeholder colour, the selection in the tint at 30 %, a cursor in
// the tint, and a focus ring where the keyboard is.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.TextField {
    id: control

    implicitWidth: implicitBackgroundWidth + leftInset + rightInset
                   || Math.max(contentWidth, placeholder.implicitWidth) + leftPadding + rightPadding
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding,
                             placeholder.implicitHeight + topPadding + bottomPadding)

    padding: IOSTheme.spacing + 2
    topPadding: 0
    bottomPadding: 0
    hoverEnabled: true
    opacity: enabled ? 1 : IOSTheme.disabledOpacity

    font.pixelSize: IOSTheme.fontSize
    color: IOSTheme.label
    selectionColor: IOSTheme.alpha(IOSTheme.tint, 0.3)
    selectedTextColor: IOSTheme.label
    placeholderTextColor: IOSTheme.placeholderText
    verticalAlignment: TextInput.AlignVCenter

    cursorDelegate: Rectangle {
        width: 2
        radius: 1
        color: IOSTheme.tint
        visible: control.cursorVisible
    }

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
        Rectangle {
            implicitWidth: 200
            implicitHeight: IOSTheme.fieldHeight
            radius: IOSTheme.fieldRadius
            color: IOSTheme.tertiarySystemFill

            FocusRing {
                cornerRadius: parent.radius
                shown: control.visualFocus
                tint: IOSTheme.tint
            }
        }
    }
}
