// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// ("Lists and tables"), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A 44pt row on the secondary grouped background, a 17pt label, an icon
// leading, a hairline separator inset 16. DECISION: rows are full width;
// the inset-grouped card comes from the list sitting in a Frame or GroupBox.
import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.ItemDelegate {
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

    icon.width: 24
    icon.height: 24
    icon.color: host.palette.accent

    contentItem: Component {
        IconLabel {
            spacing: host.spacing
            mirrored: host.mirrored
            display: host.display
            alignment: host.display === IconLabel.IconOnly
                       || host.display === IconLabel.TextUnderIcon ? Qt.AlignCenter
                                                                    : Qt.AlignLeft
            text: host.text
            font.family: host.font.family
            font.pixelSize: IOSStyle.bodySize
            color: host.highlighted ? host.palette.highlightedText : host.palette.windowText
            icon: host.icon
        }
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
