// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// DelayButton page, and Microsoft's public WinUI 3 design documentation of
// buttons (learn.microsoft.com/windows/apps/design/controls/buttons): the
// standard button's plate, with the accent filling it from its start edge
// as the press goes on, and the accent plate once it has fired.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.DelayButton {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    leftPadding: 11
    rightPadding: 11
    topPadding: 5
    bottomPadding: 6

    contentItem: Component {
        Text {
            readonly property var theme: Tokens.of(host.palette)
            text: host.text
            font: host.font
            // The accent's own text colour once the fill has reached the
            // middle, where the text is, or the whole plate is accent.
            color: !host.enabled ? theme.textDisabled
                 : host.checked || host.progress > 0.5 ? theme.textOnAccentPrimary
                 : theme.textPrimary
            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
    }

    // DECISION: the fill is a rounded bar inside the outline rather than a
    // rectangle clipped to the plate's corners: a clip to a radius needs
    // a mask layer, which would cost a pass to draw a fill that is on
    // screen for the length of one press. At the ends it is round, as the
    // plate is.
    background: Component {
        ControlBackground {
            implicitWidth: 100
            implicitHeight: 32
            control: host
            accent: host.checked

            Rectangle {
                readonly property var theme: parent.theme
                x: host.mirrored ? parent.width - width - 1 : 1
                y: 1
                width: Math.max(0, host.progress * (parent.width - 2))
                height: parent.height - 2
                radius: parent.radius - 1
                color: host.enabled ? theme.accentDefault : theme.accentDisabled
                visible: !host.checked && host.progress > 0
            }

            FocusFrame {
                control: host
                theme: parent.theme
            }
        }
    }
}
