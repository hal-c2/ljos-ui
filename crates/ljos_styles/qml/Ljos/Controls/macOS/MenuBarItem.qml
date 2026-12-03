// Ljos.Controls.macOS (docs/DIALECT.md §4.16): the title of a menu of the
// bar, flat until the pointer is over it, the keyboard is on it or its menu
// is open (`highlighted`), then an accent plate rounded 4 with its text in
// the colour for the accent; with the keys, a focus ring too. The same API
// as Ljos.Controls' MenuBarItem. CLEAN_ROOM.md: written from
// https://doc.qt.io/qt-6/qtquickcontrols-macos.html (its screenshots),
// Apple's Human Interface Guidelines ("The menu bar", "Focus and
// selection") and QtQuick/Controls/macOS/impl/README.md.
//
// DECISION: hover lights the plate as in Ljos.Controls, so a file keeps its
// behaviour whichever module it imports.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.macOS.impl

T.MenuBarItem {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // The plate is 20 high inside the bar's 24.
    topInset: 2
    bottomInset: 2
    padding: 0
    leftPadding: 10
    rightPadding: 10
    spacing: MacOSTheme.spacingSmall
    font.pixelSize: MacOSTheme.fontSize

    icon.width: MacOSTheme.iconSizeSmall
    icon.height: MacOSTheme.iconSizeSmall
    icon.color: MacOSTheme.label

    contentItem: Component {
        IconLabel {
            readonly property bool lit: control.enabled && (control.highlighted || control.hovered)
            spacing: control.spacing
            mirrored: control.mirrored
            display: control.display
            alignment: Qt.AlignLeft | Qt.AlignVCenter
            icon: control.icon
            text: control.text
            font: control.font
            color: !control.enabled ? MacOSTheme.disabledControlText
                 : lit ? MacOSTheme.accentText : MacOSTheme.label
        }
    }

    background: Component {
        Rectangle {
            id: plate
            implicitWidth: 40
            implicitHeight: 20
            radius: 4
            color: control.enabled && (control.highlighted || control.hovered)
                   ? MacOSTheme.accent : "transparent"
            // Where the keys are: the bar has the keyboard and this is its
            // item, its menu shut.
            readonly property bool keyed: control.highlighted && control.menuBar !== null
                                          && control.menuBar.activeFocus
                                          && (control.menu === null || !control.menu.visible)

            FocusRing {
                shapeRadius: plate.radius
                ringColor: MacOSTheme.keyboardFocusIndicator
                shown: plate.keyed
            }
        }
    }
}
