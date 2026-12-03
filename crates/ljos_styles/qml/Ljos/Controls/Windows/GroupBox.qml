// Ljos.Controls.Windows (docs/research/native-styles.md): GroupBox with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: a 1px frame with its title on the top line, 9px in, on the window colour. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-group-boxes.
import QtQuick
import QtQuick.Templates as T

T.GroupBox {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitLabelWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    spacing: WindowsTheme.spacingSmall
    padding: WindowsTheme.margin - 2
    // The title sits on the frame's top line, so the content starts half
    // its height below the line's top rather than a whole line down. The
    // style's own label has a line's height even with no title, so it
    // asks for room only when there is a title; a label put in its place
    // gets the room its height asks for, whatever its width.
    topPadding: padding + ((label && label.ownTitle === true ? title.length > 0
                                                             : implicitLabelHeight > 0)
                           ? implicitLabelHeight / 2 : 0)

    label: Component {
        Item {
            readonly property bool ownTitle: true
            // Windows sets the title 9px in from the frame's edge
            // (ctrl-group-boxes), on the window colour so it breaks the line.
            implicitWidth: caption.implicitWidth + 4
            implicitHeight: caption.implicitHeight
            width: Math.min(implicitWidth, control.width - 2 * WindowsTheme.margin + 4)
            x: control.mirrored ? control.width - width - 7 : 7

            Rectangle {
                anchors.fill: parent
                color: WindowsTheme.window
                visible: control.title.length > 0
            }
            Text {
                id: caption
                x: 2
                width: parent.width - 4
                text: control.title
                font.pixelSize: control.font.pixelSize
                font.family: control.font.family
                color: control.enabled ? WindowsTheme.windowText : WindowsTheme.grayText
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: control.mirrored ? Text.AlignRight : Text.AlignLeft
            }
        }
    }

    // Below the label's middle: the label hides the stretch of line behind it.
    background: Component {
        Rectangle {
            y: control.topPadding - control.padding
            width: control.width
            height: control.height - y
            radius: WindowsTheme.radius
            color: "transparent"
            border.width: 1
            border.color: WindowsTheme.separator
        }
    }
}
