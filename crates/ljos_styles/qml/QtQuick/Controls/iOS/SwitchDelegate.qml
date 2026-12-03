// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// ("Lists and tables", "Toggles"), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A 44pt row with its text leading and a UISwitch at the trailing edge.
// DECISION: rows are full width with a hairline separator inset 16.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.SwitchDelegate {
    id: host

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding)

    leftPadding: IOSStyle.rowInset
    rightPadding: IOSStyle.rowInset
    topPadding: 0
    bottomPadding: 0
    spacing: 12

    // A row of a list takes no focus of its own (its view has the keyboard).
    Accessible.focusable: host.focusPolicy !== Qt.NoFocus

    indicator: Component {
        SwitchIndicator {
            x: host.mirrored ? host.leftPadding : host.width - width - host.rightPadding
            y: host.topPadding + (host.availableHeight - height) / 2
            control: host
            onColor: IOSStyle.switchOn
            offColor: IOSStyle.systemFill
        }
    }

    contentItem: Component {
        RowLabel { control: host }
    }

    background: Component {
        RowBackground {
            implicitHeight: IOSStyle.rowHeight
            down: host.down
            highlighted: host.highlighted
            mirrored: host.mirrored
            cornerRadius: 0
            FocusRing { shown: host.visualFocus }
        }
    }
}
