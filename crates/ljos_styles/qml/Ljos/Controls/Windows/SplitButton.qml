// Ljos.Controls.Windows (docs/research/native-styles.md): SplitButton with Ljos.Controls' API (its file says what each member is for), drawn in the classic Windows look: one push button face holding an action half and a 17px drop part with a down arrow, a 1px line between them. Sources (CLEAN_ROOM.md): https://doc.qt.io/qt-6/qtquickcontrols-windows.html and https://learn.microsoft.com/en-us/windows/win32/uxguide/ctrl-command-buttons.
import QtQuick
import QtQuick.Templates as T
import Ljos.Controls.Windows.impl

T.Control {
    id: host

    property string text: ""
    property string iconName: ""
    property bool compact: false
    property bool actionEnabled: true
    property bool menuEnabled: true
    property T.Popup menu: null
    // What a reader says for the chevron, which has no text of its own.
    property string menuName: text.length > 0 ? qsTr("More %1 options").arg(text)
                                              : qsTr("More options")

    signal clicked()
    signal menuRequested()

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    hoverEnabled: true

    function openMenu() {
        if (menu) {
            // The popup that opens here, so a menu given later does not move
            // this one or leave it bound to nothing.
            const popup = menu
            popup.parent = host
            // Under the chevron's end, and kept there as the button's width
            // changes. A popover places itself by its edge.
            if (popup.side === undefined) {
                popup.x = Qt.binding(() => host.mirrored ? 0 : host.width - popup.width)
                popup.y = Qt.binding(() => host.height + WindowsTheme.spacingTiny)
            }
            popup.open()
        }
        host.menuRequested()
    }

    contentItem: Component {
        Item {
            implicitWidth: action.implicitWidth + 1 + more.implicitWidth
            implicitHeight: WindowsTheme.controlHeight

            // Each half is a button of the style, so each is reached by the
            // keys, draws its own ring and gives under a press. They sit
            // inside the outline, a pixel from its edge.
            Button {
                id: action
                objectName: "action"
                x: host.mirrored ? parent.width - width : 0
                y: 1
                // Inside the outline, so a pixel shorter at each edge than a
                // button of its own, and that is its size too.
                implicitHeight: WindowsTheme.controlHeight - 2
                // All the chevron leaves, so a split button made wider is
                // all action up to the seam.
                width: parent.width - 1 - more.width
                height: parent.height - 2
                subtle: true
                text: host.compact ? "" : host.text
                iconName: host.iconName
                font: host.font
                enabled: host.actionEnabled
                Accessible.name: host.text
                onClicked: host.clicked()
            }

            Rectangle {
                objectName: "seam"
                x: host.mirrored ? more.width : action.width
                y: 1
                width: 1
                height: parent.height - 2
                color: WindowsTheme.border
            }

            // The drop part is Windows' 17px drop-down width, with the
            // down arrow in the middle in place of the style's own icon.
            Button {
                id: more
                objectName: "more"
                x: host.mirrored ? 0 : parent.width - width
                y: 1
                implicitWidth: WindowsTheme.dropButtonWidth
                implicitHeight: WindowsTheme.controlHeight - 2
                height: parent.height - 2
                padding: 0
                topPadding: 0
                bottomPadding: 0
                subtle: true
                enabled: host.menuEnabled
                Accessible.name: host.menuName
                onClicked: host.openMenu()
                contentItem: Component {
                    Item {
                        Arrow {
                            objectName: "chevron"
                            anchors.centerIn: parent
                            direction: Qt.DownArrow
                            color: more.enabled ? WindowsTheme.glyph : WindowsTheme.grayText
                        }
                    }
                }
            }
        }
    }

    background: Component {
        ButtonFace {
            control: host
            implicitWidth: WindowsTheme.buttonWidth
        }
    }
}
