// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the macOS split button, the
// API of Ljos.Controls' SplitButton (its file says how `openMenu`,
// `clicked` and `menuRequested` behave). CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html and Apple's Human
// Interface Guidelines ("Buttons", "Pull-down buttons", "Menus").
//
// DECISION: a push button's plate with two borderless halves of this
// directory's Button inside it: the action, and a pull-down arrow segment
// joined to it by a hairline seam, as the HIG's pull-down button with an
// action has. `menu` stays any T.Popup; it opens below the arrow's end.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.Control {
    id: control

    property string text: ""
    property string iconName: ""
    property bool compact: false
    property bool actionEnabled: true
    property bool menuEnabled: true
    property T.Popup menu: null
    // What a reader says for the arrow, which has no text of its own.
    property string menuName: text.length > 0 ? qsTr("More %1 options").arg(text)
                                              : qsTr("More options")

    signal clicked()
    signal menuRequested()

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 0
    font.pixelSize: MacOSTheme.fontSize

    function openMenu() {
        if (menu) {
            // The popup that opens here, so a menu given later does not move
            // this one or leave it bound to nothing.
            const popup = menu
            popup.parent = control
            // Under the arrow's end, and kept there as the width changes. A
            // popover places itself by its edge.
            if (popup.side === undefined) {
                popup.x = Qt.binding(() => control.mirrored ? 0 : control.width - popup.width)
                popup.y = Qt.binding(() => control.height + MacOSTheme.spacingSmall)
            }
            popup.open()
        }
        control.menuRequested()
    }

    contentItem: Component {
        Item {
            implicitWidth: action.implicitWidth + 1 + more.implicitWidth
            implicitHeight: MacOSTheme.metrics.buttonHeight

            Button {
                id: action
                objectName: "action"
                x: control.mirrored ? parent.width - width : 0
                implicitHeight: MacOSTheme.metrics.buttonHeight
                width: parent.width - 1 - more.width
                height: parent.height
                subtle: true
                text: control.compact ? "" : control.text
                iconName: control.iconName
                font: control.font
                enabled: control.actionEnabled
                Accessible.name: control.text
                onClicked: control.clicked()
            }

            Rectangle {
                objectName: "seam"
                x: control.mirrored ? more.width : action.width
                y: parent.height * 0.2
                width: 1
                height: parent.height * 0.6
                color: MacOSTheme.separator
            }

            Button {
                id: more
                objectName: "more"
                x: control.mirrored ? 0 : parent.width - width
                implicitWidth: 22
                implicitHeight: MacOSTheme.metrics.buttonHeight
                height: parent.height
                padding: (implicitWidth - MacOSTheme.iconSizeSmall) / 2
                horizontalPadding: padding
                subtle: true
                iconName: "chevron-down"
                iconSize: MacOSTheme.iconSizeSmall
                enabled: control.menuEnabled
                Accessible.name: control.menuName
                onClicked: control.openMenu()
            }
        }
    }

    background: Component {
        Item {
            implicitWidth: MacOSTheme.metrics.buttonMinWidth + 22
            implicitHeight: MacOSTheme.metrics.buttonHeight
            opacity: control.enabled ? 1 : 0.5
            Bezel {
                anchors.fill: parent
                look: MacOSTheme
                radius: MacOSTheme.metrics.buttonRadius
            }
        }
    }
}
