// The FluentWinUI3 style of Ljós (CLEAN_ROOM.md). Sources: the style's
// page (https://doc.qt.io/qt-6/qtquickcontrols-fluentwinui3.html), Qt's
// PageIndicator page, and Microsoft's public WinUI 3 design documentation
// of the pips pager (learn.microsoft.com/windows/apps/design/controls/
// pipspager): 4 px dots in the secondary text colour, the current one 6 px
// in the primary one, 12 px apart.
// DECISION: the pointer changes a dot's colour only, never its size; the
// current dot is the only larger one.
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import QtQuick.Templates as T

T.PageIndicator {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: 6
    spacing: 12

    // A slot as wide as the biggest dot, so the row does not shift as the
    // current one changes.
    delegate: Component {
        Item {
            id: slot
            required property int index
            readonly property var theme: Tokens.of(host.palette)
            readonly property bool current: index === host.currentIndex

            implicitWidth: 6
            implicitHeight: 6

            Rectangle {
                width: slot.current ? 6 : 4
                height: width
                x: (parent.width - width) / 2
                y: (parent.height - height) / 2
                radius: width / 2
                color: !host.enabled ? slot.theme.textDisabled
                     : slot.current ? slot.theme.textPrimary
                     : host.pressed ? slot.theme.textTertiary : slot.theme.textSecondary

                Behavior on width {
                    NumberAnimation { duration: Tokens.moveDuration(slot.theme.fastDuration)
                                      easing.type: Easing.BezierSpline
                                      easing.bezierCurve: slot.theme.decelerate }
                }
                Behavior on color {
                    ColorAnimation { duration: slot.theme.fasterDuration }
                }
            }
        }
    }

    // The template puts the dots in it.
    contentItem: Component {
        Row {
            spacing: host.spacing
        }
    }
}
