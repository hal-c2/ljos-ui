// Ljos.Controls.iOS (docs/DIALECT.md §4.16; docs/research/native-styles.md; CLEAN_ROOM.md): Ljos.Controls'
// TextArea drawn after Apple's Human Interface Guidelines, "Text views"
// and "Text fields" (developer.apple.com/design/human-interface-guidelines/text-fields):
// a field of many lines drawn as a text field is, on tertiarySystemFill
// with rounded corners, the selection in the tint at 30 % and a cursor in
// the tint. In a scroll view or a flickable the area is the view's content,
// and a plate on it would scroll away with the text, so there it draws
// none: put the view in a Frame to give it one.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.TextArea {
    id: control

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

    padding: IOSTheme.spacing
    leftPadding: IOSTheme.spacing + 2
    rightPadding: IOSTheme.spacing + 2
    hoverEnabled: true
    opacity: enabled ? 1 : IOSTheme.disabledOpacity

    font.pixelSize: IOSTheme.fontSize
    color: IOSTheme.label
    selectionColor: IOSTheme.alpha(IOSTheme.tint, 0.3)
    selectedTextColor: IOSTheme.label
    placeholderTextColor: IOSTheme.placeholderText

    cursorDelegate: Rectangle {
        width: 2
        radius: 1
        color: IOSTheme.tint
        visible: control.cursorVisible
    }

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
            implicitHeight: IOSTheme.fieldHeight * 2
            visible: !control.scrolled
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
