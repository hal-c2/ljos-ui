// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// ("Lists and tables"), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A 44pt row with its text leading and a tint checkmark (or dash) at the trailing edge.
// DECISION: rows are full width with a hairline separator inset 16.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.CheckDelegate {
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
    opacity: enabled ? 1 : IOSStyle.disabledOpacity

    // A row of a list takes no focus of its own (its view has the keyboard).
    Accessible.focusable: host.focusPolicy !== Qt.NoFocus

    indicator: Component {
        Item {
            implicitWidth: 22
            implicitHeight: 22
            x: host.mirrored ? host.leftPadding : host.width - width - host.rightPadding
            y: host.topPadding + (host.availableHeight - height) / 2
            // A tint checkmark when checked, a dash when partly.
            Checkmark {
                anchors.centerIn: parent
                width: 18
                height: 18
                color: host.palette.accent
                visible: host.checkState === Qt.Checked
            }
            Rectangle {
                anchors.centerIn: parent
                width: 14
                height: 2.5
                radius: 1.25
                color: host.palette.accent
                visible: host.checkState === Qt.PartiallyChecked
            }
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
