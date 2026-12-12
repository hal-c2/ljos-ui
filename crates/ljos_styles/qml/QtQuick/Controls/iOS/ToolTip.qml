// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines, "Tooltips" (HIG "Offering help", developer.apple.com/design/human-interface-guidelines/offering-help), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// A small elevated Platter with footnote text.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl
import Ljos.Controls.LiquidGlass

T.ToolTip {
    id: host

    x: parent ? (parent.width - implicitWidth) / 2 : 0
    y: -implicitHeight - 6

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            contentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             contentHeight + topPadding + bottomPadding)

    margins: 8
    horizontalPadding: 8
    verticalPadding: 6

    enter: Transition {
        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: IOSStyle.quick; easing.type: Easing.OutCubic }
    }
    exit: Transition {
        NumberAnimation { property: "opacity"; to: 0; duration: IOSStyle.quick; easing.type: Easing.OutCubic }
    }

    contentItem: Component {
        Text {
            text: host.text
            font.family: host.font.family
            font.pixelSize: IOSStyle.footnoteSize
            wrapMode: Text.Wrap
            color: IOSStyle.label
        }
    }

    background: Component {
        Platter {
            radius: 8
            // DECISION: a tooltip is a popover's tier, the middle one.
            glassSize: LiquidGlass.medium
        }
    }
}
