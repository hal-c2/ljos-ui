// The iOS style of Ljós (CLEAN_ROOM.md; docs/research/native-styles.md): drawn after Apple's Human Interface Guidelines
// ("Pickers": date pickers), and the screenshots on https://doc.qt.io/qt-6/qtquickcontrols-ios.html.
//
// Week numbers in caption type, tertiaryLabel.
import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.iOS.impl

T.AbstractWeekNumberColumn {
    id: host

    // Qt 6.11: the calendar parts do not count the background's insets.
    implicitWidth: Math.max(implicitBackgroundWidth,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight,
                             implicitContentHeight + topPadding + bottomPadding)

    spacing: 6
    leftPadding: 6
    rightPadding: 6

    delegate: Component {
        Text {
            required property int weekNumber

            horizontalAlignment: Text.AlignHCenter
            verticalAlignment: Text.AlignVCenter
            text: weekNumber
            font.family: host.font.family
            font.pixelSize: IOSStyle.caption1Size
            color: IOSStyle.tertiaryLabel
        }
    }

    // The template puts the numbers in it.
    contentItem: Component {
        Item {}
    }
}
