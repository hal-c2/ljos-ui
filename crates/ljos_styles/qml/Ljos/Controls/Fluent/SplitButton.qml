// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// Ljos.Controls' split button, with the same members, drawn as WinUI 3's
// split button. Sources: Microsoft's public split-button page
// (learn.microsoft.com/windows/apps/design/controls/buttons#split-button:
// one 32 px plate divided by a 1 px line, the menu half 32 px wide with a
// small chevron), the colour page and this repository's Ljos.Controls
// SplitButton. The action's half says `clicked`; the chevron's half opens
// `menu` below it where there is one, and says `menuRequested` either way.
// `compact` leaves the action its icon alone, still named by `text`.
//
// DECISION: one standard plate (QtQuick.Controls.FluentWinUI3.impl's
// ControlBackground, which does not react itself) with each half a subtle
// Fluent Button on it, so each half has its own hover and press fills, its
// own keys and its own focus ring, as WinUI's two halves do.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T
import Ljos.Controls.Fluent
import Ljos.Controls.Fluent.impl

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
    font: host.FluentLook.scheme.bodyFont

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
                popup.y = Qt.binding(() => host.height + host.FluentLook.scheme.spacingSmall)
            }
            popup.open()
        }
        host.menuRequested()
    }

    contentItem: Component {
        Item {
            implicitWidth: action.implicitWidth + 1 + more.implicitWidth
            implicitHeight: host.FluentLook.scheme.controlHeight

            // Each half is a button of the style, so each is reached by the
            // keys and draws its own ring. They sit inside the outline, a
            // pixel from its edge.
            Button {
                id: action
                objectName: "action"
                x: host.mirrored ? parent.width - width : 0
                y: 1
                // Inside the outline, so a pixel shorter at each edge than a
                // button of its own, and that is its size too.
                implicitHeight: host.FluentLook.scheme.controlHeight - 2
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

            // The 1 px line between the halves.
            Rectangle {
                objectName: "seam"
                x: host.mirrored ? more.width : action.width
                y: 1
                width: 1
                height: parent.height - 2
                color: host.FluentLook.scheme.controlStroke
            }

            Button {
                id: more
                objectName: "more"
                x: host.mirrored ? 0 : parent.width - width
                y: 1
                implicitWidth: host.FluentLook.scheme.controlHeight
                implicitHeight: host.FluentLook.scheme.controlHeight - 2
                height: parent.height - 2
                // The 12 px chevron in the middle of the half.
                leftPadding: (implicitWidth - 12) / 2
                rightPadding: (implicitWidth - 12) / 2
                subtle: true
                iconName: "chevron-down"
                iconSize: 12
                enabled: host.menuEnabled
                Accessible.name: host.menuName
                onClicked: host.openMenu()
            }
        }
    }

    // One plate under both halves; the halves' own fills show on it.
    background: Component {
        ControlBackground {
            implicitWidth: host.FluentLook.scheme.controlHeight * 2
            implicitHeight: host.FluentLook.scheme.controlHeight
            control: host
            theme: host.FluentLook.scheme.tokens
            hovered: false
            pressed: false
        }
    }
}
