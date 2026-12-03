// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md), drawn with its parts in
// QtQuick.Controls.FluentWinUI3.impl. Sources: the style's page
// (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's Dialog
// page, and Microsoft's public WinUI 3 design documentation of the content
// dialog (learn.microsoft.com/windows/apps/design/controls/dialogs-and-
// flyouts/dialogs, …/design/style/rounded-corner, …/design/layout/
// depth-shadow): 8 px radius, a shadow of depth 64, 24 px padding, a 20 px
// semibold title, a command strip below the content, and smoke over the
// window behind it.
//
// DECISION: the surface is SolidBackgroundFillColorBase and the command
// strip SolidBackgroundFillColorSecondary behind the button box.
// DECISION: it enters with a fade (fast) and a scale from 1.05 down to 1
// (normal, decelerating); the scale moves, so reduced motion takes it
// away and keeps the fade.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.Dialog {
    id: host

    readonly property var fluentTokens: Tokens.of(host.palette)

    T.Overlay.modal: Rectangle {
        color: host.fluentTokens.smokeFill
    }
    T.Overlay.modeless: Rectangle {
        color: "transparent"
    }

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding,
                            implicitHeaderWidth,
                            implicitFooterWidth)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding
                             + (implicitHeaderHeight > 0 ? implicitHeaderHeight + spacing : 0)
                             + (implicitFooterHeight > 0 ? implicitFooterHeight + spacing : 0))

    padding: 24

    enter: Transition {
        NumberAnimation {
            property: "opacity"
            from: 0
            to: 1
            duration: host.fluentTokens.fastDuration
        }
        NumberAnimation {
            property: "scale"
            from: 1.05
            to: 1
            duration: Tokens.moveDuration(host.fluentTokens.normalDuration)
            easing.type: Easing.BezierSpline
            easing.bezierCurve: host.fluentTokens.decelerate
        }
    }
    exit: Transition {
        NumberAnimation {
            property: "opacity"
            from: 1
            to: 0
            duration: host.fluentTokens.fasterDuration
        }
    }

    background: Component {
        PopupBackground {
            theme: host.fluentTokens
            color: host.fluentTokens.solidBase
            depth: 64
        }
    }

    // The title above the content, in the dialog's own padding.
    header: Component {
        Item {
            id: titleBar

            readonly property var theme: Tokens.of(host.palette)
            property alias text: label.text
            property alias font: label.font

            visible: host.title.length > 0
            implicitWidth: label.implicitWidth + 48
            implicitHeight: label.implicitHeight + 24

            Text {
                id: label
                x: 24
                y: 24
                width: parent.width - 48
                text: host.title
                font.pixelSize: titleBar.theme.subtitleSize
                font.weight: Font.DemiBold
                color: titleBar.theme.textPrimary
                elide: Text.ElideRight
            }
        }
    }

    footer: Component {
        DialogButtonBox {
            visible: count > 0
            padding: 24
            spacing: 8

            // Square along the top, rounded along the bottom like the
            // dialog: the second plate covers the first's top corners.
            background: Component {
                Item {
                    implicitHeight: 68

                    Rectangle {
                        anchors.fill: parent
                        radius: host.fluentTokens.overlayCornerRadius
                        color: host.fluentTokens.solidSecondary
                    }
                    Rectangle {
                        width: parent.width
                        height: host.fluentTokens.overlayCornerRadius
                        color: host.fluentTokens.solidSecondary
                    }
                }
            }
        }
    }
}
