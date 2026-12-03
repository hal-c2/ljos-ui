// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html, its light and
// dark screenshots), Qt's Button page, and Microsoft's public WinUI 3
// design documentation of buttons (learn.microsoft.com/windows/apps/
// design/controls/buttons): 32 px tall, padding 11, 5, 11, 6, the 4 px
// control radius, 14 px body text.
//
// A highlighted or checked button is WinUI's accent button; a flat one is
// its subtle button, with no plate until the pointer is over it.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.Button {
    // Not `control`: inside a part's component that names the part's
    // own property, which the style's parts have.
    id: host

    readonly property bool accented: host.highlighted || host.checked

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    leftPadding: 11
    rightPadding: 11
    topPadding: 5
    bottomPadding: 6
    spacing: 8

    icon.width: 16
    icon.height: 16

    contentItem: Component {
        IconLabel {
            readonly property var theme: Tokens.of(host.palette)
            spacing: host.spacing
            mirrored: host.mirrored
            display: host.display
            icon: host.icon
            text: host.text
            font: host.font
            // WinUI's button text: secondary while held down, the accent's
            // own text colour on an accent plate.
            color: host.accented ? (host.enabled ? theme.textOnAccentPrimary : theme.textOnAccentDisabled)
                 : !host.enabled ? theme.textDisabled
                 : host.down ? theme.textSecondary : theme.textPrimary
        }
    }

    background: Component {
        ControlBackground {
            implicitWidth: 32
            implicitHeight: 32
            control: host
            accent: host.accented
            subtle: host.flat && !host.accented

            FocusFrame {
                control: host
                theme: parent.theme
            }
        }
    }
}
